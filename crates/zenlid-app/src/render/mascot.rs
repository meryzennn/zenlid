//! Zenlid itself: it shows what is going on, and falls asleep before the notch leaves.

use super::{r#type::Anchor::Middle, *};
use crate::dashboard::Dashboard;
use std::f32::consts::{PI, TAU};
use zenlid_core::{
    Notice, SessionNotice,
    pomodoro::Phase,
    timer::Mode,
    weather::{Sky, condition},
};

const LIGHT: u32 = 0xffc071;
const DEEP: u32 = 0xff7e29;
/// The colors of the logo.
const TOP: u32 = 0xffc46b;
const BOTTOM: u32 = 0xff6a1a;
const INK: u32 = 0x1a1512;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Calm,
    Asleep,
    /// It wears headphones and nods.
    Music,
    /// It types while an agent works.
    Working,
    /// Someone has to answer an agent.
    Waving,
    Happy,
    Worried,
    /// A focus session with its hourglass.
    Focus,
    Rain,
    Sunny,
    Cold,
    /// The PC runs hot.
    Hot,
    Prayer,
}

impl Mood {
    /// The one thing that matters most right now.
    pub fn of(d: &Dashboard, now: i64) -> Self {
        if !d.config.display.moods {
            return Self::Calm;
        }
        if let Some(notice) = &d.notice {
            return match notice {
                Notice::Session(SessionNotice::Permission { .. }) => Self::Waving,
                Notice::Session(SessionNotice::Failed { .. }) => Self::Worried,
                Notice::Session(SessionNotice::Done { .. }) | Notice::Timer(_) => Self::Happy,
                Notice::Prayer(_) => Self::Prayer,
                Notice::Limit(_) => Self::Worried,
            };
        }
        let focusing = d.timer.mode() == Mode::Focus && d.timer.pomodoro().phase() == Phase::Focus;
        if d.praying(now) {
            Self::Prayer
        } else if d.system.hot() && d.page_enabled(Page::System) {
            Self::Hot
        } else if d.page_enabled(Page::Agents) && d.working_rows().next().is_some() {
            Self::Working
        } else if d.timing() && focusing {
            Self::Focus
        } else if d.page_enabled(Page::Music) && d.audio.playing {
            Self::Music
        } else {
            Self::from_sky(d, now)
        }
    }

    fn from_sky(d: &Dashboard, now: i64) -> Self {
        let night = crate::clock::local_time(now).is_some_and(|at| !(6..23).contains(&at.wHour));
        let weather = d.weather.as_ref();
        let recent = weather.filter(|w| d.page_enabled(Page::Weather) && now - w.at < 3 * 3600);
        match recent.map(|w| (condition(w.code).0, w.day)) {
            _ if night => Self::Asleep,
            Some((Sky::Rain | Sky::Storm, _)) => Self::Rain,
            Some((Sky::Snow, _)) => Self::Cold,
            Some((Sky::Clear, true)) => Self::Sunny,
            _ => Self::Calm,
        }
    }

    /// Without movement, a redraw now and then for a blink is enough.
    pub fn moves(self) -> bool {
        !matches!(self, Self::Calm | Self::Sunny)
    }
}

