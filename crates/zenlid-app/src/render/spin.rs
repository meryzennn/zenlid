//! Rings and equalizer bars that keep moving while the panel itself stays still.
//!
//! In a settled view the compositor animates them at the display's refresh rate, without a
//! single frame from this process. During a transition they are painted into the frame
//! instead, at the same phase, so they follow the content they belong to.

use super::*;
use std::{
    cell::{Cell, RefCell},
    f32::consts::PI,
    time::Instant,
};

const TRACK: u32 = 0x414145;
const TURN: f32 = 1.6;
/// One bar goes up and down in twice this time.
const BEAT: f32 = 0.62;
const BARS: [f32; 5] = [6.0, 13.0, 18.0, 10.0, 5.0];
const BAR: f32 = 2.45;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Ring { radius: f32, color: u32 },
    Bar { index: usize, color: u32 },
}

struct Sprite {
    kind: Kind,
    /// Center in window pixels.
    at: (f32, f32),
    dpi: u32,
    /// Half the size of the texture in pixels.
    half: (f32, f32),
    visual: IDCompositionVisual,
}

pub(super) struct Spinner {
    epoch: Instant,
    now: Cell<Instant>,
    animate: Cell<bool>,
    settled: Cell<bool>,
    wanted: RefCell<Vec<(Kind, (f32, f32))>>,
    shown: Vec<Sprite>,
    quarter: ID2D1PathGeometry,
}

fn stroke(radius: f32) -> f32 {
    (radius * 0.23).max(2.0)
}

fn beat(seconds: f32, index: usize) -> f32 {
    0.66 - 0.34 * (PI * (seconds + 0.21 * index as f32) / BEAT).cos()
}

