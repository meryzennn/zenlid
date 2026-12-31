//! The Hijri calendar from the position of the moon, and the days on which people fast.
//!
//! A month starts on the day after the first evening on which the new crescent counts. What
//! counts differs by region, so the same day can have two dates.
//!
//! The rules here are the published ones. An authority may still decide otherwise after it
//! looked for the moon, which is why the app lets people move the date by a day.

use crate::prayer::{Side, Sky, mean_noon};

const DAY: i64 = 24 * 3600;
/// Julian centuries are counted from noon on 2000-01-01.
const J2000: f64 = 946_728_000.0;
const CENTURY: f64 = 36_525.0 * DAY as f64;
/// The mean time from one new moon to the next, in days.
const LUNATION: f64 = 29.530_588_861;
/// The first month of this year began with the new moon that has the number 3.
const FIRST_YEAR: i64 = 1421;

const MONTHS: [&str; 12] = [
    "Muharram",
    "Safar",
    "Rabi al-Awwal",
    "Rabi al-Thani",
    "Jumada al-Ula",
    "Jumada al-Akhirah",
    "Rajab",
    "Shaban",
    "Ramadan",
    "Shawwal",
    "Dhul-Qadah",
    "Dhul-Hijjah",
];
const RAMADAN: u8 = 9;

/// When a new crescent counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crescent {
    /// Three degrees high at sunset somewhere in Indonesia, and 6.4 degrees from the sun as
    /// measured from the center of the earth. Regulation 1 of 2026 of the ministry says so.
    Indonesia,
    /// The same numbers, but measured from the ground in the west of Malaysia. Singapore and
    /// Brunei do the same.
    Malaysia,
    /// New before sunset in Makkah, where the moon sets after the sun.
    UmmAlQura,
}

impl Crescent {
    /// The rule that belongs to a method for prayer times.
    #[must_use]
    pub fn of(method: &str) -> Self {
        match method {
            "kemenag" => Self::Indonesia,
            "jakim" | "singapore" => Self::Malaysia,
            _ => Self::UmmAlQura,
        }
    }

    /// Seconds east of UTC.
    const fn offset(self) -> i64 {
        match self {
            Self::Indonesia => 7 * 3600,
            Self::Malaysia => 8 * 3600,
            Self::UmmAlQura => 3 * 3600,
        }
    }

