//! Local Claude usage counters and the latest observed model for each physical transcript.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::{claude::valid_model, limits::unix_seconds};

/// Length of the local activity estimate, not a quota calculation.
pub const FIVE_HOURS: i64 = 5 * 3600;
const WEEK: i64 = 7 * 24 * 3600;

#[derive(Deserialize)]
struct Rate {
    input: u64,
    output: u64,
    write_5m: u64,
    write_1h: u64,
    read: u64,
}

#[derive(Deserialize)]
struct LongPrompt {
    above: u64,
    #[serde(flatten)]
    rate: Rate,
}

#[derive(Deserialize)]
struct Tier<'a> {
    #[serde(borrow)]
    models: Vec<&'a str>,
    #[serde(flatten)]
    rate: Rate,
    long_prompt: Option<LongPrompt>,
}

#[derive(Deserialize)]
struct Prices<'a> {
    #[serde(borrow)]
    rates: Vec<Tier<'a>>,
}

static PRICES: LazyLock<Prices<'static>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("tokens/prices.json")).expect("invalid bundled price table")
});

fn rate(model: &str, prompt: u64) -> Option<&'static Rate> {
    let tier = PRICES.rates.iter().find(|t| t.models.contains(&model))?;
    match &tier.long_prompt {
        Some(long) if prompt > long.above => Some(&long.rate),
        _ => Some(&tier.rate),
    }
}

#[derive(Deserialize)]
struct Row<'a> {
    r#type: &'a str,
    timestamp: &'a str,
    #[serde(borrow)]
    message: Message<'a>,
}

#[derive(Deserialize)]
struct Message<'a> {
    id: &'a str,
    model: &'a str,
    usage: Usage,
}

#[derive(Deserialize)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
    cache_read_input_tokens: Option<u32>,
    cache_creation_input_tokens: Option<u32>,
    cache_creation: Option<Writes>,
}

#[derive(Deserialize)]
struct Writes {
    ephemeral_5m_input_tokens: Option<u32>,
    ephemeral_1h_input_tokens: Option<u32>,
}

#[derive(Debug)]
struct Sample {
    at: i64,
    nanos: u32,
    input: u32,
    output: u32,
    read: u32,
    written: u64,
    nano_usd: Option<u64>,
}

impl Sample {
    fn parse(line: &[u8]) -> Option<(&str, &str, Self)> {
        let row: Row<'_> =
            serde_json::from_slice(line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line)).ok()?;
        let Message { id, model, usage } = row.message;
        if row.r#type != "assistant"
            || id.is_empty()
            || id.len() > 128
            || id.chars().any(char::is_control)
            || model.is_empty()
            || model == "<synthetic>"
        {
            return None;
        }
        let at = unix_seconds(row.timestamp)?;
        // Streaming copies can land in different files within the same second.
        let mut nanos = 0;
        if let Some((_, fraction)) = row.timestamp.split_once('.') {
            for (digit, place) in fraction
                .bytes()
                .take_while(u8::is_ascii_digit)
                .zip((0..9).rev())
            {
                nanos += u32::from(digit - b'0') * 10u32.pow(place);
            }
        }
        let input = usage.input_tokens;
        let output = usage.output_tokens;
        let read = usage.cache_read_input_tokens.unwrap_or_default();
        // Older logs only have the aggregate. Estimate those at the default 5-minute TTL.
        let total = usage.cache_creation_input_tokens.unwrap_or_default();
        let (short, long) = match usage.cache_creation {
            Some(writes) => {
                let long = writes.ephemeral_1h_input_tokens.unwrap_or_default();
                let short = writes
                    .ephemeral_5m_input_tokens
                    .unwrap_or_else(|| total.saturating_sub(long));
                (short, long)
            }
            None => (total, 0),
        };
        let written = u64::from(short) + u64::from(long);
        let prompt = u64::from(input) + written + u64::from(read);
        let nano_usd = rate(model, prompt).map(|r| {
            u64::from(input) * r.input
                + u64::from(output) * r.output
                + u64::from(short) * r.write_5m
                + u64::from(long) * r.write_1h
                + u64::from(read) * r.read
        });
        Some((
            id,
            model,
            Self {
                at,
                nanos,
                input,
                output,
                read,
                written,
                nano_usd,
            },
        ))
    }
}

/// Last valid assistant row per message in one physical log.
#[derive(Default)]
pub struct Transcript {
    messages: HashMap<Box<str>, Sample>,
    model: Option<((i64, u32), Box<str>)>,
}

impl Transcript {
    /// Returns false only if a new ID would exceed the caller's index budget.
    #[must_use]
    pub fn record(&mut self, line: &[u8], capacity: usize) -> bool {
        if let Some((id, model, sample)) = Sample::parse(line) {
            let time = (sample.at, sample.nanos);
            if let Some(previous) = self.messages.get_mut(id) {
                *previous = sample;
            } else if self.messages.len() >= capacity {
                return false;
            } else {
                self.messages.insert(id.into(), sample);
            }
            if valid_model(model) && self.model.as_ref().is_none_or(|(at, _)| time >= *at) {
                if let Some((at, prior)) = &mut self.model
                    && prior.as_ref() == model
                {
                    *at = time;
                } else {
                    self.model = Some((time, model.into()));
                }
            }
        }
        true
    }

