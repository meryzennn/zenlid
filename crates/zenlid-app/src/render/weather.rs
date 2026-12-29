//! The Weather page and its trace in the closed notch.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::{
    clock,
    dashboard::{Action, Dashboard, Outlook},
    runtime::unix_now,
};
use zenlid_core::weather::{HOURS, Sky, condition, degrees};

pub(super) const WEATHER: u32 = 0x5ab8ff;
const SUN: u32 = 0xffc24b;
const SOFT: u32 = 0xcbcbd1;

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

impl Renderer {
    pub(super) fn weather(&self, v: &View<'_>, d: &Dashboard) {
        let now = unix_now();
        let Some(f) = &d.weather else {
            return self.no_weather(v, d);
        };
        let unit = d.config.weather.unit == "f";
        let (icon, tone) = picture(f.code, f.day);
        self.icon(icon, [52.0, 84.0], 44.0, self.ink(tone), 1.0);
        let temperature = degrees(f.temperature, unit);
        self.write([88.0, 98.0], 110.0, &temperature, (38.0, 650, WHITE), Start);
        let x = 88.0 + self.fonts.measure(&temperature, 38.0, 650).ceil() + 14.0;
        let title = condition(f.code).1;
        self.write([x, 81.0], 510.0 - x, title, (16.0, 600, WHITE), Start);
        let detail = format!(
            "{}   ·   H {}   L {}",
            d.config.weather.place(),
            degrees(f.high, unit),
            degrees(f.low, unit)
        );
        self.write([x, 101.0], 510.0 - x, &detail, (13.0, 500, MUTED), Start);

        self.card([20.0, 118.0, 520.0, 188.0], 13.0, CARD);
        let width = 500.0 / HOURS as f32;
        for (index, hour) in f.next(now).enumerate() {
            let x = 20.0 + width * (index as f32 + 0.5);
            let time = clock::hour(hour.at + f.offset);
            let (icon, tone) = picture(hour.code, hour.day);
            let temperature = degrees(hour.temperature, unit);
            self.write([x, 135.0], width, &time, (11.0, 500, MUTED), Middle);
            self.icon(icon, [x, 152.0], 18.0, self.ink(tone), 1.0);
            self.write([x, 179.0], width, &temperature, (13.0, 600, WHITE), Middle);
        }
        let age = f.age(now);
        let (age, ink) = match d.outlook {
            Outlook::Offline => (format!("Offline   ·   Updated {age}"), ACCENT),
            Outlook::NoLocation => (format!("Location is off   ·   Updated {age}"), ACCENT),
            Outlook::Checking | Outlook::Ready => (format!("Updated {age}"), MUTED),
        };
        self.write([24.0, 204.0], 300.0, &age, (11.0, 500, ink), Start);
        let source = "Weather data by Open-Meteo.com";
        self.write([516.0, 204.0], 200.0, source, (11.0, 500, MUTED), End);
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

    /// The current temperature behind its icon, starting or ending at `x`.
    pub(super) fn weather_compact(&self, d: &Dashboard, x: f32, end: bool) -> bool {
        let Some(f) = d.weather_closed(unix_now()) else {
            return false;
        };
        let text = degrees(f.temperature, d.config.weather.unit == "f");
        let width = 21.0 + self.fonts.measure(&text, 14.0, 600).ceil();
        let left = if end { x - width } else { x };
        let (icon, tone) = picture(f.code, f.day);
        self.icon(icon, [left + 8.0, 15.5], 16.0, self.ink(tone), 1.0);
        self.write([left + 21.0, 20.5], 60.0, &text, (14.0, 600, WHITE), Start);
        true
    }
}
