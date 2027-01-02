//! The tour for people who have just installed Zenlid. It takes the place of the pages.

use super::{
    control::CONTROL,
    icons::Icon,
    live::agent,
    shelf::SHELF,
    r#type::Anchor::{Middle, Start},
    weather::chance,
    *,
};
use crate::dashboard::{Action, Dashboard, TOUR_BUTTONS, Tour};
use std::f32::consts::{PI, TAU};
use zenlid_core::agents::Host;

pub(crate) struct Stop {
    title: &'static str,
    lines: [&'static str; 3],
    /// A button that opens this page of Settings.
    pub link: Option<(&'static str, &'static str)>,
}

pub(crate) const STOPS: [Stop; 7] = [
    Stop {
        title: "Hi, I'm Zenlid",
        lines: [
            "I live at the top of your screen and keep an eye",
            "on your music, your agents and your day.",
            "Let me show you around. It takes half a minute.",
        ],
        link: None,
    },
    Stop {
        title: "Point at me",
        lines: [
            "Move the mouse to the top center and I open.",
            "Move it away and I close again. I only use",
            "your keyboard when you click to type.",
        ],
        link: None,
    },
    Stop {
        title: "Turn the pages",
        lines: [
            "Scroll here, or click the icons at the bottom.",
            "More pages wait in Settings: weather, prayer",
            "and fasting times, a to-do list, and a shelf.",
        ],
        link: Some(("Choose the pages", "tabs")),
    },
    Stop {
        title: "All at hand",
        lines: [
            "The Control Center has Wi-Fi, Bluetooth, dark",
            "mode, brightness and screenshots. Click Sound",
            "in it for the volume of each app.",
        ],
        link: None,
    },
    Stop {
        title: "Connect your agents",
        lines: [
            "I tell you when Claude Code, Codex, Antigravity",
            "and others work, are done, or wait for you,",
            "and how much of your limit is left.",
        ],
        link: Some(("Connect agents", "setup")),
    },
    Stop {
        title: "Make me yours",
        lines: [
            "Pick a theme, a clock and an accent color.",
            "Everything saves by itself. Try it, you cannot",
            "break anything.",
        ],
        link: Some(("Choose a look", "look")),
    },
    Stop {
        title: "I know when to leave",
        lines: [
            "In full screen I doze off. Touch the top center",
            "to wake me. The icon near the Windows clock",
            "opens Settings, and this tour.",
        ],
        link: None,
    },
];

const STAGE: [f32; 4] = [20.0, 20.0, 196.0, 190.0];
const DESK: u32 = 0x5b6fc9 | SOLID;
const PAPER: u32 = WHITE | SOLID;
const BLACK: u32 = SOLID;

/// Goes from 0 to 1 and back in a loop of `length` seconds, and rests at both ends.
fn sway(t: f32, length: f32) -> f32 {
    let part = (t / length).fract();
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    ease((part - 0.18) / 0.16) - ease((part - 0.76) / 0.16)
}

/// The light behind each stop.
const HUES: [u32; 7] = [
    0xff8a3c, 0x5a8bff, 0xff5f93, 0x3f8cff, 0x9b7bff, 0x3ecf8e, 0x4b56d6,
];
/// How long one stop takes to push the other out of the way.
const PUSH: f32 = 0.55;

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Falls to 1 and bounces twice, lower each time.
fn bounce(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let hop = |t: f32, from: f32, to: f32, high: f32| {
        let part = (t - from) / (to - from);
        1.0 - high * 4.0 * part * (1.0 - part)
    };
    match t {
        t if t < 0.42 => (t / 0.42).powi(2),
        t if t < 0.74 => hop(t, 0.42, 0.74, 0.24),
        t => hop(t, 0.74, 1.0, 0.07),
    }
}

impl Renderer {
    pub(super) fn tour(&self, v: &View<'_>, d: &Dashboard, index: usize, since: f32) {
        // A still picture shows a moment in the middle.
        let moves = d.scene_fps().is_some();
        let t = if moves { since } else { 1.6 };
        let from = d.toured.filter(|_| moves && t < PUSH);
        let push = if from.is_some() { ease(t / PUSH) } else { 1.0 };
        self.lights(index, d.toured, ease(t / 0.9), d.scene(v.now));
        // SAFETY: The clip is nested in the active draw batch and popped below.
        unsafe {
            self.target
                .PushAxisAlignedClip(&rect([0.0, 0.0, 540.0, 200.0]), D2D1_ANTIALIAS_MODE_ALIASED);
        }
        if let Some(from) = from {
            let way = if from < index { -1.0 } else { 1.0 };
            self.nudge(way * 300.0 * push, 0.0);
            // The one that leaves shows how it looked at the end.
            self.faded((1.0 - 1.6 * push).max(0.0), |s| s.stop(v, d, from, 1.6 + t));
            self.nudge(-way * 300.0 * push, 0.0);
            self.nudge(-way * 420.0 * (1.0 - push), 0.0);
            self.faded(push, |s| s.stop(v, d, index, t));
            self.nudge(way * 420.0 * (1.0 - push), 0.0);
        } else {
            self.stop(v, d, index, t);
        }
        // SAFETY: Balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };

        for (tour, bounds) in TOUR_BUTTONS {
            if tour != Tour::Link
                && let Some(label) = label(tour, index)
            {
                self.push_button(v, d, tour, bounds, label);
            }
        }
        // The light of the current stop runs to the next dot.
        let place = |stop: usize| 270.0 + 16.0 * (stop as f32 - (STOPS.len() - 1) as f32 / 2.0);
        for stop in 0..STOPS.len() {
            let x = place(stop);
            self.fill_card(
                [x - 3.0, 212.0, x + 3.0, 218.0],
                3.0,
                self.ink(0x4b4b50),
                1.0,
            );
        }
        let old = place(from.unwrap_or(index));
        let goal = place(index);
        let [a, b] = [ease(t / 0.3), ease((t - 0.12) / 0.4)].map(|t| old + (goal - old) * t);
        let (a, b) = if from.is_some() { (a, b) } else { (goal, goal) };
        let bounds = [a.min(b) - 8.0, 212.0, a.max(b) + 8.0, 218.0];
        self.fill_card(bounds, 3.0, self.ink(WHITE), 1.0);
        if index + 1 == STOPS.len() && moves {
            self.confetti([108.0, 92.0], (t - 0.35) / 1.7, 40, 150.0);
        }
    }

