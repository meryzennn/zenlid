//! Limits and token counts of the agents besides Claude Code.
//!
//! Only percentages, counts and times are kept, never a name, an address, an account ID or
//! anything that was said.

use crate::{LimitWindow, Meter, Reading, agents::Host, limits::unix_seconds};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    ops::RangeInclusive,
};

/// One set of limits. An agent can have several, such as one per model family.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub host: Host,
    /// The provider that sessions of Oh My Pi name, or empty.
    pub provider: String,
    /// What sets it apart from the other limits of this agent, or empty.
    pub label: String,
    /// When the agent asked its provider, if it says so.
    pub at: Option<i64>,
    pub readings: Vec<Reading>,
}

/// Tokens that one agent used. A missing number is unknown, not zero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    pub today: Option<u64>,
    /// The last seven local days including today.
    pub week: Option<u64>,
    /// The total of each recent session, by the ID that the agent gives it.
    pub sessions: Vec<(String, u64)>,
}

fn window(minutes: f64) -> Option<LimitWindow> {
    match minutes as i64 {
        300 => Some(LimitWindow::FiveHour),
        10_080 => Some(LimitWindow::Weekly),
        _ => None,
    }
}

fn push(readings: &mut Vec<Reading>, window: Option<LimitWindow>, used: f64, reset: Option<i64>) {
    if let Some(window) = window
        && used.is_finite()
        && !readings.iter().any(|old| old.window == window)
    {
        readings.push(Reading {
            window,
            used_percent: used.clamp(0.0, 100.0),
            resets_at: reset.filter(|at| *at > 0),
        });
    }
}

/// The answer to `account/rateLimits/read` of the Codex app server.
#[must_use]
pub fn codex(result: &Value) -> Vec<Account> {
    let mut readings = Vec::new();
    for slot in ["primary", "secondary"] {
        let limit = &result["rateLimits"][slot];
        if let (Some(used), Some(minutes)) = (
            limit["usedPercent"].as_f64(),
            limit["windowDurationMins"].as_f64(),
        ) {
            let reset = limit["resetsAt"].as_i64();
            push(&mut readings, window(minutes), used, reset);
        }
    }
    one(Host::Codex, "", "", None, readings)
        .into_iter()
        .collect()
}

/// The answer to `account/usage/read` of the Codex app server. `days` are the first and the last
/// date to count, as numbers such as 20261229, and the last one is today.
///
/// Codex counts these tokens itself for the whole account and names no sessions. It does not say
/// in which time zone its days start.
#[must_use]
pub fn codex_tokens(result: &Value, days: &RangeInclusive<u32>) -> Option<Tokens> {
    let mut today = None;
    let mut week = 0_u64;
    for bucket in result["dailyUsageBuckets"].as_array()? {
        // An entry that cannot be placed would leave a hole in the sums.
        let date = date(bucket["startDate"].as_str()?)?;
        let tokens = bucket["tokens"].as_u64()?;
        if days.contains(&date) {
            week = week.checked_add(tokens)?;
        }
        if date == *days.end() {
            today = Some(tokens);
        }
    }
    Some(Tokens {
        // Codex leaves out days without tokens, but also a day that it has not counted yet.
        today,
        week: Some(week),
        sessions: Vec::new(),
    })
}

/// `2026-12-29` as 20261229.
fn date(text: &str) -> Option<u32> {
    unix_seconds(&format!("{text}T00:00:00Z"))?;
    text.replace('-', "").parse().ok()
}

/// One value of a protobuf message. Fixed-width ones hold nothing that Zenlid needs.
enum Wire<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Fixed,
}

fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

