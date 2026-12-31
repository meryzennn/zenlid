//! Islamic prayer times, calculated from the position of the sun.
//!
//! Each authority publishes whole minutes with its own safety margins, so a [`Method`] holds
//! more than the two twilight angles.
//!
//! At high latitudes the sun may stay above the angle for Fajr or Isha all night. Such a time
//! then follows the angle-based rule: it is the angle divided by 60, as a part of the night,
//! before sunrise or after sunset. Nights in which the angle is reached are never changed.
//! Days on which the sun does not rise or set have no times.

use crate::{
    hijri::{Crescent, Hijri},
    notices::{Call, Moment},
    weather::valid_place,
};

const MINUTE: i64 = 60;
const DAY: i64 = 24 * 3600;
/// Seconds in which the sky turns by one degree.
const DEGREE: f64 = 240.0;
/// Refraction at the horizon and the radius of the sun, in degrees.
const HORIZON: f64 = 0.833;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prayer {
    Fajr,
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl Prayer {
    /// In the order of the day, like the result of [`times`].
    pub const ALL: [Self; 6] = [
        Self::Fajr,
        Self::Sunrise,
        Self::Dhuhr,
        Self::Asr,
        Self::Maghrib,
        Self::Isha,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fajr => "Fajr",
            Self::Sunrise => "Sunrise",
            Self::Dhuhr => "Dhuhr",
            Self::Asr => "Asr",
            Self::Maghrib => "Maghrib",
            Self::Isha => "Isha",
        }
    }

    /// Sunrise only ends the time of Fajr.
    #[must_use]
    pub const fn is_prayer(self) -> bool {
        !matches!(self, Self::Sunrise)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Isha {
    /// Degrees of the sun below the horizon.
    Angle(f64),
    /// Seconds after sunset.
    After(f64),
}

/// How an authority calculates and publishes its times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Method {
    pub id: &'static str,
    pub name: &'static str,
    /// Degrees of the sun below the horizon at Fajr.
    fajr: f64,
    isha: Isha,
    /// Degrees of the sun below the horizon at sunrise and sunset.
    horizon: f64,
    /// Seconds added to each time before it is rounded to the nearest minute.
    /// Half a minute of them turns that into rounding up, or down when it is negative.
    margins: [f64; 6],
}

const NEAREST: [f64; 6] = [0.0; 6];

/// The first one is the default.
const METHODS: [Method; 8] = [
    // Two minutes of ihtiyat, before sunrise and after the rest. The tables of 2026 also show
    // the sun at -1 degree instead of -0.833, and a third minute for Dhuhr.
    Method {
        id: "kemenag",
        name: "Kemenag, Indonesia",
        fajr: 20.0,
        isha: Isha::Angle(18.0),
        horizon: 1.0,
        margins: [150.0, -150.0, 210.0, 150.0, 150.0, 150.0],
    },
    Method {
        id: "mwl",
        name: "Muslim World League",
        fajr: 18.0,
        isha: Isha::Angle(17.0),
        horizon: HORIZON,
        margins: NEAREST,
    },
    Method {
        id: "egypt",
        name: "Egyptian General Authority of Survey",
        fajr: 19.5,
        isha: Isha::Angle(17.5),
        horizon: HORIZON,
        margins: NEAREST,
    },
    // Isha is 30 minutes later in Ramadan, see `times`.
    Method {
        id: "makkah",
        name: "Umm al-Qura, Makkah",
        fajr: 18.5,
        isha: Isha::After(90.0 * 60.0),
        horizon: HORIZON,
        margins: [30.0, -30.0, 30.0, 30.0, 30.0, 30.0],
    },
    Method {
        id: "karachi",
        name: "University of Islamic Sciences, Karachi",
        fajr: 18.0,
        isha: Isha::Angle(18.0),
        horizon: HORIZON,
        margins: NEAREST,
    },
    Method {
        id: "isna",
        name: "Islamic Society of North America",
        fajr: 15.0,
        isha: Isha::Angle(15.0),
        horizon: HORIZON,
        margins: NEAREST,
    },
    // Since the end of 2019 with 18 degrees for Fajr.
    Method {
        id: "jakim",
        name: "JAKIM, Malaysia",
        fajr: 18.0,
        isha: Isha::Angle(18.0),
        horizon: HORIZON,
        margins: [30.0, -30.0, 30.0, 30.0, 30.0, 30.0],
    },
    // The table of 2026 has one more minute for Dhuhr.
    Method {
        id: "singapore",
        name: "MUIS, Singapore",
        fajr: 20.0,
        isha: Isha::Angle(18.0),
        horizon: HORIZON,
        margins: [30.0, 30.0, 90.0, 30.0, 30.0, 30.0],
    },
];

fn method(id: &str) -> &'static Method {
    let methods: &'static [Method] = &METHODS;
    methods
        .iter()
        .find(|method| method.id == id)
        .unwrap_or(&methods[0])
}

