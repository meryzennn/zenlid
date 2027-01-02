//! Screenshots of one display, a part of the desktop or all of it.
//!
//! Only a click on the Screenshots page or its shortcut starts one. The picture goes into one
//! file, and onto the clipboard unless that is turned off.

use crate::{clipboard, media::Artwork};
use std::{
    cell::Cell,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::*,
            Imaging::{
                CLSID_WICImagingFactory, GUID_ContainerFormatPng, GUID_WICPixelFormat24bppBGR,
                GUID_WICPixelFormat32bppBGR, IWICImagingFactory, WICBitmapEncoderNoCache,
            },
        },
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            LibraryLoader::GetModuleHandleW,
            SystemInformation::GetLocalTime,
        },
        UI::{
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE},
            Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, Error, HSTRING, PCWSTR, Result, w},
};
use zenlid_core::capture::{Area, file_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// One display. With more than one, the person clicks it.
    Screen,
    /// A rectangle that the person draws.
    Area,
    /// Every display in one picture.
    All,
}

/// How a picture is taken, from the settings.
pub struct Wish {
    pub folder: Option<String>,
    pub copy: bool,
    /// The longest edge of the small picture, in pixels.
    pub edge: u32,
}

pub struct Saved {
    pub path: String,
    /// Whether it is on the clipboard as well.
    pub copied: bool,
    pub art: Option<Arc<Artwork>>,
}

pub enum Shot {
    Saved(Saved),
    Cancelled,
    /// Why there is no file, in the words of Windows.
    Failed(String),
}

/// Takes one screenshot on a thread of its own and reports how it ended.
pub fn start(what: What, wish: Wish, report: impl FnOnce(Shot) + Send + 'static) -> io::Result<()> {
    let work = move || {
        // SAFETY: This thread is new. The call is balanced below, after every COM object.
        let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let result = take(what, wish);
        if ready {
            // SAFETY: Balances the call above on this thread.
            unsafe { CoUninitialize() };
        }
        report(match result {
            Ok(Some(saved)) => Shot::Saved(saved),
            Ok(None) => Shot::Cancelled,
            Err(error) => Shot::Failed(reason(&error)),
        });
    };
    thread::Builder::new()
        .name("zenlid-capture".into())
        .spawn(work)
        .map(drop)
}

/// One line without the number that Windows puts behind it.
fn reason(error: &io::Error) -> String {
    let text = error.to_string();
    let text = text.split(" (os error").next().unwrap_or_default();
    text.trim().trim_end_matches('.').to_owned()
}

fn take(what: What, wish: Wish) -> io::Result<Option<Saved>> {
    // The notch has just left the picture. Windows needs a frame to show that.
    for _ in 0..2 {
        // SAFETY: Only waits for the compositor.
        let _ = unsafe { DwmFlush() };
    }
    let picture = Picture::desktop()?;
    let displays = displays();
    let area = match (what, &displays[..]) {
        (What::All, _) => Some(picture.area),
        (What::Screen, [only]) => Some(*only),
        _ => pick(&picture, &displays, what)?,
    };
    let Some(area) = area.and_then(|area| area.inside(picture.area)) else {
        return Ok(None);
    };
    let folder = match wish.folder {
        Some(folder) => PathBuf::from(folder),
        None => pictures()?.join("Zenlid"),
    };
    fs::create_dir_all(&folder)?;
    // SAFETY: Only reads the clock.
    let now = unsafe { GetLocalTime() };
    let time = [
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
    ];
    let path = (1..)
        .map(|copy| folder.join(file_name(time, copy)))
        .find(|path| !path.exists())
        .expect("some number is free");
    write(&picture, area, &path)?;
    // The file is safe by now, so a clipboard that does not answer is no reason to fail.
    let copied = wish.copy
        && fs::read(&path)
            .is_ok_and(|png| clipboard::put_picture(&png, &picture.bitmap(area)).is_ok());
    Ok(Some(Saved {
        path: path.to_string_lossy().into_owned(),
        copied,
        art: picture.small(area, wish.edge).ok().map(Arc::new),
    }))
}

