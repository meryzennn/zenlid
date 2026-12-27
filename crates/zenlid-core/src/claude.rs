//! Passive Claude test events. Only anonymous session numbers leave the reducer.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::MAX_EVENT_BYTES;

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Event {
    UserPromptSubmit,
    PreToolUse,
    PostToolUse,
    PostToolUseFailure,
    PermissionRequest,
    Notification,
    Stop,
    StopFailure,
    Interrupt,
    SubagentStop,
    SessionEnd,
}

impl Event {
    /// Other events that carry an agent ID never describe the parent session.
    fn allowed_for_child(self) -> bool {
        matches!(
            self,
            Self::PreToolUse
                | Self::PostToolUse
                | Self::PostToolUseFailure
                | Self::PermissionRequest
                | Self::SubagentStop
        )
    }
}

#[derive(Deserialize)]
struct Hook<'a> {
    hook_event_name: Event,
    session_id: &'a str,
    agent_id: Option<&'a str>,
    tool_name: Option<&'a str>,
    notification_type: Option<&'a str>,
}

#[derive(Deserialize, Serialize)]
enum EntryPoint {
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum ClaudeTool {
    AskUserQuestion,
    Bash,
    Read,
    Edit,
    Write,
}

impl ClaudeTool {
    fn from_hook(event: &Event, name: Option<&str>) -> Option<Self> {
        match (event, name?) {
            (Event::PreToolUse | Event::PermissionRequest, "AskUserQuestion") => {
                Some(Self::AskUserQuestion)
            }
            (Event::PermissionRequest, "Bash") => Some(Self::Bash),
            (Event::PermissionRequest, "Read") => Some(Self::Read),
            (Event::PermissionRequest, "Edit") => Some(Self::Edit),
            (Event::PermissionRequest, "Write") => Some(Self::Write),
            _ => None,
        }
    }
}

#[derive(Deserialize, Serialize)]
enum Notification {
    #[serde(rename = "permission_prompt")]
    PermissionPrompt,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Message<'a> {
    v: u8,
    at: u64,
    event: Event,
    session_id: &'a str,
    entrypoint: EntryPoint,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<ClaudeTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notification_type: Option<Notification>,
}

fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// Subagents always have an ID, and `SubagentStop` never describes the parent.
fn valid_source(event: Event, agent_id: Option<&str>) -> bool {
    match agent_id {
        Some(id) => {
            event.allowed_for_child()
                && (1..=128).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_graphic() && !matches!(b, b'"' | b'\\'))
        }
        None => !matches!(event, Event::SubagentStop),
    }
}

