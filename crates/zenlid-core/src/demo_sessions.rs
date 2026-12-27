#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoSession {
    Codex,
    Claude,
    Antigravity,
}

pub const DEMO_SESSIONS: [DemoSession; 3] = [
    DemoSession::Codex,
    DemoSession::Claude,
    DemoSession::Antigravity,
];
pub const CARD_TRANSITION_MS: u64 = 320;

impl DemoSession {
    pub fn position(self) -> usize {
        match self {
            Self::Codex => 1,
            Self::Claude => 2,
            Self::Antigravity => 3,
        }
    }
}

#[derive(Clone, Copy)]
pub struct DemoSessions {
    front: DemoSession,
    waiting: [Option<DemoSession>; DEMO_SESSIONS.len()],
}

impl Default for DemoSessions {
    fn default() -> Self {
        Self {
            front: DemoSession::Codex,
            waiting: [None; DEMO_SESSIONS.len()],
        }
    }
}

impl DemoSessions {
    pub fn front(self) -> DemoSession {
        self.priority().unwrap_or(self.front)
    }

    pub fn priority(self) -> Option<DemoSession> {
        self.waiting[0]
    }

    pub fn is_waiting(self, session: DemoSession) -> bool {
        self.waiting.contains(&Some(session))
    }

    pub fn waiting_count(self) -> usize {
        self.waiting.iter().flatten().count()
    }

    /// Set one demo session's attention state. Arrival order survives duplicates.
    pub fn set_waiting(&mut self, session: DemoSession, active: bool) -> bool {
        let index = self
            .waiting
            .iter()
            .position(|entry| *entry == Some(session));
        match (index, active) {
            (None, true) => {
                let free = self.waiting_count();
                self.waiting[free] = Some(session);
            }
            (Some(index), false) => {
                self.waiting.copy_within(index + 1.., index);
                self.waiting[DEMO_SESSIONS.len() - 1] = None;
                if index == 0 {
                    self.front = session;
                }
            }
            _ => return false,
        }
        true
    }

    pub fn rotate(&mut self) -> Option<DemoSession> {
        if self.priority().is_some() {
            return None;
        }
        let previous = self.front;
        self.front = DEMO_SESSIONS[previous.position() % DEMO_SESSIONS.len()];
        Some(previous)
    }
}

pub struct CardFrame {
    pub incoming: bool,
    pub scale: f32,
    pub shift: f32,
    pub face_alpha: f32,
    pub text_alpha: f32,
}

pub fn card_frame(ms: u64) -> CardFrame {
    let ease = |start: f32, end: f32| {
        let x = ((ms as f32 - start) / (end - start)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    if ms < 144 {
        let tuck = ease(80.0, 144.0);
        CardFrame {
            incoming: false,
            scale: 1.0 - 0.06 * tuck,
            shift: ease(0.0, 80.0) + 2.0 * tuck,
            face_alpha: 1.0 - 0.48 * tuck,
            text_alpha: 1.0 - ease(0.0, 80.0),
        }
    } else {
        let rise = ease(144.0, 256.0);
        CardFrame {
            incoming: true,
            scale: 0.98 + 0.02 * rise,
            shift: 2.0 * (1.0 - rise),
            face_alpha: 0.78 + 0.22 * rise,
            text_alpha: ease(160.0, 256.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn attention_order_matches_interrupt_fixture() {
        let data: Value =
            serde_json::from_str(include_str!("../../../fixtures/scenarios.json")).unwrap();
        let scenario = data["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|scenario| scenario["id"] == "interrupt-motion")
            .unwrap();
        let session = |name| match name {
            "a" => DemoSession::Codex,
            "b" => DemoSession::Claude,
            "c" => DemoSession::Antigravity,
            _ => panic!("unknown synthetic session"),
        };
        let mut sessions = DemoSessions::default();
        for step in scenario["steps"].as_array().unwrap() {
            match step["event"].as_str().unwrap() {
                "tick" if step["expect"]["from"].is_string() => {
                    assert_eq!(
                        sessions.rotate(),
                        Some(session(step["expect"]["from"].as_str().unwrap()))
                    );
                }
                "tick" => assert_eq!(sessions.rotate(), None),
                event => {
                    let source = session(step["session"].as_str().unwrap());
                    sessions.set_waiting(source, event == "request");
                }
            }
            if let Some(front) = step["expect"]["front"].as_str() {
                assert_eq!(sessions.front(), session(front));
            }
            if let Some(count) = step["expect"]["waiting"].as_u64() {
                assert_eq!(sessions.waiting_count(), count as usize);
            }
        }
    }

    #[test]
    fn duplicates_preserve_order_and_rotation_resumes_from_resolved_session() {
        let mut sessions = DemoSessions::default();
        assert!(sessions.set_waiting(DemoSession::Antigravity, true));
        assert!(sessions.set_waiting(DemoSession::Codex, true));
        assert!(!sessions.set_waiting(DemoSession::Antigravity, true));
        assert_eq!(sessions.front(), DemoSession::Antigravity);
        assert!(sessions.set_waiting(DemoSession::Antigravity, false));
        assert_eq!(sessions.front(), DemoSession::Codex);
        assert!(sessions.set_waiting(DemoSession::Codex, false));
        assert_eq!(sessions.rotate(), Some(DemoSession::Codex));
        assert_eq!(sessions.front(), DemoSession::Claude);
    }

    #[test]
    fn rotation_wraps_and_text_is_invisible_at_the_swap() {
        let mut sessions = DemoSessions::default();
        for session in DEMO_SESSIONS {
            assert_eq!(sessions.rotate(), Some(session));
        }
        assert_eq!(sessions.front(), DemoSession::Codex);
        assert_eq!(card_frame(143).text_alpha, 0.0);
        assert!(!card_frame(143).incoming);
        assert!(card_frame(144).incoming);
        assert_eq!(card_frame(144).text_alpha, 0.0);
        assert_eq!(card_frame(CARD_TRANSITION_MS).text_alpha, 1.0);
    }
}