/// The height of a line through points that are sorted by their first number.
fn line(points: &[(f64, f64)], x: f64) -> f64 {
    let end = points.partition_point(|point| point.0 <= x);
    let end = end.clamp(1, points.len() - 1);
    let ((x0, y0), (x1, y1)) = (points[end - 1], points[end]);
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

/// The method that the authorities at a place use, from its position alone.
///
/// shortcut: boxes and two rough border lines instead of a map. Right at a border it can be
/// the neighbor's method, which differs by minutes. Use real borders if that is reported.
#[must_use]
pub fn method_at(latitude: f64, longitude: f64) -> &'static Method {
    let within = |south: f64, north: f64, west: f64, east: f64| {
        (south..north).contains(&latitude) && (west..east).contains(&longitude)
    };
    // The middle of the Strait of Malacca, and the border across Borneo.
    let strait = [
        (99.0, 5.0),
        (100.5, 3.3),
        (102.2, 1.85),
        (103.4, 1.25),
        (104.6, 1.25),
    ];
    let border = [
        (109.5, 2.0),
        (110.3, 1.0),
        (111.5, 1.05),
        (112.6, 1.5),
        (114.5, 1.7),
        (115.4, 3.4),
        (115.8, 4.2),
        (118.0, 4.2),
    ];
    // Saudi Arabia starts east of the Red Sea, which runs to the southeast.
    let red_sea = 35.0 + (28.0 - latitude) * 0.58;
    let id = if within(1.2, 1.48, 103.6, 104.1) || within(4.0, 5.1, 114.1, 115.4) {
        // Brunei uses the same angles.
        "singapore"
    } else if (within(1.2, 6.7, 99.6, 104.6) && latitude > line(&strait, longitude))
        || (within(0.8, 7.4, 109.5, 119.3) && latitude > line(&border, longitude))
    {
        "jakim"
    } else if within(-11.2, 6.2, 94.5, 99.6) || within(-11.2, 5.6, 99.6, 141.05) {
        "kemenag"
    } else if within(12.0, 30.0, red_sea, 50.5) || within(12.0, 27.0, 50.4, 60.0) {
        "makkah"
    } else if within(3.0, 34.0, 9.0, 37.5) {
        "egypt"
    } else if within(5.0, 38.5, 60.5, 97.5) {
        "karachi"
    } else if within(7.0, 84.0, -170.0, -50.0) {
        "isna"
    } else {
        "mwl"
    };
    method(id)
}

