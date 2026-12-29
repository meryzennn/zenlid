//! Forecasts and city search results from Open-Meteo.

use serde::{Deserialize, Serialize};
use std::fmt::Write;

pub const FORECAST_HOST: &str = "api.open-meteo.com";
pub const SEARCH_HOST: &str = "geocoding-api.open-meteo.com";
/// Hours shown at once.
pub const HOURS: usize = 6;

/// Where the forecast is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Place(f64, f64),
    /// Windows knows the position.
    Windows,
}

/// Temperatures are Celsius and times are Unix seconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hour {
    pub at: i64,
    pub temperature: f64,
    pub code: u32,
    pub day: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forecast {
    /// When it was received.
    pub at: i64,
    pub latitude: f64,
    pub longitude: f64,
    /// Seconds between UTC and the clocks at that place.
    pub offset: i64,
    pub temperature: f64,
    pub code: u32,
    pub day: bool,
    pub high: f64,
    pub low: f64,
    pub hours: Vec<Hour>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    /// The name with its region and country, to tell equal names apart.
    pub label: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Storm,
}

/// Two decimals are about one kilometer: enough for weather, and less revealing.
#[must_use]
pub fn forecast_path(latitude: f64, longitude: f64) -> String {
    format!(
        "/v1/forecast?latitude={latitude:.2}&longitude={longitude:.2}\
         &current=temperature_2m,weather_code,is_day\
         &hourly=temperature_2m,weather_code,is_day&forecast_hours=24\
         &daily=temperature_2m_max,temperature_2m_min&forecast_days=1\
         &timezone=auto&timeformat=unixtime"
    )
}

#[must_use]
pub fn search_path(query: &str) -> String {
    let mut path = String::from("/v1/search?count=10&language=en&format=json&name=");
    for byte in query.bytes() {
        if byte.is_ascii_alphanumeric() {
            path.push(byte.into());
        } else {
            let _ = write!(path, "%{byte:02X}");
        }
    }
    path
}

/// Results of a city search, without villages that look the same as an earlier result.
/// An answer without results is an empty list.
#[must_use]
pub fn places(bytes: &[u8]) -> Option<Vec<Place>> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        results: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        name: String,
        latitude: f64,
        longitude: f64,
        admin1: Option<String>,
        country: Option<String>,
    }
    let answer: Answer = serde_json::from_slice(bytes).ok()?;
    let clean = |text: &str| !text.is_empty() && !text.contains(char::is_control);
    let mut places = Vec::<Place>::new();
    for entry in answer.results {
        if !clean(&entry.name) || !valid_place(entry.latitude, entry.longitude) {
            continue;
        }
        let mut label = entry.name.clone();
        for part in [entry.admin1, entry.country].into_iter().flatten() {
            if clean(&part) && part != entry.name {
                let _ = write!(label, ", {part}");
            }
        }
        if places.iter().all(|place| place.label != label) {
            places.push(Place {
                name: entry.name,
                label,
                latitude: entry.latitude,
                longitude: entry.longitude,
            });
        }
    }
    Some(places)
}

#[must_use]
pub fn valid_place(latitude: f64, longitude: f64) -> bool {
    (-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude)
}

impl Forecast {
    /// Reads an answer for `forecast_path` that arrived at `now`.
    #[must_use]
    pub fn parse(bytes: &[u8], now: i64, latitude: f64, longitude: f64) -> Option<Self> {
        #[derive(Deserialize)]
        struct Answer {
            utc_offset_seconds: i64,
            current: Current,
            hourly: Hourly,
            daily: Daily,
        }
        #[derive(Deserialize)]
        struct Current {
            temperature_2m: f64,
            weather_code: u32,
            is_day: u8,
        }
        #[derive(Deserialize)]
        struct Hourly {
            time: Vec<i64>,
            temperature_2m: Vec<Option<f64>>,
            weather_code: Vec<Option<u32>>,
            is_day: Vec<Option<u8>>,
        }
        #[derive(Deserialize)]
        struct Daily {
            temperature_2m_max: Vec<f64>,
            temperature_2m_min: Vec<f64>,
        }
        let answer: Answer = serde_json::from_slice(bytes).ok()?;
        let hourly = answer.hourly;
        let hours = hourly
            .time
            .into_iter()
            .zip(hourly.temperature_2m)
            .zip(hourly.weather_code)
            .zip(hourly.is_day)
            .filter_map(|(((at, temperature), code), day)| {
                Some(Hour {
                    at,
                    temperature: temperature?,
                    code: code?,
                    day: day? == 1,
                })
            })
            .collect();
        Some(Self {
            at: now,
            latitude,
            longitude,
            offset: answer.utc_offset_seconds,
            temperature: answer.current.temperature_2m,
            code: answer.current.weather_code,
            day: answer.current.is_day == 1,
            high: *answer.daily.temperature_2m_max.first()?,
            low: *answer.daily.temperature_2m_min.first()?,
            hours,
        })
    }

    /// Whether this forecast answers the question. Windows may report any place.
    #[must_use]
    pub fn fits(&self, source: Source) -> bool {
        match source {
            Source::Place(latitude, longitude) => {
                (self.latitude, self.longitude) == (latitude, longitude)
            }
            Source::Windows => true,
        }
    }

    /// The hours that have not started yet.
    pub fn next(&self, now: i64) -> impl Iterator<Item = &Hour> {
        self.hours
            .iter()
            .filter(move |hour| hour.at > now)
            .take(HOURS)
    }

    /// How long ago it was received, such as `5 min ago`.
    #[must_use]
    pub fn age(&self, now: i64) -> String {
        match (now - self.at) / 60 {
            i64::MIN..=0 => "just now".into(),
            minutes @ 1..=59 => format!("{minutes} min ago"),
            minutes @ 60..=1439 => format!("{}h ago", minutes / 60),
            minutes => format!("{}d ago", minutes / 1440),
        }
    }
}

