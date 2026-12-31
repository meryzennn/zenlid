//! Which announcement the banner shows next.

use std::time::{Duration, Instant};

use crate::{
    ClaudeSessions, LimitAlert, LimitAlertKind, SessionNotice, prayer::Prayer, timer::Alarm,
};

/// How long a banner stays up before it starts closing.
pub const LIFETIME: Duration = Duration::from_secs(10);
const QUEUE_LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Session(SessionNotice),
    Limit(LimitAlert),
    Timer(Alarm),
    Prayer(Call),
}

/// The time of a prayer has come, or is a few minutes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Call {
    pub prayer: Prayer,
    /// Unix seconds.
    pub at: i64,
    pub moment: Moment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// A reminder before the prayer.
    Soon,
    /// Before the Fajr of a fast, when people stop eating.
    Imsak,
    Now,
}

impl Notice {
    /// Whether this waits for a hidden notch instead of being dropped.
    #[must_use]
    pub fn waits(&self) -> bool {
        matches!(
            self,
            Self::Session(SessionNotice::Permission { .. }) | Self::Timer(_) | Self::Prayer(_)
        )
    }

    /// Permission, failure or finished timer, threshold, completion, then recovery.
    fn rank(&self) -> u8 {
        match self {
            Self::Session(SessionNotice::Permission { .. }) => 0,
            Self::Session(SessionNotice::Failed { .. }) | Self::Timer(_) | Self::Prayer(_) => 1,
            Self::Limit(alert) if alert.kind != LimitAlertKind::Reset => 2,
            Self::Session(SessionNotice::Done { .. }) => 3,
            Self::Limit(_) => 4,
        }
    }
}

struct Entry {
    notice: Notice,
    shown: Option<Instant>,
}

#[derive(Default)]
pub struct NoticeQueue {
    /// Sorted by rank, oldest first within a rank.
    entries: Vec<Entry>,
}

impl NoticeQueue {
    pub fn push(&mut self, notice: Notice) {
        if let Notice::Session(SessionNotice::Permission { session, .. }) = &notice
            && self.entries.iter().any(|e| matches!(e.notice, Notice::Session(SessionNotice::Permission { session: id, .. }) if id == *session)) {
            return;
        }
        let rank = notice.rank();
        let at = self.entries.partition_point(|e| e.notice.rank() <= rank);
        // A preempted notice gets its full lifetime when it returns.
        if at == 0
            && let Some(front) = self.entries.first_mut()
        {
            front.shown = None;
        }
        self.entries.insert(
            at,
            Entry {
                notice,
                shown: None,
            },
        );
        self.entries.truncate(QUEUE_LIMIT);
    }

    /// Acknowledge only the completion currently at the front of the queue.
    pub fn dismiss_finished(&mut self, notice: &Notice) -> bool {
        if matches!(notice, Notice::Session(SessionNotice::Done { .. }))
            && self
                .entries
                .first()
                .is_some_and(|entry| &entry.notice == notice)
        {
            self.entries.remove(0);
            return true;
        }
        false
    }

    pub fn deadline(&self) -> Option<Instant> {
        let entry = self.entries.first()?;
        (entry.notice.rank() != 0).then_some(entry.shown? + LIFETIME)
    }

    pub fn retain(&mut self, keep: impl Fn(&Notice) -> bool) {
        self.entries.retain(|e| keep(&e.notice));
    }

