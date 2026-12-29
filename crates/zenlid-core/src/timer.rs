//! A countdown, alone or as part of focus sessions. It stores when it ends, so sleep and
//! restarts cannot skew it.

use crate::pomodoro::{Plan, Pomodoro};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Lengths offered as buttons, in minutes.
pub const PRESETS: [u32; 4] = [1, 5, 10, 30];
pub const FOCUS_PRESETS: [u32; 4] = [15, 25, 45, 60];
const MAX_MINUTES: u32 = 180;
/// A phase that ended longer ago, in milliseconds, went by while nobody was looking.
const ON_TIME: i64 = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Focus,
    Countdown,
    Stopwatch,
}

/// What has just ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alarm {
    /// A countdown and its length in minutes.
    Countdown(u32),
    /// A focus session, followed by a break of this many minutes.
    Focus { rest: u32, long: bool },
    /// A break, followed by this focus session.
    Break { round: u32, rounds: u32 },
}

/// The Timer page. Only one of its modes runs at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    mode: Mode,
    countdown: Countdown,
    pomodoro: Pomodoro,
    /// Earlier versions had none.
    #[serde(default)]
    stopwatch: Stopwatch,
}

impl Timer {
    /// Reads a saved timer and rejects values that this type never writes.
    /// Earlier versions stored a countdown alone.
    #[must_use]
    pub fn from_json(bytes: &[u8]) -> Option<Self> {
        if let Ok(saved) = serde_json::from_slice::<Self>(bytes) {
            return (saved.countdown.valid() && saved.pomodoro.valid() && saved.stopwatch.valid())
                .then_some(saved);
        }
        Some(Self {
            mode: Mode::Countdown,
            countdown: Countdown::from_json(bytes)?,
            ..Self::default()
        })
    }

    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    #[must_use]
    pub fn pomodoro(&self) -> &Pomodoro {
        &self.pomodoro
    }

    /// The countdown of the current mode. The stopwatch leaves the plain one at rest.
    #[must_use]
    pub fn clock(&self) -> &Countdown {
        match self.mode {
            Mode::Focus => self.pomodoro.clock(),
            Mode::Countdown | Mode::Stopwatch => &self.countdown,
        }
    }

    /// Whether the current mode was started, even if it is paused.
    #[must_use]
    pub fn active(&self) -> bool {
        match self.mode {
            Mode::Stopwatch => self.stopwatch != Stopwatch::default(),
            _ => self.clock().active(),
        }
    }

    #[must_use]
    pub fn running(&self) -> bool {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.since.is_some(),
            _ => self.clock().running(),
        }
    }

    #[must_use]
    pub fn label(&self, now: i64) -> String {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.label(now),
            _ => self.clock().label(now),
        }
    }

    /// The share that is left, or of the current minute for a stopwatch.
    #[must_use]
    pub fn fraction(&self, now: i64) -> f32 {
        match self.mode {
            Mode::Stopwatch => (self.stopwatch.elapsed(now) / 1000 % 60) as f32 / 60.0,
            _ => self.clock().fraction(now),
        }
    }

    /// How long the current label stays correct.
    #[must_use]
    pub fn next_change(&self, now: i64) -> Option<Duration> {
        match self.mode {
            Mode::Stopwatch => self.stopwatch.next_change(now),
            _ => self.clock().next_change(now),
        }
    }

    fn clock_mut(&mut self) -> &mut Countdown {
        match self.mode {
            Mode::Focus => self.pomodoro.clock_mut(),
            Mode::Countdown | Mode::Stopwatch => &mut self.countdown,
        }
    }

    pub fn apply(&mut self, plan: Plan) {
        self.pomodoro.apply(plan);
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if !self.active() {
            self.mode = mode;
        }
    }

    /// Changes the length of the plain countdown. Focus lengths come from the settings.
    pub fn set_minutes(&mut self, minutes: u32) {
        if self.mode == Mode::Countdown {
            self.countdown.set_minutes(minutes);
        }
    }

    /// Starts, pauses or resumes.
    pub fn toggle(&mut self, now: i64) {
        if self.mode == Mode::Stopwatch {
            self.stopwatch.toggle(now);
        } else {
            self.clock_mut().toggle(now);
        }
    }

    /// Repeats the current length. Another reset starts the round over.
    pub fn reset(&mut self) {
        if self.mode == Mode::Stopwatch {
            self.stopwatch = Stopwatch::default();
        } else if self.mode == Mode::Focus && !self.clock().active() {
            self.pomodoro.restart();
        } else {
            self.clock_mut().reset();
        }
    }

    /// Leaves the current phase without counting it.
    pub fn skip(&mut self, now: i64) {
        if self.mode == Mode::Focus {
            self.pomodoro.advance();
            if self.pomodoro.plan().auto_next {
                self.toggle(now);
            }
        }
    }

    /// Returns what ended, once. `day` numbers the day of a moment in milliseconds.
    pub fn finish(&mut self, now: i64, day: impl FnOnce(i64) -> u32) -> Option<Alarm> {
        self.finish_with_auto_next(now, day, true)
    }

    /// Finishes an overdue phase after sleep without automatically starting the next one.
    pub fn finish_after_sleep(&mut self, now: i64, day: impl FnOnce(i64) -> u32) -> Option<Alarm> {
        self.finish_with_auto_next(now, day, false)
    }

    fn finish_with_auto_next(
        &mut self,
        now: i64,
        day: impl FnOnce(i64) -> u32,
        allow_auto_next: bool,
    ) -> Option<Alarm> {
        let ended = self.clock().ends_at()?;
        if !self.clock_mut().finish(now) {
            return None;
        }
        if self.mode == Mode::Countdown {
            return Some(Alarm::Countdown(self.countdown.minutes));
        }
        let alarm = self.pomodoro.complete(day(ended));
        if allow_auto_next && self.pomodoro.plan().auto_next && now.saturating_sub(ended) < ON_TIME
        {
            self.toggle(now);
        }
        Some(alarm)
    }
}