    /// Latitudes and longitudes from which the moon is looked for.
    const fn places(self) -> &'static [(f64, f64)] {
        match self {
            // Along the west and the south, from Sabang to Kupang. The moon is highest at one
            // end or the other, depending on the season.
            Self::Indonesia => &[
                (5.9, 95.2),
                (2.5, 96.4),
                (-2.8, 100.2),
                (-5.2, 103.9),
                (-7.0, 106.5),
                (-7.7, 108.5),
                (-10.2, 123.6),
            ],
            Self::Malaysia => &[(6.3, 99.7)],
            Self::UmmAlQura => &[(21.4225, 39.8262)],
        }
    }

    fn counts(self, day: i64, new_moon: f64) -> bool {
        self.places().iter().any(|&(latitude, longitude)| {
            let sky = Sky {
                noon: mean_noon(day, self.offset(), longitude),
                latitude: latitude.to_radians(),
            };
            // The sun sets every day at these places.
            let sunset = sky.crossing(Side::Evening, -0.833);
            let Some(sunset) = sunset.filter(|sunset| new_moon <= *sunset) else {
                return false;
            };
            let moon = Moon::at(sunset);
            let altitude = moon.altitude(sunset, latitude, longitude);
            match self {
                // The upper edge of the moon, with refraction, like the sun.
                Self::UmmAlQura => altitude > -0.833,
                // The air lifts the moon by a quarter of a degree when it is that low. A
                // hundredth of a degree is about as good as this calculation gets.
                Self::Indonesia => {
                    altitude + 0.24 >= 3.0 && moon.apart_from_sun(sunset, None) >= 6.39
                }
                Self::Malaysia => {
                    // The calendar of JAKIM leaves the air out, and rounds 6.35 up.
                    let ground = Some((latitude, longitude));
                    altitude >= 3.0 && moon.apart_from_sun(sunset, ground) >= 6.34
                }
            }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hijri {
    pub year: i64,
    /// From 1 to 12.
    pub month: u8,
    pub day: u8,
}

impl Hijri {
    /// The date of a calendar day, which counts from 1970-01-01.
    #[must_use]
    pub fn on(day: i64, crescent: Crescent) -> Self {
        let new_moons = (day * DAY) as f64 - J2000;
        // The month began at this new moon, or at one next to it.
        let guess = (new_moons / DAY as f64 / LUNATION).round() as i64 + 1;
        for number in (guess - 3..=guess).rev() {
            let first = first_day(number, crescent);
            if first <= day {
                let months = number - 3;
                return Self {
                    year: FIRST_YEAR + months.div_euclid(12),
                    month: months.rem_euclid(12) as u8 + 1,
                    day: (day - first + 1) as u8,
                };
            }
        }
        unreachable!("three months contain every day")
    }

    #[must_use]
    pub fn month_name(self) -> &'static str {
        MONTHS[usize::from(self.month) - 1]
    }
}

/// The first day of the month that belongs to a new moon.
fn first_day(number: i64, crescent: Crescent) -> i64 {
    let new_moon = new_moon(number);
    let offset = crescent.offset();
    let day = (new_moon as i64 + offset).div_euclid(DAY);
    let evening = (day..day + 2).find(|day| crescent.counts(*day, new_moon));
    evening.unwrap_or(day + 2) + 1
}

/// Unix seconds of a new moon. Number 0 was on 2000-01-06. After Meeus, chapter 49, with the
/// terms above three seconds, which leaves about a minute.
fn new_moon(number: i64) -> f64 {
    let k = number as f64;
    let t = k / 1_236.85;
    let days = 5.097_66 + LUNATION * k + 0.000_154_37 * t * t;
    let e = 1.0 - 0.002_516 * t;
    let sun = (2.5534 + 29.105_356_70 * k).to_radians();
    let moon = (201.5643 + 385.816_935_28 * k + 0.010_758_2 * t * t).to_radians();
    let node = (160.7108 + 390.670_502_84 * k - 0.001_611_8 * t * t).to_radians();
    let turn = (124.7746 - 1.563_755_88 * k).to_radians();
    let shift = -0.407_20 * moon.sin()
        + 0.172_41 * e * sun.sin()
        + 0.016_08 * (2.0 * moon).sin()
        + 0.010_39 * (2.0 * node).sin()
        + 0.007_39 * e * (moon - sun).sin()
        - 0.005_14 * e * (moon + sun).sin()
        + 0.002_08 * e * e * (2.0 * sun).sin()
        - 0.001_11 * (moon - 2.0 * node).sin()
        - 0.000_57 * (moon + 2.0 * node).sin()
        + 0.000_56 * e * (2.0 * moon + sun).sin()
        - 0.000_42 * (3.0 * moon).sin()
        + 0.000_42 * e * (sun + 2.0 * node).sin()
        + 0.000_38 * e * (sun - 2.0 * node).sin()
        - 0.000_24 * e * (2.0 * moon - sun).sin()
        - 0.000_17 * turn.sin();
    // Clocks are about 69 seconds behind dynamical time in these decades.
    J2000 + (days + shift) * DAY as f64 - 69.0
}

/// The angle between the equator and the way of the sun, in radians.
fn tilt(centuries: f64) -> f64 {
    (23.439_291 - 0.013_004 * centuries).to_radians()
}

/// How far the sky has turned above a longitude, in radians.
fn sidereal(unix: f64, longitude: f64) -> f64 {
    let turned = 280.460_618_37 + 360.985_647_366_29 * (unix - J2000) / DAY as f64;
    (turned + longitude).to_radians()
}

/// The moon as seen from the center of the earth. After Meeus, chapter 47, with the terms
/// above 0.01 degrees.
struct Moon {
    /// Radians.
    longitude: f64,
    latitude: f64,
    /// Radians by which it is lower for someone who has it at the horizon.
    parallax: f64,
}

impl Moon {
    fn at(unix: f64) -> Self {
        let t = (unix + 69.0 - J2000) / CENTURY;
        let mean = 218.316_447_7 + 481_267.881_234_21 * t;
        let d = (297.850_192_1 + 445_267.111_403_4 * t).to_radians();
        let s = (357.529_109_2 + 35_999.050_290_9 * t).to_radians();
        let m = (134.963_396_4 + 477_198.867_505_5 * t).to_radians();
        let f = (93.272_095_0 + 483_202.017_523_3 * t).to_radians();
        let longitude = 6.288_774 * m.sin()
            + 1.274_027 * (2.0 * d - m).sin()
            + 0.658_314 * (2.0 * d).sin()
            + 0.213_618 * (2.0 * m).sin()
            - 0.185_116 * s.sin()
            - 0.114_332 * (2.0 * f).sin()
            + 0.058_793 * (2.0 * d - 2.0 * m).sin()
            + 0.057_066 * (2.0 * d - s - m).sin()
            + 0.053_322 * (2.0 * d + m).sin()
            + 0.045_758 * (2.0 * d - s).sin()
            - 0.040_923 * (s - m).sin()
            - 0.034_720 * d.sin()
            - 0.030_383 * (s + m).sin()
            + 0.015_327 * (2.0 * d - 2.0 * f).sin()
            - 0.012_528 * (m + 2.0 * f).sin()
            + 0.010_980 * (m - 2.0 * f).sin()
            + 0.010_675 * (4.0 * d - m).sin()
            + 0.010_034 * (3.0 * m).sin();
        let latitude = 5.128_122 * f.sin()
            + 0.280_602 * (m + f).sin()
            + 0.277_693 * (m - f).sin()
            + 0.173_237 * (2.0 * d - f).sin()
            + 0.055_413 * (2.0 * d - m + f).sin()
            + 0.046_271 * (2.0 * d - m - f).sin()
            + 0.032_573 * (2.0 * d + f).sin()
            + 0.017_198 * (2.0 * m + f).sin();
        let parallax = 0.950_8
            + 0.051_8 * m.cos()
            + 0.009_5 * (2.0 * d - m).cos()
            + 0.007_8 * (2.0 * d).cos()
            + 0.002_8 * (2.0 * m).cos();
        Self {
            longitude: (mean + longitude).to_radians(),
            latitude: latitude.to_radians(),
            parallax: parallax.to_radians(),
        }
    }

    /// Degrees between the centers of the moon and the sun, from the center of the earth or
    /// from a place on it.
    fn apart_from_sun(&self, unix: f64, place: Option<(f64, f64)>) -> f64 {
        let t = (unix - J2000) / CENTURY;
        let anomaly = (357.529_11 + 35_999.050_29 * t).to_radians();
        let sun = 280.466_46
            + 36_000.769_83 * t
            + (1.914_602 - 0.004_817 * t) * anomaly.sin()
            + 0.019_993 * (2.0 * anomaly).sin();
        let (sin, cos) = tilt(t).sin_cos();
        // Directions with the equator as their plane, and the distance of the moon as one.
        let direction = |longitude: f64, latitude: f64| {
            let [x, y, z] = [
                longitude.cos() * latitude.cos(),
                longitude.sin() * latitude.cos(),
                latitude.sin(),
            ];
            [x, y * cos - z * sin, y * sin + z * cos]
        };
        let sun = direction(sun.to_radians(), 0.0);
        let mut moon = direction(self.longitude, self.latitude);
        if let Some((latitude, longitude)) = place {
            let (up, out) = latitude.to_radians().sin_cos();
            let (sin, cos) = sidereal(unix, longitude).sin_cos();
            let earth = self.parallax.sin();
            for (moon, own) in moon.iter_mut().zip([out * cos, out * sin, up]) {
                *moon -= earth * own;
            }
        }
        let length = moon.iter().map(|part| part * part).sum::<f64>().sqrt();
        let along: f64 = moon.iter().zip(sun).map(|(moon, sun)| moon * sun).sum();
        (along / length).acos().to_degrees()
    }

    /// Degrees of the center above the horizon of a place, without refraction.
    fn altitude(&self, unix: f64, latitude: f64, longitude: f64) -> f64 {
        let t = (unix - J2000) / CENTURY;
        let tilt = tilt(t);
        let (sin, cos) = self.longitude.sin_cos();
        let right = (sin * tilt.cos() - self.latitude.tan() * tilt.sin()).atan2(cos);
        let up = self.latitude.sin() * tilt.cos() + self.latitude.cos() * tilt.sin() * sin;
        let hour = sidereal(unix, longitude) - right;
        let place = latitude.to_radians();
        let altitude = place.sin() * up + place.cos() * up.asin().cos() * hour.cos();
        let altitude = altitude.asin();
        (altitude - self.parallax * altitude.cos()).to_degrees()
    }
}

/// Why people fast on a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fast {
    Ramadan,
    Arafah,
    Ashura,
    WhiteDays,
    Monday,
    Thursday,
}

impl Fast {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ramadan => "Ramadan",
            Self::Arafah => "Arafah fast",
            Self::Ashura => "Ashura fast",
            Self::WhiteDays => "White days",
            Self::Monday => "Monday fast",
            Self::Thursday => "Thursday fast",
        }
    }
}

