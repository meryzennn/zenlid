//! The Timer page and its traces in the closed notch.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::{
    clock,
    dashboard::{Action, Dashboard, TimerControl},
    runtime::unix_ms,
};
use zenlid_core::{
    pomodoro::{Phase, duration},
    timer::{Countdown, Mode},
};

pub(super) const TIMER: u32 = 0x9b7bff;
const TRACK: u32 = 0x27252f;
const SOFT: u32 = 0xcbcbd1;

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Selected,
    Plain,
}

fn ends(clock: &Countdown) -> Option<String> {
    let at = clock::local_time(clock.ends_at()? / 1000)?;
    Some(format!("Ends at {}", clock::label(&at)))
}

fn sessions(count: u32) -> String {
    format!("{count} session{}", if count == 1 { "" } else { "s" })
}

impl Renderer {
    pub(super) fn timer(&self, v: &View<'_>, d: &Dashboard) {
        let now = unix_ms();
        let t = d.timer.clock();
        let focus = d.timer.mode() == Mode::Focus;
        self.progress([90.0, 122.0], 53.0, t.fraction(now));
        self.write(
            [90.0, 130.0],
            98.0,
            &t.label(now),
            (24.0, 650, WHITE),
            Middle,
        );
        let length = format!("{} min timer", t.minutes());
        if focus {
            self.focus(d, now);
        } else if t.active() {
            let (title, detail) = if t.running() {
                (length, ends(t).unwrap_or_default())
            } else {
                ("Paused".into(), length)
            };
            self.write([179.0, 83.0], 330.0, &title, (18.0, 650, WHITE), Start);
            self.write([179.0, 108.0], 330.0, &detail, (13.0, 500, MUTED), Start);
        } else {
            let title = "Set a timer";
            self.write([179.0, 79.0], 330.0, title, (18.0, 650, WHITE), Start);
        }
        for (control, bounds) in d.timer_buttons() {
            let (label, look) = match control {
                TimerControl::Toggle => {
                    let label = if t.running() {
                        "Pause"
                    } else if t.active() {
                        "Resume"
                    } else {
                        "Start"
                    };
                    (label.into(), Look::Primary)
                }
                TimerControl::Set(m) if m == t.minutes() => (format!("{m} min"), Look::Selected),
                TimerControl::Set(m) => (format!("{m} min"), Look::Plain),
                TimerControl::Step(n) => (if n < 0 { "−" } else { "+" }.into(), Look::Plain),
                TimerControl::Reset if !t.active() => ("New round".into(), Look::Plain),
                TimerControl::Reset => ("Reset".into(), Look::Plain),
                TimerControl::Skip => ("Skip".into(), Look::Plain),
                TimerControl::Mode(mode) => {
                    let label = match mode {
                        Mode::Focus => "Focus",
                        Mode::Countdown => "Countdown",
                    };
                    let look = if mode == d.timer.mode() {
                        Look::Selected
                    } else {
                        Look::Plain
                    };
                    (label.into(), look)
                }
            };
            let action = Action::Timer(control);
            let down = v.down == Some(action);
            self.pill(bounds, &label, look, d.fx.hover(action, v.now), down);
        }
    }

    /// The phase, today's sessions, and the whole round as a line of its phases.
    fn focus(&self, d: &Dashboard, now: i64) {
        let p = d.timer.pomodoro();
        let plan = p.plan();
        let title = match p.phase() {
            Phase::Focus => format!("Focus  ·  {} of {}", p.round(), plan.rounds),
            Phase::ShortBreak => format!("Break  ·  {} of {}", p.round(), plan.rounds),
            Phase::LongBreak => "Long break".into(),
        };
        self.write([179.0, 83.0], 180.0, &title, (18.0, 650, WHITE), Start);
        let (minutes, done) = p.today(clock::day(now / 1000));
        let today = format!("Today    {}   ·   {}", duration(minutes), sessions(done));
        self.write([179.0, 108.0], 330.0, &today, (13.0, 500, MUTED), Start);

        const GAP: f32 = 3.0;
        let total: u32 = p.phases().sum();
        let unit = (341.0 - GAP * (p.phases().count() - 1) as f32) / total as f32;
        let mut left = 179.0;
        for (index, minutes) in p.phases().enumerate() {
            let width = unit * minutes as f32;
            let part = match index.cmp(&p.position()) {
                std::cmp::Ordering::Less => 1.0,
                std::cmp::Ordering::Equal => 1.0 - p.clock().fraction(now),
                std::cmp::Ordering::Greater => 0.0,
            };
            self.card([left, 176.0, left + width, 180.0], 2.0, TRACK);
            if part > 0.0 {
                let right = left + (width * part).max(4.0).min(width);
                self.card([left, 176.0, right, 180.0], 2.0, TIMER);
            }
            left += width + GAP;
        }
        let round = format!("{}   ·   {}", duration(total), sessions(plan.rounds));
        self.write([179.0, 198.0], 200.0, &round, (11.0, 500, MUTED), Start);
        if let Some(end) = ends(p.clock()) {
            self.write([520.0, 198.0], 140.0, &end, (11.0, 500, MUTED), End);
        }
    }

