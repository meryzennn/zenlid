//! The System page.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::dashboard::{Action, Dashboard, gauge};
use zenlid_core::system::{Level, Part, SPAN};

pub(super) const SYSTEM: u32 = 0x4fd1c5;
const MEMORY: u32 = 0xa78bfa;
const GPU: u32 = 0x6fdc8c;
const DISK: u32 = 0x5ab8ff;
const UP: u32 = 0xff7ab2;
const CRITICAL: u32 = 0xff5a4f;
const SOFT: u32 = 0xcbcbd1;

impl Renderer {
    pub(super) fn system(&self, v: &View<'_>, d: &Dashboard) {
        let since = d.since_sample(v.now);
        let settle = 1.0 - (1.0 - (since / 0.6).min(1.0)).powi(3);
        let count = d.parts().count();
        for (index, part) in d.parts().enumerate() {
            let Some(card) = d.system.card(part) else {
                continue;
            };
            let bounds = gauge(index, count);
            let [l, t, r, b] = bounds;
            let own = match part {
                Part::Cpu => SYSTEM,
                Part::Memory => MEMORY,
                Part::Gpu => GPU,
                Part::Disk => DISK,
            };
            let ink = match card.level {
                Level::Normal => own,
                Level::High => WARN,
                Level::Critical => CRITICAL,
            };
            self.card(bounds, 14.0, CARD);
            self.glow(bounds, d.fx.hover(Action::Gauge(part), v.now));
            self.graph([l + 76.0, t + 45.0, r, b], &[&card.line], &[own], since);

            let load = card.percent as f32 / 100.0;
            let from = d.system.before(part).unwrap_or(0.0);
            let center = [l + 38.0, (t + b) / 2.0];
            self.meter(center, 25.0, 5.0, ink, from + (load - from) * settle);
            let value = format!("{}%", card.percent);
            let size = if card.percent > 99 { 12.0 } else { 14.0 };
            let at = [center[0], center[1] + size * 0.36];
            self.write(at, 48.0, &value, (size, 700, WHITE), Middle);

            if let Some((degrees, level)) = card.heat.filter(|_| d.config.system.temperature) {
                let ink = match level {
                    Level::Normal => SOFT,
                    Level::High => WARN,
                    Level::Critical => CRITICAL,
                };
                let text = format!("{degrees} °C");
                self.write([r - 12.0, t + 23.0], 60.0, &text, (12.5, 650, ink), End);
            }
            let x = l + 76.0;
            self.write([x, t + 23.0], 100.0, &card.title, (14.0, 650, WHITE), Start);
            if d.system.switchable(part) {
                let x = x + self.fonts.measure(&card.title, 14.0, 650).ceil() + 11.0;
                self.icon(Icon::Switch, [x, t + 18.0], 11.0, self.ink(MUTED), 1.0);
            }
            let style = (11.5, 500, SOFT);
            self.write([x, t + 40.0], r - x - 10.0, &card.detail, style, Start);
        }
        let strip = d.strip(count);
        let text = if d.system.parts().next().is_none() {
            "Reading your PC…"
        } else if count == 0 && strip.is_none() {
            "Everything is turned off. Choose what to show in Settings."
        } else {
            if let Some(bounds) = strip {
                self.network(d, bounds, since);
            }
            return;
        };
        self.write([270.0, 137.0], 460.0, text, (13.0, 500, MUTED), Middle);
    }

    /// A strip below the cards: traffic, and how long the PC has been on.
    fn network(&self, d: &Dashboard, bounds: [f32; 4], since: f32) {
        let [l, t, r, b] = bounds;
        self.card(bounds, 14.0, CARD);
        if d.config.system.uptime
            && let Some(uptime) = d.system.uptime()
        {
            self.write([r - 14.0, t + 27.0], 70.0, &uptime, (13.0, 650, WHITE), End);
            let x = r - 20.0 - self.fonts.measure(&uptime, 13.0, 650).ceil();
            self.write([x, t + 27.0], 40.0, "Up", (12.0, 500, MUTED), End);
        }
        if !d.config.system.network {
            let title = "Since Windows started";
            self.write([l + 15.0, t + 27.0], 300.0, title, (13.0, 500, SOFT), Start);
            return;
        }
        let traffic = d.system.traffic();
        if let Some(traffic) = &traffic {
            let [down, up] = &traffic.lines;
            let bounds = [l + 232.0, t + 8.0, r - 112.0, b];
            self.graph(bounds, &[down, up], &[DISK, UP], since);
        }
        for (i, (sign, ink)) in [("↓", DISK), ("↑", UP)].into_iter().enumerate() {
            let x = l + 15.0 + 108.0 * i as f32;
            let value =
                traffic.as_ref().map_or(
                    "—",
                    |traffic| {
                        if i == 0 { &traffic.down } else { &traffic.up }
                    },
                );
            self.write([x, t + 27.5], 16.0, sign, (15.0, 700, ink), Start);
            self.write([x + 18.0, t + 27.0], 88.0, value, (13.0, 650, WHITE), Start);
        }
    }