/// The fasts that someone keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fasts {
    pub ramadan: bool,
    /// Mondays and Thursdays.
    pub weekly: bool,
    /// The 13th, 14th and 15th of each month.
    pub white_days: bool,
    /// The day of Arafah, and the 9th and 10th of Muharram.
    pub arafah_ashura: bool,
}

impl Fasts {
    /// The most important fast of a day. The days of both feasts have none.
    #[must_use]
    pub fn on(self, day: i64, date: Hijri) -> Option<Fast> {
        let feast = match date.month {
            10 => date.day == 1,
            12 => (10..=13).contains(&date.day),
            _ => false,
        };
        if feast {
            return None;
        }
        match (date.month, date.day) {
            (RAMADAN, _) => return self.ramadan.then_some(Fast::Ramadan),
            (12, 9) if self.arafah_ashura => return Some(Fast::Arafah),
            (1, 9 | 10) if self.arafah_ashura => return Some(Fast::Ashura),
            (_, 13..=15) if self.white_days => return Some(Fast::WhiteDays),
            _ => {}
        }
        // The first day of 1970 was a Thursday.
        match day.rem_euclid(7) {
            0 if self.weekly => Some(Fast::Thursday),
            4 if self.weekly => Some(Fast::Monday),
            _ => None,
        }
    }