/// Returns the Unix seconds of [`Prayer::ALL`] on a local calendar day.
///
/// `day` counts from 1970-01-01 and `offset` is the seconds east of UTC on that day. With
/// `hanafi`, Asr starts when a shadow has grown by twice the height of its object, not once.
/// Isha may fall after midnight. Returns nothing when the sun does not rise or set.
#[must_use]
pub fn times(
    day: i64,
    offset: i64,
    latitude: f64,
    longitude: f64,
    method: &Method,
    hanafi: bool,
) -> Option<[i64; 6]> {
    if !valid_place(latitude, longitude) {
        return None;
    }
    let sky = Sky {
        noon: mean_noon(day, offset, longitude),
        latitude: latitude.to_radians(),
    };
    let sunrise = sky.crossing(Side::Morning, -method.horizon)?;
    let sunset = sky.crossing(Side::Evening, -method.horizon)?;
    let night = DAY as f64 - (sunset - sunrise);

    let fajr = sky
        .crossing(Side::Morning, -method.fajr)
        .unwrap_or(sunrise - night * method.fajr / 60.0);
    let isha = match method.isha {
        Isha::Angle(angle) => sky
            .crossing(Side::Evening, -angle)
            .unwrap_or(sunset + night * angle / 60.0),
        // A very short night must not put Isha after the next Fajr.
        Isha::After(seconds) => {
            let ramadan = Hijri::on(day, Crescent::UmmAlQura).month == 9;
            let longer = if ramadan { 1_800.0 } else { 0.0 };
            sunset + (seconds + longer).min(night / 2.0)
        }
    };
    let dhuhr = sky.transit();
    let at_noon = (sky.latitude - Sun::at(dhuhr).declination).abs().tan();
    let shadow = at_noon + if hanafi { 2.0 } else { 1.0 };
    let asr = sky.crossing(Side::Evening, shadow.recip().atan().to_degrees())?;

    let exact = [fajr, sunrise, dhuhr, asr, sunset, isha];
    Some(std::array::from_fn(|index| {
        to_minute(exact[index] + method.margins[index])
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    /// None between sunrise and Dhuhr. Isha lasts until Fajr.
    pub current: Option<Prayer>,
    /// When the current prayer started, or the sunrise that ended Fajr.
    pub since: i64,
    /// Never sunrise.
    pub next: Prayer,
    pub at: i64,
}

/// Returns the prayer whose time it is and the one that follows, also across midnight.
///
/// Returns nothing next to a day without times, when one of the two is missing.
#[must_use]
pub fn now(
    unix: i64,
    offset: i64,
    latitude: f64,
    longitude: f64,
    method: &Method,
    hanafi: bool,
) -> Option<Now> {
    let today = (unix + offset).div_euclid(DAY);
    let mut last = None;
    for day in today - 1..=today + 1 {
        let Some(times) = times(day, offset, latitude, longitude, method, hanafi) else {
            last = None;
            continue;
        };
        for (prayer, at) in Prayer::ALL.into_iter().zip(times) {
            if at <= unix {
                last = Some((prayer, at));
            } else if prayer.is_prayer() {
                let (current, since) = last?;
                return Some(Now {
                    current: current.is_prayer().then_some(current),
                    since,
                    next: prayer,
                    at,
                });
            }
        }
    }
    None
}

/// Returns the calls after `after` up to and including `until`: each prayer at its time, and
/// once before, by the seconds that `early` returns. The last value is when to look again.
#[must_use]
pub fn calls(
    (after, until): (i64, i64),
    early: impl Fn(&Now) -> Option<(i64, Moment)>,
    next: impl Fn(i64) -> Option<Now>,
) -> (Vec<Call>, Option<i64>) {
    let mut calls = Vec::new();
    let mut from = after;
    // A day has five prayers. More means that the PC slept, which leaves nothing to tell.
    for _ in 0..12 {
        let Some(now) = next(from) else {
            return (calls, None);
        };
        let (prayer, at) = (now.next, now.at);
        if let Some((before, moment)) = early(&now)
            && at - before > after
        {
            if at - before > until {
                return (calls, Some(at - before));
            }
            calls.push(Call { prayer, at, moment });
        }
        if at > until {
            return (calls, Some(at));
        }
        let moment = Moment::Now;
        calls.push(Call { prayer, at, moment });
        from = at;
    }
    (calls, Some(until + MINUTE))
}

/// Rounds to the nearest minute.
fn to_minute(seconds: f64) -> i64 {
    (seconds / MINUTE as f64).round() as i64 * MINUTE
}

/// Unix seconds at which a mean sun would be highest, on the day the local clocks show.
/// Some islands keep the date of the other side of the date line, so the day follows from the
/// clocks and not from the longitude.
pub(crate) fn mean_noon(day: i64, offset: i64, longitude: f64) -> f64 {
    let day_length = DAY as f64;
    let half = day_length / 2.0;
    let clock_noon = (day * DAY + DAY / 2 - offset) as f64;
    let late = offset as f64 - longitude * DEGREE;
    clock_noon + (late + half).rem_euclid(day_length) - half
}

#[derive(Clone, Copy)]
pub(crate) enum Side {
    Morning,
    Evening,
}

/// The way of the sun over one place on one day.
pub(crate) struct Sky {
    /// See [`mean_noon`].
    pub noon: f64,
    /// Radians.
    pub latitude: f64,
}

impl Sky {
    /// Returns when the sun is highest.
    fn transit(&self) -> f64 {
        // The equation of time changes by at most 30 seconds in a day, so one step is enough.
        self.noon - Sun::at(self.noon).ahead
    }

    /// Returns when the center of the sun passes an altitude in degrees.
    pub fn crossing(&self, side: Side, altitude: f64) -> Option<f64> {
        let altitude = altitude.to_radians();
        let mut time = self.noon;
        // The sun moves on until the event. Five steps leave less than a second.
        for _ in 0..5 {
            let sun = Sun::at(time);
            let cosine = (altitude.sin() - self.latitude.sin() * sun.declination.sin())
                / (self.latitude.cos() * sun.declination.cos());
            if !(-1.0..=1.0).contains(&cosine) {
                return None;
            }
            let from_noon = cosine.acos().to_degrees() * DEGREE;
            time = self.noon - sun.ahead
                + match side {
                    Side::Morning => -from_noon,
                    Side::Evening => from_noon,
                };
        }
        Some(time)
    }
}

/// The apparent sun after Meeus, "Astronomical Algorithms", chapters 25 and 28, in the
/// low-accuracy form that is good to 0.01 degrees.
struct Sun {
    /// Radians.
    declination: f64,
    /// Seconds by which the sun is ahead of a mean sun: the equation of time.
    ahead: f64,
}

impl Sun {
    fn at(unix: f64) -> Self {
        // Julian centuries since noon on 2000-01-01. The minute between UTC and dynamical time
        // moves the sun by less than a thousandth of a degree.
        let t = (unix - 946_728_000.0) / (36_525.0 * DAY as f64);
        let mean_longitude = (280.46646 + t * (36_000.769_83 + t * 0.000_303_2)).to_radians();
        let anomaly = (357.52911 + t * (35_999.050_29 - t * 0.000_153_7)).to_radians();
        let eccentricity = 0.016_708_634 - t * (0.000_042_037 + t * 0.000_000_126_7);
        let center = (1.914_602 - t * (0.004_817 + t * 0.000_014)) * anomaly.sin()
            + (0.019_993 - t * 0.000_101) * (2.0 * anomaly).sin()
            + 0.000_289 * (3.0 * anomaly).sin();
        let node = (125.04 - 1_934.136 * t).to_radians();
        // Aberration and nutation.
        let longitude = mean_longitude + (center - 0.005_69 - 0.004_78 * node.sin()).to_radians();
        let obliquity = (23.439_291 - 0.013_004 * t + 0.002_56 * node.cos()).to_radians();

        let y = (obliquity / 2.0).tan().powi(2);
        let ahead = y * (2.0 * mean_longitude).sin() - 2.0 * eccentricity * anomaly.sin()
            + 4.0 * eccentricity * y * anomaly.sin() * (2.0 * mean_longitude).cos()
            - 0.5 * y * y * (4.0 * mean_longitude).sin()
            - 1.25 * eccentricity * eccentricity * (2.0 * anomaly).sin();
        Self {
            declination: (obliquity.sin() * longitude.sin()).asin(),
            ahead: ahead.to_degrees() * DEGREE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 3600;
    const JAKARTA: (f64, f64) = (-6.17291, 106.8187);
    /// 2026-06-21.
    const JUNE: i64 = 20_625;

    struct Published {
        city: &'static str,
        method: &'static str,
        place: (f64, f64),
        /// Hours, day and the six times on the local clock.
        days: &'static [(i64, i64, &'static str)],
    }

    /// All read on 2026-12-31. The days are 2026-03-20 (20532), 06-21 (20625), 12-01 (20788),
    /// 12-15 (20802), 12-21 (20808) and 12-31 (20818), and in Houston 2026-01-01 (20454) and
    /// 2025-07-01 (20270).
    const PUBLISHED: [Published; 12] = [
        // Kemenag: bimasislam.kemenag.go.id/jadwal-sholat, which also gives these positions.
        Published {
            city: "Jakarta",
            method: "kemenag",
            place: JAKARTA,
            days: &[
                (7, 20_532, "04:42 05:54 12:04 15:13 18:07 19:15"),
                (7, 20_625, "04:40 05:58 11:58 15:19 17:51 19:05"),
                (7, 20_808, "04:13 05:33 11:54 15:21 18:08 19:24"),
            ],
        },
        Published {
            city: "Surabaya",
            method: "kemenag",
            place: (-7.33649, 112.71498),
            days: &[
                (7, 20_532, "04:18 05:30 11:40 14:51 17:43 18:52"),
                (7, 20_625, "04:19 05:37 11:34 14:54 17:25 18:39"),
                (7, 20_808, "03:47 05:07 11:31 14:57 17:47 19:03"),
            ],
        },
        Published {
            city: "Medan",
            method: "kemenag",
            place: (3.57522, 98.68726),
            days: &[
                (7, 20_532, "05:15 06:26 12:36 15:42 18:39 19:47"),
                (7, 20_625, "04:55 06:14 12:31 15:56 18:40 19:55"),
                (7, 20_808, "05:04 06:22 12:27 15:50 18:24 19:38"),
            ],
        },
        Published {
            city: "Makassar",
            method: "kemenag",
            place: (-5.13042, 119.41973),
            days: &[
                (8, 20_532, "04:52 06:03 12:13 15:21 18:16 19:25"),
                (8, 20_625, "04:48 06:06 12:08 15:29 18:02 19:16"),
                (8, 20_808, "04:25 05:44 12:04 15:30 18:16 19:31"),
            ],
        },
        Published {
            city: "Jayapura",
            method: "kemenag",
            place: (-2.54472, 140.69912),
            days: &[
                (9, 20_532, "04:27 05:38 11:48 14:52 17:51 18:59"),
                (9, 20_625, "04:18 05:36 11:42 15:06 17:41 18:56"),
                (9, 20_808, "04:05 05:24 11:39 15:04 17:46 19:01"),
            ],
        },
        // UCOII, which names the method: www.ucoii.org/orari-preghiera
        Published {
            city: "Rome",
            method: "mwl",
            place: (41.9028, 12.4964),
            days: &[
                (1, 20_788, "05:39 07:18 11:59 14:22 16:40 18:14"),
                (1, 20_808, "05:53 07:34 12:08 14:24 16:42 18:17"),
            ],
        },
        // The PDF for December of the Omar Ibn al-Khattab mosque: www.moscheaomar.it/preghiere
        Published {
            city: "Turin",
            method: "mwl",
            place: (45.0578, 7.6806),
            days: &[(1, 20_802, "06:15 08:00 12:25 14:31 16:48 18:29")],
        },
        // Islamic Society of Greater Houston, which names the method:
        // isgh.org/prayer-schedule-january and isgh.org/prayer-schedule-july
        Published {
            city: "Houston",
            method: "isna",
            place: (29.7604, -95.3698),
            days: &[
                (-6, 20_454, "06:07 07:17 12:26 15:15 17:35 18:44"),
                (-5, 20_270, "05:09 06:25 13:26 17:01 20:27 21:44"),
            ],
        },
        // The official calendar: ummulqura.org.sa/en/prayer-times/makkah
        Published {
            city: "Makkah",
            method: "makkah",
            place: (21.4225, 39.8262),
            days: &[
                (3, 20_625, "04:12 05:39 12:23 15:43 19:06 20:36"),
                (3, 20_818, "05:37 06:58 12:24 15:29 17:50 19:20"),
            ],
        },
        // MUIS: data.gov.sg/datasets/d_d441e7242e78efc566024dd5b0d9829c/view
        Published {
            city: "Singapore",
            method: "singapore",
            place: (1.3521, 103.8198),
            days: &[
                (8, 20_532, "05:52 07:09 13:14 16:14 19:17 20:25"),
                (8, 20_625, "05:37 07:01 13:08 16:33 19:13 20:28"),
            ],
        },
        // Al-Masry Al-Youm: www.almasryalyoum.com/news/details/4452961
        Published {
            city: "Cairo",
            method: "egypt",
            place: (30.0444, 31.2357),
            days: &[(2, 20_818, "05:18 06:51 11:58 14:47 17:05 18:28")],
        },
        // A calculator with the method of the Muslim World League, for a southern summer:
        // azanmap.com/australia/sydney/2026
        Published {
            city: "Sydney",
            method: "mwl",
            place: (-33.8688, 151.2093),
            days: &[(11, 20_808, "03:57 05:40 12:54 16:38 20:06 21:43")],
        },
    ];

    fn clock(text: &str) -> i64 {
        let (hours, minutes) = text.split_once(':').unwrap();
        hours.parse::<i64>().unwrap() * HOUR + minutes.parse::<i64>().unwrap() * MINUTE
    }

    #[test]
    fn times_match_published_schedules() {
        for city in &PUBLISHED {
            // Houston has Fajr later in July, and Singapore has Asr earlier around the equinox.
            let allowed = if matches!(city.city, "Houston" | "Singapore") {
                2
            } else {
                1
            };
            for &(hours, day, published) in city.days {
                let offset = hours * HOUR;
                let (latitude, longitude) = city.place;
                let times = times(day, offset, latitude, longitude, method(city.method), false);
                let published = published.split(' ').map(clock);
                for ((prayer, at), want) in
                    Prayer::ALL.into_iter().zip(times.unwrap()).zip(published)
                {
                    let difference = (at + offset - day * DAY - want) / MINUTE;
                    assert!(
                        difference.abs() <= allowed,
                        "{} on day {day}: {} is {difference} minutes off",
                        city.city,
                        prayer.name()
                    );
                }
            }
        }
    }

    /// azanmap.com/pakistan/karachi/2026, a calculator, read on 2026-12-31.
    #[test]
    fn hanafi_asr_waits_for_the_second_shadow() {
        let asr = |hanafi| {
            let times = times(
                20_808,
                5 * HOUR,
                24.8607,
                67.0011,
                method("karachi"),
                hanafi,
            );
            times.unwrap()[3] + 5 * HOUR - 20_808 * DAY
        };
        assert!((asr(true) - clock("16:12")).abs() <= MINUTE);
        assert!(asr(false) < asr(true) - 30 * MINUTE);
    }

    #[test]
    fn unknown_method_is_kemenag() {
        assert_eq!(method("isna").id, "isna");
        assert_eq!(method("nothing").id, "kemenag");
    }

    #[test]
    fn times_stay_in_order_in_every_season() {
        for method in &METHODS {
            for latitude in [-65.0, -45.0, 0.0, 30.0, 55.0, 65.0] {
                for day in (JUNE..JUNE + 365).step_by(5) {
                    let today = times(day, 0, latitude, 0.0, method, true).unwrap();
                    let tomorrow = times(day + 1, 0, latitude, 0.0, method, true).unwrap();
                    let order = [&today[..], &tomorrow[..]].concat();
                    assert!(
                        order.is_sorted_by(|a, b| a < b),
                        "{} at {latitude} on day {day}: {order:?}",
                        method.id
                    );
                }
            }
        }
    }

    #[test]
    fn white_nights_use_a_part_of_the_night() {
        // Helsinki, where the sun stays above -7 degrees.
        let [fajr, sunrise, _, _, sunset, isha] =
            times(JUNE, 3 * HOUR, 60.1699, 24.9384, method("mwl"), false).unwrap();
        let night = DAY - (sunset - sunrise);
        assert!((sunrise - fajr - night * 18 / 60).abs() <= 2 * MINUTE);
        assert!((isha - sunset - night * 17 / 60).abs() <= 2 * MINUTE);
    }

    #[test]
    fn no_times_without_sunrise_or_place() {
        let tromso = |day| times(day, HOUR, 69.6492, 18.9553, method("mwl"), false);
        assert_eq!(tromso(JUNE), None);
        assert_eq!(tromso(20_808), None);
        assert!(tromso(20_532).is_some());
        let noon = JUNE * DAY + DAY / 2;
        assert_eq!(
            now(noon, HOUR, 69.6492, 18.9553, method("mwl"), false),
            None
        );
        assert_eq!(times(JUNE, 0, f64::NAN, 0.0, method("mwl"), false), None);
        assert_eq!(times(JUNE, 0, 0.0, 181.0, method("mwl"), false), None);
    }

    #[test]
    fn day_follows_the_clocks_across_the_date_line() {
        // Apia is at 172 degrees west with clocks 13 hours ahead of UTC.
        let dhuhr = times(JUNE, 13 * HOUR, -13.8333, -171.7667, method("mwl"), false).unwrap()[2];
        let local = dhuhr + 13 * HOUR - JUNE * DAY;
        assert!((12 * HOUR..13 * HOUR).contains(&local), "{local}");
    }

    #[test]
    fn now_finds_the_prayers_around_a_moment() {
        let at = |day: i64, text: &str| day * DAY + clock(text) - 7 * HOUR;
        let now = |unix| now(unix, 7 * HOUR, JAKARTA.0, JAKARTA.1, method(""), false).unwrap();
        let today = times(JUNE, 7 * HOUR, JAKARTA.0, JAKARTA.1, method(""), false).unwrap();
        let day = |day| times(day, 7 * HOUR, JAKARTA.0, JAKARTA.1, method(""), false).unwrap();

        let before_fajr = Now {
            current: Some(Prayer::Isha),
            since: day(JUNE - 1)[5],
            next: Prayer::Fajr,
            at: today[0],
        };
        assert_eq!(now(at(JUNE, "00:00")), before_fajr);
        assert_eq!(now(today[0] - 1), before_fajr);

        // Sunrise is not the next prayer.
        let fajr = now(today[0]);
        assert_eq!((fajr.current, fajr.since), (Some(Prayer::Fajr), today[0]));
        assert_eq!((fajr.next, fajr.at), (Prayer::Dhuhr, today[2]));

        let morning = now(at(JUNE, "09:00"));
        assert_eq!((morning.current, morning.since), (None, today[1]));
        assert_eq!((morning.next, morning.at), (Prayer::Dhuhr, today[2]));

        let after_isha = Now {
            current: Some(Prayer::Isha),
            since: today[5],
            next: Prayer::Fajr,
            at: day(JUNE + 1)[0],
        };
        assert_eq!(now(at(JUNE, "23:59")), after_isha);
        assert_eq!(now(at(JUNE + 1, "00:01")), after_isha);
    }

    #[test]
    fn the_method_follows_the_place() {
        for (id, places) in [
            (
                "kemenag",
                &[
                    (-6.48, 106.85),
                    (5.89, 95.32),
                    (3.59, 98.67),
                    (2.97, 99.8),
                    (1.67, 101.45),
                    (1.13, 104.05),
                    (0.91, 108.98),
                    (0.86, 112.93),
                    (4.14, 117.66),
                    (4.7, 108.0),
                    (-8.5, 140.4),
                ][..],
            ),
            (
                "jakim",
                &[
                    (3.139, 101.69),
                    (5.41, 100.33),
                    (2.19, 102.25),
                    (1.49, 103.74),
                    (1.55, 110.35),
                    (5.98, 116.07),
                    (4.25, 117.89),
                ],
            ),
            ("singapore", &[(1.35, 103.82), (4.9, 114.94)]),
            (
                "makkah",
                &[(21.42, 39.83), (24.71, 46.67), (25.2, 55.27), (15.35, 44.2)],
            ),
            ("egypt", &[(30.04, 31.24), (15.5, 32.56), (19.6, 37.2)]),
            ("karachi", &[(24.86, 67.0), (28.6, 77.2), (23.8, 90.4)]),
            ("isna", &[(40.7, -74.0), (43.65, -79.4)]),
            (
                "mwl",
                &[(51.5, -0.1), (41.0, 28.98), (-33.9, 151.2), (35.7, 139.7)],
            ),
        ] {
            for (latitude, longitude) in places {
                let found = method_at(*latitude, *longitude);
                assert_eq!(found.id, id, "{latitude}, {longitude}");
            }
        }
    }

    #[test]
    fn isha_in_makkah_is_later_during_ramadan() {
        // 17 and 18 February 2026. Ramadan 1447 began on the 18th.
        let after = |day| {
            let times = times(day, 3 * 3600, 21.42, 39.83, method("makkah"), false).unwrap();
            (times[5] - times[4]) / 60
        };
        assert_eq!((after(20_501), after(20_502)), (90, 120));
    }

    #[test]
    fn every_prayer_is_called_once_at_its_time_and_once_before() {
        let place = |unix| now(unix, 7 * 3600, -6.2, 106.8, method("kemenag"), false);
        // 1 January 2026 at midnight in Jakarta, minute by minute for a day.
        let start = 1_767_200_400;
        let early = |remind| move |_: &Now| (remind > 0).then_some((remind, Moment::Soon));
        let walk = |remind: i64| {
            let mut all = Vec::new();
            for minute in 0..24 * 60 {
                let from = start + minute * 60;
                let (calls, again) = calls((from, from + 60), early(remind), place);
                assert!(again.is_some_and(|at| at > from + 60));
                for call in &calls {
                    let soon = call.moment == Moment::Soon;
                    let due = call.at - if soon { remind } else { 0 };
                    assert!((from + 1..=from + 60).contains(&due));
                }
                all.extend(calls);
            }
            all
        };
        assert_eq!(walk(0).len(), 5);
        let all = walk(600);
        assert_eq!(all.len(), 10);
        assert!(all.chunks(2).all(|pair| pair[0].moment != pair[1].moment));
        assert!(all.chunks(2).all(|pair| pair[0].at == pair[1].at));
        // After the reminder is due, only the time itself is left to wait for.
        let at = all[1].at;
        assert_eq!(
            calls((at - 300, at - 200), early(600), place),
            (Vec::new(), Some(at))
        );
        assert_eq!(calls((0, 60), early(600), |_| None), (Vec::new(), None));
    }
}
