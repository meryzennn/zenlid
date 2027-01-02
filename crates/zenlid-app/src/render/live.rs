use super::{
    capture::CAPTURE,
    control::CONTROL,
    face::Face,
    icons::Icon,
    mixer::SOUND,
    prayer::PRAYER,
    shelf::SHELF,
    system::SYSTEM,
    timer::TIMER,
    todo::TASKS,
    r#type::Anchor::{self, End, Middle, Start},
    weather::{self, WEATHER},
    *,
};
use crate::{
    dashboard::{
        ASIDE_Y, Action, BANNER, Control, Dashboard, Fit, LIMITS_BUTTON, LIMITS_TOP, LIST_TOP,
        LYRICS_TOP, REFRESH_BUTTON, ROW, SLIDE, TIMELINE, TRANSPORT, TRANSPORT_CENTER_Y,
        VOLUME_TRACK, Words,
    },
    media::Artwork,
    runtime::{unix_ms, unix_now},
};
use std::sync::Arc;
use std::time::Instant;
use zenlid_core::{
    Freshness, LimitAlertKind, LimitWindow, Meter, Moment, Notice, SessionNotice,
    agents::Host,
    lyrics::Lyrics,
    prayer::Prayer,
    timer::{Alarm, length},
    tokens::{Totals, compact_number},
};

const LINE: u32 = 0x333337;
const SOFT: u32 = 0xcbcbd1;
/// Words that are still to be sung.
const REST: u32 = 0x77777d;
const GOOD: u32 = 0x5fd38a;
const CRITICAL: u32 = 0xff5a4f;
const MARK: u32 = 0x24252a;
const DOT: u32 = 0x4b4b50;
/// Beyond this width long titles are cut.
const COMPACT_MARGIN: f32 = 16.0;
/// Between a side of the closed notch and the clock or the other side.
const COMPACT_GAP: f32 = 11.0;
/// The closed notch is laid out in 32 DIP. This centers that in its real height.
const COMPACT_LOWER: f32 = 3.0;
/// The ring around the agent, its icon, and the space that they take before the name.
const AGENT_RING: f32 = 9.0;
const AGENT_ICON: f32 = 14.5;
const AGENT_SPACE: f32 = 2.0 * AGENT_RING + 6.0;
/// A longer artist may be cut down to this.
const ARTIST_LEAST: f32 = 42.0;
/// Where a song's title starts, after its cover and the bars.
const SONG_LEFT: f32 = 70.0;
/// Room for a part of a line that `CLOSED_COLUMNS` allows.
const LYRIC_ROOM: f32 = 172.0;
/// A card in the stack: its bounds at rest and its color.
type Sheet = ([f32; 4], u32);

/// The cards behind the agent in the closed notch, between the edges of the first.
fn compact_sheets(left: f32, right: f32) -> [Sheet; 3] {
    let sheet = |inset: f32, top: f32| [left + inset, top, right - inset, top + 26.0];
    [
        (sheet(0.0, 1.0), 0x1c1c1e),
        (sheet(3.5, 3.0), 0x3e3e41),
        (sheet(7.0, 5.0), 0x58585b),
    ]
}
const PANEL: [Sheet; 3] = [
    ([18.0, 51.0, 522.0, 133.0], CARD),
    ([26.0, 58.0, 514.0, 140.0], 0x454549),
    ([34.0, 65.0, 506.0, 147.0], 0x313134),
];