    /// The first day with a fast from `day` on, within a year.
    #[must_use]
    pub fn next(self, day: i64, date: impl Fn(i64) -> Hijri) -> Option<(i64, Fast)> {
        let mut today = date(day);
        for day in day..day + 390 {
            if let Some(fast) = self.on(day, today) {
                return Some((day, fast));
            }
            // Only the length of a month needs the moon.
            today = if today.day < 29 {
                let day = today.day + 1;
                Hijri { day, ..today }
            } else {
                date(day + 1)
            };
        }
        None
    }
}

/// Minutes from imsak to Fajr. Only the countries around Indonesia publish it.
#[must_use]
pub fn imsak_minutes(chosen: Option<u32>, crescent: Crescent) -> u32 {
    chosen
        .map(|minutes| minutes.min(60))
        .unwrap_or(match crescent {
            Crescent::Indonesia | Crescent::Malaysia => 10,
            Crescent::UmmAlQura => 0,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Days since 1970-01-01.
    fn day(year: i64, month: i64, day: i64) -> i64 {
        let year = if month < 3 { year - 1 } else { year };
        let month = (month + 9) % 12;
        365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 719_469
    }

    fn date(on: i64, crescent: Crescent) -> (i64, u8, u8) {
        let date = Hijri::on(on, crescent);
        (date.year, date.month, date.day)
    }

    #[test]
    fn indonesia_starts_its_months_when_the_ministry_did() {
        assert_eq!(day(1970, 1, 1), 0);
        // Decisions of the ministry, its calendar, and the public holidays on 1 Muharram, 12
        // Rabi al-Awwal and 27 Rajab.
        for (year, month, at) in [
            (1443, 9, day(2022, 4, 3)),
            (1443, 10, day(2022, 5, 2)),
            (1443, 12, day(2022, 7, 1)),
            (1444, 9, day(2023, 3, 23)),
            (1444, 10, day(2023, 4, 22)),
            (1444, 12, day(2023, 6, 20)),
            (1445, 7, day(2024, 1, 13)),
            (1445, 9, day(2024, 3, 12)),
            (1445, 10, day(2024, 4, 10)),
            (1445, 12, day(2024, 6, 8)),
            (1446, 1, day(2024, 7, 7)),
            (1446, 3, day(2024, 9, 5)),
            (1446, 7, day(2025, 1, 1)),
            (1446, 9, day(2025, 3, 1)),
            (1446, 10, day(2025, 3, 31)),
            (1446, 12, day(2025, 5, 28)),
            (1447, 1, day(2025, 6, 27)),
            (1447, 3, day(2025, 8, 25)),
            (1447, 7, day(2025, 12, 21)),
            (1447, 9, day(2026, 2, 19)),
            (1447, 10, day(2026, 3, 21)),
            (1447, 12, day(2026, 5, 18)),
            (1448, 1, day(2026, 6, 16)),
            (1448, 3, day(2026, 8, 14)),
            (1448, 7, day(2026, 12, 10)),
            (1448, 8, day(2027, 1, 9)),
            (1448, 9, day(2027, 2, 8)),
            (1448, 10, day(2027, 3, 10)),
            (1448, 12, day(2027, 5, 8)),
        ] {
            let found = date(at, Crescent::Indonesia);
            assert_eq!(found, (year, month, 1), "{year}-{month}");
        }
    }

    #[test]
    fn malaysia_starts_its_months_when_jakim_did() {
        for (year, month, at) in [
            (1446, 9, day(2025, 3, 2)),
            (1446, 12, day(2025, 5, 29)),
            (1447, 8, day(2026, 1, 20)),
            (1447, 9, day(2026, 2, 19)),
            (1447, 10, day(2026, 3, 21)),
            (1447, 11, day(2026, 4, 19)),
            (1447, 12, day(2026, 5, 18)),
            (1448, 1, day(2026, 6, 17)),
            (1448, 2, day(2026, 7, 16)),
            (1448, 3, day(2026, 8, 14)),
            (1448, 4, day(2026, 9, 13)),
            (1448, 5, day(2026, 10, 12)),
            (1448, 6, day(2026, 11, 11)),
            (1448, 7, day(2026, 12, 11)),
            (1448, 8, day(2027, 1, 10)),
            (1448, 9, day(2027, 2, 8)),
            (1448, 10, day(2027, 3, 10)),
            (1448, 11, day(2027, 4, 9)),
            (1448, 12, day(2027, 5, 8)),
            (1449, 1, day(2027, 6, 6)),
            (1449, 2, day(2027, 7, 6)),
            (1449, 3, day(2027, 8, 4)),
            (1449, 4, day(2027, 9, 2)),
            (1449, 5, day(2027, 10, 2)),
            (1449, 6, day(2027, 10, 31)),
            (1449, 7, day(2027, 11, 30)),
            (1449, 8, day(2027, 12, 29)),
        ] {
            let found = date(at, Crescent::Malaysia);
            assert_eq!(found, (year, month, 1), "{year}-{month}");
        }
    }

    #[test]
    fn the_moon_is_where_the_authorities_saw_it() {
        let sunset = |day, (latitude, longitude): (f64, f64)| {
            let sky = Sky {
                noon: mean_noon(day, 7 * 3600, longitude),
                latitude: latitude.to_radians(),
            };
            sky.crossing(Side::Evening, -0.833).unwrap()
        };
        let near = |found: f64, told: f64| assert!((found - told).abs() < 0.06, "{found} {told}");
        // BMKG for 9 December 2026: Sinabang, and Parigi with the air in between.
        let place = (2.48, 96.38);
        let at = sunset(day(2026, 12, 9), place);
        near(Moon::at(at).apart_from_sun(at, None), 6.51);
        let place = (-7.7, 108.5);
        let at = sunset(day(2026, 12, 9), place);
        near(Moon::at(at).altitude(at, place.0, place.1) + 0.24, 3.31);
        // MUIS for 28 February 2025, from the ground in Tuas.
        let place = (1.2949, 103.6305);
        let at = sunset(day(2025, 2, 28), place);
        near(Moon::at(at).apart_from_sun(at, Some(place)), 5.1);
    }

    #[test]
    fn makkah_follows_the_printed_calendar() {
        for (year, month, at) in [
            (1443, 9, day(2022, 4, 2)),
            (1444, 10, day(2023, 4, 21)),
            (1445, 9, day(2024, 3, 11)),
            (1446, 10, day(2025, 3, 30)),
            (1447, 9, day(2026, 2, 18)),
            (1447, 10, day(2026, 3, 20)),
        ] {
            assert_eq!(
                date(at, Crescent::UmmAlQura),
                (year, month, 1),
                "{year}-{month}"
            );
        }
    }

    #[test]
    fn every_month_has_29_or_30_days() {
        for crescent in [Crescent::Indonesia, Crescent::Malaysia, Crescent::UmmAlQura] {
            let mut last = Hijri::on(day(2020, 1, 1), crescent);
            for at in day(2020, 1, 2)..day(2045, 1, 1) {
                let date = Hijri::on(at, crescent);
                if date.day == 1 {
                    assert!((29..=30).contains(&last.day), "{at} {last:?}");
                    assert_eq!(date.month, last.month % 12 + 1);
                } else {
                    assert_eq!((date.month, date.day), (last.month, last.day + 1), "{at}");
                }
                last = date;
            }
        }
    }

    #[test]
    fn feasts_have_no_fast_and_ramadan_comes_first() {
        let all = Fasts {
            ramadan: true,
            weekly: true,
            white_days: true,
            arafah_ashura: true,
        };
        let on = |month, day| {
            let year = 1448;
            // A Monday.
            all.on(4, Hijri { year, month, day })
        };
        assert_eq!(on(9, 14), Some(Fast::Ramadan));
        for (month, day) in [(10, 1), (12, 10), (12, 11), (12, 12), (12, 13)] {
            assert_eq!(on(month, day), None, "{month}-{day}");
        }
        assert_eq!(on(12, 9), Some(Fast::Arafah));
        assert_eq!(on(1, 10), Some(Fast::Ashura));
        assert_eq!(on(2, 13), Some(Fast::WhiteDays));
        assert_eq!(on(2, 16), Some(Fast::Monday));
        let ramadan = Fasts {
            weekly: false,
            white_days: false,
            arafah_ashura: false,
            ..all
        };
        let next = ramadan.next(day(2026, 12, 31), |at| Hijri::on(at, Crescent::Indonesia));
        assert_eq!(next.map(|(_, fast)| fast), Some(Fast::Ramadan));
    }
}
