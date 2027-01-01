//! Moves a picture of the next page into place with the compositor.
//!
//! A timer of Windows ticks 64 times a second at best, which looks jagged on a fast display,
//! and forty native controls cannot move together. So the page changes underneath a cover, and
//! the graphics card fades and lifts a picture of it at the full refresh rate, between pixels
//! as well.

use super::{form, skin::px};
use std::{cell::RefCell, time::Duration};
use windows::{
    Win32::{
        Foundation::{E_FAIL, HMODULE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
            Direct3D11::*,
            DirectComposition::*,
            Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute},
            Dxgi::{Common::*, IDXGIDevice, IDXGISurface},
            Gdi::*,
        },
        Storage::Xps::{PW_CLIENTONLY, PrintWindow},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::{Error, Interface, PCWSTR, Result, w},
};

const COVER: PCWSTR = w!("Zenlid.Cover");
/// How far a new page rises while it fades in.
const RISE_DIP: f32 = 16.0;
const ENTER: Duration = Duration::from_millis(240);
const LEAVE: Duration = Duration::from_millis(110);
const WASH: Duration = Duration::from_millis(480);

/// Pixels of one page, from the top left corner of the page area.
struct Picture {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: (i32, i32),
}

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: This value owns both objects, and the bitmap is deselected first.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The part of the window that belongs to a page: below the heading, above the footer.
fn page_area() -> RECT {
    RECT {
        left: px(form::SIDEBAR),
        top: px(form::PAGE_TOP),
        right: px(form::SIZE.0),
        bottom: px(form::FOOTER),
    }
}

fn whole() -> RECT {
    RECT {
        right: px(form::SIZE.0),
        bottom: px(form::SIZE.1),
        ..Default::default()
    }
}

impl Picture {
    fn take(hwnd: HWND) -> Result<Self> {
        let (width, height) = (px(form::SIZE.0), px(form::SIZE.1));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Rows from the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: The bitmap and memory DC match, and `Picture` releases them. Its bits stay
        // valid as long as the bitmap.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(dc, bitmap.into());
            let picture = Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                size: (width, height),
            };
            if !PrintWindow(hwnd, dc, PW_CLIENTONLY).as_bool() {
                return Err(Error::new(E_FAIL, "This page cannot be pictured"));
            }
            let _ = GdiFlush();
            // GDI knows no opacity and leaves it at zero.
            let pixels =
                std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * height) as usize);
            for pixel in pixels {
                *pixel |= 0xff00_0000;
            }
            Ok(picture)
        }
    }
}

/// The graphics objects, which are slow to create and therefore kept.
struct Stage {
    context: ID3D11DeviceContext,
    composition: IDCompositionDevice,
}

/// The window above the page while it changes.
struct Cover {
    hwnd: HWND,
    _target: IDCompositionTarget,
}