pub(super) fn mix(from: u32, to: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let (a, b) = ((from >> shift & 255) as f32, (to >> shift & 255) as f32);
        ((a + (b - a) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// Text leaves in the first 80 ms and returns while the next card settles.
fn face_text(ms: Option<f32>) -> f32 {
    match ms {
        None => 1.0,
        Some(ms) if ms < 144.0 => 1.0 - (ms / 80.0).min(1.0),
        Some(ms) => ((ms - 160.0) / 112.0).clamp(0.0, 1.0),
    }
}

/// The sign and color of an agent.
pub(super) fn agent(host: Host) -> (Icon, u32) {
    match host {
        Host::Claude => (Icon::Claude, ACCENT),
        Host::Codex => (Icon::Codex, CODEX),
        Host::Antigravity => (Icon::Antigravity, ANTIGRAVITY),
        Host::Omp => (Icon::Omp, OMP),
        Host::OpenCode => (Icon::OpenCode, OPENCODE),
        Host::Cursor => (Icon::Cursor, CURSOR),
        Host::Pi => (Icon::Pi, PI),
    }
}

/// Agents keep their own color while they work. Everything else has a fixed meaning.
fn state(row: zenlid_core::ClaudeRow) -> (&'static str, u32) {
    match row.status {
        ClaudeStatus::Working => ("Working", agent(row.host).1),
        ClaudeStatus::Waiting => ("Needs you", WARN),
        ClaudeStatus::Done => ("Done", GOOD),
        ClaudeStatus::Failed => ("Failed", CRITICAL),
        ClaudeStatus::Idle => ("Idle", MUTED),
    }
}

fn window_name(window: &LimitWindow) -> String {
    match window {
        LimitWindow::FiveHour => "5-hour".into(),
        LimitWindow::Weekly => "Weekly".into(),
        LimitWindow::WeeklyScoped { model, surface } => format!(
            "Weekly · {} {}",
            model.as_deref().unwrap_or_default(),
            surface.as_deref().unwrap_or_default()
        ),
    }
}
fn remaining(reset: Option<i64>, now: i64) -> String {
    let Some(end) = reset else {
        return String::new();
    };
    if end <= now {
        return "Checking…".into();
    }
    let minutes = (end - now + 59) / 60;
    match minutes {
        0..=59 => format!("Resets in {minutes}m"),
        60..=1439 => format!("Resets in {}h {}m", minutes / 60, minutes % 60),
        _ => format!("Resets in {}d {}h", minutes / 1440, minutes / 60 % 24),
    }
}
fn local_reset(reset: i64) -> Option<String> {
    let local = crate::clock::local_time(reset)?;
    let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][local.wDayOfWeek as usize];
    Some(format!("{day} {:02}:{:02}", local.wHour, local.wMinute))
}
fn percent(m: Option<&Meter>, now: i64) -> Option<(String, u32)> {
    let meter = m?;
    let color = match meter.freshness(now) {
        Freshness::Expired | Freshness::Checking => return None,
        Freshness::Stale => MUTED,
        Freshness::Fresh if meter.used_percent >= 90.0 => CRITICAL,
        Freshness::Fresh if meter.used_percent >= 70.0 => WARN,
        Freshness::Fresh => WHITE,
    };
    Some((format!("{}%", meter.used_percent.floor() as u8), color))
}
struct Announcement {
    title: String,
    detail: String,
    action: &'static str,
    tone: u32,
    /// Whose news it is. A timer belongs to no agent.
    host: Option<Host>,
}
fn announcement(d: &Dashboard, notice: &Notice) -> Announcement {
    let (title, detail, action, tone) = match notice {
        Notice::Session(SessionNotice::Permission { session, tool }) => {
            let name = d.sessions.host(*session).short();
            let title = if *tool == Some(ClaudeTool::AskUserQuestion) {
                format!("{name} needs an answer")
            } else {
                format!("{name} needs permission")
            };
            let mut detail = format!("{}   ·   {}", d.label(*session), request_label(*tool));
            if d.snapshot.waiting > 1 {
                detail += &format!("   ·   {} waiting", d.snapshot.waiting);
            }
            (title, detail, "Answer there", WARN)
        }
        Notice::Session(SessionNotice::Done { session, seconds }) => (
            format!("{} finished", d.sessions.host(*session).short()),
            format!(
                "{}   ·   {}m {:02}s",
                d.label(*session),
                seconds / 60,
                seconds % 60
            ),
            "View",
            GOOD,
        ),
        Notice::Session(SessionNotice::Failed { session }) => (
            format!("{} stopped", d.sessions.host(*session).short()),
            format!(
                "{}   ·   {}",
                d.label(*session),
                d.sessions.failure(*session).unwrap_or("Unknown error")
            ),
            "View",
            CRITICAL,
        ),
        Notice::Limit(a) => {
            let (action, tone) = match a.kind {
                LimitAlertKind::Reached(p) => {
                    (format!("at {p}%"), if p >= 90 { CRITICAL } else { WARN })
                }
                LimitAlertKind::Reset => ("reset".into(), GOOD),
            };
            (
                format!("{} limit {action}", window_name(&a.window)),
                remaining(d.meter(&a.window).and_then(|m| m.resets_at), unix_now()),
                "View",
                tone,
            )
        }
        Notice::Timer(alarm) => {
            let (title, detail, next) = match alarm {
                Alarm::Countdown(seconds) => {
                    let detail = format!("{} timer", length(*seconds));
                    ("Time's up".into(), detail, "Open")
                }
                Alarm::Focus { rest, long } => (
                    format!("Focus done  ·  take {rest}"),
                    if *long { "Long break" } else { "Short break" }.into(),
                    "Start break",
                ),
                Alarm::Break { round, rounds } => (
                    "Break over".into(),
                    format!("Focus   ·   {round} of {rounds}"),
                    "Start focus",
                ),
            };
            // The next phase may already run.
            let started = d.timer.clock().active();
            (title, detail, if started { "Open" } else { next }, TIMER)
        }
        Notice::Prayer(call) => {
            let name = call.prayer.name();
            let title = match call.moment {
                Moment::Soon => {
                    let minutes = (call.at - unix_now() + 59) / 60;
                    format!("{name} in {} min", minutes.max(1))
                }
                Moment::Imsak => "Imsak, your fast begins soon".into(),
                Moment::Now
                    if call.prayer == Prayer::Maghrib
                        && d.fasting(call.at).is_some_and(|f| f.today.is_some()) =>
                {
                    "Time to break your fast".into()
                }
                Moment::Now => format!("Time for {name}"),
            };
            let time = crate::clock::local_time(call.at);
            let time = time.map_or_else(String::new, |at| crate::clock::label(&at));
            let place = d.prayer_place().map_or("", |(name, ..)| name);
            let time = match call.moment {
                Moment::Imsak => format!("Fajr at {time}"),
                _ => time,
            };
            (title, format!("{time}   ·   {place}"), "Open", PRAYER)
        }
    };
    let host = match notice {
        // The logo tells who it is, also when several agents finish together.
        Notice::Session(
            SessionNotice::Permission { session, .. }
            | SessionNotice::Done { session, .. }
            | SessionNotice::Failed { session },
        ) => Some(d.sessions.host(*session)),
        Notice::Limit(_) => Some(Host::Claude),
        Notice::Timer(_) | Notice::Prayer(_) => None,
    };
    Announcement {
        title,
        detail,
        action,
        tone,
        host,
    }
}
fn timecode(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// What stands beside an agent in the closed notch: its limit or its state, the color, and
/// the name of the limit.
fn agent_value(d: &Dashboard, row: &zenlid_core::ClaudeRow) -> (String, u32, Option<&'static str>) {
    let meters = d.meters(*row);
    let windows = [("5h", LimitWindow::FiveHour), ("Week", LimitWindow::Weekly)];
    let windows = match d.config.claude.right_side.as_str() {
        "weekly" => &windows[1..],
        "five_hour" => &windows[..],
        _ => &[],
    };
    // Some plans only have a weekly limit.
    let limit = windows.iter().find_map(|(name, window)| {
        let meter = meters.iter().find(|m| m.window == *window);
        let (text, color) = percent(meter, unix_now())?;
        // The agent's own color marks a healthy meter here.
        let color = if color == WHITE {
            agent(row.host).1
        } else {
            color
        };
        Some((text, color, Some(*name)))
    });
    match (row.status, limit) {
        (ClaudeStatus::Waiting, _) => ("Needs you".into(), WARN, None),
        (_, Some(limit)) => limit,
        (_, None) => {
            let (status, color) = state(*row);
            (elapsed(*row).unwrap_or_else(|| status.into()), color, None)
        }
    }
}

/// What the closed notch says in place of an agent.
fn closed_label(d: &Dashboard) -> Option<&'static str> {
    if d.paused.is_some() {
        Some("Paused")
    } else if !d.status.is_empty() {
        Some(d.status)
    } else if !d.config.display.show_agents {
        None
    } else if !d.page_enabled(Page::Agents) {
        Some("Settings")
    } else if d.links.any() {
        None
    } else if d.config.claude.enabled {
        Some("Set up agents")
    } else {
        Some("Idle")
    }
}

/// Which side of the closed notch has the weather. It keeps out of the way of an agent.
fn weather_first(d: &Dashboard) -> bool {
    d.left().filter(|_| d.paused.is_none()).is_none()
        && (closed_label(d).is_some() || (d.config.display.show_agents && d.selected().is_some()))
}

/// Measures what the closed notch shows now. The clock stands in the middle, so both sides are
/// as wide as the one with more to show.
fn fit(fonts: &super::r#type::Type, d: &Dashboard, clock: &Clock) -> Fit {
    let measure = |text: &str, size, weight| fonts.measure(text, size, weight).ceil();
    let mut weather = weather::compact_width(fonts, d);
    let row = d.selected().filter(|_| d.config.display.show_agents);
    let shows_clock = d.config.display.clock;
    let most = d.config.display.title_width.clamp(60, 260) as f32;
    // Every line of a song has another length, so lyrics keep the same room.
    let sings = d.config.audio.lyrics_closed
        && d.config.audio.online_lyrics
        && matches!(d.words, Words::Found(Lyrics::Synced(_)));
    let left = match d.left().filter(|_| d.paused.is_none()) {
        Some(Page::Timer) => {
            let label = measure(&d.timer.label(unix_ms()), 13.0, 600).min(70.0);
            let paused = if d.timer.running() {
                0.0
            } else {
                8.0 + measure("Paused", 12.0, 500)
            };
            38.0 + label + paused
        }
        Some(_) if sings => SONG_LEFT + LYRIC_ROOM,
        Some(_) => {
            let m = &d.audio;
            let title = if m.title.is_empty() { &m.app } else { &m.title };
            let title = 1.0 + measure(title, 13.0, 600);
            let artist = measure(&format!("·  {}", m.artist), 12.0, 500);
            // An artist without room is left out, so it takes none.
            let text = if m.artist.is_empty() || title + 5.0 + artist.min(ARTIST_LEAST) > most {
                title
            } else {
                title + 5.0 + artist
            };
            SONG_LEFT + text.min(most)
        }
        None => {
            let project = row
                .filter(|_| d.config.agents.show_project_names)
                .and_then(|row| d.sessions.project(row.number));
            let heading = match project {
                Some(project) => measure(project, 13.0, 600).min(most),
                None if shows_clock => measure(&clock.date, 13.0, 500),
                None => 0.0,
            };
            let beside = if weather_first(d) {
                std::mem::take(&mut weather)
            } else {
                0.0
            };
            let gap = if heading > 0.0 && beside > 0.0 {
                11.0
            } else {
                0.0
            };
            let label = match row {
                Some(row) if heading + beside == 0.0 => {
                    measure(&d.label(row.number), 13.0, 500).min(most)
                }
                _ => 0.0,
            };
            let content = heading + gap + beside + label;
            if content > 0.0 {
                COMPACT_MARGIN + content
            } else {
                0.0
            }
        }
    };
    let right = COMPACT_MARGIN
        + if let Some(label) = closed_label(d) {
            measure(label, 12.0, 500)
        } else if let Some(row) = row {
            let count = d.closed_rows().count();
            // The agents take turns, and the notch should not breathe with them.
            let agent = d
                .closed_rows()
                .chain([&row])
                .map(|row| {
                    let (value, _, window) = agent_value(d, row);
                    let window = window.map_or(0.0, |text| measure(text, 12.0, 500) + 4.0);
                    let name = measure(row.host.short(), 12.0, 650) + 6.0;
                    AGENT_SPACE + name + window + measure(&value, 12.0, 650)
                })
                .fold(0.0, f32::max);
            let count = match (count, weather > 0.0) {
                (0 | 1, true) => 14.0,
                (0 | 1, false) => 0.0,
                (_, true) => 15.0 + index_width(fonts, count),
                (_, false) => 3.0 + index_width(fonts, count),
            };
            agent + count + weather
        } else if weather > 0.0 {
            weather
        } else {
            // Room for the face, also with something on its head.
            26.0
        };
    let middle = left + COMPACT_GAP;
    let (center, split) = if shows_clock {
        let half = (Face::of(d).width(fonts, &clock.time, 15.0, 700) / 2.0).ceil() + COMPACT_GAP;
        (middle + half, middle + 2.0 * half)
    } else if left > 0.0 {
        (middle, middle)
    } else {
        // Nothing stands on this side, so the other one begins at the margin.
        (0.0, COMPACT_MARGIN - COMPACT_GAP)
    };
    // Even widths keep both edges on whole pixels while the notch stays centered.
    let whole = |width: f32| (width / 4.0).ceil() * 4.0;
    let width = whole(split + COMPACT_GAP + right);
    let most = f32::from(MAX_CLOSED_WIDTH);
    let (width, moved) = if shows_clock {
        let width = whole(2.0 * center.max(width - center)).min(most);
        (width, width / 2.0 - center)
    } else {
        (width.min(most), 0.0)
    };
    Fit {
        width: width as u16,
        center: center + moved,
        split: split + moved,
    }
}

/// Room for a place such as 2/3, with the space before it.
fn index_width(fonts: &super::r#type::Type, count: usize) -> f32 {
    fonts.measure(&format!("{count}/{count}"), 11.0, 500).ceil() + 6.0
}

/// The icon and the color of a page.
pub(super) fn look(page: Page) -> (Icon, u32) {
    match page {
        Page::Agents => (Icon::Agents, ACCENT),
        Page::Music => (Icon::Music, MUSIC),
        Page::Timer => (Icon::Timer, TIMER),
        Page::Shelf => (Icon::Shelf, SHELF),
        Page::System => (Icon::System, SYSTEM),
        Page::Weather => (Icon::CloudSun, WEATHER),
        Page::Prayer => (Icon::Moon, PRAYER),
        Page::Tasks => (Icon::Tasks, TASKS),
        Page::Sound => (Icon::Speaker, SOUND),
        Page::Capture => (Icon::Camera, CAPTURE),
        Page::Control => (Icon::Sliders, CONTROL),
    }
}

impl Renderer {
    pub fn fit(&self, d: &Dashboard, clock: &Clock) -> Fit {
        fit(&self.fonts, d, clock)
    }
    pub(super) fn live(&mut self, v: &View<'_>, d: &Dashboard) {
        if self.artwork.as_ref().is_some_and(|(old, _)| {
            d.audio
                .artwork
                .as_ref()
                .is_none_or(|a| !Arc::ptr_eq(a, old))
        }) {
            self.artwork = None;
        }
        let entered = d.fx.entered(0, v.now);
        // SAFETY: The brush belongs to this context. Its opacity scales everything drawn below.
        unsafe { self.brush.SetOpacity(entered) };
        match v.mode {
            NotchMode::CompactMinimal => {
                self.nudge(0.0, COMPACT_LOWER);
                self.live_minimal(v, d);
                self.nudge(0.0, -COMPACT_LOWER);
            }
            NotchMode::Compact | NotchMode::Fitted(_) | NotchMode::CompactIdle => {
                // Everything glides to its new place while the edges move.
                let [width, center, split] = d.placed(v.now);
                let shift = (f32::from(d.fit.width) - width) / 2.0;
                self.nudge(shift, COMPACT_LOWER);
                self.live_compact(v, d, [width, center, split]);
                self.nudge(-shift, -COMPACT_LOWER);
            }
            NotchMode::Mascot => self.mascot(v),
            NotchMode::Hud => {
                self.hud(v, d);
            }
            NotchMode::Notice => {
                self.live_notice(v, d);
            }
            _ => {
                self.live_panel(v, d);
            }
        }
        // SAFETY: The brush is shared with the rest of the frame, which is always opaque.
        unsafe { self.brush.SetOpacity(1.0) };
    }
    /// Move everything that follows down. The horizontal offset stays with `shift_content`.
    fn lower_content(&self, y: f32) {
        let mut transform = Default::default();
        // SAFETY: The context fills the matrix before one translation is replaced.
        unsafe {
            self.target.GetTransform(&mut transform);
            transform.M32 = y;
            self.target.SetTransform(&transform);
        }
    }
    /// The faint wash under a control that the pointer is over.
    pub(super) fn glow(&self, bounds: [f32; 4], level: f32) {
        if level > 0.0 {
            self.card_alpha(bounds, 13.0, WHITE, 0.055 * level);
        }
    }
    /// Draws the stack and returns how far the front card's text has moved.
    ///
    /// While the front card leaves, it drops and fades as every other card takes the place
    /// and color of the one before it, so nothing jumps when the text changes.
    fn stack(&self, sheets: &[Sheet], radius: f32, ms: Option<f32>) -> f32 {
        let Some(ms) = ms else {
            for (i, &(bounds, color)) in sheets.iter().enumerate().rev() {
                let front = i.checked_sub(1).map(|i| sheets[i].0);
                self.sheet(bounds, radius, color, 1.0, front);
            }
            return 0.0;
        };
        let t = (ms / CARD_TRANSITION_MS as f32).min(1.0);
        let moved = t * t * (3.0 - 2.0 * t);
        // Where a card is on its way to the place of the one before it.
        let place = |i: usize| -> [f32; 4] {
            let [to, from] = [sheets[i - 1].0, sheets[i].0];
            std::array::from_fn(|i| from[i] + (to[i] - from[i]) * moved)
        };
        let last = sheets.len() - 1;
        let (bounds, color) = sheets[last];
        self.sheet(
            bounds,
            radius,
            color,
            moved,
            (last > 0).then(|| place(last)),
        );
        for i in (1..=last).rev() {
            let color = mix(sheets[i].1, sheets[i - 1].1, moved);
            self.sheet(place(i), radius, color, 1.0, (i > 1).then(|| place(i - 1)));
        }
        let leaving = (ms / 176.0).min(1.0).powi(2);
        let drop = 3.0 * leaving;
        let ([l, top, r, b], color) = sheets[0];
        let (x, y) = ((r - l) * 0.03 * leaving, (b - top) * 0.03 * leaving);
        self.card_alpha(
            [l + x, top + y + drop, r - x, b - y + drop],
            radius,
            color,
            1.0 - leaving,
        );
        match sheets {
            [(front, _), (next, _), ..] if ms >= 144.0 => (next[1] - front[1]) * (1.0 - moved),
            _ => drop,
        }
    }
    /// The logo of the agent with a dot in the color of the news, or Zenlid without an agent.
    fn notice_mark(&self, [x, y]: [f32; 2], radius: f32, a: &Announcement, mood: (Mood, f32)) {
        let Some(host) = a.host else {
            return self.buddy([x, y], radius * 0.86, mood.0, mood.1);
        };
        self.mark([x, y], radius, host);
        let (x, y) = (x + radius * 0.8, y + radius * 0.8);
        for (radius, ink) in [(radius * 0.42, 0), (radius * 0.28, self.ink(a.tone))] {
            let dot = [x - radius, y - radius, x + radius, y + radius];
            self.fill_card(dot, radius, ink, 1.0);
        }
    }

    /// One card of a stack. Glass shows what is below it, so there a card starts where the one
    /// in front of it ends.
    fn sheet(
        &self,
        bounds: [f32; 4],
        radius: f32,
        color: u32,
        alpha: f32,
        front: Option<[f32; 4]>,
    ) {
        let Some([.., top]) = front.filter(|_| self.glass.is_some()) else {
            self.card_alpha(bounds, radius, color, alpha);
            return;
        };
        let [left, _, right, bottom] = bounds;
        // SAFETY: The clip is nested in the active draw batch and popped after the card.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([left, top, right, bottom.max(top)]),
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
            self.card_alpha(bounds, radius, color, alpha);
            self.target.PopAxisAlignedClip();
        }
    }
    fn live_notice(&self, v: &View<'_>, d: &Dashboard) {
        let Some(notice) = &d.notice else {
            return;
        };
        let a = announcement(d, notice);
        let mood = (Mood::of(d, unix_now()), d.scene(v.now));
        self.notice_mark([34.0, 36.0], 16.0, &a, mood);
        // Beside a logo it stands on its own.
        if a.host.is_some() && d.config.display.moods && self.contrast.is_none() {
            let action = self.fonts.measure(a.action, 13.0, 600);
            self.buddy([459.0 - action - 34.0, 38.0], 13.0, mood.0, mood.1);
        }
        self.write([60.0, 30.0], 276.0, &a.title, (16.0, 650, WHITE), Start);
        self.write([60.0, 51.0], 276.0, &a.detail, (12.0, 500, SOFT), Start);
        self.write([459.0, 41.0], 118.0, a.action, (13.0, 600, ACCENT), End);
    }
    fn live_panel(&mut self, v: &View<'_>, d: &Dashboard) {
        if let Some((stop, since)) = d.tour {
            let since = v.now.saturating_duration_since(since).as_secs_f32();
            return self.tour(v, d, stop, since);
        }
        let footer = panel_footer_top(v.mode);
        let turned = d.slide.map_or(1.0, |(from, start)| {
            let t = v.now.saturating_duration_since(start).as_secs_f32() / SLIDE.as_secs_f32();
            if from == Page::Weather {
                1.0 - t.min(1.0)
            } else {
                t.min(1.0)
            }
        });
        if v.page == Page::Weather || d.slide.is_some_and(|(from, _)| from == Page::Weather) {
            self.sky(v, d, turned * d.fx.entered(1, v.now));
        }
        let title = if !d.page_enabled(v.page) {
            "Zenlid".into()
        } else if v.page == Page::Timer {
            super::timer::title(d)
        } else if v.page == Page::Weather {
            match &d.weather {
                Some(_) => d.config.weather.place().into(),
                None => "Weather".into(),
            }
        } else if v.page == Page::Tasks {
            match d.todo.open() {
                0 => "To-do".into(),
                count => format!("To-do  ·  {count}"),
            }
        } else if v.page == Page::Shelf {
            let (name, count) = if d.copies.shown {
                ("Clipboard", d.copies.list.items().len())
            } else {
                ("Shelf", d.shelf.items().len())
            };
            match count {
                0 => name.into(),
                count => format!("{name}  ·  {count}"),
            }
        } else if v.page != Page::Agents {
            v.page.name().into()
        } else if d.overview() {
            "Limits".into()
        } else {
            format!(
                "Agents  ·  {}{}",
                d.rows.len(),
                if d.snapshot.overflow { "+" } else { "" }
            )
        };
        let busy = d.paused.is_none() && d.working_rows().next().is_some();
        // The clock stays in the middle of the screen, like in the closed notch. The date is to
        // its left and the mascot to its right, where every page has room.
        let time = Face::of(d).width(&self.fonts, &v.clock.time, 15.0, 700) / 2.0;
        let date = self.fonts.measure(&v.clock.date, 13.0, 500).ceil();
        let left = 270.0 - time - 11.0;
        let room = left - date - 30.0;
        if v.page == v.page.home() {
            self.write([20.0, 31.0], room, &title, (16.0, 650, WHITE), Start);
        } else {
            // A page behind the Control Center leads back from its title.
            let hot = d.fx.hover(Action::Page(v.page.home()), v.now);
            self.glow([14.0, 11.0, 142.0, 40.0], hot);
            let ink = self.ink(mix(MUTED, WHITE, hot));
            self.icon(Icon::Left, [25.0 - 2.0 * hot, 25.0], 15.0, ink, 1.0);
            self.write([37.0, 31.0], room - 17.0, &title, (16.0, 650, WHITE), Start);
        }
        self.write(
            [left, 30.0],
            date + 1.0,
            &v.clock.date,
            (13.0, 500, SOFT),
            End,
        );
        self.time(d, [270.0, 30.0], &v.clock.time, (15.0, 700), Middle);
        let x = 270.0 + time + 19.0;
        if d.config.display.moods && self.contrast.is_none() {
            self.buddy([x, 27.0], 9.0, Mood::of(d, unix_now()), d.scene(v.now));
        } else if busy {
            self.ring([x, 25.0], 7.0, ACCENT, true);
        } else {
            let ink = self.contrast.map_or(ACCENT, |c| c.selection);
            self.icon(Icon::Zenlid, [x, 25.0], 18.0, ink, 1.0);
        }
        if v.page == Page::Agents
            && d.page_enabled(Page::Agents)
            && let Some(action) = d.limits_button()
        {
            let [left, right] = LIMITS_BUTTON;
            let hot = d.fx.hover(action, v.now);
            self.card([left, 12.0, right, 37.0], 12.5, MARK);
            self.glow([left, 12.0, right, 37.0], hot);
            let label = if d.overview() { "Sessions" } else { "Limits" };
            let center = (left + right) / 2.0;
            self.write([center, 29.0], 76.0, label, (12.0, 600, WHITE), Middle);
        }
        if v.page == Page::Agents && d.page_enabled(Page::Agents) && d.overview() {
            let [left, right] = REFRESH_BUTTON;
            let center = [(left + right) / 2.0, 24.5];
            if d.refreshing(v.now) {
                self.ring(center, 7.0, SOFT, true);
            } else {
                let hot = d.fx.hover(Action::Refresh, v.now);
                self.glow([left, 9.5, right, 39.5], hot);
                self.icon(Icon::Restart, center, 16.0, self.ink(SOFT), 1.0);
            }
        }
        if v.page == Page::Shelf && d.page_enabled(Page::Shelf) {
            self.shelf_switch(v, d);
        }
        if d.page_enabled(Page::Music) && !d.audio.app.is_empty() {
            let hot = d.fx.hover(Action::Page(Page::Music), v.now);
            self.glow([485.0, 5.0, 533.0, 43.0], hot);
            self.equalizer([500.0, 24.0], WHITE, d.audio.playing);
        }
        let left = v.content_left as f32 * 96.0 / v.dpi as f32;
        // SAFETY: This clip is nested inside the active draw batch and popped before the footer.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([0.0, 45.0, 540.0, footer]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        let entered = d.fx.entered(1, v.now);
        // The page steps back while the drawer is open.
        let shown = entered * (1.0 - 0.6 * d.fx.drawer(v.now));
        // SAFETY: The brush belongs to this context, and `live` restores its opacity.
        unsafe { self.brush.SetOpacity(shown) };
        let banner_offset = d.moving_top(v.now);
        self.lower_content(banner_offset + 14.0 * (1.0 - entered));
        if let Some((from, start)) = d.slide {
            let t = (v.now.saturating_duration_since(start).as_secs_f32() / SLIDE.as_secs_f32())
                .min(1.0);
            let place = |page: Page| (d.tabs().position(|p| p == page.home()), page != page.home());
            let dir = if place(from) < place(v.page) {
                1.0
            } else {
                -1.0
            };
            let dx = 540.0 * dir * (1.0 - t).powi(3);
            self.shift_content(left + dx - 540.0 * dir);
            self.live_body(v, d, from);
            self.shift_content(left + dx);
        }
        self.live_body(v, d, v.page);
        self.shift_content(left);
        self.lower_content(0.0);
        // SAFETY: Balances the body clip above on the same device context.
        unsafe {
            self.target.PopAxisAlignedClip();
        }
        if banner_offset > 0.0
            && let Some(notice) = d.drawn_banner()
        {
            let a = announcement(d, notice);
            // The page moves out of the way while the banner drops in from the header.
            let shown = banner_offset / BANNER;
            let y = 46.0 - 8.0 * (1.0 - shown);
            let hot = d.fx.hover(Action::Banner(d.banner_id), v.now);
            let mood = (Mood::of(d, unix_now()), d.scene(v.now));
            self.faded(shown, |s| {
                s.card([18.0, y, 522.0, y + 34.0], 13.0, CARD);
                s.glow([18.0, y, 522.0, y + 34.0], hot);
                s.notice_mark([36.0, y + 17.0], 11.0, &a, mood);
                s.write([53.0, y + 21.5], 190.0, &a.title, (13.0, 600, WHITE), Start);
                s.write([492.0, y + 21.0], 236.0, &a.detail, (12.0, 500, MUTED), End);
                s.icon(Icon::Right, [506.0, y + 17.0], 13.0, s.ink(MUTED), 1.0);
            });
        }
        let entered = d.fx.entered(2, v.now);
        // SAFETY: The brush belongs to this context, and `live` restores its opacity.
        unsafe { self.brush.SetOpacity(entered) };
        self.navigation(v, d, footer + 10.0 * (1.0 - entered));
        self.drawer(v, d, footer);
    }
    fn navigation(&self, v: &View<'_>, d: &Dashboard, y: f32) {
        let center = y + 18.0;
        // The arrows only show up when the pointer looks for them.
        for (icon, step, x) in [(Icon::Left, -1, 28.0), (Icon::Right, 1, 512.0)] {
            let hot = d
                .neighbor(v.page, step)
                .map_or(0.0, |page| d.fx.hover(Action::Turn(page), v.now));
            if hot > 0.0 {
                self.icon(icon, [x, center], 17.0, self.ink(MUTED), hot);
            }
        }
        // At rest the tabs are dots. They unfold when the pointer comes near.
        let open = d.fx.bar(v.now);
        let lerp = |from: f32, to: f32| from + (to - from) * open;
        let (left, width) = d.nav();
        let more = d.more().next().map(|_| None);
        let buttons = || d.bar().map(Some).chain(more);
        let count = buttons().count() as f32;
        let dots = 14.0 * count + 6.0;
        let dots_left = 270.0 - dots / 2.0;
        self.card_alpha(
            [
                lerp(dots_left - 8.0, left),
                lerp(center - 8.0, y),
                lerp(dots_left + dots + 8.0, left + width),
                lerp(center + 8.0, y + 36.0),
            ],
            lerp(8.0, 18.0),
            CARD,
            open,
        );
        let mut dot = dots_left;
        let shown = v.page.home();
        let folded = !d.bar().any(|page| page == shown);
        for (i, page) in buttons().enumerate() {
            // A page that is not in the bar shows itself on the button that leads to it.
            let current = page.map_or(folded, |page| page == shown);
            let (icon, accent) = match page {
                Some(page) => look(page),
                None if current => look(shown),
                None => (Icon::Grid, WHITE),
            };
            let action = page.map_or(Action::More, Action::Page);
            let size = if current { 20.0 } else { 6.0 };
            let x = lerp(dot + size / 2.0, left + 24.0 + 40.0 * i as f32);
            dot += size + 8.0;
            if open < 1.0 {
                let ink = if current { WHITE } else { DOT };
                let bounds = [x - size / 2.0, center - 3.0, x + size / 2.0, center + 3.0];
                self.fill_card(bounds, 3.0, self.ink(ink), 1.0 - open);
            }
            if open == 0.0 {
                continue;
            }
            let bounds = [x - 18.0, y + 3.0, x + 18.0, y + 33.0];
            let color = if current {
                self.card_alpha(bounds, 15.0, SURFACE, open);
                accent
            } else {
                let mut hot = d.fx.hover(action, v.now);
                if page.is_none() {
                    hot = hot.max(d.fx.drawer(v.now));
                }
                self.glow(bounds, open * hot);
                MUTED
            };
            self.icon(icon, [x, center], lerp(10.0, 18.0), self.ink(color), open);
        }
        if open == 0.0 {
            return;
        }
        let right = lerp(dots_left + dots + 8.0, left + width);
        self.card_alpha(
            [right - 49.0, y + 9.0, right - 48.0, y + 27.0],
            0.0,
            LINE,
            open,
        );
        self.glow(
            [right - 42.0, y + 3.0, right - 6.0, y + 33.0],
            open * d.fx.hover(Action::Settings, v.now),
        );
        let ink = self.ink(MUTED);
        self.icon(Icon::Settings, [right - 24.0, center], 18.0, ink, open);
    }
    /// A thin line between two parts of the closed notch.
    fn divider(&self, x: f32) {
        self.card([x, 9.0, x + 1.0, 23.0], 0.5, DOT);
    }
    fn live_minimal(&self, v: &View<'_>, d: &Dashboard) {
        let row = d.closed_rows().next().filter(|_| d.paused.is_none());
        let clock = d.config.display.clock;
        let time = Face::of(d).width(&self.fonts, &v.clock.time, 13.0, 650);
        let color = row.map(|r| agent(r.host).1);
        let icon = row.map(|r| agent(r.host).0);
        let ring = color.or((!clock).then_some(ACCENT));
        let width = match (ring, clock) {
            (Some(_), true) => 26.0 + time,
            (Some(_), false) => 17.0,
            (None, _) => time,
        };
        let mut x = 68.0 - width / 2.0;
        if let Some(color) = ring {
            if let Some(icon) = icon {
                self.orbit([x + 8.5, 14.0], 8.5, color, true);
                self.icon(icon, [x + 8.5, 14.0], 13.5, color, 1.0);
            } else {
                self.ring([x + 8.5, 14.0], 8.0, color, false);
            }
            x += 26.0;
        }
        if clock {
            self.time(d, [x, 18.5], &v.clock.time, (13.0, 650), Start);
        }
    }

    fn live_compact(&mut self, v: &View<'_>, d: &Dashboard, [width, center, split]: [f32; 3]) {
        let (id, frame) = d.frame(v.now);
        let id = id.filter(|_| d.config.display.show_agents);
        let row = id.and_then(|i| d.row(i));
        let left = d.left().filter(|_| d.paused.is_none());
        let temperature = weather::compact_width(&self.fonts, d);
        let mut weather = temperature > 0.0;
        let project = id
            .filter(|_| left.is_none() && d.config.agents.show_project_names)
            .and_then(|n| d.sessions.project(n));
        let clock = d.config.display.clock;
        let end = if clock {
            // The clock stands in the middle between both lines.
            let start = 2.0 * center - split;
            self.divider(start);
            self.divider(split);
            self.time(d, [center, 21.0], &v.clock.time, (15.0, 700), Middle);
            start - COMPACT_GAP
        } else {
            split - COMPACT_GAP
        };
        if left == Some(Page::Timer) {
            self.timer_compact(d);
        } else if left == Some(Page::Music) {
            let m = &d.audio;
            self.cover(d, v.now, 11.0, 4.0, 24.0);
            self.equalizer([43.0, 16.0], GOOD, m.playing);
            let title = if m.title.is_empty() { &m.app } else { &m.title };
            let shown = d.fx.track(v.now).min(d.fx.line(v.now));
            self.faded(shown, |s| {
                if let Some(shown) = d.sung.clone() {
                    s.sweep(
                        d,
                        v.now,
                        shown,
                        [SONG_LEFT, 21.0],
                        end - SONG_LEFT,
                        (13.0, 600),
                        Start,
                    );
                    return;
                }
                let width = s.fonts.measure(title, 13.0, 600).ceil() + 1.0;
                s.write(
                    [SONG_LEFT, 21.0],
                    width.min(end - SONG_LEFT),
                    title,
                    (13.0, 600, WHITE),
                    Start,
                );
                let x = SONG_LEFT + width + 5.0;
                // A sliver of a name is worse than none.
                let artist = format!("·  {}", m.artist);
                let least = s.fonts.measure(&artist, 12.0, 500).min(ARTIST_LEAST);
                if !m.artist.is_empty() && x + least <= end + 0.5 {
                    s.write([x, 21.0], end - x, &artist, (12.0, 500, MUTED), Start);
                }
            });
            if d.timing() {
                self.timer_line(d, width);
            }
        } else {
            let mut x = 16.0;
            let heading = project.or_else(|| clock.then_some(v.clock.date.as_str()));
            if let Some(heading) = heading {
                let (weight, color) = if project.is_some() {
                    (600, WHITE)
                } else {
                    (500, SOFT)
                };
                let width = self
                    .fonts
                    .measure(heading, 13.0, weight)
                    .ceil()
                    .min(end - x);
                let beside = if weather && weather_first(d) {
                    11.0 + temperature
                } else {
                    0.0
                };
                x += ((end - x - width - beside) / 2.0).max(0.0);
                self.write([x, 21.0], width, heading, (13.0, weight, color), Start);
                x += width + 11.0;
            }
            if weather && weather_first(d) {
                self.weather_compact(d, x, temperature);
                weather = false;
            } else if let Some(id) = id.filter(|_| heading.is_none()) {
                let label = d.label(id);
                self.write([x, 21.0], end - x, &label, (13.0, 500, SOFT), Start);
            }
        }
        let right = width - COMPACT_MARGIN;
        if let Some(label) = closed_label(d) {
            self.write([right, 20.5], 178.0, label, (12.0, 500, MUTED), End);
            return;
        }
        // An agent only appears here while it has a session. Its limits stay in the panel.
        let Some(row) = row else {
            let start = split + COMPACT_GAP;
            let mut center = (start + right) / 2.0;
            // A song or a timer takes the place of the date, which moves here if it fits.
            let tail = if weather { temperature } else { 26.0 };
            let line = right - tail - COMPACT_GAP;
            let date = self.fonts.measure(&v.clock.date, 13.0, 500).ceil();
            if clock && left.is_some() && start + date + COMPACT_GAP <= line {
                let middle = (split + line) / 2.0;
                self.divider(line);
                self.write(
                    [middle, 21.0],
                    date,
                    &v.clock.date,
                    (13.0, 500, SOFT),
                    Middle,
                );
                center = right - tail / 2.0;
            }
            if weather {
                self.weather_compact(d, center - temperature / 2.0, temperature);
            } else {
                self.buddy([center, 15.5], 8.5, Mood::of(d, unix_now()), 0.0);
            }
            return;
        };
        let count = d.closed_rows().count();
        // The weather stays in its own place while the agents take turns beside it.
        let mut end = right;
        let agent_left = split + COMPACT_GAP;
        if weather {
            end -= temperature;
            self.weather_compact(d, end, temperature);
            end -= 7.0;
            if count < 2 {
                self.divider(end);
                end -= 7.0;
            }
        }
        let ms = d.rotation.map(|(_, start)| {
            v.now.saturating_duration_since(start).as_secs_f32()
                * CARD_TRANSITION_MS as f32
                * 1000.0
                / d.config.agents.transition_ms.max(1) as f32
        });
        // One session needs no card. Several lie on a stack.
        let drop = if count > 1 {
            let right = if weather { end } else { end + 5.0 };
            let sheets = compact_sheets(agent_left - 5.0, right);
            end = right - 8.0;
            self.stack(&sheets[..count.min(3)], 13.0, ms)
        } else {
            2.0
        };
        let host = row.host;
        let (label, ink, window) = agent_value(d, &row);
        let index = d
            .closed_rows()
            .position(|r| Some(r.number) == id)
            .filter(|_| count > 1)
            .map(|i| format!("{}/{count}", i + 1));
        let (icon, color) = agent(host);
        self.nudge(0.0, drop);
        self.faded(frame.text_alpha, |s| {
            let mut end = end;
            if let Some(index) = &index {
                s.write([end, 18.0], 30.0, index, (11.0, 500, SOFT), End);
                end -= s.fonts.measure(index, 11.0, 500).ceil() + 6.0;
            }
            // The limit follows the name directly, so both read as one.
            let name = host.short();
            let name_width = s.fonts.measure(name, 12.0, 650).ceil() + 6.0;
            let window_width =
                window.map_or(0.0, |text| s.fonts.measure(text, 12.0, 500).ceil() + 4.0);
            let value_width = window_width + s.fonts.measure(&label, 12.0, 650).ceil();
            // A sliver of a name is worse than none, and the icon already tells the agent.
            let named = name_width + value_width <= end - agent_left - AGENT_SPACE + 0.5;
            let whole = AGENT_SPACE + if named { name_width } else { 0.0 } + value_width;
            let mut x = if count > 1 {
                agent_left
            } else {
                ((agent_left + end - whole) / 2.0).max(agent_left)
            };
            if row.status == ClaudeStatus::Working {
                s.orbit([x + AGENT_RING, 14.0], AGENT_RING, color, true);
            }
            s.icon(icon, [x + AGENT_RING, 14.0], AGENT_ICON, color, 1.0);
            x += AGENT_SPACE;
            if named {
                s.write([x, 18.0], name_width, name, (12.0, 650, WHITE), Start);
                x += name_width;
            }
            if let Some(window) = window {
                s.write([x, 18.0], window_width, window, (12.0, 500, MUTED), Start);
                x += window_width;
            }
            s.write([x, 18.0], end - x + 1.0, &label, (12.0, 650, ink), Start);
        });
        self.nudge(0.0, -drop);
    }
    fn live_body(&mut self, v: &View<'_>, d: &Dashboard, page: Page) {
        if !d.page_enabled(page) || (page == Page::Agents && !d.links.any()) {
            let title = if !d.status.is_empty() {
                d.status
            } else if !d.page_enabled(page) {
                "No pages enabled"
            } else {
                "No agent hooks installed"
            };
            let hot = d.fx.hover(Action::Settings, v.now);
            let ink = if hot > 0.5 { WHITE } else { ACCENT };
            self.buddy([270.0, 85.0], 17.0, Mood::of(d, unix_now()), d.scene(v.now));
            self.write([270.0, 127.0], 480.0, title, (16.0, 600, WHITE), Middle);
            self.write(
                [270.0, 150.0],
                480.0,
                "Open Settings",
                (12.0, 600, ink),
                Middle,
            );
        } else if page == Page::Music {
            self.music(v, d);
        } else if page == Page::Timer {
            self.timer(v, d);
        } else if page == Page::Shelf {
            // The copies come in from the right, the files return from the left.
            let shown = d.fx.view(v.now);
            let dx = (1.0 - shown) * if d.copies.shown { 22.0 } else { -22.0 };
            self.nudge(dx, 0.0);
            if d.copies.shown {
                self.faded(shown, |s| s.clips(v, d));
            } else {
                self.shelf(v, d);
            }
            self.nudge(-dx, 0.0);
        } else if page == Page::System {
            self.system(v, d);
        } else if page == Page::Weather {
            self.weather(v, d);
        } else if page == Page::Prayer {
            self.prayer(v, d);
        } else if page == Page::Tasks {
            self.todo(v, d);
        } else if page == Page::Sound {
            self.mixer(v, d);
        } else if page == Page::Capture {
            self.shots(v, d);
        } else if page == Page::Control {
            self.control(v, d);
        } else if d.idle() {
            self.buddy([270.0, 85.0], 17.0, Mood::of(d, unix_now()), d.scene(v.now));
            let hint = "Activity appears when an agent with hooks starts work.";
            self.write(
                [270.0, 127.0],
                480.0,
                "No active sessions",
                (16.0, 600, WHITE),
                Middle,
            );
            self.write([270.0, 150.0], 480.0, hint, (12.0, 500, MUTED), Middle);
        } else {
            // Usage comes in from the right, the list returns from the left.
            let shown = d.fx.view(v.now);
            let dx = (1.0 - shown)
                * if d.overview() || !d.showing_detail() {
                    -22.0
                } else {
                    22.0
                };
            self.nudge(dx, 0.0);
            self.faded(shown, |s| {
                if d.overview() {
                    s.limits(v, d);
                } else if d.showing_detail() {
                    s.usage(v, d);
                } else {
                    s.sessions(v, d);
                }
            });
            self.nudge(-dx, 0.0);
        }
    }
    /// The sign of an agent on a tile.
    fn mark(&self, [x, y]: [f32; 2], radius: f32, host: Host) {
        let (icon, tone) = agent(host);
        let bounds = [x - radius, y - radius, x + radius, y + radius];
        self.card(bounds, radius * 0.52, MARK);
        self.icon(icon, [x, y], radius, self.ink(tone), 1.0);
    }
    /// A status that ends at `x`. A ring turns in front of it while something is going on.
    fn status(&self, [x, y]: [f32; 2], text: &str, size: f32, color: u32, spin: bool) {
        let left = x - self.fonts.measure(text, size, 600);
        self.write([x, y], 200.0, text, (size, 600, color), End);
        let (x, y) = (left - 13.0, y - size * 0.36);
        if spin {
            self.ring([x, y], size * 0.4, color, true);
        } else {
            let dot = size * 0.2;
            self.card([x - dot, y - dot, x + dot, y + dot], dot, color);
        }
    }
    fn sessions(&self, v: &View<'_>, d: &Dashboard) {
        let turn = d.fx.card(v.now);
        let ms = turn.map(|(_, ms)| ms);
        let drop = self.stack(&PANEL[..d.rows.len().clamp(1, 3)], 15.0, ms);
        let hot = d.fx.hover(Action::Detail(true), v.now);
        self.glow([18.0, 51.0, 522.0, 133.0], hot);
        let row = turn
            .filter(|&(_, ms)| ms < 144.0)
            .map_or(d.front, |(old, _)| Some(old))
            .and_then(|id| d.row(id));
        if let Some(row) = row {
            self.nudge(0.0, drop);
            self.faded(face_text(ms), |s| {
                let (status, color) = state(row);
                let working = row.status == ClaudeStatus::Working;
                s.mark([52.0, 92.0], 21.0, row.host);
                s.write(
                    [86.0, 84.0],
                    220.0,
                    row.host.name(),
                    (17.0, 650, WHITE),
                    Start,
                );
                let label = d.session_caption(row.number);
                s.write([86.0, 107.0], 260.0, &label, (12.0, 500, MUTED), Start);
                if let Some(time) = elapsed(row) {
                    s.status([460.0, 84.0], status, 14.0, color, working);
                    s.write([460.0, 107.0], 110.0, &time, (13.0, 500, SOFT), End);
                } else {
                    s.status([460.0, 97.0], status, 14.0, color, working);
                }
                let pinned = d.pin == Some(row.number);
                let hot = d.fx.hover(Action::Pin(row.number), v.now);
                s.glow([474.0, 72.0, 512.0, 110.0], hot);
                let (icon, ink) = if pinned {
                    (Icon::Pinned, ACCENT)
                } else {
                    (Icon::Pin, MUTED)
                };
                s.icon(icon, [493.0, 91.0], 18.0, s.ink(ink), 1.0);
            });
            self.nudge(0.0, -drop);
        }
        let rows = d.visible_rows();
        for (i, row) in d.others().skip(d.offset).take(rows).enumerate() {
            let y = 175.0 + ROW * i as f32;
            if i > 0 {
                self.card([24.0, y - 22.0, 516.0, y - 21.0], 0.0, LINE);
            }
            let hot = d.fx.hover(Action::Select(row.number), v.now);
            self.glow([20.0, y - 19.0, 520.0, y + 19.0], hot);
            let (status, color) = state(*row);
            let working = row.status == ClaudeStatus::Working;
            let (icon, tone) = agent(row.host);
            self.icon(icon, [37.0, y], 15.0, self.ink(tone), 1.0);
            let name = row.host.name();
            self.write([58.0, y + 5.0], 118.0, name, (13.0, 600, WHITE), Start);
            let label = d.session_caption(row.number);
            self.write([180.0, y + 5.0], 180.0, &label, (12.0, 500, MUTED), Start);
            self.status([450.0, y + 5.0], status, 12.0, color, working);
            if let Some(time) = elapsed(*row) {
                self.write([518.0, y + 5.0], 64.0, &time, (12.0, 500, SOFT), End);
            }
        }
        self.scrollbar(d, LIST_TOP);
    }
    /// One limit with its bar and the time left, for agents without token counts.
    fn limit(&self, [x, y]: [f32; 2], meter: &Meter, now: i64) {
        let title = match meter.window {
            LimitWindow::FiveHour => "5-hour limit",
            _ => "Weekly limit",
        };
        self.write([x, y + 137.0], 120.0, title, (12.0, 500, MUTED), Start);
        self.gauge([x, y + 153.0], 224.0, meter, now, 5.0);
        let (text, ink) = percent(Some(meter), now).unwrap_or_else(|| ("—".into(), MUTED));
        let end = x + 224.0;
        self.write([end, y + 138.0], 90.0, &text, (15.0, 650, ink), End);
        let left = remaining(meter.resets_at, now);
        self.write([x, y + 178.0], 224.0, &left, (12.0, 500, MUTED), Start);
    }
    /// How much of a limit is used, as a bar.
    fn gauge(&self, [x, y]: [f32; 2], width: f32, meter: &Meter, now: i64, height: f32) {
        let radius = height / 2.0;
        self.card([x, y, x + width, y + height], radius, MARK);
        if let Some((_, ink)) = percent(Some(meter), now)
            && meter.used_percent >= 1.0
        {
            let ink = if ink == WHITE { GOOD } else { ink };
            let part = (width * meter.used_percent as f32 / 100.0).max(height);
            self.fill_card([x, y, x + part, y + height], radius, self.ink(ink), 1.0);
        }
    }
    /// The limits of every agent, whether it runs or not.
    fn limits(&self, v: &View<'_>, d: &Dashboard) {
        let now = unix_now();
        let rows = d.visible_rows();
        let all = d.limit_rows();
        for (i, row) in all.iter().skip(d.offset).take(rows).enumerate() {
            let (host, name, label, meters) = (row.host, row.name, row.label, row.meters);
            let y = LIMITS_TOP + 22.0 + ROW * i as f32;
            if i > 0 {
                self.card([24.0, y - 22.0, 516.0, y - 21.0], 0.0, LINE);
            }
            // Several groups of one agent keep their names, because they share the count.
            let today = d
                .today(host)
                .filter(|_| label.is_empty() && row.usage.is_some());
            let today = today.map(|count| format!("{} today", compact_number(count)));
            let label = today.as_deref().unwrap_or(label);
            if let Some(action) = row.usage {
                let hot = d.fx.hover(action, v.now);
                self.glow([18.0, y - 20.0, 522.0, y + 20.0], hot);
            }
            let (icon, tone) = agent(host);
            self.icon(icon, [36.0, y], 17.0, self.ink(tone), 1.0);
            let find = |window| meters.iter().find(|m| m.window == window);
            let (short, week) = (find(LimitWindow::FiveHour), find(LimitWindow::Weekly));
            // The fullest limit is the one worth waiting for.
            let fullest = short
                .into_iter()
                .chain(week)
                .max_by(|a, b| a.used_percent.total_cmp(&b.used_percent));
            let next = fullest.and_then(|m| m.resets_at);
            let mut detail = if !meters.is_empty() {
                remaining(next, now)
            } else if host == Host::Claude && !d.limits.status.is_empty() {
                d.limits.status.clone()
            } else {
                "No limits reported yet".into()
            };
            if !label.is_empty() {
                detail = format!("{label}  ·  {detail}");
            }
            self.write([56.0, y - 2.0], 190.0, name, (13.0, 600, WHITE), Start);
            self.write([56.0, y + 14.0], 200.0, &detail, (11.0, 500, MUTED), Start);
            for (x, title, meter) in [(262.0, "5h", short), (398.0, "Week", week)] {
                let Some(meter) = meter else { continue };
                let (text, ink) = percent(Some(meter), now).unwrap_or_else(|| ("—".into(), MUTED));
                self.write([x, y - 1.0], 50.0, title, (12.0, 500, MUTED), Start);
                self.write([x + 118.0, y - 1.0], 60.0, &text, (13.0, 650, ink), End);
                self.gauge([x, y + 8.0], 118.0, meter, now, 4.0);
            }
        }
        self.scrollbar(d, LIMITS_TOP);
    }
    /// Where the visible rows are in a longer list.
    fn scrollbar(&self, d: &Dashboard, top: f32) {
        let (count, rows) = (d.list_count(), d.visible_rows());
        if count > rows {
            let length = ROW * rows as f32 - 12.0;
            let top = top + 6.0;
            let thumb = length * rows as f32 / count as f32;
            let y = top + length * d.offset as f32 / count as f32;
            self.card([528.0, top, 531.0, top + length], 1.5, CARD);
            self.card([528.0, y, 531.0, y + thumb], 1.5, MUTED);
        }
    }
    fn usage(&self, v: &View<'_>, d: &Dashboard) {
        let now = unix_now();
        let row = d.detail_row();
        // Without a list to return to, the header starts at the margin.
        let x = if d.returns() {
            let hot = d.fx.hover(Action::Detail(false), v.now);
            let ink = if hot > 0.5 { WHITE } else { MUTED };
            self.icon(Icon::Left, [26.0, 78.0], 17.0, self.ink(ink), 1.0);
            65.0
        } else {
            42.0
        };
        let working = row.is_some_and(|r| r.status == ClaudeStatus::Working);
        let host = d.detail_host();
        let (group, meters) = d.detail_limits();
        self.mark([x, 78.0], 18.0, host);
        self.write(
            [x + 29.0, 75.0],
            200.0,
            host.name(),
            (16.0, 650, WHITE),
            Start,
        );
        let label = row.map_or_else(
            || {
                match (group, host) {
                    // Codex counts for the account, on every device that uses it.
                    ("", Host::Codex) => "This account",
                    ("", Host::Claude) if d.rows.is_empty() => "No active sessions",
                    ("", _) => "On this PC",
                    (group, _) => group,
                }
                .into()
            },
            |r| d.session_caption(r.number),
        );
        self.write(
            [x + 29.0, 95.0],
            400.0 - x,
            &label,
            (12.0, 500, MUTED),
            Start,
        );
        let (status, color) = row.map_or(("Idle", MUTED), state);
        let status = match row.and_then(elapsed) {
            Some(time) => format!("{status}  ·  {time}"),
            None => status.into(),
        };
        if row.is_some() || d.rows.is_empty() {
            self.status([516.0, 81.0], &status, 14.0, color, working);
        }
        if d.plain_detail() {
            self.card([24.0, 113.0, 516.0, 114.0], 0.0, LINE);
            if meters.is_empty() {
                let note = if host.reports_limits() {
                    "No limits reported yet"
                } else {
                    "This agent does not report account limits"
                };
                self.write([24.0, 141.0], 492.0, note, (12.0, 500, MUTED), Start);
            }
            for (i, meter) in meters.iter().enumerate() {
                self.limit([24.0 + 252.0 * i as f32, 0.0], meter, now);
            }
            return;
        }

        let session = row.and_then(|r| d.sessions.session_id(r.number));
        let amounts = if host == Host::Claude {
            [
                match session {
                    Some(_) if session == d.usage.session_id.as_deref() => d.usage.session,
                    Some(_) => None,
                    None => d.usage.week,
                },
                d.usage.five_hour,
                None,
                d.usage.today,
            ]
        } else {
            [None; 4]
        };
        let tokens = d.tokens(host);
        let own = tokens.zip(session).and_then(|(tokens, id)| {
            let mut sessions = tokens.sessions.iter();
            sessions.find_map(|(known, count)| (known == id).then_some(*count))
        });
        // Agents that do not count a session show the week instead.
        let whole = session.is_none() || (host != Host::Claude && own.is_none());
        let counts = if host == Host::Claude {
            [0, 1, 2, 3].map(|i| amounts[i].map(|t: Totals| t.tokens()))
        } else {
            let week = tokens.and_then(|t| t.week);
            [own.or(week), None, None, tokens.and_then(|t| t.today)]
        };
        let cost = |t: &Totals| {
            if d.config.claude.show_cost && t.tokens() > 0 {
                t.cost_label().replace('≈', "≈ ")
            } else {
                String::new()
            }
        };
        let first = if whole { "Last 7 days" } else { "This session" };
        for (i, title) in [first, "5-hour limit", "Weekly limit", "Today"]
            .into_iter()
            .enumerate()
        {
            let x = 24.0 + i as f32 * 126.0;
            if i > 0 {
                self.card([x - 10.0, 120.0, x - 9.0, 199.0], 0.0, LINE);
            }
            let (value, sub, ink, tint) = if i == 0 || i == 3 {
                match counts[i] {
                    Some(count) => (
                        format!("{} tok", compact_number(count)),
                        amounts[i].as_ref().map_or_else(String::new, cost),
                        WHITE,
                        MUTED,
                    ),
                    // Codex counts on its own servers, and tells a day hours later.
                    None if host == Host::Codex && tokens.is_some() => {
                        ("—".into(), "Not reported yet".into(), WHITE, MUTED)
                    }
                    None => ("—".into(), "No data".into(), WHITE, MUTED),
                }
            } else {
                let window = if i == 1 {
                    LimitWindow::FiveHour
                } else {
                    LimitWindow::Weekly
                };
                let meter = meters.iter().find(|m| m.window == window);
                match percent(meter, now) {
                    Some((text, color)) => (
                        format!("{text} used"),
                        remaining(meter.and_then(|m| m.resets_at), now),
                        color,
                        ACCENT,
                    ),
                    None => ("—".into(), "Unavailable".into(), WHITE, MUTED),
                }
            };
            self.write([x, 133.0], 112.0, title, (12.0, 500, MUTED), Start);
            self.write([x, 162.0], 114.0, &value, (18.0, 650, ink), Start);
            self.write([x, 187.0], 114.0, &sub, (12.0, 500, tint), Start);
        }

        let details = d.hover.map(|i| match i {
            1 => {
                let reset = meters
                    .iter()
                    .find(|m| m.window == LimitWindow::FiveHour)
                    .and_then(|m| m.resets_at)
                    .and_then(local_reset);
                let used = amounts[1].map(|t| {
                    let tokens = compact_number(t.tokens());
                    format!("{tokens} tokens here   {}", cost(&t))
                });
                [used, reset.map(|r| format!("Resets {r}"))]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("   ·   ")
            }
            2 => meters
                .iter()
                .filter(|m| m.window != LimitWindow::FiveHour)
                .filter_map(|m| {
                    let reset = m.resets_at.and_then(local_reset)?;
                    let (used, _) = percent(Some(m), now)?;
                    let name = match &m.window {
                        LimitWindow::WeeklyScoped { model, .. } => model.as_deref()?,
                        _ => "All models",
                    };
                    Some(format!("{name} {used}, resets {reset}"))
                })
                .collect::<Vec<_>>()
                .join("   ·   "),
            _ => amounts
                .get(i)
                .copied()
                .flatten()
                .map_or_else(String::new, |t| {
                    format!(
                        "Input {}   ·   Output {}   ·   Cache write {}   ·   Cache read {}",
                        compact_number(t.input),
                        compact_number(t.output),
                        compact_number(t.cache_write),
                        compact_number(t.cache_read)
                    )
                }),
        });
        if let Some(details) = details.filter(|s| !s.is_empty()) {
            self.write([24.0, 229.0], 492.0, &details, (12.0, 500, SOFT), Start);
            return;
        }
        let updated = meters.iter().map(|m| m.observed_at).max();
        let updated = match updated.map(|at| (now - at) / 60) {
            None => "No limit data".to_owned(),
            Some(minutes) if minutes < 1 => "Updated just now".into(),
            Some(minutes) => format!("Updated {minutes} min ago"),
        };
        let mut status = if host != Host::Claude {
            updated
        } else if !d.status.is_empty() {
            d.status.to_owned()
        } else if !d.limits.status.is_empty() {
            d.limits.status.clone()
        } else {
            updated
        };
        for m in d.scopes().filter(|_| host == Host::Claude) {
            if let LimitWindow::WeeklyScoped {
                model: Some(model), ..
            } = &m.window
                && let Some((used, _)) = percent(Some(m), now)
            {
                status += &format!("   ·   {model} {used}");
            }
        }
        let hot = d.fx.hover(Action::Refresh, v.now);
        let ink = if hot > 0.5 { WHITE } else { MUTED };
        self.write([24.0, 229.0], 320.0, &status, (12.0, 500, ink), Start);
        if d.config.claude.show_cost && host == Host::Claude {
            let note = "Estimate at API rates";
            self.write([516.0, 229.0], 160.0, note, (12.0, 500, MUTED), End);
        }
    }
    fn music(&mut self, v: &View<'_>, d: &Dashboard) {
        let m = &d.audio;
        if m.app.is_empty() {
            let (title, hint) = if m.available {
                (
                    "Nothing playing",
                    "Play something in Spotify, a browser or another media app.",
                )
            } else {
                ("Windows media unavailable", "Restart Zenlid to try again.")
            };
            self.icon(Icon::Music, [270.0, 83.0], 28.0, self.ink(MUTED), 1.0);
            self.write([270.0, 127.0], 480.0, title, (16.0, 600, WHITE), Middle);
            self.write([270.0, 150.0], 480.0, hint, (12.0, 500, MUTED), Middle);
            return;
        }
        self.cover(d, v.now, 20.0, 49.0, 72.0);
        // A new track rises into place. The controls below never move.
        let fresh = d.fx.track(v.now);
        let y = 5.0 * (1.0 - fresh);
        let action = |control| Action::Player(m.generation, control);
        let end = d.aside().last().map_or(520.0, |(_, center)| center - 24.0);
        let room = end - 110.0;
        let source_hot = d.fx.hover(action(Control::Cycle), v.now);
        self.faded(fresh, |s| {
            let title = if m.title.is_empty() { &m.app } else { &m.title };
            s.write([110.0, 79.0 + y], room, title, (19.0, 650, WHITE), Start);
            let line = if m.artist.is_empty() {
                m.app.clone()
            } else {
                format!("{}   ·   {}", m.artist, m.app)
            };
            let ink = mix(MUTED, WHITE, source_hot);
            s.write([110.0, 101.0 + y], room, &line, (13.0, 500, ink), Start);
        });
        for (button, x) in d.aside() {
            let y = ASIDE_Y;
            let hot = d.fx.hover(button, v.now);
            self.glow([x - 18.0, y - 18.0, x + 18.0, y + 18.0], hot);
            self.icon(Icon::Switch, [x, y], 19.0, self.ink(SOFT), 1.0);
        }
        let y = TRANSPORT_CENTER_Y;
        if let Some((volume, volume_hot)) = d.volume_slider(v.now) {
            self.faded(volume_hot, |s| {
                let start = VOLUME_TRACK.start;
                let end = VOLUME_TRACK.end;
                let x = start + (end - start) * volume;
                s.card([start, y - 2.5, end, y + 2.5], 2.5, LINE);
                if volume > 0.0 {
                    s.card([start, y - 2.5, x, y + 2.5], 2.5, MUSIC);
                }
                s.card([x - 4.5, y - 4.5, x + 4.5, y + 4.5], 4.5, WHITE);
            });
        }
        for (button, x) in d.music_buttons() {
            let hot = d.fx.hover(button, v.now);
            self.glow([x - 18.0, y - 20.0, x + 18.0, y + 20.0], hot);
            let (icon, ink) = match button {
                Action::Lyrics if d.config.audio.online_lyrics => (Icon::Lyrics, MUSIC),
                Action::Lyrics => (Icon::Lyrics, SOFT),
                _ if m.muted => (Icon::Muted, MUSIC),
                _ => (Icon::Speaker, SOFT),
            };
            self.icon(icon, [x, y], 19.0, self.ink(ink), 1.0);
        }
        if let Some(end) = m.seek_duration() {
            let pos = d.seek.unwrap_or_else(|| m.position(v.now)).clamp(0.0, end);
            let x = TIMELINE.start + (TIMELINE.end - TIMELINE.start) * (pos / end) as f32;
            // High contrast needs an outlined track to set it apart from the fill.
            let track = if self.contrast.is_some() {
                SURFACE
            } else {
                LINE
            };
            self.card([TIMELINE.start, 145.0, TIMELINE.end, 150.0], 2.5, track);
            if x - TIMELINE.start >= 1.0 {
                self.card([TIMELINE.start, 145.0, x, 150.0], 2.5, WHITE);
            }
            let grown = if d.seek.is_some() {
                1.0
            } else {
                d.fx.hover(action(Control::Seek), v.now)
            };
            let r = 5.0 + 1.5 * grown;
            self.card([x - r, 147.5 - r, x + r, 147.5 + r], r, WHITE);
            self.write(
                [20.0, 152.0],
                48.0,
                &timecode(pos),
                (12.0, 550, SOFT),
                Start,
            );
            let left = format!("−{}", timecode(end - pos));
            self.write([520.0, 152.0], 56.0, &left, (12.0, 500, SOFT), End);
        }
        for (control, x) in TRANSPORT {
            let enabled = d.control(control);
            let hot = d.fx.hover(action(control), v.now);
            let down = v.down == Some(action(control));
            // Filled icons overlap their own outline, so dim the color instead of the opacity.
            let (alpha, off) = match (enabled, self.contrast) {
                (true, _) => (1.0, None),
                (false, None) => (1.0, Some(0x55555a)),
                (false, Some(_)) => (0.35, None),
            };
            if control == Control::Toggle {
                let r = if down { 20.5 } else { 22.0 + 0.8 * hot };
                let fill = off.unwrap_or(WHITE);
                self.card_alpha([x - r, y - r, x + r, y + r], r, fill, alpha);
                let ink = self.contrast.map_or(0, |c| c.background);
                let icon = if m.playing { Icon::Pause } else { Icon::Play };
                self.icon(icon, [x, y], 19.0, ink, 1.0);
                continue;
            }
            let (icon, active, size, rest) = match control {
                Control::Shuffle => (Icon::Shuffle, m.shuffle == Some(true), 18.0, MUTED),
                Control::Previous => (Icon::Previous, false, 22.0, WHITE),
                Control::Next => (Icon::Next, false, 22.0, WHITE),
                _ => match m.repeat.as_deref() {
                    Some("One") => (Icon::RepeatOne, true, 18.0, MUTED),
                    repeat => (Icon::Repeat, repeat == Some("All"), 18.0, MUTED),
                },
            };
            self.glow([x - 20.0, y - 20.0, x + 20.0, y + 20.0], hot);
            let ink = self.ink(off.unwrap_or(if active { MUSIC } else { rest }));
            let size = size - if down { 2.0 } else { 0.0 };
            self.icon(icon, [x, y], size, ink, alpha);
            if active {
                // The mode stays readable without its color.
                self.card([x - 1.5, y + 14.0, x + 1.5, y + 17.0], 1.5, MUSIC);
            }
        }
        if d.config.audio.online_lyrics {
            self.words(v, d);
        }
    }
    fn words(&self, v: &View<'_>, d: &Dashboard) {
        let rows = d.lyric_rows();
        let height = d.lyric_row_height();
        let (size, baseline): (f32, f32) = if d.config.audio.lyrics_expanded {
            (12.0, 10.0)
        } else {
            (15.0, 18.0)
        };
        let base = |row: usize| LYRICS_TOP + height * row as f32 + baseline;
        let note = match (&d.track, &d.words) {
            (None, _) if !d.unknown => "Waiting for the player…",
            (None, _) => "No lyrics for this source",
            (_, Words::Searching) => {
                let text = "Loading…";
                // The ring takes 19 DIP in front of the text.
                let half = (self.fonts.measure(text, 13.0, 600) + 19.0) / 2.0;
                self.status([270.0 + half, LYRICS_TOP + 6.0], text, 13.0, SOFT, true);
                return;
            }
            (_, Words::Offline) => "Lyrics unavailable. Zenlid will try again.",
            (_, Words::Found(Lyrics::Missing)) => "No lyrics found",
            (_, Words::Found(Lyrics::Instrumental)) => "Instrumental",
            (_, Words::Found(Lyrics::Plain(lines))) => {
                self.write(
                    [270.0, 129.0],
                    190.0,
                    "Unsynced · scroll manually",
                    (12.0, 500, MUTED),
                    Middle,
                );
                let visible = lines.iter().skip(d.words_offset).take(rows);
                for (row, line) in visible.enumerate() {
                    self.write(
                        [270.0, base(row)],
                        460.0,
                        line,
                        (size.min(14.0), 500, SOFT),
                        Middle,
                    );
                }
                if lines.len() > rows {
                    // These lines have no times, so the wheel moves them.
                    let track = height * rows as f32 - 8.0;
                    let thumb = (track * rows as f32 / lines.len() as f32).max(12.0);
                    let past = d.words_offset as f32 / (lines.len() - rows) as f32;
                    let top = LYRICS_TOP + 4.0 + (track - thumb) * past;
                    self.card([513.0, top, 516.0, top + thumb], 1.5, LINE);
                }
                return;
            }
            (_, Words::Found(Lyrics::Synced(lines))) => {
                let active = d.line.filter(|_| d.lyrics_timed());
                for row in 0..rows {
                    let Some(index) = d.synced_index(row, lines.len()) else {
                        continue;
                    };
                    let at = [270.0, base(row)];
                    let text = lines[index].text.as_str();
                    let current = active == Some(index);
                    if current && !text.is_empty() {
                        let progress = d.fx.line(v.now);
                        let at = [at[0], at[1] + 8.0 * (1.0 - progress)];
                        self.faded(0.35 + 0.65 * progress, |s| {
                            s.sweep(d, v.now, 0..text.len(), at, 480.0, (size, 650), Middle);
                        });
                    } else {
                        let (weight, ink) = if current {
                            (650, WHITE)
                        } else {
                            let line = Action::Line(d.audio.generation, index);
                            let rest = if active.is_some() { MUTED } else { SOFT };
                            (500, mix(rest, WHITE, d.fx.hover(line, v.now)))
                        };
                        let text = if text.is_empty() { "♪" } else { text };
                        self.write(at, 480.0, text, (size, weight, ink), Middle);
                    }
                }
                if lines.len() > rows {
                    let track = height * rows as f32 - 8.0;
                    let thumb = (track * rows as f32 / lines.len() as f32).max(12.0);
                    let last = lines.len() - rows;
                    let first = d.synced_index(0, lines.len()).unwrap_or(0).min(last);
                    let top = LYRICS_TOP + 4.0 + (track - thumb) * first as f32 / last as f32;
                    self.card([513.0, top, 516.0, top + thumb], 1.5, LINE);
                }
                return;
            }
        };
        self.write(
            [270.0, LYRICS_TOP + 6.0],
            480.0,
            note,
            (13.0, 500, MUTED),
            Middle,
        );
    }
    /// Writes the line being sung. The color follows the singer from left to right.
    #[expect(clippy::too_many_arguments, reason = "the same parts as `write`")]
    fn sweep(
        &self,
        d: &Dashboard,
        now: Instant,
        shown: std::ops::Range<usize>,
        at: [f32; 2],
        width: f32,
        (size, weight): (f32, u16),
        anchor: Anchor,
    ) {
        let Some((text, from, to, part)) = d.sweep(shown, now) else {
            return;
        };
        let measure = |end| self.fonts.measure_part(text, end, size, weight);
        let (whole, start) = (measure(text.len()).min(width), measure(from));
        let left = if anchor == Middle {
            at[0] - whole / 2.0
        } else {
            at[0]
        };
        let edge = left + start + (measure(to) - start) * part;
        self.write(at, width, text, (size, weight, REST), anchor);
        // SAFETY: The clip is nested in the active draw batch and popped right after the text.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([left - 2.0, at[1] - size * 1.2, edge, at[1] + size * 0.5]),
                D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
            self.write(at, width, text, (size, weight, WHITE), anchor);
            self.target.PopAxisAlignedClip();
        }
    }
    pub(super) fn cover(&mut self, d: &Dashboard, now: Instant, x: f32, y: f32, edge: f32) {
        let radius = if edge < 40.0 { 5.0 } else { 9.0 };
        if self.artwork.is_none()
            && let Some(a) = &d.audio.artwork
        {
            self.artwork = self.upload(a).map(|brush| (a.clone(), brush));
        }
        let shown = self.artwork.as_ref().map_or(0.0, |_| d.fx.cover(now));
        if shown < 1.0 {
            self.card([x, y, x + edge, y + edge], radius, SURFACE);
            let icon = edge * if edge < 40.0 { 0.6 } else { 0.33 };
            let center = [x + edge / 2.0, y + edge / 2.0];
            self.icon(Icon::Music, center, icon, self.ink(MUSIC), 1.0 - shown);
        }
        if let Some((a, brush)) = &self.artwork {
            // A plain square keeps the cover's place when the picture is wider or taller.
            let radius = if a.width == a.height {
                radius
            } else {
                self.card_alpha([x, y, x + edge, y + edge], radius, CARD, shown);
                0.0
            };
            self.picture(a, brush, [x, y], edge, radius, shown);
        }
    }
    /// Copies a decoded picture to the graphics device.
    pub(super) fn upload(&self, a: &Artwork) -> Option<ID2D1BitmapBrush1> {
        if a.width == 0
            || a.height == 0
            || a.bgra.len() as u64 != u64::from(a.width) * u64::from(a.height) * 4
        {
            return None;
        }
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let size = D2D_SIZE_U {
            width: a.width,
            height: a.height,
        };
        // SAFETY: The worker owns the checked, tightly packed BGRA buffer through the
        // synchronous copy. The brush retains the bitmap on the same device.
        unsafe {
            self.target
                .CreateBitmap(size, Some(a.bgra.as_ptr().cast()), 4 * a.width, &props)
                .and_then(|bitmap| self.target.CreateBitmapBrush(&bitmap, None, None))
        }
        .ok()
    }
    /// Draws a whole picture centered in a square, without cropping it.
    pub(super) fn picture(
        &self,
        a: &Artwork,
        brush: &ID2D1BitmapBrush1,
        [x, y]: [f32; 2],
        edge: f32,
        radius: f32,
        alpha: f32,
    ) {
        let scale = edge / a.width.max(a.height) as f32;
        let dx = (edge - scale * a.width as f32) / 2.0;
        let dy = (edge - scale * a.height as f32) / 2.0;
        let bounds = D2D1_ROUNDED_RECT {
            rect: rect([x + dx, y + dy, x + edge - dx, y + edge - dy]),
            radiusX: radius,
            radiusY: radius,
        };
        let mut transform = Default::default();
        // SAFETY: The brush belongs to this device and stays cached until after EndDraw.
        // Its transform maps bitmap pixels to the picture, before the context's own.
        unsafe {
            self.target.GetTransform(&mut transform);
            transform.M11 = scale;
            transform.M22 = scale;
            transform.M31 = x + dx;
            transform.M32 = y + dy;
            brush.SetTransform(&transform);
            brush.SetInterpolationMode1(D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
            brush.SetOpacity(alpha * self.brush.GetOpacity());
            self.target.FillRoundedRectangle(&bounds, brush);
        }
    }
}
#[cfg(test)]
#[test]
fn closed_notch_is_as_wide_as_its_content() {
    let fonts = super::r#type::Type::new().expect("DirectWrite factory");
    let clock = Clock {
        date: "Wed, 30 Sep".into(),
        time: "10:58 PM".into(),
    };
    let mut d = Dashboard::benchmark(false, false);
    let idle = fit(&fonts, &d, &clock);
    assert!(idle.width < 320, "{}", idle.width);
    d.audio.app = "Player".into();
    let mut song = |title: &str, artist: &str, most: u32| {
        (d.audio.title, d.audio.artist) = (title.into(), artist.into());
        d.config.display.title_width = most;
        let fit = fit(&fonts, &d, &clock);
        // The clock keeps the middle, with room for its own content on each side.
        assert!(SONG_LEFT < fit.center && fit.center < fit.split);
        assert_eq!(fit.center, f32::from(fit.width) / 2.0);
        fit.width
    };
    assert!(song("Jungle", "", 130) < song("Jungle Remix", "", 130));
    assert!(song("Jungle", "", 130) < song("Jungle", "Drake", 130));
    let long = "A long title ".repeat(9);
    assert_eq!(
        song(&long, "Drake", 130),
        song(&long.repeat(2), "Artist", 130)
    );
    assert!(song(&long, "Drake", 90) < song(&long, "Drake", 240));
}
