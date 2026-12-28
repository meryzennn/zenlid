use crate::{
    media::{MediaCommand, MediaSnapshot},
    quota::{QuotaCommand, QuotaUpdate},
    render::Page,
    runtime::{Change, Command, Diagnostics, Runtime, unix_now},
    transcripts::UsageSnapshot,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use zenlid_core::{
    CARD_TRANSITION_MS, ClaudeRow, ClaudeSessions, ClaudeSnapshot, ClaudeStatus, LimitAlertKind,
    LimitWindow, Meter, NotchMode, Notice, NoticeQueue, SessionNotice, card_frame, config::Config,
};
use zenlid_hook::pipe::LiveEvent;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    Open(Option<u64>),
    Banner(u64),
    Pin(u64),
    Select(u64),
    List(i32),
    Refresh,
    Settings,
    Player(u64, Control),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Shuffle,
    Previous,
    Toggle,
    Next,
    Repeat,
    Mute,
    Cycle,
    Seek,
}

/// Transport buttons with their horizontal centers.
pub const TRANSPORT: [(Control, f32); 5] = [
    (Control::Shuffle, 134.0),
    (Control::Previous, 202.0),
    (Control::Toggle, 270.0),
    (Control::Next, 338.0),
    (Control::Repeat, 406.0),
];
const TRANSPORT_Y: std::ops::Range<f32> = 171.0..215.0;
pub const TIMELINE: std::ops::Range<f32> = 74.0..458.0;
pub const LIST_TOP: f32 = 221.0;
pub const ROW: f32 = 29.0;
pub const BANNER: f32 = 40.0;
pub const SLIDE: Duration = Duration::from_millis(200);
const ENTER: Duration = Duration::from_millis(180);
const REVEAL: Duration = Duration::from_millis(500);
const HOVER: Duration = Duration::from_millis(120);

/// Short transitions in the live view. Each start is cleared once its time is over, so
/// nothing keeps the frame clock running afterwards.
#[derive(Default)]
pub struct Effects {
    enabled: bool,
    enter: Option<Instant>,
    reveal: Option<Instant>,
    track: Option<Instant>,
    cover: Option<Instant>,
    banner: Option<Instant>,
    hot: Option<Action>,
    heating: Option<Instant>,
    cooling: Option<(Action, Instant)>,
}

/// Decelerating progress, or 1 when nothing is running.
fn eased(start: Option<Instant>, length: Duration, now: Instant) -> f32 {
    start.map_or(1.0, |start| {
        let t = now.saturating_duration_since(start).as_secs_f32() / length.as_secs_f32();
        1.0 - (1.0 - t.min(1.0)).powi(3)
    })
}

impl Effects {
    fn begin(&self, now: Instant) -> Option<Instant> {
        self.enabled.then_some(now)
    }
    /// Fade in the content of a new shape, and fill the meters of a panel.
    pub fn enter(&mut self, now: Instant, animate: bool, panel: bool) {
        self.enabled = animate;
        self.enter = self.begin(now);
        self.reveal = self.enter.filter(|_| panel);
    }
    pub fn reveal_meters(&mut self, now: Instant) {
        self.reveal = self.begin(now);
    }
    /// Returns whether the control under the pointer changed.
    pub fn point_at(&mut self, target: Option<Action>, now: Instant) -> bool {
        if self.hot == target {
            return false;
        }
        self.cooling = self.hot.take().zip(self.begin(now));
        self.hot = target;
        self.heating = target.and(self.begin(now));
        true
    }
    fn stop(&mut self) {
        *self = Self {
            enabled: self.enabled,
            ..Self::default()
        };
    }
    pub fn active(&self) -> bool {
        [
            self.enter,
            self.reveal,
            self.track,
            self.cover,
            self.banner,
            self.heating,
            self.cooling.map(|(_, at)| at),
        ]
        .iter()
        .any(Option::is_some)
    }
    pub fn settle(&mut self, now: Instant) {
        for (start, length) in [
            (&mut self.enter, ENTER),
            (&mut self.reveal, REVEAL),
            (&mut self.track, ENTER),
            (&mut self.cover, ENTER),
            (&mut self.banner, SLIDE),
            (&mut self.heating, HOVER),
        ] {
            start.take_if(|at| now.saturating_duration_since(*at) >= length);
        }
        self.cooling
            .take_if(|(_, at)| now.saturating_duration_since(*at) >= HOVER);
    }
    pub fn entered(&self, now: Instant) -> f32 {
        eased(self.enter, ENTER, now)
    }
    pub fn revealed(&self, now: Instant) -> f32 {
        eased(self.reveal, REVEAL, now)
    }
    pub fn track(&self, now: Instant) -> f32 {
        eased(self.track, ENTER, now)
    }
    pub fn cover(&self, now: Instant) -> f32 {
        eased(self.cover, ENTER, now)
    }
    /// How strongly a control is highlighted, from 0 to 1.
    pub fn hover(&self, action: Action, now: Instant) -> f32 {
        if self.hot == Some(action) {
            eased(self.heating, HOVER, now)
        } else if let Some((_, at)) = self.cooling.filter(|(old, _)| *old == action) {
            1.0 - eased(Some(at), HOVER, now)
        } else {
            0.0
        }
    }
}