    /// The latest model ID in this physical log, excluding future timestamps.
    #[must_use]
    pub fn model(&self, now: i64) -> Option<((i64, u32), &str)> {
        let (time, model) = self.model.as_ref()?;
        (time.0 <= now).then_some((*time, model.as_ref()))
    }

    /// Number of contributions retained by this log, including duplicates in other logs.
    #[must_use]
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }
}

/// Counts and standard API equivalent, rounded only for display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub input: u64,
    pub output: u64,
    pub cache_write: u64,
    pub cache_read: u64,
    nano_usd: u128,
    priced: bool,
    missing: bool,
}

impl Totals {
    fn add(&mut self, sample: &Sample) {
        self.input += u64::from(sample.input);
        self.output += u64::from(sample.output);
        self.cache_write += sample.written;
        self.cache_read += u64::from(sample.read);
        if let Some(price) = sample.nano_usd {
            self.nano_usd += u128::from(price);
            self.priced = true;
        } else {
            self.missing = true;
        }
    }

    /// Includes both cache hits and cache writes.
    #[must_use]
    pub fn tokens(&self) -> u64 {
        self.input + self.output + self.cache_write + self.cache_read
    }

    /// A trailing plus means at least one model was not priced.
    #[must_use]
    pub fn cost_label(&self) -> String {
        if !self.priced {
            return "—".into();
        }
        let cents = (self.nano_usd + 5_000_000) / 10_000_000;
        let partial = if self.missing { "+" } else { "" };
        format!("≈${}.{:02}{partial}", cents / 100, cents % 100)
    }
}

/// A missing value means no usable local observation for that scope.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UsageSnapshot {
    pub session_id: Option<String>,
    pub model: Option<Box<str>>,
    pub session: Option<Totals>,
    pub today: Option<Totals>,
    pub five_hour: Option<Totals>,
    /// The last seven days, counted in hours and not from midnight.
    pub week: Option<Totals>,
}

/// Combines per-file indexes without losing the surviving copy on deletion or rotation.
/// Files name their parent session, including for subagents. Times are Unix seconds.
#[must_use]
pub fn aggregate<'a>(
    files: impl Iterator<Item = (&'a str, &'a Transcript)>,
    session: Option<&str>,
    now: i64,
    local_midnight: Option<i64>,
    resets_at: Option<i64>,
) -> UsageSnapshot {
    let mut latest = HashMap::new();
    for (owner, file) in files {
        for (id, sample) in &file.messages {
            if sample.at > now {
                continue;
            }
            let entry = latest.entry(id.as_ref()).or_insert((owner, sample));
            if (sample.at, sample.nanos) >= (entry.1.at, entry.1.nanos) {
                *entry = (owner, sample);
            }
        }
    }
    let cutoff = resets_at
        .filter(|&end| end > now && end <= now.saturating_add(FIVE_HOURS))
        .map(|end| end - FIVE_HOURS);
    let mut result = UsageSnapshot {
        session_id: session.map(str::to_owned),
        // Every message is known here, so none in a period means zero and not unknown.
        today: local_midnight.map(|_| Totals::default()),
        week: Some(Totals::default()),
        ..UsageSnapshot::default()
    };
    for (owner, sample) in latest.into_values() {
        if session == Some(owner) {
            result.session.get_or_insert_default().add(sample);
        }
        if local_midnight.is_some_and(|start| sample.at >= start) {
            result.today.get_or_insert_default().add(sample);
        }
        if cutoff.is_some_and(|start| sample.at >= start) {
            result.five_hour.get_or_insert_default().add(sample);
        }
        if sample.at >= now.saturating_sub(WEEK) {
            result.week.get_or_insert_default().add(sample);
        }
    }
    result
}

