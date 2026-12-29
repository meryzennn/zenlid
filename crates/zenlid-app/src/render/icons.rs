//! Direct2D geometries for the shared icons, built once per factory.

use super::*;
use Step::{Arc, Close, Cubic, Line, Move};
pub(super) use zenlid_core::icons::Icon;
use zenlid_core::icons::{ALL, Step};

pub(super) struct Icons {
    shapes: Vec<ID2D1PathGeometry>,
    round: ID2D1StrokeStyle,
    dashed: ID2D1StrokeStyle,
    /// The curve between the edge of the screen and the notch, in a unit square.
    shoulder: ID2D1PathGeometry,
    /// The visible arc of a shoulder, without the filled shape’s internal edges.
    shoulder_edge: ID2D1PathGeometry,
}

impl Icons {
    pub(super) fn round(&self) -> &ID2D1StrokeStyle {
        &self.round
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
                let shape = factory.CreatePathGeometry()?;
                let sink = shape.Open()?;
                sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
                let mut open = false;
                for step in icon.steps().iter().copied().flatten() {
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
                shapes.push(shape);
            }
            let shoulder = factory.CreatePathGeometry()?;
            let sink = shoulder.Open()?;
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
            let shoulder_edge = factory.CreatePathGeometry()?;
            let sink = shoulder_edge.Open()?;
            sink.BeginFigure(point(1.0, 1.0), D2D1_FIGURE_BEGIN_HOLLOW);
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
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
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
            Ok(Self {
                shapes,
                round,
                dashed,
                shoulder,
                shoulder_edge,
            })
        }
    }
}

impl Renderer {
    /// Strokes only the visible curve of one shoulder with the current brush.
    pub(super) fn shoulder_outline(&self, x: f32, width: f32, height: f32) {
        let mut previous = Default::default();
        // SAFETY: The geometry, brush and context share one factory. The transform is restored.
        unsafe {
            self.target.GetTransform(&mut previous);
            let mut transform = previous;
            transform.M11 = width;
            transform.M22 = height;
            transform.M31 = x;
            self.target.SetTransform(&transform);
            self.target.DrawGeometry(
                &self.icons.shoulder_edge,
                &self.brush,
                1.0,
                Some(self.icons.round()),
            );
            self.target.SetTransform(&previous);
        }
    }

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

    /// Draws an icon centered on a point. `ink` is used as is, also in high contrast.
    pub(super) fn icon(&self, icon: Icon, at: [f32; 2], size: f32, ink: u32, alpha: f32) {
        self.outlined(icon, at, size, ink, alpha, [icon.filled(), icon.stroked()]);
    }

    /// Fills the area of an icon, without its line.
    pub(super) fn shape(&self, icon: Icon, at: [f32; 2], size: f32, ink: u32, alpha: f32) {
        self.outlined(icon, at, size, ink, alpha, [true, false]);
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
            let mut transform = previous;
            transform.M11 *= scale;
            transform.M22 *= scale;
            transform.M31 += x - size / 2.0;
            transform.M32 += y - size / 2.0;
            self.target.SetTransform(&transform);
            self.brush.SetColor(&with_alpha(ink, alpha));
            if fill {
                self.target.FillGeometry(shape, &self.brush, None);
            }
            if line {
                self.target
                    .DrawGeometry(shape, &self.brush, 1.9, &self.icons.round);
            }
            self.target.SetTransform(&previous);
        }
    }
}
