//! Which announcement the banner shows next.

use std::time::{Duration, Instant};

use crate::{ClaudeSessions, LimitAlert, LimitAlertKind, SessionNotice};

const LIFETIME: Duration = Duration::from_secs(6);
const QUEUE_LIMIT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Session(SessionNotice),
    Limit(LimitAlert),
    /// A finished countdown and its length in minutes.
    Timer(u32),
}

impl Notice {
    /// Whether this waits for a hidden notch instead of being dropped.
    #[must_use]
    pub fn waits(&self) -> bool {
        matches!(
            self,
            Self::Session(SessionNotice::Permission { .. }) | Self::Timer(_)
        )
    }

    /// Permission, failure or finished timer, threshold, completion, then recovery.
    fn rank(&self) -> u8 {
        match self {
            Self::Session(SessionNotice::Permission { .. }) => 0,
            Self::Session(SessionNotice::Failed { .. }) | Self::Timer(_) => 1,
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

    pub fn deadline(&self) -> Option<Instant> {
        let entry = self.entries.first()?;
        (entry.notice.rank() != 0).then_some(entry.shown? + LIFETIME)
    }

    pub fn retain(&mut self, keep: impl Fn(&Notice) -> bool) {
        self.entries.retain(|e| keep(&e.notice));
    }

    /// Returns the notice to show. Permission requests stay until the host
    /// resolves them. Others last six seconds, not counting time hovered.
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
        assert_eq!(queue.deadline(), Some(start + 77 * second));
        assert_eq!(queue.current(&sessions, start + 77 * second, false), None);
    }
}
