//! The Prayer page: a sky that follows the sun of the day, a countdown to the next prayer, and
//! the times below it.

use super::{
    icons::Icon,
    live::mix,
    r#type::Anchor::{Middle, Start},
    weather::chance,
    *,
};
use crate::{
    clock,
    dashboard::{Action, Dashboard, Fasting},
    runtime::unix_now,
};
use std::f32::consts::{PI, TAU};
use zenlid_core::{
    hijri::Fast,
    prayer::{Now, Prayer, method_at},
};

pub(super) const PRAYER: u32 = 0x8ea2ff;
const SOFT: u32 = 0xcbcbd1;
/// The picture has colors of its own, so its text is white in every theme.
const PAPER: u32 = WHITE | SOLID;
const SUN: u32 = 0xffd166 | SOLID;
const MOON: u32 = 0xf6ecc9 | SOLID;
const LAMP: u32 = 0xffd98a | SOLID;

const SCENE: [f32; 4] = [19.0, 49.0, 521.0, 191.0];
const HORIZON: f32 = 170.0;
/// Center and size of the way of the sun.
const WAY: [f32; 4] = [372.0, HORIZON, 124.0, 92.0];
const MOSQUE: f32 = 420.0;
const DAY: i64 = 86_400;

/// The sky at a moment: its color at the top and at the horizon, and how much of a night it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hue {
    top: u32,
    low: u32,
    night: f32,
}

fn hue(unix: i64, [fajr, sunrise, _, asr, maghrib, isha]: [i64; 6]) -> Hue {
    let hue = |top, low, night| Hue { top, low, night };
    let dark = hue(0x070b22, 0x1b2658, 1.0);
    let steps = [
        (fajr - 3_600, dark),
        (fajr, hue(0x141a48, 0x57417f, 0.8)),
        (sunrise - 600, hue(0x31366f, 0xc4627a, 0.3)),
        (sunrise + 900, hue(0x3767a8, 0xeea26c, 0.0)),
        (sunrise + 5_400, hue(0x2568b8, 0x79b2e6, 0.0)),
        (asr, hue(0x276db9, 0x82b7e2, 0.0)),
        (maghrib - 3_600, hue(0x3b629f, 0xe3ad72, 0.0)),
        (maghrib, hue(0x392e69, 0xec7048, 0.2)),
        (maghrib + 1_500, hue(0x1a1a49, 0x853d70, 0.6)),
        (isha, dark),
    ];
    let next = steps.partition_point(|step| step.0 <= unix);
    let (Some(from), Some(to)) = (next.checked_sub(1), steps.get(next)) else {
        return dark;
    };
    let from = steps[from];
    let part = (unix - from.0) as f32 / (to.0 - from.0).max(1) as f32;
    Hue {
        top: mix(from.1.top, to.1.top, part),
        low: mix(from.1.low, to.1.low, part),
        night: from.1.night + (to.1.night - from.1.night) * part,
    }
}

/// Which light is in the sky, how far it is on its way, and the prayers that it passes.
fn journey(
    unix: i64,
    [fajr, sunrise, dhuhr, asr, maghrib, isha]: [i64; 6],
) -> (bool, f32, [f32; 2]) {
    let day = (sunrise..maghrib).contains(&unix);
    let (from, to, stops) = if day {
        (sunrise, maghrib, [dhuhr, asr])
    } else if unix < sunrise {
        // The night began yesterday, which differs by seconds.
        (maghrib - DAY, sunrise, [isha - DAY, fajr])
    } else {
        (maghrib, sunrise + DAY, [isha, fajr + DAY])
    };
    let part = |at: i64| (at - from) as f32 / (to - from).max(1) as f32;
    (day, part(unix), stops.map(part))
}

