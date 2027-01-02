//! Antialiased shapes through GDI+, which ships with Windows.

use std::{cell::RefCell, ptr};
use windows::{
    Win32::{
        Foundation::{COLORREF, E_FAIL},
        Graphics::{Gdi::HDC, GdiPlus::*},
        System::Com::IStream,
        UI::Shell::SHCreateMemStream,
    },
    core::{Error, Result},
};
use zenlid_core::icons::{Icon, Step};

struct BrandImage {
    image: *mut GpImage,
    _stream: IStream,
}

impl BrandImage {
    fn load(bytes: &[u8]) -> Option<Self> {
        let mut image = ptr::null_mut();
        // SAFETY: The embedded bytes and output slot are valid. The stream must outlive the image.
        unsafe {
            let stream = SHCreateMemStream(Some(bytes))?;
            if GdipLoadImageFromStream(&stream, &mut image) != Ok || image.is_null() {
                return None;
            }
            Some(Self {
                image,
                _stream: stream,
            })
        }
    }
}

impl Drop for BrandImage {
    fn drop(&mut self) {
        // SAFETY: The image is uniquely owned and its source stream is still alive.
        unsafe { GdipDisposeImage(self.image) };
    }
}

thread_local! {
    static ANTIGRAVITY: RefCell<Option<BrandImage>> = const { RefCell::new(None) };
    static LOGO: RefCell<Option<BrandImage>> = const { RefCell::new(None) };
}

pub struct Session(usize);

impl Session {
    pub fn start() -> Result<Self> {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        // SAFETY: The input and token are live for the call. No hooks are requested.
        let status = unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) };
        if status == Ok {
            // Rasterized from the bundled SVG; GDI+ cannot draw its SVG masks and filters.
            ANTIGRAVITY.set(BrandImage::load(include_bytes!(
                "../../../../assets/agents/antigravity-google.png"
            )));
            LOGO.set(BrandImage::load(include_bytes!(
                "../../../../assets/logo/zenlid-256.png"
            )));
            Result::Ok(Self(token))
        } else {
            Err(Error::new(E_FAIL, "Could not start Windows graphics"))
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        ANTIGRAVITY.set(None);
        LOGO.set(None);
        // SAFETY: Every canvas is scoped to a paint message, and the message loop has ended.
        unsafe { GdiplusShutdown(self.0) };
    }
}

fn argb(color: COLORREF) -> u32 {
    0xff00_0000 | (color.0.swap_bytes() >> 8)
}

/// Drawing is best effort: GDI+ rejects null objects, so a failure only omits a shape.
pub struct Canvas(*mut GpGraphics);

impl Canvas {
    pub fn new(dc: HDC) -> Self {
        let mut graphics = ptr::null_mut();
        // SAFETY: The caller's DC outlives this canvas, which owns the created object.
        unsafe {
            GdipCreateFromHDC(dc, &mut graphics);
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(graphics, PixelOffsetModeHalf);
        }
        Self(graphics)
    }

    fn path(&self, build: impl FnOnce(*mut GpPath), paint: impl FnOnce(*mut GpPath)) {
        let mut path = ptr::null_mut();
        // SAFETY: The path is created, used and deleted within this call.
        unsafe {
            GdipCreatePath(FillModeAlternate, &mut path);
            build(path);
            paint(path);
            GdipDeletePath(path);
        }
    }