/// The fields of one message with their numbers. Nested messages stay bytes until asked for.
fn message(mut bytes: &[u8]) -> Option<Vec<(u64, Wire<'_>)>> {
    let mut fields = Vec::new();
    while !bytes.is_empty() {
        let key = varint(&mut bytes)?;
        let length = match key & 7 {
            0 => {
                fields.push((key >> 3, Wire::Varint(varint(&mut bytes)?)));
                continue;
            }
            1 => 8,
            2 => usize::try_from(varint(&mut bytes)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (value, rest) = bytes.split_at_checked(length)?;
        bytes = rest;
        let value = if key & 7 == 2 {
            Wire::Bytes(value)
        } else {
            Wire::Fixed
        };
        fields.push((key >> 3, value));
    }
    Some(fields)
}

fn bytes<'a>(fields: &[(u64, Wire<'a>)], number: u64) -> Option<&'a [u8]> {
    fields.iter().find_map(|field| match field {
        (n, Wire::Bytes(value)) if *n == number => Some(*value),
        _ => None,
    })
}

/// Protobuf leaves out a zero, so a missing count is one. Another type is not understood.
fn count(fields: &[(u64, Wire<'_>)], number: u64) -> Option<u64> {
    match fields.iter().find(|(n, _)| *n == number) {
        None => Some(0),
        Some((_, Wire::Varint(value))) => Some(*value),
        Some(_) => None,
    }
}

/// The responses in one conversation of the Antigravity CLI: when, and how many tokens.
#[derive(Default)]
pub struct Conversation {
    responses: HashMap<Box<[u8]>, (i64, u64)>,
}

impl Conversation {
    /// Takes the `metadata` of one step. Returns false if it cannot be understood.
    #[must_use]
    pub fn record(&mut self, metadata: &[u8]) -> bool {
        self.add(metadata).is_some()
    }

    /// The number of different responses.
    #[must_use]
    pub fn responses(&self) -> usize {
        self.responses.len()
    }

    /// Step: 1 = when it was created (1 = seconds), 9 = usage. Usage: 2 = input without cache,
    /// 3 = output, 4 = cache writes, 5 = cache reads, 11, 12 and 7 = IDs of the response.
    ///
    /// The sum is what `Totals::tokens` counts for Claude Code. Reasoning (9) and the visible
    /// answer (10) are left out because the output already holds both.
    fn add(&mut self, metadata: &[u8]) -> Option<()> {
        let step = message(metadata)?;
        let Some(usage) = bytes(&step, 9) else {
            // Most steps, such as a tool, use no model.
            return Some(());
        };
        let usage = message(usage)?;
        let mut tokens = 0;
        for field in [2, 3, 4, 5] {
            tokens += u64::from(u32::try_from(count(&usage, field)?).ok()?);
        }
        let id = [11, 12, 7]
            .iter()
            .find_map(|field| bytes(&usage, *field).filter(|id| !id.is_empty()))?;
        let created = message(bytes(&step, 1)?)?;
        let at = i64::try_from(count(&created, 1)?)
            .ok()
            .filter(|at| *at > 0)?;
        self.responses.insert(id.into(), (at, tokens));
        Some(())
    }
}

/// Adds up conversations by their ID. `today` and `week` are the Unix seconds at which those
/// start. A forked conversation repeats old responses: they are part of its own total, but count
/// once for the days.
#[must_use]
pub fn antigravity_tokens<'a>(
    conversations: impl Iterator<Item = (&'a str, &'a Conversation)>,
    now: i64,
    today: i64,
    week: i64,
) -> Tokens {
    let mut seen = HashSet::new();
    let mut sums = (0, 0);
    let mut sessions = Vec::new();
    for (session, conversation) in conversations {
        let mut total = 0;
        for (id, &(at, tokens)) in &conversation.responses {
            total += tokens;
            if (week..=now).contains(&at) && seen.insert(id) {
                sums.1 += tokens;
                if at >= today {
                    sums.0 += tokens;
                }
            }
        }
        sessions.push((session.to_owned(), total));
    }
    Tokens {
        today: Some(sums.0),
        week: Some(sums.1),
        sessions,
    }
}

/// The answer to `agy usage --json`.
#[must_use]
pub fn antigravity(answer: &Value) -> Vec<Account> {
    let groups = answer["command"]["data"]["groups"].as_array();
    groups
        .into_iter()
        .flatten()
        .filter_map(|group| {
            let mut readings = Vec::new();
            for bucket in group["buckets"].as_array()? {
                let name = bucket["window"].as_str().unwrap_or_default();
                let window = match name {
                    "weekly" => Some(LimitWindow::Weekly),
                    "five_hour" => Some(LimitWindow::FiveHour),
                    _ => None,
                };
                if let Some(left) = bucket["remaining_fraction"].as_f64() {
                    let reset = bucket["reset_time"].as_str().and_then(unix_seconds);
                    push(&mut readings, window, 100.0 - left * 100.0, reset);
                }
            }
            let label = if group["name"].as_str()?.starts_with("Gemini") {
                "Gemini"
            } else {
                "Claude and GPT"
            };
            one(Host::Antigravity, "", label, None, readings)
        })
        .collect()
}

/// Every valid account report from `omp usage --json`.
#[must_use]
pub fn omp(answer: &Value) -> Vec<Account> {
    let mut accounts = Vec::new();
    let mut report_numbers = HashMap::<String, usize>::new();
    for report in answer["reports"].as_array().into_iter().flatten() {
        let provider = report["provider"].as_str().unwrap_or_default();
        if !valid_provider(provider) {
            continue;
        }
        let mut readings = Vec::new();
        for limit in report["limits"].as_array().into_iter().flatten() {
            // A limit of a single model does not stop the others.
            if !limit["scope"]["tier"].is_null() {
                continue;
            }
            if let (Some(used), Some(length)) = (
                limit["amount"]["usedFraction"].as_f64(),
                limit["window"]["durationMs"].as_f64(),
            ) {
                let reset = limit["window"]["resetsAt"].as_i64().map(|ms| ms / 1000);
                push(
                    &mut readings,
                    window(length / 60_000.0),
                    used * 100.0,
                    reset,
                );
            }
        }
        let at = report["fetchedAt"].as_i64().map(|ms| ms / 1000);
        let Some(mut account) = one(Host::Omp, provider, "", at, readings) else {
            continue;
        };
        let number = report_numbers.entry(provider.to_owned()).or_default();
        *number += 1;
        account.label = format!("OMP account {number}");
        accounts.push(account);
    }
    accounts
}

/// The agent that belongs to a provider which Oh My Pi signs in to.
#[must_use]
pub fn provider_host(provider: &str) -> Option<Host> {
    match provider {
        "anthropic" => Some(Host::Claude),
        "openai-codex" => Some(Host::Codex),
        "google-antigravity" => Some(Host::Antigravity),
        _ => None,
    }
}

/// Whether two sources describe one account. Its weekly limit starts with the first use, so
/// another account hardly ever resets within the same minutes.
#[must_use]
pub fn same_account(a: &[Meter], b: &[Meter]) -> bool {
    let week = |meters: &[Meter]| {
        let meter = meters.iter().find(|m| m.window == LimitWindow::Weekly)?;
        Some((meter.resets_at?, meter.used_percent))
    };
    week(a)
        .zip(week(b))
        .is_some_and(|((at, used), (other_at, other_used))| {
            // The two readings can be some minutes apart.
            at.abs_diff(other_at) <= 300 && (used - other_used).abs() <= 5.0
        })
}

fn one(
    host: Host,
    provider: &str,
    label: &str,
    at: Option<i64>,
    mut readings: Vec<Reading>,
) -> Option<Account> {
    readings.sort_by_key(|r| r.window == LimitWindow::Weekly);
    (!readings.is_empty()).then(|| Account {
        host,
        provider: provider.into(),
        label: label.into(),
        at,
        readings,
    })
}

/// Short identifiers such as `openai-codex`.
pub(crate) fn valid_provider(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn percents(account: &Account) -> Vec<(bool, f64, Option<i64>)> {
        account
            .readings
            .iter()
            .map(|r| {
                let week = r.window == LimitWindow::Weekly;
                (week, r.used_percent.round(), r.resets_at)
            })
            .collect()
    }

    #[test]
    fn codex_limits_follow_their_length_and_not_their_place() {
        let slot = |used, minutes| json!({"usedPercent": used, "windowDurationMins": minutes, "resetsAt": 1_800_000_000});
        let found = codex(&json!({"rateLimits": {
            "primary": slot(17, 10_080), "secondary": slot(100, 300)
        }}));
        let reset = Some(1_800_000_000);
        assert_eq!(
            percents(&found[0]),
            [(false, 100.0, reset), (true, 17.0, reset)]
        );
        // Some plans have a single limit, or one of an unknown length.
        assert!(
            codex(&json!({"rateLimits": {"primary": slot(5, 60), "secondary": null}})).is_empty()
        );
        assert!(codex(&json!({"error": "signed out"})).is_empty());
    }

    #[test]
    fn codex_tokens_need_every_date_but_not_every_day() {
        let days = 20_261_225..=20_261_231;
        let read = |buckets: Value| codex_tokens(&json!({"dailyUsageBuckets": buckets}), &days);
        let day = |date: &str, tokens: i64| json!({"startDate": date, "tokens": tokens});
        let sums = |buckets| read(buckets).map(|t| (t.today, t.week));

        // The day before the week and the one after today stay out.
        let all = json!([
            day("2026-12-24", 1000),
            day("2026-12-25", 200),
            day("2026-12-31", 30),
            day("2027-01-01", 4)
        ]);
        assert_eq!(sums(all), Some((Some(30), Some(230))));
        assert_eq!(
            sums(json!([day("2026-12-30", 7)])),
            Some((None, Some(7))),
            "today is not counted yet"
        );
        assert_eq!(sums(json!([])), Some((None, Some(0))));

        assert_eq!(read(Value::Null), None);
        assert_eq!(codex_tokens(&Value::Null, &days), None);
        for text in [
            "today",
            "2026-12-32",
            "2026-12-31T00:00:00Z",
            "31.12.2026",
            "",
        ] {
            assert_eq!(read(json!([day("2026-12-31", 5), day(text, 1)])), None);
        }
        assert_eq!(read(json!([day("2026-12-31", -1)])), None);
    }

    fn put(message: &mut Vec<u8>, mut value: u64) {
        while value >= 0x80 {
            message.push(value as u8 | 0x80);
            value >>= 7;
        }
        message.push(value as u8);
    }

    fn numbers(fields: &[(u64, u64)]) -> Vec<u8> {
        let mut message = Vec::new();
        for (number, value) in fields {
            put(&mut message, number << 3);
            put(&mut message, *value);
        }
        message
    }

    fn nested(message: &mut Vec<u8>, number: u64, value: &[u8]) {
        put(message, number << 3 | 2);
        put(message, value.len() as u64);
        message.extend_from_slice(value);
    }

    fn step(at: u64, id: &str, usage: &[(u64, u64)]) -> Vec<u8> {
        let mut spent = numbers(usage);
        nested(&mut spent, 11, id.as_bytes());
        let mut step = Vec::new();
        nested(&mut step, 1, &numbers(&[(1, at), (2, 999)]));
        nested(&mut step, 9, &spent);
        step
    }

    #[test]
    fn antigravity_counts_each_response_once() {
        // Input, output with 30 of reasoning and 20 visible, cache writes and cache reads.
        let usage = [
            (1, 7),
            (2, 1000),
            (3, 50),
            (4, 4),
            (5, 200_000),
            (9, 30),
            (10, 20),
        ];
        let (week, today, now) = (1000, 7000, 8000);
        let mut first = Conversation::default();
        assert!(first.record(&step(7000, "new", &usage)));
        assert!(first.record(&step(7000, "new", &usage)));
        assert!(first.record(&step(6999, "yesterday", &[(2, 5)])));
        assert!(first.record(&step(999, "old", &[(2, 300)])));
        assert!(first.record(&numbers(&[(3, 1)])), "a step without a model");
        assert_eq!(first.responses(), 3);
        let mut fork = Conversation::default();
        assert!(fork.record(&step(7000, "new", &usage)));
        assert!(fork.record(&step(9000, "later", &[(3, 1)])));

        let files = [("a", &first), ("b", &fork)];
        let found = antigravity_tokens(files.into_iter(), now, today, week);
        assert_eq!((found.today, found.week), (Some(201_054), Some(201_059)));
        assert_eq!(
            found.sessions,
            [("a".into(), 201_359), ("b".into(), 201_055)]
        );
    }

    #[test]
    fn antigravity_refuses_steps_that_it_cannot_understand() {
        let good = step(7000, "id", &[(2, 5)]);
        let mut refused = vec![
            step(7000, "", &[(2, 5)]),
            step(0, "id", &[(2, 5)]),
            step(7000, "id", &[(2, u64::MAX)]),
            vec![0x0b],
            vec![0xff; 11],
        ];
        refused.extend([1, 9].map(|cut| good[..good.len() - cut].to_vec()));
        let mut text = Vec::new();
        nested(&mut text, 2, b"count");
        let mut other_type = Vec::new();
        nested(&mut other_type, 9, &text);
        refused.push(other_type);
        for metadata in refused {
            let mut conversation = Conversation::default();
            assert!(!conversation.record(&metadata), "{metadata:x?}");
            assert_eq!(conversation.responses(), 0);
        }
    }

    #[test]
    fn antigravity_reports_what_is_left_for_each_family() {
        let bucket = |window, left| json!({"window": window, "remaining_fraction": left, "reset_time": "2027-01-05T07:04:17Z"});
        let found = antigravity(&json!({"command": {"data": {"groups": [
            {"name": "Gemini Models", "buckets": [bucket("weekly", 0.75), bucket("five_hour", 1.0), bucket("one_hour", 0.5)]},
            {"name": "Claude and GPT models", "buckets": [bucket("weekly", 0.0)]},
            {"name": "Later", "buckets": []}
        ]}}}));
        assert_eq!(found.len(), 2);
        let reset = Some(1_799_132_657);
        assert_eq!(
            percents(&found[0]),
            [(false, 0.0, reset), (true, 25.0, reset)]
        );
        assert_eq!(
            (found[0].label.as_str(), found[1].label.as_str()),
            ("Gemini", "Claude and GPT")
        );
        assert_eq!(percents(&found[1]), [(true, 100.0, reset)]);
    }

    #[test]
    fn omp_keeps_every_account_report_per_provider() {
        let limit = |ms: i64, used: f64, scope: Value| {
            json!({
                "scope": scope, "window": {"durationMs": ms, "resetsAt": 1_800_000_000_000_i64},
                "amount": {"usedFraction": used}
            })
        };
        let report = |provider: &str, used| {
            json!({
                "provider": provider, "fetchedAt": 1_799_999_000_000_i64,
                "metadata": {"email": "someone@example.com"},
                "limits": [limit(18_000_000, used, json!({"shared": true})),
                           limit(604_800_000, 0.99, json!({"tier": "fable"}))]
            })
        };
        let found = omp(&json!({"reports": [
            report("anthropic", 0.5), report("anthropic", 0.1), report("openai-codex", 1.0), report("Bad Name", 0.2)
        ]}));
        assert_eq!(found.len(), 3);
        assert_eq!(percents(&found[0]), [(false, 50.0, Some(1_800_000_000))]);
        assert_eq!(percents(&found[1]), [(false, 10.0, Some(1_800_000_000))]);
        assert_eq!(
            (found[0].label.as_str(), found[1].label.as_str()),
            ("OMP account 1", "OMP account 2")
        );
        assert_eq!(
            (found[2].label.as_str(), found[2].at),
            ("OMP account 1", Some(1_799_999_000))
        );
        assert!(!format!("{found:?}").contains("example.com"));
    }
}