impl Drop for Cover {
    fn drop(&mut self) {
        // SAFETY: This value owns the window, on the thread that created it.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

thread_local! {
    static STAGE: RefCell<Option<Stage>> = const { RefCell::new(None) };
    static COVERED: RefCell<Option<Cover>> = const { RefCell::new(None) };
}

unsafe extern "system" fn cover_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_NCHITTEST {
        // The page underneath already works.
        return LRESULT(HTTRANSPARENT as isize);
    }
    // SAFETY: The arguments are the ones that Windows passed in.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

impl Stage {
    fn new() -> Result<Self> {
        // SAFETY: Every output slot is valid for its call, and the interfaces own what they
        // return. The class is registered once per process with a static name.
        unsafe {
            let mut device = None;
            let mut context = None;
            let mut create = |kind: D3D_DRIVER_TYPE| {
                D3D11CreateDevice(
                    None,
                    kind,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
            };
            create(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create(D3D_DRIVER_TYPE_WARP))?;
            let missing = || Error::new(E_FAIL, "No Direct3D device was returned");
            let dxgi: IDXGIDevice = device.ok_or_else(missing)?.cast()?;
            let class = WNDCLASSW {
                hInstance: GetModuleHandleW(None)?.into(),
                lpfnWndProc: Some(cover_proc),
                lpszClassName: COVER,
                ..Default::default()
            };
            RegisterClassW(&class);
            Ok(Self {
                context: context.ok_or_else(missing)?,
                composition: DCompositionCreateDevice(&dxgi)?,
            })
        }
    }

    /// A part of a picture as something that the compositor can move.
    fn visual(&self, picture: &Picture, area: RECT) -> Result<IDCompositionVisual> {
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        // SAFETY: The surface hands out its texture between BeginDraw and EndDraw. The source
        // rows lie inside the picture, whose stride is its width.
        unsafe {
            let surface = self.composition.CreateSurface(
                width as u32,
                height as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let mut at = POINT::default();
            let target: IDXGISurface = surface.BeginDraw(None, &mut at)?;
            let texture: ID3D11Texture2D = target.cast()?;
            let to = D3D11_BOX {
                left: at.x as u32,
                top: at.y as u32,
                front: 0,
                right: (at.x + width) as u32,
                bottom: (at.y + height) as u32,
                back: 1,
            };
            let stride = picture.size.0 * 4;
            let first = picture
                .bits
                .add((area.top * stride + area.left * 4) as usize);
            self.context
                .UpdateSubresource(&texture, 0, Some(&to), first.cast(), stride as u32, 0);
            surface.EndDraw()?;
            let visual = self.composition.CreateVisual()?;
            visual.SetContent(&surface)?;
            Ok(visual)
        }
    }

    /// Goes from one value to another, fast at first.
    fn ease(&self, from: f32, to: f32, length: Duration) -> Result<IDCompositionAnimation> {
        let (by, t) = (to - from, length.as_secs_f32());
        // SAFETY: The animation belongs to this device, and its segments are in order.
        unsafe {
            let animation = self.composition.CreateAnimation()?;
            // 1 - (1 - x)^3 written as powers of the seconds.
            animation.AddCubic(
                0.0,
                from,
                3.0 * by / t,
                -3.0 * by / (t * t),
                by / (t * t * t),
            )?;
            animation.End(f64::from(t), to)?;
            Ok(animation)
        }
    }

    fn fade(&self, visual: &IDCompositionVisual, from: f32, to: f32, t: Duration) -> Result<()> {
        // SAFETY: Both objects belong to this device.
        unsafe {
            let effect = self.composition.CreateEffectGroup()?;
            effect.SetOpacity(&self.ease(from, to, t)?)?;
            visual.SetEffect(&effect)
        }
    }

    fn cover(&self, owner: HWND, area: RECT) -> Result<(Cover, IDCompositionVisual)> {
        let mut at = [POINT {
            x: area.left,
            y: area.top,
        }];
        // SAFETY: The owner is the live Settings window. The cover never takes the focus.
        unsafe {
            MapWindowPoints(Some(owner), None, &mut at);
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                COVER,
                None,
                WS_POPUP,
                at[0].x,
                at[0].y,
                area.right - area.left,
                area.bottom - area.top,
                Some(owner),
                None,
                None,
                None,
            )?;
            let target = self.composition.CreateTargetForHwnd(hwnd, true);
            let target = target.inspect_err(|_| {
                let _ = DestroyWindow(hwnd);
            })?;
            let cover = Cover {
                hwnd,
                _target: target,
            };
            let root = self.composition.CreateVisual()?;
            cover._target.SetRoot(&root)?;
            Ok((cover, root))
        }
    }

    fn turn(&self, hwnd: HWND, change: &mut dyn FnMut()) -> Result<Cover> {
        let old = Picture::take(hwnd)?;
        let area = page_area();
        let (cover, root) = self.cover(hwnd, area)?;
        let leaving = self.visual(&old, area)?;
        // SAFETY: All visuals belong to this device. The cover shows the old page before the
        // controls below it change, so that nobody sees them do so.
        unsafe {
            root.AddVisual(&leaving, true, None)?;
            self.composition.Commit()?;
            let _ = ShowWindow(cover.hwnd, SW_SHOWNA);
            self.composition.WaitForCommitCompletion()?;
            change();
            let new = Picture::take(hwnd)?;
            let entering = self.visual(&new, area)?;
            let rise = RISE_DIP * px(100) as f32 / 100.0;
            entering.SetOffsetY(&self.ease(rise, 0.0, ENTER)?)?;
            self.fade(&entering, 0.0, 1.0, ENTER)?;
            self.fade(&leaving, 1.0, 0.0, LEAVE)?;
            // The empty page behind both keeps the controls out of sight.
            let blank = self.blank()?;
            root.AddVisual(&blank, false, &leaving)?;
            root.AddVisual(&entering, true, &leaving)?;
            self.composition.Commit()?;
        }
        Ok(cover)
    }

    /// New colors spread in a circle from the place that was clicked.
    fn wash(&self, hwnd: HWND, from: POINT, change: &mut dyn FnMut()) -> Result<Cover> {
        let old = Picture::take(hwnd)?;
        let area = whole();
        let (cover, root) = self.cover(hwnd, area)?;
        let before = self.visual(&old, area)?;
        let [x, y] = [from.x as f32, from.y as f32];
        let far = |at: f32, length: i32| at.max(length as f32 - at);
        let radius = far(x, area.right).hypot(far(y, area.bottom)) + 2.0;
        // SAFETY: All objects belong to this device. As in `turn`, the cover shows the old
        // colors before the window below it changes.
        unsafe {
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                cover.hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const round).cast(),
                size_of_val(&round) as u32,
            );
            root.AddVisual(&before, true, None)?;
            self.composition.Commit()?;
            let _ = ShowWindow(cover.hwnd, SW_SHOWNA);
            self.composition.WaitForCommitCompletion()?;
            change();
            let new = Picture::take(hwnd)?;
            let after = self.visual(&new, area)?;
            let clip = self.composition.CreateRectangleClip()?;
            clip.SetLeft(&self.ease(x, x - radius, WASH)?)?;
            clip.SetTop(&self.ease(y, y - radius, WASH)?)?;
            clip.SetRight(&self.ease(x, x + radius, WASH)?)?;
            clip.SetBottom(&self.ease(y, y + radius, WASH)?)?;
            let grow = self.ease(0.0, radius, WASH)?;
            clip.SetTopLeftRadiusX(&grow)?;
            clip.SetTopLeftRadiusY(&grow)?;
            clip.SetTopRightRadiusX(&grow)?;
            clip.SetTopRightRadiusY(&grow)?;
            clip.SetBottomLeftRadiusX(&grow)?;
            clip.SetBottomLeftRadiusY(&grow)?;
            clip.SetBottomRightRadiusX(&grow)?;
            clip.SetBottomRightRadiusY(&grow)?;
            after.SetClip(&clip)?;
            root.AddVisual(&after, true, &before)?;
            self.composition.Commit()?;
        }
        Ok(cover)
    }

    /// One pixel in the color of the page, stretched over it.
    fn blank(&self) -> Result<IDCompositionVisual> {
        let area = page_area();
        let color = super::skin::page_color();
        // SAFETY: The surface hands out its texture between BeginDraw and EndDraw. One pixel
        // of four bytes is copied.
        unsafe {
            let surface = self.composition.CreateSurface(
                1,
                1,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let mut at = POINT::default();
            let target: IDXGISurface = surface.BeginDraw(None, &mut at)?;
            let to = D3D11_BOX {
                left: at.x as u32,
                top: at.y as u32,
                front: 0,
                right: at.x as u32 + 1,
                bottom: at.y as u32 + 1,
                back: 1,
            };
            let texture: ID3D11Texture2D = target.cast()?;
            let pixel = (&raw const color).cast();
            self.context
                .UpdateSubresource(&texture, 0, Some(&to), pixel, 4, 0);
            surface.EndDraw()?;
            let visual = self.composition.CreateVisual()?;
            visual.SetContent(&surface)?;
            let stretch = self.composition.CreateScaleTransform()?;
            stretch.SetScaleX2((area.right - area.left) as f32)?;
            stretch.SetScaleY2((area.bottom - area.top) as f32)?;
            visual.SetTransform(&stretch)?;
            Ok(visual)
        }
    }
}

/// Prepares the graphics, so the first page does not have to wait for them.
pub fn prepare() {
    STAGE.with_borrow_mut(|stage| {
        if stage.is_none() {
            *stage = Stage::new().ok();
        }
    });
}

/// Changes the page and lets the new one arrive. Without graphics it just appears.
/// Returns how long the cover has to stay.
pub fn turn(hwnd: HWND, change: impl FnMut()) -> Option<Duration> {
    play(ENTER, change, |stage, change| stage.turn(hwnd, change))
}

/// Changes the colors of the window, which spread from a place in it.
pub fn wash(hwnd: HWND, from: POINT, change: impl FnMut()) -> Option<Duration> {
    play(WASH, change, |stage, change| stage.wash(hwnd, from, change))
}

fn play(
    length: Duration,
    mut change: impl FnMut(),
    act: impl FnOnce(&Stage, &mut dyn FnMut()) -> Result<Cover>,
) -> Option<Duration> {
    COVERED.take();
    let mut changed = false;
    let mut once = || {
        change();
        changed = true;
    };
    let cover = STAGE.with_borrow_mut(|stage| {
        let cover = act(stage.as_ref()?, &mut once);
        if cover.is_err() {
            // A lost device does not come back by itself.
            *stage = None;
        }
        cover.ok()
    });
    if !changed {
        change();
    }
    cover.map(|cover| {
        COVERED.set(Some(cover));
        length + Duration::from_millis(20)
    })
}

/// Takes the cover away. The same page lies underneath.
pub fn uncover() {
    COVERED.take();
}

/// Lets go of the graphics. At the end of the process their driver is already gone.
pub fn close() {
    COVERED.take();
    STAGE.take();
}