/// A place on the way of the sun, from 0 at its rise to 1 when it sets.
fn along(part: f32) -> [f32; 2] {
    let [x, y, wide, high] = WAY;
    let (sin, cos) = (PI * part).sin_cos();
    [x - wide * cos, y - high * sin]
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Whole minutes, rounded up so that it never says zero too early. With `seconds` it runs.
fn left(seconds: i64, exact: bool) -> String {
    if exact {
        let (hours, minutes) = (seconds / 3_600, seconds / 60 % 60);
        return format!("{hours}:{minutes:02}:{:02}", seconds % 60);
    }
    let minutes = (seconds + 59) / 60;
    format!("{}h {:02}m", minutes / 60, minutes % 60)
}

/// What the page says about fasting, and how much of the day of a fast is over.
fn fast_text(
    fasting: &Fasting,
    unix: i64,
    [fajr, _, _, _, maghrib, _]: [i64; 6],
) -> Option<(String, Option<f32>)> {
    if let Some(fast) = fasting.today.filter(|_| unix < maghrib) {
        let name = match fast {
            Fast::Ramadan => format!("Ramadan {}", fasting.date.day),
            _ => fast.name().into(),
        };
        let imsak = fajr - i64::from(fasting.imsak) * 60;
        return Some(if unix < imsak {
            let what = if fasting.imsak > 0 { "imsak" } else { "starts" };
            let rest = left(imsak - unix, false);
            (format!("{name}   ·   {what} in {rest}"), None)
        } else {
            let part = (unix - fajr) as f32 / (maghrib - fajr).max(1) as f32;
            let rest = left(maghrib - unix, false);
            (format!("{name}   ·   iftar in {rest}"), Some(part.max(0.0)))
        });
    }
    let (days, fast) = fasting.next?;
    let name = fast.name();
    let text = match days {
        1 => format!("{name} tomorrow"),
        days => format!("{name} in {days} days"),
    };
    Some((text, None))
}

fn ball([x, y]: [f32; 2], r: f32) -> [f32; 4] {
    [x - r, y - r, x + r, y + r]
}

/// One time of the day. Imsak is not a prayer.
struct Tile {
    name: &'static str,
    prayer: Option<Prayer>,
    at: i64,
    current: bool,
    next: bool,
}

impl Renderer {
    pub(super) fn prayer(&self, v: &View<'_>, d: &Dashboard) {
        let unix = unix_now();
        let Some((now, times)) = d.prayers(unix) else {
            let (title, hint) = if d.prayer_place().is_some() {
                (
                    "No prayer times here",
                    "The sun does not rise or set there today.",
                )
            } else {
                ("Where are you?", "Choose a city in Settings")
            };
            let hot = d.fx.hover(Action::Settings, v.now);
            let ink = if hot > 0.5 { WHITE } else { ACCENT };
            self.icon(Icon::Moon, [270.0, 85.0], 28.0, self.ink(MUTED), 1.0);
            self.write([270.0, 127.0], 480.0, title, (16.0, 600, WHITE), Middle);
            self.write([270.0, 150.0], 480.0, hint, (12.0, 600, ink), Middle);
            return;
        };
        let t = d.scene(v.now);
        let calling = d.praying(unix);
        if self.contrast.is_some() {
            self.card(SCENE, 14.0, CARD);
        } else {
            self.landscape(d, unix, times, calling, t);
        }
        self.countdown(&now, unix, calling, d.scene_fps().is_some(), t);

        let fasting = d.fasting(unix);
        if let Some((text, part)) = fasting.and_then(|f| fast_text(&f, unix, times)) {
            let shown = ease((t - 0.45) / 0.4);
            self.nudge(12.0 * (1.0 - shown), 0.0);
            self.faded(shown, |s| s.fast(&text, part, t));
            self.nudge(-12.0 * (1.0 - shown), 0.0);
        }

        // Imsak only matters to someone who fasts, today or tomorrow.
        let fasts = |f: &Fasting| f.today.is_some() || f.next.is_some_and(|(days, _)| days == 1);
        let imsak = fasting.filter(|f| f.imsak > 0 && fasts(f)).map(|f| Tile {
            name: "Imsak",
            prayer: None,
            at: times[0] - i64::from(f.imsak) * 60,
            current: false,
            next: f.today.is_some() && unix < times[0] - i64::from(f.imsak) * 60,
        });
        let prayers = Prayer::ALL.into_iter().zip(times).map(|(prayer, at)| Tile {
            name: prayer.name(),
            prayer: Some(prayer),
            at,
            current: now.current == Some(prayer) && now.since == at,
            next: now.next == prayer && now.at == at,
        });
        let count = if imsak.is_some() { 7 } else { 6 };
        let step = (502.0 + 4.4) / count as f32;
        for (index, tile) in imsak.into_iter().chain(prayers).enumerate() {
            // They come up one after the other.
            let shown = ease((t - 0.12 - 0.05 * index as f32) / 0.35);
            let left = 19.0 + step * index as f32;
            self.nudge(0.0, 9.0 * (1.0 - shown));
            self.faded(shown, |s| {
                s.moment([left, 200.0, left + step - 4.4, 266.0], &tile, unix, t);
            });
            self.nudge(0.0, -9.0 * (1.0 - shown));
        }
        let mut text = d
            .prayer_place()
            .map_or_else(String::new, |(name, latitude, longitude)| {
                format!("{name}   ·   {}", method_at(latitude, longitude).name)
            });
        if let Some(date) = fasting.map(|f| f.date) {
            text += &format!("   ·   {} {} {}", date.day, date.month_name(), date.year);
        }
        self.write([270.0, 283.0], 480.0, &text, (11.5, 500, MUTED), Middle);
    }

    /// The next fast, or a day of fasting that fills up until iftar.
    fn fast(&self, text: &str, part: Option<f32>, t: f32) {
        let wide = self.fonts.measure(text, 11.0, 650) + 36.0;
        let [r, top, bottom] = [SCENE[2] - 7.0, 169.0, 186.0];
        let l = r - wide;
        let bounds = [l, top, r, bottom];
        if self.contrast.is_none() {
            self.fill_card(bounds, 8.5, 0x05060f | SOLID, 0.5);
            self.fill_card(bounds, 8.5, PAPER, 0.13);
        }
        if let Some(part) = part.filter(|_| self.contrast.is_none()) {
            let end = l + wide * part.min(1.0) * ease((t - 0.5) / 1.1);
            // SAFETY: The clip is nested in the active draw batch and popped below.
            unsafe {
                self.target.PushAxisAlignedClip(
                    &rect([l, top, end, bottom]),
                    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                );
            }
            self.fill_card(bounds, 8.5, 0xff9a4d | SOLID, 0.62);
            // SAFETY: Balances the clip above.
            unsafe { self.target.PopAxisAlignedClip() };
            let glow = 0.5 + 0.5 * (t * 2.4).sin();
            let dot = [end.clamp(l + 5.0, r - 5.0), (top + bottom) / 2.0];
            self.fill_card(ball(dot, 5.0 + glow), 6.0, LAMP, 0.3);
        }
        let middle = (top + bottom) / 2.0;
        self.icon(Icon::Fasting, [l + 14.0, middle], 12.5, PAPER, 1.0);
        self.write(
            [l + 25.0, middle + 4.0],
            wide,
            text,
            (11.0, 650, PAPER),
            Start,
        );
    }

    fn countdown(&self, now: &Now, unix: i64, calling: bool, exact: bool, t: f32) {
        let shown = ease(t / 0.4);
        let faint = mix(0x9fb0d6, 0xffffff, 0.55) | SOLID;
        let time = |unix: i64| {
            clock::local_time(unix).map_or_else(String::new, |local| clock::label(&local))
        };
        let (label, prayer, at) = match now.current.filter(|_| calling) {
            Some(prayer) => ("It is time for", prayer, now.since),
            None => ("Next prayer", now.next, now.at),
        };
        self.nudge(-10.0 * (1.0 - shown), 0.0);
        self.faded(shown, |s| {
            s.write([35.0, 72.0], 180.0, label, (11.5, 600, faint), Start);
            s.write(
                [35.0, 101.0],
                190.0,
                prayer.name(),
                (28.0, 750, PAPER),
                Start,
            );
            s.write([35.0, 121.0], 180.0, &time(at), (14.0, 650, faint), Start);
            let rest = left(now.at - unix, exact);
            s.write([35.0, 159.0], 190.0, &rest, (25.0, 700, PAPER), Start);
            let until = format!("until {}", now.next.name());
            s.write([35.0, 177.0], 180.0, &until, (11.5, 500, faint), Start);
        });
        self.nudge(10.0 * (1.0 - shown), 0.0);
    }

    fn landscape(&self, d: &Dashboard, unix: i64, times: [i64; 6], calling: bool, t: f32) {
        let hue = hue(unix, times);
        let (day, part, stops) = journey(unix, times);
        // Glass keeps some of what is behind it.
        let solid = if self.glass.is_some() { 0.9 } else { 1.0 };
        let [l, top, r, bottom] = SCENE;
        self.shade(
            SCENE,
            14.0,
            [[270.0, top], [270.0, HORIZON]],
            [(hue.top, solid), (hue.low, solid)],
        );
        self.inside(SCENE, 14.0, |s| {
            s.heavens(hue, t);
            // The light starts at the horizon when the page opens.
            let part = part * ease(t / 1.3);
            for step in 1..46 {
                let at = step as f32 / 46.0;
                let passed = at <= part;
                let (size, alpha) = if passed { (1.1, 0.75) } else { (0.9, 0.3) };
                s.fill_card(ball(along(at), size), size, PAPER, alpha);
            }
            for stop in stops {
                let dot = along(stop);
                let beat = 0.5 + 0.5 * (t * 2.2).sin();
                if stop > part {
                    s.fill_card(ball(dot, 5.5 + beat), 6.5, PAPER, 0.16);
                }
                s.fill_card(ball(dot, 3.0), 3.0, PAPER, 0.95);
            }
            s.light(along(part), day, t);
            // Hills, the mosque and the ground in front of it.
            let ground = mix(hue.low, 0x05060f, 0.72);
            let near = mix(hue.low, 0x05060f, 0.86);
            for (hill, ink) in [
                (
                    [150.0, HORIZON - 15.0, 400.0, HORIZON + 60.0],
                    mix(hue.low, ground, 0.62),
                ),
                (
                    [340.0, HORIZON - 20.0, 620.0, HORIZON + 70.0],
                    mix(hue.low, ground, 0.72),
                ),
            ] {
                s.fill_card(hill, 200.0, ink | SOLID, 1.0);
            }
            s.mosque([MOSQUE, HORIZON], near | SOLID, hue.night, t);
            s.fill_card(
                [-80.0, HORIZON - 4.0, 700.0, HORIZON + 160.0],
                400.0,
                near | SOLID,
                1.0,
            );
            if calling {
                for side in [-1.0, 1.0] {
                    s.call([MOSQUE + side * 45.0, HORIZON - 52.0], side, t);
                }
            }
            if d.config.display.moods {
                let mood = if calling {
                    Mood::Prayer
                } else if hue.night > 0.9 {
                    Mood::Asleep
                } else {
                    Mood::Calm
                };
                // It strolls in front of the mosque while there is nothing to do.
                let walks = mood == Mood::Calm;
                let x = if walks { 24.0 * (t * 0.32).sin() } else { 0.0 };
                let hop = if walks {
                    1.6 * (t * 4.2).sin().abs()
                } else {
                    0.0
                };
                s.buddy([268.0 + x, HORIZON - 5.0 - hop], 9.5, mood, t);
            }
            // The words stand on the left, also in front of a bright day.
            s.shade(
                [l, top, r, bottom],
                14.0,
                [[l, 0.0], [l + 215.0, 0.0]],
                [(0x05060f, 0.5), (0x05060f, 0.0)],
            );
        });
    }

    /// Stars at night, clouds and birds by day.
    fn heavens(&self, hue: Hue, t: f32) {
        let [l, top, r, _] = SCENE;
        let width = r - l;
        if hue.night > 0.0 {
            for i in 0..44 {
                let at = [l + width * chance(i, 21), top + 6.0 + 100.0 * chance(i, 22)];
                let glow = 0.5 + 0.5 * (t * (0.8 + chance(i, 23)) + 6.0 * chance(i, 24)).sin();
                let size = 0.6 + 0.8 * chance(i, 25);
                let alpha = (0.25 + 0.7 * glow * glow) * hue.night;
                self.fill_card(ball(at, size), size, PAPER, alpha);
            }
            let (turn, part) = ((t / 6.0) as usize, t % 6.0 - 3.0);
            if (0.0..0.8).contains(&part) {
                let part = part / 0.8;
                let x = l + width * (0.3 + 0.35 * chance(turn, 26)) + 110.0 * part;
                let y = top + 14.0 + 26.0 * chance(turn, 27) + 30.0 * part;
                let alpha = 0.9 * (part * PI).sin() * hue.night;
                self.streak([x - 26.0, y - 7.0], [x, y], 1.4, PAPER, alpha);
            }
        }
        let bright = 1.0 - hue.night;
        for i in 0..4 {
            let size = 46.0 + 44.0 * chance(i, 31);
            let place = chance(i, 32) + t * (3.0 + 4.0 * chance(i, 33)) / (width + 2.0 * size);
            let x = l - size + place.fract() * (width + 2.0 * size);
            let y = top + 20.0 + 48.0 * chance(i, 34);
            self.shape(Icon::Cloud, [x, y], size, PAPER, 0.07 + 0.2 * bright);
        }
        if bright > 0.4 {
            for i in 0..4 {
                let place = (chance(i, 41) + t * 0.022).fract();
                let x = l + 160.0 + (width - 130.0) * place;
                let y = top + 26.0 + 12.0 * i as f32 + 4.0 * (t * 0.8 + i as f32).sin();
                let flap = 2.6 * (t * 7.0 + 2.0 * i as f32).sin();
                for side in [-1.0, 1.0] {
                    self.streak(
                        [x, y],
                        [x + side * 4.6, y - 1.4 - flap],
                        1.2,
                        PAPER,
                        0.75 * bright,
                    );
                }
            }
        }
    }

    fn light(&self, at: [f32; 2], day: bool, t: f32) {
        let breath = 0.5 + 0.5 * (t * 1.3).sin();
        let (ink, radius) = if day { (SUN, 11.0) } else { (MOON, 10.0) };
        for (size, alpha) in [(3.4, 0.08), (2.4, 0.13), (1.6, 0.22)] {
            let r = radius * (size + 0.25 * breath);
            self.fill_card(ball(at, r), r, ink, alpha);
        }
        if !day {
            self.shape(Icon::Moon, at, 25.0, ink, 1.0);
            return;
        }
        for i in 0..12 {
            let (sin, cos) = ((i as f32 / 12.0 + t / 40.0) * TAU).sin_cos();
            let long = if i % 2 == 0 { 5.5 } else { 3.2 };
            let [from, to] =
                [14.5, 14.5 + long + breath].map(|r| [at[0] + r * cos, at[1] + r * sin]);
            self.streak(from, to, 1.5, ink, 0.9);
        }
        self.fill_card(ball(at, radius), radius, ink, 1.0);
    }

    fn mosque(&self, [x, y]: [f32; 2], ink: u32, night: f32, t: f32) {
        let fill = |bounds: [f32; 4], radius: f32| self.fill_card(bounds, radius, ink, 1.0);
        let around = |dx: f32, top: f32, half: f32, bottom: f32| {
            [x + dx - half, y - top, x + dx + half, y - bottom]
        };
        fill(around(0.0, 24.0, 34.0, -8.0), 1.0);
        for (dx, half, high) in [(0.0, 19.0, 45.0), (-25.0, 8.0, 31.0), (25.0, 8.0, 31.0)] {
            // The lower half of each dome is inside the building.
            let base = 23.0;
            fill(
                [
                    x + dx - half,
                    y - high,
                    x + dx + half,
                    y - 2.0 * base + high,
                ],
                half,
            );
            self.streak(
                [x + dx, y - high - half * 0.3],
                [x + dx, y - high + 2.0],
                half * 0.14,
                ink,
                1.0,
            );
        }
        for side in [-1.0, 1.0] {
            let dx = side * 45.0;
            fill(around(dx, 52.0, 2.6, -8.0), 1.0);
            fill(around(dx, 40.0, 4.6, 37.0), 1.2);
            fill(around(dx, 56.0, 3.6, 50.0), 2.8);
            self.streak([x + dx, y - 62.0], [x + dx, y - 54.0], 1.4, ink, 1.0);
        }
        self.icon(Icon::Moon, [x, y - 56.0], 9.0, LAMP, 1.0);
        let lit = 0.25 + 0.75 * night;
        fill(around(0.0, 15.0, 5.0, -4.0), 5.0);
        self.fill_card(around(0.0, 14.0, 4.4, -4.0), 4.4, LAMP, lit);
        for (i, dx) in [-24.0, -14.0, 14.0, 24.0].into_iter().enumerate() {
            let flicker = 0.82 + 0.18 * (t * (1.1 + 0.3 * i as f32) + i as f32).sin();
            self.fill_card(around(dx, 16.0, 2.2, 7.0), 2.2, LAMP, lit * flicker);
        }
    }

    /// The call to prayer leaves the minarets as waves.
    fn call(&self, [x, y]: [f32; 2], side: f32, t: f32) {
        for wave in 0..3 {
            let part = (t * 0.55 + wave as f32 / 3.0).fract();
            let radius = 6.0 + 24.0 * part;
            let point = |step: i32| {
                let (sin, cos) = (step as f32 * 0.11).sin_cos();
                [x + side * radius * cos, y + radius * sin]
            };
            let alpha = 0.9 * (PI * part).sin();
            for step in -6..6 {
                self.streak(point(step), point(step + 1), 1.6, LAMP, alpha);
            }
        }
    }

    /// One time of the day with a small picture of its sun.
    fn moment(&self, bounds: [f32; 4], tile: &Tile, unix: i64, t: f32) {
        let &Tile {
            name,
            prayer,
            at,
            current,
            next,
        } = tile;
        let [l, y, r, _] = bounds;
        let (x, wide) = ((l + r) / 2.0, r - l - 4.0);
        self.card(bounds, 13.0, if current { SURFACE } else { CARD });
        if next && self.contrast.is_none() {
            let beat = 0.5 + 0.5 * (t * 2.2).sin();
            self.fill_card(bounds, 13.0, PRAYER, 0.14 + 0.1 * beat);
        }
        let past = at <= unix && !current;
        let ink = if past { MUTED } else { WHITE };
        let shown = if past { 0.45 } else { 1.0 };
        self.faded(shown, |s| s.badge([x, y + 19.0], prayer, t));
        let bright = if next || current { WHITE } else { SOFT };
        self.write([x, y + 42.0], wide, name, (11.5, 600, bright), Middle);
        let time = clock::local_time(at).map_or_else(String::new, |local| clock::label(&local));
        let size = if wide < 70.0 { 12.0 } else { 13.0 };
        self.write([x, y + 58.0], wide, &time, (size, 700, ink), Middle);
    }

    fn badge(&self, [x, y]: [f32; 2], prayer: Option<Prayer>, t: f32) {
        let line = y + 6.0;
        let rays = |at: [f32; 2], ink: u32, from: f32, half: bool| {
            let count = if half { 5 } else { 8 };
            for i in 0..count {
                let angle = if half {
                    PI + PI * (i as f32 + 0.5) / count as f32
                } else {
                    (i as f32 / count as f32 + t / 60.0) * TAU
                };
                let (sin, cos) = angle.sin_cos();
                let [from, to] = [from, from + 2.8].map(|r| [at[0] + r * cos, at[1] + r * sin]);
                self.streak(from, to, 1.5, self.ink(ink), 1.0);
            }
        };
        let half = |ink: u32| {
            let bounds = [x - 5.5, line - 5.5, x + 5.5, line + 5.5];
            // SAFETY: The clip is nested in the active draw batch and popped after the sun.
            unsafe {
                self.target.PushAxisAlignedClip(
                    &rect([x - 8.0, line - 8.0, x + 8.0, line - 1.0]),
                    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                );
                self.fill_card(bounds, 5.5, ink, 1.0);
                self.target.PopAxisAlignedClip();
            }
            rays([x, line], ink, 8.2, true);
        };
        let ground = || {
            let ink = self.ink(MUTED);
            self.streak([x - 12.0, line], [x + 12.0, line], 1.5, ink, 1.0);
        };
        let Some(prayer) = prayer else {
            self.icon(Icon::Fasting, [x, y], 21.0, 0xffb454, 1.0);
            return;
        };
        match prayer {
            Prayer::Fajr => {
                rays([x, line + 1.0], PRAYER, 5.5, true);
                ground();
            }
            Prayer::Sunrise => {
                half(0xffb454);
                ground();
            }
            Prayer::Maghrib => {
                half(0xff7d5c);
                ground();
            }
            Prayer::Dhuhr => {
                self.fill_card(ball([x, y], 5.0), 5.0, 0xffc93d, 1.0);
                rays([x, y], 0xffc93d, 7.6, false);
            }
            Prayer::Asr => {
                self.fill_card(ball([x + 5.0, y - 2.0], 4.6), 4.6, 0xffb038, 1.0);
                rays([x + 5.0, y - 2.0], 0xffb038, 7.0, false);
                self.shape(Icon::Cloud, [x - 4.0, y + 4.0], 20.0, self.ink(SOFT), 1.0);
            }
            Prayer::Isha => {
                self.shape(Icon::Moon, [x, y], 17.0, self.ink(0xd9d2ff), 1.0);
                let beat = 0.5 + 0.5 * (t * 2.0).sin();
                self.fill_card(
                    ball([x + 9.0, y - 6.0], 1.3),
                    1.3,
                    0xd9d2ff,
                    0.4 + 0.6 * beat,
                );
            }
        }
    }

    /// Fills a rounded area with a gradient between two points.
    pub(super) fn shade(
        &self,
        bounds: [f32; 4],
        radius: f32,
        [from, to]: [[f32; 2]; 2],
        colors: [(u32, f32); 2],
    ) {
        let mut line = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES::default();
        [line.startPoint.X, line.startPoint.Y] = from;
        [line.endPoint.X, line.endPoint.Y] = to;
        // SAFETY: The stops live for the call, and everything is released after the fill.
        unsafe {
            let shown = self.brush.GetOpacity();
            let [first, last] = colors.map(|(ink, alpha)| with_alpha(ink, alpha * shown));
            let stops = [(0.0, first), (1.0, last)]
                .map(|(position, color)| D2D1_GRADIENT_STOP { position, color });
            let target: &ID2D1RenderTarget = &self.target;
            let brush = target
                .CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .and_then(|stops| self.target.CreateLinearGradientBrush(&line, None, &stops));
            if let Ok(brush) = brush {
                let area = D2D1_ROUNDED_RECT {
                    rect: rect(bounds),
                    radiusX: radius,
                    radiusY: radius,
                };
                self.target.FillRoundedRectangle(&area, &brush);
            }
        }
    }

    /// Keeps a picture within a card with round corners.
    fn inside(&self, bounds: [f32; 4], radius: f32, paint: impl FnOnce(&Self)) {
        let area = D2D1_ROUNDED_RECT {
            rect: rect(bounds),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: The mask and the layer belong to this target and draw batch. The layer is
        // popped before the parameters release the mask.
        unsafe {
            let mask = self
                .target
                .GetFactory()
                .and_then(|factory| factory.CreateRoundedRectangleGeometry(&area));
            let Ok(mask) = mask else { return };
            let mut layer = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect(bounds),
                geometricMask: std::mem::ManuallyDrop::new(mask.cast().ok()),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                opacity: 1.0,
                ..Default::default()
            };
            layer.maskTransform.M11 = 1.0;
            layer.maskTransform.M22 = 1.0;
            self.target.PushLayer(&layer, None);
            paint(self);
            self.target.PopLayer();
            std::mem::ManuallyDrop::drop(&mut layer.geometricMask);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zenlid_core::hijri::Hijri;

    const TIMES: [i64; 6] = [16_000, 20_000, 43_000, 55_000, 65_000, 69_500];

    #[test]
    fn the_countdown_never_ends_early() {
        assert_eq!(left(1, false), "0h 01m");
        assert_eq!(left(3_601, false), "1h 01m");
        assert_eq!(left(3_661, true), "1:01:01");
        assert_eq!(left(59, true), "0:00:59");
    }

    #[test]
    fn a_fast_counts_to_imsak_then_to_iftar_and_then_to_the_next() {
        let date = Hijri {
            year: 1448,
            month: 9,
            day: 12,
        };
        let mut fasting = Fasting {
            date,
            today: Some(Fast::Ramadan),
            next: Some((1, Fast::Ramadan)),
            imsak: 10,
        };
        let text = |f: &Fasting, unix| fast_text(f, unix, TIMES).unwrap();
        assert_eq!(text(&fasting, 11_800).0, "Ramadan 12   ·   imsak in 1h 00m");
        assert_eq!(
            text(&fasting, 15_400).0,
            "Ramadan 12   ·   iftar in 13h 47m"
        );
        assert_eq!(text(&fasting, 40_500).1, Some(0.5));
        assert_eq!(text(&fasting, 65_000), ("Ramadan tomorrow".into(), None));
        fasting.today = None;
        fasting.next = Some((4, Fast::Monday));
        assert_eq!(text(&fasting, 11_800).0, "Monday fast in 4 days");
        fasting.next = None;
        assert_eq!(fast_text(&fasting, 11_800, TIMES), None);
    }

    #[test]
    fn sun_and_moon_take_turns_without_a_jump() {
        assert_eq!(journey(20_000, TIMES).1, 0.0);
        assert!(journey(20_000, TIMES).0 && !journey(65_000, TIMES).0);
        for unix in (0..DAY).step_by(300) {
            let (_, part, stops) = journey(unix, TIMES);
            assert!((0.0..=1.0).contains(&part), "{unix}");
            assert!(stops.iter().all(|stop| (0.0..1.0).contains(stop)), "{unix}");
        }
        // Midnight is in the middle of one night.
        let [before, after] = [DAY - 1, 0].map(|unix| journey(unix, TIMES).1);
        assert!((before - after).abs() < 0.01);
        assert_eq!(hue(0, TIMES), hue(DAY - 1, TIMES));
        assert_eq!(hue(43_000, TIMES).night, 0.0);
    }
}