/// Counts up. Like the countdown, it stores moments, so sleep and restarts cannot skew it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stopwatch {
    /// Milliseconds before the last pause.
    before: i64,
    /// Unix milliseconds of the last start, while it runs.
    since: Option<i64>,
}

impl Stopwatch {
    fn valid(&self) -> bool {
        self.before >= 0 && self.since.is_none_or(|at| at > 0)
    }

    fn elapsed(&self, now: i64) -> i64 {
        // A system clock that was set back must not take time away.
        let run = self.since.map_or(0, |at| now.saturating_sub(at).max(0));
        self.before.saturating_add(run)
    }

    fn label(&self, now: i64) -> String {
        let seconds = self.elapsed(now) / 1000;
        let (minutes, rest) = (seconds / 60, seconds % 60);
        match minutes / 60 {
            0 => format!("{minutes}:{rest:02}"),
            hours => format!("{hours}:{:02}:{rest:02}", minutes % 60),
        }
    }

    fn next_change(&self, now: i64) -> Option<Duration> {
        self.since?;
        Some(Duration::from_millis(
            (1000 - self.elapsed(now) % 1000) as u64,
        ))
    }

    fn toggle(&mut self, now: i64) {
        if self.since.is_some() {
            // One millisecond sets a stopwatch that was paused at once apart from a fresh one.
            self.before = self.elapsed(now).max(1);
            self.since = None;
        } else {
            self.since = Some(now);
        }
    }
}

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
        Self::ready(5)
    }
}

impl Countdown {
    pub(crate) fn ready(minutes: u32) -> Self {
        Self {
            minutes,
            phase: Phase::Ready,
        }
    }

    fn from_json(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok().filter(Self::valid)
    }

    pub(crate) fn valid(&self) -> bool {
        (1..=MAX_MINUTES).contains(&self.minutes)
            && match self.phase {
                Phase::Ready => true,
                Phase::Running { ends_at } => ends_at > 0,
                Phase::Paused { left } => (1..=self.total()).contains(&left),
            }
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
    fn a_stopwatch_counts_only_while_it_runs_and_survives_a_restart() {
        let mut t = Timer::default();
        t.set_mode(Mode::Stopwatch);
        assert!(!t.active() && t.label(NOW) == "0:00");
        t.toggle(NOW);
        assert_eq!(t.label(NOW + 65_999), "1:05");
        assert_eq!(t.next_change(NOW + 65_999), Some(Duration::from_millis(1)));
        assert!(t.finish(NOW + 65_999, |_| 1).is_none());
        t.set_mode(Mode::Focus);
        assert!(t.mode() == Mode::Stopwatch, "it is still running");
        // Restart of the PC while it runs, then a pause and a later resume.
        let mut t = Timer::from_json(&serde_json::to_vec(&t).unwrap()).unwrap();
        t.toggle(NOW + 3_600_000);
        assert_eq!(t.label(NOW + 9_000_000), "1:00:00");
        assert!(t.active() && !t.running() && t.next_change(NOW).is_none());
        t.toggle(NOW + 9_000_000);
        assert_eq!(t.label(NOW + 9_001_000), "1:00:01");
        // The system clock was set back.
        assert_eq!(t.label(NOW), "1:00:00");
        t.reset();
        assert!(!t.active() && t.label(NOW) == "0:00");
        // A file from before the stopwatch still opens.
        let mut old = serde_json::to_value(t).unwrap();
        old.as_object_mut().unwrap().remove("stopwatch");
        assert_eq!(Timer::from_json(old.to_string().as_bytes()), Some(t));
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