    /// The time left takes the place of the clock.
    pub(super) fn timer_compact(&self, d: &Dashboard) {
        let label = d.timer.clock().label(unix_ms());
        let accent = self.ink(TIMER);
        self.icon(Icon::Timer, [23.0, 15.5], 17.0, accent, 1.0);
        self.write([38.0, 21.0], 70.0, &label, (13.0, 600, WHITE), Start);
        if !d.timer.clock().running() {
            let x = 38.0 + self.fonts.measure(&label, 13.0, 600).ceil() + 8.0;
            self.write([x, 21.0], 70.0, "Paused", (12.0, 500, MUTED), Start);
        }
    }

    /// A line along the bottom edge while music has the left side.
    pub(super) fn timer_line(&self, d: &Dashboard) {
        let right = 14.0 + 412.0 * d.timer.clock().fraction(unix_ms());
        self.card([14.0, 30.0, right, 32.0], 1.0, TIMER);
    }

    fn pill(&self, bounds: [f32; 4], label: &str, look: Look, hot: f32, down: bool) {
        let inset = if down { 1.0 } else { 0.0 };
        let [l, t, r, b] = bounds;
        let bounds = [l + inset, t + inset, r - inset, b - inset];
        let radius = (b - t) / 2.0 - inset;
        let filled = match (look, self.contrast) {
            (Look::Primary | Look::Selected, Some(c)) => Some((c.selection, c.selected_text)),
            (Look::Primary, None) => Some((TIMER, 0)),
            (Look::Selected, None) => Some((SURFACE, TIMER)),
            (Look::Plain, _) => None,
        };
        let ink = if let Some((fill, ink)) = filled {
            self.fill_card(bounds, radius, fill, 1.0);
            ink
        } else {
            self.card(bounds, radius, CARD);
            self.ink(SOFT)
        };
        if hot > 0.0 {
            self.card_alpha(bounds, radius, WHITE, 0.08 * hot);
        }
        if let Ok(format) = self.fonts.format((12.0, 600, Middle)) {
            let top = (t + b) / 2.0 + 4.0 - 12.0 * 1.1;
            self.draw_text_with_format([l, top, r, top + 18.0], label, ink, &format, 1.0);
        }
    }

    /// A ring that empties counterclockwise, back to the top.
    fn progress(&self, [x, y]: [f32; 2], radius: f32, part: f32) {
        const WIDTH: f32 = 6.0;
        let mut circle = D2D1_ELLIPSE {
            radiusX: radius,
            radiusY: radius,
            ..Default::default()
        };
        circle.point.X = x;
        circle.point.Y = y;
        // High contrast needs a thin track to set it apart from the filled part.
        let track = if self.contrast.is_some() { 1.0 } else { WIDTH };
        // SAFETY: The current batch, brush and geometry belong to this context's factory.
        unsafe {
            self.brush.SetColor(&color(self.ink(TRACK)));
            self.target.DrawEllipse(&circle, &self.brush, track, None);
            self.brush
                .SetColor(&color(self.contrast.map_or(TIMER, |c| c.selection)));
            if part >= 0.999 {
                self.target.DrawEllipse(&circle, &self.brush, WIDTH, None);
            } else if part > 0.0
                && let Ok(shape) = self.arc([x, y], radius, part)
            {
                self.target
                    .DrawGeometry(&shape, &self.brush, WIDTH, self.icons.round());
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