fn pictures() -> Result<PathBuf> {
    // SAFETY: The path is terminated, and belongs to us until it is freed.
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None)?;
        let text = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(PathBuf::from(text?))
    }
}

/// Puts the whole file in place, or none.
fn write(picture: &Picture, area: Area, path: &Path) -> io::Result<()> {
    let partial = path.with_extension("png.tmp");
    let result = encode(picture, area, &partial)
        .map_err(io::Error::from)
        .and_then(|()| fs::rename(&partial, path));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

fn encode(picture: &Picture, area: Area, path: &Path) -> Result<()> {
    let stride = picture.area.width as usize * 4;
    let first =
        (area.y - picture.area.y) as usize * stride + (area.x - picture.area.x) as usize * 4;
    // The last row ends with the area, so the pixels never run past the picture.
    let length = (area.height as usize - 1) * stride + area.width as usize * 4;
    let pixels = &picture.pixels()[first..first + length];
    let (width, height) = (area.width as u32, area.height as u32);
    // SAFETY: COM is initialized on this thread. WIC copies the pixels, whose length fits the
    // size and the stride, and every object is released before this returns.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = factory.CreateBitmapFromMemory(
            width,
            height,
            &GUID_WICPixelFormat32bppBGR,
            stride as u32,
            pixels,
        )?;
        let stream = factory.CreateStream()?;
        let generic_write = 0x4000_0000;
        stream.InitializeFromFilename(&HSTRING::from(path), generic_write)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(|| Error::from(E_FAIL))?;
        frame.Initialize(None)?;
        frame.SetSize(width, height)?;
        let mut format = GUID_WICPixelFormat24bppBGR;
        frame.SetPixelFormat(&mut format)?;
        frame.WriteSource(&bitmap, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()
    }
}

/// A part of the desktop as it was, in memory that GDI can draw from.
struct Picture {
    area: Area,
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u8,
}

