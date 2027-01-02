//! Direct2D geometries for the shared icons, built once per factory.

use super::*;
use Step::{Arc, Close, Cubic, Line, Move};
use std::cell::RefCell;
pub(super) use zenlid_core::icons::Icon;
use zenlid_core::{
    digits::LINES,
    icons::{ALL, Step},
};

pub(super) struct Icons {
    shapes: Vec<ID2D1PathGeometry>,
    numerals: Vec<ID2D1PathGeometry>,
    /// The area and the line of each icon, cut into triangles for the graphics card.
    ready: RefCell<Vec<[Option<ID2D1GeometryRealization>; 2]>>,
    round: ID2D1StrokeStyle,
    notch: ID2D1StrokeStyle,
    dashed: ID2D1StrokeStyle,
    shoulder: ID2D1PathGeometry,
    /// Multi-color radial gradient layers for the Antigravity mark in its 24×24 grid.
    antigravity: [ID2D1RadialGradientBrush; 4],
    /// The OMP SVG's diagonal three-stop brand gradient.
    omp: ID2D1LinearGradientBrush,
}

/// The curve between the edge of the screen and the notch, in a unit square.
pub(super) fn shoulder(factory: &ID2D1Factory) -> Result<ID2D1PathGeometry> {
    let point = |x, y| {
        let mut p = D2D1_ELLIPSE::default().point;
        p.X = x;
        p.Y = y;
        p
    };
    // SAFETY: The factory owns the geometry, whose sink gets one closed figure.
    unsafe {
        let shape = factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.BeginFigure(point(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(point(1.0, 0.0));
        sink.AddLine(point(1.0, 1.0));
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: point(0.0, 0.0),
            size: D2D_SIZE_F {
                width: 1.0,
                height: 1.0,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(shape)
    }
}

/// A shape from the steps that every renderer shares.
fn figure<'a>(
    factory: &ID2D1Factory,
    steps: impl Iterator<Item = &'a Step>,
) -> Result<ID2D1PathGeometry> {
    let point = |x, y| {
        let mut p = D2D1_ELLIPSE::default().point;
        p.X = x;
        p.Y = y;
        p
    };
    // SAFETY: The factory owns the geometry. Its sink receives balanced figures and is closed.
    unsafe {
        let shape = factory.CreatePathGeometry()?;
        let sink = shape.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        let mut open = false;
        for step in steps {
            match *step {
                Move(x, y) => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(point(x, y), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                Line(x, y) => sink.AddLine(point(x, y)),
                Cubic(x1, y1, x2, y2, x, y) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: point(x1, y1),
                    point2: point(x2, y2),
                    point3: point(x, y),
                }),
                Arc(x, y, width, height, large) => sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: point(x, y),
                    size: D2D_SIZE_F { width, height },
                    rotationAngle: 0.0,
                    sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                    arcSize: if large {
                        D2D1_ARC_SIZE_LARGE
                    } else {
                        D2D1_ARC_SIZE_SMALL
                    },
                }),
                Close => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    open = false;
                }
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(shape)
    }
}

impl Icons {
    pub(super) fn round(&self) -> &ID2D1StrokeStyle {
        &self.round
    }

    pub(super) fn notch(&self) -> &ID2D1StrokeStyle {
        &self.notch
    }

    pub(super) fn dashed(&self) -> &ID2D1StrokeStyle {
        &self.dashed
    }

