//! The Timer page and its traces in the closed notch.

use super::{
    face::Face,
    icons::Icon,
    r#type::Anchor::{Middle, Start},
    *,
};
use crate::{
    clock,
    dashboard::{Action, DIAL as TYPED, Dashboard, MODES, TimerControl},
    runtime::unix_ms,
};
use zenlid_core::{
    pomodoro::{Phase, duration},
    timer::{Countdown, Mode, length},
};

pub(super) const TIMER: u32 = 0x9b7bff;
const TRACK: u32 = 0x27252f;
const SOFT: u32 = 0xcbcbd1;
const DIM: u32 = 0x5a5a60;

/// Size of the big digits, in the terms of `Face`.
const DIAL: f32 = 40.5;

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Selected,
    Plain,
}

fn ends(clock: &Countdown) -> Option<String> {
    let at = clock::local_time(clock.ends_at()? / 1000)?;
    Some(format!("Ends at {}", clock::label(&at)))
}

/// What the header says instead of the name of the page.
pub(super) fn title(d: &Dashboard) -> String {
    match d.timer.mode() {
        Mode::Focus => {
            let p = d.timer.pomodoro();
            format!("Round {} of {}", p.round(), p.plan().rounds)
        }
        Mode::Stopwatch => "Stopwatch".into(),
        Mode::Countdown => "Timer".into(),
    }
}

impl Renderer {
    pub(super) fn timer(&self, v: &View<'_>, d: &Dashboard) {
        let now = unix_ms();
        let t = &d.timer;
        let active = t.active();
        self.card([144.0, 52.0, 396.0, 82.0], 15.0, CARD);
        for (mode, [l, top, r, b]) in MODES {
            let label = match mode {
                Mode::Focus => "Focus",
                Mode::Stopwatch => "Stopwatch",
                Mode::Countdown => "Timer",
            };
            let hot = d.fx.hover(Action::Timer(TimerControl::Mode(mode)), v.now);
            let ink = if mode == t.mode() {
                self.card([l, top, r, b], 13.0, SURFACE);
                TIMER
            } else if active {
                DIM
            } else {
                self.card_alpha([l, top, r, b], 13.0, WHITE, 0.055 * hot);
                SOFT
            };
            let center = [(l + r) / 2.0, 71.3];
            self.write(center, r - l, label, (12.0, 600, ink), Middle);
        }
        match t.mode() {
            _ if d.entry.is_some() => {
                self.write(
                    [24.0, 117.0],
                    116.0,
                    "Type a time",
                    (13.0, 600, SOFT),
                    Start,
                );
                self.write(
                    [24.0, 136.0],
                    116.0,
                    "Enter starts it",
                    (11.0, 500, MUTED),
                    Start,
                );
            }
            Mode::Focus => self.focus(d, now),
            Mode::Stopwatch => {
                let state = match (active, t.running()) {
                    (false, _) => "Ready",
                    (true, true) => "Running",
                    (true, false) => "Paused",
                };
                self.write([24.0, 126.0], 110.0, state, (13.0, 600, SOFT), Start);
            }
            Mode::Countdown => {
                let length = length(t.clock().seconds());
                self.write([24.0, 117.0], 116.0, &length, (13.0, 600, SOFT), Start);
                let detail = match (active, ends(t.clock())) {
                    (_, Some(end)) => end,
                    (true, None) => "Paused".into(),
                    (false, None) => "Click the time to type".into(),
                };
                self.write([24.0, 136.0], 116.0, &detail, (11.0, 500, MUTED), Start);
            }
        }
        let label = match &d.entry {
            Some(typed) => {
                self.card(TYPED, 14.0, CARD);
                let [l, _, r, b] = TYPED;
                self.fill_card(
                    [l + 20.0, b - 6.0, r - 20.0, b - 4.0],
                    1.0,
                    self.ink(TIMER),
                    1.0,
                );
                typed.label()
            }
            None => t.label(now),
        };
        self.dial(Face::of(d), [270.0, 122.0], &label, DIAL);
        for (control, bounds) in d.timer_buttons() {
            let action = Action::Timer(control);
            let hot = d.fx.hover(action, v.now);
            let down = v.down == Some(action);
            let (label, look) = match control {
                TimerControl::Toggle => {
                    self.toggle(bounds, t.running(), t.fraction(now), hot, down);
                    continue;
                }
                TimerControl::Reset => {
                    let [l, top, r, b] = bounds;
                    let center = [(l + r) / 2.0, (top + b) / 2.0];
                    self.card(bounds, 17.0, CARD);
                    self.card_alpha(bounds, 17.0, WHITE, 0.08 * hot);
                    self.icon(Icon::Restart, center, 16.0, self.ink(SOFT), 1.0);
                    continue;
                }
                TimerControl::Mode(_) => continue,
                TimerControl::Type => {
                    if d.entry.is_none() {
                        self.glow(bounds, hot);
                    }
                    continue;
                }
                TimerControl::Set(m) => (
                    format!("{m} min"),
                    if m * 60 == t.clock().seconds() {
                        Look::Selected
                    } else {
                        Look::Plain
                    },
                ),
                TimerControl::Step(n) => (if n < 0 { "−" } else { "+" }.into(), Look::Plain),
                TimerControl::Skip => ("Skip".into(), Look::Plain),
            };
            self.pill(bounds, &label, look, hot, down);
        }
    }