#[derive(Default)]
pub struct Dashboard {
    pub runtime: Option<Runtime>,
    pub config: Config,
    pub connected: bool,
    pub status: &'static str,
    pub sessions: ClaudeSessions,
    pub snapshot: ClaudeSnapshot,
    pub rows: Vec<ClaudeRow>,
    pub front: Option<u64>,
    pub pin: Option<u64>,
    pub offset: usize,
    pub hover: Option<usize>,
    pub notice: Option<Notice>,
    pub banner_id: u64,
    pub usage: UsageSnapshot,
    pub limits: QuotaUpdate,
    pub audio: MediaSnapshot,
    /// Recent loudness, newest first.
    pub levels: [f32; 3],
    pub seek: Option<f64>,
    pub paused: Option<Instant>,
    pub slide: Option<(Page, Instant)>,
    pub rotation: Option<(u64, Instant)>,
    pub readable: Option<u64>,
    pub fx: Effects,
    queue: NoticeQueue,
    diagnostics: Diagnostics,
    selection: (Option<u64>, Option<i64>),
    working: bool,
    next_rotation: Option<Instant>,
    next_tick: Option<Instant>,
    heartbeat: Option<Instant>,
}

fn enabled(config: &Config, notice: &Notice) -> bool {
    let n = &config.claude.notify;
    match notice {
        Notice::Session(SessionNotice::Permission { .. }) => n.permission,
        Notice::Session(SessionNotice::Done { .. }) => n.done,
        Notice::Session(SessionNotice::Failed { .. }) => n.failed,
        Notice::Limit(a) if a.kind == LimitAlertKind::Reset => n.reset,
        Notice::Limit(_) => n.limit,
    }
}

impl Dashboard {
    pub fn benchmark(working: bool, panel: bool) -> Self {
        let mut d = Self {
            connected: true,
            ..Self::default()
        };
        if working || panel {
            let now = Instant::now();
            for id in 1..=if panel { 6 } else { 1 } {
                let bytes = format!(
                    "{{\"v\":1,\"at\":1,\"event\":\"UserPromptSubmit\",\"session_id\":\"fixture{id}\",\"entrypoint\":\"unknown\"}}\n"
                );
                d.sessions.receive(bytes.as_bytes(), now);
            }
            d.heartbeat = Some(now + Duration::from_secs(900));
            d.project(now);
            d.next_tick = Some(now + Duration::from_secs(1));
        }
        d
    }