    pub(super) fn new(target: &ID2D1DeviceContext) -> Result<Self> {
        let point = |x, y| {
            let mut p = D2D1_ELLIPSE::default().point;
            p.X = x;
            p.Y = y;
            p
        };
        // SAFETY: The context's factory owns every geometry. Each sink receives balanced
        // figures and is closed before its geometry is stored.
        unsafe {
            let factory = target.GetFactory()?;
            let mut shapes = Vec::with_capacity(ALL.len());
            for icon in ALL {
                shapes.push(figure(&factory, icon.steps().iter().copied().flatten())?);
            }
            let mut numerals = Vec::with_capacity(LINES.len());
            for steps in LINES {
                numerals.push(figure(&factory, steps.iter())?);
            }
            let shoulder = shoulder(&factory)?;
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                None,
            )?;
            let dashed = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    dashStyle: D2D1_DASH_STYLE_CUSTOM,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                Some(&[3.6, 3.6]),
            )?;
            let notch = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_FLAT,
                    endCap: D2D1_CAP_STYLE_FLAT,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                None,
            )?;
            let radial = |rgb: u32,
                          cx: f32,
                          cy: f32,
                          rx: f32,
                          ry: f32,
                          strength: f32|
             -> Result<ID2D1RadialGradientBrush> {
                let stops = [
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: with_alpha(rgb, strength),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.55,
                        color: with_alpha(rgb, strength * 0.55),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: with_alpha(rgb, 0.0),
                    },
                ];
                let rt: &ID2D1RenderTarget = target;
                let list = rt.CreateGradientStopCollection(
                    &stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                    center: point(cx, cy),
                    gradientOriginOffset: point(0.0, 0.0),
                    radiusX: rx,
                    radiusY: ry,
                };
                target.CreateRadialGradientBrush(&props, None, &list)
            };
            let antigravity = [
                radial(0x00b95c, 4.0, 12.0, 11.5, 11.5, 1.0)?,
                radial(0xffe432, 8.8, 3.2, 10.0, 8.5, 1.0)?,
                radial(0xfc413d, 16.5, 5.2, 10.8, 9.5, 0.98)?,
                radial(0x749bff, 19.2, 18.0, 10.0, 9.0, 0.9)?,
            ];
            let stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: with_alpha(0xf84fcc, 1.0),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.5,
                    color: with_alpha(0x9362f4, 1.0),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: with_alpha(0x00dbe4, 1.0),
                },
            ];
            let rt: &ID2D1RenderTarget = target;
            let stops =
                rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let omp = rt.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: point(0.0, 0.0),
                    endPoint: point(24.0, 24.0),
                },
                None,
                &stops,
            )?;
            Ok(Self {
                ready: RefCell::new(vec![[const { None }; 2]; shapes.len()]),
                shapes,
                numerals,
                round,
                notch,
                dashed,
                shoulder,
                antigravity,
                omp,
            })
        }
    }
}

impl Renderer {
    /// Fills one shoulder with the current brush. A negative width mirrors it.
    pub(super) fn shoulder(&self, x: f32, width: f32, height: f32) {
        let mut previous = Default::default();
        // SAFETY: The geometry, brush and context share one factory. The transform is
        // restored before returning.
        unsafe {
            self.target.GetTransform(&mut previous);
            let mut transform = previous;
            transform.M11 = width;
            transform.M22 = height;
            transform.M31 = x;
            self.target.SetTransform(&transform);
            self.target
                .FillGeometry(&self.icons.shoulder, &self.brush, None);
            self.target.SetTransform(&previous);
        }
    }

    /// Writes a number with a round pen. The place, the size of one step and the width of the pen
    /// are in DIP.
    pub(super) fn numeral(
        &self,
        digit: u32,
        [x, y]: [f32; 2],
        step: f32,
        pen: f32,
        (ink, alpha): (u32, f32),
    ) {
        let mut previous = Default::default();
        // SAFETY: The geometry, brush and context share one factory. The transform is restored
        // before returning.
        unsafe {
            self.target.GetTransform(&mut previous);
            let mut transform = previous;
            transform.M11 *= step;
            transform.M12 *= step;
            transform.M21 *= step;
            transform.M22 *= step;
            transform.M31 += x * previous.M11 + y * previous.M21;
            transform.M32 += x * previous.M12 + y * previous.M22;
            self.target.SetTransform(&transform);
            self.brush.SetColor(&self.paint(ink, alpha));
            let shape = &self.icons.numerals[digit as usize];
            self.target
                .DrawGeometry(shape, &self.brush, pen / step, &self.icons.round);
            self.target.SetTransform(&previous);
        }
    }

    /// Draws an icon centered on a point. Agent marks use their SVG colors outside high contrast.
    pub(super) fn icon(&self, icon: Icon, at: [f32; 2], size: f32, ink: u32, alpha: f32) {
        if self.contrast.is_none()
            && matches!(
                icon,
                Icon::Claude | Icon::Codex | Icon::Antigravity | Icon::Omp
            )
        {
            self.brand_icon(icon, at, size, alpha);
            return;
        }
        self.outlined(icon, at, size, ink, alpha, [icon.filled(), icon.stroked()]);
    }

