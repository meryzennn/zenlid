//! Focus sessions with breaks in between. A long break closes each round.

use crate::timer::{Alarm, Countdown};
use serde::{Deserialize, Serialize};

/// Lengths in minutes, from the user's settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub focus: u32,
    pub short_break: u32,
    pub long_break: u32,
    /// Focus sessions before the long break.
    pub rounds: u32,
    pub auto_next: bool,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            focus: 25,
            short_break: 5,
            long_break: 15,
            rounds: 4,
            auto_next: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Focus,
    ShortBreak,
    LongBreak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pomodoro {
    /// The settings stay the only source of this.
    #[serde(skip)]
    plan: Plan,
    phase: Phase,
    /// The current focus session, from 1. A break belongs to the session before it.
    round: u32,
    clock: Countdown,
    /// What was finished on this day. The caller numbers the days.
    day: u32,
    minutes: u32,
    sessions: u32,
}

impl Default for Pomodoro {
    fn default() -> Self {
        let plan = Plan::default();
        Self {
            plan,
            phase: Phase::Focus,
            round: 1,
            clock: Countdown::ready(plan.focus),
            day: 0,
            minutes: 0,
            sessions: 0,
        }
    }
}

impl Pomodoro {
    pub(crate) fn valid(&self) -> bool {
        self.round >= 1 && self.clock.valid()
    }

    #[must_use]
    pub fn plan(&self) -> Plan {
        self.plan
    }

    #[must_use]
    pub fn phase(&self) -> Phase {
        self.phase
    }

    #[must_use]
    pub fn round(&self) -> u32 {
        self.round
    }

    #[must_use]
    pub fn clock(&self) -> &Countdown {
        &self.clock
    }

    pub(crate) fn clock_mut(&mut self) -> &mut Countdown {
        &mut self.clock
    }

    fn length(&self, phase: Phase) -> u32 {
        match phase {
            Phase::Focus => self.plan.focus,
            Phase::ShortBreak => self.plan.short_break,
            Phase::LongBreak => self.plan.long_break,
        }
    }

    /// Takes new settings. A phase that has started keeps its length.
    pub(crate) fn apply(&mut self, plan: Plan) {
        self.plan = plan;
        self.round = self.round.min(plan.rounds);
        if !self.clock.active() {
            self.clock = Countdown::ready(self.length(self.phase));
        }
    }

    /// Whether nothing has happened in this round yet.
    #[must_use]
    pub fn fresh(&self) -> bool {
        self.phase == Phase::Focus && self.round == 1 && !self.clock.active()
    }

    fn go(&mut self, phase: Phase, round: u32) {
        self.phase = phase;
        self.round = round;
        self.clock = Countdown::ready(self.length(phase));
    }

    pub(crate) fn restart(&mut self) {
        self.go(Phase::Focus, 1);
    }

    /// Goes on without starting or counting anything.
    pub(crate) fn advance(&mut self) {
        match self.phase {
            Phase::Focus if self.round >= self.plan.rounds => {
                self.go(Phase::LongBreak, self.round);
            }
            Phase::Focus => self.go(Phase::ShortBreak, self.round),
            Phase::ShortBreak => self.go(Phase::Focus, self.round + 1),
            Phase::LongBreak => self.restart(),
        }
    }

    /// Counts the phase that has just ended on `day` and goes to the next one.
    pub(crate) fn complete(&mut self, day: u32) -> Alarm {
        if self.phase == Phase::Focus {
            if self.day != day {
                (self.day, self.minutes, self.sessions) = (day, 0, 0);
            }
            self.minutes = self.minutes.saturating_add(self.clock.minutes());
            self.sessions = self.sessions.saturating_add(1);
        }
        self.advance();
        if self.phase == Phase::Focus {
            Alarm::Break {
                round: self.round,
                rounds: self.plan.rounds,
            }
        } else {
            Alarm::Focus {
                rest: self.clock.minutes(),
                long: self.phase == Phase::LongBreak,
            }
        }
    }

    /// Focus minutes and sessions finished on this day.
    #[must_use]
    pub fn today(&self, day: u32) -> (u32, u32) {
        if self.day == day {
            (self.minutes, self.sessions)
        } else {
            (0, 0)
        }
    }

    /// Lengths of all phases of a round, in order.
    pub fn phases(&self) -> impl Iterator<Item = u32> + '_ {
        (1..=self.plan.rounds).flat_map(|round| {
            let rest = if round == self.plan.rounds {
                self.plan.long_break
            } else {
                self.plan.short_break
            };
            [self.plan.focus, rest]
        })
    }

    /// Position of the current phase within `phases`.
    #[must_use]
    pub fn position(&self) -> usize {
        (self.round as usize - 1) * 2 + usize::from(self.phase != Phase::Focus)
    }
}

