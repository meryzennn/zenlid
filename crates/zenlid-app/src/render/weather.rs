//! The Weather page and its trace in the closed notch.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::{
    clock,
    dashboard::{Action, Dashboard, Outlook, SPANS, Span},
    runtime::unix_now,
};
use zenlid_core::weather::{Forecast, HOURS, Sky, condition, degrees, speed};

pub(super) const WEATHER: u32 = 0x5ab8ff;
const SUN: u32 = 0xffc24b;
const SOFT: u32 = 0xcbcbd1;
const MOON: u32 = 0xf3e3b0;
const CLOUD: u32 = 0xe9eff7;
const SHADE: u32 = 0x9fb0c6;
const DROP: u32 = 0x8fd0ff;

fn picture(code: u32, day: bool) -> (Icon, u32) {
    match condition(code).0 {
        Sky::Clear if day => (Icon::Sun, SUN),
        Sky::Clear => (Icon::Moon, SOFT),
        Sky::PartlyCloudy if day => (Icon::CloudSun, SUN),
        Sky::PartlyCloudy | Sky::Cloudy => (Icon::Cloud, SOFT),
        Sky::Fog => (Icon::Fog, SOFT),
        Sky::Rain => (Icon::Rain, WEATHER),
        Sky::Snow => (Icon::Snow, WHITE),
        Sky::Storm => (Icon::Storm, SUN),
    }
}

/// The color of the sky behind the page, at its bottom edge.
fn tint(code: u32, day: bool) -> u32 {
    match condition(code).0 {
        Sky::Clear | Sky::PartlyCloudy if day => 0x1f5a96,
        Sky::Clear | Sky::PartlyCloudy => 0x1d2c58,
        Sky::Cloudy | Sky::Fog => 0x34465c,
        Sky::Rain => 0x21496e,
        Sky::Snow => 0x48617d,
        Sky::Storm => 0x33305f,
    }
}

const NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Width of the icon and the temperature in the closed notch.
pub(super) fn compact_width(fonts: &super::r#type::Type, d: &Dashboard) -> f32 {
    d.weather_closed(unix_now()).map_or(0.0, |f| {
        let text = degrees(f.temperature, d.config.weather.unit == "f");
        21.0 + fonts.measure(&text, 14.0, 600).ceil()
    })
}

/// A fixed number from 0 to 1 for one property of one drop, flake or star.
pub(super) fn chance(index: usize, property: usize) -> f32 {
    let seed = (index as u32 * 97 + property as u32 * 1031 + 7).wrapping_mul(2_654_435_761);
    ((seed ^ seed >> 15).wrapping_mul(2_246_822_519) >> 8) as f32 / 16_777_216.0
}

/// Two quick flashes every few seconds.
fn flash(t: f32) -> f32 {
    let part = t % 5.5 - 2.0;
    [0.0, 0.22]
        .map(|start| (1.0 - (part - start) / 0.2).clamp(0.0, 1.0) * f32::from(part >= start))
        .into_iter()
        .fold(0.0, f32::max)
}