/// Smooth progress from 0 to 1 between two moments in seconds.
fn between(t: f32, from: f32, to: f32) -> f32 {
    let t = ((t - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the eyes are closed. They blink every few seconds.
fn blink(t: f32) -> f32 {
    let t = t % 4.3;
    between(t, 3.9, 3.98) - between(t, 4.04, 4.14)
}

fn round(center: [f32; 2], half: [f32; 2]) -> [f32; 4] {
    let ([x, y], [w, h]) = (center, half);
    [x - w, y - h, x + w, y + h]
}

/// The point type of Direct2D has no name in the crate that the app uses.
macro_rules! spot {
    ($at:expr) => {{
        let mut point = D2D1_ELLIPSE::default().point;
        [point.X, point.Y] = $at;
        point
    }};
}

impl Renderer {
    /// The goodbye.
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
            s.face([x, y], half);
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

    /// The face with everything that belongs to a mood. `half` is half its size, `t` seconds.
    pub(super) fn buddy(&self, [x, y]: [f32; 2], half: f32, mood: Mood, t: f32) {
        let u = |part: f32| part * half;
        // One beat for the headphones and one step of typing.
        let beat = (t * TAU * 0.95).sin();
        let y = y + match mood {
            Mood::Music => u(0.1) * beat.abs(),
            Mood::Happy => {
                // Three jumps, each lower than the one before.
                let jump = (t / 0.42).min(3.0);
                -u(0.42) * (PI * jump.fract()).sin() * (1.0 - jump / 3.4)
            }
            Mood::Asleep => u(0.05) * (t * TAU * 0.25).sin(),
            _ => 0.0,
        };
        let x = x + match mood {
            Mood::Music => u(0.06) * (t * TAU * 0.475).sin(),
            Mood::Worried | Mood::Cold => u(0.03) * (t * TAU * 6.0).sin() * (0.5 + 0.5 * beat),
            _ => 0.0,
        };
        if mood == Mood::Music {
            self.bend(
                [x, y - u(0.1)],
                [u(1.08), u(1.14)],
                [PI, TAU],
                u(0.17),
                0xdfe3ea,
            );
        }
        if mood == Mood::Rain {
            self.umbrella([x, y - u(0.82)], half);
        }
        self.face([x, y], half);
        let eyes = [x, y + u(0.12)];
        match mood {
            Mood::Asleep | Mood::Prayer => self.eyes(eyes, half, 1.0),
            Mood::Happy => self.smile(eyes, half),
            Mood::Waving => {
                // It wakes up from the face of the logo.
                let closed = 1.0 - between(t, 0.7, 0.95);
                if closed > 0.85 {
                    self.eyes(eyes, half, 1.0);
                } else {
                    let tall = 0.29 * (1.0 + 0.1 * beat) * (1.0 - closed);
                    self.open_eyes(eyes, half, [0.16, tall], [0.0, 0.0]);
                }
            }
            Mood::Working => {
                // It reads from left to right, and then jumps back.
                let read = (t * 0.7).fract();
                let look = [0.2 * (read / 0.85).min(1.0) - 0.1, 0.08];
                self.open_eyes(eyes, half, [0.16, 0.2 * (1.0 - blink(t))], look);
            }
            Mood::Hot => self.open_eyes(eyes, half, [0.17, 0.12], [0.0, 0.05]),
            Mood::Sunny => {}
            _ => {
                // A glance to one side now and then.
                let look = 0.09 * (between(t % 9.0, 5.0, 5.2) - between(t % 9.0, 6.4, 6.6));
                self.open_eyes(eyes, half, [0.17, 0.27 * (1.0 - blink(t))], [look, 0.0]);
            }
        }
        self.props([x, y], half, mood, t);
    }

    fn props(&self, [x, y]: [f32; 2], half: f32, mood: Mood, t: f32) {
        let u = |part: f32| part * half;
        let paw = |at: [f32; 2]| {
            self.blob(round(at, [u(0.27), u(0.23)]), u(0.2), LIGHT, 1.0);
        };
        match mood {
            Mood::Music => {
                for side in [-1.0, 1.0] {
                    let pad = round([x + side * u(1.02), y + u(0.12)], [u(0.21), u(0.36)]);
                    self.blob(pad, u(0.18), 0x5b8cff, 1.0);
                }
            }
            Mood::Working => {
                let keys = round([x, y + u(0.98)], [u(0.86), u(0.16)]);
                self.blob(keys, u(0.1), 0xb9c1d0, 1.0);
                for (side, phase) in [(-1.0, 0.0), (1.0, 0.5)] {
                    let press = (TAU * (t * 3.2 + phase)).sin().max(0.0);
                    paw([x + side * u(0.42), y + u(0.8) - u(0.2) * press]);
                }
            }
            Mood::Waving => {
                // The hand comes up once it is awake.
                let up = between(t, 0.85, 1.15);
                if up == 0.0 {
                    return;
                }
                let swing = 0.35 * (t * TAU * 1.7).sin();
                let low = 0.7 * (1.0 - up);
                let at = [
                    x + u(1.12) + u(0.3) * swing,
                    y - u(0.5 - low) - u(0.12) * swing.abs(),
                ];
                self.line([[x + u(0.86), y + u(0.2)], at], u(0.3), DEEP);
                paw(at);
            }
            Mood::Happy => {
                for side in [-1.0, 1.0] {
                    let cheek = round([x + side * u(0.62), y + u(0.42)], [u(0.16), u(0.1)]);
                    self.blob(cheek, u(0.1), 0xff6b5e, 0.75);
                }
            }
            Mood::Worried => {
                let mouth = [x, y + u(0.78)];
                self.bend(mouth, [u(0.2), u(0.16)], [PI, TAU], u(0.1), INK);
                self.drop([x + u(0.72), y - u(0.34)], u(0.17));
            }
            Mood::Focus => self.hourglass([x + u(0.98), y + u(0.5)], half, t),
            Mood::Rain => {
                self.line(
                    [[x + u(1.02), y - u(0.8)], [x + u(1.02), y + u(0.5)]],
                    u(0.11),
                    0xdfe3ea,
                );
                paw([x + u(1.0), y + u(0.42)]);
                for (dx, phase) in [(-1.5, 0.0), (1.55, 0.45), (-1.25, 0.7)] {
                    let fall = (t * 1.3 + phase).fract();
                    let top = [x + u(dx), y - u(0.7) + u(1.5) * fall];
                    self.line(
                        [top, [top[0] - u(0.05), top[1] + u(0.24)]],
                        u(0.09),
                        0x7cc4ff,
                    );
                }
            }
            Mood::Sunny => {
                for side in [-1.0, 1.0] {
                    let glass = round([x + side * u(0.4), y + u(0.12)], [u(0.33), u(0.24)]);
                    self.blob(glass, u(0.16), 0x17171c, 1.0);
                    let shine = [x + side * u(0.4) - u(0.12), y + u(0.05)];
                    self.blob(round(shine, [u(0.09), u(0.05)]), u(0.05), WHITE, 0.55);
                }
                let y = y + u(0.04);
                self.line([[x - u(0.98), y], [x + u(0.98), y]], u(0.09), 0x17171c);
            }
            Mood::Cold => {
                let scarf = round([x, y + u(0.84)], [u(0.9), u(0.2)]);
                self.blob(scarf, u(0.18), 0xe5484d, 1.0);
                let tail = round([x + u(0.5), y + u(1.1)], [u(0.17), u(0.28)]);
                self.blob(tail, u(0.1), 0xc93a40, 1.0);
            }
            Mood::Hot => {
                for (dx, phase) in [(0.74, 0.0), (-0.78, 0.5)] {
                    let run = (t * 0.55 + phase).fract();
                    self.faded(1.0 - between(run, 0.75, 1.0), |s| {
                        s.drop([x + u(dx), y - u(0.55) + u(1.0) * run], u(0.17));
                    });
                }
            }
            Mood::Prayer => {
                // A black cap needs a lighter edge on a black notch.
                let cap = round([x, y - u(0.84)], [u(0.72), u(0.36)]);
                self.blob(cap, u(0.16), 0x4d5566, 1.0);
                let inner = [cap[0] + u(0.07), cap[1] + u(0.07), cap[2] - u(0.07), cap[3]];
                self.blob(inner, u(0.12), 0x20242e, 1.0);
                for side in [-1.0, 1.0] {
                    let hand = round([x + side * u(0.15), y + u(0.74)], [u(0.15), u(0.3)]);
                    self.blob(hand, u(0.15), LIGHT, 1.0);
                }
            }
            Mood::Asleep => {
                let rise = (t * 0.4).fract();
                self.faded(1.0 - between(rise, 0.6, 1.0), |s| {
                    let at = [x + u(1.05 + 0.3 * rise), y - u(0.5 + 0.5 * rise)];
                    s.write(at, 20.0, "z", (u(0.8), 700, LIGHT), Middle);
                });
            }
            Mood::Calm => {}
        }
    }

    /// Its own colors stay the same in every theme.
    fn blob(&self, bounds: [f32; 4], radius: f32, ink: u32, alpha: f32) {
        self.fill_card(bounds, radius, ink | SOLID, alpha);
    }

    /// The logo: a gradient, and the notch that gives the face its name.
    fn face(&self, [x, y]: [f32; 2], half: f32) {
        let face = [x - half, y - half, x + half, y + half];
        let ends = [[x, y - half], [x, y + half]];
        self.shade(face, half * 0.49, ends, [(TOP, 1.0), (BOTTOM, 1.0)]);
        let notch = [x - half * 0.38, y - half, x + half * 0.38, y - half * 0.69];
        self.blob(notch, half * 0.15, INK, 1.0);
        let edge = [notch[0], notch[1], notch[2], y - half * 0.84];
        self.blob(edge, 0.0, INK, 1.0);
    }

    /// Open eyes are tall. They close into two bows that hang down.
    fn eyes(&self, at: [f32; 2], half: f32, closed: f32) {
        if closed < 0.85 {
            self.open_eyes(at, half, [0.17, 0.27 * (1.0 - closed)], [0.0, 0.0]);
        } else {
            self.bows(at, half, [0.0, PI]);
        }
    }

    fn smile(&self, at: [f32; 2], half: f32) {
        self.bows([at[0], at[1] + half * 0.06], half, [PI, TAU]);
    }

    /// The closed eyes of the logo, or the same turned over for a smile.
    fn bows(&self, [x, y]: [f32; 2], half: f32, angles: [f32; 2]) {
        for side in [-1.0, 1.0] {
            let center = [x + side * half * 0.38, y - half * 0.06];
            let size = [half * 0.25, half * 0.2];
            self.bend(center, size, angles, half * 0.14, INK);
        }
    }

    fn open_eyes(&self, [x, y]: [f32; 2], half: f32, size: [f32; 2], look: [f32; 2]) {
        let [wide, tall] = size.map(|part| part * half);
        let (x, y) = (x + look[0] * half, y + look[1] * half);
        for side in [-1.0, 1.0] {
            // A closed eye stays visible as a line.
            let size = [wide, tall.max(half * 0.05)];
            let eye = round([x + side * half * 0.38, y], size);
            self.blob(eye, size[0].min(size[1]), INK, 1.0);
        }
    }

    fn drop(&self, [x, y]: [f32; 2], size: f32) {
        self.line([[x, y - size * 1.1], [x, y]], size * 0.7, 0x7cc4ff);
        self.blob(
            round([x, y + size * 0.2], [size * 0.75; 2]),
            size,
            0x7cc4ff,
            1.0,
        );
    }

    fn umbrella(&self, [x, y]: [f32; 2], half: f32) {
        let u = |part: f32| part * half;
        let dome = D2D1_ELLIPSE {
            point: spot!([x + u(0.1), y]),
            radiusX: u(1.45),
            radiusY: u(0.72),
        };
        // SAFETY: The clip is popped again before anything else is drawn in this batch.
        unsafe {
            self.brush.SetColor(&color(0x3f8cff));
            let above = rect([x - u(2.0), y - u(1.0), x + u(2.0), y]);
            self.target
                .PushAxisAlignedClip(&above, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.target.FillEllipse(&dome, &self.brush);
            self.target.PopAxisAlignedClip();
        }
        self.line(
            [[x + u(0.1), y - u(0.7)], [x + u(0.1), y - u(0.84)]],
            u(0.12),
            0xdfe3ea,
        );
    }

    fn hourglass(&self, [x, y]: [f32; 2], half: f32, t: f32) {
        let u = |part: f32| part * half;
        // It turns over every four seconds.
        let turn = PI * between(t % 4.0, 3.5, 4.0);
        let (sin, cos) = turn.sin_cos();
        let at = |dx: f32, dy: f32| {
            let (dx, dy) = (u(dx), u(dy));
            [x + dx * cos - dy * sin, y + dx * sin + dy * cos]
        };
        for side in [-1.0, 1.0] {
            self.line(
                [at(-0.26, 0.42 * side), at(0.26, 0.42 * side)],
                u(0.13),
                0xdfe3ea,
            );
        }
        self.line([at(-0.2, -0.36), at(0.2, 0.36)], u(0.09), 0xdfe3ea);
        self.line([at(0.2, -0.36), at(-0.2, 0.36)], u(0.09), 0xdfe3ea);
        let run = (t % 4.0 / 3.5).min(1.0);
        for (dy, amount) in [(-0.26, 1.0 - run), (0.27, run)] {
            let size = u(0.13) * amount;
            if size > 0.2 {
                self.blob(round(at(0.0, dy), [size; 2]), size, 0xffd166, 1.0);
            }
        }
    }

    /// Part of an ellipse, clockwise from its right end.
    pub(super) fn bend(
        &self,
        center: [f32; 2],
        size: [f32; 2],
        angles: [f32; 2],
        width: f32,
        ink: u32,
    ) {
        const STEPS: usize = 12;
        let point = |step: usize| {
            let part = step as f32 / STEPS as f32;
            let (sin, cos) = (angles[0] + (angles[1] - angles[0]) * part).sin_cos();
            [center[0] + size[0] * cos, center[1] + size[1] * sin]
        };
        for step in 0..STEPS {
            self.line([point(step), point(step + 1)], width, ink);
        }
    }

    fn line(&self, [from, to]: [[f32; 2]; 2], width: f32, ink: u32) {
        // SAFETY: The current batch, brush and stroke style belong to this context.
        unsafe {
            self.brush.SetColor(&color(ink));
            let round = self.icons.round();
            self.target
                .DrawLine(spot!(from), spot!(to), &self.brush, width, round);
        }
    }
}