    /// Soft lights that wander behind everything, with dust that rises through them.
    fn lights(&self, index: usize, from: Option<usize>, part: f32, t: f32) {
        if self.contrast.is_some() || self.theme.is_light() {
            return;
        }
        let hue = live::mix(HUES[from.unwrap_or(index)], HUES[index], part) | SOLID;
        let next = live::mix(hue & 0xffffff, HUES[(index + 1) % HUES.len()], 0.5) | SOLID;
        for (at, radius, ink) in [
            (
                [108.0 + 16.0 * (t * 0.5).sin(), 96.0 + 9.0 * (t * 0.7).cos()],
                128.0,
                hue,
            ),
            (
                [
                    420.0 + 34.0 * (t * 0.37).cos(),
                    34.0 + 12.0 * (t * 0.6).sin(),
                ],
                104.0,
                next,
            ),
        ] {
            for ring in 1..=9 {
                let r = radius * ring as f32 / 9.0;
                self.fill_card([at[0] - r, at[1] - r, at[0] + r, at[1] + r], r, ink, 0.028);
            }
        }
        for i in 0..26 {
            let rise = (chance(i, 61) + t * (0.03 + 0.05 * chance(i, 62))).fract();
            let x = 14.0 + 512.0 * chance(i, 63) + 8.0 * (t * 0.8 + i as f32).sin();
            let y = 200.0 - 192.0 * rise;
            let size = 0.8 + 1.3 * chance(i, 64);
            let glow = (rise * PI).sin() * (0.45 + 0.4 * (t * 2.0 + 2.0 * i as f32).sin());
            let ink = if i % 3 == 0 { PAPER } else { hue };
            self.fill_card([x - size, y - size, x + size, y + size], size, ink, glow);
        }
    }