impl Renderer {
    /// Fills the whole panel with the sky, dark at the top where the notch meets the screen.
    pub(super) fn sky(&self, v: &View<'_>, d: &Dashboard, shown: f32) {
        let Some(f) = d.weather.as_ref().filter(|_| self.contrast.is_none()) else {
            return;
        };
        let (code, day) = match f.coming(unix_now()).nth(1) {
            Some(next) if d.span == Span::Tomorrow => (next.code, true),
            _ => (f.code, f.day),
        };
        let light = self.theme == Theme::Light;
        // Dark text needs a pale sky.
        let tone = super::live::mix(tint(code, day), WHITE, if light { 0.62 } else { 0.0 });
        // On glass the sky only tints what shines through.
        let deep = if self.glass.is_some() { 0.6 } else { 0.95 };
        let stops = [(0.12, 0.0), (1.0, deep)].map(|(position, alpha)| D2D1_GRADIENT_STOP {
            position,
            color: with_alpha(tone, alpha * shown),
        });
        let scale = 96.0 / v.dpi as f32;
        let x = |edge: f32| edge - v.content_left as f32 * scale;
        let NotchShape { height, radius, .. } = v.shape;
        let mut line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
        line.startPoint.X = 200.0;
        line.endPoint.X = 340.0;
        line.endPoint.Y = height;
        // SAFETY: The stops live for the call. Both objects belong to this context and are
        // released after the fill.
        unsafe {
            let target: &ID2D1RenderTarget = &self.target;
            let Ok(stops) =
                target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            else {
                return;
            };
            let Ok(brush) = self.target.CreateLinearGradientBrush(&line, None, &stops) else {
                return;
            };
            let bounds = D2D1_ROUNDED_RECT {
                rect: rect([x(v.shape.left), 0.0, x(v.shape.right), height]),
                radiusX: radius,
                radiusY: radius,
            };
            self.target.FillRoundedRectangle(&bounds, &brush);
        }
        let area = [x(v.shape.left), x(v.shape.right), height];
        // SAFETY: The clip is balanced within the active draw batch.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([area[0], 0.0, area[1], height]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        self.faded(shown, |s| {
            s.air(area, condition(code).0, day, d.scene(v.now));
        });
        // SAFETY: This balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };
    }

    /// A line with round ends.
    pub(super) fn streak(&self, from: [f32; 2], to: [f32; 2], stroke: f32, ink: u32, alpha: f32) {
        let point = |[x, y]: [f32; 2]| {
            let mut point = D2D1_ELLIPSE::default().point;
            point.X = x;
            point.Y = y;
            point
        };
        // SAFETY: The current batch, brush and stroke style belong to this context.
        unsafe {
            self.brush.SetColor(&with_alpha(ink, alpha));
            let round = self.icons.round();
            self.target
                .DrawLine(point(from), point(to), &self.brush, stroke, round);
        }
    }

    /// What falls, drifts or twinkles behind the page. It fades in below the header, and stays
    /// faint so the numbers in front of it remain easy to read.
    fn air(&self, [left, right, height]: [f32; 3], sky: Sky, day: bool, t: f32) {
        let width = right - left;
        let fade = |y: f32| ((y - 30.0) / 70.0).clamp(0.0, 1.0);
        let ball = |[x, y]: [f32; 2], r: f32, ink: u32, alpha: f32| {
            self.fill_card([x - r, y - r, x + r, y + r], r, ink, alpha);
        };
        if matches!(
            sky,
            Sky::PartlyCloudy | Sky::Cloudy | Sky::Rain | Sky::Storm
        ) {
            let count = if sky == Sky::PartlyCloudy { 2 } else { 4 };
            for i in 0..count {
                let size = 150.0 + 90.0 * chance(i, 1);
                let speed = 5.0 + 6.0 * chance(i, 2);
                let place = chance(i, 3) + t * speed / (width + 2.0 * size);
                let x = left - size + place.fract() * (width + 2.0 * size);
                let y = 74.0 + 120.0 * chance(i, 4);
                self.shape(Icon::Cloud, [x, y], size, CLOUD, 0.045);
            }
        }
        match sky {
            Sky::Rain | Sky::Storm => {
                for i in 0..52 {
                    let near = chance(i, 5);
                    let speed = 210.0 + 190.0 * near;
                    let y = (chance(i, 6) + t * speed / (height + 30.0)).fract();
                    let y = y * (height + 30.0) - 20.0;
                    let long = 7.0 + 9.0 * near;
                    let x = left + chance(i, 7) * (width + 40.0) - y * 0.12;
                    let to = [x - long * 0.12, y + long];
                    let alpha = (0.12 + 0.24 * near) * fade(y);
                    self.streak([x, y], to, 0.9 + 0.5 * near, DROP, alpha);
                }
                if sky == Sky::Storm {
                    self.fill_card([left, 0.0, right, height], 22.0, WHITE, 0.2 * flash(t));
                }
            }
            Sky::Snow => {
                for i in 0..44 {
                    let near = chance(i, 5);
                    let speed = 16.0 + 26.0 * near;
                    let y = (chance(i, 6) + t * speed / (height + 10.0)).fract();
                    let y = y * (height + 10.0) - 5.0;
                    let sway = 9.0 * (t * (0.5 + near) + 6.0 * chance(i, 8)).sin();
                    let at = [left + chance(i, 7) * width + sway, y];
                    ball(at, 1.0 + 1.5 * near, WHITE, (0.25 + 0.35 * near) * fade(y));
                }
            }
            Sky::Fog => {
                for i in 0..6 {
                    let y = 70.0 + 38.0 * i as f32;
                    let sway = 26.0 * (t * 0.22 + 1.7 * i as f32).sin();
                    let [from, to] =
                        [0.05, 0.62].map(|side| left + width * (side + 0.3 * chance(i, 9)) + sway);
                    self.fill_card([from, y, to, y + 15.0], 7.5, CLOUD, 0.06);
                }
            }
            Sky::Clear | Sky::PartlyCloudy if day => {
                // Dust in the sunlight.
                for i in 0..16 {
                    let rise = (chance(i, 6) + t * (0.015 + 0.02 * chance(i, 5))).fract();
                    let y = height * (1.0 - rise);
                    let sway = 12.0 * (t * 0.4 + 6.0 * chance(i, 8)).sin();
                    let at = [left + chance(i, 7) * width + sway, y];
                    let glow = 0.5 + 0.5 * (t * 0.9 + 6.0 * chance(i, 9)).sin();
                    ball(at, 1.0 + 1.3 * chance(i, 5), SUN, 0.34 * glow * fade(y));
                }
            }
            Sky::Clear | Sky::PartlyCloudy => {
                for i in 0..38 {
                    let y = 46.0 + (height - 96.0) * chance(i, 6);
                    let glow = 0.5 + 0.5 * (t * (0.7 + chance(i, 5)) + 6.0 * chance(i, 8)).sin();
                    let at = [left + chance(i, 7) * width, y];
                    let alpha = (0.12 + 0.5 * glow * glow) * fade(y + 20.0);
                    ball(at, 0.6 + 0.7 * chance(i, 5), WHITE, alpha);
                }
                // A shooting star now and then.
                let (turn, part) = ((t / 7.0) as usize, t % 7.0);
                if (3.0..3.7).contains(&part) {
                    let part = (part - 3.0) / 0.7;
                    let x = left + width * (0.25 + 0.4 * chance(turn, 1)) + 120.0 * part;
                    let y = 60.0 + 40.0 * chance(turn, 2) + 34.0 * part;
                    let alpha = 0.8 * (part * std::f32::consts::PI).sin();
                    self.streak([x - 26.0, y - 7.4], [x, y], 1.3, WHITE, alpha);
                }
            }
            Sky::Cloudy => {}
        }
    }

    pub(super) fn weather(&self, v: &View<'_>, d: &Dashboard) {
        let now = unix_now();
        let Some(f) = &d.weather else {
            return self.no_weather(v, d);
        };
        self.card_alpha([20.0, 52.0, 248.0, 82.0], 15.0, WHITE, 0.08);
        for (span, bounds) in SPANS {
            let label = match span {
                Span::Today => "Today",
                Span::Tomorrow => "Tomorrow",
                Span::Week => "7 days",
            };
            let [l, _, r, _] = bounds;
            let ink = if span == d.span {
                self.card_alpha(bounds, 13.0, WHITE, 0.18);
                WHITE
            } else {
                let hot = d.fx.hover(Action::Span(span), v.now);
                self.card_alpha(bounds, 13.0, WHITE, 0.07 * hot);
                SOFT
            };
            self.write(
                [(l + r) / 2.0, 71.3],
                r - l,
                label,
                (12.0, 600, ink),
                Middle,
            );
        }
        let age = f.age(now);
        let (age, ink) = match d.outlook {
            Outlook::Offline => (format!("Offline  ·  {age}"), WARN),
            Outlook::NoLocation => (format!("Location is off  ·  {age}"), WARN),
            Outlook::Checking | Outlook::Ready => (format!("Updated {age}"), SOFT),
        };
        self.write([518.0, 71.0], 220.0, &age, (11.0, 500, ink), End);
        self.faded(d.fx.view(v.now), |s| match d.span {
            Span::Week => s.week(d, f, now),
            span => s.day(d, f, span, now, d.scene(v.now)),
        });
    }

    fn day(&self, d: &Dashboard, f: &Forecast, span: Span, now: i64, t: f32) {
        let unit = d.config.weather.unit == "f";
        let percent = |value: f64| format!("{}%", value.round() as i64);
        let mut days = f.coming(now);
        let (Some(today), next) = (days.next(), days.next()) else {
            return;
        };
        let tomorrow = next.filter(|_| span == Span::Tomorrow);
        let day = tomorrow.unwrap_or(today);
        let name = NAMES[clock::weekday(day.at + f.offset)];
        let (heading, temperature, feels, code, light) = if tomorrow.is_some() {
            let high = format!("{name}  ·  Highest");
            (high, day.high, day.feels, day.code, true)
        } else {
            let time = clock::hour(now + f.offset);
            let heading = format!("{name}  ·  {time}");
            (heading, f.temperature, f.feels, f.code, f.day)
        };
        self.write([24.0, 108.0], 240.0, &heading, (12.0, 500, SOFT), Start);
        let text = degrees(temperature, unit);
        self.write([22.0, 156.0], 120.0, &text, (46.0, 650, WHITE), Start);
        let x = 22.0 + self.fonts.measure(&text, 46.0, 650).ceil() + 14.0;
        let title = condition(code).1;
        self.write([x, 136.0], 292.0 - x, title, (15.0, 600, WHITE), Start);
        let feels = format!("Feels like {}", degrees(feels, unit));
        self.write([x, 155.0], 292.0 - x, &feels, (12.0, 500, SOFT), Start);
        let range = format!(
            "H {}   L {}",
            degrees(day.high, unit),
            degrees(day.low, unit)
        );
        self.write([24.0, 178.0], 200.0, &range, (12.0, 500, SOFT), Start);

        let stats = if tomorrow.is_some() {
            [
                ("Rain", day.rain.map(percent)),
                ("Humidity", day.humidity.map(percent)),
                ("Wind", Some(speed(day.wind, unit))),
            ]
        } else {
            let pressure = format!("{} hPa", f.pressure.round() as i64);
            [
                ("Humidity", Some(percent(f.humidity))),
                ("Wind", Some(speed(f.wind, unit))),
                ("Pressure", Some(pressure)),
            ]
        };
        for (i, (label, value)) in stats.into_iter().enumerate() {
            let y = 113.0 + 23.0 * i as f32;
            let value = value.unwrap_or_else(|| "—".into());
            self.write([300.0, y], 60.0, label, (12.0, 500, SOFT), Start);
            self.write([418.0, y], 62.0, &value, (12.0, 650, WHITE), End);
        }
        self.scene([474.0, 128.0], code, light, t);

        self.card_alpha([20.0, 190.0, 520.0, 278.0], 13.0, WHITE, 0.07);
        let width = 500.0 / HOURS as f32;
        let mut hours = Vec::with_capacity(HOURS);
        if tomorrow.is_some() {
            hours.extend(f.daytime(day).take(HOURS));
        } else {
            hours.extend(f.next(now).take(HOURS));
        }
        let warmth = |hour: &&zenlid_core::weather::Hour| hour.temperature;
        let low = hours.iter().map(warmth).fold(f64::MAX, f64::min);
        let high = hours.iter().map(warmth).fold(f64::MIN, f64::max);
        // A change of a degree is no mountain.
        let spread = (high - low).max(4.0);
        let points: Vec<_> = hours
            .iter()
            .enumerate()
            .map(|(index, hour)| {
                let part = ((hour.temperature - low) / spread) as f32;
                let x = 20.0 + width * (index as f32 + 0.5);
                [x, 268.0 - 13.0 * part]
            })
            .collect();
        let _ = self.curve(&points, self.ink(SUN));
        for (index, (hour, &[x, y])) in hours.iter().zip(&points).enumerate() {
            let time = clock::hour(hour.at + f.offset);
            let (icon, tone) = picture(hour.code, hour.day);
            let temperature = degrees(hour.temperature, unit);
            self.write([x, 206.0], width, &time, (11.0, 500, SOFT), Middle);
            self.icon(icon, [x, 221.0], 18.0, self.ink(tone), 1.0);
            self.write(
                [x, y - 9.0],
                width,
                &temperature,
                (13.0, 600, WHITE),
                Middle,
            );
            let r = if index == 0 { 3.0 } else { 2.2 };
            self.fill_card([x - r, y - r, x + r, y + r], r, self.ink(WHITE), 1.0);
        }
    }

    /// A soft line through all points, level at each of them.
    fn curve(&self, points: &[[f32; 2]], ink: u32) -> Result<()> {
        let Some((first, rest)) = points.split_first() else {
            return Ok(());
        };
        let point = |[x, y]: [f32; 2]| {
            let mut point = D2D1_ELLIPSE::default().point;
            (point.X, point.Y) = (x, y);
            point
        };
        // SAFETY: The factory of this context owns the path, whose sink gets one figure and is
        // closed before the path is drawn in the active batch.
        unsafe {
            let path = self.target.GetFactory()?.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(point(*first), D2D1_FIGURE_BEGIN_HOLLOW);
            let mut from = *first;
            for &to in rest {
                let third = (to[0] - from[0]) / 3.0;
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: point([from[0] + third, from[1]]),
                    point2: point([to[0] - third, to[1]]),
                    point3: point(to),
                });
                from = to;
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.brush.SetColor(&with_alpha(ink, 1.0));
            self.target
                .DrawGeometry(&path, &self.brush, 2.0, self.icons.round());
        }
        Ok(())
    }

    fn week(&self, d: &Dashboard, f: &Forecast, now: i64) {
        let unit = d.config.weather.unit == "f";
        const GAP: f32 = 6.0;
        let width = (500.0 - 6.0 * GAP) / 7.0;
        let days: Vec<_> = f.coming(now).take(7).collect();
        let low = days.iter().map(|day| day.low).fold(f64::MAX, f64::min);
        let high = days.iter().map(|day| day.high).fold(f64::MIN, f64::max);
        let place = |value: f64| 214.0 - 40.0 * ((value - low) / (high - low).max(1.0)) as f32;
        for (index, day) in days.into_iter().enumerate() {
            let left = 20.0 + (width + GAP) * index as f32;
            let x = left + width / 2.0;
            let alpha = if index == 0 { 0.16 } else { 0.07 };
            self.card_alpha([left, 94.0, left + width, 278.0], 13.0, WHITE, alpha);
            let name = if index == 0 {
                "Today"
            } else {
                &NAMES[clock::weekday(day.at + f.offset)][..3]
            };
            self.write([x, 114.0], width, name, (12.0, 600, WHITE), Middle);
            let (icon, tone) = picture(day.code, true);
            self.icon(icon, [x, 136.0], 24.0, self.ink(tone), 1.0);
            let (warm, cold) = (degrees(day.high, unit), degrees(day.low, unit));
            self.write([x, 166.0], width, &warm, (14.0, 650, WHITE), Middle);
            // Every bar shows where this day lies between the coldest and warmest of the week.
            self.card_alpha([x - 2.5, 174.0, x + 2.5, 214.0], 2.5, WHITE, 0.12);
            let bar = [
                x - 2.5,
                place(day.high),
                x + 2.5,
                place(day.low).max(place(day.high) + 5.0),
            ];
            self.fill_card(bar, 2.5, self.ink(SUN), 0.95);
            self.write([x, 231.0], width, &cold, (13.0, 500, SOFT), Middle);
            if let Some(rain) = day.rain {
                let rain = format!("{}%", rain.round() as i64);
                self.write([x, 265.0], width, &rain, (11.0, 600, DROP), Middle);
            }
        }
    }

    /// A moving picture of the sky, built from the filled outlines of the icons.
    fn scene(&self, [x, y]: [f32; 2], code: u32, day: bool, t: f32) {
        let sky = condition(code).0;
        let bob = |speed: f32, far: f32| far * (t * speed).sin();
        let light = |at: [f32; 2], radius: f32| {
            let circle = |r: f32| [at[0] - r, at[1] - r, at[0] + r, at[1] + r];
            if day {
                let breath = 0.5 + 0.5 * (t * 1.3).sin();
                for (size, alpha) in [(1.95, 0.07), (1.5, 0.12)] {
                    let r = radius * (size + 0.12 * breath);
                    self.card_alpha(circle(r), r, SUN, alpha);
                }
                for i in 0..12 {
                    let angle = (i as f32 / 12.0 + t / 48.0) * std::f32::consts::TAU;
                    let long = if i % 2 == 0 { 0.42 } else { 0.26 };
                    let [from, to] = [1.26, 1.26 + long + 0.08 * breath].map(|r| {
                        [
                            at[0] + radius * r * angle.cos(),
                            at[1] + radius * r * angle.sin(),
                        ]
                    });
                    self.streak(from, to, radius * 0.11, self.ink(SUN), 0.95);
                }
                self.fill_card(circle(radius), radius, self.ink(SUN), 1.0);
            } else {
                let r = radius * 1.6;
                self.card_alpha(circle(r), r, MOON, 0.06 + 0.02 * (t * 1.1).sin());
                self.shape(Icon::Moon, at, radius * 2.7, self.ink(MOON), 1.0);
            }
        };
        let cloud = |[x, y]: [f32; 2], size: f32, ink: u32| {
            self.shape(Icon::Cloud, [x, y], size, self.ink(ink), 1.0);
        };
        match sky {
            Sky::Clear => return light([x, y], 22.0),
            Sky::PartlyCloudy => {
                light([x + 13.0, y - 14.0], 15.0);
                return cloud([x - 4.0 + bob(0.7, 2.5), y + 4.0], 74.0, CLOUD);
            }
            _ => {}
        }
        let lift = if sky == Sky::Cloudy { 0.0 } else { 10.0 };
        cloud([x + 11.0 - bob(0.6, 3.0), y - 9.0 - lift], 58.0, SHADE);
        cloud([x - 4.0 + bob(0.7, 2.0), y - lift], 74.0, CLOUD);
        for i in 0..4 {
            let part = (t * if sky == Sky::Snow { 0.45 } else { 1.5 } + 0.37 * i as f32).fract();
            // Everything leaves the cloud softly and is gone before it reaches the hours.
            let alpha = (part * 5.0).min((1.0 - part) * 3.0).min(1.0);
            let at = [x - 24.0 + 13.0 * i as f32, y + 13.0 + 26.0 * part];
            match sky {
                Sky::Rain => {
                    let to = [at[0] - 1.4, at[1] + 9.0];
                    self.streak(at, to, 2.6, self.ink(DROP), alpha);
                }
                Sky::Snow => {
                    let x = at[0] + 3.0 * (t * 2.0 + i as f32).sin();
                    let flake = [x - 2.6, at[1], x + 2.6, at[1] + 5.2];
                    self.fill_card(flake, 2.6, self.ink(WHITE), alpha);
                }
                Sky::Fog => {
                    let sway = 5.0 * (t * 0.8 + 1.4 * i as f32).sin();
                    let y = y + 20.0 + 7.0 * i as f32;
                    let half = 30.0 - 5.0 * i as f32;
                    self.streak(
                        [x - 4.0 - half + sway, y],
                        [x - 4.0 + half + sway, y],
                        3.0,
                        self.ink(CLOUD),
                        0.5,
                    );
                }
                _ => {}
            }
        }
        if sky == Sky::Storm {
            let glow = 0.65 + 0.35 * flash(t);
            self.shape(Icon::Bolt, [x - 4.0, y + 26.0], 34.0, self.ink(SUN), glow);
        }
    }

    fn no_weather(&self, v: &View<'_>, d: &Dashboard) {
        let (title, hint) = if d.config.weather.source().is_none() {
            ("Where are you?", "Choose a city in Settings")
        } else {
            match d.outlook {
                Outlook::NoLocation => ("Location is off in Windows", "Choose a city in Settings"),
                Outlook::Offline => ("Weather unavailable", "Zenlid keeps trying"),
                Outlook::Checking | Outlook::Ready => ("Checking the weather…", ""),
            }
        };
        self.icon(Icon::CloudSun, [270.0, 86.0], 34.0, self.ink(MUTED), 1.0);
        self.write([270.0, 130.0], 460.0, title, (16.0, 600, WHITE), Middle);
        let link = d.weather_link();
        let hot = link && d.fx.hover(Action::Settings, v.now) > 0.5;
        let ink = match (link, hot) {
            (true, true) => WHITE,
            (true, false) => ACCENT,
            (false, _) => MUTED,
        };
        self.write([270.0, 153.0], 460.0, hint, (12.0, 500, ink), Middle);
    }

    pub(super) fn weather_compact(&self, d: &Dashboard, left: f32, width: f32) {
        let Some(f) = d.weather_closed(unix_now()) else {
            return;
        };
        let text = degrees(f.temperature, d.config.weather.unit == "f");
        let (icon, tone) = picture(f.code, f.day);
        self.icon(icon, [left + 8.0, 15.5], 16.0, self.ink(tone), 1.0);
        self.write(
            [left + 21.0, 20.5],
            (width - 21.0).max(0.0),
            &text,
            (14.0, 600, WHITE),
            Start,
        );
    }
}