    fn brand_icon(&self, icon: Icon, [x, y]: [f32; 2], size: f32, alpha: f32) {
        let shape = &self.icons.shapes[icon as usize];
        let mut previous = Default::default();
        // SAFETY: Geometries, brushes and context share one factory. The transform is restored.
        unsafe {
            self.target.GetTransform(&mut previous);
            let scale = size / 24.0;
            let mut transform = previous;
            transform.M11 *= scale;
            transform.M22 *= scale;
            transform.M31 += x - size / 2.0;
            transform.M32 += y - size / 2.0;
            self.target.SetTransform(&transform);
            match icon {
                Icon::Claude => {
                    self.brush.SetColor(&with_alpha(0xd97757, alpha));
                    self.target.FillGeometry(shape, &self.brush, None);
                }
                Icon::Codex => {
                    self.brush.SetColor(&with_alpha(self.tone(WHITE), alpha));
                    self.target.FillGeometry(shape, &self.brush, None);
                }
                Icon::Antigravity => {
                    self.brush.SetColor(&with_alpha(0x3186ff, alpha));
                    self.target.FillGeometry(shape, &self.brush, None);
                    for layer in &self.icons.antigravity {
                        layer.SetOpacity(alpha);
                        self.target.FillGeometry(shape, layer, None);
                    }
                }
                Icon::Omp => {
                    self.icons.omp.SetOpacity(alpha);
                    self.target.FillGeometry(shape, &self.icons.omp, None);
                }
                _ => {}
            }
            self.target.SetTransform(&previous);
        }
    }

    /// Fills the area of an icon, without its line.
    pub(super) fn shape(&self, icon: Icon, at: [f32; 2], size: f32, ink: u32, alpha: f32) {
        self.outlined(icon, at, size, ink, alpha, [true, false]);
    }

    /// The area (0) or the line (1) of an icon, prepared once for all sizes.
    fn ready(
        &self,
        icon: Icon,
        part: usize,
    ) -> Option<(ID2D1DeviceContext1, ID2D1GeometryRealization)> {
        /// Fine enough for the largest cloud on a screen at 250%.
        const TOLERANCE: f32 = 0.008;
        let context: ID2D1DeviceContext1 = self.target.cast().ok()?;
        let mut ready = self.icons.ready.borrow_mut();
        let slot = &mut ready[icon as usize][part];
        if slot.is_none() {
            let shape = &self.icons.shapes[icon as usize];
            // SAFETY: The geometry and the context share one factory.
            *slot = unsafe {
                if part == 0 {
                    context.CreateFilledGeometryRealization(shape, TOLERANCE)
                } else {
                    let round = &self.icons.round;
                    context.CreateStrokedGeometryRealization(shape, TOLERANCE, 1.9, round)
                }
            }
            .ok();
        }
        slot.clone().map(|ready| (context, ready))
    }

    fn outlined(
        &self,
        icon: Icon,
        [x, y]: [f32; 2],
        size: f32,
        ink: u32,
        alpha: f32,
        [fill, line]: [bool; 2],
    ) {
        let shape = &self.icons.shapes[icon as usize];
        let mut previous = Default::default();
        // SAFETY: The geometry, brush and context share one factory. The transform is
        // restored before returning.
        unsafe {
            self.target.GetTransform(&mut previous);
            let scale = size / 24.0;
            let [x, y] = [x - size / 2.0, y - size / 2.0];
            let mut transform = previous;
            transform.M11 *= scale;
            transform.M12 *= scale;
            transform.M21 *= scale;
            transform.M22 *= scale;
            transform.M31 += x * previous.M11 + y * previous.M21;
            transform.M32 += x * previous.M12 + y * previous.M22;
            self.target.SetTransform(&transform);
            self.brush.SetColor(&self.paint(ink, alpha));
            for (part, wanted) in [fill, line].into_iter().enumerate() {
                if !wanted {
                    continue;
                }
                if let Some((context, ready)) = self.ready(icon, part) {
                    context.DrawGeometryRealization(&ready, &self.brush);
                } else if part == 0 {
                    self.target.FillGeometry(shape, &self.brush, None);
                } else {
                    self.target
                        .DrawGeometry(shape, &self.brush, 1.9, &self.icons.round);
                }
            }
            self.target.SetTransform(&previous);
        }
    }
}
