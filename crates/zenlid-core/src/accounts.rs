//! Limits that agents besides Claude Code report through commands of their own.
//!
//! Only percentages and reset times are kept, never a name, an address or an account ID.

use crate::{LimitWindow, Reading, agents::Host, limits::unix_seconds};
use serde_json::Value;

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
                let window = if name.contains("week") {
                    Some(LimitWindow::Weekly)
                } else if name.contains("hour") || name.starts_with('5') {
                    Some(LimitWindow::FiveHour)
                } else {
                    None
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

/// The answer to `omp usage --json`. The first account of each provider is the one in use.
#[must_use]
pub fn omp(answer: &Value) -> Vec<Account> {
    let mut accounts: Vec<Account> = Vec::new();
    for report in answer["reports"].as_array().into_iter().flatten() {
        let provider = report["provider"].as_str().unwrap_or_default();
        if !valid_provider(provider) || accounts.iter().any(|a| a.provider == provider) {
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
        let label = match provider {
            "anthropic" => "Claude",
            "openai-codex" => "Codex",
            "google-antigravity" => "Antigravity",
            other => other,
        };
        accounts.extend(one(Host::Omp, provider, label, at, readings));
    }
    accounts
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
    fn antigravity_reports_what_is_left_for_each_family() {
        let bucket = |window, left| json!({"window": window, "remaining_fraction": left, "reset_time": "2027-01-05T07:04:17Z"});
        let found = antigravity(&json!({"command": {"data": {"groups": [
            {"name": "Gemini Models", "buckets": [bucket("weekly", 0.75), bucket("five_hour", 1.0)]},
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
    fn omp_keeps_shared_limits_of_the_first_account_per_provider() {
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
        assert_eq!(found.len(), 2);
        assert_eq!(percents(&found[0]), [(false, 50.0, Some(1_800_000_000))]);
        assert_eq!(
            (found[1].label.as_str(), found[1].at),
            ("Codex", Some(1_799_999_000))
        );
        assert!(!format!("{found:?}").contains("example.com"));
    }
}