/// Such as `50 min` or `2h 10m`.
#[must_use]
pub fn duration(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{Mode, Timer};

    const NOW: i64 = 1_800_000_000_000;
    const MINUTE: i64 = 60_000;

    fn at(t: &Timer) -> (Phase, u32, u32, bool) {
        let p = t.pomodoro();
        (
            p.phase(),
            p.round(),
            p.clock().minutes(),
            p.clock().running(),
        )
    }

    #[test]
    fn four_sessions_take_short_breaks_and_end_with_a_long_one() {
        let mut t = Timer::default();
        let mut now = NOW;
        for round in 1..=4 {
            assert_eq!(at(&t), (Phase::Focus, round, 25, false));
            t.toggle(now);
            now += 25 * MINUTE;
            assert_eq!(t.finish(now - 1, |_| 7), None);
            let long = round == 4;
            let rest = if long { 15 } else { 5 };
            assert_eq!(t.finish(now, |_| 7), Some(Alarm::Focus { rest, long }));
            t.toggle(now);
            now += i64::from(rest) * MINUTE;
            let next = if long { 1 } else { round + 1 };
            let over = Alarm::Break {
                round: next,
                rounds: 4,
            };
            assert_eq!(t.finish(now, |_| 7), Some(over));
        }
        assert!(t.pomodoro().fresh());
        assert_eq!(t.pomodoro().today(7), (100, 4));
        assert_eq!(t.pomodoro().today(8), (0, 0));
        assert_eq!(duration(t.pomodoro().phases().sum()), "2h 10m");
    }

    #[test]
    fn a_new_day_starts_counting_from_zero() {
        let mut t = Timer::default();
        for day in [7, 8] {
            t.toggle(NOW);
            t.finish(NOW + 25 * MINUTE, |_| day);
            t.skip(NOW);
        }
        assert_eq!(t.pomodoro().today(8), (25, 1));
    }

    #[test]
    fn automatic_start_never_follows_a_phase_that_ended_during_sleep() {
        let mut t = Timer::default();
        t.apply(Plan {
            auto_next: true,
            ..Plan::default()
        });
        t.toggle(NOW);
        let end = NOW + 25 * MINUTE;
        assert!(t.finish(end + 300, |_| 7).is_some());
        assert_eq!(at(&t), (Phase::ShortBreak, 1, 5, true));
        assert_eq!(t.clock().ends_at(), Some(end + 300 + 5 * MINUTE));
        let late = end + 3 * 3_600_000;
        let ended = |at| {
            assert_eq!(at, end + 300 + 5 * MINUTE);
            7
        };
        assert!(t.finish(late, ended).is_some());
        assert_eq!(at(&t), (Phase::Focus, 2, 25, false));
        assert_eq!(t.finish(late + 3_600_000, |_| 7), None);
    }

    #[test]
    fn a_resume_never_auto_starts_a_break_for_an_overdue_focus() {
        let mut t = Timer::default();
        t.apply(Plan {
            auto_next: true,
            ..Plan::default()
        });
        t.toggle(NOW);
        let end = NOW + 25 * MINUTE;
        assert_eq!(
            t.finish_after_sleep(end + 300, |_| 7),
            Some(Alarm::Focus {
                rest: 5,
                long: false
            })
        );
        assert_eq!(at(&t), (Phase::ShortBreak, 1, 5, false));
    }

    #[test]
    fn reset_repeats_the_phase_and_then_the_round() {
        let mut t = Timer::default();
        t.skip(NOW);
        t.skip(NOW);
        assert_eq!(at(&t), (Phase::Focus, 2, 25, false));
        t.toggle(NOW);
        t.toggle(NOW + MINUTE);
        assert!(t.clock().active() && !t.clock().running());
        assert_eq!(t.clock().label(NOW + 90 * MINUTE), "24:00");
        t.reset();
        assert_eq!(at(&t), (Phase::Focus, 2, 25, false));
        assert_eq!(t.clock().label(NOW), "25:00");
        t.reset();
        assert!(t.pomodoro().fresh());
        assert_eq!(t.pomodoro().today(7), (0, 0));
    }

    #[test]
    fn new_settings_wait_for_a_started_phase() {
        let plan = Plan {
            focus: 50,
            rounds: 2,
            ..Plan::default()
        };
        let mut t = Timer::default();
        for _ in 0..4 {
            t.skip(NOW);
        }
        t.toggle(NOW);
        t.apply(plan);
        assert_eq!(at(&t), (Phase::Focus, 2, 25, true));
        assert_eq!(t.pomodoro().position(), 2);
        t.reset();
        t.apply(plan);
        assert_eq!(at(&t), (Phase::Focus, 2, 50, false));
        t.skip(NOW);
        assert_eq!(at(&t), (Phase::LongBreak, 2, 15, false));
        assert_eq!(t.pomodoro().position(), 3);
    }

    #[test]
    fn a_restart_keeps_the_phase_and_older_files_open_as_a_countdown() {
        let mut t = Timer::default();
        t.skip(NOW);
        t.toggle(NOW);
        let saved = serde_json::to_vec(&t).unwrap();
        let mut restored = Timer::from_json(&saved).unwrap();
        assert_eq!(restored, t);
        assert!(restored.finish(NOW + 9_000_000, |_| 7).is_some());
        assert_eq!(at(&restored), (Phase::Focus, 2, 25, false));

        let old = br#"{"minutes":10,"phase":{"paused":{"left":1000}}}"#;
        let old = Timer::from_json(old).unwrap();
        assert_eq!((old.mode(), old.clock().minutes()), (Mode::Countdown, 10));
        let damaged = String::from_utf8(saved).unwrap();
        let damaged = damaged.replace(r#""round":1"#, r#""round":0"#);
        assert!(Timer::from_json(damaged.as_bytes()).is_none());
    }
}