impl Spinner {
    pub(super) fn new(target: &ID2D1DeviceContext) -> Result<Self> {
        let point = |x, y| {
            let mut p = D2D1_ELLIPSE::default().point;
            p.X = x;
            p.Y = y;
            p
        };
        // SAFETY: The context's factory owns the geometry, whose sink gets one closed figure.
        let quarter = unsafe {
            let shape = target.GetFactory()?.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.BeginFigure(point(0.0, -1.0), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: point(1.0, 0.0),
                size: D2D_SIZE_F {
                    width: 1.0,
                    height: 1.0,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            shape
        };
        let now = Instant::now();
        Ok(Self {
            epoch: now,
            now: Cell::new(now),
            animate: Cell::new(false),
            settled: Cell::new(false),
            wanted: RefCell::default(),
            shown: Vec::new(),
            quarter,
        })
    }

    pub(super) fn begin(&self, now: Instant, animate: bool, settled: bool) {
        self.now.set(now);
        self.animate.set(animate);
        self.settled.set(settled);
        self.wanted.borrow_mut().clear();
    }

    fn seconds(&self, now: Instant) -> f32 {
        // Both periods divide this interval, which keeps the phase exact for days.
        (now.saturating_duration_since(self.epoch).as_secs_f64() % (1.6 * 31.0)) as f32
    }
}

impl Renderer {
    pub fn ring_active(&self) -> bool {
        self.spinner
            .shown
            .iter()
            .any(|s| matches!(s.kind, Kind::Ring { .. }))
    }

    fn accent(&self, color: u32) -> u32 {
        self.contrast.map_or(self.tone(color), |c| c.selection)
    }

    /// The Zenlid ring. Its quarter turns while `spin` is set and animations are on.
    pub(super) fn ring(&self, center: [f32; 2], radius: f32, color: u32, spin: bool) {
        self.ring_inner(center, radius, color, spin, true);
    }

    /// A spinning ring without the center dot, leaving room for an agent icon inside.
    pub(super) fn orbit(&self, center: [f32; 2], radius: f32, color: u32, spin: bool) {
        self.ring_inner(center, radius, color, spin, false);
    }

    fn ring_inner(&self, [x, y]: [f32; 2], radius: f32, color: u32, spin: bool, show_dot: bool) {
        let color = self.tone(color);
        let mut circle = D2D1_ELLIPSE {
            radiusX: radius,
            radiusY: radius,
            ..Default::default()
        };
        circle.point.X = x;
        circle.point.Y = y;
        // SAFETY: The current batch and brush belong to this context.
        unsafe {
            self.brush.SetColor(&self.paint(self.ink(TRACK), 1.0));
            self.target
                .DrawEllipse(&circle, &self.brush, stroke(radius), None);
        }
        if show_dot {
            let dot = radius * 0.3;
            self.fill_card(
                [x - dot, y - dot, x + dot, y + dot],
                dot,
                self.ink(color),
                1.0,
            );
        }
        let s = &self.spinner;
        if !spin || !s.animate.get() {
            self.quarter([x, y], radius, color, 0.0);
        } else if s.settled.get() {
            self.want(Kind::Ring { radius, color }, x, y);
        } else {
            let turn = s.seconds(s.now.get()) / TURN;
            self.quarter([x, y], radius, color, turn.fract() * 2.0 * PI);
        }
    }

    fn quarter(&self, [x, y]: [f32; 2], radius: f32, color: u32, angle: f32) {
        let (sin, cos) = angle.sin_cos();
        let mut previous = Default::default();
        // SAFETY: The geometry and context share a factory. The transform is restored.
        unsafe {
            self.target.GetTransform(&mut previous);
            let mut transform = previous;
            transform.M11 = cos * radius;
            transform.M12 = sin * radius;
            transform.M21 = -sin * radius;
            transform.M22 = cos * radius;
            transform.M31 += x;
            transform.M32 += y;
            self.target.SetTransform(&transform);
            self.brush.SetColor(&super::color(self.accent(color)));
            self.target.DrawGeometry(
                &self.spinner.quarter,
                &self.brush,
                stroke(radius) / radius,
                self.icons.round(),
            );
            self.target.SetTransform(&previous);
        }
    }

    /// Five bars that dance while something plays, from their left center.
    pub(super) fn equalizer(&self, [x, y]: [f32; 2], color: u32, playing: bool) {
        let s = &self.spinner;
        for (index, height) in BARS.into_iter().enumerate() {
            let left = x + 4.0 * index as f32;
            let half = if !playing {
                1.5
            } else if !s.animate.get() {
                height * 0.33
            } else if s.settled.get() {
                self.want(Kind::Bar { index, color }, left + BAR / 2.0, y);
                continue;
            } else {
                height / 2.0 * beat(s.seconds(s.now.get()), index)
            };
            self.fill_card(
                [left, y - half, left + BAR, y + half],
                1.2,
                self.ink(color),
                1.0,
            );
        }
    }

    fn want(&self, kind: Kind, x: f32, y: f32) {
        let mut transform = Default::default();
        // SAFETY: The context fills the matrix before it is read.
        unsafe { self.target.GetTransform(&mut transform) };
        let scale = self.dpi as f32 / 96.0;
        let at = ((x + transform.M31) * scale, (y + transform.M32) * scale);
        self.spinner.wanted.borrow_mut().push((kind, at));
    }

    /// Match the compositor's sprites to the frame that was just drawn.
    pub(super) fn sync_sprites(&mut self) -> Result<()> {
        let wanted = self.spinner.wanted.take();
        let mut changed = false;
        for (index, (kind, at)) in wanted.iter().copied().enumerate() {
            let dpi = self.dpi;
            let keep = self
                .spinner
                .shown
                .get(index)
                .is_some_and(|s| s.kind == kind && s.dpi == dpi);
            if !keep {
                self.drop_sprites(index)?;
                let sprite = self.create_sprite(kind)?;
                self.spinner.shown.push(sprite);
                changed = true;
            }
            let sprite = &mut self.spinner.shown[index];
            if sprite.at != at {
                sprite.at = at;
                changed = true;
                // SAFETY: The visual is live and owned by this renderer's device.
                unsafe {
                    sprite.visual.SetOffsetX2(at.0 - sprite.half.0)?;
                    sprite.visual.SetOffsetY2(at.1 - sprite.half.1)?;
                }
            }
        }
        if self.spinner.shown.len() > wanted.len() {
            self.drop_sprites(wanted.len())?;
            changed = true;
        }
        self.spinner.wanted.replace(wanted);
        if changed {
            // SAFETY: Publishes this device's pending changes in one step.
            unsafe { self.composition.Commit()? };
        }
        Ok(())
    }

    fn drop_sprites(&mut self, from: usize) -> Result<()> {
        for sprite in self.spinner.shown.drain(from..) {
            // SAFETY: Each sprite is a child of this root on the same device.
            unsafe { self.root.RemoveVisual(&sprite.visual)? };
        }
        Ok(())
    }

    pub fn hide_ring(&mut self) -> Result<()> {
        if self.spinner.shown.is_empty() {
            return Ok(());
        }
        self.drop_sprites(0)?;
        // SAFETY: Publishes the removals on this renderer's device.
        unsafe { self.composition.Commit() }
    }

    fn create_sprite(&self, kind: Kind) -> Result<Sprite> {
        let scale = self.dpi as f32 / 96.0;
        let (w, h) = match kind {
            Kind::Ring { radius, .. } => {
                let edge = 2.0 * radius + stroke(radius) + 1.0;
                (edge, edge)
            }
            Kind::Bar { index, .. } => (BAR + 1.0, BARS[index] + 1.0),
        };
        let (w, h) = ((w * scale).ceil(), (h * scale).ceil());
        let half = (w / 2.0, h / 2.0);
        // SAFETY: The surface, visual, transforms and animations belong to this device. No
        // Direct2D batch is active while the texture is painted.
        unsafe {
            let visual = self.composition.CreateVisual()?;
            let surface = self.composition.CreateSurface(
                w as u32,
                h as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let mut offset = POINT::default();
            let buffer: IDXGISurface = surface.BeginDraw(None, &mut offset)?;
            let center = [offset.x as f32 + half.0, offset.y as f32 + half.1];
            let bounds = [
                offset.x as f32,
                offset.y as f32,
                offset.x as f32 + w,
                offset.y as f32 + h,
            ];
            let painted = self.paint_texture(&buffer, bounds, |r| match kind {
                Kind::Ring { radius, color } => {
                    r.nudge(center[0], center[1]);
                    r.scaled_quarter(radius, scale, color);
                    r.nudge(-center[0], -center[1]);
                }
                Kind::Bar { index, color } => {
                    let (w, h) = (BAR * scale / 2.0, BARS[index] * scale / 2.0);
                    let [x, y] = center;
                    r.fill_card([x - w, y - h, x + w, y + h], w, r.ink(color), 1.0);
                }
            });
            drop(buffer);
            let finished = surface.EndDraw();
            painted?;
            finished?;
            visual.SetContent(&surface)?;
            visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;
            let animation = self.composition.CreateAnimation()?;
            let seconds = self.spinner.seconds(Instant::now());
            match kind {
                Kind::Ring { .. } => {
                    let start = (seconds / TURN).fract() * 360.0;
                    animation.AddCubic(0.0, start, 360.0 / TURN, 0.0, 0.0)?;
                    animation.AddRepeat(f64::from(TURN), f64::from(TURN))?;
                    let turn = self.composition.CreateRotateTransform()?;
                    turn.SetCenterX2(half.0)?;
                    turn.SetCenterY2(half.1)?;
                    turn.SetAngle(&animation)?;
                    visual.SetTransform(&turn)?;
                }
                Kind::Bar { index, .. } => {
                    let phase = 180.0 * (seconds + 0.21 * index as f32) / BEAT - 90.0;
                    animation.AddSinusoidal(0.0, 0.66, 0.34, 0.5 / BEAT, phase % 360.0)?;
                    let stretch = self.composition.CreateScaleTransform()?;
                    stretch.SetCenterY2(half.1)?;
                    stretch.SetScaleX2(1.0)?;
                    stretch.SetScaleY(&animation)?;
                    visual.SetTransform(&stretch)?;
                }
            }
            self.root.AddVisual(&visual, true, None)?;
            Ok(Sprite {
                kind,
                at: (f32::NAN, f32::NAN),
                dpi: self.dpi,
                half,
                visual,
            })
        }
    }

    fn scaled_quarter(&self, radius: f32, scale: f32, color: u32) {
        // The texture works in pixels, so the stroke has to keep its DIP proportions.
        let mut previous = Default::default();
        // SAFETY: Same objects as `quarter`, with the transform restored afterwards.
        unsafe {
            self.target.GetTransform(&mut previous);
            let mut transform = previous;
            transform.M11 = radius * scale;
            transform.M22 = radius * scale;
            self.target.SetTransform(&transform);
            self.brush.SetColor(&super::color(self.accent(color)));
            self.target.DrawGeometry(
                &self.spinner.quarter,
                &self.brush,
                stroke(radius) / radius,
                self.icons.round(),
            );
            self.target.SetTransform(&previous);
        }
    }

    fn paint_texture(
        &self,
        buffer: &IDXGISurface,
        bounds: [f32; 4],
        paint: impl FnOnce(&Self),
    ) -> Result<()> {
        // SAFETY: The composition update owns only the returned tile, which may share an
        // atlas. Clip the clear and restore the swap-chain target before EndDraw.
        unsafe {
            let previous = self.target.GetTarget()?;
            bind_surface(&self.target, buffer)?;
            self.target.SetDpi(96.0, 96.0);
            self.target.BeginDraw();
            self.target
                .PushAxisAlignedClip(&rect(bounds), D2D1_ANTIALIAS_MODE_ALIASED);
            self.target.Clear(None);
            paint(self);
            self.target.PopAxisAlignedClip();
            let result = self.target.EndDraw(None, None);
            self.target.SetTarget(&previous);
            self.target.SetDpi(self.dpi as f32, self.dpi as f32);
            result
        }
    }
}
