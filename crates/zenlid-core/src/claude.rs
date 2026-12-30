//! Passive Claude events. Keep host identifiers in memory only.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{
    MAX_EVENT_BYTES,
    accounts::valid_provider,
    agents::{Antigravity, Cursor, Host, Links},
};

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Event {
    UserPromptSubmit,
    /// Starts a turn unless one is already running. Never sent by Claude Code.
    Invocation,
    PreToolUse,
    PostToolUse,
    PostToolUseFailure,
    PermissionRequest,
    ModelChanged,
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
    cwd: Option<String>,
    provider: Option<&'a str>,
    model: Option<&'a str>,
    error: Option<serde_json::Value>,
    /// Cursor can run the hooks of Claude Code too, but it reports through its own.
    cursor_version: Option<serde::de::IgnoredAny>,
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
            (
                Event::PreToolUse | Event::PermissionRequest,
                "AskUserQuestion" | "request_user_input",
            ) => Some(Self::AskUserQuestion),
            (Event::PermissionRequest, "Bash") => Some(Self::Bash),
            (Event::PermissionRequest, "Read") => Some(Self::Read),
            (Event::PermissionRequest, "Edit" | "apply_patch") => Some(Self::Edit),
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
    #[serde(default, skip_serializing_if = "is_claude")]
    host: Host,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<ClaudeTool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    notification_type: Option<Notification>,
    #[serde(skip_serializing_if = "Option::is_none")]
    project: Option<&'a str>,
    /// Whose model runs the session, for agents that work with several.
    #[serde(skip_serializing_if = "Option::is_none")]
    provider: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    failure: Option<Failure>,
}

fn is_claude(host: &Host) -> bool {
    *host == Host::Claude
}

#[derive(Clone, Copy, Deserialize, Serialize)]
enum Failure {
    RateLimit,
    Authentication,
    Server,
    Billing,
    Other,
}

impl Failure {
    fn label(self) -> &'static str {
        match self {
            Self::RateLimit => "Rate limit",
            Self::Authentication => "Authentication error",
            Self::Server => "Service unavailable",
            Self::Billing => "Billing error",
            Self::Other => "Unknown error",
        }
    }
}

fn valid_project(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name.len() <= 96
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || " _.-()".contains(c))
}

fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub(crate) fn valid_model(name: &str) -> bool {
    (1..=96).contains(&name.len())
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b':'))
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

/// Keep at most a single validated folder name, never a path or free-form error.
pub fn encode_hook(host: Host, input: &[u8], event_counter: u64) -> Option<Vec<u8>> {
    let translated;
    let mut input = std::str::from_utf8(input).ok()?;
    if host == Host::Antigravity {
        let event: Antigravity = serde_json::from_str(input).ok()?;
        translated = event.translate()?.to_string();
        input = &translated;
    } else if host == Host::Cursor {
        let event: Cursor = serde_json::from_str(input).ok()?;
        translated = event.translate()?.to_string();
        input = &translated;
    }
    let hook: Hook<'_> = serde_json::from_str(input).ok()?;
    if hook.cursor_version.is_some() {
        return None;
    }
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
        at: event_counter,
        event,
        session_id: hook.session_id,
        entrypoint: EntryPoint::Unknown,
        host,
        agent_id: hook.agent_id,
        tool,
        notification_type,
        project: hook
            .cwd
            .as_deref()
            .and_then(|path| {
                path.trim_end_matches(['/', '\\'])
                    .rsplit(['/', '\\'])
                    .next()
            })
            .filter(|name| valid_project(name)),
        provider: hook
            .provider
            .filter(|name| host == Host::Omp && valid_provider(name)),
        model: hook
            .model
            .filter(|name| hook.agent_id.is_none() && valid_model(name)),
        failure: matches!(event, Event::StopFailure).then(|| {
            match hook
                .error
                .as_ref()
                .and_then(|e| e.as_str().or_else(|| e.get("type")?.as_str()))
            {
                Some("rate_limit" | "rate_limit_error") => Failure::RateLimit,
                Some("authentication_error" | "authentication_failed") => Failure::Authentication,
                Some("billing_error") => Failure::Billing,
                Some("server_error" | "overloaded_error") => Failure::Server,
                _ => Failure::Other,
            }
        }),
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
    pub host: Host,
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

/// Something worth announcing, raised once when a session changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionNotice {
    Permission {
        session: u64,
        tool: Option<ClaudeTool>,
    },
    /// Only work longer than the configured minimum is announced (default: 30 seconds).
    Done {
        session: u64,
        seconds: u64,
    },
    Failed {
        session: u64,
    },
}