impl Picture {
    fn new(area: Area) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: area.width,
                // The first row is the top one.
                biHeight: -area.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: The header describes the bitmap, which the DC keeps until `drop`.
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(Error::from(E_FAIL));
            }
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) => Ok(Self {
                    area,
                    dc,
                    bitmap,
                    before: SelectObject(dc, bitmap.into()),
                    bits: bits.cast(),
                }),
                Err(error) => {
                    let _ = DeleteDC(dc);
                    Err(error)
                }
            }
        }
    }

    /// Everything on all displays.
    fn desktop() -> Result<Self> {
        // SAFETY: The queries take plain numbers. The DC of the screen is released again, and
        // the picture has the size that is copied.
        unsafe {
            let picture = Self::new(Area {
                x: GetSystemMetrics(SM_XVIRTUALSCREEN),
                y: GetSystemMetrics(SM_YVIRTUALSCREEN),
                width: GetSystemMetrics(SM_CXVIRTUALSCREEN),
                height: GetSystemMetrics(SM_CYVIRTUALSCREEN),
            })?;
            let Area {
                x,
                y,
                width,
                height,
            } = picture.area;
            let screen = GetDC(None);
            let all = SRCCOPY | CAPTUREBLT;
            let copied = BitBlt(picture.dc, 0, 0, width, height, Some(screen), x, y, all);
            ReleaseDC(None, screen);
            copied?;
            let _ = GdiFlush();
            Ok(picture)
        }
    }

    fn length(&self) -> usize {
        self.area.width as usize * self.area.height as usize * 4
    }

    fn pixels(&self) -> &[u8] {
        // SAFETY: GDI allocated this many bytes for the bitmap, which lives as long as `self`,
        // and is not drawing into it.
        unsafe { std::slice::from_raw_parts(self.bits, self.length()) }
    }

    /// A part as the clipboard wants it: a header, then rows of BGR from the bottom up.
    fn bitmap(&self, area: Area) -> Vec<u8> {
        let (width, height) = (area.width as usize, area.height as usize);
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: area.width,
            biHeight: area.height,
            biPlanes: 1,
            biBitCount: 24,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let row = (width * 3).next_multiple_of(4);
        let mut bytes = Vec::with_capacity(size_of_val(&header) + row * height);
        // SAFETY: The header is plain numbers without gaps, and is only read.
        bytes.extend_from_slice(unsafe {
            std::slice::from_raw_parts((&raw const header).cast(), size_of_val(&header))
        });
        let stride = self.area.width as usize * 4;
        let (left, top) = (area.x - self.area.x, area.y - self.area.y);
        for line in (0..height).rev() {
            let first = (top as usize + line) * stride + left as usize * 4;
            let (pixels, _) = self.pixels()[first..first + width * 4].as_chunks::<4>();
            bytes.extend(pixels.iter().flat_map(|p| [p[0], p[1], p[2]]));
            bytes.resize(bytes.len().next_multiple_of(4), 0);
        }
        bytes
    }

    /// A part that is not longer than `edge` in either direction.
    fn small(&self, area: Area, edge: u32) -> Result<Artwork> {
        let longest = area.width.max(area.height);
        let edge = longest.min(edge as i32);
        let scale = |n: i32| (n * edge / longest).max(1);
        let to = Self::new(Area {
            x: 0,
            y: 0,
            width: scale(area.width),
            height: scale(area.height),
        })?;
        // SAFETY: Both DCs are live, and the part lies within this picture.
        unsafe {
            SetStretchBltMode(to.dc, HALFTONE);
            let _ = SetBrushOrgEx(to.dc, 0, 0, None);
            StretchBlt(
                to.dc,
                0,
                0,
                to.area.width,
                to.area.height,
                Some(self.dc),
                area.x - self.area.x,
                area.y - self.area.y,
                area.width,
                area.height,
                SRCCOPY,
            )
            .ok()?;
            let _ = GdiFlush();
        }
        let (pixels, _) = to.pixels().as_chunks::<4>();
        Ok(Artwork {
            width: to.area.width as u32,
            height: to.area.height as u32,
            bgra: pixels
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
        })
    }

    /// The same picture with less light, for everything that is not chosen.
    fn dimmed(&self) -> Result<Self> {
        let dim = Self::new(self.area)?;
        // SAFETY: The new bitmap has the same size, and nobody else knows it yet.
        let to = unsafe { std::slice::from_raw_parts_mut(dim.bits, dim.length()) };
        for (to, from) in to.iter_mut().zip(self.pixels()) {
            *to = (u16::from(*from) * 115 / 256) as u8;
        }
        Ok(dim)
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        // SAFETY: Both objects belong to this value, and nothing else uses them anymore.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

unsafe extern "system" fn collect(_: HMONITOR, _: HDC, at: *mut RECT, list: LPARAM) -> BOOL {
    // SAFETY: Windows passes a valid rectangle, and `displays` waits with its own vector.
    unsafe {
        let at = *at;
        (*(list.0 as *mut Vec<Area>)).push(Area {
            x: at.left,
            y: at.top,
            width: at.right - at.left,
            height: at.bottom - at.top,
        });
    }
    BOOL(1)
}

fn displays() -> Vec<Area> {
    let mut list = Vec::<Area>::new();
    // SAFETY: The enumeration is synchronous, and the callback only gets this live vector.
    unsafe {
        let list = LPARAM((&raw mut list) as isize);
        let _ = EnumDisplayMonitors(None, None, Some(collect), list);
    }
    list
}

const CLASS: PCWSTR = w!("Zenlid.Pick");
/// A shorter drag is a click that slipped.
const LEAST: i32 = 4;
const WHITE: COLORREF = COLORREF(0xffffff);
const BLACK: COLORREF = COLORREF(0);

/// What the window that covers the desktop knows. All places are on the virtual desktop.
struct Pick<'a> {
    bright: &'a Picture,
    dim: Picture,
    displays: &'a [Area],
    what: What,
    font: HFONT,
    start: Cell<Option<(i32, i32)>>,
    marked: Cell<Option<Area>>,
    chosen: Cell<Option<Area>>,
    done: Cell<bool>,
}