/// Rounded, in the user's unit.
#[must_use]
pub fn degrees(celsius: f64, fahrenheit: bool) -> String {
    let value = if fahrenheit {
        celsius * 1.8 + 32.0
    } else {
        celsius
    };
    format!("{}°", value.round() as i64)
}

/// Explains a WMO weather code.
#[must_use]
pub fn condition(code: u32) -> (Sky, &'static str) {
    match code {
        0 => (Sky::Clear, "Clear"),
        1 => (Sky::Clear, "Mostly clear"),
        2 => (Sky::PartlyCloudy, "Partly cloudy"),
        45 | 48 => (Sky::Fog, "Fog"),
        51 | 53 | 55 => (Sky::Rain, "Drizzle"),
        56 | 57 | 66 | 67 => (Sky::Rain, "Freezing rain"),
        61 => (Sky::Rain, "Light rain"),
        63 => (Sky::Rain, "Rain"),
        65 => (Sky::Rain, "Heavy rain"),
        80..=82 => (Sky::Rain, "Showers"),
        71 | 73 | 75 | 77 => (Sky::Snow, "Snow"),
        85 | 86 => (Sky::Snow, "Snow showers"),
        95 | 96 | 99 => (Sky::Storm, "Thunderstorm"),
        _ => (Sky::Cloudy, "Cloudy"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_517_000;

    fn answer() -> String {
        // The second hour has no data, as Open-Meteo reports it past the end of a model.
        r#"{"utc_offset_seconds":25200,
            "current":{"time":1798516800,"temperature_2m":28.7,"weather_code":2,"is_day":1},
            "hourly":{"time":[1798516800,1798520400,1798524000,1798527600],
                "temperature_2m":[28.5,null,29.3,26.4],"weather_code":[2,2,61,0],"is_day":[1,1,1,0]},
            "daily":{"time":[1798477200],"temperature_2m_max":[29.8],"temperature_2m_min":[20.6]}}"#
            .into()
    }

    #[test]
    fn a_forecast_shows_only_coming_hours_and_skips_gaps() {
        let forecast = Forecast::parse(answer().as_bytes(), NOW, -6.9, 107.6).unwrap();
        assert_eq!(
            (forecast.temperature, forecast.code, forecast.day),
            (28.7, 2, true)
        );
        assert_eq!(
            (forecast.high, forecast.low, forecast.offset),
            (29.8, 20.6, 25200)
        );
        let next: Vec<_> = forecast.next(NOW).map(|h| (h.code, h.day)).collect();
        assert_eq!(next, [(61, true), (0, false)]);
        assert_eq!(forecast.next(NOW + 86_400).count(), 0);
        assert!(forecast.fits(Source::Place(-6.9, 107.6)) && forecast.fits(Source::Windows));
        assert!(!forecast.fits(Source::Place(-6.9, 107.7)));
        let saved = serde_json::to_vec(&forecast).unwrap();
        assert_eq!(
            serde_json::from_slice::<Forecast>(&saved).unwrap(),
            forecast
        );
    }

    #[test]
    fn incomplete_answers_are_rejected() {
        for bad in [
            r#"{"error":true,"reason":"Latitude must be in range"}"#.to_string(),
            answer().replace("[29.8]", "[]"),
            answer().replace(r#""temperature_2m":28.7,"#, ""),
            String::new(),
        ] {
            assert!(
                Forecast::parse(bad.as_bytes(), NOW, 0.0, 0.0).is_none(),
                "{bad}"
            );
        }
    }

    #[test]
    fn requests_escape_names_and_send_a_rounded_position() {
        assert!(search_path("São Paulo&x=1").ends_with("name=S%C3%A3o%20Paulo%26x%3D1"));
        assert!(forecast_path(-6.92222, 107.60694).contains("latitude=-6.92&longitude=107.61&"));
        assert!(!forecast_path(-6.92222, 107.60694).contains(char::is_whitespace));
    }

    #[test]
    fn search_results_name_their_region_once() {
        let found = places(
            br#"{"results":[
                {"name":"Bandung","latitude":-6.92,"longitude":107.6,"admin1":"West Java","country":"Indonesia"},
                {"name":"Singapore","latitude":1.29,"longitude":103.85,"country":"Singapore"},
                {"name":"Bandung","latitude":-7.5,"longitude":112.0,"admin1":"West Java","country":"Indonesia"},
                {"name":"Bad\u0007","latitude":1.0,"longitude":1.0},
                {"name":"Nowhere","latitude":91.0,"longitude":1.0}]}"#,
        )
        .unwrap();
        let labels: Vec<_> = found.iter().map(|place| place.label.as_str()).collect();
        assert_eq!(labels, ["Bandung, West Java, Indonesia", "Singapore"]);
        assert_eq!(places(br#"{"generationtime_ms":0.5}"#), Some(Vec::new()));
        assert_eq!(places(b"<html>"), None);
    }

    #[test]
    fn numbers_read_naturally() {
        assert_eq!([degrees(-0.4, false), degrees(-0.6, false)], ["0°", "-1°"]);
        assert_eq!([degrees(28.7, true), degrees(-40.0, true)], ["84°", "-40°"]);
        let forecast = Forecast::parse(answer().as_bytes(), NOW, 0.0, 0.0).unwrap();
        for (seconds, text) in [
            (-500, "just now"),
            (59, "just now"),
            (60, "1 min ago"),
            (3_599, "59 min ago"),
            (7_200, "2h ago"),
            (200_000, "2d ago"),
        ] {
            assert_eq!(forecast.age(NOW + seconds), text);
        }
    }
}
