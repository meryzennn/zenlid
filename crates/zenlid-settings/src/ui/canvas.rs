//! Antialiased shapes through GDI+, which ships with Windows.

use std::ptr;
use windows::{
    Win32::{
        Foundation::{COLORREF, E_FAIL},
        Graphics::{Gdi::HDC, GdiPlus::*},
    },
    core::{Error, Result},
};
use zenlid_core::icons::{Icon, Step};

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
            Result::Ok(Self(token))
        } else {
            Err(Error::new(E_FAIL, "Could not start Windows graphics"))
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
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

    /// The Zenlid mark: a track with a highlighted quarter and a center dot.
    pub fn ring(&self, [x, y]: [f32; 2], radius: f32, track: COLORREF, accent: COLORREF) {
        let d = 2.0 * radius;
        for (start, sweep, color) in [(0.0, 360.0, track), (270.0, 90.0, accent)] {
            self.path(
                |path| {
                    // SAFETY: Appends one arc to the live path.
                    unsafe {
                        GdipAddPathArc(path, x - radius, y - radius, d, d, start, sweep);
                    }
                },
                |path| self.stroke(path, color, radius * 0.23),
            );
        }
        let dot = radius * 0.3;
        self.plate([x - dot, y - dot, 2.0 * dot, 2.0 * dot], dot, accent);
    }

    pub fn icon(&self, icon: Icon, [left, top]: [f32; 2], size: f32, color: COLORREF) {
        self.icon_with(icon, [left, top], size, color, false);
    }

    /// Draws an agent mark using its SVG colors (for dark surfaces outside high contrast).
    pub fn brand_icon(&self, icon: Icon, [left, top]: [f32; 2], size: f32, fallback: COLORREF) {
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
        let map = |x: f32, y: f32| (left + x * scale, top + y * scale);
        self.path(
            |path| {
                let mut at = (0.0, 0.0);
                for step in icon.steps().iter().copied().flatten() {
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
                                GdipAddPathBezier(
                                    path, p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, p3.0, p3.1,
                                );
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
            },
            |path| {
                if brand {
                    match icon {
                        Icon::Claude => {
                            self.fill(path, COLORREF(0x0057_77d9));
                            return;
                        }
                        Icon::Codex => {
                            self.fill(path, COLORREF(0x00ff_ffff));
                            return;
                        }
                        Icon::Antigravity => {
                            self.fill_antigravity(path, [left, top], size);
                            return;
                        }
                        Icon::Omp => {
                            self.fill(path, COLORREF(0x00fa_fafa));
                            self.plate(
                                [
                                    left + 14.42 * scale,
                                    top + 14.2 * scale,
                                    4.4 * scale,
                                    3.52 * scale,
                                ],
                                0.66 * scale,
                                COLORREF(0x0016_73f9),
                            );
                            for lx in [15.52, 16.84] {
                                self.plate(
                                    [
                                        left + lx * scale,
                                        top + 15.08 * scale,
                                        0.66 * scale,
                                        1.76 * scale,
                                    ],
                                    0.22 * scale,
                                    COLORREF(0x000d_0d0d),
                                );
                            }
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

    fn fill_antigravity(&self, path: *mut GpPath, [left, top]: [f32; 2], size: f32) {
        let mut brush = ptr::null_mut();
        let start = PointF {
            X: left,
            Y: top + size * 0.25,
        };
        let end = PointF {
            X: left + size,
            Y: top + size * 0.85,
        };
        let colors = [0xff00_b95c_u32, 0xffff_e432, 0xfffc_413d, 0xff31_86ff];
        let positions = [0.0_f32, 0.34, 0.62, 1.0];
        // SAFETY: The brush lives for one synchronous fill of the caller's live path.
        unsafe {
            GdipCreateLineBrush(
                &start,
                &end,
                colors[0],
                colors[3],
                WrapModeTileFlipX,
                &mut brush,
            );
            GdipSetLinePresetBlend(
                brush,
                colors.as_ptr(),
                positions.as_ptr(),
                colors.len() as i32,
            );
            GdipFillPath(self.0, brush.cast(), path);
            GdipDeleteBrush(brush.cast());
        }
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
