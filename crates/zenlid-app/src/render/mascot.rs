//! Zenlid falls asleep before the notch leaves the screen.

use super::{r#type::Anchor::Middle, *};

const LIGHT: u32 = 0xffc071;
const DEEP: u32 = 0xf27a22;
const INK: u32 = 0x3a1a06;

/// Smooth progress from 0 to 1 between two moments in seconds.
fn between(t: f32, from: f32, to: f32) -> f32 {
    let t = ((t - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Renderer {
    pub(super) fn mascot(&self, v: &View<'_>) {
        let t = v.farewell.map_or(1.0, |start| {
            v.now.saturating_duration_since(start).as_secs_f32()
        });
        let arrive = between(t, 0.04, 0.34);
        // The face nods once while it falls asleep.
        let nod = 2.0 * (between(t, 0.5, 0.8) - between(t, 0.8, 1.1));
        let half = 18.0 * (0.72 + 0.28 * arrive);
        let [x, y] = [64.0, 28.0 + nod + 5.0 * (1.0 - arrive)];
        self.faded(arrive, |s| {
            let face = [x - half, y - half, x + half, y + half];
            s.fill_card(face, half * 0.52, DEEP, 1.0);
            let shine = [x - half, y - half, x + half, y + half * 0.86];
            s.fill_card(shine, half * 0.52, 0xff9a3c, 1.0);
            let gleam = [
                x - half * 0.8,
                y - half * 0.93,
                x + half * 0.8,
                y - half * 0.1,
            ];
            s.fill_card(gleam, half * 0.4, LIGHT, 0.32);
            // The notch that gives the face its name.
            let notch = [
                x - half * 0.36,
                y - half - 1.0,
                x + half * 0.36,
                y - half * 0.62,
            ];
            s.fill_card(notch, half * 0.17, 0, 1.0);
            s.eyes([x, y + half * 0.12], half, between(t, 0.42, 0.72));
        });
        for (start, size, dx) in [(0.72, 9.0, 27.0), (0.9, 11.0, 34.0), (1.08, 13.0, 42.0)] {
            let rise = between(t, start, start + 0.5);
            self.faded(rise, |s| {
                let at = [x + dx, y + 2.0 - (dx - 20.0) * 0.55 - 4.0 * rise];
                s.write(at, 20.0, "z", (size, 700, LIGHT), Middle);
            });
        }
    }

    /// Open eyes are tall. They close into two bows that hang down.
    fn eyes(&self, [x, y]: [f32; 2], half: f32, closed: f32) {
        let wide = half * 0.17;
        for side in [-1.0, 1.0] {
            let x = x + side * half * 0.4;
            if closed < 0.85 {
                let tall = half * 0.27 * (1.0 - closed);
                let eye = [x - wide, y - tall, x + wide, y + tall];
                self.fill_card(eye, wide.min(tall), INK, 1.0);
                continue;
            }
            let point = |angle: f32| {
                let mut p = D2D1_ELLIPSE::default().point;
                p.X = x - half * 0.23 * angle.cos();
                p.Y = y + half * 0.15 * angle.sin();
                p
            };
            // SAFETY: The current batch, brush and stroke style belong to this context.
            unsafe {
                self.brush.SetColor(&color(INK));
                for step in 0..8 {
                    let [from, to] =
                        [step, step + 1].map(|i| i as f32 * std::f32::consts::PI / 8.0);
                    let stroke = half * 0.13;
                    let round = self.icons.round();
                    self.target
                        .DrawLine(point(from), point(to), &self.brush, stroke, round);
                }
            }
        }
    }
}