    /// The picture and the words of one stop.
    fn stop(&self, v: &View<'_>, d: &Dashboard, index: usize, t: f32) {
        let stop = &STOPS[index];
        self.card(STAGE, 16.0, CARD);
        // SAFETY: The clip is nested in the active draw batch and popped below.
        unsafe {
            self.target
                .PushAxisAlignedClip(&rect(STAGE), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        self.stage(index, t);
        // SAFETY: Balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };

        let count = format!("{} of {}", index + 1, STOPS.len());
        self.write([218.0, 42.0], 100.0, &count, (11.5, 600, MUTED), Start);
        self.letters([218.0, 70.0], stop.title, t - 0.12);
        for (line, text) in stop.lines.iter().enumerate() {
            let shown = ease((t - 0.3 - 0.11 * line as f32) / 0.45);
            let y = 95.0 + 19.0 * line as f32 + 10.0 * (1.0 - shown);
            self.faded(shown, |s| {
                s.write([218.0, y], 306.0, text, (13.0, 500, 0xcbcbd1), Start);
            });
        }
        if let Some(label) = label(Tour::Link, index) {
            let shown = ease((t - 0.62) / 0.4);
            let bounds = TOUR_BUTTONS[3].1;
            self.nudge(0.0, 14.0 * (1.0 - shown));
            self.faded(shown, |s| s.push_button(v, d, Tour::Link, bounds, label));
            self.nudge(0.0, -14.0 * (1.0 - shown));
        }
    }

    /// A title whose letters jump up one after the other.
    fn letters(&self, [x, y]: [f32; 2], text: &str, t: f32) {
        const STEP: f32 = 0.026;
        const JUMP: f32 = 0.42;
        let style = (22.0, 700, WHITE);
        if t > STEP * text.len() as f32 + JUMP {
            return self.write([x, y], 306.0, text, style, Start);
        }
        for (i, (at, letter)) in text.char_indices().enumerate() {
            let part = ((t - STEP * i as f32) / JUMP).clamp(0.0, 1.0);
            if part == 0.0 {
                break;
            }
            // It overshoots a little before it rests.
            let lift = 16.0 * (1.0 - part).powi(2) - 5.0 * (part * PI).sin() * (1.0 - part);
            let left = x + self.fonts.measure(&text[..at], 22.0, 700);
            self.faded(ease(part * 1.4), |s| {
                let mut buffer = [0; 4];
                let letter = letter.encode_utf8(&mut buffer);
                s.write_in([left, y + lift], 40.0, letter, style, Start, false);
            });
        }
    }

    fn push_button(&self, v: &View<'_>, d: &Dashboard, tour: Tour, bounds: [f32; 4], label: &str) {
        let [l, t, r, b] = bounds;
        let middle = [(l + r) / 2.0, (t + b) / 2.0 + 4.5];
        let hover = d.fx.hover(Action::Tour(tour), v.now);
        let main = tour == Tour::Next;
        let plain = matches!(tour, Tour::Close | Tour::Back);
        if main {
            let time = d.scene(v.now);
            let beat = 0.5 + 0.5 * (time * 2.4).sin();
            let fill = self.contrast.map_or(ACCENT, |c| c.selection);
            // It breathes, so that nobody has to look for it.
            for ring in 1..=3 {
                let far = ring as f32 * (1.6 + 1.2 * beat);
                let halo = [l - far, t - far, r + far, b + far];
                self.fill_card(halo, 15.0 + far, fill, 0.1);
            }
            self.card(bounds, 15.0, fill);
            let sweep = l - 30.0 + (r - l + 60.0) * ((time % 3.2) / 0.8);
            if sweep < r + 30.0 {
                // SAFETY: The clip is nested in the active draw batch and popped below.
                unsafe {
                    self.target.PushAxisAlignedClip(
                        &rect([l + 9.0, t, r - 9.0, b]),
                        D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    );
                }
                self.streak(
                    [sweep - 7.0, b + 4.0],
                    [sweep + 7.0, t - 4.0],
                    9.0,
                    PAPER,
                    0.32,
                );
                // SAFETY: Balances the clip above.
                unsafe { self.target.PopAxisAlignedClip() };
            }
        } else if !plain {
            self.card(bounds, 14.0, SURFACE);
        }
        self.glow(bounds, hover);
        let ink = if main {
            0x1a1005 | SOLID
        } else if plain {
            MUTED
        } else {
            WHITE
        };
        self.write(middle, r - l, label, (13.0, 650, ink), Middle);
    }

    /// What the mascot shows beside the words.
    fn stage(&self, index: usize, t: f32) {
        let [l, top, r, b] = STAGE;
        let [x, y] = [(l + r) / 2.0, (top + b) / 2.0];
        match index {
            0 => {
                // It falls in asleep, bounces, wakes up and waves.
                let fall = bounce(t / 0.95);
                let y = y + 8.0 - 150.0 * (1.0 - fall);
                let flat = 34.0 * (0.45 + 0.55 * fall);
                self.fill_card([x - flat, 150.0, x + flat, 157.0], 3.5, BLACK, 0.3 * fall);
                self.buddy([x, y], 40.0, Mood::Waving, t - 0.55);
                for (i, [dx, dy]) in [[-62.0, -46.0], [60.0, -56.0], [-54.0, 32.0], [66.0, 26.0]]
                    .into_iter()
                    .enumerate()
                {
                    let beat = (t * 1.5 - 1.6 - 0.45 * i as f32).max(0.0) % 2.6;
                    self.sparkle([x + dx, 105.0 + dy], 7.0 * (PI * beat.min(1.0)).sin());
                }
            }
            1 => {
                // A pointer comes to the notch of a small screen, which opens.
                let open = sway(t, 3.6);
                self.desk();
                let half = 17.0 + 30.0 * open;
                let deep = 11.0 + 34.0 * open;
                self.fill_card([x - half, 34.0, x + half, 44.0 + deep], 8.0, BLACK, 1.0);
                self.fill_card(
                    [x - half - 4.0, 34.0, x + half + 4.0, 38.0],
                    0.0,
                    BLACK,
                    1.0,
                );
                self.faded(open, |s| {
                    s.buddy([x - 26.0, 66.0], 9.0, Mood::Calm, t);
                    for (y, wide) in [(58.0, 40.0), (68.0, 28.0)] {
                        let wide = wide * open;
                        s.fill_card([x - 8.0, y, x - 8.0 + wide, y + 5.0], 2.5, PAPER, 0.7);
                    }
                });
                let near = [x + 10.0, 60.0];
                let far = [x + 52.0, 132.0];
                let at = [0, 1].map(|i| far[i] + (near[i] - far[i]) * open);
                // A ripple where it touches the notch.
                let wave = (((t / 3.6).fract() - 0.27) / 0.2).clamp(0.0, 1.0);
                if wave > 0.0 && wave < 1.0 {
                    let r = 26.0 * ease(wave);
                    let ring = [near[0] - r, near[1] - r, near[0] + r, near[1] + r];
                    self.fill_card(ring, r, PAPER, 0.3 * (1.0 - wave));
                }
                self.pointer(at);
                self.buddy([x, 163.0], 15.0, Mood::Calm, t);
            }
            2 => {
                let icons = [
                    (Icon::Agents, ACCENT),
                    (Icon::Music, MUSIC),
                    (Icon::Timer, 0x9b7bff),
                    (Icon::Sliders, CONTROL),
                    (Icon::System, 0x4fd1c5),
                    (Icon::CloudSun, 0x5ab8ff),
                    (Icon::Moon, 0x8ea2ff),
                    (Icon::Fasting, 0xffb454),
                    (Icon::Tasks, 0x5fd38a),
                    (Icon::Shelf, SHELF),
                ];
                let turn = (t / 1.1) as usize;
                let slide = ease(t % 1.1 / 0.45);
                // Three cards of a carousel, with the one in the middle in front.
                for (place, step) in [(-1.0, 0), (1.0, 2), (0.0, 1)] {
                    let (icon, ink) = icons[(turn + step) % icons.len()];
                    let place: f32 = place + 1.0 - slide;
                    let near = 1.0 - place.abs().min(1.0);
                    let half = 19.0 + 13.0 * near;
                    let at = [x + 52.0 * place, 78.0];
                    let card = [at[0] - half, at[1] - half, at[0] + half, at[1] + half];
                    self.faded((1.7 - place.abs()).clamp(0.0, 1.0), |s| {
                        s.card(card, half * 0.42, SURFACE);
                        s.icon(icon, at, half * 1.15, s.ink(ink), 0.45 + 0.55 * near);
                    });
                }
                // A mouse whose wheel turns with the pages.
                self.card([x - 12.0, 134.0, x + 12.0, 174.0], 12.0, SURFACE);
                let wheel = 142.0 + 9.0 * slide;
                let ink = self.ink(WHITE);
                self.fill_card(
                    [x - 1.8, wheel, x + 1.8, wheel + 7.0],
                    1.8,
                    ink,
                    1.0 - 0.5 * slide,
                );
                for side in [-1.0, 1.0] {
                    let beat = 0.4 + 0.6 * (1.0 - slide);
                    let y = 154.0 + side * 8.0;
                    let tip = [x + 24.0, y + side * 4.0];
                    for dx in [-4.0, 4.0] {
                        self.streak([tip[0] + dx, y], tip, 1.7, self.ink(MUTED), beat);
                    }
                }
            }
            3 => {
                // Switches turn on, and two thick sliders move.
                let on = [0.5, 1.1, 1.7].map(|at| ease((t % 5.2 - at) / 0.25));
                for (i, icon) in [Icon::Wifi, Icon::Bluetooth, Icon::Moon]
                    .into_iter()
                    .enumerate()
                {
                    let at = [x - 46.0 + 46.0 * i as f32, 48.0];
                    let half = 16.0 + 2.0 * (PI * on[i]).sin();
                    let mark = [at[0] - half, at[1] - half, at[0] + half, at[1] + half];
                    self.card(mark, half, SURFACE);
                    self.faded(on[i], |s| s.fill_card(mark, half, s.ink(CONTROL), 1.0));
                    self.icon(icon, at, 17.0, self.ink(WHITE), 0.6 + 0.4 * on[i]);
                }
                for (i, icon) in [Icon::Sun, Icon::Speaker].into_iter().enumerate() {
                    let y = 84.0 + 25.0 * i as f32;
                    let level = 0.3 + 0.55 * sway(t + 1.4 * i as f32, 4.4);
                    let bar = [x - 46.0, y - 8.0, x + 62.0, y + 8.0];
                    self.icon(icon, [x - 58.0, y], 13.0, self.ink(MUTED), 1.0);
                    self.card(bar, 8.0, SURFACE);
                    let end = bar[0] + 16.0 + (bar[2] - bar[0] - 16.0) * level;
                    self.card([bar[0], bar[1], end, bar[3]], 8.0, WHITE);
                }
                self.buddy([x, 153.0], 21.0, Mood::Happy, t);
            }
            4 => {
                let hosts = [Host::Claude, Host::Codex, Host::Antigravity, Host::Omp];
                for (i, host) in hosts.into_iter().enumerate() {
                    let shown = ease((t - 0.15 - 0.12 * i as f32) / 0.4);
                    let at = [
                        x - 57.0 + 38.0 * i as f32,
                        50.0 + 1.6 * (t * 1.6 + i as f32).sin(),
                    ];
                    let (icon, ink) = agent(host);
                    // What they do runs down to the mascot.
                    let end = [x + 5.0 * (i as f32 - 1.5), 112.0];
                    let start = [at[0], at[1] + 17.0];
                    let along = |t: f32| {
                        let bend = t * t * (3.0 - 2.0 * t);
                        [
                            start[0] + (end[0] - start[0]) * bend,
                            start[1] + (end[1] - start[1]) * t,
                        ]
                    };
                    for step in 0..10 {
                        let [a, b] = [step, step + 1].map(|s| along(s as f32 / 10.0));
                        self.streak(a, b, 1.3, self.ink(ink), 0.28 * shown);
                    }
                    for dot in 0..2 {
                        let part = (t * 0.7 + 0.25 * i as f32 + 0.5 * dot as f32).fract();
                        let [dx, dy] = along(part);
                        let bright = (part * PI).sin() * shown;
                        self.fill_card(
                            [dx - 2.2, dy - 2.2, dx + 2.2, dy + 2.2],
                            2.2,
                            self.ink(ink),
                            bright,
                        );
                    }
                    let half = 15.0 * shown;
                    self.card(
                        [at[0] - half, at[1] - half, at[0] + half, at[1] + half],
                        9.0 * shown,
                        SURFACE,
                    );
                    self.icon(icon, at, 17.0 * shown.max(0.05), self.ink(ink), shown);
                    // They finish one after the other.
                    let done = ((t / 0.8) as usize % 6) > i;
                    let ink = if done { 0x5fd38a } else { WARN };
                    let dot = [at[0] + 7.5, at[1] + 7.5, at[0] + 16.5, at[1] + 16.5];
                    self.fill_card(dot, 4.5, ink, shown);
                }
                self.buddy([x, 142.0], 25.0, Mood::Working, t);
            }
            5 => {
                let themes = [
                    Theme::Black,
                    Theme::Midnight,
                    Theme::Forest,
                    Theme::Plum,
                    Theme::Light,
                ];
                let looks = [
                    Mood::Sunny,
                    Mood::Music,
                    Mood::Rain,
                    Mood::Cold,
                    Mood::Prayer,
                ];
                let length = 1.25;
                let turn = (t / length) as usize % themes.len();
                let part = t % length / length;
                for (i, theme) in themes.into_iter().enumerate() {
                    let at = x - 60.0 + 30.0 * i as f32;
                    let grow = if i == turn { ease(part * 3.0) } else { 0.0 };
                    let half = 9.5 + 3.5 * grow;
                    let ring = [at - half, 48.0 - half, at + half, 48.0 + half];
                    self.fill_card(ring, half, if i == turn { ACCENT } else { MUTED }, 1.0);
                    let half = half - 2.0;
                    let fill = [at - half, 48.0 - half, at + half, 48.0 + half];
                    self.fill_card(fill, half, theme.ends().0 | SOLID, 1.0);
                }
                // A new outfit with every color, put on with a jump.
                let jump = 13.0 * (PI * (part * 3.4).min(1.0)).sin();
                self.buddy([x, 131.0 - jump], 28.0, looks[turn], 1.0 + t);
                self.sparkle([x + 46.0, 96.0], 8.0 * (PI * (part * 2.6).min(1.0)).sin());
                self.sparkle([x - 48.0, 120.0], 6.0 * (PI * (part * 2.0).min(1.0)).sin());
            }
            _ => {
                // A window fills the screen, and the notch slides away.
                let full = sway(t, 4.2);
                self.desk();
                let up = 34.0 - 24.0 * full;
                self.faded(1.0 - full, |s| {
                    s.fill_card([x - 28.0, up, x + 28.0, up + 20.0], 8.0, BLACK, 1.0);
                });
                let edge = |far: f32, near: f32| near + (far - near) * full;
                let window = [
                    edge(34.0, 62.0),
                    edge(34.0, 74.0),
                    edge(182.0, 154.0),
                    edge(126.0, 118.0),
                ];
                self.fill_card(window, 5.0, 0x101218 | SOLID, 1.0);
                let play = [x, (window[1] + window[3]) / 2.0];
                self.icon(Icon::Play, play, 18.0 + 8.0 * full, PAPER, 0.9);
                let mood = if full > 0.4 { Mood::Asleep } else { Mood::Calm };
                self.buddy([x, 160.0], 17.0, mood, t);
            }
        }
    }

    /// A star with four points.
    fn sparkle(&self, [x, y]: [f32; 2], size: f32) {
        if size <= 0.2 {
            return;
        }
        for (dx, dy) in [
            (size, 0.0),
            (0.0, size),
            (size * 0.45, size * 0.45),
            (size * 0.45, -size * 0.45),
        ] {
            self.streak(
                [x - dx, y - dy],
                [x + dx, y + dy],
                1.5,
                0xffe2a8 | SOLID,
                0.95,
            );
        }
    }

    fn desk(&self) {
        self.fill_card([34.0, 34.0, 182.0, 126.0], 7.0, DESK, 1.0);
        self.fill_card([88.0, 126.0, 128.0, 133.0], 1.0, self.ink(0x4b4b50), 1.0);
        self.fill_card([74.0, 133.0, 142.0, 137.0], 2.0, self.ink(0x4b4b50), 1.0);
    }

    /// The arrow of a mouse, with its tip at the place.
    fn pointer(&self, [x, y]: [f32; 2]) {
        let size = 15.0;
        let angle = 0.38 * PI;
        let tail = [x + size * angle.cos(), y + size * angle.sin()];
        for (ink, width) in [(BLACK, 7.0), (PAPER, 4.0)] {
            for turn in [0.25, 0.51] {
                let (sin, cos) = (turn * TAU / 2.0).sin_cos();
                self.streak(
                    [x, y],
                    [x + size * 0.8 * cos, y + size * 0.8 * sin],
                    width,
                    ink,
                    1.0,
                );
            }
            self.streak([x, y], tail, width, ink, 1.0);
        }
    }
}

/// The words on a button, unless this stop has no use for it.
pub(crate) fn label(tour: Tour, index: usize) -> Option<&'static str> {
    let last = index + 1 == STOPS.len();
    match tour {
        Tour::Close => (!last).then_some("Skip"),
        Tour::Back => (index > 0).then_some("Back"),
        Tour::Next => Some(match index {
            0 => "Show me",
            _ if last => "Done",
            _ => "Next",
        }),
        Tour::Link => STOPS[index].link.map(|(label, _)| label),
    }
}
