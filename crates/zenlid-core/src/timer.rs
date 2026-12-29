//! A single countdown. It stores when it ends, so sleep and restarts cannot skew it.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Lengths offered as buttons, in minutes.
pub const PRESETS: [u32; 4] = [1, 5, 10, 30];
const MAX_MINUTES: u32 = 180;

/// Times are Unix milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Ready,
    Running { ends_at: i64 },
    Paused { left: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Countdown {
    minutes: u32,
    phase: Phase,
}

impl Default for Countdown {
    fn default() -> Self {
        Self {
            minutes: 5,
            phase: Phase::Ready,
        }
    }
}

impl Countdown {
    /// Reads a saved countdown and rejects values that this type never writes.
    #[must_use]
    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        let saved: Self = serde_json::from_slice(bytes).ok()?;
        let valid = (1..=MAX_MINUTES).contains(&saved.minutes)
            && match saved.phase {
                Phase::Ready => true,
                Phase::Running { ends_at } => ends_at > 0,
                Phase::Paused { left } => (1..=saved.total()).contains(&left),
            };
        valid.then_some(saved)
    }

    #[must_use]
    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    fn total(&self) -> i64 {
        i64::from(self.minutes) * 60_000
    }

    /// Whether a countdown was started, even if it is paused.
    #[must_use]
    pub fn active(&self) -> bool {
        self.phase != Phase::Ready
    }

    #[must_use]
    pub fn ends_at(&self) -> Option<i64> {
        match self.phase {
            Phase::Running { ends_at } => Some(ends_at),
            _ => None,
        }
    }

    #[must_use]
    pub fn running(&self) -> bool {
        self.ends_at().is_some()
    }

    fn left(&self, now: i64) -> i64 {
        match self.phase {
            Phase::Ready => self.total(),
            Phase::Running { ends_at } => ends_at.saturating_sub(now).clamp(0, self.total()),
            Phase::Paused { left } => left,
        }
    }

    /// Remaining share, from 1 down to 0.
    #[must_use]
    pub fn fraction(&self, now: i64) -> f32 {
        self.left(now) as f32 / self.total() as f32
    }

    /// Remaining time rounded up, so zero only shows once it is over.
    #[must_use]
    pub fn label(&self, now: i64) -> String {
        let seconds = (self.left(now) + 999) / 1000;
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }

    /// How long the current label stays correct.
    #[must_use]
    pub fn next_change(&self, now: i64) -> Option<Duration> {
        let left = self.running().then(|| self.left(now))?;
        Some(Duration::from_millis(
            ((left - 1).rem_euclid(1000) + 1) as u64,
        ))
    }

    /// Changes the length of a countdown that has not started.
    pub fn set_minutes(&mut self, minutes: u32) {
        if !self.active() {
            self.minutes = minutes.clamp(1, MAX_MINUTES);
        }
    }

    /// Starts, pauses or resumes.
    pub fn toggle(&mut self, now: i64) {
        let left = self.left(now);
        self.phase = if self.running() {
            Phase::Paused { left: left.max(1) }
        } else {
            Phase::Running {
                ends_at: now.saturating_add(left),
            }
        };
    }

    pub fn reset(&mut self) {
        self.phase = Phase::Ready;
    }

    /// Returns true once, when a running countdown is over.
    pub fn finish(&mut self, now: i64) -> bool {
        let Some(ends_at) = self.ends_at() else {
            return false;
        };
        if now >= ends_at {
            self.reset();
            return true;
        }
        // The system clock was set back. Never wait longer than the chosen length.
        if ends_at.saturating_sub(now) > self.total() {
            self.phase = Phase::Running {
                ends_at: now.saturating_add(self.total()),
            };
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn started(minutes: u32) -> Countdown {
        let mut t = Countdown::default();
        t.set_minutes(minutes);
        t.toggle(NOW);
        t
    }

    #[test]
    fn labels_round_up_and_change_exactly_on_time() {
        let t = started(1);
        for (elapsed, label, next) in [
            (0, "1:00", 1000),
            (1, "1:00", 999),
            (1000, "0:59", 1000),
            (59_999, "0:01", 1),
        ] {
            assert_eq!(t.label(NOW + elapsed), label);
            assert_eq!(
                t.next_change(NOW + elapsed),
                Some(Duration::from_millis(next)),
                "{elapsed}"
            );
        }
        assert_eq!(started(180).label(NOW), "180:00");
    }

    #[test]
    fn pausing_keeps_the_rest_and_ignores_time_away() {
        let mut t = started(5);
        t.toggle(NOW + 60_000);
        assert!(t.active() && !t.running());
        assert_eq!(t.next_change(NOW), None);
        let later = NOW + 3_600_000;
        assert!(!t.finish(later));
        assert_eq!(t.label(later), "4:00");
        t.set_minutes(30);
        assert_eq!(t.minutes(), 5);
        t.toggle(later);
        assert_eq!(t.ends_at(), Some(later + 240_000));
    }

    #[test]
    fn finishes_once_even_after_sleep_or_a_restart() {
        let mut t = started(1);
        assert!(!t.finish(NOW + 59_999));
        let saved = serde_json::to_vec(&t).unwrap();
        let mut restored = Countdown::from_json(&saved).unwrap();
        assert_eq!(restored, t);
        assert!(restored.finish(NOW + 9_000_000));
        assert!(!restored.finish(NOW + 9_000_000));
        assert_eq!((restored.minutes(), restored.active()), (1, false));
    }

    #[test]
    fn a_clock_set_back_does_not_extend_the_wait() {
        let mut t = started(5);
        let earlier = NOW - 7_200_000;
        assert!(!t.finish(earlier));
        assert_eq!(t.ends_at(), Some(earlier + 300_000));
    }

    #[test]
    fn damaged_state_is_rejected() {
        for json in [
            "",
            "{}",
            r#"{"minutes":0,"phase":"ready"}"#,
            r#"{"minutes":999,"phase":"ready"}"#,
            r#"{"minutes":1,"phase":{"paused":{"left":60001}}}"#,
            r#"{"minutes":1,"phase":{"paused":{"left":0}}}"#,
            r#"{"minutes":1,"phase":{"running":{"ends_at":-1}}}"#,
        ] {
            assert!(Countdown::from_json(json.as_bytes()).is_none(), "{json}");
        }
    }
}