    fn fill(&self, path: *mut GpPath, color: COLORREF) {
        let mut brush = ptr::null_mut();
        // SAFETY: The brush lives for one synchronous fill of a live path.
        unsafe {
            GdipCreateSolidFill(argb(color), &mut brush);
            GdipFillPath(self.0, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
    }
    fn fill_omp_gradient(&self, path: *mut GpPath, [left, top, size]: [f32; 3]) {
        let start = PointF { X: left, Y: top };
        let end = PointF {
            X: left + size,
            Y: top + size,
        };
        let colors = [
            argb(COLORREF(0x00cc_4ff8)),
            argb(COLORREF(0x00f4_6293)),
            argb(COLORREF(0x00e4_db00)),
        ];
        let positions = [0.0, 0.5, 1.0];
        let mut brush = ptr::null_mut();
        // SAFETY: The temporary gradient and live stop arrays outlast this synchronous path fill.
        unsafe {
            if GdipCreateLineBrush(&start, &end, colors[0], colors[2], WrapModeTile, &mut brush)
                == Ok
                && !brush.is_null()
            {
                GdipSetLinePresetBlend(brush, colors.as_ptr(), positions.as_ptr(), 3);
                GdipFillPath(self.0, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
        }
    }

    fn stroke(&self, path: *mut GpPath, color: COLORREF, width: f32) {
        let mut pen = ptr::null_mut();
        // SAFETY: The pen lives for one synchronous stroke of a live path.
        unsafe {
            GdipCreatePen1(argb(color), width, UnitPixel, &mut pen);
            GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
            GdipSetPenLineJoin(pen, LineJoinRound);
            GdipDrawPath(self.0, pen, path);
            GdipDeletePen(pen);
        }
    }

    /// Follows the steps that every renderer shares, with `scale` pixels for each unit.
    fn trace<'a>(
        path: *mut GpPath,
        steps: impl Iterator<Item = &'a Step>,
        [left, top]: [f32; 2],
        scale: f32,
    ) {
        let map = |x: f32, y: f32| (left + x * scale, top + y * scale);
        let mut at = (0.0, 0.0);
        for step in steps {
            // SAFETY: Each call appends one segment to the live path.
            unsafe {
                match *step {
                    Step::Move(x, y) => {
                        GdipStartPathFigure(path);
                        at = (x, y);
                    }
                    Step::Line(x, y) => {
                        let (from, to) = (map(at.0, at.1), map(x, y));
                        GdipAddPathLine(path, from.0, from.1, to.0, to.1);
                        at = (x, y);
                    }
                    Step::Cubic(x1, y1, x2, y2, x, y) => {
                        let (p0, p1) = (map(at.0, at.1), map(x1, y1));
                        let (p2, p3) = (map(x2, y2), map(x, y));
                        GdipAddPathBezier(path, p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, p3.0, p3.1);
                        at = (x, y);
                    }
                    Step::Arc(x, y, rx, ry, large) => {
                        let (center, start, sweep) = arc(at, (x, y), (rx, ry), large);
                        let corner = map(center.0 - rx, center.1 - ry);
                        GdipAddPathArc(
                            path,
                            corner.0,
                            corner.1,
                            2.0 * rx * scale,
                            2.0 * ry * scale,
                            start,
                            sweep,
                        );
                        at = (x, y);
                    }
                    Step::Close => {
                        GdipClosePathFigure(path);
                    }
                }
            }
        }
    }

    /// Draws one line with a round pen.
    pub fn line(&self, steps: &[Step], at: [f32; 2], scale: f32, color: COLORREF, pen: f32) {
        self.path(
            |path| Self::trace(path, steps.iter(), at, scale),
            |path| self.stroke(path, color, pen),
        );
    }

    fn rounded(path: *mut GpPath, [x, y, w, h]: [f32; 4], radius: f32) {
        let d = (2.0 * radius).min(w).min(h).max(1.0);
        // SAFETY: Only appends four corners to the caller's live path.
        unsafe {
            GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(path);
        }
    }

    /// Bounds are left, top, width and height in pixels.
    pub fn plate(&self, bounds: [f32; 4], radius: f32, color: COLORREF) {
        self.path(
            |path| Self::rounded(path, bounds, radius),
            |path| self.fill(path, color),
        );
    }

    pub fn outline(&self, [x, y, w, h]: [f32; 4], radius: f32, color: COLORREF, width: f32) {
        let inset = width / 2.0;
        let bounds = [x + inset, y + inset, w - width, h - width];
        self.path(
            |path| Self::rounded(path, bounds, radius - inset),
            |path| self.stroke(path, color, width),
        );
    }

    /// The logo keeps its colors with system contrast, like the icon in the taskbar.
    pub fn logo(&self, [left, top, width, height]: [f32; 4]) {
        LOGO.with_borrow(|logo| {
            if let Some(logo) = logo {
                // SAFETY: Canvas, image and source stream all outlive the draw.
                unsafe {
                    GdipSetInterpolationMode(self.0, InterpolationModeHighQualityBicubic);
                    GdipDrawImageRect(self.0, logo.image, left, top, width, height);
                }
            }
        });
    }

    pub fn icon(&self, icon: Icon, [left, top]: [f32; 2], size: f32, color: COLORREF) {
        self.icon_with(icon, [left, top], size, color, false);
    }

    /// Draws an agent mark using its SVG colors (for dark surfaces outside high contrast).
    pub fn brand_icon(&self, icon: Icon, [left, top]: [f32; 2], size: f32, fallback: COLORREF) {
        if matches!(icon, Icon::Antigravity)
            && ANTIGRAVITY.with_borrow(|asset| {
                asset.as_ref().is_some_and(|asset| {
                    // SAFETY: Canvas, image and source stream all outlive the draw.
                    unsafe { GdipDrawImageRect(self.0, asset.image, left, top, size, size) == Ok }
                })
            })
        {
            return;
        }
        self.icon_with(icon, [left, top], size, fallback, true);
    }

    fn icon_with(
        &self,
        icon: Icon,
        [left, top]: [f32; 2],
        size: f32,
        color: COLORREF,
        brand: bool,
    ) {
        let scale = size / 24.0;
        self.path(
            |path| {
                Self::trace(
                    path,
                    icon.steps().iter().copied().flatten(),
                    [left, top],
                    scale,
                )
            },
            |path| {
                if brand {
                    match icon {
                        Icon::Claude => {
                            self.fill(path, COLORREF(0x0057_77d9));
                            return;
                        }
                        Icon::Codex | Icon::OpenCode | Icon::Cursor | Icon::Pi => {
                            // These marks are white, or dark where the page is light.
                            self.fill(path, color);
                            return;
                        }
                        Icon::Omp => {
                            self.fill_omp_gradient(path, [left, top, size]);
                            return;
                        }
                        _ => {}
                    }
                }
                if icon.filled() {
                    self.fill(path, color);
                }
                if icon.stroked() {
                    self.stroke(path, color, 1.9 * scale);
                }
            },
        );
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: This canvas created the graphics object and nothing else retains it.
        unsafe {
            GdipDeleteGraphics(self.0);
        }
    }
}

/// Center, start angle and sweep in degrees of a clockwise arc between two points.
fn arc(
    from: (f32, f32),
    to: (f32, f32),
    (rx, ry): (f32, f32),
    large: bool,
) -> ((f32, f32), f32, f32) {
    // On the unit circle the center lies on the perpendicular bisector of the chord.
    let (ax, ay, bx, by) = (from.0 / rx, from.1 / ry, to.0 / rx, to.1 / ry);
    let (dx, dy) = (bx - ax, by - ay);
    let half = (dx.hypot(dy) / 2.0).clamp(f32::EPSILON, 1.0);
    let away = (1.0 - half * half).sqrt() / (2.0 * half) * if large { -1.0 } else { 1.0 };
    let (cx, cy) = ((ax + bx) / 2.0 - dy * away, (ay + by) / 2.0 + dx * away);
    let start = (ay - cy).atan2(ax - cx).to_degrees();
    let end = (by - cy).atan2(bx - cx).to_degrees();
    ((cx * rx, cy * ry), start, (end - start).rem_euclid(360.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antigravity_preserves_warm_green_and_blue_regions_at_settings_size() {
        let _session = Session::start().expect("GDI+ session");
        let mut bitmap = ptr::null_mut();
        let mut graphics = ptr::null_mut();
        let size = 16;
        // SAFETY: GDI+ allocates the bitmap, which outlives its graphics and the pixel reads.
        unsafe {
            let format_32bpp_argb = 0x0026_200a;
            assert_eq!(
                GdipCreateBitmapFromScan0(size, size, 0, format_32bpp_argb, None, &mut bitmap),
                Ok
            );
            assert_eq!(
                GdipGetImageGraphicsContext(bitmap.cast(), &mut graphics),
                Ok
            );
            {
                let canvas = Canvas(graphics);
                canvas.brand_icon(Icon::Antigravity, [0.0, 0.0], size as f32, COLORREF(0));
            }
            let pixel = |x, y| {
                let mut value: u32 = 0;
                assert_eq!(GdipBitmapGetPixel(bitmap, x, y, &mut value), Ok);
                value.to_be_bytes()
            };
            let edge = pixel(0, 0);
            let [_, warm_r, warm_g, warm_b] = pixel(9, 3);
            let [_, green_r, green_g, green_b] = pixel(5, 5);
            let [_, blue_r, blue_g, blue_b] = pixel(12, 11);
            GdipDisposeImage(bitmap.cast());
            assert_eq!(edge[0], 0);
            assert!(warm_r > warm_g && warm_g > warm_b);
            assert!(green_g > green_r && green_g > green_b);
            assert!(blue_b > blue_g && blue_g > blue_r);
        }
    }

    #[test]
    fn omp_uses_the_svg_gradient_at_settings_size() {
        let _session = Session::start().expect("GDI+ session");
        let mut bitmap = ptr::null_mut();
        let mut graphics = ptr::null_mut();
        let size = 64;
        // SAFETY: GDI+ allocates the bitmap, which outlives its graphics and the pixel reads.
        unsafe {
            let format_32bpp_argb = 0x0026_200a;
            assert_eq!(
                GdipCreateBitmapFromScan0(size, size, 0, format_32bpp_argb, None, &mut bitmap),
                Ok
            );
            assert_eq!(
                GdipGetImageGraphicsContext(bitmap.cast(), &mut graphics),
                Ok
            );
            {
                let canvas = Canvas(graphics);
                canvas.brand_icon(Icon::Omp, [0.0, 0.0], size as f32, COLORREF(0));
            }
            let pixel = |x, y| {
                let mut value: u32 = 0;
                assert_eq!(GdipBitmapGetPixel(bitmap, x, y, &mut value), Ok);
                value.to_be_bytes()
            };
            let [_, pink_r, pink_g, pink_b] = pixel(12, 18);
            let [_, purple_r, purple_g, purple_b] = pixel(48, 16);
            let [_, cyan_r, cyan_g, cyan_b] = pixel(42, 52);
            GdipDisposeImage(bitmap.cast());
            assert!(pink_r > pink_g && pink_b > pink_g);
            assert!(purple_b > purple_r && purple_r > purple_g);
            assert!(cyan_b > cyan_g && cyan_g > cyan_r);
        }
    }

    #[test]
    fn arcs_turn_clockwise_around_the_expected_center() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.05, "{a} {b}");
        // The rounded corner of the repeat icon.
        let (center, start, sweep) = arc((4.0, 9.0), (7.0, 6.0), (3.0, 3.0), false);
        near(center.0, 7.0);
        near(center.1, 9.0);
        near(start.rem_euclid(360.0), 180.0);
        near(sweep, 90.0);
        // The long way around in the refresh icon.
        let (center, _, sweep) = arc((20.0, 12.0), (17.66, 6.34), (8.0, 8.0), true);
        near(center.0, 12.0);
        near(center.1, 12.0);
        near(sweep, 315.0);
    }
}