    /// The sessions of this round, and what was finished today.
    fn focus(&self, d: &Dashboard, now: i64) {
        let p = d.timer.pomodoro();
        let plan = p.plan();
        let title = match p.phase() {
            Phase::Focus => format!("Session {} of {}", p.round(), plan.rounds),
            Phase::ShortBreak => "Short break".into(),
            Phase::LongBreak => "Long break".into(),
        };
        self.write([24.0, 111.0], 116.0, &title, (13.0, 600, SOFT), Start);
        let gap = 4.0;
        let width = (112.0 - gap * (plan.rounds - 1) as f32) / plan.rounds as f32;
        for index in 0..plan.rounds {
            let left = 24.0 + (width + gap) * index as f32;
            let part = match (index + 1).cmp(&p.round()) {
                std::cmp::Ordering::Less => 1.0,
                std::cmp::Ordering::Equal if p.phase() == Phase::Focus => {
                    1.0 - p.clock().fraction(now)
                }
                std::cmp::Ordering::Equal => 1.0,
                std::cmp::Ordering::Greater => 0.0,
            };
            self.card([left, 120.0, left + width, 125.0], 2.5, TRACK);
            if part > 0.0 {
                let right = left + (width * part).max(5.0).min(width);
                self.card([left, 120.0, right, 125.0], 2.5, TIMER);
            }
        }
        let (minutes, done) = p.today(clock::day(now / 1000));
        let detail = ends(p.clock()).unwrap_or_else(|| {
            if done == 0 {
                "0 today".into()
            } else {
                format!("{done} today  ·  {}", duration(minutes))
            }
        });
        self.write([24.0, 145.0], 116.0, &detail, (11.0, 500, MUTED), Start);
    }

    /// The round button that starts and pauses, with the progress around it.
    fn toggle(&self, [l, t, r, b]: [f32; 4], running: bool, part: f32, hot: f32, down: bool) {
        let center = [(l + r) / 2.0, (t + b) / 2.0];
        let radius = (r - l) / 2.0;
        self.progress(center, radius + 3.0, part);
        let radius = radius - if down { 5.0 } else { 4.0 };
        let [x, y] = center;
        let bounds = [x - radius, y - radius, x + radius, y + radius];
        let (fill, ink) = self
            .contrast
            .map_or((TIMER, 0), |c| (c.selection, c.selected_text));
        self.fill_card(bounds, radius, fill, 1.0);
        self.card_alpha(bounds, radius, WHITE, 0.16 * hot);
        let icon = if running { Icon::Pause } else { Icon::Play };
        self.icon(icon, center, 18.0, ink, 1.0);
    }