/// Compact token count, promoting on rounding instead of displaying 1000M.
#[must_use]
pub fn compact_number(value: u64) -> String {
    let (unit, suffix) = match value {
        0..1_000 => return value.to_string(),
        1_000..999_500 => (1_000, 'k'),
        999_500..999_500_000 => (1_000_000, 'M'),
        _ => (1_000_000_000, 'B'),
    };
    if suffix != 'B' && value >= unit * 100 {
        return format!("{}{suffix}", (value + unit / 2) / unit);
    }
    let tenths = (value / (unit / 20)).div_ceil(2);
    if suffix != 'B' && tenths.is_multiple_of(10) {
        format!("{}{suffix}", tenths / 10)
    } else {
        format!("{}.{}{suffix}", tenths / 10, tenths % 10)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: &str = "2026-12-27T04:00:00Z";

    fn row(id: &str, model: &str, timestamp: &str, output: u32) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{timestamp}","message":{{"id":"{id}","model":"{model}","usage":{{"input_tokens":20,"output_tokens":{output}}}}}}}"#
        )
    }

    #[test]
    fn latest_valid_copy_wins_across_parent_and_subagent() {
        let now = unix_seconds(TIME).unwrap();
        let mut parent = Transcript::default();
        let mut child = Transcript::default();
        assert!(parent.record(row("m", "demo", TIME, 4).as_bytes(), 1));
        assert!(parent.record(row("m", "demo", "2026-12-27T04:00:00.9Z", 9).as_bytes(), 1));
        assert!(child.record(
            row("m", "demo", "2026-12-27T04:00:00.123Z", 6).as_bytes(),
            1
        ));
        assert!(parent.record(row("m", "<synthetic>", TIME, 0).as_bytes(), 1));
        assert!(parent.record(b"{broken", 1));
        assert!(!parent.record(row("other", "demo", TIME, 2).as_bytes(), 1));
        let both = aggregate(
            [("p", &parent), ("p", &child)].into_iter(),
            Some("p"),
            now,
            Some(now),
            None,
        );
        assert_eq!(both.session.unwrap().tokens(), 29);
        assert_eq!(both.today.unwrap().cost_label(), "—");
        assert_eq!(both.five_hour, None);
        let remaining = aggregate([("p", &child)].into_iter(), Some("p"), now, Some(now), None);
        assert_eq!(remaining.session.unwrap().tokens(), 26);
    }

    #[test]
    fn model_uses_the_latest_valid_assistant_timestamp() {
        let now = unix_seconds(TIME).unwrap();
        let mut log = Transcript::default();
        for (id, model, at) in [
            ("latest", "claude-opus-5", "2026-12-27T04:00:00.9Z"),
            ("older", "claude-haiku", TIME),
            ("invalid", "not a model", "2026-12-27T04:00:00.95Z"),
        ] {
            assert!(log.record(row(id, model, at, 4).as_bytes(), 3));
        }
        assert_eq!(
            log.model(now).map(|(_, model)| model),
            Some("claude-opus-5")
        );
        assert_eq!(log.model(now - 1), None);
    }

    #[test]
    fn local_midnight_and_quota_reset_rebucket_without_changing_session() {
        let at = unix_seconds(TIME).unwrap();
        let mut file = Transcript::default();
        assert!(file.record(row("old", "demo", "2026-12-27T03:59:59Z", 1).as_bytes(), 2));
        assert!(file.record(row("new", "demo", TIME, 2).as_bytes(), 2));
        let view = |now, midnight, reset| {
            aggregate(
                [("s", &file)].into_iter(),
                Some("s"),
                now,
                Some(midnight),
                Some(reset),
            )
        };
        let reset = at + FIVE_HOURS;
        let initial = view(at, at, reset);
        assert_eq!(initial.today.unwrap().tokens(), 22);
        assert_eq!(initial.five_hour, initial.today);
        assert_eq!(view(at, at - 3600, reset).today.unwrap().tokens(), 43);
        let resumed = view(reset, at + 3600, reset);
        assert_eq!(resumed.today, Some(Totals::default()));
        assert_eq!(resumed.five_hour, None);
        assert_eq!(resumed.session, initial.session);
        assert_eq!(resumed.week, initial.session);
        let later = view(at + 8 * 24 * 3600, at, reset);
        assert_eq!(later.week, Some(Totals::default()));
        assert_eq!(view(at, at, reset + 1).five_hour, None);
    }

    #[test]
    fn split_cache_writes_and_partial_estimate_are_not_double_counted() {
        let now = unix_seconds(TIME).unwrap();
        let mut file = Transcript::default();
        let priced = br#"{"type":"assistant","timestamp":"2026-12-27T04:00:00Z","message":{"id":"a","model":"claude-sonnet-4-6","usage":{"input_tokens":10000,"output_tokens":10000,"cache_read_input_tokens":100000,"cache_creation_input_tokens":30000,"cache_creation":{"ephemeral_5m_input_tokens":20000,"ephemeral_1h_input_tokens":10000}}}}"#;
        assert!(file.record(priced, 2));
        let view = |log: &Transcript| {
            aggregate([("s", log)].into_iter(), None, now, Some(now), None)
                .today
                .unwrap()
        };
        let known = view(&file);
        assert_eq!(known.tokens(), 150_000);
        assert_eq!(known.cache_write, 30_000);
        assert_eq!(known.cost_label(), "≈$0.35");
        assert!(file.record(row("b", "future-model", TIME, 1).as_bytes(), 2));
        assert_eq!(view(&file).tokens(), 150_021);
        assert_eq!(view(&file).cost_label(), "≈$0.35+");
    }

    #[test]
    fn compact_counts_promote_at_display_boundaries() {
        for (number, label) in [
            (950, "950"),
            (999, "999"),
            (1_000, "1k"),
            (12_300, "12.3k"),
            (999_500, "1M"),
            (4_000_000, "4M"),
            (405_000_000, "405M"),
            (999_499_999, "999M"),
            (999_500_000, "1.0B"),
            (1_050_000_000, "1.1B"),
        ] {
            assert_eq!(compact_number(number), label);
        }
    }
}
