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
        let tone = tint(code, day);
        let stops = [(0.12, 0.0), (1.0, 0.95)].map(|(position, alpha)| D2D1_GRADIENT_STOP {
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
            Outlook::Offline => (format!("Offline  ·  {age}"), ACCENT),
            Outlook::NoLocation => (format!("Location is off  ·  {age}"), ACCENT),
            Outlook::Checking | Outlook::Ready => (format!("Updated {age}"), SOFT),
        };
        self.write([518.0, 71.0], 220.0, &age, (11.0, 500, ink), End);
        self.faded(d.fx.view(v.now), |s| match d.span {
            Span::Week => s.week(d, f, now),
            span => s.day(d, f, span, now),
        });
    }

    fn day(&self, d: &Dashboard, f: &Forecast, span: Span, now: i64) {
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
        self.scene([474.0, 128.0], code, light);

        self.card_alpha([20.0, 190.0, 520.0, 256.0], 13.0, WHITE, 0.07);
        let width = 500.0 / HOURS as f32;
        let mut hours = [None; HOURS];
        if tomorrow.is_some() {
            hours
                .iter_mut()
                .zip(f.daytime(day))
                .for_each(|(slot, hour)| *slot = Some(hour));
        } else {
            hours
                .iter_mut()
                .zip(f.next(now))
                .for_each(|(slot, hour)| *slot = Some(hour));
        }
        for (index, hour) in hours.into_iter().flatten().enumerate() {
            let x = 20.0 + width * (index as f32 + 0.5);
            let time = clock::hour(hour.at + f.offset);
            let (icon, tone) = picture(hour.code, hour.day);
            let temperature = degrees(hour.temperature, unit);
            self.write([x, 206.0], width, &time, (11.0, 500, SOFT), Middle);
            self.icon(icon, [x, 222.0], 18.0, self.ink(tone), 1.0);
            self.write([x, 248.0], width, &temperature, (13.0, 600, WHITE), Middle);
        }
    }

    fn week(&self, d: &Dashboard, f: &Forecast, now: i64) {
        let unit = d.config.weather.unit == "f";
        const GAP: f32 = 6.0;
        let width = (500.0 - 6.0 * GAP) / 7.0;
        for (index, day) in f.coming(now).take(7).enumerate() {
            let left = 20.0 + (width + GAP) * index as f32;
            let x = left + width / 2.0;
            let alpha = if index == 0 { 0.16 } else { 0.07 };
            self.card_alpha([left, 94.0, left + width, 256.0], 13.0, WHITE, alpha);
            let name = if index == 0 {
                "Today"
            } else {
                &NAMES[clock::weekday(day.at + f.offset)][..3]
            };
            self.write([x, 116.0], width, name, (12.0, 600, WHITE), Middle);
            let (icon, tone) = picture(day.code, true);
            self.icon(icon, [x, 144.0], 26.0, self.ink(tone), 1.0);
            let (high, low) = (degrees(day.high, unit), degrees(day.low, unit));
            self.write([x, 185.0], width, &high, (17.0, 650, WHITE), Middle);
            self.write([x, 206.0], width, &low, (13.0, 500, SOFT), Middle);
            if let Some(rain) = day.rain {
                let rain = format!("{}%", rain.round() as i64);
                self.write([x, 239.0], width, &rain, (11.0, 600, DROP), Middle);
            }
        }
    }

    /// A picture of the sky, built from the filled outlines of the icons.
    fn scene(&self, [x, y]: [f32; 2], code: u32, day: bool) {
        let sky = condition(code).0;
        let light = |at: [f32; 2], radius: f32| {
            let circle = |r: f32| [at[0] - r, at[1] - r, at[0] + r, at[1] + r];
            if day {
                self.card_alpha(circle(radius * 1.45), radius * 1.45, SUN, 0.16);
                self.fill_card(circle(radius), radius, self.ink(SUN), 1.0);
            } else {
                self.shape(Icon::Moon, at, radius * 2.7, self.ink(MOON), 1.0);
            }
        };
        let cloud = |[x, y]: [f32; 2], size: f32, ink: u32| {
            self.shape(Icon::Cloud, [x, y], size, self.ink(ink), 1.0);
        };
        match sky {
            Sky::Clear => return light([x, y], 25.0),
            Sky::PartlyCloudy => {
                light([x + 13.0, y - 14.0], 17.0);
                return cloud([x - 4.0, y + 4.0], 74.0, CLOUD);
            }
            _ => {}
        }
        let lift = if matches!(sky, Sky::Cloudy) {
            0.0
        } else {
            10.0
        };
        cloud([x + 11.0, y - 9.0 - lift], 58.0, SHADE);
        cloud([x - 4.0, y - lift], 74.0, CLOUD);
        for i in 0..3 {
            let at = [x - 22.0 + 18.0 * i as f32, y + 25.0];
            match sky {
                Sky::Rain => {
                    let height = if i == 1 { 15.0 } else { 11.0 };
                    let drop = [at[0], at[1], at[0] + 3.5, at[1] + height];
                    self.fill_card(drop, 1.7, self.ink(DROP), 1.0);
                }
                Sky::Snow => {
                    let y = at[1] + if i == 1 { 8.0 } else { 2.0 };
                    let flake = [at[0], y, at[0] + 5.5, y + 5.5];
                    self.fill_card(flake, 2.7, self.ink(WHITE), 1.0);
                }
                Sky::Fog => {
                    let y = y + 24.0 + 7.0 * i as f32;
                    let inset = if i == 1 { 6.0 } else { 0.0 };
                    let bar = [x - 32.0 + inset, y, x + 26.0 - inset, y + 3.0];
                    self.fill_card(bar, 1.5, self.ink(SHADE), 1.0);
                }
                _ => {}
            }
        }
        if sky == Sky::Storm {
            self.shape(Icon::Bolt, [x - 4.0, y + 26.0], 34.0, self.ink(SUN), 1.0);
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

    /// Width of the icon and the temperature in the closed notch.
    pub(super) fn weather_width(&self, d: &Dashboard) -> f32 {
        d.weather_closed(unix_now()).map_or(0.0, |f| {
            let text = degrees(f.temperature, d.config.weather.unit == "f");
            21.0 + self.fonts.measure(&text, 14.0, 600).ceil()
        })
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
