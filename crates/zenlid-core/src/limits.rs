//! Claude quota meters: parsing, merging, freshness and threshold alerts.
//!
//! Callers supply every time as Unix seconds.

use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::Value;

const THRESHOLDS: [u8; 2] = [70, 90];
const FRESH_SECONDS: i64 = 15 * 60;
const EXPIRED_SECONDS: i64 = 6 * 60 * 60;
/// Reset times this close describe the same window.
const RESET_JITTER_SECONDS: i64 = 60;
const WINDOW_LIMIT: usize = 16;
const MAX_SCOPE_BYTES: usize = 128;
// Last second representable by a four-digit UTC year. Reject millisecond epochs.
const LAST_SECOND: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimitSource {
    Usage,
    StatusLine,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LimitWindow {
    FiveHour,
    Weekly,
    WeeklyScoped {
        model: Option<String>,
        surface: Option<String>,
    },
}

pub(crate) fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

impl LimitWindow {
    fn valid(&self) -> bool {
        match self {
            Self::WeeklyScoped { model, surface } => [model, surface].into_iter().all(|label| {
                label.as_ref().is_none_or(|s| {
                    !s.trim().is_empty() && s.len() <= MAX_SCOPE_BYTES && !s.contains(unsafe_char)
                })
            }),
            _ => true,
        }
    }
}

fn checked_window<'de, D: Deserializer<'de>>(input: D) -> Result<LimitWindow, D::Error> {
    let window = LimitWindow::deserialize(input)?;
    if window.valid() {
        Ok(window)
    } else {
        Err(de::Error::custom("invalid limit scope"))
    }
}

fn percent<'de, D: Deserializer<'de>>(input: D) -> Result<f64, D::Error> {
    let value = f64::deserialize(input)?;
    if (0.0..=100.0).contains(&value) {
        Ok(value)
    } else {
        Err(de::Error::custom("invalid limit percentage"))
    }
}

fn reset<'de, D: Deserializer<'de>>(input: D) -> Result<Option<i64>, D::Error> {
    let value = Option::<i64>::deserialize(input)?;
    if value.is_none_or(|v| (1..=LAST_SECOND).contains(&v)) {
        Ok(value)
    } else {
        Err(de::Error::custom("invalid reset time"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    #[serde(deserialize_with = "checked_window")]
    pub window: LimitWindow,
    /// Source precision, always within 0 to 100.
    #[serde(deserialize_with = "percent")]
    pub used_percent: f64,
    #[serde(default, deserialize_with = "reset")]
    pub resets_at: Option<i64>,
}

impl Reading {
    /// Status-line IPC may contain only the two unscoped windows.
    #[must_use]
    pub fn valid_for(&self, source: LimitSource) -> bool {
        (0.0..=100.0).contains(&self.used_percent)
            && self
                .resets_at
                .is_none_or(|v| (1..=LAST_SECOND).contains(&v))
            && self.window.valid()
            && (source == LimitSource::Usage
                || !matches!(self.window, LimitWindow::WeeklyScoped { .. }))
    }
}

#[derive(Debug, PartialEq)]
pub enum LimitReport {
    /// The input carries no usage report.
    Absent,
    /// The report exists but has no meter list.
    Unavailable,
    /// The report exists but its meter list has the wrong shape.
    Invalid,
    Meters {
        readings: Vec<Reading>,
        unknown: usize,
        invalid: usize,
    },
}

/// Parses one stream-json line of the `/usage` probe.
#[must_use]
pub fn parse_usage_line(line: &str) -> LimitReport {
    let Ok(event) = serde_json::from_str::<Value>(line) else {
        return LimitReport::Absent;
    };
    LimitSource::Usage.parse(&event)
}

impl LimitSource {
    /// Parse an already decoded event, allowing the probe to inspect cost signals too.
    #[must_use]
    pub fn parse(self, event: &Value) -> LimitReport {
        match self {
            Self::Usage => usage_report(event),
            Self::StatusLine => status_report(event),
        }
    }
}

fn usage_report(event: &Value) -> LimitReport {
    if event["type"] != "assistant" {
        return LimitReport::Absent;
    }
    let Some(report) = event.get("usage_report") else {
        return LimitReport::Absent;
    };
    if !(report.is_null() || report.is_object())
        || !(report["rate_limits"].is_null() || report["rate_limits"].is_object())
    {
        return LimitReport::Invalid;
    }
    let rows = match report.get("rate_limits").and_then(|r| r.get("limits")) {
        Some(Value::Array(rows)) => rows,
        Some(Value::Null) | None => return LimitReport::Unavailable,
        Some(_) => return LimitReport::Invalid,
    };
    let (mut readings, mut unknown, mut invalid) = (Vec::new(), 0, 0);
    for row in rows {
        let label = |scope: &str| {
            row["scope"][scope]["display_name"].as_str().map(|name| {
                let mut label = name.trim().to_owned();
                label.retain(|c| !unsafe_char(c));
                label
            })
        };
        let window = match row["kind"].as_str().filter(|kind| !kind.trim().is_empty()) {
            Some("session") => LimitWindow::FiveHour,
            Some("weekly_all") => LimitWindow::Weekly,
            Some("weekly_scoped") => LimitWindow::WeeklyScoped {
                model: label("model"),
                surface: label("surface"),
            },
            Some(_) => {
                unknown += 1;
                continue;
            }
            None => {
                invalid += 1;
                continue;
            }
        };
        let resets_at = row["resets_at"].as_str().and_then(unix_seconds);
        let Some(new) = reading(window, &row["percent"], resets_at) else {
            invalid += 1;
            continue;
        };
        if !insert_reading(&mut readings, new) {
            invalid += 1;
        }
    }
    LimitReport::Meters {
        readings,
        unknown,
        invalid,
    }
}

/// Parses the status line fallback. Fields such as `spend_limit` are ignored.
#[must_use]
pub fn parse_status_line(input: &str) -> LimitReport {
    let Ok(status) = serde_json::from_str::<Value>(input) else {
        return LimitReport::Absent;
    };
    LimitSource::StatusLine.parse(&status)
}

fn status_report(status: &Value) -> LimitReport {
    let limits = match status.get("rate_limits") {
        Some(Value::Object(limits)) => limits,
        Some(Value::Null) => return LimitReport::Unavailable,
        Some(_) => return LimitReport::Invalid,
        None => return LimitReport::Absent,
    };
    let (mut readings, mut invalid) = (Vec::new(), 0);
    for (key, window) in [
        ("five_hour", LimitWindow::FiveHour),
        ("seven_day", LimitWindow::Weekly),
    ] {
        let Some(row) = limits.get(key).filter(|row| !row.is_null()) else {
            continue;
        };
        match reading(window, &row["used_percentage"], row["resets_at"].as_i64()) {
            Some(reading) => readings.push(reading),
            None => invalid += 1,
        }
    }
    LimitReport::Meters {
        readings,
        unknown: 0,
        invalid,
    }
}

// Reserve both primary windows even when the source introduces many scopes.
fn insert_reading(readings: &mut Vec<Reading>, new: Reading) -> bool {
    if let Some(old) = readings.iter_mut().find(|old| old.window == new.window) {
        *old = new;
    } else if matches!(new.window, LimitWindow::WeeklyScoped { .. })
        && readings
            .iter()
            .filter(|r| matches!(r.window, LimitWindow::WeeklyScoped { .. }))
            .count()
            >= WINDOW_LIMIT - 2
    {
        return false;
    } else {
        readings.push(new);
    }
    true
}

fn reading(window: LimitWindow, percent: &Value, resets_at: Option<i64>) -> Option<Reading> {
    let used_percent = percent.as_f64().filter(|p| (0.0..=100.0).contains(p))?;
    window.valid().then_some(Reading {
        window,
        used_percent,
        resets_at: resets_at.filter(|v| (1..=LAST_SECOND).contains(v)),
    })
}

/// RFC 3339 with an explicit zone. Fractions of a second are dropped.
pub(crate) fn unix_seconds(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| -> Option<i64> {
        let part = text.get(from..to)?;
        part.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let bytes = text.as_bytes();
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if separators.iter().any(|&(i, c)| bytes.get(i) != Some(&c)) {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !(1..=month_days).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let mut zone = text.get(19..)?;
    if let Some(fraction) = zone.strip_prefix('.') {
        zone = fraction.trim_start_matches(|c: char| c.is_ascii_digit());
        if zone.len() == fraction.len() {
            return None;
        }
    }
    let offset = if zone == "Z" {
        0
    } else {
        let sign = match zone.get(..1)? {
            "+" => 1,
            "-" => -1,
            _ => return None,
        };
        let start = text.len() - zone.len();
        if zone.len() != 6 || zone.as_bytes()[3] != b':' {
            return None;
        }
        let (hours, minutes) = (number(start + 1, start + 3)?, number(start + 4, start + 6)?);
        if hours > 23 || minutes > 59 {
            return None;
        }
        sign * (hours * 3600 + minutes * 60)
    };
    // Days from the civil date, counting years from March so leap days end them.
    let march_year = year - i64::from(month <= 2);
    let era = march_year.div_euclid(400);
    let year_of_era = march_year - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    Fresh,
    /// Shown dimmed.
    Stale,
    /// Too old to show a number.
    Expired,
    /// The reset time passed and no newer window has been reported.
    Checking,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meter {
    #[serde(deserialize_with = "checked_window")]
    pub window: LimitWindow,
    #[serde(deserialize_with = "percent")]
    pub used_percent: f64,
    #[serde(deserialize_with = "reset")]
    pub resets_at: Option<i64>,
    pub observed_at: i64,
    pub source: LimitSource,
    pub generation: u64,
    /// Highest threshold already announced, independent of the settings order.
    announced: u8,
}

impl Meter {
    /// First instant the renderer needs to reconsider this observation.
    #[must_use]
    pub fn next_change(&self, now: i64) -> Option<i64> {
        match self.freshness(now) {
            Freshness::Checking => None,
            Freshness::Expired => self.resets_at,
            freshness => {
                let age = if freshness == Freshness::Fresh {
                    FRESH_SECONDS
                } else {
                    EXPIRED_SECONDS
                };
                let deadline = self.observed_at.saturating_add(age + 1);
                Some(self.resets_at.map_or(deadline, |reset| reset.min(deadline)))
            }
        }
    }

    #[must_use]
    pub fn freshness(&self, now: i64) -> Freshness {
        if self.resets_at.is_some_and(|reset| now >= reset) {
            return Freshness::Checking;
        }
        let age = now.saturating_sub(self.observed_at);
        if age <= FRESH_SECONDS {
            Freshness::Fresh
        } else if age <= EXPIRED_SECONDS {
            Freshness::Stale
        } else {
            Freshness::Expired
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitAlertKind {
    /// The highest threshold newly reached, in percent.
    Reached(u8),
    /// A window that had passed a threshold started again below it.
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitAlert {
    pub window: LimitWindow,
    pub kind: LimitAlertKind,
}

/// The newest observation of each window for one account.
#[derive(Debug)]
pub struct Limits {
    meters: Vec<Meter>,
    thresholds: Vec<u8>,
}

impl Default for Limits {
    fn default() -> Self {
        Self::new(THRESHOLDS.to_vec())
    }
}

impl Limits {
    #[must_use]
    pub fn new(mut thresholds: Vec<u8>) -> Self {
        thresholds.retain(|t| (1..=100).contains(t));
        thresholds.sort_unstable();
        thresholds.dedup();
        if thresholds.is_empty() {
            thresholds.extend(THRESHOLDS);
        }
        Self {
            meters: Vec::new(),
            thresholds,
        }
    }

    /// Restore only validated, single-source snapshots. Generations are process-local.
    pub fn restore(&mut self, mut meters: Vec<Meter>, source: LimitSource, now: i64) -> bool {
        if meters.is_empty()
            || meters.len() > WINDOW_LIMIT
            || meters
                .iter()
                .filter(|m| matches!(m.window, LimitWindow::WeeklyScoped { .. }))
                .count()
                > WINDOW_LIMIT - 2
            || meters.iter().enumerate().any(|(i, m)| {
                m.source != source
                    || !(1..=now).contains(&m.observed_at)
                    || !m.window.valid()
                    || (source == LimitSource::StatusLine
                        && matches!(m.window, LimitWindow::WeeklyScoped { .. }))
                    || !(0.0..=100.0).contains(&m.used_percent)
                    || m.resets_at.is_some_and(|v| !(1..=LAST_SECOND).contains(&v))
                    || m.announced > 100
                    || meters[..i].iter().any(|old| old.window == m.window)
            })
        {
            return false;
        }
        for meter in &mut meters {
            meter.generation = 0;
        }
        self.meters = meters;
        true
    }
    #[must_use]
    pub fn meters(&self) -> &[Meter] {
        &self.meters
    }

    /// Call when the account or source context changes.
    pub fn clear(&mut self) {
        self.meters.clear();
    }

    /// The caller assigns a generation at request start, not on completion.
    /// Omitted windows keep ageing independently.
    pub fn observe(
        &mut self,
        source: LimitSource,
        readings: &[Reading],
        generation: u64,
        now: i64,
    ) -> Vec<LimitAlert> {
        let mut alerts = Vec::new();
        for new in readings {
            if !new.valid_for(source) {
                continue;
            }
            let found = self.meters.iter().position(|m| m.window == new.window);
            let meter = match found {
                Some(index) if generation <= self.meters[index].generation => continue,
                Some(index) => &mut self.meters[index],
                None => {
                    if matches!(new.window, LimitWindow::WeeklyScoped { .. })
                        && self
                            .meters
                            .iter()
                            .filter(|m| matches!(m.window, LimitWindow::WeeklyScoped { .. }))
                            .count()
                            >= WINDOW_LIMIT - 2
                    {
                        let Some(expired) = self.meters.iter().position(|m| {
                            matches!(m.window, LimitWindow::WeeklyScoped { .. })
                                && matches!(
                                    m.freshness(now),
                                    Freshness::Expired | Freshness::Checking
                                )
                        }) else {
                            continue;
                        };
                        self.meters.swap_remove(expired);
                    }
                    self.meters.push(Meter {
                        window: new.window.clone(),
                        used_percent: new.used_percent,
                        resets_at: new.resets_at,
                        observed_at: now,
                        source,
                        generation,
                        announced: 0,
                    });
                    let index = self.meters.len() - 1;
                    &mut self.meters[index]
                }
            };
            // An old window can still be reported after reset. It is not a
            // fresh crossing, and must not displace a confirmed newer window.
            if let (Some(old), Some(reset)) = (meter.resets_at, new.resets_at)
                && reset < old.saturating_sub(RESET_JITTER_SECONDS)
            {
                continue;
            }
            let restarted = match (meter.resets_at, new.resets_at) {
                (Some(old), Some(reset)) => reset > old.saturating_add(RESET_JITTER_SECONDS),
                (Some(old), None) => now >= old,
                (None, _) => false,
            };
            let previous = meter.announced;
            meter.resets_at = new.resets_at.or(meter.resets_at.filter(|&old| now < old));
            meter.used_percent = new.used_percent;
            meter.observed_at = now;
            meter.source = source;
            meter.generation = generation;
            if meter.freshness(now) == Freshness::Checking {
                continue;
            }
            if restarted {
                meter.announced = 0;
            }
            let reached = self
                .thresholds
                .iter()
                .rev()
                .find(|&&t| new.used_percent >= f64::from(t))
                .copied()
                .unwrap_or(0);
            let kind = if reached > meter.announced {
                meter.announced = reached;
                Some(LimitAlertKind::Reached(reached))
            } else {
                (restarted && previous > 0 && reached == 0).then_some(LimitAlertKind::Reset)
            };
            if let Some(kind) = kind {
                alerts.push(LimitAlert {
                    window: meter.window.clone(),
                    kind,
                });
            }
        }
        alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_340_000;
    const RESET: i64 = 1_798_349_400;

    fn five_hour(used_percent: f64, resets_at: Option<i64>) -> [Reading; 1] {
        [Reading {
            window: LimitWindow::FiveHour,
            used_percent,
            resets_at,
        }]
    }

    #[test]
    fn report_keeps_good_meters_and_never_invents_a_zero() {
        let line = r#"{"type":"assistant","usage_report":{"rate_limits":{"limits":[
            null,
            {"kind":"session","percent":62,"resets_at":"2026-12-27T12:30:00.5+07:00"},
            {"kind":"weekly_all","percent":"41"},
            {"kind":"weekly_scoped","percent":105},
            {"kind":"weekly_scoped","percent":12,"scope":{"model":{"display_name":"Demo"}},"resets_at":"2026-12-29T00:00:00"},
            {"kind":"future_kind","percent":1}]}}}"#;
        let LimitReport::Meters {
            readings,
            unknown,
            invalid,
        } = parse_usage_line(line)
        else {
            panic!("expected meters");
        };
        assert_eq!((unknown, invalid), (1, 3));
        assert_eq!(readings.len(), 2);
        assert_eq!(readings[0], five_hour(62.0, Some(RESET))[0]);
        // A reset time without a zone drops only the reset.
        assert_eq!(
            (readings[1].used_percent, readings[1].resets_at),
            (12.0, None)
        );
    }

    #[test]
    fn missing_null_empty_and_broken_reports_differ() {
        let report = |limits: &str| {
            parse_usage_line(&format!(
                r#"{{"type":"assistant","usage_report":{{"rate_limits":{{"limits":{limits}}}}}}}"#
            ))
        };
        assert_eq!(parse_usage_line("{oops"), LimitReport::Absent);
        assert_eq!(
            parse_usage_line(r#"{"type":"assistant"}"#),
            LimitReport::Absent
        );
        assert_eq!(report("null"), LimitReport::Unavailable);
        assert_eq!(report("{}"), LimitReport::Invalid);
        assert_eq!(
            report("[]"),
            LimitReport::Meters {
                readings: Vec::new(),
                unknown: 0,
                invalid: 0
            }
        );
    }

    #[test]
    fn status_line_accepts_a_single_window() {
        let report = parse_status_line(
            r#"{"rate_limits":{"seven_day":{"used_percentage":41,"resets_at":1798502400},"spend_limit":{}}}"#,
        );
        assert_eq!(
            report,
            LimitReport::Meters {
                readings: vec![Reading {
                    window: LimitWindow::Weekly,
                    used_percent: 41.0,
                    resets_at: unix_seconds("2026-12-29T00:00:00Z"),
                }],
                unknown: 0,
                invalid: 0
            }
        );
    }

    #[test]
    fn late_responses_are_ignored_and_omitted_windows_keep_ageing() {
        let mut limits = Limits::default();
        limits.observe(LimitSource::StatusLine, &five_hour(62.0, None), 2, NOW);
        limits.observe(LimitSource::Usage, &five_hour(10.0, None), 1, NOW + 5);
        let meter = &limits.meters()[0];
        assert_eq!(meter.used_percent, 62.0);
        assert_eq!(meter.freshness(NOW + 900), Freshness::Fresh);
        assert_eq!(meter.freshness(NOW + 901), Freshness::Stale);
        assert_eq!(meter.freshness(NOW + 21_600), Freshness::Stale);
        assert_eq!(meter.freshness(NOW + 21_601), Freshness::Expired);
    }

    #[test]
    fn each_threshold_alerts_once_and_recovery_needs_a_new_window() {
        let mut limits = Limits::default();
        let mut see = |percent, reset, sequence: u64, now| {
            limits
                .observe(
                    LimitSource::Usage,
                    &five_hour(percent, reset),
                    sequence,
                    now,
                )
                .into_iter()
                .map(|alert| alert.kind)
                .collect::<Vec<_>>()
        };
        use LimitAlertKind::{Reached, Reset};
        assert_eq!(see(69.0, Some(RESET), 1, NOW), []);
        assert_eq!(see(70.0, Some(RESET), 2, NOW), [Reached(70)]);
        assert_eq!(see(70.0, Some(RESET + 1), 3, NOW), []);
        assert_eq!(see(93.0, None, 4, NOW), [Reached(90)]);
        // The clock passing the reset is not proof of recovery.
        assert_eq!(see(93.0, Some(RESET), 5, RESET + 30), []);
        assert_eq!(see(0.0, Some(RESET + 18_000), 6, RESET + 60), [Reset]);
        // A jump over both thresholds announces only the highest.
        assert_eq!(
            see(94.0, Some(RESET + 18_000), 7, RESET + 90),
            [Reached(90)]
        );
        assert_eq!(see(0.0, None, 8, RESET + 18_000), [Reset]);
    }

    #[test]
    fn passed_reset_shows_checking_instead_of_the_old_number() {
        let mut limits = Limits::default();
        limits.observe(LimitSource::Usage, &five_hour(62.0, Some(RESET)), 1, NOW);
        assert_eq!(limits.meters()[0].next_change(RESET - 1), Some(RESET));
        assert_eq!(limits.meters()[0].freshness(RESET), Freshness::Checking);
        assert_eq!(limits.meters()[0].next_change(RESET), None);
    }

    #[test]
    fn malformed_reports_and_unsafe_scope_labels_do_not_escape() {
        for invalid in ["false", r#"{"rate_limits":"bad"}"#] {
            let line = format!(r#"{{"type":"assistant","usage_report":{invalid}}}"#);
            assert_eq!(parse_usage_line(&line), LimitReport::Invalid);
        }
        let line = r#"{"type":"assistant","usage_report":{"rate_limits":{"limits":[
            {"kind":"weekly_scoped","percent":33.5,"scope":{"model":{"display_name":"De\u202emo\n"}}},
            {"kind":"session","percent":10},{"kind":"session","percent":12},
            {"kind":"session","percent":false},{"kind":"","percent":70}]}}}"#;
        let LimitReport::Meters {
            readings,
            invalid,
            unknown,
        } = parse_usage_line(line)
        else {
            panic!("expected a partial report");
        };
        assert_eq!((invalid, unknown), (2, 0));
        assert_eq!(readings.len(), 2);
        assert_eq!(
            readings[0].window,
            LimitWindow::WeeklyScoped {
                model: Some("Demo".into()),
                surface: None,
            }
        );
        assert!(!readings[0].valid_for(LimitSource::StatusLine));
        assert_eq!(readings[1].used_percent, 12.0);
    }

    #[test]
    fn ipc_rejects_invalid_percent_and_epoch_but_source_keeps_a_good_percent() {
        for json in [
            r#"{"window":"weekly","used_percent":100.01}"#,
            r#"{"window":"weekly","used_percent":-1}"#,
            r#"{"window":"weekly","used_percent":5,"resets_at":1798349400000}"#,
            r#"{"window":{"weekly_scoped":{"model":"x\n","surface":null}},"used_percent":5}"#,
            r#"{"window":"weekly","used_percent":5,"untrusted":true}"#,
        ] {
            assert!(serde_json::from_str::<Reading>(json).is_err(), "{json}");
        }
        let LimitReport::Meters {
            readings, invalid, ..
        } = parse_status_line(
            r#"{"rate_limits":{"five_hour":{"used_percentage":89.99,"resets_at":1798349400000},"seven_day":{"used_percentage":"5"}}}"#,
        )
        else {
            panic!("expected a valid five-hour window");
        };
        assert_eq!(invalid, 1);
        assert_eq!(readings, five_hour(89.99, None));
    }

    #[test]
    fn restored_custom_thresholds_hold_across_restarts_and_ignore_previous_windows() {
        let mut limits = Limits::new(vec![95, 0, 80, 80]);
        let observe = |limits: &mut Limits, value, reset, generation| {
            limits.observe(
                LimitSource::Usage,
                &five_hour(value, Some(reset)),
                generation,
                NOW,
            )
        };
        assert!(observe(&mut limits, 79.99, RESET, 1).is_empty());
        assert_eq!(
            observe(&mut limits, 80.0, RESET, 2)[0].kind,
            LimitAlertKind::Reached(80)
        );
        let saved = serde_json::to_vec(limits.meters()).unwrap();
        let mut restored = Limits::new(vec![80, 95]);
        assert!(restored.restore(
            serde_json::from_slice(&saved).unwrap(),
            LimitSource::Usage,
            NOW
        ));
        assert!(observe(&mut restored, 88.0, RESET, 1).is_empty());
        assert_eq!(restored.meters()[0].used_percent, 88.0);
        assert_eq!(
            observe(&mut restored, 95.0, RESET, 2)[0].kind,
            LimitAlertKind::Reached(95)
        );
        assert_eq!(
            observe(&mut restored, 10.0, RESET + 18_000, 3)[0].kind,
            LimitAlertKind::Reset
        );
        assert!(observe(&mut restored, 100.0, RESET, 4).is_empty());
        assert_eq!(restored.meters()[0].used_percent, 10.0);
    }

    #[test]
    fn cache_rejects_mixed_sources_duplicate_windows_and_future_observations() {
        let mut limits = Limits::default();
        let usage = LimitSource::Usage;
        limits.observe(usage, &five_hour(89.9, Some(RESET)), 1, NOW);
        let first = limits.meters()[0].clone();
        let mut other = first.clone();
        other.window = LimitWindow::Weekly;
        other.source = LimitSource::StatusLine;
        assert!(!limits.restore(vec![first.clone(), other], usage, NOW));
        assert!(!limits.restore(vec![first.clone(), first.clone()], usage, NOW));
        assert!(!limits.restore(vec![first.clone()], usage, NOW - 1));
        assert_eq!(limits.meters(), &[first]);
    }

    #[test]
    fn missing_reset_preserves_countdown_and_deduplication_until_confirmed() {
        let mut limits = Limits::default();
        let source = LimitSource::Usage;
        let alerts = limits.observe(source, &five_hour(90.0, Some(RESET)), 1, NOW);
        assert_eq!(alerts[0].kind, LimitAlertKind::Reached(90));
        assert!(
            limits
                .observe(source, &five_hour(50.0, None), 2, NOW + 1)
                .is_empty()
        );
        assert_eq!(limits.meters()[0].resets_at, Some(RESET));
        assert!(
            limits
                .observe(source, &five_hour(95.0, None), 3, NOW + 2)
                .is_empty()
        );
        let reset = limits.observe(source, &five_hour(5.0, None), 4, RESET + 1);
        assert_eq!(reset[0].kind, LimitAlertKind::Reset);
        assert!(
            limits
                .observe(source, &five_hour(4.0, None), 5, RESET + 2)
                .is_empty()
        );
        assert_eq!(limits.meters()[0].resets_at, None);
    }

    #[test]
    fn newer_partial_reports_preserve_the_age_and_source_of_other_windows() {
        let mut limits = Limits::default();
        let weekly = Reading {
            window: LimitWindow::Weekly,
            used_percent: 27.0,
            resets_at: None,
        };
        limits.observe(LimitSource::Usage, &five_hour(62.0, None), 1, NOW);
        limits.observe(LimitSource::StatusLine, &[weekly], 3, NOW + 901);
        limits.observe(LimitSource::Usage, &five_hour(63.0, None), 2, NOW + 3);
        assert_eq!(limits.meters()[0].observed_at, NOW + 3);
        assert_eq!(limits.meters()[0].source, LimitSource::Usage);
        assert_eq!(limits.meters()[0].freshness(NOW + 904), Freshness::Stale);
        assert_eq!(limits.meters()[1].source, LimitSource::StatusLine);
        assert_eq!(limits.meters()[1].freshness(NOW + 904), Freshness::Fresh);
    }
}