impl Pick<'_> {
    fn display(&self, at: (i32, i32)) -> Option<Area> {
        self.displays.iter().find(|area| area.contains(at)).copied()
    }

    /// A message knows places in the window, which begins where the desktop does.
    fn place(&self, l: LPARAM) -> (i32, i32) {
        let (x, y) = (i32::from(l.0 as i16), i32::from((l.0 >> 16) as i16));
        (x + self.bright.area.x, y + self.bright.area.y)
    }

    fn point(&self, window: HWND, at: (i32, i32)) {
        let marked = match (self.what, self.start.get()) {
            (What::Area, None) => None,
            (What::Area, Some(start)) => Area::between(start, at).inside(self.bright.area),
            _ => self.display(at),
        };
        let before = self.marked.replace(marked);
        if before != marked {
            for area in [before, marked].into_iter().flatten() {
                let mut around = self.local(area);
                // The line, and the size above or below it.
                around.left -= 4;
                around.top -= 40;
                around.right = (around.right + 4).max(around.left + 200);
                around.bottom += 40;
                // SAFETY: Only marks a part of our own window.
                unsafe {
                    let _ = InvalidateRect(Some(window), Some(&around), false);
                }
            }
        }
    }

    fn local(&self, area: Area) -> RECT {
        let (left, top) = (area.x - self.bright.area.x, area.y - self.bright.area.y);
        RECT {
            left,
            top,
            right: left + area.width,
            bottom: top + area.height,
        }
    }

    fn paint(&self, window: HWND) {
        let mut paint = PAINTSTRUCT::default();
        // SAFETY: This answers WM_PAINT of our own window. Every object that is made here is
        // deleted again, and the pictures outlive the window.
        unsafe {
            let screen = BeginPaint(window, &mut paint);
            let part = paint.rcPaint;
            let (width, height) = (part.right - part.left, part.bottom - part.top);
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, width, height);
            let before = SelectObject(dc, bitmap.into());
            let _ = SetViewportOrgEx(dc, -part.left, -part.top, None);
            let copy = |from: HDC, r: RECT| {
                let (w, h) = (r.right - r.left, r.bottom - r.top);
                let _ = BitBlt(dc, r.left, r.top, w, h, Some(from), r.left, r.top, SRCCOPY);
            };
            copy(self.dim.dc, part);
            let old = SelectObject(dc, HGDIOBJ(self.font.0));
            SetBkMode(dc, TRANSPARENT);
            if let Some(area) = self.marked.get() {
                let at = self.local(area);
                copy(self.bright.dc, at);
                // Two lines, so one of them shows on any picture.
                for (grow, ink) in [(1, BLACK), (0, WHITE)] {
                    let line = RECT {
                        left: at.left - grow,
                        top: at.top - grow,
                        right: at.right + grow,
                        bottom: at.bottom + grow,
                    };
                    SetDCBrushColor(dc, ink);
                    FrameRect(dc, &line, HBRUSH(GetStockObject(DC_BRUSH).0));
                }
                // Above a display can be nothing at all.
                let room = self.what == What::Area && at.top >= 34;
                let top = if room { at.top - 32 } else { at.top + 6 };
                let text = format!("{} × {}", area.width, area.height);
                self.label(dc, &text, at.left + if room { 0 } else { 6 }, top);
            } else if let Some(display) = self.displays.iter().find(|d| (d.x, d.y) == (0, 0)) {
                let hint = match self.what {
                    What::Area => "Drag to choose an area   ·   Esc cancels",
                    _ => "Click a display   ·   Esc cancels",
                };
                let at = self.local(*display);
                self.label(dc, hint, at.left + 24, at.top + 24);
            }
            let _ = SetViewportOrgEx(dc, 0, 0, None);
            let _ = BitBlt(
                screen,
                part.left,
                part.top,
                width,
                height,
                Some(dc),
                0,
                0,
                SRCCOPY,
            );
            SelectObject(dc, old);
            SelectObject(dc, before);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(dc);
            let _ = EndPaint(window, &paint);
        }
    }

    fn label(&self, dc: HDC, text: &str, left: i32, top: i32) {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut at = RECT {
            left,
            top,
            ..Default::default()
        };
        // SAFETY: The caller is painting into this DC, and the text is live for both calls.
        unsafe {
            DrawTextW(
                dc,
                &mut text,
                &mut at,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            let plate = RECT {
                right: at.right + 20,
                bottom: top + 26,
                ..at
            };
            SetDCBrushColor(dc, BLACK);
            FillRect(dc, &plate, HBRUSH(GetStockObject(DC_BRUSH).0));
            SetTextColor(dc, WHITE);
            let mut inside = plate;
            let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
            DrawTextW(dc, &mut text, &mut inside, center);
        }
    }

    /// Ends the choice from a message that does not pass through the loop in `pick`.
    fn leave(&self, window: HWND) {
        self.done.set(true);
        // SAFETY: An empty message to our own window wakes that loop.
        let _ = unsafe { PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0)) };
    }

    fn handle(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
        match message {
            WM_ERASEBKGND => {}
            WM_PAINT => self.paint(window),
            WM_MOUSEMOVE => self.point(window, self.place(l)),
            WM_LBUTTONDOWN => {
                self.start.set(Some(self.place(l)));
                // SAFETY: The capture is scoped to a drag on our own window.
                unsafe { SetCapture(window) };
            }
            WM_LBUTTONUP => {
                self.point(window, self.place(l));
                let drawn = self.start.take().is_some();
                // SAFETY: The drag is over.
                let _ = unsafe { ReleaseCapture() };
                let large = |area: &Area| area.width >= LEAST && area.height >= LEAST;
                let chosen = self.marked.get().filter(|area| drawn && large(area));
                self.chosen.set(chosen);
                self.done.set(chosen.is_some());
            }
            WM_KEYDOWN if w.0 == usize::from(VK_ESCAPE.0) => self.done.set(true),
            WM_RBUTTONUP | WM_CLOSE => self.done.set(true),
            WM_DISPLAYCHANGE => self.leave(window),
            // Someone else came forward, such as the lock screen.
            WM_ACTIVATE if w.0 & 0xffff == 0 => self.leave(window),
            _ => return false,
        }
        true
    }
}