    /// The time takes the left side of the closed notch.
    pub(super) fn timer_compact(&self, d: &Dashboard) {
        let label = d.timer.label(unix_ms());
        let accent = self.ink(TIMER);
        self.icon(Icon::Timer, [23.0, 15.5], 17.0, accent, 1.0);
        self.write([38.0, 21.0], 70.0, &label, (13.0, 600, WHITE), Start);
        if !d.timer.running() {
            let x = 38.0 + self.fonts.measure(&label, 13.0, 600).ceil().min(70.0) + 8.0;
            self.write([x, 21.0], 70.0, "Paused", (12.0, 500, MUTED), Start);
        }
    }

    /// A line along the bottom edge while music has the left side.
    pub(super) fn timer_line(&self, d: &Dashboard, width: f32) {
        if d.timer.mode() != Mode::Stopwatch {
            let right = 14.0 + (width - 28.0) * d.timer.fraction(unix_ms());
            self.card([14.0, 33.0, right, 35.0], 1.0, TIMER);
        }
    }

    fn pill(&self, bounds: [f32; 4], label: &str, look: Look, hot: f32, down: bool) {
        let inset = if down { 1.0 } else { 0.0 };
        let [l, t, r, b] = bounds;
        let bounds = [l + inset, t + inset, r - inset, b - inset];
        let radius = (b - t) / 2.0 - inset;
        let filled = match (look, self.contrast) {
            (Look::Selected, Some(c)) => Some((c.selection, c.selected_text)),
            (Look::Selected, None) => Some((SURFACE, TIMER)),
            (Look::Plain, _) => None,
        };
        let ink = if let Some((fill, ink)) = filled {
            if self.contrast.is_some() {
                self.fill_card(bounds, radius, fill, 1.0);
            } else {
                self.card(bounds, radius, fill);
            }
            ink
        } else {
            self.card(bounds, radius, CARD);
            self.ink(SOFT)
        };
        if hot > 0.0 {
            self.card_alpha(bounds, radius, WHITE, 0.08 * hot);
        }
        if let Ok(format) = self.fonts.format((12.0, 600, Middle), false) {
            let top = (t + b) / 2.0 + 4.0 - 12.0 * 1.1;
            self.draw_text_with_format([l, top, r, top + 18.0], label, ink, &format, 1.0);
        }
    }

    /// A ring that empties counterclockwise, back to the top.
    fn progress(&self, at: [f32; 2], radius: f32, part: f32) {
        self.meter(at, radius, 3.0, TIMER, part);
    }

    /// A ring that is filled clockwise from the top.
    pub(super) fn meter(&self, [x, y]: [f32; 2], radius: f32, width: f32, ink: u32, part: f32) {
        let mut circle = D2D1_ELLIPSE {
            radiusX: radius,
            radiusY: radius,
            ..Default::default()
        };
        circle.point.X = x;
        circle.point.Y = y;
        // High contrast needs a thin track to set it apart from the filled part.
        let track = if self.contrast.is_some() { 1.0 } else { width };
        // SAFETY: The current batch, brush and geometry belong to this context's factory.
        unsafe {
            self.brush.SetColor(&self.paint(self.ink(TRACK), 1.0));
            self.target.DrawEllipse(&circle, &self.brush, track, None);
            self.brush.SetColor(&color(
                self.contrast.map_or(self.tone(ink), |c| c.selection),
            ));
            if part >= 0.999 {
                self.target.DrawEllipse(&circle, &self.brush, width, None);
            } else if part > 0.0
                && let Ok(shape) = self.arc([x, y], radius, part)
            {
                self.target
                    .DrawGeometry(&shape, &self.brush, width, self.icons.round());
            }
        }
    }

    /// An open arc that starts at the top and runs clockwise.
    fn arc(&self, [x, y]: [f32; 2], radius: f32, part: f32) -> Result<ID2D1PathGeometry> {
        let point = |x, y| {
            let mut p = D2D1_ELLIPSE::default().point;
            p.X = x;
            p.Y = y;
            p
        };
        let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
        // SAFETY: The factory owns the geometry. Its sink gets one balanced figure and is closed.
        unsafe {
            let shape = self.target.GetFactory()?.CreatePathGeometry()?;
            let sink = shape.Open()?;
            sink.BeginFigure(point(x, y - radius), D2D1_FIGURE_BEGIN_FILLED);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: point(x + radius * sin, y - radius * cos),
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if part > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            Ok(shape)
        }
    }
}