const SHORT_WORK: Duration = Duration::from_secs(30);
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
    helper_at: u64,
    request: Option<Request>,
}

struct Session {
    host: Host,
    id: Box<str>,
    project: Option<Box<str>>,
    provider: Option<Box<str>>,
    model: Option<Box<str>>,
    failure: Option<Failure>,
    fallback: bool,
    number: u64,
    status: ClaudeStatus,
    tool: Option<ClaudeTool>,
    order: u64,
    started: Option<Instant>,
    last_event: Instant,
    helper_at: u64,
    turn_at: u64,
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

    fn requests(&self) -> usize {
        self.agents.iter().filter(|a| a.request.is_some()).count()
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
                helper_at: m.at,
                request: None,
            });
            self.agents.last_mut().unwrap()
        };
        if m.at < agent.helper_at {
            return false;
        }
        agent.helper_at = m.at;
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
            host: self.host,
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
    host: Host,
    id: Box<str>,
    ended_at: u64,
}

#[derive(Default)]
pub struct ClaudeSessions {
    sessions: Vec<Session>,
    ended: VecDeque<EndedSession>,
    sequence: u64,
    overflow: bool,
    notices: Vec<SessionNotice>,
    minimum: Option<Duration>,
}

/// Identifies the host only after validating the entire passive event.
pub fn hook_message_host(bytes: &[u8]) -> Option<Host> {
    Some(decode(bytes)?.host)
}

fn decode(bytes: &[u8]) -> Option<Message<'_>> {
    let line = bytes.strip_suffix(b"\n")?;
    if bytes.len() > MAX_EVENT_BYTES || line.contains(&b'\n') || line.contains(&b'\r') {
        return None;
    }
    let m = serde_json::from_slice::<Message<'_>>(line).ok()?;
    (m.v == 1
        && valid_id(m.session_id)
        && valid_source(m.event, m.agent_id)
        && m.project.is_none_or(valid_project)
        && m.provider.is_none_or(valid_provider)
        && m.model
            .is_none_or(|model| m.agent_id.is_none() && valid_model(model))
        && (m.failure.is_none() || matches!(m.event, Event::StopFailure))
        && m.notification_type.is_some() == matches!(m.event, Event::Notification)
        && matches!(
            (&m.event, m.tool),
            (_, None)
                | (Event::PermissionRequest, _)
                | (Event::PreToolUse, Some(ClaudeTool::AskUserQuestion))
        ))
    .then_some(m)
}

impl ClaudeSessions {
    pub fn set_done_minimum(&mut self, seconds: u64) {
        self.minimum = Some(Duration::from_secs(seconds));
    }

    /// The ID of a Claude Code session, which also names its transcript.
    pub fn session_id(&self, number: u64) -> Option<&str> {
        self.sessions
            .iter()
            .find(|s| s.number == number && s.host == Host::Claude)
            .map(|s| s.id.as_ref())
    }

    pub fn host(&self, number: u64) -> Host {
        self.sessions
            .iter()
            .find(|s| s.number == number)
            .map_or(Host::Claude, |s| s.host)
    }