unsafe extern "system" fn pick_proc(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: `pick` keeps its state alive until it has destroyed this window, on this thread.
    // Everything that is not handled goes on to Windows unchanged.
    unsafe {
        let state = (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Pick<'_>).as_ref();
        if state.is_some_and(|state| state.handle(window, msg, w, l)) {
            return LRESULT(isize::from(msg == WM_ERASEBKGND));
        }
        DefWindowProcW(window, msg, w, l)
    }
}

/// Covers the desktop with its own picture until the person chose a part of it, or nothing.
fn pick(bright: &Picture, displays: &[Area], what: What) -> Result<Option<Area>> {
    // SAFETY: The class has a static name and lives as long as the process; a second
    // registration fails without an effect. This thread owns the window and its messages, and
    // the state outlives the window. The font is deleted after it.
    unsafe {
        let dim = bright.dimmed()?;
        let font = CreateFontW(
            -16,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let state = Pick {
            bright,
            dim,
            displays,
            what,
            font,
            start: Cell::new(None),
            marked: Cell::new(None),
            chosen: Cell::new(None),
            done: Cell::new(false),
        };
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(pick_proc),
            hCursor: LoadCursorW(
                None,
                if what == What::Area {
                    IDC_CROSS
                } else {
                    IDC_HAND
                },
            )?,
            ..Default::default()
        };
        // The other kind of choice has another cursor.
        let _ = UnregisterClassW(CLASS, Some(instance));
        RegisterClassW(&class);
        let Area {
            x,
            y,
            width,
            height,
        } = bright.area;
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            CLASS,
            w!("Choose what to capture"),
            WS_POPUP,
            x,
            y,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        SetWindowLongPtrW(window, GWLP_USERDATA, std::ptr::from_ref(&state) as isize);
        let mut pointer = POINT::default();
        if what == What::Screen && GetCursorPos(&mut pointer).is_ok() {
            state.point(window, (pointer.x, pointer.y));
        }
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let mut message = MSG::default();
        while !state.done.get() && GetMessageW(&mut message, None, 0, 0).0 > 0 {
            // It can end while the line above waits. A late click does not count then.
            if !state.done.get() {
                DispatchMessageW(&message);
            }
        }
        SetWindowLongPtrW(window, GWLP_USERDATA, 0);
        let _ = DestroyWindow(window);
        let _ = DeleteObject(font.into());
        Ok(state.chosen.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    };

    #[test]
    fn a_picture_is_cut_and_written_whole_or_not_at_all() {
        // SAFETY: COM stays initialized on the thread of this test.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let folder = std::env::temp_dir().join(format!("zenlid shot é {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let area = |x, y, width, height| Area {
            x,
            y,
            width,
            height,
        };
        let picture = Picture::new(area(-3, 10, 5, 3)).unwrap();
        // SAFETY: The bitmap has this many bytes, and only this test uses it.
        let bytes = unsafe { std::slice::from_raw_parts_mut(picture.bits, picture.length()) };
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = index as u8;
        }
        let path = folder.join("a.png");
        write(&picture, area(-1, 11, 2, 2), &path).unwrap();
        let mut read = [0u8; 12];
        // SAFETY: The buffer has room for two rows of two pixels with three bytes each.
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let frame = factory
                .CreateDecoderFromFilename(
                    &HSTRING::from(path.as_path()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .and_then(|decoder| decoder.GetFrame(0))
                .unwrap();
            let (mut width, mut height) = (0, 0);
            frame.GetSize(&mut width, &mut height).unwrap();
            assert_eq!((width, height), (2, 2));
            let plain = factory.CreateFormatConverter().unwrap();
            plain
                .Initialize(
                    &frame,
                    &GUID_WICPixelFormat24bppBGR,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .unwrap();
            plain.CopyPixels(std::ptr::null(), 6, &mut read).unwrap();
        }
        assert_eq!(read, [28, 29, 30, 32, 33, 34, 48, 49, 50, 52, 53, 54]);
        // The copy starts with the lower row, and pads each one to four bytes.
        let copy = picture.bitmap(area(-1, 11, 2, 2));
        assert_eq!(copy.len(), 40 + 2 * 8);
        assert_eq!(
            copy[40..],
            [48, 49, 50, 52, 53, 54, 0, 0, 28, 29, 30, 32, 33, 34, 0, 0]
        );
        let small = picture.small(picture.area, 2).unwrap();
        assert_eq!((small.width, small.height, small.bgra.len()), (2, 1, 8));
        assert!(small.bgra[3] == 255 && picture.small(picture.area, 90).unwrap().width == 5);
        // A folder that is not there stops it, and leaves nothing behind.
        let lost = folder.join("lost");
        assert!(write(&picture, picture.area, &lost.join("b.png")).is_err());
        fs::create_dir(folder.join("c.png")).unwrap();
        assert!(write(&picture, picture.area, &folder.join("c.png")).is_err());
        assert!(!folder.join("c.png.tmp").exists() && !lost.exists());
        drop(picture);
        fs::remove_dir_all(&folder).unwrap();
    }
}