    /// Lines over the last minute with a wash below them. They glide to the left between two
    /// readings, and the newest one stays at the right edge with a bright end.
    fn graph(&self, [l, t, r, b]: [f32; 4], lines: &[&[f32]], inks: &[u32], since: f32) {
        let step = (r - l - 12.0) / (SPAN - 2) as f32;
        let [top, bottom] = [t + 4.0, b - 7.0];
        let height = |value: f32| bottom - (bottom - top) * value;
        for (line, ink) in lines.iter().zip(inks) {
            if line.len() < 2 {
                continue;
            }
            let last = line.len() - 1;
            let mut points: Vec<_> = line
                .iter()
                .enumerate()
                .map(|(i, &value)| {
                    [
                        r - 12.0 + step * (1.0 - since - (last - i) as f32),
                        height(value),
                    ]
                })
                .collect();
            // The newest reading grows out of the one before it.
            let from = points[last - 1];
            let to = points[last];
            points[last] = [r - 12.0, from[1] + (to[1] - from[1]) * since];
            let first = points.partition_point(|point| point[0] < l);
            let points = &points[first.min(last - 1)..];
            let ink = self.ink(*ink);
            if self.contrast.is_none() {
                self.wash(points, [top, b - 1.0], ink);
            }
            if let Ok(path) = self.trace(points, None) {
                // SAFETY: The current batch, brush and stroke style belong to this context.
                unsafe {
                    self.brush.SetColor(&color(ink));
                    self.target
                        .DrawGeometry(&path, &self.brush, 1.7, self.icons.round());
                }
            }
            let [x, y] = points[points.len() - 1];
            for (radius, alpha) in [(5.0, 0.2), (2.4, 1.0)] {
                let dot = [x - radius, y - radius, x + radius, y + radius];
                self.fill_card(dot, radius, ink, alpha);
            }
        }
    }

    /// A path along the points, closed along `bottom` if there is one.
    fn trace(&self, points: &[[f32; 2]], bottom: Option<f32>) -> Result<ID2D1PathGeometry> {
        let points: Vec<_> = points
            .iter()
            .map(|&[x, y]| {
                let mut point = D2D1_ELLIPSE::default().point;
                point.X = x;
                point.Y = y;
                point
            })
            .collect();
        let (mut first, mut last) = (points[0], points[points.len() - 1]);
        // SAFETY: The factory owns the path, whose sink gets one figure and is closed.
        unsafe {
            let path = self.target.GetFactory()?.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLines(&points[1..]);
            if let Some(bottom) = bottom {
                (first.Y, last.Y) = (bottom, bottom);
                sink.AddLines(&[last, first]);
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            } else {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(path)
        }
    }

    /// Fills the area below a line. The color fades out toward the bottom.
    fn wash(&self, points: &[[f32; 2]], [top, bottom]: [f32; 2], ink: u32) {
        let mut line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
        line.startPoint.Y = top;
        line.endPoint.Y = bottom;
        // SAFETY: The stops live for the call, and everything is released after the fill.
        unsafe {
            // Brushes that are made here do not follow the opacity of the shared one.
            let shown = self.brush.GetOpacity();
            let stops = [(0.0, 0.34), (1.0, 0.0)].map(|(position, alpha)| D2D1_GRADIENT_STOP {
                position,
                color: with_alpha(ink, alpha * shown),
            });
            let fill = || -> Result<()> {
                let path = self.trace(points, Some(bottom))?;
                let target: &ID2D1RenderTarget = &self.target;
                let stops = target.CreateGradientStopCollection(
                    &stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let brush = self.target.CreateLinearGradientBrush(&line, None, &stops)?;
                self.target.FillGeometry(&path, &brush, None);
                Ok(())
            };
            let _ = fill();
        }
    }
}