    /// Returns the notice to show. Permission requests stay until the host
    /// resolves them. Others last ten seconds, not counting time hovered.
    pub fn current(
        &mut self,
        sessions: &ClaudeSessions,
        now: Instant,
        hovered: bool,
    ) -> Option<&Notice> {
        self.entries.retain(|e| match e.notice {
            Notice::Session(SessionNotice::Permission { session, .. }) => {
                sessions.is_waiting(session)
            }
            _ => true,
        });
        while let Some(front) = self.entries.first_mut() {
            if hovered {
                front.shown = None;
                break;
            }
            let shown = front.shown.get_or_insert(now);
            if front.notice.rank() == 0 || now.duration_since(*shown) < LIFETIME {
                break;
            }
            self.entries.remove(0);
        }
        self.entries.first().map(|e| &e.notice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(sessions: &mut ClaudeSessions, at: u64, event: &str, extra: &str, now: Instant) {
        let line = format!(
            "{{\"v\":1,\"at\":{at},\"event\":\"{event}\",\"session_id\":\"demo\",\"entrypoint\":\"unknown\"{extra}}}\n"
        );
        sessions.receive(line.as_bytes(), now);
    }

    const FALLBACK: &str = ",\"notification_type\":\"permission_prompt\"";
    const BASH: &str = ",\"tool\":\"Bash\"";

    #[test]
    fn one_notice_per_request_and_done_only_after_long_work() {
        let mut sessions = ClaudeSessions::default();
        let start = Instant::now();
        let second = Duration::from_secs(1);
        send(&mut sessions, 1, "UserPromptSubmit", "", start);
        send(&mut sessions, 2, "Notification", FALLBACK, start);
        send(&mut sessions, 3, "PermissionRequest", BASH, start);
        assert_eq!(
            sessions.take_notices(),
            [SessionNotice::Permission {
                session: 1,
                tool: None
            }]
        );
        send(&mut sessions, 4, "Stop", "", start + 30 * second);
        assert_eq!(sessions.take_notices(), []);
        send(
            &mut sessions,
            5,
            "UserPromptSubmit",
            "",
            start + 40 * second,
        );
        send(&mut sessions, 6, "Stop", "", start + 71 * second);
        assert_eq!(
            sessions.take_notices(),
            [SessionNotice::Done {
                session: 1,
                seconds: 31
            }]
        );
    }

    #[test]
    fn viewing_one_completion_keeps_the_next() {
        let now = Instant::now();
        let sessions = ClaudeSessions::default();
        let mut queue = NoticeQueue::default();
        let completion = |session| {
            Notice::Session(SessionNotice::Done {
                session,
                seconds: 40,
            })
        };
        let first = completion(1);
        let next = completion(2);
        queue.push(first.clone());
        queue.push(next.clone());
        assert!(queue.dismiss_finished(&first));
        assert!(!queue.dismiss_finished(&first));
        assert_eq!(queue.current(&sessions, now, true), Some(&next));
    }

    #[test]
    fn permission_preempts_and_stays_until_resolved() {
        let mut sessions = ClaudeSessions::default();
        let mut queue = NoticeQueue::default();
        let start = Instant::now();
        let second = Duration::from_secs(1);
        let done = Notice::Session(SessionNotice::Done {
            session: 9,
            seconds: 40,
        });
        queue.push(done.clone());
        assert_eq!(queue.current(&sessions, start, false), Some(&done));

        send(&mut sessions, 1, "PermissionRequest", BASH, start);
        let permission = Notice::Session(sessions.take_notices()[0]);
        queue.push(permission.clone());
        assert_eq!(
            queue.current(&sessions, start + 60 * second, false),
            Some(&permission)
        );
        assert!(!queue.dismiss_finished(&done));
        assert!(!queue.dismiss_finished(&permission));

        send(&mut sessions, 2, "PostToolUse", "", start + 61 * second);
        assert_eq!(
            queue.current(&sessions, start + 61 * second, false),
            Some(&done)
        );
        assert_eq!(
            queue.current(&sessions, start + 66 * second, true),
            Some(&done)
        );
        assert_eq!(
            queue.current(&sessions, start + 71 * second, false),
            Some(&done)
        );
        assert_eq!(queue.deadline(), Some(start + 81 * second));
        assert_eq!(
            queue.current(&sessions, start + 80 * second, false),
            Some(&done)
        );
        assert_eq!(queue.current(&sessions, start + 81 * second, false), None);
    }
}