/// Discard all free-form host fields before IPC.
pub fn encode_claude_hook(input: &[u8], unix_ms: u64) -> Option<Vec<u8>> {
    let hook: Hook<'_> = serde_json::from_str(std::str::from_utf8(input).ok()?).ok()?;
    let event = hook.hook_event_name;
    if !valid_id(hook.session_id) || !valid_source(event, hook.agent_id) {
        return None;
    }
    let notification_type = match event {
        Event::Notification if hook.notification_type == Some("permission_prompt") => {
            Some(Notification::PermissionPrompt)
        }
        Event::Notification => return None,
        _ => None,
    };
    let tool = ClaudeTool::from_hook(&event, hook.tool_name);
    let mut bytes = serde_json::to_vec(&Message {
        v: 1,
        at: unix_ms,
        event,
        session_id: hook.session_id,
        entrypoint: EntryPoint::Unknown,
        agent_id: hook.agent_id,
        tool,
        notification_type,
    })
    .ok()?;
    bytes.push(b'\n');
    (bytes.len() <= MAX_EVENT_BYTES).then_some(bytes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaudeStatus {
    Working,
    Waiting,
    Done,
    Failed,
    Idle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaudeRow {
    pub number: u64,
    pub status: ClaudeStatus,
    pub tool: Option<ClaudeTool>,
    pub elapsed_seconds: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClaudeSnapshot {
    pub rows: [Option<ClaudeRow>; PAGE_SIZE],
    pub page: u8,
    pub compact: Option<ClaudeRow>,
    pub next_change: Option<Instant>,
    pub next_tick: Option<Instant>,
    pub compact_tick: Option<Instant>,
    pub total: usize,
    pub waiting: usize,
    pub overflow: bool,
}

const SESSION_LIMIT: usize = 64;
const AGENT_LIMIT: usize = 16;
const PAGE_SIZE: usize = 3;

impl ClaudeSnapshot {
    pub fn last_page(&self) -> u8 {
        (self.total.saturating_sub(1) / PAGE_SIZE) as u8
    }

    pub fn first_index(&self) -> usize {
        usize::from(self.page) * PAGE_SIZE
    }
}

const WORK_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const RESULT_LIFETIME: Duration = Duration::from_secs(10 * 60);

/// A subagent request that is waiting for the user, shown on the parent's card.
#[derive(Clone, Copy)]
struct Request {
    tool: Option<ClaudeTool>,
    order: u64,
}

struct Agent {
    id: Box<str>,
    helper_ms: u64,
    request: Option<Request>,
}

struct Session {
    id: Box<str>,
    number: u64,
    status: ClaudeStatus,
    tool: Option<ClaudeTool>,
    order: u64,
    started: Option<Instant>,
    last_event: Instant,
    helper_ms: u64,
    agents: Vec<Agent>,
}

impl Session {
    /// Status, tool and queue position to display. The stored status is always
    /// the parent's own, so resolving a child restores it unchanged.
    fn shown(&self) -> (ClaudeStatus, Option<ClaudeTool>, u64) {
        let own = (self.status, self.tool, self.order);
        let child = self
            .agents
            .iter()
            .filter_map(|agent| agent.request)
            .min_by_key(|request| request.order);
        match child {
            Some(r) if self.status != ClaudeStatus::Waiting || r.order < self.order => {
                (ClaudeStatus::Waiting, r.tool, r.order)
            }
            _ => own,
        }
    }

    fn status(&self) -> ClaudeStatus {
        self.shown().0
    }

    /// Returns whether the displayed state changed.
    fn receive_child(&mut self, id: &str, m: &Message<'_>, order: u64, now: Instant) -> bool {
        if self.status == ClaudeStatus::Working {
            // A long-running subagent keeps its parent from timing out.
            self.last_event = now;
        }
        let waiting = matches!(m.event, Event::PermissionRequest) || m.tool.is_some();
        let index = self.agents.iter().position(|a| a.id.as_ref() == id);
        let agent = if let Some(index) = index {
            &mut self.agents[index]
        } else {
            if self.agents.len() == AGENT_LIMIT {
                let Some(settled) = self.agents.iter().position(|a| a.request.is_none()) else {
                    return false;
                };
                self.agents.remove(settled);
            }
            self.agents.push(Agent {
                id: id.into(),
                helper_ms: m.at,
                request: None,
            });
            self.agents.last_mut().unwrap()
        };
        if m.at < agent.helper_ms {
            return false;
        }
        agent.helper_ms = m.at;
        match (&agent.request, waiting) {
            (None, false) => return false,
            (Some(request), true) => {
                let order = request.order;
                agent.request = Some(Request {
                    tool: m.tool,
                    order,
                });
            }
            (None, true) => {
                agent.request = Some(Request {
                    tool: m.tool,
                    order,
                })
            }
            (Some(_), false) => agent.request = None,
        }
        true
    }

    fn expire(&mut self, now: Instant) {
        if self.status == ClaudeStatus::Working && now >= self.last_event + WORK_TIMEOUT {
            self.status = ClaudeStatus::Idle;
            self.started = None;
        }
    }

    fn next_tick(&self, now: Instant) -> Option<Instant> {
        if self.status() != ClaudeStatus::Working {
            return None;
        }
        let start = self.started?;
        Some(start + Duration::from_secs(now.duration_since(start).as_secs() + 1))
    }

    fn row(&self, now: Instant) -> ClaudeRow {
        let (status, tool, _) = self.shown();
        let end = match status {
            ClaudeStatus::Working => Some(now),
            ClaudeStatus::Done | ClaudeStatus::Failed => Some(self.last_event),
            ClaudeStatus::Waiting | ClaudeStatus::Idle => None,
        };
        ClaudeRow {
            number: self.number,
            status,
            tool,
            elapsed_seconds: self
                .started
                .zip(end)
                .map(|(start, end)| end.duration_since(start).as_secs()),
        }
    }
}

struct EndedSession {
    id: Box<str>,
    ended_ms: u64,
}

#[derive(Default)]
pub struct ClaudeSessions {
    sessions: Vec<Session>,
    ended: VecDeque<EndedSession>,
    sequence: u64,
    overflow: bool,
}

impl ClaudeSessions {
    // Keep only the ID and closing boundary. Even an end received before the
    // first visible event must prevent a delayed hook from creating a row.
    fn end(&mut self, index: Option<usize>, id: &str, at: u64) -> bool {
        let id = if let Some(index) = index {
            self.sessions.remove(index).id
        } else if let Some(closed) = self.ended.iter_mut().find(|s| s.id.as_ref() == id) {
            closed.ended_ms = closed.ended_ms.max(at);
            return false;
        } else {
            id.into()
        };
        if self.ended.len() == SESSION_LIMIT {
            self.ended.pop_front();
        }
        self.ended.push_back(EndedSession { id, ended_ms: at });
        index.is_some()
    }

    /// Helper timestamps reject older deliveries within one session. Receiver
    /// order breaks ties and sets queue priority; only `now` drives durations.
    pub fn receive(&mut self, bytes: &[u8], now: Instant) -> bool {
        let Some(line) = bytes.strip_suffix(b"\n") else {
            return false;
        };
        if bytes.len() > MAX_EVENT_BYTES || line.contains(&b'\n') || line.contains(&b'\r') {
            return false;
        }
        let Ok(m) = serde_json::from_slice::<Message<'_>>(line) else {
            return false;
        };
        if m.v != 1
            || !valid_id(m.session_id)
            || !valid_source(m.event, m.agent_id)
            || m.notification_type.is_some() != matches!(m.event, Event::Notification)
            || !matches!(
                (&m.event, m.tool),
                (_, None)
                    | (Event::PermissionRequest, _)
                    | (Event::PreToolUse, Some(ClaudeTool::AskUserQuestion))
            )
        {
            return false;
        }
        let index = self
            .sessions
            .iter()
            .position(|s| s.id.as_ref() == m.session_id);
        let new_turn = matches!(m.event, Event::UserPromptSubmit);
        if let (Some(index), Some(agent)) = (index, m.agent_id) {
            self.sequence += 1;
            let session = &mut self.sessions[index];
            session.expire(now);
            return session.receive_child(agent, &m, self.sequence, now);
        }
        if let Some(index) = index {
            let session = &self.sessions[index];
            if m.at < session.helper_ms {
                return false;
            }
            if matches!(session.status, ClaudeStatus::Done | ClaudeStatus::Failed)
                && !new_turn
                && !matches!(m.event, Event::SessionEnd)
            {
                return false;
            }
        }
        let status = match m.event {
            Event::SessionEnd => return self.end(index, m.session_id, m.at),
            // The first event seen from a session can come from its subagent.
            Event::SubagentStop => return false,
            _ if m.agent_id.is_some() => ClaudeStatus::Working,
            Event::PermissionRequest | Event::Notification => ClaudeStatus::Waiting,
            Event::PreToolUse if m.tool.is_some() => ClaudeStatus::Waiting,
            Event::UserPromptSubmit
            | Event::PreToolUse
            | Event::PostToolUse
            | Event::PostToolUseFailure => ClaudeStatus::Working,
            Event::Stop => ClaudeStatus::Done,
            Event::StopFailure => ClaudeStatus::Failed,
            Event::Interrupt => ClaudeStatus::Idle,
        };
        let closed = if index.is_none() {
            self.ended
                .iter()
                .position(|s| s.id.as_ref() == m.session_id)
        } else {
            None
        };
        if let Some(i) = closed
            && (!new_turn || m.at <= self.ended[i].ended_ms)
        {
            return false;
        }
        self.sequence += 1;
        if let Some(index) = index {
            let session = &mut self.sessions[index];
            let previous = session.status();
            session.expire(now);
            // The host reports a subagent's dialog without its ID. The request is
            // already on the card and must be resolved by that subagent alone.
            if matches!(m.event, Event::Notification)
                && session.agents.iter().any(|agent| agent.request.is_some())
            {
                return false;
            }
            // A dialog blocks the prompt, so neither event leaves one open.
            if new_turn || matches!(m.event, Event::Interrupt) {
                for agent in &mut session.agents {
                    agent.request = None;
                }
            }
            if session.status == status && !new_turn {
                // A primary request can enrich a fallback notice, never move it
                // behind another session or let a later notification erase its tool.
                // A duplicate fallback is not evidence of a newer request. It
                // must not invalidate a resolution already in transit.
                if status == ClaudeStatus::Waiting && matches!(m.event, Event::Notification) {
                    return false;
                }
                session.helper_ms = m.at;
                if status == ClaudeStatus::Waiting && session.tool.is_none() && m.tool.is_some() {
                    session.tool = m.tool;
                    return true;
                }
                if status == ClaudeStatus::Working {
                    session.last_event = now;
                }
                return previous != session.status();
            }
            if new_turn
                || !matches!(
                    session.status,
                    ClaudeStatus::Working | ClaudeStatus::Waiting
                )
            {
                session.started = None;
            }
            if status == ClaudeStatus::Working {
                session.started.get_or_insert(now);
            }
            session.status = status;
            session.helper_ms = m.at;
            session.tool = m.tool;
            session.last_event = now;
            session.order = self.sequence;
        } else if self.sessions.len() < SESSION_LIMIT {
            let id = match closed {
                Some(i) => self.ended.remove(i).unwrap().id,
                None => m.session_id.into(),
            };
            let mut session = Session {
                id,
                number: self.sequence,
                status,
                tool: m.agent_id.is_none().then_some(m.tool).flatten(),
                order: self.sequence,
                started: (status == ClaudeStatus::Working).then_some(now),
                last_event: now,
                helper_ms: m.at,
                agents: Vec::new(),
            };
            if let Some(agent) = m.agent_id {
                session.helper_ms = 0;
                session.receive_child(agent, &m, self.sequence, now);
            }
            self.sessions.push(session);
        } else if self.overflow {
            return false;
        } else {
            self.overflow = true;
        }
        true
    }

    pub fn snapshot(&mut self, now: Instant, requested_page: u8) -> ClaudeSnapshot {
        for session in &mut self.sessions {
            session.expire(now);
        }
        self.sessions.sort_unstable_by_key(|s| {
            let (status, _, order) = s.shown();
            match status {
                ClaudeStatus::Waiting => (0, order),
                ClaudeStatus::Working => (1, !order),
                ClaudeStatus::Failed => (2, !order),
                ClaudeStatus::Done => (3, !order),
                ClaudeStatus::Idle => (4, !order),
            }
        });
        let mut snapshot = ClaudeSnapshot {
            total: self.sessions.len(),
            waiting: self
                .sessions
                .iter()
                .take_while(|s| s.status() == ClaudeStatus::Waiting)
                .count(),
            overflow: self.overflow,
            ..Default::default()
        };
        snapshot.page = requested_page.min(snapshot.last_page());
        let visible = &self.sessions[snapshot.first_index()..];
        snapshot.rows = std::array::from_fn(|i| visible.get(i).map(|s| s.row(now)));
        let compact = self.sessions.iter().find(|s| {
            !matches!(s.status(), ClaudeStatus::Done | ClaudeStatus::Failed)
                || now < s.last_event + RESULT_LIFETIME
        });
        let next_change = self
            .sessions
            .iter()
            .filter_map(|s| match s.status() {
                ClaudeStatus::Working => Some(s.last_event + WORK_TIMEOUT),
                ClaudeStatus::Done | ClaudeStatus::Failed
                    if compact.is_some_and(|c| c.number == s.number) =>
                {
                    Some(s.last_event + RESULT_LIFETIME)
                }
                _ => None,
            })
            .min();
        snapshot.next_tick = visible
            .iter()
            .take(PAGE_SIZE)
            .filter_map(|s| s.next_tick(now))
            .min();
        snapshot.compact = compact.map(|s| s.row(now));
        snapshot.compact_tick = compact.and_then(|s| s.next_tick(now));
        snapshot.next_change = next_change;
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INPUT: &str = include_str!("../../../fixtures/claude-hooks.jsonl");

    #[test]
    fn pipe_contains_only_selected_metadata() {
        let input = INPUT.lines().nth(1).unwrap();
        let encoded = encode_claude_hook(input.as_bytes(), 42).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "v": 1, "at": 42, "event": "PermissionRequest",
                "session_id": "demo-a", "entrypoint": "unknown", "tool": "Bash"
            })
        );
        let mut sessions = ClaudeSessions::default();
        let line = std::str::from_utf8(&encoded).unwrap();
        for invalid in [
            line.replace("\"v\":1", "\"v\":2"),
            line.replace("\"at\":42", "\"at\":42,\"prompt\":\"extra\""),
            line.replace("demo-a", "bad/id"),
            line.replace("unknown", "desktop"),
            line.replace("Bash", "private-tool"),
            line.replace("PermissionRequest", "PreToolUse"),
            line.trim_end().to_string(),
            line.repeat(2),
        ] {
            assert!(!sessions.receive(invalid.as_bytes(), Instant::now()));
        }
        assert_eq!(sessions.snapshot(Instant::now(), 0).total, 0);
    }

    #[test]
    fn parent_attention_survives_duplicate_notification_and_child_stop() {
        let mut sessions = ClaudeSessions::default();
        let now = Instant::now();
        let mut steps = INPUT.lines().map(|line| {
            let bytes = encode_claude_hook(line.as_bytes(), 42)?;
            sessions
                .receive(&bytes, now)
                .then(|| sessions.snapshot(now, 0))
        });
        let mut next = || steps.next().unwrap();
        let first = next().unwrap().rows[0].unwrap();
        assert_eq!(first.status, ClaudeStatus::Working);
        assert_eq!(next().unwrap().waiting, 1);
        let both = next().unwrap();
        assert_eq!(both.waiting, 2);
        assert_eq!(both.rows[0].unwrap().number, first.number);
        assert_eq!(next(), None);
        assert_eq!(next(), None);
        let one = next().unwrap();
        assert_eq!(one.waiting, 1);
        assert_eq!(one.rows[0], both.rows[1]);
        assert_eq!(one.rows[1], Some(first));
        let failed = next().unwrap();
        assert_eq!(failed.waiting, 0);
        assert_eq!(failed.rows[1].unwrap().status, ClaudeStatus::Failed);
        assert_eq!(next().unwrap().total, 1);
        assert_eq!(next().unwrap().total, 0);
    }

    fn event(name: &str, id: &str) -> Vec<u8> {
        timed_event(name, id, 0)
    }

    fn timed_event(name: &str, id: &str, at: u64) -> Vec<u8> {
        let extra = if name == "Notification" {
            r#","notification_type":"permission_prompt""#
        } else {
            ""
        };
        let json = format!(r#"{{"hook_event_name":"{name}","session_id":"{id}"{extra}}}"#);
        encode_claude_hook(json.as_bytes(), at).unwrap()
    }

    #[test]
    fn tools_extend_the_work_deadline_without_restarting_the_turn() {
        let mut sessions = ClaudeSessions::default();
        let start = Instant::now();
        let tool = event("PostToolUse", "a");
        sessions.receive(&event("UserPromptSubmit", "a"), start);
        let last = start + Duration::from_secs(240);
        sessions.receive(&tool, last);
        let active = sessions.snapshot(last + Duration::from_millis(900), 0);
        assert_eq!(active.compact.unwrap().elapsed_seconds, Some(240));
        assert_eq!(active.next_tick, Some(last + Duration::from_secs(1)));
        assert_eq!(active.next_change, Some(last + WORK_TIMEOUT));
        let boundary = last + Duration::from_secs(1800);
        let working = sessions.snapshot(boundary - Duration::from_millis(1), 0);
        assert_eq!(working.compact.unwrap().status, ClaudeStatus::Working);
        let expired = sessions.snapshot(boundary, 0);
        assert_eq!(expired.compact.unwrap().status, ClaudeStatus::Idle);
        assert_eq!(expired.compact.unwrap().elapsed_seconds, None);
        assert_eq!((expired.next_change, expired.next_tick), (None, None));
        assert!(sessions.receive(&tool, boundary));
        assert_eq!(
            sessions
                .snapshot(boundary, 0)
                .compact
                .unwrap()
                .elapsed_seconds,
            Some(0)
        );
    }

    #[test]
    fn waiting_keeps_the_turn_and_new_prompts_reset_it() {
        let mut sessions = ClaudeSessions::default();
        let start = Instant::now();
        let prompt = event("UserPromptSubmit", "a");
        sessions.receive(&prompt, start);
        sessions.receive(
            &event("PermissionRequest", "a"),
            start + Duration::from_secs(4),
        );
        let later = start + Duration::from_secs(2000);
        let waiting = sessions.snapshot(later, 0);
        assert_eq!(waiting.waiting, 1);
        assert_eq!(waiting.next_tick, None);
        sessions.receive(&event("PostToolUse", "a"), later);
        assert_eq!(
            sessions.snapshot(later, 0).compact.unwrap().elapsed_seconds,
            Some(2000)
        );
        sessions.receive(&prompt, later + Duration::from_secs(1));
        assert_eq!(
            sessions
                .snapshot(later + Duration::from_secs(3), 0)
                .compact
                .unwrap()
                .elapsed_seconds,
            Some(2)
        );
    }

    #[test]
    fn compact_tick_follows_only_the_front_session() {
        let mut sessions = ClaudeSessions::default();
        let start = Instant::now();
        sessions.receive(&event("UserPromptSubmit", "a"), start);
        let second = start + Duration::from_millis(550);
        sessions.receive(&event("UserPromptSubmit", "b"), second);
        let both = sessions.snapshot(second, 0);
        assert_eq!(both.next_tick, Some(start + Duration::from_secs(1)));
        assert_eq!(both.compact_tick, Some(second + Duration::from_secs(1)));
        sessions.receive(&event("SessionEnd", "b"), second);
        assert_eq!(sessions.snapshot(second, 0).compact_tick, both.next_tick);
    }

    #[test]
    fn frozen_results_leave_compact_but_remain_in_agents() {
        let mut sessions = ClaudeSessions::default();
        let start = Instant::now();
        sessions.receive(&event("UserPromptSubmit", "a"), start);
        sessions.receive(&event("StopFailure", "a"), start + Duration::from_secs(7));
        sessions.receive(
            &event("UserPromptSubmit", "b"),
            start + Duration::from_secs(9),
        );
        sessions.receive(&event("Stop", "b"), start + Duration::from_secs(20));
        let at = |seconds| start + Duration::from_secs(seconds);
        let failed = sessions.snapshot(at(606), 0);
        assert_eq!(failed.compact.unwrap().status, ClaudeStatus::Failed);
        assert_eq!(failed.compact.unwrap().elapsed_seconds, Some(7));
        assert_eq!(failed.next_tick, None);
        assert_eq!(failed.next_change, Some(at(607)));
        let done = sessions.snapshot(at(607), 0);
        assert_eq!(done.compact.unwrap().status, ClaudeStatus::Done);
        assert_eq!(done.compact.unwrap().elapsed_seconds, Some(11));
        assert_eq!(done.next_change, Some(at(620)));
        let history = sessions.snapshot(at(620), 0);
        assert_eq!(history.compact, None);
        assert_eq!(history.rows, failed.rows);
        assert_eq!(history.next_change, None);
    }

    #[test]
    fn fallback_and_primary_share_one_queue_position_without_leaking_arguments() {
        let mut sessions = ClaudeSessions::default();
        let now = Instant::now();
        let fixture = |i| encode_claude_hook(INPUT.lines().nth(i).unwrap().as_bytes(), 0).unwrap();
        for i in [3, 2, 1, 3] {
            sessions.receive(&fixture(i), now);
        }
        let queue = sessions.snapshot(now, 0);
        assert_eq!(queue.waiting, 2);
        assert_eq!(queue.compact.unwrap().number, 1);
        assert_eq!(queue.compact.unwrap().tool, Some(ClaudeTool::Bash));
        assert_eq!(
            queue.rows[1].unwrap().tool,
            Some(ClaudeTool::AskUserQuestion)
        );
        sessions.receive(&fixture(5), now);
        let next = sessions.snapshot(now, 0);
        assert_eq!(next.compact.unwrap().number, 2);
        assert_eq!(next.rows[1].unwrap().tool, None);

        let raw = br#"{"hook_event_name":"PermissionRequest","session_id":"c","tool_name":"private-tool","tool_input":{"path":"secret"}}"#;
        assert_eq!(
            encode_claude_hook(raw, 0).unwrap(),
            event("PermissionRequest", "c")
        );
    }

    #[test]
    fn pages_preserve_priority_and_clamp_when_the_queue_shrinks() {
        let mut sessions = ClaudeSessions::default();
        let now = Instant::now();
        for i in 1..=10 {
            sessions.receive(&event("PermissionRequest", &i.to_string()), now);
        }
        let tail = sessions.snapshot(now, 3);
        assert_eq!(tail.compact.unwrap().number, 1);
        assert_eq!(tail.rows[0].unwrap().number, 10);
        assert_eq!(tail.rows[1], None);
        sessions.receive(&event("SessionEnd", "1"), now);
        let shorter = sessions.snapshot(now, 3);
        assert_eq!(shorter.page, 2);
        assert_eq!(shorter.compact.unwrap().number, 2);
        assert_eq!(shorter.rows.map(|r| r.unwrap().number), [8, 9, 10]);
        sessions.receive(&event("PostToolUse", "2"), now);
        let active = sessions.snapshot(now, 2);
        assert_eq!(active.compact.unwrap().number, 3);
        assert_eq!(active.rows[2].unwrap().number, 2);
        assert_eq!(active.next_tick, Some(now + Duration::from_secs(1)));
        assert_eq!(sessions.snapshot(now, 0).next_tick, None);
    }

    #[test]
    fn end_blocks_delayed_hooks_without_disturbing_the_other_queue() {
        let now = Instant::now();
        let mut sessions = ClaudeSessions::default();
        sessions.receive(&timed_event("PermissionRequest", "b", 300), now);
        let other = sessions.snapshot(now, 0);
        sessions.receive(&timed_event("UserPromptSubmit", "a", 10), now);
        sessions.receive(&timed_event("Stop", "a", 20), now);
        assert_eq!(
            sessions.snapshot(now, 0).rows[1].unwrap().status,
            ClaudeStatus::Done
        );
        assert!(sessions.receive(&timed_event("SessionEnd", "a", 30), now));
        for (event, at) in [
            ("UserPromptSubmit", 10),
            ("UserPromptSubmit", 30),
            ("PostToolUse", 25),
            ("Notification", 99),
            ("PermissionRequest", 100),
            ("StopFailure", 101),
            ("SessionEnd", 12),
        ] {
            assert!(!sessions.receive(&timed_event(event, "a", at), now));
        }
        assert_eq!(sessions.snapshot(now, 0), other);
        assert!(sessions.receive(&timed_event("UserPromptSubmit", "a", 110), now));
        let reopened = sessions.snapshot(now, 0);
        assert_eq!(reopened.total, 2);
        assert_eq!(reopened.compact, other.compact);
        assert_eq!(reopened.rows[1].unwrap().status, ClaudeStatus::Working);
        assert_eq!(reopened.rows[1].unwrap().elapsed_seconds, Some(0));
        assert!(!sessions.receive(&timed_event("SessionEnd", "a", 30), now));
        assert_eq!(sessions.snapshot(now, 0), reopened);
    }

    #[test]
    fn older_updates_cannot_resolve_a_notice_or_stop_a_new_turn() {
        let now = Instant::now();
        let mut sessions = ClaudeSessions::default();
        sessions.receive(&timed_event("PermissionRequest", "a", 20), now);
        assert!(!sessions.receive(&timed_event("PostToolUse", "a", 10), now));
        assert_eq!(sessions.snapshot(now, 0).waiting, 1);
        assert!(!sessions.receive(&timed_event("Notification", "a", 35), now));
        assert!(sessions.receive(&timed_event("PostToolUse", "a", 30), now));
        assert!(!sessions.receive(&timed_event("Notification", "a", 25), now));
        assert_eq!(sessions.snapshot(now, 0).waiting, 0);
        sessions.receive(&timed_event("StopFailure", "a", 40), now);
        assert!(!sessions.receive(&timed_event("Notification", "a", 50), now));
        assert_eq!(
            sessions.snapshot(now, 0).compact.unwrap().status,
            ClaudeStatus::Failed
        );
        let next = now + Duration::from_secs(20);
        assert!(sessions.receive(&timed_event("UserPromptSubmit", "a", 60), next));
        assert!(!sessions.receive(&timed_event("Stop", "a", 55), next));
        let row = sessions.snapshot(next, 0).compact.unwrap();
        assert_eq!(row.status, ClaudeStatus::Working);
        assert_eq!(row.elapsed_seconds, Some(0));
    }

    #[test]
    fn unseen_end_is_remembered_without_consuming_active_slots() {
        let now = Instant::now();
        let mut sessions = ClaudeSessions::default();
        for i in 0..=SESSION_LIMIT {
            assert!(!sessions.receive(&timed_event("SessionEnd", &i.to_string(), 20), now));
        }
        assert!(!sessions.receive(&timed_event("Notification", "1", 99), now));
        assert_eq!(sessions.snapshot(now, 0).total, 0);
        for i in 0..SESSION_LIMIT {
            assert!(sessions.receive(&event("PermissionRequest", &format!("active-{i}")), now));
        }
        let full = sessions.snapshot(now, 0);
        assert_eq!(full.waiting, SESSION_LIMIT);
        assert!(!full.overflow);
        sessions.receive(&timed_event("UserPromptSubmit", "1", 30), now);
        assert!(sessions.snapshot(now, 0).overflow);
        sessions.receive(&timed_event("SessionEnd", "active-0", 40), now);
        assert!(!sessions.receive(&timed_event("PermissionRequest", "2", 10), now));
        assert_eq!(sessions.snapshot(now, 0).total, SESSION_LIMIT - 1);
    }

    fn child(name: &str, tool: &str, agent: &str, at: u64) -> Vec<u8> {
        let json = format!(
            r#"{{"hook_event_name":"{name}","session_id":"a","agent_id":"{agent}","tool_name":"{tool}"}}"#
        );
        encode_claude_hook(json.as_bytes(), at).unwrap()
    }

    #[test]
    fn child_request_waits_on_the_parent_until_that_child_moves_on() {
        let now = Instant::now();
        let mut sessions = ClaudeSessions::default();
        sessions.receive(&timed_event("UserPromptSubmit", "a", 1), now);
        assert!(sessions.receive(&child("PermissionRequest", "Write", "x", 10), now));
        assert!(sessions.receive(&child("PermissionRequest", "Bash", "y", 11), now));
        let both = sessions.snapshot(now, 0);
        assert_eq!((both.total, both.waiting), (1, 1));
        assert_eq!(both.compact.unwrap().tool, Some(ClaudeTool::Write));
        // The late notification, the parent and other children resolve nothing.
        for unrelated in [
            timed_event("Notification", "a", 12),
            child("PostToolUse", "Read", "z", 13),
            timed_event("PostToolUse", "a", 14),
        ] {
            sessions.receive(&unrelated, now);
            assert_eq!(sessions.snapshot(now, 0), both);
        }
        sessions.receive(&timed_event("Stop", "a", 15), now);
        assert_eq!(sessions.snapshot(now, 0).waiting, 1);
        assert!(sessions.receive(&child("PostToolUse", "Write", "x", 16), now));
        assert!(!sessions.receive(&child("PermissionRequest", "Write", "x", 10), now));
        let second = sessions.snapshot(now, 0).compact.unwrap();
        assert_eq!(second.tool, Some(ClaudeTool::Bash));
        assert!(sessions.receive(&child("SubagentStop", "", "y", 17), now));
        let done = sessions.snapshot(now, 0).compact.unwrap();
        assert_eq!((done.status, done.tool), (ClaudeStatus::Done, None));
    }

    #[test]
    fn child_activity_extends_work_but_never_finishes_or_reopens_the_parent() {
        let start = Instant::now();
        let mut sessions = ClaudeSessions::default();
        // The preview can start while only a subagent is active.
        assert!(sessions.receive(&child("PermissionRequest", "Edit", "x", 5), start));
        assert_eq!(sessions.snapshot(start, 0).waiting, 1);
        let later = start + WORK_TIMEOUT - Duration::from_secs(1);
        assert!(sessions.receive(&child("PostToolUse", "Edit", "x", 6), later));
        assert!(!sessions.receive(&child("SubagentStop", "", "x", 7), later));
        let row = sessions.snapshot(start + WORK_TIMEOUT, 0).compact.unwrap();
        assert_eq!(row.status, ClaudeStatus::Working);
        assert_eq!(row.elapsed_seconds, Some(WORK_TIMEOUT.as_secs()));
        // Parent events use their own clock even when a child reported first.
        sessions.receive(&child("PermissionRequest", "Edit", "x", 8), later);
        sessions.receive(&timed_event("Interrupt", "a", 9), later);
        assert_eq!(
            sessions.snapshot(later, 0).compact.unwrap().status,
            ClaudeStatus::Idle
        );
        sessions.receive(&timed_event("SessionEnd", "a", 10), later);
        assert!(!sessions.receive(&child("PermissionRequest", "Edit", "x", 11), later));
        assert_eq!(sessions.snapshot(later, 0).total, 0);
    }

    #[test]
    fn unrelated_or_malformed_input_cannot_create_a_notice() {
        for invalid in [
            r#"{"hook_event_name":"Stop","agent_id":"child","session_id":"demo-a"}"#,
            r#"{"hook_event_name":"SubagentStop","session_id":"demo-a"}"#,
            r#"{"hook_event_name":"PermissionRequest","agent_id":"","session_id":"demo-a"}"#,
            r#"{"hook_event_name":"PermissionRequest","session_id":""}"#,
            r#"{"hook_event_name":"Notification","notification_type":"idle_prompt","session_id":"a"}"#,
            r#"{"hook_event_name":"Unknown","session_id":"a"}"#,
            r#"{"hook_event_name":"PermissionRequest","session_id":"a","session_id":"b"}"#,
            "{",
        ] {
            assert!(encode_claude_hook(invalid.as_bytes(), 0).is_none());
        }
    }
}