    /// Forgets the sessions of agents that are no longer connected.
    pub fn keep(&mut self, links: Links) {
        self.sessions.retain(|s| links.has(s.host));
        self.ended.retain(|s| links.has(s.host));
        self.overflow = false;
    }

    /// Ends the sessions of agents that closed without reporting it.
    pub fn exit(&mut self, hosts: Links) {
        while let Some(index) = self.sessions.iter().position(|s| hosts.has(s.host)) {
            let session = &self.sessions[index];
            let (host, id) = (session.host, session.id.clone());
            let at = session.helper_at.max(session.turn_at);
            self.end(Some(index), (host, &id), at);
        }
    }

    pub fn project(&self, number: u64) -> Option<&str> {
        self.sessions
            .iter()
            .find(|s| s.number == number)?
            .project
            .as_deref()
    }

    /// Whose model an Oh My Pi session uses.
    pub fn provider(&self, number: u64) -> Option<&str> {
        self.sessions
            .iter()
            .find(|s| s.number == number)?
            .provider
            .as_deref()
    }

    /// The model last reported by the parent session.
    pub fn model(&self, number: u64) -> Option<&str> {
        self.sessions
            .iter()
            .find(|s| s.number == number)?
            .model
            .as_deref()
    }

    pub fn failure(&self, number: u64) -> Option<&'static str> {
        self.sessions
            .iter()
            .find(|s| s.number == number)?
            .failure
            .map(Failure::label)
    }

    /// In the priority order established by the most recent snapshot.
    pub fn rows(&self, now: Instant) -> impl Iterator<Item = ClaudeRow> + '_ {
        self.sessions.iter().map(move |s| s.row(now))
    }

    /// Returns the announcements raised since the previous call, oldest first.
    pub fn take_notices(&mut self) -> Vec<SessionNotice> {
        std::mem::take(&mut self.notices)
    }

    #[must_use]
    pub fn is_waiting(&self, number: u64) -> bool {
        self.sessions
            .iter()
            .any(|s| s.number == number && s.status() == ClaudeStatus::Waiting)
    }

    fn notify(&mut self, notice: SessionNotice) {
        if self.notices.len() == SESSION_LIMIT {
            self.notices.remove(0);
        }
        self.notices.push(notice);
    }

    // Keep only the ID and closing boundary. Even an end received before the
    // first visible event must prevent a delayed hook from creating a row.
    fn end(&mut self, index: Option<usize>, (host, id): (Host, &str), at: u64) -> bool {
        let id = if let Some(index) = index {
            self.sessions.remove(index).id
        } else if let Some(closed) = self
            .ended
            .iter_mut()
            .find(|s| s.host == host && s.id.as_ref() == id)
        {
            closed.ended_at = closed.ended_at.max(at);
            return false;
        } else {
            id.into()
        };
        if self.ended.len() == SESSION_LIMIT {
            self.ended.pop_front();
        }
        self.ended.push_back(EndedSession {
            host,
            id,
            ended_at: at,
        });
        index.is_some()
    }

    /// Event counters reject older deliveries within one session. Receiver
    /// order breaks ties and sets queue priority; only `now` drives durations.
    pub fn receive(&mut self, bytes: &[u8], now: Instant) -> bool {
        let Some(m) = decode(bytes) else {
            return false;
        };
        let index = self
            .sessions
            .iter()
            .position(|s| s.host == m.host && s.id.as_ref() == m.session_id);
        let new_turn = match m.event {
            Event::UserPromptSubmit => true,
            Event::Invocation => index.is_none_or(|i| {
                let status = self.sessions[i].status;
                !matches!(status, ClaudeStatus::Working | ClaudeStatus::Waiting)
            }),
            _ => false,
        };
        let resets_children = new_turn || matches!(m.event, Event::Interrupt);
        if let (Some(index), Some(agent)) = (index, m.agent_id) {
            let session = &mut self.sessions[index];
            if m.at < session.turn_at {
                return false;
            }
            self.sequence += 1;
            session.expire(now);
            let before = session.requests();
            // A fallback notification already announced this dialog.
            let announced = session.fallback;
            let changed = session.receive_child(agent, &m, self.sequence, now);
            if announced && session.requests() > before {
                session.fallback = false;
                session.status = ClaudeStatus::Working;
                session.started.get_or_insert(now);
                session.last_event = now;
                if let Some(request) = session
                    .agents
                    .iter_mut()
                    .find(|a| a.id.as_ref() == agent)
                    .and_then(|a| a.request.as_mut())
                {
                    request.order = session.order;
                }
            }
            if session.requests() > before && !announced {
                let notice = SessionNotice::Permission {
                    session: session.number,
                    tool: m.tool,
                };
                self.notify(notice);
            }
            return changed;
        }
        if matches!(m.event, Event::ModelChanged) {
            if m.host != Host::Omp {
                return false;
            }
            let Some(index) = index else {
                return false;
            };
            let session = &mut self.sessions[index];
            if m.at < session.helper_at {
                return false;
            }
            let previous = session.status();
            session.expire(now);
            let mut changed = previous != session.status();
            if let Some(provider) = m.provider
                && session.provider.as_deref() != Some(provider)
            {
                session.provider = Some(provider.into());
                changed = true;
            }
            if let Some(model) = m.model
                && session.model.as_deref() != Some(model)
            {
                session.model = Some(model.into());
                changed = true;
            }
            session.helper_at = m.at;
            return changed;
        }
        if let Some(index) = index {
            let session = &self.sessions[index];
            if m.at < session.helper_at {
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
            Event::SessionEnd => return self.end(index, (m.host, m.session_id), m.at),
            // The first event seen from a session can come from its subagent.
            Event::SubagentStop | Event::ModelChanged => return false,
            _ if m.agent_id.is_some() => ClaudeStatus::Working,
            Event::PermissionRequest | Event::Notification => ClaudeStatus::Waiting,
            Event::PreToolUse if m.tool.is_some() => ClaudeStatus::Waiting,
            Event::UserPromptSubmit
            | Event::Invocation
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
                .position(|s| s.host == m.host && s.id.as_ref() == m.session_id)
        } else {
            None
        };
        if let Some(i) = closed
            && (!new_turn || m.at <= self.ended[i].ended_at)
        {
            return false;
        }
        self.sequence += 1;
        if let Some(index) = index {
            let session = &mut self.sessions[index];
            let previous = session.status();
            session.expire(now);
            let mut metadata_changed = false;
            if let Some(project) = m.project
                && session.project.as_deref() != Some(project)
            {
                session.project = Some(project.into());
            }
            if let Some(provider) = m.provider
                && session.provider.as_deref() != Some(provider)
            {
                session.provider = Some(provider.into());
                metadata_changed = true;
            }
            if let Some(model) = m.model
                && session.model.as_deref() != Some(model)
            {
                session.model = Some(model.into());
                metadata_changed = true;
            }
            // The host reports a subagent's dialog without its ID. The request is
            // already on the card and must be resolved by that subagent alone.
            if matches!(m.event, Event::Notification)
                && session.agents.iter().any(|agent| agent.request.is_some())
            {
                return false;
            }
            // Ignore delayed child hooks from before this turn boundary.
            if resets_children {
                session.turn_at = m.at;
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
                session.helper_at = m.at;
                session.fallback = false;
                if status == ClaudeStatus::Waiting && session.tool.is_none() && m.tool.is_some() {
                    session.tool = m.tool;
                    return true;
                }
                if status == ClaudeStatus::Working {
                    session.last_event = now;
                }
                return metadata_changed || previous != session.status();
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
            let number = session.number;
            let notice = match status {
                ClaudeStatus::Waiting if session.status != status => {
                    Some(SessionNotice::Permission {
                        session: number,
                        tool: m.tool,
                    })
                }
                ClaudeStatus::Done => session
                    .started
                    .map(|start| now.duration_since(start))
                    .filter(|&worked| worked > self.minimum.unwrap_or(SHORT_WORK))
                    .map(|worked| SessionNotice::Done {
                        session: number,
                        seconds: worked.as_secs(),
                    }),
                ClaudeStatus::Failed => Some(SessionNotice::Failed { session: number }),
                _ => None,
            };
            session.status = status;
            session.helper_at = m.at;
            session.fallback = matches!(m.event, Event::Notification);
            session.failure = m.failure;
            session.tool = m.tool;
            session.last_event = now;
            session.order = self.sequence;
            if let Some(notice) = notice {
                self.notify(notice);
            }
        } else if self.sessions.len() < SESSION_LIMIT {
            let id = match closed {
                Some(i) => self.ended.remove(i).unwrap().id,
                None => m.session_id.into(),
            };
            let mut session = Session {
                host: m.host,
                id,
                project: m.project.map(Into::into),
                provider: m.provider.map(Into::into),
                model: m.model.map(Into::into),
                failure: m.failure,
                fallback: matches!(m.event, Event::Notification),
                number: self.sequence,
                status,
                tool: m.agent_id.is_none().then_some(m.tool).flatten(),
                order: self.sequence,
                started: (status == ClaudeStatus::Working).then_some(now),
                last_event: now,
                helper_at: m.at,
                turn_at: if resets_children { m.at } else { 0 },
                agents: Vec::new(),
            };
            if let Some(agent) = m.agent_id {
                session.helper_at = 0;
                session.receive_child(agent, &m, self.sequence, now);
            }
            let notice = match session.status() {
                ClaudeStatus::Waiting => Some(SessionNotice::Permission {
                    session: session.number,
                    tool: m.tool,
                }),
                ClaudeStatus::Failed => Some(SessionNotice::Failed {
                    session: session.number,
                }),
                _ => None,
            };
            self.sessions.push(session);
            if let Some(notice) = notice {
                self.notify(notice);
            }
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
        let encoded = encode_hook(Host::Claude, input.as_bytes(), 42).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "v": 1, "at": 42, "event": "PermissionRequest",
                "session_id": "demo-a", "entrypoint": "unknown", "tool": "Bash", "project": "demo"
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
            let bytes = encode_hook(Host::Claude, line.as_bytes(), 42)?;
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
        encode_hook(Host::Claude, json.as_bytes(), at).unwrap()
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
        let fixture =
            |i| encode_hook(Host::Claude, INPUT.lines().nth(i).unwrap().as_bytes(), 0).unwrap();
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
            encode_hook(Host::Claude, raw, 0).unwrap(),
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
    fn cursor_is_never_mistaken_for_claude_code() {
        let input = br#"{"hook_event_name":"UserPromptSubmit","session_id":"a","conversation_id":"a","cursor_version":"3.1"}"#;
        assert!(encode_hook(Host::Claude, input, 1).is_none());
        let input = br#"{"hook_event_name":"beforeSubmitPrompt","conversation_id":"a","cursor_version":"3.1","prompt":"secret"}"#;
        let bytes = encode_hook(Host::Cursor, input, 1).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("secret"));
        let mut sessions = ClaudeSessions::default();
        assert!(sessions.receive(&bytes, Instant::now()));
        assert_eq!(sessions.host(1), Host::Cursor);
    }

    #[test]
    fn an_exited_agent_leaves_until_its_next_prompt() {
        let now = Instant::now();
        let mut sessions = ClaudeSessions::default();
        let send = |sessions: &mut ClaudeSessions, host, event: &str, at| {
            let input = format!(r#"{{"hook_event_name":"{event}","session_id":"a"}}"#);
            sessions.receive(&encode_hook(host, input.as_bytes(), at).unwrap(), now)
        };
        send(&mut sessions, Host::Codex, "UserPromptSubmit", 10);
        send(&mut sessions, Host::Codex, "Interrupt", 20);
        send(&mut sessions, Host::Omp, "Invocation", 15);
        sessions.exit(Links {
            codex: true,
            ..Links::default()
        });
        let left = sessions.snapshot(now, 0);
        assert_eq!(left.total, 1);
        assert_eq!(left.compact.unwrap().host, Host::Omp);
        // A hook that was still on its way does not bring the session back.
        assert!(!send(&mut sessions, Host::Codex, "PostToolUse", 21));
        assert!(send(&mut sessions, Host::Codex, "UserPromptSubmit", 30));
        assert_eq!(sessions.snapshot(now, 0).total, 2);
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
        encode_hook(Host::Claude, json.as_bytes(), at).unwrap()
    }

    #[test]
    fn resolving_child_after_fallback_clears_the_card_and_respects_custom_minimum() {
        let mut sessions = ClaudeSessions::default();
        let now = Instant::now();
        sessions.set_done_minimum(1);
        sessions.receive(&timed_event("Notification", "a", 1), now);
        sessions.receive(&child("PermissionRequest", "Bash", "x", 2), now);
        assert_eq!(sessions.take_notices().len(), 1);
        sessions.receive(&child("PostToolUse", "Bash", "x", 3), now);
        assert_eq!(sessions.snapshot(now, 0).waiting, 0);
        sessions.receive(&timed_event("Stop", "a", 4), now + Duration::from_secs(2));
        assert_eq!(
            sessions.take_notices(),
            [SessionNotice::Done {
                session: 1,
                seconds: 2
            }]
        );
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
    fn delayed_child_requests_cannot_cross_turn_boundaries() {
        let now = Instant::now();
        let mut sessions = ClaudeSessions::default();
        assert!(sessions.receive(&timed_event("UserPromptSubmit", "a", 10), now));
        assert!(sessions.receive(&child("PermissionRequest", "Write", "x", 20), now));

        assert!(sessions.receive(&timed_event("Interrupt", "a", 40), now));
        let interrupted = sessions.snapshot(now, 0);
        assert_eq!(interrupted.waiting, 0);
        assert_eq!(interrupted.rows[0].unwrap().status, ClaudeStatus::Idle);
        assert!(!sessions.receive(&child("PermissionRequest", "Write", "x", 30), now));
        assert!(!sessions.receive(&child("PermissionRequest", "Write", "y", 35), now));
        assert_eq!(sessions.snapshot(now, 0), interrupted);

        assert!(sessions.receive(&timed_event("UserPromptSubmit", "a", 60), now));
        sessions.receive(&timed_event("PostToolUse", "a", 80), now);
        assert!(!sessions.receive(&child("PermissionRequest", "Write", "y", 50), now));
        assert_eq!(sessions.snapshot(now, 0).waiting, 0);
        // Within a turn, parent tool activity does not invalidate a child's request.
        assert!(sessions.receive(&child("PermissionRequest", "Write", "y", 70), now));
        let active = sessions.snapshot(now, 0);
        assert_eq!((active.total, active.waiting), (1, 1));
        assert_eq!(active.compact.unwrap().tool, Some(ClaudeTool::Write));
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
            assert!(encode_hook(Host::Claude, invalid.as_bytes(), 0).is_none());
        }
    }

    #[test]
    fn agents_with_the_same_session_id_stay_apart() {
        let mut sessions = ClaudeSessions::default();
        let now = Instant::now();
        let mut send = |host, name: &str, at| {
            let json = format!(r#"{{"hook_event_name":"{name}","session_id":"a"}}"#);
            let bytes = encode_hook(host, json.as_bytes(), at).unwrap();
            sessions.receive(&bytes, now + Duration::from_secs(at));
        };
        send(Host::Claude, "UserPromptSubmit", 1);
        send(Host::Omp, "Invocation", 2);
        // The agent calls the model again within one turn.
        send(Host::Omp, "Invocation", 9);
        send(Host::Claude, "SessionEnd", 10);
        let row = |sessions: &mut ClaudeSessions, at| {
            sessions
                .snapshot(now + Duration::from_secs(at), 0)
                .compact
                .unwrap()
        };
        let work = row(&mut sessions, 12);
        assert_eq!((work.host, work.elapsed_seconds), (Host::Omp, Some(10)));
        assert_eq!(sessions.host(work.number), Host::Omp);
        assert_eq!(sessions.session_id(work.number), None);

        let mut send = |name: &str, at| {
            let json = format!(r#"{{"hook_event_name":"{name}","session_id":"a"}}"#);
            let bytes = encode_hook(Host::Omp, json.as_bytes(), at).unwrap();
            sessions.receive(&bytes, now + Duration::from_secs(at));
        };
        send("Stop", 20);
        send("Invocation", 30);
        assert_eq!(row(&mut sessions, 33).elapsed_seconds, Some(3));
        sessions.keep(Links {
            claude: true,
            ..Links::default()
        });
        assert_eq!(sessions.snapshot(now, 0).total, 0);
    }

    #[test]
    fn omp_model_changes_do_not_extend_activity() {
        let mut sessions = ClaudeSessions::default();
        let now = Instant::now();
        let first = encode_hook(
            Host::Omp,
            br#"{"hook_event_name":"Invocation","session_id":"pi-session","provider":"openai","model":"gpt-5.4"}"#,
            1,
        )
        .unwrap();
        assert!(sessions.receive(&first, now));
        let number = sessions.snapshot(now, 0).compact.unwrap().number;
        assert_eq!(sessions.provider(number), Some("openai"));
        assert_eq!(sessions.model(number), Some("gpt-5.4"));

        let changed_at = now + WORK_TIMEOUT + Duration::from_secs(1);
        let changed = encode_hook(
            Host::Omp,
            br#"{"hook_event_name":"ModelChanged","session_id":"pi-session","provider":"openai","model":"gpt-5.4-codex"}"#,
            2,
        )
        .unwrap();
        assert!(sessions.receive(&changed, changed_at));
        assert_eq!(sessions.model(number), Some("gpt-5.4-codex"));
        assert_eq!(
            sessions.rows(changed_at).next().unwrap().status,
            ClaudeStatus::Idle
        );
    }

    #[test]
    fn model_metadata_is_attributed_to_the_parent_host_session() {
        let now = Instant::now();
        for (host, input, expected) in [
            (
                Host::Codex,
                r#"{"hook_event_name":"UserPromptSubmit","session_id":"s","model":"gpt-5.4","prompt":"private"}"#,
                "gpt-5.4",
            ),
            (
                Host::Antigravity,
                r#"{"hookEventName":"PreInvocation","conversationId":"s","modelName":"gemini-3.6-flash-medium","lastUserInput":"private"}"#,
                "gemini-3.6-flash-medium",
            ),
        ] {
            let mut sessions = ClaudeSessions::default();
            let bytes = encode_hook(host, input.as_bytes(), 1).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("private"));
            assert!(sessions.receive(&bytes, now));
            let row = sessions.snapshot(now, 0).compact.unwrap();
            assert_eq!(row.host, host);
            assert_eq!(sessions.model(row.number), Some(expected));
            if host == Host::Antigravity {
                let child = br#"{"hookEventName":"PreInvocation","conversationId":"child","rootConversationId":"s","modelName":"gemini-child"}"#;
                let bytes = encode_hook(host, child, 2).unwrap();
                sessions.receive(&bytes, now);
                assert_eq!(sessions.model(row.number), Some(expected));
            }
        }
    }

    #[test]
    fn invalid_omp_model_id_is_omitted() {
        let bytes = encode_hook(
            Host::Omp,
            br#"{"hook_event_name":"Invocation","session_id":"pi-session","model":"gpt-5.4?bad"}"#,
            1,
        )
        .unwrap();
        let message: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert!(message.get("model").is_none());
    }
}