    pub fn send(&self, command: Command) {
        if let Some(r) = &self.runtime {
            r.send(command);
        }
    }
    pub fn pill(&self) -> bool {
        self.config.display.style == "pill"
    }
    pub fn page_enabled(&self, page: Page) -> bool {
        let (id, on) = match page {
            Page::Agents => ("agents", self.config.agents.enabled),
            Page::Music => ("music", self.config.audio.enabled),
        };
        on && !self.config.tabs.hidden.iter().any(|s| s == id)
    }
    pub fn tabs(&self) -> impl Iterator<Item = Page> + '_ {
        let mut pages = [Page::Agents, Page::Music];
        if self
            .config
            .tabs
            .order
            .iter()
            .find(|s| matches!(s.as_str(), "music" | "agents"))
            .is_some_and(|s| s == "music")
        {
            pages.reverse();
        }
        pages.into_iter().filter(|p| self.page_enabled(*p))
    }
    pub fn page(&self, page: Page) -> Page {
        if self.page_enabled(page) {
            page
        } else {
            self.tabs().next().unwrap_or(Page::Agents)
        }
    }
    pub fn panel(&self, page: Page) -> NotchMode {
        if !self.page_enabled(page) {
            return NotchMode::ExpandedEmpty;
        }
        let height = match page {
            Page::Agents if !self.connected => return NotchMode::ExpandedEmpty,
            Page::Agents => 304.0 + self.visible_rows() as f32 * ROW,
            Page::Music if self.audio.app.is_empty() => 234.0,
            Page::Music => 280.0,
        };
        NotchMode::Panel((height + self.top()) as u16)
    }
    pub fn banner(&self) -> bool {
        self.notice.is_some() && self.paused.is_none()
    }
    /// Space that a waiting notice takes above the page.
    pub fn top(&self) -> f32 {
        if self.banner() { BANNER } else { 0.0 }
    }
    pub fn moving_top(&self, now: Instant) -> f32 {
        let t = eased(self.fx.banner, SLIDE, now);
        BANNER * if self.banner() { t } else { 1.0 - t }
    }
    /// Rows that fit below the meters without exceeding the tallest panel.
    pub fn visible_rows(&self) -> usize {
        self.list_count().min(if self.banner() { 2 } else { 4 })
    }
    /// Left edge and width of the tab bar.
    pub fn nav(&self) -> (f32, f32) {
        let width = 54.0 + 40.0 * self.tabs().count() as f32;
        (270.0 - width / 2.0, width)
    }
    pub fn over_volume(&self, page: Page, x: f32, y: f32) -> bool {
        page == Page::Music && x >= 456.0 && TRANSPORT_Y.contains(&(y - self.top()))
    }
    pub fn over_list(&self, page: Page, y: f32) -> bool {
        page == Page::Agents
            && (LIST_TOP..LIST_TOP + self.visible_rows() as f32 * ROW).contains(&(y - self.top()))
    }
    pub fn meter(&self, window: &LimitWindow) -> Option<&Meter> {
        self.limits.meters.iter().find(|m| m.window == *window)
    }
    pub fn row(&self, id: u64) -> Option<ClaudeRow> {
        self.rows.iter().find(|r| r.number == id).copied()
    }
    pub fn selected(&self) -> Option<ClaudeRow> {
        self.front.and_then(|id| self.row(id))
    }
    pub fn label(&self, id: u64) -> String {
        if self.config.agents.show_project_names
            && let Some(name) = self.sessions.project(id)
        {
            return format!("#{id} · {name}");
        }
        format!("Session {id}")
    }
    pub fn others(&self) -> impl Iterator<Item = &ClaudeRow> {
        self.rows.iter().filter(|r| Some(r.number) != self.front)
    }
    pub fn scopes(&self) -> impl Iterator<Item = &Meter> {
        self.limits
            .meters
            .iter()
            .filter(|m| matches!(m.window, LimitWindow::WeeklyScoped { .. }))
    }
    pub fn list_count(&self) -> usize {
        self.others().count() + self.scopes().count()
    }
    pub fn list_step(&mut self, steps: i32) {
        self.offset = self
            .offset
            .saturating_add_signed(steps as isize)
            .min(self.list_count() - self.visible_rows());
    }
    pub fn working_rows(&self) -> impl Iterator<Item = &ClaudeRow> {
        self.rows
            .iter()
            .filter(|r| r.status == ClaudeStatus::Working)
    }
    pub fn working(&self) -> bool {
        self.selected()
            .is_some_and(|r| r.status == ClaudeStatus::Working)
    }
    pub fn frame(&self, now: Instant) -> (Option<u64>, zenlid_core::CardFrame) {
        let ms = self.rotation.map_or(CARD_TRANSITION_MS, |(_, start)| {
            (now.saturating_duration_since(start).as_millis() as u64 * CARD_TRANSITION_MS
                / u64::from(self.config.agents.transition_ms.max(1)))
            .min(CARD_TRANSITION_MS)
        });
        let frame = card_frame(ms);
        let id = if frame.incoming {
            self.front
        } else {
            self.rotation.map(|r| r.0)
        };
        (id, frame)
    }
    pub fn step(&mut self, steps: i32, now: Instant, animate: bool) {
        if self.pin.is_some() || self.snapshot.waiting != 0 {
            return;
        }
        let count = self.working_rows().count();
        if count < 2 {
            return;
        }
        let index = self
            .working_rows()
            .position(|r| Some(r.number) == self.front)
            .unwrap_or(0);
        let next = (index as i32 + steps).rem_euclid(count as i32) as usize;
        let id = self.working_rows().nth(next).map(|r| r.number);
        self.rotation = self
            .front
            .filter(|_| animate && id != self.front)
            .map(|old| (old, now));
        self.front = id;
        self.next_rotation = None;
    }
    pub fn select(&mut self, id: u64, pin: bool) {
        if self.row(id).is_none() {
            return;
        }
        self.pin = if pin && self.pin != Some(id) {
            Some(id)
        } else {
            None
        };
        self.front = Some(id);
        self.rotation = None;
        self.offset = 0;
    }
    fn project(&mut self, now: Instant) {
        self.snapshot = self.sessions.snapshot(now, 0);
        self.rows.clear();
        self.rows.extend(self.sessions.rows(now));
        self.pin = self.pin.filter(|id| self.row(*id).is_some());
        let first = self.snapshot.compact.map(|r| r.number);
        if self.snapshot.waiting > 0 {
            self.front = first;
            self.rotation = None;
        } else if let Some(id) = self.pin.filter(|id| {
            self.row(*id).is_some_and(|r| {
                !matches!(r.status, ClaudeStatus::Done | ClaudeStatus::Failed) || first == Some(*id)
            })
        }) {
            self.front = Some(id);
        } else if self
            .selected()
            .is_none_or(|r| r.status != ClaudeStatus::Working)
        {
            self.front = first;
        }
        if !self.working()
            || self.rotation.is_some_and(|(id, _)| {
                self.row(id)
                    .is_none_or(|r| r.status != ClaudeStatus::Working)
            })
        {
            self.rotation = None;
        }
        self.list_step(0);
    }
    fn notify(&mut self, notice: Notice, visible: bool) {
        if !enabled(&self.config, &notice) {
            return;
        }
        if visible && self.paused.is_none() && self.config.general.sounds {
            self.send(Command::Sound);
        }
        if (visible && self.paused.is_none())
            || matches!(notice, Notice::Session(SessionNotice::Permission { .. }))
        {
            self.queue.push(notice);
        }
    }
    pub fn drain(&mut self, visible: bool) -> bool {
        let mut changed = false;
        let mut diagnostics = false;
        while let Some(change) = self
            .runtime
            .as_ref()
            .and_then(|r| r.changes.try_recv().ok())
        {
            match change {
                Change::Config(config, online, status) => {
                    if self.config.claude.cli_path != config.claude.cli_path
                        || self.config.claude.statusline_fallback
                            != config.claude.statusline_fallback
                    {
                        self.limits = QuotaUpdate::default();
                        self.queue.retain(|n| !matches!(n, Notice::Limit(_)));
                    }
                    if self.connected != online {
                        self.sessions = ClaudeSessions::default();
                        self.queue = NoticeQueue::default();
                        self.notice = None;
                        self.limits = QuotaUpdate::default();
                        self.usage = UsageSnapshot::default();
                        self.selection = (None, None);
                        self.diagnostics = Diagnostics::default();
                        diagnostics = true;
                    }
                    if self.config.audio != config.audio {
                        self.levels = [0.0; 3];
                        self.audio = MediaSnapshot::default();
                        self.seek = None;
                    }
                    self.config = *config;
                    self.connected = online;
                    self.status = status;
                    self.sessions
                        .set_done_minimum(self.config.claude.done_min_seconds);
                    self.queue.retain(|n| enabled(&self.config, n));
                    self.project(Instant::now());
                }
                Change::Hook(LiveEvent::Hook(bytes), at) if self.connected => {
                    let prior = self
                        .rows
                        .iter()
                        .filter(|r| matches!(r.status, ClaudeStatus::Done | ClaudeStatus::Failed))
                        .count();
                    self.sessions.receive(&bytes, at);
                    self.project(at);
                    if self
                        .rows
                        .iter()
                        .filter(|r| matches!(r.status, ClaudeStatus::Done | ClaudeStatus::Failed))
                        .count()
                        > prior
                    {
                        self.send(Command::Quota(QuotaCommand::Finished));
                    }
                    self.queue.retain(|n|!matches!(n,Notice::Session(SessionNotice::Permission{session,..}) if !self.sessions.is_waiting(*session)));
                    for n in self.sessions.take_notices() {
                        self.notify(Notice::Session(n), visible);
                    }
                    self.diagnostics.last_event_at = Some(unix_now());
                    self.diagnostics.last_event_source = "Claude Code (unknown host)";
                    diagnostics = true;
                }
                Change::Hook(LiveEvent::StatusLine(readings), _)
                    if self.connected && self.config.claude.statusline_fallback =>
                {
                    self.send(Command::Quota(QuotaCommand::StatusLine(readings)))
                }
                Change::Limits(mut q) if self.connected => {
                    for a in q.alerts.drain(..) {
                        self.notify(Notice::Limit(a), visible);
                    }
                    self.diagnostics.last_limits_at = q.meters.iter().map(|m| m.observed_at).max();
                    self.diagnostics.limits_status.clone_from(&q.status);
                    diagnostics = true;
                    self.limits = q;
                }
                Change::Usage(u) if self.connected => self.usage = u,
                Change::Audio(m) if self.config.audio.enabled => {
                    if self.audio.generation != m.generation {
                        self.seek = None;
                    }
                    let now = Instant::now();
                    if self.audio.title != m.title {
                        self.fx.track = self.fx.begin(now);
                    }
                    if self.audio.artwork.as_ref().map(Arc::as_ptr)
                        != m.artwork.as_ref().map(Arc::as_ptr)
                    {
                        self.fx.cover = self.fx.begin(now);
                    }
                    // Quiet players still move the bars: 0 to 1 covers the top 60 dB.
                    let level = (m.peak.max(0.001).log10() / 3.0 + 1.0).min(1.0);
                    self.levels = if level > 0.0 {
                        [level, self.levels[0], self.levels[1]]
                    } else {
                        [0.0; 3]
                    };
                    self.audio = m;
                }
                Change::Error(e) => self.status = e,
                _ => continue,
            }
            changed = true;
        }
        if diagnostics {
            self.send(Command::Diagnostics(self.diagnostics.clone()));
        }
        changed
    }
    pub fn cancel_motion(&mut self) {
        self.rotation = None;
        self.slide = None;
        self.next_rotation = None;
        self.fx.stop();
    }
    pub fn restore_front(&mut self, now: Instant) {
        self.project(now);
    }
    pub fn discard_transient(&mut self) {
        self.queue
            .retain(|n| matches!(n, Notice::Session(SessionNotice::Permission { .. })));
    }
    pub fn update(&mut self, now: Instant, mode: NotchMode, hover: bool, animate: bool) {
        self.fx.enabled = animate;
        let banner = self.banner();
        if self.paused.is_some_and(|at| now >= at) {
            self.paused = None;
        }
        if self.heartbeat.is_some_and(|at| now >= at) {
            for row in &self.rows {
                let id = self
                    .sessions
                    .session_id(row.number)
                    .expect("projected session");
                let bytes = format!(
                    "{{\"v\":1,\"at\":2,\"event\":\"PostToolUse\",\"session_id\":\"{id}\",\"entrypoint\":\"unknown\"}}\n"
                );
                self.sessions.receive(bytes.as_bytes(), now);
            }
            self.heartbeat = Some(now + Duration::from_secs(900));
        }
        if self.next_tick.is_some_and(|at| now >= at)
            || self.snapshot.next_change.is_some_and(|at| now >= at)
        {
            let selected = self.front;
            self.project(now);
            if mode.is_panel()
                && let Some(id) = selected
                && self.row(id).is_some()
            {
                self.front = Some(id);
            }
            self.next_tick = None;
        }
        let mut current = self.queue.current(&self.sessions, now, hover).cloned();
        // A child request can finish while another child of the same session is still waiting.
        // Bind the click and label to the oldest remaining request, not its original queue slot.
        if let Some(Notice::Session(SessionNotice::Permission { session, tool })) = &mut current
            && let Some(row) = self
                .snapshot
                .compact
                .filter(|r| r.status == ClaudeStatus::Waiting)
        {
            *session = row.number;
            *tool = row.tool;
        }
        if self.notice != current {
            self.banner_id += 1;
            self.notice = current;
        }
        if self.banner() != banner {
            self.fx.banner = self.fx.begin(now).filter(|_| mode.is_panel());
            self.list_step(0);
        }
        let active = self.working_rows().next().is_some();
        if active != self.working {
            self.working = active;
            self.send(Command::Quota(QuotaCommand::Activity(active)));
        }
        if (active && (mode == NotchMode::Compact || mode.is_panel()))
            || (mode.is_panel() && self.audio.playing && self.audio.duration.is_some())
        {
            self.next_tick.get_or_insert(now + Duration::from_secs(1));
        } else {
            self.next_tick = None;
        }
        if mode == NotchMode::Compact
            && !hover
            && animate
            && self.paused.is_none()
            && self.notice.is_none()
            && self.pin.is_none()
            && self.config.agents.rotation == "auto"
            && self.working_rows().count() > 1
            && self.snapshot.waiting == 0
            && self.rotation.is_none()
        {
            let due = self
                .next_rotation
                .get_or_insert(now + Duration::from_millis(self.config.agents.dwell_ms.into()));
            if now >= *due {
                self.step(1, now, true);
            }
        } else {
            self.next_rotation = None;
        }
        let reset = self.meter(&LimitWindow::FiveHour).and_then(|m| m.resets_at);
        let selection = (self.front, reset);
        if selection != self.selection {
            if reset != self.selection.1 {
                self.usage.five_hour = None;
            }
            self.selection = selection;
            let id = self
                .front
                .and_then(|id| self.sessions.session_id(id))
                .map(str::to_owned);
            self.usage.session = None;
            self.send(Command::Select(id, reset));
        }
    }
    pub fn deadline(&self, hover: bool) -> Option<Instant> {
        [
            self.paused,
            self.next_rotation,
            self.next_tick,
            self.snapshot.next_change,
            self.heartbeat,
            if hover { None } else { self.queue.deadline() },
        ]
        .into_iter()
        .flatten()
        .min()
    }
    pub fn control(&self, c: Control) -> bool {
        let m = &self.audio;
        match c {
            Control::Shuffle => m.shuffle.is_some(),
            Control::Previous => m.can_previous,
            Control::Toggle => m.can_toggle,
            Control::Next => m.can_next,
            Control::Repeat => m.repeat.is_some(),
            Control::Mute => m.volume.is_some(),
            Control::Cycle => m.sources > 1,
            Control::Seek => m.can_seek && m.duration.is_some(),
        }
    }
    pub fn player(&self, g: u64, c: Control) {
        if g != self.audio.generation || !self.control(c) {
            return;
        }
        let cmd = match c {
            Control::Shuffle => MediaCommand::Shuffle,
            Control::Previous => MediaCommand::Previous,
            Control::Toggle => MediaCommand::Toggle,
            Control::Next => MediaCommand::Next,
            Control::Repeat => MediaCommand::Repeat,
            Control::Mute => MediaCommand::Mute,
            Control::Cycle => MediaCommand::Cycle,
            Control::Seek => return,
        };
        self.send(Command::Media(g, cmd));
    }
    pub fn target(&self, mode: NotchMode, page: Page, x: f32, y: f32) -> Option<Action> {
        if mode == NotchMode::Notice {
            return Some(Action::Banner(self.banner_id));
        }
        if mode == NotchMode::Compact {
            if self.tabs().next().is_none() {
                return Some(Action::Settings);
            }
            return Some(if x < 246.0 && self.page_enabled(Page::Music) {
                Action::Page(Page::Music)
            } else {
                Action::Open(self.readable)
            });
        }
        let footer = crate::render::panel_footer_top(mode);
        if (footer..footer + 36.0).contains(&y) {
            if !(54.0..486.0).contains(&x) {
                return self.tabs().find(|p| *p != page).map(Action::Page);
            }
            let (left, width) = self.nav();
            let x = x - left;
            if (width - 46.0..width).contains(&x) {
                return Some(Action::Settings);
            }
            return self.tabs().enumerate().find_map(|(i, p)| {
                let left = 4.0 + i as f32 * 40.0;
                (left..left + 40.0).contains(&x).then_some(Action::Page(p))
            });
        }
        if self.slide.is_some() {
            return None;
        }
        if y < 47.0 && x >= 478.0 && self.page_enabled(Page::Music) && !self.audio.app.is_empty() {
            return Some(Action::Page(Page::Music));
        }
        if (46.0..78.0).contains(&y) && self.banner() {
            return Some(Action::Banner(self.banner_id));
        }
        if mode == NotchMode::ExpandedEmpty {
            return ((184.0..356.0).contains(&x) && (112.0..151.0).contains(&y))
                .then_some(Action::Settings);
        }
        let y = y - self.top();
        if page == Page::Agents {
            if (60.0..100.0).contains(&y) && x >= 478.0 {
                return self.front.map(Action::Pin);
            }
            let rows = self.visible_rows();
            let status = LIST_TOP + rows as f32 * ROW;
            if (status..status + 32.0).contains(&y) {
                if x >= 486.0 {
                    return Some(Action::Refresh);
                }
                if self.list_count() > rows {
                    if (208.0..240.0).contains(&x) {
                        return Some(Action::List(-(rows as i32)));
                    }
                    if (316.0..348.0).contains(&x) {
                        return Some(Action::List(rows as i32));
                    }
                }
            }
            if (LIST_TOP..status).contains(&y) {
                let index = self.offset + ((y - LIST_TOP) / ROW) as usize;
                let row = self
                    .others()
                    .nth(index.checked_sub(self.scopes().count())?)?;
                return Some(if x >= 478.0 {
                    Action::Pin(row.number)
                } else {
                    Action::Select(row.number)
                });
            }
        } else {
            let control = if (134.0..162.0).contains(&y)
                && (TIMELINE.start - 6.0..TIMELINE.end + 6.0).contains(&x)
            {
                Control::Seek
            } else if TRANSPORT_Y.contains(&y) && x >= 456.0 {
                Control::Mute
            } else if TRANSPORT_Y.contains(&y) {
                TRANSPORT
                    .into_iter()
                    .find(|(_, center)| (x - center).abs() < 26.0)?
                    .0
            } else if (96.0..121.0).contains(&y) && (108.0..411.0).contains(&x) {
                Control::Cycle
            } else {
                return None;
            };
            return self
                .control(control)
                .then_some(Action::Player(self.audio.generation, control));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook(d: &mut Dashboard, now: Instant, event: &str, id: &str) {
        let line = format!("{{\"hook_event_name\":\"{event}\",\"session_id\":\"{id}\"}}");
        let bytes = zenlid_core::encode_claude_hook(line.as_bytes(), 5).unwrap();
        d.sessions.receive(&bytes, now);
        d.project(now);
        for n in d.sessions.take_notices() {
            d.notify(Notice::Session(n), true);
        }
        d.update(now, NotchMode::Compact, false, true);
    }

    #[test]
    fn permission_interrupts_rotation_and_restores_the_pinned_session() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        hook(&mut d, now, "UserPromptSubmit", "a");
        hook(&mut d, now, "UserPromptSubmit", "b");
        d.update(
            now + Duration::from_secs(4),
            NotchMode::Compact,
            false,
            true,
        );
        assert!(d.rotation.is_some());
        hook(
            &mut d,
            now + Duration::from_millis(4140),
            "PermissionRequest",
            "b",
        );
        assert!(d.rotation.is_none());
        assert_eq!(d.front, Some(2));
        d.select(1, true);
        d.restore_front(now + Duration::from_secs(5));
        assert_eq!(d.front, Some(2));
        hook(&mut d, now + Duration::from_secs(6), "PostToolUse", "b");
        assert!(d.notice.is_none());
        assert_eq!(d.front, Some(1));
    }

    #[test]
    fn banner_click_tracks_the_oldest_unresolved_child_across_sessions() {
        let mut d = Dashboard::default();
        let now = Instant::now();
        for (i, (session, child, event)) in [
            ("a", "one", "PermissionRequest"),
            ("b", "two", "PermissionRequest"),
            ("a", "three", "PermissionRequest"),
            ("a", "one", "PostToolUse"),
        ]
        .into_iter()
        .enumerate()
        {
            let line = format!(
                r#"{{"hook_event_name":"{event}","session_id":"{session}","agent_id":"{child}","tool_name":"Read"}}"#
            );
            let bytes = zenlid_core::encode_claude_hook(line.as_bytes(), i as u64 + 1).unwrap();
            d.sessions.receive(&bytes, now);
            d.project(now);
            for n in d.sessions.take_notices() {
                d.notify(Notice::Session(n), true);
            }
            d.update(now, NotchMode::Notice, false, true);
        }
        assert!(matches!(
            d.notice,
            Some(Notice::Session(SessionNotice::Permission {
                session: 2,
                ..
            }))
        ));
        assert_eq!(d.banner_id, 2);
    }

    #[test]
    fn benchmark_heartbeat_keeps_a_real_working_session_after_an_hour() {
        let mut d = Dashboard::benchmark(true, false);
        let start = Instant::now();
        for minute in [15, 30, 45, 60] {
            d.update(
                start + Duration::from_secs(minute * 60),
                NotchMode::Compact,
                false,
                true,
            );
            assert!(d.working());
        }
        assert_eq!(d.selected().unwrap().elapsed_seconds, Some(3600));
    }

    #[test]
    fn effects_stop_by_themselves_and_never_start_without_animation() {
        let start = Instant::now();
        let action = Some(Action::Refresh);
        let mut fx = Effects::default();
        fx.enter(start, false, true);
        assert!(fx.point_at(action, start));
        assert!(!fx.active());
        assert_eq!(fx.hover(Action::Refresh, start), 1.0);

        fx.point_at(None, start);
        fx.enter(start, true, true);
        fx.point_at(action, start);
        assert!(fx.active());
        assert_eq!(fx.entered(start), 0.0);
        fx.settle(start + REVEAL);
        assert!(!fx.active());
        assert_eq!(fx.revealed(start), 1.0);
        fx.point_at(None, start);
        assert_eq!(fx.hover(Action::Refresh, start), 1.0);
        assert_eq!(fx.hover(Action::Refresh, start + HOVER), 0.0);
    }

    #[test]
    fn a_banner_moves_the_controls_with_the_page() {
        let mut d = Dashboard::default();
        d.audio.can_toggle = true;
        d.audio.app = "Player".into();
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(280));
        d.notice = Some(Notice::Session(SessionNotice::Failed { session: 1 }));
        let mode = d.panel(Page::Music);
        assert_eq!(mode, NotchMode::Panel(320));
        assert!(matches!(
            d.target(mode, Page::Music, 270.0, 62.0),
            Some(Action::Banner(_))
        ));
        assert!(d.target(mode, Page::Music, 270.0, 175.0).is_none());
        assert!(matches!(
            d.target(mode, Page::Music, 270.0, 233.0),
            Some(Action::Player(_, Control::Toggle))
        ));
    }

    #[test]
    fn no_invisible_controls_when_pages_or_transport_are_disabled() {
        let mut d = Dashboard::default();
        assert!(
            d.target(NotchMode::Panel(280), Page::Music, 270.0, 185.0)
                .is_none()
        );
        d.audio.can_toggle = true;
        assert!(matches!(
            d.target(NotchMode::Panel(280), Page::Music, 270.0, 185.0),
            Some(Action::Player(_, Control::Toggle))
        ));
        d.config.audio.enabled = false;
        assert!(d.page(Page::Music) == Page::Agents);
        d.config.agents.enabled = false;
        assert!(matches!(
            d.target(NotchMode::Compact, Page::Agents, 20.0, 16.0),
            Some(Action::Settings)
        ));
    }
}
