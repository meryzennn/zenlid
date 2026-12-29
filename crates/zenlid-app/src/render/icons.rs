//! Direct2D geometries for the shared icons, built once per factory.

use super::*;
use Step::{Arc, Close, Line, Move};
pub(super) use zenlid_core::icons::Icon;
use zenlid_core::icons::{ALL, Step};

pub(super) struct Icons {
    shapes: Vec<ID2D1PathGeometry>,
    round: ID2D1StrokeStyle,
    dashed: ID2D1StrokeStyle,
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
            })
        }
    }
}

impl Renderer {
    /// Draws an icon centered on a point. `ink` is used as is, also in high contrast.
    pub(super) fn icon(&self, icon: Icon, [x, y]: [f32; 2], size: f32, ink: u32, alpha: f32) {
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
            if icon.filled() {
                self.target.FillGeometry(shape, &self.brush, None);
            }
            self.target
                .DrawGeometry(shape, &self.brush, 1.9, &self.icons.round);
            self.target.SetTransform(&previous);
        }
    }
}
