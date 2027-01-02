mod control;

pub use control::{PLAYER_BUTTONS, Slider, Tile, drawer, drawer_cell, knob_track, slider_bar};

use crate::{
    accounts::Gauges,
    capture::{Saved, Shot, What},
    clock,
    control::Controls,
    files::{Inspect, Look},
    hud::{Level, Loudness},
    media::{MediaCommand, MediaSnapshot},
    mixer::{Channel, Mix, Scope, Set},
    quota::{QuotaCommand, QuotaUpdate},
    render::{Mood, Page, STOPS, tour_label},
    runtime::{Change, Command, Diagnostics, Runtime, unix_ms, unix_now},
    transcripts::UsageSnapshot,
    weather::Report,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    ops::Range,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use zenlid_core::{
    CARD_TRANSITION_MS, ClaudeRow, ClaudeSessions, ClaudeSnapshot, ClaudeStatus, LimitAlertKind,
    LimitWindow, Meter, Moment, NOTICE_LIFETIME, NotchMode, Notice, NoticeQueue, SessionNotice,
    accounts::{Tokens, provider_host, same_account},
    agents::{Host, Links},
    battery::Battery,
    card_frame,
    chime::Tone,
    clips::{Clip, Clips, Copied},
    config::{self, Config, LYRICS_OFFSET_LIMIT_MS},
    hijri::{self, Crescent, Fast, Hijri},
    lyrics::{self, Lyrics, Track},
    pomodoro::Phase,
    prayer::{self, Prayer},
    shelf::Shelf,
    system::{Part, System},
    theme::Theme,
    timer::{Alarm, FOCUS_PRESETS, Mode, PRESETS, Timer, Typed},
    todo::{Field, Task, Todo},
    tokens::Totals,
    weather::Forecast,
};
use zenlid_hook::{pipe::LiveEvent, sound};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    /// The arrows at both edges of the panel.
    Turn(Page),
    /// The button of the bar with the tabs that have no room there.
    More,
    Open(Option<u64>),
    Detail(bool),
    /// Show the limits of every agent, or go back to the sessions.
    Limits(bool),
    /// What an agent used on this PC, whichever session runs. Agents with several groups of
    /// limits have one entry each.
    Usage(Host, usize),
    Banner(u64),
    Pin(u64),
    Select(u64),
    List(i32),
    Refresh,
    Settings,
    Player(u64, Control),
    /// Turn lyrics on or off.
    Lyrics,
    /// Adjust the current player's volume.
    Volume,
    /// Play from a line of the lyrics.
    Line(u64, usize),
    Timer(TimerControl),
    Shelf(ShelfAction),
    Clip(ClipAction),
    /// Show another GPU or drive.
    Gauge(Part),
    Span(Span),
    Tour(Tour),
    Todo(TodoAction),
    Mix(MixAction),
    /// Take a screenshot.
    Shot(What),
    /// Show the last screenshot in its folder.
    ShowShot,
    /// The last screenshot itself: a click opens it, and a drag takes it to another app.
    ShotFile,
    Tile(Tile),
    /// The brightness of a display.
    Light(u64),
}
/// What the pointer does to a volume on the Sound page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MixAction {
    Level(Channel),
    Mute(Channel),
}
/// The card with the volume of the PC, and its slider.
pub const MIX_CARD: [f32; 4] = [19.0, 49.0, 521.0, 109.0];
pub const MIX_TRACK: Range<f32> = 72.0..506.0;
pub const MIX_LINE: f32 = 90.0;
const MIX_TOP: f32 = 117.0;
const MIX_ROW: f32 = 38.0;
pub const MIX_ROWS: usize = 5;
/// The slider of an app. Its name is to the left.
pub const APP_TRACK: Range<f32> = 176.0..412.0;
/// How far one step of the wheel goes, as on the speaker of the taskbar.
const MIX_STEP: f32 = 0.02;
/// Bounds of a row below the card.
pub fn mix_row(index: usize) -> [f32; 4] {
    let top = MIX_TOP + MIX_ROW * index as f32;
    [19.0, top, 521.0, top + MIX_ROW - 3.0]
}
/// The buttons of the Screenshots page.
pub const SHOTS: [(What, [f32; 4]); 3] = [
    (What::Screen, [19.0, 51.0, 181.0, 143.0]),
    (What::Area, [189.0, 51.0, 351.0, 143.0]),
    (What::All, [359.0, 51.0, 521.0, 143.0]),
];
/// The card of the last screenshot, and the button on it.
pub const LAST_SHOT: [f32; 4] = [19.0, 151.0, 521.0, 219.0];
pub const SHOW_SHOT: [f32; 4] = [404.0, 171.0, 511.0, 199.0];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TodoAction {
    /// Click into the line for a new task.
    Write,
    /// The plus beside that line.
    Add,
    Toggle(u64),
    Remove(u64),
    /// Remove everything that is finished.
    Clear,
}
/// The buttons of the tour for new users.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tour {
    Close,
    Back,
    Next,
    /// Open the page of Settings that belongs to a stop.
    Link,
}
pub const TOUR_BUTTONS: [(Tour, [f32; 4]); 4] = [
    (Tour::Close, [20.0, 200.0, 80.0, 230.0]),
    (Tour::Back, [366.0, 200.0, 426.0, 230.0]),
    (Tour::Next, [430.0, 200.0, 520.0, 230.0]),
    (Tour::Link, [218.0, 151.0, 366.0, 179.0]),
];
/// Which part of the forecast the Weather page shows.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Span {
    #[default]
    Today,
    Tomorrow,
    Week,
}
pub const SPANS: [(Span, [f32; 4]); 3] = [
    (Span::Today, [22.0, 54.0, 90.0, 80.0]),
    (Span::Tomorrow, [90.0, 54.0, 178.0, 80.0]),
    (Span::Week, [178.0, 54.0, 246.0, 80.0]),
];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShelfAction {
    /// The body of an item: double-click to open, or drag.
    Item(u64),
    Remove(u64),
    Scroll(i32),
    Clear,
}
/// The other half of the Shelf page: what was copied lately.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ClipAction {
    /// Show the copies, or the files again.
    Show(bool),
    /// Start to keep copies.
    Keep,
    Copy(u64),
    Remove(u64),
    Clear,
}
/// The switch in the header of the Shelf page.
pub const SHELF_SWITCH: [(bool, [f32; 4]); 2] = [
    (false, [346.0, 12.0, 396.0, 37.0]),
    (true, [396.0, 12.0, 474.0, 37.0]),
];
pub const CLIP_TOP: f32 = 51.0;
pub const CLIP_ROW: f32 = 38.0;
pub const CLIP_ROWS: usize = 5;
pub const KEEP_CLIPS: [f32; 4] = [220.0, 158.0, 320.0, 188.0];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TimerControl {
    /// Choose a length in minutes.
    Set(u32),
    /// Change the length by minutes.
    Step(i32),
    /// Start, pause or resume.
    Toggle,
    Reset,
    /// Go to the next phase.
    Skip,
    Mode(Mode),
    /// Type a time.
    Type,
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
    (Control::Shuffle, 170.0),
    (Control::Previous, 220.0),
    (Control::Toggle, 270.0),
    (Control::Next, 320.0),
    (Control::Repeat, 370.0),
];
/// The modes of the Timer page side by side. They wait while one of them runs.
pub const MODES: [(Mode, [f32; 4]); 3] = [
    (Mode::Focus, [146.0, 54.0, 226.0, 80.0]),
    (Mode::Stopwatch, [226.0, 54.0, 314.0, 80.0]),
    (Mode::Countdown, [314.0, 54.0, 394.0, 80.0]),
];
/// The big time. A click there lets someone type another one.
pub const DIAL: [f32; 4] = [146.0, 94.0, 388.0, 156.0];
const TOGGLE: [f32; 4] = [400.0, 98.0, 448.0, 146.0];
const RESET: [f32; 4] = [470.0, 105.0, 504.0, 139.0];
const SKIP: [f32; 4] = [438.0, 168.0, 506.0, 196.0];
const LESS: [f32; 4] = [92.0, 168.0, 126.0, 196.0];
const MORE: [f32; 4] = [414.0, 168.0, 448.0, 196.0];
fn preset(index: usize) -> [f32; 4] {
    let left = 134.0 + 68.0 * index as f32;
    [left, 168.0, left + 64.0, 196.0]
}
/// How the last attempt to get a forecast went.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Outlook {
    #[default]
    Checking,
    Ready,
    Offline,
    NoLocation,
}
/// The lyrics of the current song.
#[derive(Default)]
pub enum Words {
    #[default]
    Searching,
    Found(Lyrics),
    Offline,
}
const MUSIC_HEIGHT: f32 = 288.0;
/// Body heights keep the lyric rows above the footer, with room for a notification banner.
const MUSIC_LYRICS_HEIGHT: f32 = 366.0;
const MUSIC_EXPANDED_LYRICS_HEIGHT: f32 = 380.0;
const COMPACT_LYRIC_ROWS: usize = 3;
const EXPANDED_LYRIC_ROWS: usize = 7;
pub const LYRICS_TOP: f32 = 225.0;
const LYRIC_ROW: f32 = 26.0;
const EXPANDED_LYRIC_ROW: f32 = 15.0;
/// Letters that fit beside the cover in the closed notch.
const CLOSED_COLUMNS: usize = 25;
/// Seconds after which a temperature is too old for the closed notch.
const WEATHER_CLOSED_AGE: i64 = 3 * 3600;
/// What a [`Fasting`] was calculated from: the day, the choices and the rule for the moon.
type FastKey = (i64, config::Fasting, Crescent);

/// What a day means for someone who fasts.
#[derive(Clone, Copy)]
pub struct Fasting {
    pub date: Hijri,
    pub today: Option<Fast>,
    /// The first fast after today, and the days until then.
    pub next: Option<(i64, Fast)>,
    /// Minutes from imsak to Fajr. Zero where nobody uses it.
    pub imsak: u32,
}

/// How long a prayer that has started is still news, in seconds.
const PRAYER_PATIENCE: i64 = 5 * 60;
/// How long the mascot stays with a prayer that has started, in seconds.
const PRAYER_NEWS: i64 = 10 * 60;
/// Shelf items that fit side by side.
pub const TILES: usize = 5;
/// Bounds of a visible shelf item.
pub fn tile(index: usize) -> [f32; 4] {
    let left = 32.0 + 96.0 * index as f32;
    [left, 57.0, left + 92.0, 163.0]
}
/// The line for a new task, and the place of the first task below it.
pub const DRAFT: [f32; 4] = [19.0, 49.0, 375.0, 83.0];
pub const TODO_TOP: f32 = 90.0;
pub const TODO_ROW: f32 = 36.0;
pub const TODO_ROWS: usize = 5;
pub const TODO_CLEAR: [f32; 4] = [395.0, 238.0, 511.0, 264.0];
const GLIDE: f32 = 0.38;
/// How long the pictures of a page may take to come in.
const SCENE_OPENING: Duration = Duration::from_secs(2);
/// A finished task shows its line before it moves down.
const LINGER: Duration = Duration::from_millis(520);

/// How the rows of the to-do list get to their places.
#[derive(Default)]
pub struct Flow {
    /// Where each row was when the list changed.
    was: HashMap<u64, f32>,
    since: Option<Instant>,
    /// The task that was finished or opened again.
    pub marked: Option<(u64, Instant)>,
    /// The removed task, and where it was.
    pub gone: Option<(Task, f32, Instant)>,
    /// Every task became finished.
    pub cheer: Option<Instant>,
    /// The finished part of the ring before the last change.
    pub part: f32,
}

/// The copies, and how their rows get to their places.
#[derive(Default)]
pub struct Copies {
    pub list: Clips,
    /// Whether the Shelf page shows them instead of the files.
    pub shown: bool,
    pub offset: usize,
    was: HashMap<u64, f32>,
    /// The copy that was taken out again, and since when.
    pub taken: Option<(u64, Instant)>,
    /// The removed copy, and where it was.
    pub gone: Option<(Clip, f32)>,
}

/// The volume or Caps Lock, right after it changed.
#[derive(Clone, Copy)]
pub struct Hud {
    pub level: Level,
    /// The level and the mute, both from 0 to 1, when this change came.
    from: [f32; 2],
    until: Instant,
}

/// Bounds of a card on the System page.
pub fn gauge(index: usize, count: usize) -> [f32; 4] {
    let left = 19.0 + 255.0 * (index % 2) as f32;
    let top = 49.0 + 86.0 * (index / 2) as f32;
    // The last one of an odd number has the row for itself.
    let alone = index % 2 == 0 && index + 1 == count;
    [
        left,
        top,
        if alone { 521.0 } else { left + 247.0 },
        top + 78.0,
    ]
}
/// Vertical center of the cover and of the buttons beside the title.
pub const ASIDE_Y: f32 = 85.0;
/// Vertical center shared by the volume slider, transport, and lyrics button.
pub const TRANSPORT_CENTER_Y: f32 = 193.0;
const TRANSPORT_Y: std::ops::Range<f32> = TRANSPORT_CENTER_Y - 22.0..TRANSPORT_CENTER_Y + 22.0;
const VOLUME_CENTER: f32 = 32.0;
pub const TIMELINE: std::ops::Range<f32> = 74.0..466.0;
pub const VOLUME_TRACK: std::ops::Range<f32> = 58.0..130.0;
const VOLUME_SLIDER_X: std::ops::Range<f32> = VOLUME_CENTER + 16.0..142.0;
const LYRICS_SCROLL_HOLD: Duration = Duration::from_secs(5);
pub const LIST_TOP: f32 = 154.0;
pub const ROW: f32 = 43.0;
/// Top of the first row with limits, and how many rows fit below it.
pub const LIMITS_TOP: f32 = 51.0;
const LIMIT_ROWS: usize = 7;
/// Left and right edge of the button in the header of the Agents page.
pub const LIMITS_BUTTON: [f32; 2] = [392.0, 472.0];
/// The button in front of it that reads the limits again.
pub const REFRESH_BUTTON: [f32; 2] = [356.0, 386.0];
/// Every agent gets half a minute to answer. After that the button is offered again.
const REFRESH_PATIENCE: Duration = Duration::from_secs(120);
pub const BANNER: f32 = 40.0;
pub const SLIDE: Duration = Duration::from_millis(200);
const ENTER: Duration = Duration::from_millis(260);
/// About as long as the edges of the notch need.
const FIT: Duration = Duration::from_millis(320);
/// The header, the page and the navigation arrive one after the other.
const STAGGER: Duration = Duration::from_millis(55);
const FADE: Duration = Duration::from_millis(180);
const COLORS: Duration = Duration::from_millis(420);
const TURN: Duration = Duration::from_millis(CARD_TRANSITION_MS);
const HOVER: Duration = Duration::from_millis(120);
const HUD: Duration = Duration::from_millis(1_600);
const HUD_MOTION: Duration = Duration::from_millis(420);
const ROWS: Duration = Duration::from_millis(380);
/// How long a row tells that it was copied. A second click in that time does nothing.
const TAKEN: Duration = Duration::from_millis(1_400);
const LINE: Duration = Duration::from_millis(250);
/// Time between two steps of the color that follows the singing.
/// Some players name a new song seconds before its length.
const PATIENCE: Duration = Duration::from_secs(8);
const SWEEP: Duration = Duration::from_millis(33);

/// Short transitions in the live view. Each start is cleared once its time is over, so
/// nothing keeps the frame clock running afterwards.
#[derive(Default)]
pub struct Effects {
    enabled: bool,
    enter: Option<Instant>,
    view: Option<Instant>,
    /// The card that leaves the front of the panel.
    card: Option<(u64, Instant)>,
    track: Option<Instant>,
    cover: Option<Instant>,
    line: Option<Instant>,
    banner: Option<Instant>,
    fit: Option<Instant>,
    hud: Option<Instant>,
    /// The rows with copies change place. They can wait for a moment first.
    rows: Option<Instant>,
    /// The mark on a row that was copied.
    mark: Option<Instant>,
    /// The colors change from one theme to another.
    colors: Option<Instant>,
    hot: Option<Action>,
    heating: Option<Instant>,
    /// The tabs, while the pointer is at the navigation.
    near: Fold,
    /// The drawer with the other tabs, while the pointer is there.
    drawer: Fold,
    cooling: Option<(Action, Instant)>,
}

/// Something that unfolds and folds up again, from wherever it is at the time.
#[derive(Clone, Copy, Default)]
struct Fold {
    out: bool,
    at: Option<Instant>,
}

impl Fold {
    /// Returns whether that changed.
    fn turn(&mut self, out: bool, now: Instant, animate: bool) -> bool {
        if self.out == out {
            return false;
        }
        let part = self.part(now);
        let done = if out { part } else { 1.0 - part };
        let skip = FADE.mul_f32(1.0 - (1.0 - done).cbrt());
        self.out = out;
        self.at = animate.then(|| now.checked_sub(skip)).flatten();
        true
    }
    /// How far it has unfolded, from 0 to 1.
    fn part(&self, now: Instant) -> f32 {
        let t = eased(self.at, FADE, now);
        if self.out { t } else { 1.0 - t }
    }
}

/// Even progress, or 1 when nothing is running.
fn part(start: Option<Instant>, length: Duration, now: Instant) -> f32 {
    start.map_or(1.0, |start| {
        let t = now.saturating_duration_since(start).as_secs_f32() / length.as_secs_f32();
        t.min(1.0)
    })
}

/// Decelerating progress, or 1 when nothing is running.
fn eased(start: Option<Instant>, length: Duration, now: Instant) -> f32 {
    1.0 - (1.0 - part(start, length, now)).powi(3)
}

impl Effects {
    fn begin(&self, now: Instant) -> Option<Instant> {
        self.enabled.then_some(now)
    }
    /// Fade in the content of a new shape.
    pub fn enter(&mut self, now: Instant, animate: bool) {
        self.enabled = animate;
        self.enter = self.begin(now);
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
            // It starts right before the notch takes its shape.
            hud: self.hud,
            ..Self::default()
        };
    }
    /// Whether content is changing place, rather than only color or opacity.
    fn moving(&self) -> bool {
        [
            self.enter,
            self.view,
            self.banner,
            self.fit,
            self.card.map(|c| c.1),
        ]
        .iter()
        .any(Option::is_some)
    }
    pub fn active(&self) -> bool {
        [
            self.enter,
            self.view,
            self.card.map(|(_, at)| at),
            self.track,
            self.cover,
            self.line,
            self.banner,
            self.fit,
            self.hud,
            self.rows,
            self.mark,
            self.colors,
            self.heating,
            self.near.at,
            self.drawer.at,
            self.cooling.map(|(_, at)| at),
        ]
        .iter()
        .any(Option::is_some)
    }
    pub fn settle(&mut self, now: Instant) {
        for (start, length) in [
            (&mut self.enter, ENTER + 2 * STAGGER),
            (&mut self.view, SLIDE),
            (&mut self.track, FADE),
            (&mut self.cover, FADE),
            (&mut self.line, LINE),
            (&mut self.banner, SLIDE),
            (&mut self.fit, FIT),
            (&mut self.hud, HUD_MOTION),
            (&mut self.rows, ROWS),
            (&mut self.mark, HUD_MOTION),
            (&mut self.colors, COLORS),
            (&mut self.heating, HOVER),
            (&mut self.near.at, FADE),
            (&mut self.drawer.at, FADE),
        ] {
            start.take_if(|at| now.saturating_duration_since(*at) >= length);
        }
        self.card
            .take_if(|(_, at)| now.saturating_duration_since(*at) >= TURN);
        self.cooling
            .take_if(|(_, at)| now.saturating_duration_since(*at) >= HOVER);
    }
    /// Progress of one part of a new shape, in the order in which the parts arrive.
    pub fn entered(&self, part: u32, now: Instant) -> f32 {
        eased(self.enter.map(|at| at + part * STAGGER), ENTER, now)
    }
    /// Turn the dots into tabs, or back. Returns whether that changed.
    pub fn reach(&mut self, near: bool, now: Instant) -> bool {
        self.near.turn(near, now, self.enabled)
    }
    /// Open the drawer with the other tabs, or close it. Returns whether that changed.
    pub fn pull(&mut self, open: bool, now: Instant) -> bool {
        self.drawer.turn(open, now, self.enabled)
    }
    pub fn drawer(&self, now: Instant) -> f32 {
        self.drawer.part(now)
    }
    /// How far the navigation has unfolded from dots to tabs.
    pub fn bar(&self, now: Instant) -> f32 {
        self.near.part(now)
    }
    /// How far the new colors have replaced the old ones.
    pub fn colors(&self, now: Instant) -> f32 {
        eased(self.colors, COLORS, now)
    }
    pub fn view(&self, now: Instant) -> f32 {
        eased(self.view, SLIDE, now)
    }
    /// The leaving card and the milliseconds since it started to leave.
    pub fn card(&self, now: Instant) -> Option<(u64, f32)> {
        self.card
            .map(|(id, at)| (id, now.saturating_duration_since(at).as_secs_f32() * 1000.0))
    }
    /// From 0 to 1 and not eased, because several things happen one after the other.
    pub fn hud(&self, now: Instant) -> f32 {
        part(self.hud, HUD_MOTION, now)
    }
    pub fn mark(&self, now: Instant) -> f32 {
        part(self.mark, HUD_MOTION, now)
    }
    pub fn rows(&self, now: Instant) -> f32 {
        eased(self.rows, ROWS, now)
    }
    pub fn track(&self, now: Instant) -> f32 {
        eased(self.track, FADE, now)
    }
    pub fn cover(&self, now: Instant) -> f32 {
        eased(self.cover, FADE, now)
    }
    pub fn line(&self, now: Instant) -> f32 {
        eased(self.line, LINE, now)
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TimerSleep {
    #[default]
    Awake,
    Suspended,
    Resumed,
}

/// The room that the content of the closed notch needs, in DIP.
#[derive(Clone, Copy)]
pub struct Fit {
    pub width: u16,
    /// Where the clock stands.
    pub center: f32,
    /// Where the side of the agent starts.
    pub split: f32,
}

impl Fit {
    fn places(self) -> [f32; 3] {
        [f32::from(self.width), self.center, self.split]
    }
}

impl Default for Fit {
    fn default() -> Self {
        Self {
            // About the size of an idle notch, until its content has been measured.
            width: 264,
            center: 138.0,
            split: 188.0,
        }
    }
}

#[derive(Default)]
pub struct Dashboard {
    pub fit: Fit,
    /// Where everything in the closed notch was before it started to move.
    unfit: [f32; 3],
    pub runtime: Option<Runtime>,
    pub config: Config,
    pub links: Links,
    /// Agents whose processes are watched.
    present: Links,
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
    /// When the mascot in the notice stops to move.
    notice_tick: Option<Instant>,
    leaving_banner: Option<Notice>,
    pub usage: UsageSnapshot,
    pub limits: QuotaUpdate,
    /// Limits of the other agents.
    pub accounts: Vec<Gauges>,
    pub audio: MediaSnapshot,
    pub hud: Option<Hud>,
    pub seek: Option<f64>,
    pub volume_drag: Option<(u64, f32)>,
    pub track: Option<Track>,
    pub words: Words,
    /// Positive values delay lyric highlighting relative to playback.
    pub lyrics_offset_ms: i16,
    /// The last line reported by synchronized playback for this recording.
    pub line: Option<usize>,
    /// The part of the line being sung that fits, while the closed notch shows it.
    pub sung: Option<Range<usize>>,
    /// First visible line of lyrics without times.
    pub words_offset: usize,
    /// First visible line and when to resume following synchronized lyrics.
    synced_scroll: Option<(usize, Instant)>,
    line_tick: Option<Instant>,
    /// When to stop waiting for a player that names a song without its length.
    patience: Option<Instant>,
    awaited: String,
    /// The player shares too little to look for lyrics, such as during a live stream.
    pub unknown: bool,
    pub paused: Option<Instant>,
    pub timer: Timer,
    timer_tick: Option<Instant>,
    /// When the next prayer is due, and until when all of them were announced.
    prayer_tick: Option<Instant>,
    prayed: Option<i64>,
    /// The fasts around a day. The search for the next one is too slow for every frame.
    fasts: RefCell<Option<(FastKey, Fasting)>>,
    timer_sleep: TimerSleep,
    pub shelf: Shelf,
    pub todo: Todo,
    pub todo_offset: usize,
    /// A task that is being typed. It stays when the keyboard goes elsewhere.
    pub draft: Field,
    /// Since the last key, while the notch has the keyboard for the draft.
    pub typing: Option<Instant>,
    /// The time that is being typed on the Timer page.
    pub entry: Option<Typed>,
    pub flow: Flow,
    pub shelf_offset: usize,
    pub copies: Copies,
    pub looks: HashMap<u64, Look>,
    /// Items dragged out as a move. They leave the shelf once their file is gone.
    moved: Vec<u64>,
    /// Files are being dragged over the notch.
    pub dropping: bool,
    pub system: System,
    /// When the last reading arrived.
    sampled: Option<Instant>,
    watching: bool,
    /// The volumes, once they were read.
    pub mix: Option<Mix>,
    mixing: Option<Scope>,
    pub mix_offset: usize,
    /// The slider that is held and where it is.
    pub mix_drag: Option<(Channel, f32)>,
    /// The switches of Windows, once they were read.
    pub controls: Option<Controls>,
    controlling: bool,
    pub light_drag: Option<(u64, f32)>,
    /// A screenshot is on its way.
    pub capturing: bool,
    /// The file of the last screenshot, or why there is none.
    pub shot: Option<Result<Saved, String>>,
    /// The last reading, on a PC that has a battery.
    battery: Option<Battery>,
    pub weather: Option<Forecast>,
    pub outlook: Outlook,
    /// The installer of a new version, until there is a quiet moment for it.
    update: Option<PathBuf>,
    pub span: Span,
    /// The stop of the tour for new users, and since when it is shown.
    pub tour: Option<(usize, Instant)>,
    /// The stop that slides out of the way.
    pub toured: Option<usize>,
    /// Nothing moves on its own while power is saved.
    pub saving: bool,
    /// A page with a moving picture, and since when one is open.
    scene: Option<(Page, Instant)>,
    pub slide: Option<(Page, Instant)>,
    pub rotation: Option<(u64, Instant)>,
    pub readable: Option<u64>,
    /// Show usage instead of the list when there are several sessions.
    detail: bool,
    /// Show what one agent used, without a session. The place is the one in `accounts`.
    account: Option<(Host, usize)>,
    /// Show the limits of every agent instead of the sessions.
    all_limits: bool,
    /// When the person asked for new limits that have not arrived yet.
    refreshing: Option<Instant>,
    pub fx: Effects,
    /// The theme and the accent before the last change.
    pub worn: (Theme, u32),
    queue: NoticeQueue,
    diagnostics: Diagnostics,
    selection: (Option<u64>, Option<i64>),
    working: bool,
    next_rotation: Option<Instant>,
    next_tick: Option<Instant>,
    heartbeat: Option<Instant>,
}

/// One account in the list of limits.
pub struct LimitRow<'a> {
    /// Whose limits these are, not which agent told about them.
    pub host: Host,
    pub name: &'a str,
    /// What sets it apart from other rows with this name, or empty.
    pub label: &'a str,
    pub meters: &'a [Meter],
    /// The page with more about it. An account that only Oh My Pi knows has none.
    pub usage: Option<Action>,
}

impl Loudness {
    fn parts(self) -> [f32; 2] {
        [self.level, f32::from(u8::from(self.muted))]
    }
}

impl Hud {
    /// The level and the mute on their way to the new ones, `t` from 0 to 1.
    pub fn loudness(&self, t: f32) -> [f32; 2] {
        let goal = match self.level {
            Level::Volume(_, new) => new.parts(),
            Level::CapsLock(on) => [f32::from(u8::from(on)), 0.0],
            Level::Battery(battery) => [f32::from(battery.percent) / 100.0, 0.0],
            Level::Shot { .. } => [1.0, 0.0],
        };
        let t = 1.0 - (1.0 - t).powi(3);
        [0, 1].map(|i| self.from[i] + (goal[i] - self.from[i]) * t)
    }
}

fn enabled(config: &Config, notice: &Notice) -> bool {
    let n = &config.claude.notify;
    match notice {
        Notice::Session(SessionNotice::Permission { .. }) => n.permission,
        Notice::Session(SessionNotice::Done { .. }) => n.done,
        Notice::Session(SessionNotice::Failed { .. }) => n.failed,
        Notice::Limit(a) if a.kind == LimitAlertKind::Reset => n.reset,
        Notice::Limit(_) => n.limit,
        Notice::Timer(_) => config.timer.enabled,
        Notice::Prayer(_) => config.prayer.alerts,
    }
}

impl Dashboard {
    pub fn benchmark(working: bool, panel: bool) -> Self {
        let mut d = Self {
            links: Links {
                claude: true,
                ..Links::default()
            },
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
    pub fn music_preview() -> Self {
        let mut d = Self::default();
        d.config.general.hide_in_fullscreen = false;
        d.config.audio.enabled = true;
        d.config.audio.online_lyrics = true;
        d.config.audio.lyrics_expanded = true;
        d.audio.app = "Zenlid preview".into();
        d.audio.title = "A Quiet Morning".into();
        d.audio.artist = "Zenlid".into();
        d.audio.album = "Synthetic".into();
        d.audio.playing = true;
        d.audio.duration = Some(180.0);
        d.audio.volume = Some(0.62);
        d.audio.can_seek = true;
        d.audio.can_previous = true;
        d.audio.can_next = true;
        d.audio.can_toggle = true;
        d.look_up();
        d.words = Words::Found(
            Lyrics::parse(
                br#"{"syncedLyrics":"[00:00]Soft sunlight slips across the room\n[00:04]A distant train is waking up\n[00:08]The rooftops catch the amber glow\n[00:12]The day unfolds beyond the glass\n[00:16]Small footsteps cross the avenue\n[00:20]A kettle sings against the hush\n[00:24]The sky turns blue above the wires\n[00:28]And every window comes alive\n[00:32]I take a breath and start again\n[00:36]The streets are bright with open doors"}"#,
            )
            .expect("synthetic preview lyrics are valid"),
        );
        d.follow(Instant::now(), true, false);
        d
    }

    /// Whether the command is on its way. A preview has no services and does without.
    pub fn send(&self, command: Command) -> bool {
        self.runtime.as_ref().is_none_or(|r| r.send(command))
    }
    pub fn pill(&self) -> bool {
        self.config.display.style == "pill"
    }
    pub fn page_enabled(&self, page: Page) -> bool {
        let page = page.home();
        let on = match page {
            Page::Agents => self.config.agents.enabled,
            Page::Music => self.config.audio.enabled,
            Page::Timer => self.config.timer.enabled,
            Page::Shelf => self.config.shelf.enabled,
            Page::System => self.config.system.enabled,
            Page::Weather => self.config.weather.enabled,
            Page::Prayer => self.config.prayer.enabled,
            Page::Tasks => self.config.tasks.enabled,
            Page::Control | Page::Sound | Page::Capture => self.config.control.enabled,
        };
        on && !self.config.tabs.hidden.iter().any(|s| s == page.id())
    }
    pub fn tabs(&self) -> impl Iterator<Item = Page> + '_ {
        let order = &self.config.tabs.order;
        let mut pages = [
            Page::Agents,
            Page::Music,
            Page::Timer,
            Page::Control,
            Page::Shelf,
            Page::System,
            Page::Weather,
            Page::Prayer,
            Page::Tasks,
        ];
        pages.sort_by_key(|p| {
            order
                .iter()
                .position(|s| s == p.id())
                .unwrap_or(order.len())
        });
        pages.into_iter().filter(|p| self.page_enabled(*p))
    }
    /// The page that many tabs away, going around at both ends.
    pub fn neighbor(&self, page: Page, steps: i32) -> Option<Page> {
        let page = page.home();
        let at = self.tabs().position(|p| p == page)? as i32;
        let next = (at + steps).rem_euclid(self.tabs().count() as i32);
        self.tabs().nth(next as usize).filter(|p| *p != page)
    }
    /// What the left side of the closed notch shows instead of the clock.
    pub fn left(&self) -> Option<Page> {
        if self.config.display.show_music
            && self.page_enabled(Page::Music)
            && !self.audio.app.is_empty()
        {
            Some(Page::Music)
        } else {
            self.timing().then_some(Page::Timer)
        }
    }
    /// Whether a countdown is running or paused.
    pub fn timing(&self) -> bool {
        self.page_enabled(Page::Timer) && self.timer.active()
    }
    pub fn timer_buttons(&self) -> impl Iterator<Item = (TimerControl, [f32; 4])> {
        let mode = self.timer.mode();
        let active = self.timer.active();
        let focus = mode == Mode::Focus;
        let rest = focus && self.timer.pomodoro().phase() != Phase::Focus;
        let modes = MODES.map(|(mode, bounds)| (TimerControl::Mode(mode), bounds));
        let lengths = match mode {
            Mode::Focus if !rest => &FOCUS_PRESETS[..],
            Mode::Countdown => &PRESETS[..],
            _ => &[],
        };
        let lengths = lengths.iter().enumerate();
        let lengths = lengths.map(|(i, minutes)| (TimerControl::Set(*minutes), preset(i)));
        let steps = [
            (TimerControl::Step(-1), LESS),
            (TimerControl::Step(1), MORE),
        ];
        let steps = steps.into_iter().filter(move |_| mode == Mode::Countdown);
        modes
            .into_iter()
            .chain(lengths)
            .chain(steps)
            .chain((mode != Mode::Stopwatch && !rest).then_some((TimerControl::Type, DIAL)))
            .filter(move |_| !active)
            .chain([(TimerControl::Toggle, TOGGLE)])
            .chain(
                (active || (focus && !self.timer.pomodoro().fresh()))
                    .then_some((TimerControl::Reset, RESET)),
            )
            .chain(focus.then_some((TimerControl::Skip, SKIP)))
    }
    pub fn timer_control(&mut self, control: TimerControl) {
        match control {
            TimerControl::Set(minutes) if self.timer.mode() == Mode::Focus => {
                // The settings hold this length, so the choice lasts.
                self.config.timer.focus_min = minutes;
                self.timer.apply(self.config.timer.plan());
                self.send(Command::FocusMinutes(minutes));
            }
            TimerControl::Set(minutes) => self.timer.set_minutes(minutes),
            TimerControl::Step(steps) => {
                let now = self.timer.clock().seconds();
                let next = now.saturating_add_signed(steps.saturating_mul(60));
                // The last step down ends at a minute, or stays at a shorter time.
                self.timer
                    .set_seconds(if next == 0 { now.min(60) } else { next });
            }
            TimerControl::Toggle => self.timer.toggle(unix_ms()),
            TimerControl::Reset => self.timer.reset(),
            TimerControl::Skip => self.timer.skip(unix_ms()),
            TimerControl::Mode(mode) => self.timer.set_mode(mode),
            TimerControl::Type => return,
        }
        if !matches!(control, TimerControl::Set(_) | TimerControl::Step(_)) {
            // An older alarm no longer matches what comes next.
            self.queue.retain(|n| !matches!(n, Notice::Timer(_)));
            self.send(Command::SaveTimer(self.timer));
        }
    }
    /// Takes over the time that was typed, or forgets it.
    pub fn end_entry(&mut self, keep: bool) {
        let seconds = self.entry.take().map_or(0, |typed| typed.seconds());
        if !keep || seconds == 0 {
            return;
        }
        if self.timer.mode() == Mode::Focus {
            // The same limits as in Settings.
            self.timer_control(TimerControl::Set((seconds / 60).clamp(5, 120)));
        } else {
            self.timer.set_seconds(seconds);
        }
    }
    /// Whether the Weather page can only go on with a visit to Settings.
    pub fn weather_link(&self) -> bool {
        self.weather.is_none()
            && (self.config.weather.source().is_none() || self.outlook == Outlook::NoLocation)
    }
    /// The forecast for the closed notch, if wanted and recent.
    pub fn weather_closed(&self, now: i64) -> Option<&Forecast> {
        self.weather
            .as_ref()
            .filter(|f| self.config.weather.show_closed && now - f.at < WEATHER_CLOSED_AGE)
    }
    /// Whether a prayer has just started.
    pub fn praying(&self, unix: i64) -> bool {
        self.page_enabled(Page::Prayer)
            && self
                .prayers(unix)
                .is_some_and(|(now, _)| now.current.is_some() && unix - now.since < PRAYER_NEWS)
    }
    /// Keeps the picture of a page and the mascot in its header moving while it is open.
    pub fn play(&mut self, now: Instant, open: Option<Page>) {
        let moves = self.fx.enabled && !self.saving;
        if open == Some(Page::Tasks) && self.scene.is_none_or(|(page, _)| page != Page::Tasks) {
            self.todo_sweep();
        }
        self.scene = open.filter(|_| moves).map(|page| {
            // Every page begins its picture when it opens.
            let same = self.scene.filter(|(shown, _)| *shown == page);
            let start = same.map_or(now, |(_, start)| start);
            (page, start)
        });
    }
    /// Frames per second for the picture of the open page and the mascot in its header.
    pub fn scene_fps(&self) -> Option<u32> {
        let (page, start) = self.scene?;
        let recent = |since: Instant| since.elapsed() < SCENE_OPENING;
        Some(match page {
            _ if self.tour.is_some() => 60,
            // Things slide into place. What goes on after that is slow, and a frame costs the
            // same however little changes in it.
            _ if recent(start) || self.flow.since.is_some_and(recent) => 60,
            Page::System | Page::Weather | Page::Prayer | Page::Tasks => 30,
            _ if Mood::of(self, unix_now()).moves() => 30,
            // Enough for a blink.
            _ => 10,
        })
    }
    /// Where a row is now, in DIP. It glides after a change.
    pub fn todo_place(&self, index: usize, id: u64, now: Instant) -> f32 {
        let goal = TODO_TOP + TODO_ROW * (index as f32 - self.todo_offset as f32);
        let (Some(since), Some(was)) = (self.flow.since, self.flow.was.get(&id)) else {
            return goal;
        };
        if self.scene.is_none() {
            return goal;
        }
        let t = now.saturating_duration_since(since).as_secs_f32() / GLIDE;
        goal + (was - goal) * (1.0 - t.min(1.0)).powi(3)
    }
    /// The finished part of all tasks, for the ring.
    pub fn todo_part(&self) -> f32 {
        let count = self.todo.tasks().len();
        let done = count - self.todo.open();
        done as f32 / count.max(1) as f32
    }
    /// How far the ring has come from its last value to the new one.
    pub fn todo_ring(&self, now: Instant) -> f32 {
        let goal = self.todo_part();
        let (Some(since), true) = (self.flow.since, self.scene.is_some()) else {
            return goal;
        };
        let t = now.saturating_duration_since(since).as_secs_f32() / (2.0 * GLIDE);
        goal + (self.flow.part - goal) * (1.0 - t.min(1.0)).powi(3)
    }
    /// Remembers the places before a change that starts to move after `wait`.
    fn todo_hold(&mut self, now: Instant, wait: Duration) {
        let tasks = self.todo.tasks().iter().enumerate();
        let was = tasks.map(|(index, task)| (task.id, self.todo_place(index, task.id, now)));
        self.flow.was = was.collect();
        self.flow.part = self.todo_ring(now);
        self.flow.since = Some(now + wait);
    }
    fn todo_changed(&mut self) {
        self.todo_scroll(0);
        self.send(Command::SaveTodo(self.todo.clone()));
    }
    pub fn todo_scroll(&mut self, steps: i32) {
        let last = self.todo.tasks().len().saturating_sub(TODO_ROWS);
        let next = self.todo_offset.saturating_add_signed(steps as isize);
        self.todo_offset = next.min(last);
    }
    pub fn todo_wheel(&mut self, steps: i32, now: Instant) {
        self.todo_hold(now, Duration::ZERO);
        self.todo_scroll(steps);
    }
    pub fn todo_control(&mut self, action: TodoAction, now: Instant) {
        match action {
            TodoAction::Write => {}
            TodoAction::Add => {
                self.todo_hold(now, Duration::ZERO);
                if let Some(id) = self.todo.add(&self.draft.text()) {
                    // It drops out of the line in which it was typed.
                    self.flow.was.insert(id, DRAFT[1]);
                    self.flow.marked = None;
                    self.todo_offset = 0;
                    self.draft.clear();
                    self.todo_changed();
                }
            }
            TodoAction::Toggle(id) => {
                self.todo_hold(now, LINGER);
                if let Some(done) = self.todo.toggle(id, unix_now()) {
                    self.flow.marked = Some((id, now));
                    self.flow.cheer = (done && self.todo.open() == 0).then_some(now);
                    self.todo_changed();
                }
            }
            TodoAction::Remove(id) => {
                self.todo_hold(now, Duration::ZERO);
                if let Some(task) = self.todo.remove(id) {
                    let place = self.flow.was.get(&id).copied().unwrap_or(TODO_TOP);
                    self.flow.gone = Some((task, place, now));
                    self.todo_changed();
                }
            }
            TodoAction::Clear => {
                self.todo_hold(now, Duration::ZERO);
                if self.todo.forget(i64::MAX) {
                    self.todo_changed();
                }
            }
        }
    }
    /// Finished tasks stay for the rest of their day.
    fn todo_sweep(&mut self) {
        let now = unix_now();
        let offset = clock::offset(now);
        let today = (now + offset).div_euclid(86_400) * 86_400 - offset;
        if self.todo.forget(today) {
            self.flow = Flow::default();
            self.todo_changed();
        }
    }
    /// Starts the tour, goes through it, or ends it.
    pub fn show_tour(&mut self, step: i32, now: Instant) {
        let Some((stop, _)) = self.tour else {
            (self.tour, self.toured) = (Some((0, now)), None);
            return;
        };
        let next = stop.saturating_add_signed(step as isize);
        if next < STOPS.len() {
            if next != stop {
                self.toured = Some(stop);
                self.tour = Some((next, now));
            }
        } else {
            self.end_tour();
        }
    }
    pub fn tour_control(&mut self, tour: Tour, now: Instant) {
        match tour {
            Tour::Close => self.end_tour(),
            Tour::Back => self.show_tour(-1, now),
            Tour::Next => self.show_tour(1, now),
            Tour::Link => {
                if let Some((_, page)) = self.tour.and_then(|(stop, _)| STOPS[stop].link) {
                    self.send(Command::SettingsAt(page));
                }
            }
        }
    }

    pub fn end_tour(&mut self) {
        self.tour = None;
        self.send(Command::Toured);
    }
    /// A request can wait for hours, but the mascot in it only waves as long as other notices
    /// stay.
    pub fn notice_rests(&self) -> bool {
        self.notice_tick.is_none()
    }
    /// Seconds since the page opened. A still picture shows a moment in the middle.
    pub fn scene(&self, now: Instant) -> f32 {
        self.scene.map_or(3.3, |(_, start)| {
            now.saturating_duration_since(start).as_secs_f32()
        })
    }
    /// The part of the second since the last reading, for graphs that glide.
    pub fn since_sample(&self, now: Instant) -> f32 {
        let since = self.sampled.filter(|_| self.fx.enabled && !self.saving);
        since.map_or(1.0, |at| {
            now.saturating_duration_since(at).as_secs_f32().min(1.0)
        })
    }
    /// Reading the PC only starts once its page is visible, and stops with it.
    pub fn watch(&mut self, on: bool) {
        if self.watching != on {
            self.watching = on;
            if on {
                self.system.clear();
            }
            self.send(Command::Watch(on));
        }
    }
    /// The volumes are only read while a page shows them.
    pub fn listen(&mut self, scope: Option<Scope>) {
        if self.mixing != scope && self.send(Command::Mix(scope)) {
            self.mixing = scope;
        }
    }
    /// The switches of Windows are only read while their page is visible.
    pub fn steer(&mut self, on: bool) {
        if self.controlling != on && self.send(Command::Control(on)) {
            self.controlling = on;
        }
    }
    pub fn device(&self) -> Option<&crate::mixer::Device> {
        self.mix.as_ref()?.device.as_ref()
    }
    pub fn apps(&self) -> &[crate::mixer::App] {
        self.mix.as_ref().map_or(&[], |mix| &mix.apps)
    }
    /// The level and the mute of a row. A slider that is held does not wait for Windows.
    pub fn loudness(&self, channel: Channel) -> Option<(f32, bool)> {
        let (level, muted) = match channel {
            Channel::Device(key) => {
                let device = self.device().filter(|device| device.key == key)?;
                (device.level, device.muted)
            }
            Channel::App(key) => {
                let app = self.apps().iter().find(|app| app.key == key)?;
                (app.level, app.muted)
            }
        };
        let held = self.mix_drag.filter(|(held, _)| *held == channel);
        Some((held.map_or(level, |(_, level)| level), muted))
    }
    fn set_loudness(&mut self, channel: Channel, level: Option<f32>, muted: Option<bool>) {
        // The page shows it at once. The next reading tells what Windows made of it.
        if let Some(mix) = &mut self.mix {
            let device = mix.device.iter_mut().map(|device| {
                let own = Channel::Device(device.key);
                (own, &mut device.level, &mut device.muted)
            });
            let apps = mix.apps.iter_mut().map(|app| {
                let own = Channel::App(app.key);
                (own, &mut app.level, &mut app.muted)
            });
            for (_, old, was) in device.chain(apps).filter(|row| row.0 == channel) {
                *old = level.unwrap_or(*old);
                *was = muted.unwrap_or(*was);
            }
        }
        self.send(Command::SetVolume(Set {
            channel,
            level,
            muted,
        }));
    }
    pub fn mix_control(&mut self, action: MixAction) {
        if let MixAction::Mute(channel) = action
            && let Some((_, muted)) = self.loudness(channel)
        {
            self.set_loudness(channel, None, Some(!muted));
        }
    }
    /// Moves the slider that is held to the pointer. Moving a muted one makes it heard again.
    pub fn mix_to(&mut self, page: Page, channel: Channel, x: f32) {
        let Some((before, muted)) = self.loudness(channel) else {
            return;
        };
        let level = control::along(&self.track_of(page, channel), x);
        self.mix_drag = Some((channel, level));
        if level != before {
            self.set_loudness(channel, Some(level), muted.then_some(false));
        }
    }
    /// The row at a place of the page, and whether that is its name.
    fn mix_at(&self, x: f32, y: f32) -> Option<(Channel, bool)> {
        let [left, top, right, bottom] = MIX_CARD;
        if !(left..right).contains(&x) {
            return None;
        }
        if (top..bottom).contains(&y) {
            return self.device().map(|d| (Channel::Device(d.key), false));
        }
        let row = (0..MIX_ROWS).find(|row| {
            let [_, top, _, bottom] = mix_row(*row);
            (top..bottom).contains(&y)
        })?;
        let app = self.apps().get(self.mix_offset + row)?;
        Some((Channel::App(app.key), x < APP_TRACK.start - 8.0))
    }
    fn mix_target(&self, x: f32, y: f32) -> Option<MixAction> {
        let (channel, _) = self.mix_at(x, y)?;
        let (mute, track) = match channel {
            Channel::Device(_) => (x < 62.0, MIX_TRACK),
            Channel::App(_) => (x >= 476.0, APP_TRACK),
        };
        let over = (track.start - 8.0..track.end + 8.0).contains(&x);
        // The name of the device stands above its slider.
        let line = matches!(channel, Channel::App(_)) || y >= MIX_LINE - 12.0;
        if mute {
            Some(MixAction::Mute(channel))
        } else {
            (over && line).then_some(MixAction::Level(channel))
        }
    }
    /// Whether the wheel does something at this place of the Sound page or the Control Center.
    pub fn mix_wheels(&self, page: Page, x: f32, y: f32) -> bool {
        let y = y - self.top();
        match page {
            Page::Sound => self.mix_at(x, y).is_some(),
            Page::Control => self.control_wheels(x, y),
            _ => false,
        }
    }
    /// Turns the row below the pointer up or down, or scrolls while the pointer is on a name.
    pub fn mix_wheel(&mut self, page: Page, x: f32, y: f32, steps: i32) {
        let y = y - self.top();
        if page == Page::Control {
            return self.control_wheel(x, y, steps);
        }
        let Some((channel, name)) = self.mix_at(x, y) else {
            return;
        };
        if name && self.apps().len() > MIX_ROWS {
            return self.mix_scroll(steps);
        }
        self.nudge_loudness(channel, steps);
    }
    fn nudge_loudness(&mut self, channel: Channel, steps: i32) {
        if let Some((level, muted)) = self.loudness(channel) {
            let next = (level - MIX_STEP * steps as f32).clamp(0.0, 1.0);
            let heard = muted && next > level;
            self.set_loudness(channel, Some(next), heard.then_some(false));
        }
    }
    fn mix_scroll(&mut self, steps: i32) {
        let last = self.apps().len().saturating_sub(MIX_ROWS);
        let next = self.mix_offset.saturating_add_signed(steps as isize);
        self.mix_offset = next.min(last);
    }
    /// Asks for a screenshot, unless one is on its way.
    pub fn capture(&mut self, what: What) {
        if !self.capturing {
            self.capturing = self.send(Command::Capture(what));
        }
    }
    fn captured(&mut self, shot: Shot, now: Instant) {
        self.capturing = false;
        let result = match shot {
            Shot::Cancelled => return,
            Shot::Saved(saved) => Ok(saved),
            Shot::Failed(reason) => Err(reason),
        };
        let level = Level::Shot {
            saved: result.is_ok(),
            copied: result.as_ref().is_ok_and(|saved| saved.copied),
        };
        self.show_hud(level, now);
        self.shot = Some(result);
    }
    pub fn saved_shot(&self) -> Option<&Saved> {
        self.shot.as_ref()?.as_ref().ok()
    }
    /// Takes a reading of the battery, and tells about it if that is worth a word. Returns
    /// whether anything changed.
    pub fn charge(&mut self, battery: Option<Battery>, visible: bool, now: Instant) -> bool {
        let old = std::mem::replace(&mut self.battery, battery);
        if let (Some(old), Some(battery)) = (old, battery)
            && self.config.display.hud
            && battery.news(old)
        {
            if visible {
                self.show_hud(Level::Battery(battery), now);
            }
            // The words do not show above a full-screen app, but this is still heard.
            if battery.low() && self.config.general.sounds && self.paused.is_none() {
                self.send(Command::Sound(Tone::Attention));
            }
        }
        old != battery
    }
    fn shelf_changed(&mut self) {
        let shelf = &self.shelf;
        self.looks.retain(|id, _| shelf.get(*id).is_some());
        self.moved.retain(|id| shelf.get(*id).is_some());
        self.shelf_scroll(0);
        self.send(Command::SaveShelf(self.shelf.paths()));
    }
    /// Shows a change of the volume or Caps Lock for a moment. The next one goes on from there.
    fn show_hud(&mut self, level: Level, now: Instant) {
        let from = match (level, &self.hud) {
            (
                Level::Volume(..),
                Some(
                    hud @ Hud {
                        level: Level::Volume(..),
                        ..
                    },
                ),
            ) => hud.loudness(self.fx.hud(now)),
            (Level::Volume(old, _), _) => old.parts(),
            (Level::CapsLock(on), _) => [f32::from(u8::from(!on)), 0.0],
            (Level::Shot { .. } | Level::Battery(_), _) => [0.0, 0.0],
        };
        let stay = match level {
            // Someone has to find a charger.
            Level::Battery(battery) if battery.low() => 4 * HUD,
            // Words take longer to read than a number.
            Level::Battery(_) | Level::Shot { .. } => 2 * HUD,
            Level::Volume(..) | Level::CapsLock(_) => HUD,
        };
        self.fx.hud = self.fx.begin(now);
        self.hud = Some(Hud {
            level,
            from,
            until: now + stay,
        });
    }

    /// Until when it stays, while there is something to show.
    pub fn hud_until(&self) -> Option<Instant> {
        self.hud
            .filter(|_| self.paused.is_none())
            .map(|hud| hud.until)
    }
    /// Where a row is now, in DIP. It glides after a change.
    pub fn clip_place(&self, index: usize, id: u64, now: Instant) -> f32 {
        let goal = CLIP_TOP + CLIP_ROW * (index as f32 - self.copies.offset as f32);
        let was = self.copies.was.get(&id).copied().unwrap_or(goal);
        goal + (was - goal) * (1.0 - self.fx.rows(now))
    }
    /// Remembers the places before a change that starts to move after `wait`.
    fn clips_hold(&mut self, now: Instant, wait: Duration) {
        let rows = self.copies.list.items().iter().enumerate();
        let was = rows.map(|(index, clip)| (clip.id, self.clip_place(index, clip.id, now)));
        self.copies.was = was.collect();
        self.copies.gone = None;
        self.fx.rows = self.fx.begin(now + wait);
    }
    fn clips_changed(&mut self) {
        self.clips_scroll(0);
        self.send(Command::SaveClips(self.copies.list.saved()));
    }
    fn clips_scroll(&mut self, steps: i32) {
        let last = self.copies.list.items().len().saturating_sub(CLIP_ROWS);
        let next = self.copies.offset.saturating_add_signed(steps as isize);
        self.copies.offset = next.min(last);
    }
    fn copied(&mut self, what: Copied, now: Instant) {
        // A copy from here comes back. Its row shows the mark before it goes to the top.
        let own = self.taken(now).is_some();
        self.clips_hold(now, if own { LINGER } else { Duration::ZERO });
        if self.copies.list.add(Arc::new(what)) {
            // A new one comes out of the header.
            let id = self.copies.list.items()[0].id;
            self.copies.was.entry(id).or_insert(CLIP_TOP - CLIP_ROW);
            self.copies.offset = 0;
            self.clips_changed();
        }
    }
    /// The row that was just copied.
    pub fn taken(&self, now: Instant) -> Option<u64> {
        let (id, at) = self.copies.taken?;
        (now.saturating_duration_since(at) < TAKEN).then_some(id)
    }
    pub fn take(&mut self, id: u64, now: Instant) {
        self.copies.taken = Some((id, now));
        self.fx.mark = self.fx.begin(now);
    }
    pub fn clip_control(&mut self, action: ClipAction, now: Instant) {
        match action {
            // The window owns the clipboard.
            ClipAction::Copy(_) => {}
            ClipAction::Show(on) => {
                if self.copies.shown != on {
                    self.copies.shown = on;
                    self.copies.offset = 0;
                    self.fx.view = self.fx.begin(now);
                }
            }
            ClipAction::Keep => {
                self.config.shelf.clipboard = true;
                self.fx.rows = self.fx.begin(now);
                self.send(Command::KeepClips(true));
            }
            ClipAction::Remove(id) => {
                self.clips_hold(now, Duration::ZERO);
                if let Some(clip) = self.copies.list.remove(id) {
                    let place = self.copies.was.get(&id).copied().unwrap_or(CLIP_TOP);
                    self.copies.gone = Some((clip, place));
                    self.clips_changed();
                }
            }
            ClipAction::Clear => {
                self.copies.list.clear();
                self.fx.rows = self.fx.begin(now);
                self.clips_changed();
            }
        }
    }
    /// Whether the wheel moves something on the Shelf page.
    pub fn shelf_wheels(&self, y: f32) -> bool {
        let y = y - self.top();
        if self.copies.shown {
            let rows = CLIP_TOP..CLIP_TOP + CLIP_ROW * CLIP_ROWS as f32;
            rows.contains(&y) && self.copies.list.items().len() > CLIP_ROWS
        } else {
            (51.0..177.0).contains(&y) && self.shelf.items().len() > TILES
        }
    }
    pub fn shelf_wheel(&mut self, steps: i32, now: Instant) {
        if self.copies.shown {
            self.clips_hold(now, Duration::ZERO);
            self.clips_scroll(steps);
        } else {
            self.shelf_scroll(steps);
        }
    }
    pub fn shelf_scroll(&mut self, steps: i32) {
        let last = self.shelf.items().len().saturating_sub(TILES);
        self.shelf_offset = self
            .shelf_offset
            .saturating_add_signed(steps as isize)
            .min(last);
    }
    pub fn shelf_add(&mut self, paths: Vec<String>) {
        self.shelf.add(paths, self.config.shelf.max_items as usize);
        self.shelf_offset = 0;
        self.shelf_changed();
        self.inspect();
    }
    pub fn shelf_control(&mut self, action: ShelfAction) {
        match action {
            ShelfAction::Item(_) => return,
            ShelfAction::Scroll(steps) => return self.shelf_scroll(steps),
            ShelfAction::Remove(id) => self.shelf.remove(id),
            ShelfAction::Clear => self.shelf.clear(),
        }
        self.shelf_changed();
    }
    pub fn shelf_dragged(&mut self, id: u64, dropped: bool, moving: bool) {
        if dropped && self.config.shelf.remove_after_drag {
            self.shelf_control(ShelfAction::Remove(id));
            return;
        }
        // Explorer reports its own moves as no effect, so only the file can tell.
        if moving && !self.moved.contains(&id) {
            self.moved.push(id);
        }
        self.inspect();
    }
    /// Check which files still exist, and fetch pictures that are not here yet.
    pub fn inspect(&self) {
        let items: Vec<_> = self
            .shelf
            .items()
            .iter()
            .map(|item| Inspect {
                id: item.id,
                path: item.path.clone(),
                picture: self.looks.get(&item.id).is_none_or(|l| l.art.is_none()),
            })
            .collect();
        if !items.is_empty() {
            self.send(Command::Inspect(items));
        }
    }
    /// The countdown keeps going behind fullscreen apps and on a dark display.
    pub(crate) fn suspend_timer(&mut self) {
        self.timer_sleep = TimerSleep::Suspended;
    }
    pub(crate) fn resume_from_sleep(&mut self) {
        self.timer_sleep = TimerSleep::Resumed;
    }
    /// What still has to be heard while the notch is hidden.
    pub fn alarm_deadline(&self) -> Option<Instant> {
        self.timer_tick.into_iter().chain(self.prayer_tick).min()
    }
    /// The place of the prayer times, with its name.
    pub fn prayer_place(&self) -> Option<(&str, f64, f64)> {
        let prayer = &self.config.prayer;
        let weather = &self.config.weather;
        if !prayer.use_weather_location {
            return Some((prayer.city.as_deref()?, prayer.lat?, prayer.lon?));
        }
        if weather.location_mode == "auto" {
            let forecast = self.weather.as_ref()?;
            return Some((weather.place(), forecast.latitude, forecast.longitude));
        }
        Some((weather.place(), weather.lat?, weather.lon?))
    }
    /// The prayer of a moment and the six times of its day.
    pub fn prayers(&self, unix: i64) -> Option<(prayer::Now, [i64; 6])> {
        let (_, latitude, longitude) = self.prayer_place()?;
        let config = &self.config.prayer;
        let method = prayer::method_at(latitude, longitude);
        let offset = clock::offset(unix);
        let day = (unix + offset).div_euclid(86_400);
        let now = prayer::now(unix, offset, latitude, longitude, method, config.hanafi)?;
        let times = prayer::times(day, offset, latitude, longitude, method, config.hanafi)?;
        Some((now, times))
    }
    /// The Hijri date and the fasts of the day that contains a moment.
    pub fn fasting(&self, unix: i64) -> Option<Fasting> {
        let config = &self.config.fasting;
        let (_, latitude, longitude) = self.prayer_place().filter(|_| config.enabled)?;
        let crescent = Crescent::of(prayer::method_at(latitude, longitude).id);
        let day = (unix + clock::offset(unix)).div_euclid(86_400);
        let mut kept = self.fasts.borrow_mut();
        if let Some(((at, choices, rule), fasting)) = &*kept
            && (*at, choices, *rule) == (day, config, crescent)
        {
            return Some(*fasting);
        }
        let shift = i64::from(config.hijri_shift.clamp(-2, 2));
        let date = |day| Hijri::on(day + shift, crescent);
        let fasts = config.fasts();
        let next = fasts.next(day + 1, date);
        let fasting = Fasting {
            date: date(day),
            today: fasts.on(day, date(day)),
            next: next.map(|(at, fast)| (at - day, fast)),
            imsak: hijri::imsak_minutes(config.imsak_minutes, crescent),
        };
        *kept = Some(((day, config.clone(), crescent), fasting));
        Some(fasting)
    }
    /// Announces what has become due, and finds out when to look again.
    fn pray(&mut self, now: Instant, unix: i64) {
        self.queue.retain(|n| {
            !matches!(n, Notice::Prayer(call) if unix - call.at > PRAYER_PATIENCE || (call.moment != Moment::Now && unix >= call.at))
        });
        self.prayer_tick = None;
        if !self.page_enabled(Page::Prayer) || !self.config.prayer.alerts {
            self.prayed = None;
            return;
        }
        // Nothing is announced for the time before this start, and nothing old after a sleep.
        let after = self
            .prayed
            .map_or(unix, |at| at.max(unix - PRAYER_PATIENCE));
        let remind = i64::from(self.config.prayer.remind_minutes) * 60;
        let next = |unix| self.prayers(unix).map(|(now, _)| now);
        let early = |now: &prayer::Now| {
            let fasting = self
                .fasting(now.at)
                .filter(|f| now.next == Prayer::Fajr && f.today.is_some() && f.imsak > 0);
            match fasting {
                Some(fasting) => Some((i64::from(fasting.imsak) * 60, Moment::Imsak)),
                None => (remind > 0).then_some((remind, Moment::Soon)),
            }
        };
        let (calls, again) = prayer::calls((after.min(unix), unix), early, next);
        self.prayed = Some(unix);
        // The clock of the PC can change, so nobody sleeps through a whole night here.
        let wait = again.map(|at| (at - unix).clamp(1, 900) as u64);
        self.prayer_tick = wait.map(|seconds| now + Duration::from_secs(seconds));
        // After a pause only the newest one still matters.
        if let Some(call) = calls.last() {
            self.queue.retain(|n| !matches!(n, Notice::Prayer(_)));
            self.notify(Notice::Prayer(*call), false);
        }
    }
    pub fn page(&self, page: Page) -> Page {
        if self.page_enabled(page) {
            page
        } else {
            self.tabs().next().unwrap_or(Page::Agents)
        }
    }
    /// Takes over new measures of the closed notch, and lets its content glide there.
    pub fn refit(&mut self, fit: Fit, now: Instant, glide: bool) {
        if self.fit.places() != fit.places() {
            self.unfit = self.placed(now);
            self.fit = fit;
            self.fx.fit = self.fx.begin(now).filter(|_| glide);
        }
    }
    /// The width of the closed notch, its clock and its second side at this moment.
    pub fn placed(&self, now: Instant) -> [f32; 3] {
        let t = eased(self.fx.fit, FIT, now);
        let mut places = self.fit.places();
        for (place, old) in places.iter_mut().zip(self.unfit) {
            *place = old + (*place - old) * t;
        }
        places
    }
    pub fn compact_mode(&self) -> NotchMode {
        let small = self.config.display.minimal && self.snapshot.waiting == 0;
        if small && (self.paused.is_some() || self.left().is_none()) {
            NotchMode::CompactMinimal
        } else {
            NotchMode::Fitted(self.fit.width)
        }
    }

    /// Whether nobody would miss the notch for a moment.
    fn quiet(&self) -> bool {
        self.paused.is_some()
            || !(self.notice.is_some()
                || self.capturing
                || self.snapshot.waiting != 0
                || (self.page_enabled(Page::Music) && self.audio.playing)
                || (self.page_enabled(Page::Timer) && self.timer.running())
                || (self.page_enabled(Page::Agents) && self.working_rows().next().is_some()))
    }
    /// Hands a new version to its installer, but never in the middle of something.
    pub fn install_update(&mut self) {
        if self.quiet()
            && let Some(path) = self.update.take()
        {
            self.send(Command::Update(path));
        }
    }

    /// Delay before a quiet notch hides, or `None` while it has something to show.
    /// A paused player is quiet, unlike in `compact_mode`, or its open window would keep it visible.
    pub fn idle_after(&self) -> Option<Duration> {
        let minutes = self.config.general.hide_when_idle_minutes;
        (self.quiet() && minutes != 0).then(|| Duration::from_secs(u64::from(minutes) * 60))
    }

    /// The cards of the System page that the person wants to see.
    pub fn parts(&self) -> impl Iterator<Item = Part> {
        let config = &self.config.system;
        self.system.parts().filter(|part| config.shows(*part))
    }
    /// Bounds of the strip with the network, below that many cards.
    pub fn strip(&self, cards: usize) -> Option<[f32; 4]> {
        let top = 49.0 + 86.0 * cards.div_ceil(2) as f32;
        let config = &self.config.system;
        (config.network || config.uptime).then_some([19.0, top, 521.0, top + 44.0])
    }
    fn system_height(&self) -> f32 {
        // Until the first reading, every part counts that may come.
        let cards = match self.parts().count() {
            0 => {
                let all = [Part::Cpu, Part::Memory, Part::Gpu, Part::Disk];
                let wanted = all.iter().filter(|part| self.config.system.shows(**part));
                wanted.count()
            }
            cards => cards,
        };
        let bottom = match self.strip(cards) {
            Some([.., bottom]) => bottom,
            None => 41.0 + 86.0 * cards.div_ceil(2) as f32,
        };
        (bottom + 61.0).max(234.0)
    }

    pub fn panel(&self, page: Page) -> NotchMode {
        if self.tour.is_some() {
            return NotchMode::Panel(244);
        }
        if !self.page_enabled(page) {
            return NotchMode::ExpandedEmpty;
        }
        let height = match page {
            Page::Agents if !self.links.any() || self.idle() => {
                return NotchMode::ExpandedEmpty;
            }
            Page::Agents if self.overview() => 118.0 + self.visible_rows() as f32 * ROW,
            Page::Agents if self.plain_detail() => 262.0,
            Page::Agents if self.showing_detail() => 304.0,
            Page::Agents => 218.0 + self.visible_rows() as f32 * ROW,
            Page::Weather if self.weather.is_some() => 340.0,
            Page::Shelf if self.copies.shown && !self.copies.list.items().is_empty() => 326.0,
            Page::Timer | Page::Shelf | Page::Weather => 262.0,
            Page::Prayer => 344.0,
            Page::Capture if self.saved_shot().is_some() => 286.0,
            Page::Capture => 250.0,
            Page::Sound if self.device().is_none() && self.apps().is_empty() => 234.0,
            Page::Sound => {
                let rows = self.apps().len().clamp(1, MIX_ROWS);
                mix_row(rows - 1)[3] + 59.0
            }
            Page::Tasks => 332.0,
            Page::Control => self.control_height(),
            Page::System => self.system_height(),
            Page::Music if self.audio.app.is_empty() => 234.0,
            Page::Music
                if self.config.audio.online_lyrics
                    && matches!(
                        self.words,
                        Words::Found(Lyrics::Plain(_) | Lyrics::Synced(_))
                    ) =>
            {
                if self.config.audio.lyrics_expanded {
                    MUSIC_EXPANDED_LYRICS_HEIGHT
                } else {
                    MUSIC_LYRICS_HEIGHT
                }
            }
            Page::Music => MUSIC_HEIGHT,
        };
        NotchMode::Panel((height + self.top()) as u16)
    }
    pub fn banner(&self) -> bool {
        self.notice.is_some() && self.paused.is_none()
    }
    /// A dismissed banner remains paintable, but not clickable, during its exit.
    pub fn drawn_banner(&self) -> Option<&Notice> {
        if self.banner() {
            self.notice.as_ref()
        } else if self.fx.banner.is_some() {
            self.leaving_banner.as_ref()
        } else {
            None
        }
    }
    pub fn view_banner(&mut self, id: u64, now: Instant) -> Option<Page> {
        if id != self.banner_id || self.notice.is_none() {
            return None;
        }
        self.show_limits(false, now);
        self.show_detail(false, now);
        self.offset = 0;
        let notice = self.notice.as_ref()?;
        if let Notice::Session(event) = notice {
            let session = match *event {
                SessionNotice::Permission { session, .. }
                | SessionNotice::Done { session, .. }
                | SessionNotice::Failed { session } => session,
            };
            if self.row(session).is_some() {
                self.front = Some(session);
            }
            if self.queue.dismiss_finished(notice) {
                self.leaving_banner = Some(notice.clone());
            }
        }
        if let Notice::Timer(alarm) = notice {
            // The button of a finished phase starts the next one.
            if !matches!(alarm, Alarm::Countdown(_)) && !self.timer.clock().active() {
                self.timer_control(TimerControl::Toggle);
            }
            Some(Page::Timer)
        } else if let Notice::Prayer(_) = notice {
            sound::stop();
            Some(Page::Prayer)
        } else {
            Some(Page::Agents)
        }
    }
    /// Space that a waiting notice takes above the page.
    pub fn top(&self) -> f32 {
        if self.banner() { BANNER } else { 0.0 }
    }
    pub fn moving_top(&self, now: Instant) -> f32 {
        let t = eased(self.fx.banner, SLIDE, now);
        BANNER * if self.banner() { t } else { 1.0 - t }
    }
    /// Rows that fit below the front card without exceeding the tallest panel.
    pub fn visible_rows(&self) -> usize {
        let most = if self.overview() { LIMIT_ROWS } else { 4 };
        self.list_count().min(most - usize::from(self.banner()))
    }
    /// Nothing to list and no limits to show.
    pub fn idle(&self) -> bool {
        self.rows.is_empty() && self.limits.meters.is_empty() && self.accounts.is_empty()
    }
    /// The limits of all agents take the page without a session, or when asked for.
    pub fn overview(&self) -> bool {
        !self.detail
            && self.account.is_none()
            && if self.rows.is_empty() {
                !self.accounts.is_empty()
            } else {
                self.all_limits
            }
    }
    /// What the button in the header does. Without sessions the limits show anyway.
    pub fn limits_button(&self) -> Option<Action> {
        (!self.rows.is_empty() && !self.limit_rows().is_empty())
            .then_some(Action::Limits(!self.all_limits))
    }
    pub fn refresh(&mut self, now: Instant) {
        self.refreshing = Some(now);
        self.send(Command::Quota(QuotaCommand::Manual));
    }
    pub fn refreshing(&self, now: Instant) -> bool {
        self.refreshing
            .is_some_and(|since| now.saturating_duration_since(since) < REFRESH_PATIENCE)
    }
    pub fn show_limits(&mut self, all: bool, now: Instant) {
        if self.all_limits != all {
            self.all_limits = all;
            self.detail = false;
            self.account = None;
            self.offset = 0;
            self.fx.view = self.fx.begin(now);
        }
    }
    /// Every account once, sorted by whose limits they are. Oh My Pi signs in to accounts of
    /// others, so one that its own agent already shows is left out.
    pub fn limit_rows(&self) -> Vec<LimitRow<'_>> {
        let mut rows = Vec::new();
        let through_omp = |owner| {
            self.accounts
                .iter()
                .filter(move |a| a.host == Host::Omp && provider_host(&a.provider) == owner)
        };
        for host in [Host::Claude, Host::Codex, Host::Antigravity] {
            let first = rows.len();
            let own = |label, meters, index| LimitRow {
                host,
                name: host.name(),
                label,
                meters,
                usage: Some(Action::Usage(host, index)),
            };
            if host == Host::Claude {
                if self.links.claude || !self.limits.meters.is_empty() {
                    rows.push(own("", &self.limits.meters, 0));
                }
            } else {
                let native = self.accounts.iter().enumerate();
                let native = native.filter(|(_, a)| a.host == host);
                rows.extend(native.map(|(index, a)| own(&a.label, &a.meters, index)));
                // Without numbers it says so, instead of missing without a reason.
                if rows.len() == first && self.links.has(host) {
                    rows.push(own("", &[], 0));
                }
            }
            let native = rows.len();
            for a in through_omp(Some(host)) {
                let shown = &rows[first..native];
                if !shown.iter().any(|row| same_account(row.meters, &a.meters)) {
                    rows.push(LimitRow {
                        name: host.short(),
                        usage: None,
                        ..own(&a.label, &a.meters, 0)
                    });
                }
            }
        }
        rows.extend(through_omp(None).map(|a| LimitRow {
            host: Host::Omp,
            name: &a.provider,
            label: &a.label,
            meters: &a.meters,
            usage: None,
        }));
        rows
    }
    /// Whether the usage has a list to go back to.
    pub fn returns(&self) -> bool {
        self.account.is_some()
            || self.rows.len() > 1
            || (self.rows.is_empty() && !self.accounts.is_empty())
    }
    /// A list of one session would only repeat the header of its usage.
    pub fn showing_detail(&self) -> bool {
        self.detail || self.account.is_some() || self.rows.len() < 2
    }
    pub fn show_span(&mut self, span: Span, now: Instant) {
        if self.span != span {
            self.span = span;
            self.fx.view = self.fx.begin(now);
        }
    }
    pub fn show_detail(&mut self, detail: bool, now: Instant) {
        if self.detail != detail || self.account.is_some() {
            self.detail = detail;
            self.account = None;
            self.fx.view = self.fx.begin(now);
        }
    }
    pub fn transitioning(&self) -> bool {
        self.slide.is_some() || self.rotation.is_some() || self.fx.moving()
    }
    /// Left edge and width of the tab bar.
    pub fn nav(&self) -> (f32, f32) {
        let buttons = self.bar().count() + usize::from(self.more().next().is_some());
        let width = 54.0 + 40.0 * buttons as f32;
        (270.0 - width / 2.0, width)
    }
    pub fn over_volume(&self, page: Page, x: f32, y: f32) -> bool {
        let y = y - self.top();
        page == Page::Music
            && self.audio.volume.is_some()
            && TRANSPORT_Y.contains(&y)
            && ((x - VOLUME_CENTER).abs() < 16.0 || VOLUME_SLIDER_X.contains(&x))
    }
    /// Buttons beside the title with their horizontal centers, from right to left. The row of
    /// transport buttons stays symmetric whatever the player supports.
    pub fn aside(&self) -> impl Iterator<Item = (Action, f32)> {
        let player = |control| {
            self.control(control)
                .then_some(Action::Player(self.audio.generation, control))
        };
        [player(Control::Cycle)].into_iter().flatten().zip([510.0])
    }
    pub fn music_buttons(&self) -> impl Iterator<Item = (Action, f32)> {
        let mute = self
            .control(Control::Mute)
            .then_some(Action::Player(self.audio.generation, Control::Mute));
        let lyrics = (!self.audio.app.is_empty()).then_some(Action::Lyrics);
        [(mute, VOLUME_CENTER), (lyrics, 510.0)]
            .into_iter()
            .filter_map(|(button, x)| button.map(|button| (button, x)))
    }
    fn aside_at(&self, x: f32, y: f32) -> Option<Action> {
        (ASIDE_Y - 20.0..ASIDE_Y + 20.0)
            .contains(&y)
            .then(|| self.aside().find(|(_, center)| (x - center).abs() < 19.0))?
            .map(|(action, _)| action)
    }
    pub fn lyric_rows(&self) -> usize {
        if self.config.audio.lyrics_expanded {
            EXPANDED_LYRIC_ROWS
        } else {
            COMPACT_LYRIC_ROWS
        }
    }
    pub fn lyric_row_height(&self) -> f32 {
        if self.config.audio.lyrics_expanded {
            EXPANDED_LYRIC_ROW
        } else {
            LYRIC_ROW
        }
    }
    fn lyric_row_at(&self, y: f32) -> Option<usize> {
        let height = self.lyric_row_height();
        (LYRICS_TOP..LYRICS_TOP + self.lyric_rows() as f32 * height)
            .contains(&y)
            .then_some(((y - LYRICS_TOP) / height) as usize)
    }
    /// Maps a row in the lyric viewport to the recording, for both drawing and seeking.
    pub fn synced_index(&self, row: usize, count: usize) -> Option<usize> {
        let index = if let Some((start, _)) = self.synced_scroll {
            start.checked_add(row)?
        } else {
            match self.line {
                Some(line) => (line + row).checked_sub(self.lyric_rows() / 2)?,
                None => row,
            }
        };
        (row < self.lyric_rows() && index < count).then_some(index)
    }
    pub fn over_words(&self, page: Page, y: f32) -> bool {
        page == Page::Music
            && matches!(
                self.words,
                Words::Found(Lyrics::Plain(_) | Lyrics::Synced(_))
            )
            && self.lyric_row_at(y - self.top()).is_some()
    }
    pub fn words_scroll(&mut self, steps: i32, now: Instant) {
        match &self.words {
            Words::Found(Lyrics::Plain(lines)) => {
                let last = lines.len().saturating_sub(self.lyric_rows());
                self.words_offset = self
                    .words_offset
                    .min(last)
                    .saturating_add_signed(steps as isize)
                    .min(last);
            }
            Words::Found(Lyrics::Synced(lines)) => {
                let last = lines.len().saturating_sub(self.lyric_rows());
                if steps == 0 {
                    if let Some((offset, _)) = &mut self.synced_scroll {
                        *offset = (*offset).min(last);
                    }
                } else {
                    let start = self.synced_scroll.map_or_else(
                        || {
                            self.line
                                .map_or(0, |line| line.saturating_sub(self.lyric_rows() / 2))
                        },
                        |(offset, _)| offset,
                    );
                    self.synced_scroll = Some((
                        start.saturating_add_signed(steps as isize).min(last),
                        now + LYRICS_SCROLL_HOLD,
                    ));
                }
            }
            _ => {}
        }
    }
    /// Asks for the lyrics once the player shows another song.
    fn look_up(&mut self) {
        let wanted = self.config.audio.online_lyrics && self.page_enabled(Page::Music);
        let track = self.audio.track().filter(|_| wanted);
        // A timeline can disappear after a seek, but the recording may still match.
        let known = self.track.as_ref();
        if wanted
            && !self.lyrics_timed()
            && known.is_some_and(|t| {
                t.matches_metadata(&self.audio.title, &self.audio.artist, &self.audio.album)
            })
        {
            return;
        }
        if !wanted || track.is_some() {
            self.unknown = false;
            self.patience = None;
            self.awaited.clear();
        } else if self.audio.title.is_empty() || self.audio.artist.is_empty() {
            self.unknown = true;
            self.patience = None;
            self.awaited.clear();
        } else if known.is_some() || self.awaited != self.audio.title {
            self.unknown = false;
            self.patience = Some(Instant::now() + PATIENCE);
            self.awaited.clone_from(&self.audio.title);
        }
        if track == self.track {
            return;
        }
        self.lyrics_offset_ms = track
            .as_ref()
            .map(|next| format!("{:016x}", next.fingerprint()))
            .and_then(|key| {
                self.config
                    .audio
                    .lyrics_offsets
                    .iter()
                    .find(|(known, _)| known == &key)
                    .map(|(_, offset)| *offset)
            })
            .unwrap_or_default();
        self.words = Words::Searching;
        self.words_offset = 0;
        self.synced_scroll = None;
        self.line = None;
        self.sung = None;
        self.line_tick = None;
        self.fx.line = None;
        if let Some(track) = track.clone() {
            self.send(Command::Lyrics(track));
        }
        self.track = track;
    }
    /// Effective offset combines the Settings default with any saved per-song correction.
    pub fn lyric_offset_ms(&self) -> i16 {
        self.lyrics_offset_ms
            .saturating_add(self.config.audio.lyrics_offset_ms)
            .clamp(-LYRICS_OFFSET_LIMIT_MS, LYRICS_OFFSET_LIMIT_MS)
    }
    /// A line can stay visible without a timeline, but cannot be synchronized.
    pub fn lyrics_timed(&self) -> bool {
        self.audio
            .duration
            .is_some_and(|end| end.is_finite() && end > 0.0)
    }
    /// Keeps the visible lyrics in step with the player.
    pub fn follow(&mut self, now: Instant, page: bool, closed: bool) {
        let old = (self.line, self.sung.take());
        self.line_tick = None;
        if !self.lyrics_timed() {
            self.fx.line = None;
            return;
        }
        let closed = closed
            && self.config.audio.lyrics_closed
            && self.audio.playing
            && self.paused.is_none()
            && self.left() == Some(Page::Music);
        let Words::Found(Lyrics::Synced(lines)) = &self.words else {
            return;
        };
        if !(page || closed) {
            return;
        }
        let offset = f64::from(self.lyric_offset_ms()) / 1000.0;
        let at = self.audio.position(now) - offset;
        self.line = lyrics::current(lines, at);
        let (sung, next) = if closed {
            lyrics::sung(lines, at, CLOSED_COLUMNS)
        } else {
            let next = lines.get(self.line.map_or(0, |line| line + 1));
            (None, next.map(|line| line.at))
        };
        self.sung = sung;
        self.line_tick = next.and_then(|at| self.audio.reaches(at + offset, now));
        let singing = self
            .line
            .is_some_and(|i| !lines[i].text.is_empty() && at < lines[i].end());
        if singing && self.fx.enabled && !self.saving && self.audio.playing {
            let frame = now + SWEEP;
            self.line_tick = Some(self.line_tick.map_or(frame, |tick| tick.min(frame)));
        }
        if (self.line, &self.sung) != (old.0, &old.1) {
            self.fx.line = self.fx.begin(now);
        }
    }
    /// The line being sung with the sung part of `shown`, or all of it without animations.
    pub fn sweep(&self, shown: Range<usize>, now: Instant) -> Option<(&str, usize, usize, f32)> {
        if !self.lyrics_timed() {
            return None;
        }
        let Words::Found(Lyrics::Synced(lines)) = &self.words else {
            return None;
        };
        let line = lines.get(self.line?)?;
        let text = line.text.get(shown.clone())?;
        if !self.fx.enabled || self.saving {
            return Some((text, text.len(), text.len(), 1.0));
        }
        let at = self.audio.position(now) - f64::from(self.lyric_offset_ms()) / 1000.0;
        let (start, end, part) = line.progress(at);
        let within = |at: usize| at.clamp(shown.start, shown.end) - shown.start;
        // A word without its own times can span more than the shown part.
        let (from, to) = (within(start), within(end));
        let whole = (end - start).max(1) as f32;
        let done =
            (start as f32 + whole * part - (shown.start + from) as f32) / (to - from).max(1) as f32;
        Some((text, from, to, done.clamp(0.0, 1.0)))
    }
    pub fn toggle_lyrics(&mut self) {
        let on = !self.config.audio.online_lyrics;
        self.config.audio.online_lyrics = on;
        // Saved first, because that also starts the search that the next song goes to.
        self.send(Command::ShowLyrics(on));
        self.look_up();
    }
    pub fn sing_from(&self, generation: u64, line: usize) {
        if generation == self.audio.generation
            && self.control(Control::Seek)
            && let Words::Found(Lyrics::Synced(lines)) = &self.words
            && let Some(line) = lines.get(line)
        {
            let at = (line.at + f64::from(self.lyric_offset_ms()) / 1000.0).max(0.0);
            self.send(Command::Media(generation, MediaCommand::Seek(at)));
        }
    }
    pub fn over_list(&self, page: Page, y: f32) -> bool {
        let top = if self.overview() {
            LIMITS_TOP
        } else if self.showing_detail() {
            return false;
        } else {
            LIST_TOP
        };
        page == Page::Agents
            && (top..top + self.visible_rows() as f32 * ROW).contains(&(y - self.top()))
    }
    pub fn meter(&self, window: &LimitWindow) -> Option<&Meter> {
        self.limits.meters.iter().find(|m| m.window == *window)
    }
    /// The limits that apply to a session.
    pub fn meters(&self, row: ClaudeRow) -> &[Meter] {
        if row.host == Host::Claude {
            return &self.limits.meters;
        }
        // shortcut: Antigravity does not say which family runs, so its first one stands in.
        let provider = self.sessions.provider(row.number);
        let mut own = self.accounts.iter().filter(|a| a.host == row.host);
        own.find(|a| a.host != Host::Omp || Some(a.provider.as_str()) == provider)
            .map_or(&[], |a| &a.meters)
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
    pub fn model(&self, id: u64) -> Option<&str> {
        self.sessions.model(id).or_else(|| {
            let session = self.sessions.session_id(id)?;
            self.usage
                .model
                .as_deref()
                .filter(|_| self.usage.session_id.as_deref() == Some(session))
        })
    }
    pub fn session_caption(&self, id: u64) -> String {
        let label = self.label(id);
        if let Some(model) = self.model(id) {
            format!("{model} · {label}")
        } else if self.sessions.host(id) == Host::Omp {
            format!("Model not reported · {label}")
        } else {
            label
        }
    }
    pub fn others(&self) -> impl Iterator<Item = &ClaudeRow> {
        self.rows.iter().filter(|r| Some(r.number) != self.front)
    }
    /// An agent that has limits but does not tell what it used.
    pub fn plain_detail(&self) -> bool {
        let known = [Host::Claude, Host::Codex, Host::Antigravity];
        self.showing_detail() && !known.contains(&self.detail_host())
    }
    /// The agent whose usage the page shows.
    pub fn detail_host(&self) -> Host {
        match self.account {
            Some((host, _)) => host,
            None => self.detail_row().map_or(Host::Claude, |r| r.host),
        }
    }
    /// The limits on the usage page, and what sets them apart from others of the same agent.
    pub fn detail_limits(&self) -> (&str, &[Meter]) {
        match self.account {
            Some((host, index)) if host != Host::Claude => self
                .accounts
                .get(index)
                .filter(|a| a.host == host)
                .map_or(("", &[]), |a| (&a.label, &a.meters)),
            _ => match self.detail_row() {
                Some(row) => ("", self.meters(row)),
                None => ("", &self.limits.meters),
            },
        }
    }
    /// What an agent other than Claude Code used.
    pub fn tokens(&self, host: Host) -> Option<&Tokens> {
        let mut own = self.accounts.iter().filter(|a| a.host == host);
        own.find_map(|a| a.tokens.as_ref())
    }
    /// Tokens of today, for the list of limits.
    pub fn today(&self, host: Host) -> Option<u64> {
        if host == Host::Claude {
            self.usage.today.as_ref().map(Totals::tokens)
        } else {
            self.tokens(host)?.today
        }
    }
    /// The session whose usage the page shows.
    pub fn detail_row(&self) -> Option<ClaudeRow> {
        self.selected().filter(|_| self.account.is_none())
    }
    pub fn show_usage(&mut self, host: Host, index: usize, now: Instant) {
        self.account = Some((host, index));
        self.fx.view = self.fx.begin(now);
    }
    pub fn scopes(&self) -> impl Iterator<Item = &Meter> {
        self.limits
            .meters
            .iter()
            .filter(|m| matches!(m.window, LimitWindow::WeeklyScoped { .. }))
    }
    pub fn list_count(&self) -> usize {
        if self.overview() {
            self.limit_rows().len()
        } else {
            self.others().count()
        }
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
    /// The working agents that the closed notch shows.
    pub fn closed_rows(&self) -> impl Iterator<Item = &ClaudeRow> {
        self.working_rows()
            .filter(|_| self.config.display.show_agents)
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
        self.fx.card = self
            .front
            .filter(|&old| old != id)
            .and_then(|old| self.fx.begin(Instant::now()).map(|at| (old, at)));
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
        if self.detail && self.selected().is_some() {
            // The page stays with the session that was opened.
        } else if self.snapshot.waiting > 0 {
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
        // These have to be heard even while something covers the notch.
        let always = matches!(notice, Notice::Timer(_) | Notice::Prayer(_));
        if (visible || always) && self.paused.is_none() && self.config.general.sounds {
            self.send(Command::Sound(match &notice {
                Notice::Timer(_) => Tone::Timer,
                Notice::Prayer(call) if call.moment == Moment::Now => Tone::Prayer,
                Notice::Session(SessionNotice::Done { .. }) => Tone::Done,
                Notice::Limit(alert) if alert.kind == LimitAlertKind::Reset => Tone::Done,
                _ => Tone::Attention,
            }));
        }
        if (visible && self.paused.is_none()) || notice.waits() {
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
                Change::Config(config, links, status) => {
                    if self.config.claude.cli_path != config.claude.cli_path
                        || self.config.claude.statusline_fallback
                            != config.claude.statusline_fallback
                    {
                        self.limits = QuotaUpdate::default();
                        self.queue.retain(|n| !matches!(n, Notice::Limit(_)));
                    }
                    if self.links != links {
                        self.sessions.keep(links);
                        self.accounts.retain(|a| links.has(a.host));
                        self.queue.retain(|n| match n {
                            Notice::Session(_) => false,
                            Notice::Limit(_) => links.claude,
                            Notice::Timer(_) | Notice::Prayer(_) => true,
                        });
                        self.notice = None;
                    }
                    if self.links.claude != links.claude {
                        self.limits = QuotaUpdate::default();
                        self.usage = UsageSnapshot::default();
                        self.selection = (None, None);
                        self.diagnostics = Diagnostics::default();
                        diagnostics = true;
                    }
                    if self.config.audio.restarts(&config.audio) {
                        self.audio = MediaSnapshot::default();
                        self.seek = None;
                    }
                    if self.config.weather.source() != config.weather.source() {
                        self.weather = None;
                        self.outlook = Outlook::Checking;
                    }
                    let look =
                        |c: &Config| (Theme::from_name(&c.display.theme), c.display.accent_color());
                    let worn = look(&self.config);
                    if worn != look(&config) {
                        self.worn = worn;
                        self.fx.colors = self.fx.begin(Instant::now());
                    }
                    self.config = *config;
                    clock::follow(&self.config.display.hours);
                    self.words_scroll(0, Instant::now());
                    self.links = links;
                    self.status = status;
                    self.sessions
                        .set_done_minimum(self.config.claude.done_min_seconds);
                    self.queue.retain(|n| enabled(&self.config, n));
                    if !self.config.timer.enabled && self.timer.active() {
                        self.timer_control(TimerControl::Reset);
                    }
                    self.timer.apply(self.config.timer.plan());
                    if !self.config.keeps_clips() {
                        self.copies.list.clear();
                    }
                    if self.shelf.limit(self.config.shelf.max_items as usize) {
                        self.shelf_changed();
                    }
                    self.look_up();
                    self.project(Instant::now());
                }
                Change::Mix(mut mix) => {
                    // The apps wait as they were until the Sound page asks for them again.
                    if self.mixing == Some(Scope::Device)
                        && let Some(old) = self.mix.take()
                    {
                        mix.apps = old.apps;
                    }
                    self.mix = Some(mix);
                    self.mix_scroll(0);
                }
                Change::Controls(controls) => self.set_controls(controls),
                Change::Shot(shot) => self.captured(shot, Instant::now()),
                Change::Hook(LiveEvent::Hook(bytes), at) if self.links.any() => {
                    let prior = self
                        .rows
                        .iter()
                        .filter(|r| matches!(r.status, ClaudeStatus::Done | ClaudeStatus::Failed))
                        .count();
                    self.sessions.receive(&bytes, at);
                    // An agent can still report for a moment after it was disconnected.
                    self.sessions.keep(self.links);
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
                    self.drop_answered();
                    for n in self.sessions.take_notices() {
                        self.notify(Notice::Session(n), visible);
                    }
                    self.diagnostics.last_event_at = Some(unix_now());
                    self.diagnostics.last_event_source = "Connected agent";
                    diagnostics = true;
                }
                Change::Exited(hosts) => {
                    self.sessions.exit(hosts);
                    self.project(Instant::now());
                    self.drop_answered();
                }
                Change::Hook(LiveEvent::StatusLine(readings), _)
                    if self.links.claude && self.config.claude.statusline_fallback =>
                {
                    self.send(Command::Quota(QuotaCommand::StatusLine(readings)));
                }
                Change::Limits(mut q) if self.links.claude => {
                    for a in q.alerts.drain(..) {
                        self.notify(Notice::Limit(a), visible);
                    }
                    self.diagnostics.last_limits_at = q.meters.iter().map(|m| m.observed_at).max();
                    self.diagnostics.limits_status.clone_from(&q.status);
                    diagnostics = true;
                    self.limits = q;
                    // The other agents answer later, and all at once.
                    if !Host::OTHERS.into_iter().any(|host| self.links.has(host)) {
                        self.refreshing = None;
                    }
                }
                Change::Accounts(mut found) => {
                    found.retain(|a| self.links.has(a.host));
                    self.accounts = found;
                    // A signed-out account can leave the list shorter than before.
                    self.list_step(0);
                    self.refreshing = None;
                }
                Change::Todo(todo) => self.todo = todo,
                Change::Welcome => self.tour = Some((0, Instant::now())),
                Change::Usage(u) if self.links.claude => self.usage = u,
                Change::Audio(m) if self.config.audio.enabled => {
                    if self.audio == m {
                        continue;
                    }
                    if self.audio.generation != m.generation || m.seek_duration().is_none() {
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
                    self.audio = m;
                    self.look_up();
                }
                // An answer for an earlier song can still arrive.
                Change::Lyrics(track, found) if self.track.as_ref() == Some(&track) => {
                    self.line = None;
                    self.sung = None;
                    self.words = found.map_or(Words::Offline, Words::Found);
                    self.words_scroll(0, Instant::now());
                }
                Change::Timer(timer) if self.config.timer.enabled && !self.timer.active() => {
                    self.timer = timer;
                    self.timer.apply(self.config.timer.plan());
                }
                Change::Shelf(paths) if self.shelf.items().is_empty() => {
                    self.shelf.add(paths, self.config.shelf.max_items as usize);
                }
                Change::Update(path) => self.update = Some(path),
                Change::System(sample) if self.watching => {
                    self.system.push(sample);
                    self.sampled = Some(Instant::now());
                }
                Change::Hud(level) if visible && self.config.display.hud => {
                    self.show_hud(level, Instant::now());
                }
                Change::Copied(what) if self.config.keeps_clips() => {
                    self.copied(what, Instant::now());
                }
                Change::Clips(known) if self.copies.list.items().is_empty() => {
                    for what in known.into_iter().rev() {
                        self.copies.list.add(Arc::new(what));
                    }
                }
                // An answer for an earlier place can still arrive.
                Change::Weather(source, report) if self.config.weather.source() == Some(source) => {
                    self.outlook = match report {
                        Report::Forecast(forecast) => {
                            self.weather = Some(forecast);
                            Outlook::Ready
                        }
                        Report::Offline => Outlook::Offline,
                        Report::NoLocation => Outlook::NoLocation,
                    };
                }
                Change::Look(id, mut look) if self.shelf.get(id).is_some() => {
                    if look.missing && self.moved.contains(&id) {
                        self.shelf_control(ShelfAction::Remove(id));
                    } else {
                        let known = self.looks.remove(&id).and_then(|old| old.art);
                        look.art = look.art.or(known);
                        self.looks.insert(id, look);
                    }
                }
                Change::Error(e) => self.status = e,
                _ => continue,
            }
            changed = true;
        }
        if diagnostics {
            self.send(Command::Diagnostics(self.diagnostics.clone()));
        }
        let mut present = Links::default();
        for row in &self.rows {
            present.set(row.host, true);
        }
        if self.present != present {
            self.present = present;
            self.send(Command::Present(present));
        }
        changed
    }
    /// Permission requests end with their answer or their session.
    fn drop_answered(&mut self) {
        let sessions = &self.sessions;
        self.queue.retain(|n| {
            !matches!(n, Notice::Session(SessionNotice::Permission { session, .. })
                if !sessions.is_waiting(*session))
        });
    }
    pub fn cancel_motion(&mut self) {
        self.rotation = None;
        self.slide = None;
        self.next_rotation = None;
        self.leaving_banner = None;
        self.fx.stop();
    }
    pub fn restore_front(&mut self, now: Instant) {
        self.detail = false;
        self.account = None;
        self.all_limits = false;
        self.project(now);
    }
    pub fn discard_transient(&mut self) {
        self.queue.retain(Notice::waits);
    }
    pub fn update(&mut self, now: Instant, mode: NotchMode, hover: bool, animate: bool) {
        self.fx.enabled = animate;
        let banner = self.banner();
        if self.synced_scroll.is_some_and(|(_, until)| now >= until) {
            self.synced_scroll = None;
        }
        if self.patience.is_some_and(|at| now >= at) {
            self.patience = None;
            self.unknown = self.track.is_none();
        }
        if self.paused.is_some_and(|at| now >= at) {
            self.paused = None;
        }
        if self.notice_tick.is_some_and(|at| now >= at) {
            self.notice_tick = None;
        }
        self.hud.take_if(|hud| now >= hud.until);
        if self.taken(now).is_none() {
            self.copies.taken = None;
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
        let wall = unix_ms();
        let alarm = match self.timer_sleep {
            TimerSleep::Suspended => None,
            TimerSleep::Resumed => {
                self.timer_sleep = TimerSleep::Awake;
                self.timer
                    .finish_after_sleep(wall, |at| clock::day(at / 1000))
            }
            TimerSleep::Awake => self.timer.finish(wall, |at| clock::day(at / 1000)),
        };
        if let Some(alarm) = alarm {
            self.send(Command::SaveTimer(self.timer));
            self.queue.retain(|n| !matches!(n, Notice::Timer(_)));
            self.notify(Notice::Timer(alarm), false);
        }
        self.timer_tick = if self.timer_sleep == TimerSleep::Suspended {
            None
        } else {
            self.timer.next_change(wall).map(|left| now + left)
        };
        self.pray(now, wall / 1000);
        // A paused notch shows no banner, so its time must not run out unseen.
        let held = hover || self.paused.is_some();
        let mut current = self.queue.current(&self.sessions, now, held).cloned();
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
        if self.notice != current || (current.is_some() && self.leaving_banner.is_some()) {
            if current.is_some() {
                self.leaving_banner = None;
            }
            self.banner_id += 1;
            self.notice_tick = current.is_some().then(|| now + NOTICE_LIFETIME);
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
        if (active && (mode.is_compact() || mode.is_panel()))
            || (mode.is_panel() && self.audio.playing && self.control(Control::Seek))
        {
            self.next_tick.get_or_insert(now + Duration::from_secs(1));
        } else {
            self.next_tick = None;
        }
        if mode.is_wide()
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
            self.notice_tick,
            self.hud.map(|hud| hud.until),
            self.copies.taken.map(|(_, at)| at + TAKEN),
            self.timer_tick,
            self.prayer_tick,
            self.line_tick,
            self.synced_scroll.map(|(_, until)| until),
            self.patience,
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
            Control::Seek => m.seek_duration().is_some(),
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
    /// Slider value and opacity. A captured drag does not depend on the hover hitbox.
    pub fn volume_slider(&self, now: Instant) -> Option<(f32, f32)> {
        let generation = self.audio.generation;
        if let Some((_, volume)) = self.volume_drag.filter(|(g, _)| *g == generation) {
            return Some((volume, 1.0));
        }
        let volume = self.audio.volume?;
        let mute = Action::Player(generation, Control::Mute);
        Some((
            volume,
            self.fx
                .hover(mute, now)
                .max(self.fx.hover(Action::Volume, now)),
        ))
    }
    pub fn set_volume_from_x(&mut self, x: f32) {
        let Some(volume) = self.audio.volume else {
            return;
        };
        let generation = self.audio.generation;
        let target =
            ((x - VOLUME_TRACK.start) / (VOLUME_TRACK.end - VOLUME_TRACK.start)).clamp(0.0, 1.0);
        let current = self
            .volume_drag
            .filter(|(g, _)| *g == generation)
            .map_or(volume, |(_, value)| value);
        self.volume_drag = Some((generation, target));
        if target != current {
            self.send(Command::Media(generation, MediaCommand::Level(target)));
        }
    }
    pub fn target(&self, mode: NotchMode, page: Page, x: f32, y: f32) -> Option<Action> {
        if let Some((stop, _)) = self.tour.filter(|_| mode.is_panel()) {
            let (tour, _) = TOUR_BUTTONS.into_iter().find(|(tour, [l, t, r, b])| {
                let inside = (*l..*r).contains(&x) && (*t..*b).contains(&y);
                inside && tour_label(*tour, stop).is_some()
            })?;
            return Some(Action::Tour(tour));
        }
        if mode == NotchMode::Notice {
            return Some(Action::Banner(self.banner_id));
        }
        if mode == NotchMode::Hud {
            return Some(Action::Page(self.page(page)));
        }
        if mode.is_compact() {
            if self.tabs().next().is_none() {
                return Some(Action::Settings);
            }
            if !mode.is_wide() {
                return Some(Action::Page(self.page(page)));
            }
            let left = self
                .left()
                .or(self.page_enabled(Page::Music).then_some(Page::Music))
                .filter(|_| x < self.fit.split);
            return Some(left.map_or(Action::Open(self.readable), Action::Page));
        }
        let footer = crate::render::panel_footer_top(mode);
        if y < footer && self.at_drawer(mode, x, y) {
            return self.drawer_target(footer, x, y);
        }
        if (footer..footer + 36.0).contains(&y) {
            let (left, width) = self.nav();
            // Many tabs reach into the place of the arrows.
            let arrows = left.min(54.0)..(left + width).max(486.0);
            if !arrows.contains(&x) {
                let step = if x < arrows.start { -1 } else { 1 };
                return self.neighbor(page, step).map(Action::Turn);
            }
            let x = x - left;
            if (width - 46.0..width).contains(&x) {
                return Some(Action::Settings);
            }
            let more = self.more().next().map(|_| Action::More);
            let buttons = self.bar().map(Action::Page).chain(more);
            return buttons.enumerate().find_map(|(i, action)| {
                let left = 4.0 + i as f32 * 40.0;
                (left..left + 40.0).contains(&x).then_some(action)
            });
        }
        if self.slide.is_some() {
            return None;
        }
        if y < 47.0 && x >= 478.0 && self.page_enabled(Page::Music) && !self.audio.app.is_empty() {
            return Some(Action::Page(Page::Music));
        }
        // A page behind the Control Center leads back from its title.
        if page != page.home() && x < 142.0 && (8.0..44.0).contains(&y) {
            return Some(Action::Page(page.home()));
        }
        // The panel can be taller than its page, so its shape does not tell.
        let empty = self.panel(page) == NotchMode::ExpandedEmpty;
        if page == Page::Agents
            && (8.0..44.0).contains(&y)
            && (LIMITS_BUTTON[0]..LIMITS_BUTTON[1]).contains(&x)
            && !empty
        {
            return self.limits_button();
        }
        if page == Page::Agents
            && y < 47.0
            && (REFRESH_BUTTON[0]..REFRESH_BUTTON[1]).contains(&x)
            && self.overview()
        {
            return Some(Action::Refresh);
        }
        let within = |[l, t, r, b]: [f32; 4], y: f32| (l..r).contains(&x) && (t..b).contains(&y);
        if page == Page::Shelf && self.page_enabled(page) {
            let half = SHELF_SWITCH.into_iter().find(|(_, at)| within(*at, y));
            if let Some((copies, _)) = half {
                return Some(Action::Clip(ClipAction::Show(copies)));
            }
        }
        if (46.0..78.0).contains(&y) && self.banner() {
            return Some(Action::Banner(self.banner_id));
        }
        if empty {
            return (!self.links.any() && (60.0..165.0).contains(&y)).then_some(Action::Settings);
        }
        let y = y - self.top();
        if page == Page::Music && TRANSPORT_Y.contains(&y) {
            if self.audio.volume.is_some() && VOLUME_SLIDER_X.contains(&x) {
                return Some(Action::Volume);
            }
            if let Some((action, _)) = self
                .music_buttons()
                .find(|(_, center)| (x - center).abs() < 16.0)
            {
                return Some(action);
            }
        }
        if page == Page::Agents {
            if self.overview() {
                let row = ((y - LIMITS_TOP) / ROW).floor();
                let shown = (0.0..self.visible_rows() as f32).contains(&row);
                let rows = self.limit_rows();
                let row = rows.get(self.offset + row.max(0.0) as usize)?;
                return row.usage.filter(|_| shown);
            }
            if self.showing_detail() {
                if x < 200.0 && (212.0..240.0).contains(&y) && !self.plain_detail() {
                    return Some(Action::Refresh);
                }
                return (self.returns() && x < 330.0 && (52.0..104.0).contains(&y))
                    .then_some(Action::Detail(false));
            }
            if (51.0..133.0).contains(&y) {
                return if x >= 474.0 {
                    self.front.map(Action::Pin)
                } else {
                    Some(Action::Detail(true))
                };
            }
            let rows = self.visible_rows();
            if (LIST_TOP..LIST_TOP + rows as f32 * ROW).contains(&y) {
                let index = ((y - LIST_TOP) / ROW) as usize;
                if x >= 522.0 && self.list_count() > rows {
                    let page = rows as i32;
                    return Some(Action::List(if index < rows / 2 { -page } else { page }));
                }
                let row = self.others().nth(self.offset + index)?;
                return Some(Action::Select(row.number));
            }
        } else if page == Page::Weather {
            if self.weather.is_some() {
                return SPANS
                    .iter()
                    .find(|(_, [l, t, r, b])| (*l..*r).contains(&x) && (*t..*b).contains(&y))
                    .map(|(span, _)| Action::Span(*span));
            }
            return (self.weather_link() && (60.0..165.0).contains(&y)).then_some(Action::Settings);
        } else if page == Page::Prayer {
            let link = self.prayer_place().is_none() && (60.0..165.0).contains(&y);
            return link.then_some(Action::Settings);
        } else if page == Page::System {
            let count = self.parts().count();
            return self
                .parts()
                .enumerate()
                .find(|(index, _)| {
                    let [l, t, r, b] = gauge(*index, count);
                    (l..r).contains(&x) && (t..b).contains(&y)
                })
                .filter(|(_, part)| self.system.switchable(*part))
                .map(|(_, part)| Action::Gauge(part));
        } else if page == Page::Tasks {
            if within(DRAFT, y) {
                // The plus is a button once there is something to add.
                let ready = x < DRAFT[0] + 34.0 && !self.draft.text().trim().is_empty();
                let action = if ready {
                    TodoAction::Add
                } else {
                    TodoAction::Write
                };
                return Some(Action::Todo(action));
            }
            if within(TODO_CLEAR, y) {
                let finished = self.todo.open() < self.todo.tasks().len();
                return finished.then_some(Action::Todo(TodoAction::Clear));
            }
            let row = ((y - TODO_TOP) / TODO_ROW).floor();
            if !(19.0..375.0).contains(&x) || !(0.0..TODO_ROWS as f32).contains(&row) {
                return None;
            }
            let id = self.todo.tasks().get(self.todo_offset + row as usize)?.id;
            return Some(Action::Todo(if x >= 345.0 {
                TodoAction::Remove(id)
            } else {
                TodoAction::Toggle(id)
            }));
        } else if page == Page::Shelf && self.copies.shown {
            if !self.config.keeps_clips() {
                return within(KEEP_CLIPS, y).then_some(Action::Clip(ClipAction::Keep));
            }
            let clips = self.copies.list.items();
            if !clips.is_empty() && x >= 440.0 && (246.0..272.0).contains(&y) {
                return Some(Action::Clip(ClipAction::Clear));
            }
            let row = ((y - CLIP_TOP) / CLIP_ROW).floor();
            if !(19.0..521.0).contains(&x) || !(0.0..CLIP_ROWS as f32).contains(&row) {
                return None;
            }
            let id = clips.get(self.copies.offset + row as usize)?.id;
            return Some(Action::Clip(if x >= 489.0 {
                ClipAction::Remove(id)
            } else {
                ClipAction::Copy(id)
            }));
        } else if page == Page::Shelf {
            let items = self.shelf.items();
            if items.is_empty() {
                return None;
            }
            if x >= 440.0 && (182.0..208.0).contains(&y) {
                return Some(Action::Shelf(ShelfAction::Clear));
            }
            if items.len() > TILES && (163.0..177.0).contains(&y) {
                let step = if x < 270.0 { -1 } else { 1 };
                return Some(Action::Shelf(ShelfAction::Scroll(step * TILES as i32)));
            }
            let (index, [_, top, right, _]) = (0..TILES)
                .map(|i| (i, tile(i)))
                .find(|(_, [l, t, r, b])| (*l..*r).contains(&x) && (*t..*b).contains(&y))?;
            let id = items.get(self.shelf_offset + index)?.id;
            return Some(Action::Shelf(if x >= right - 22.0 && y < top + 22.0 {
                ShelfAction::Remove(id)
            } else {
                ShelfAction::Item(id)
            }));
        } else if page == Page::Sound {
            return self.mix_target(x, y).map(Action::Mix);
        } else if page == Page::Control {
            return self.control_target(x, y);
        } else if page == Page::Capture {
            // The next one could take its place in the middle of a drag.
            let last = self.saved_shot().filter(|_| !self.capturing);
            if within(LAST_SHOT, y) && last.is_some() {
                let show = within(SHOW_SHOT, y);
                return Some(if show {
                    Action::ShowShot
                } else {
                    Action::ShotFile
                });
            }
            let shot = SHOTS.into_iter().find(|(_, at)| within(*at, y))?;
            return (!self.capturing).then_some(Action::Shot(shot.0));
        } else if page == Page::Timer {
            return self
                .timer_buttons()
                .find(|(_, [l, t, r, b])| (*l..*r).contains(&x) && (*t..*b).contains(&y))
                .map(|(control, _)| Action::Timer(control));
        } else if let Some(action) = self.aside_at(x, y) {
            return Some(action);
        } else {
            let control = if (134.0..162.0).contains(&y)
                && (TIMELINE.start - 6.0..TIMELINE.end + 6.0).contains(&x)
            {
                Control::Seek
            } else if TRANSPORT_Y.contains(&y) {
                TRANSPORT
                    .into_iter()
                    .find(|(_, center)| (x - center).abs() < 24.0)?
                    .0
            } else if (87.0..113.0).contains(&y) && (106.0..415.0).contains(&x) {
                Control::Cycle
            } else if (24.0..516.0).contains(&x)
                && self.config.audio.online_lyrics
                && self.control(Control::Seek)
                && let Some(row) = self.lyric_row_at(y)
                && let Words::Found(Lyrics::Synced(lines)) = &self.words
            {
                return self
                    .synced_index(row, lines.len())
                    .map(|line| Action::Line(self.audio.generation, line));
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
        let bytes = zenlid_core::encode_hook(Host::Claude, line.as_bytes(), 5).unwrap();
        d.sessions.receive(&bytes, now);
        d.project(now);
        for n in d.sessions.take_notices() {
            d.notify(Notice::Session(n), true);
        }
        d.update(now, NotchMode::Compact, false, true);
    }

    #[test]
    fn every_button_of_the_bar_can_be_clicked_up_to_its_edges() {
        let mut d = Dashboard::default();
        d.config.tabs.hidden.clear();
        d.config.shelf.enabled = true;
        d.config.weather.enabled = true;
        d.config.prayer.enabled = true;
        let more = d.more().next().map(|_| Action::More);
        let buttons: Vec<_> = d.bar().map(Action::Page).chain(more).collect();
        assert_eq!(buttons.len(), 6);
        let mode = NotchMode::Panel(316);
        let y = crate::render::panel_footer_top(mode) + 15.0;
        let (left, width) = d.nav();
        let at = |x| d.target(mode, Page::Timer, x, y);
        for (index, action) in buttons.into_iter().enumerate() {
            let start = left + 4.0 + index as f32 * 40.0;
            assert!(at(start + 1.0) == Some(action));
            assert!(at(start + 39.0) == Some(action));
        }
        assert!(at(left + width - 2.0) == Some(Action::Settings));
        assert!(matches!(at(20.0), Some(Action::Turn(_))));
        assert!(matches!(at(520.0), Some(Action::Turn(_))));
    }

    #[test]
    fn tasks_are_typed_finished_and_removed_where_they_are_shown() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        d.config.tasks.enabled = true;
        let at = |d: &Dashboard, x, y| match d.target(d.panel(Page::Tasks), Page::Tasks, x, y) {
            Some(Action::Todo(action)) => Some(action),
            _ => None,
        };
        assert!(at(&d, 35.0, 66.0) == Some(TodoAction::Write) && at(&d, 100.0, 100.0).is_none());
        for n in 0..7 {
            d.draft.insert(&format!("Task {n}"));
            d.todo_control(at(&d, 35.0, 66.0).unwrap(), now);
        }
        assert_eq!((d.todo.open(), d.draft.text()), (7, String::new()));
        // The newest is first, and the wheel stops at the last one.
        let row = |n: usize| TODO_TOP + TODO_ROW * n as f32 + 10.0;
        assert!(at(&d, 100.0, row(0)) == Some(TodoAction::Toggle(7)));
        d.todo_wheel(9, now);
        assert!(at(&d, 100.0, row(4)) == Some(TodoAction::Toggle(1)));
        assert!(at(&d, 100.0, row(5)).is_none());
        d.todo_control(at(&d, 360.0, row(4)).unwrap(), now);
        assert_eq!((d.todo.tasks().len(), d.todo_offset), (6, 1));
        assert!(at(&d, 450.0, 250.0).is_none());
        d.todo_control(TodoAction::Toggle(7), now);
        assert!(d.flow.cheer.is_none() && d.todo.tasks()[5].id == 7);
        d.todo_control(at(&d, 450.0, 250.0).unwrap(), now);
        assert_eq!(d.todo.tasks().len(), 5);
        // Only the end of the last open task is a reason to cheer.
        for id in 2..7 {
            d.todo_control(TodoAction::Toggle(id), now);
            assert_eq!(d.flow.cheer.is_some(), id == 6);
        }
    }

    #[test]
    fn the_tour_goes_both_ways_and_ends_after_its_last_stop() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        d.show_tour(0, now);
        let at = |d: &Dashboard, x, y| {
            let mode = d.panel(Page::Music);
            match d.target(mode, Page::Music, x, y) {
                Some(Action::Tour(tour)) => Some(tour),
                Some(_) => panic!("the page below reacts"),
                None => None,
            }
        };
        let [close, back, next, link] = [40.0, 400.0, 480.0, 250.0];
        assert!(at(&d, next, 215.0) == Some(Tour::Next) && at(&d, back, 215.0).is_none());
        assert!(at(&d, close, 215.0) == Some(Tour::Close) && at(&d, link, 160.0).is_none());
        d.show_tour(-1, now);
        assert!(d.tour.is_some_and(|(stop, _)| stop == 0));
        for (stop, shown) in STOPS.iter().enumerate().skip(1) {
            d.show_tour(1, now);
            assert!(d.tour.is_some_and(|(now, _)| now == stop));
            assert_eq!(at(&d, link, 160.0).is_some(), shown.link.is_some());
        }
        assert!(at(&d, close, 215.0).is_none());
        d.show_tour(1, now);
        assert!(d.tour.is_none());
    }

    #[test]
    fn a_prayer_is_announced_once_and_not_long_after_its_time() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        d.config.prayer.enabled = true;
        d.config.prayer.use_weather_location = false;
        d.config.prayer.city = Some("Jakarta".into());
        (d.config.prayer.lat, d.config.prayer.lon) = (Some(-6.2), Some(106.8));
        d.config.prayer.remind_minutes = 0;
        let start = 1_798_500_000;
        let at = d.prayers(start).unwrap().0.at;
        let told = |d: &mut Dashboard, unix| {
            d.pray(now, unix);
            let notice = d.queue.current(&d.sessions, now, true);
            notice.is_some_and(|n| matches!(n, Notice::Prayer(call) if call.at == at && call.moment == Moment::Now))
        };
        assert!(!told(&mut d, at - 60) && d.alarm_deadline().is_some());
        assert!(told(&mut d, at) && told(&mut d, at + 200));
        assert!(!told(&mut d, at + 400));
        // The PC slept through it.
        d.prayed = Some(at - 60);
        assert!(!told(&mut d, at + 3_600));
        // Nothing is due while the tab is hidden.
        d.config.tabs.hidden = vec!["prayer".into()];
        d.pray(now, at);
        assert!(d.alarm_deadline().is_none());
    }

    #[test]
    fn imsak_is_announced_before_a_fast_and_only_then() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        d.config.prayer.enabled = true;
        d.config.prayer.use_weather_location = false;
        d.config.prayer.city = Some("Jakarta".into());
        // A place where the clocks of this PC are right.
        let noon = 1_798_675_200;
        let longitude = clock::offset(noon) as f64 / 240.0;
        (d.config.prayer.lat, d.config.prayer.lon) = (Some(0.0), Some(longitude));
        d.config.fasting.imsak_minutes = Some(10);
        let (days, fast) = d.fasting(noon).unwrap().next.unwrap();
        assert!(fast == Fast::Ramadan && d.fasting(noon).unwrap().today.is_none());
        let fajr = |d: &Dashboard, day: i64| d.prayers(noon + day * 86_400).unwrap().1[0];
        let told = |d: &mut Dashboard, unix| {
            d.prayed = Some(unix - 60);
            d.pray(now, unix);
            match d.queue.current(&d.sessions, now, true) {
                Some(Notice::Prayer(call)) => Some(call.moment),
                _ => None,
            }
        };
        let at = fajr(&d, days) - 600;
        assert_eq!(told(&mut d, at), Some(Moment::Imsak));
        let at = fajr(&d, 0) - 600;
        assert_eq!(told(&mut d, at), Some(Moment::Soon));
        // The answer follows a changed choice at once.
        d.config.fasting.hijri_shift = 1;
        assert_eq!(d.fasting(noon).unwrap().next.unwrap().0, days - 1);
        d.config.fasting.enabled = false;
        assert!(d.fasting(noon).is_none());
    }

    #[test]
    fn limits_can_be_read_again_from_their_own_page() {
        let mut d = Dashboard::default();
        d.links.omp = true;
        let at = |d: &Dashboard| d.target(d.panel(Page::Agents), Page::Agents, 370.0, 24.0);
        assert!(at(&d) != Some(Action::Refresh));
        d.accounts = vec![Gauges {
            host: Host::Omp,
            provider: "anthropic".into(),
            label: "OMP account 1".into(),
            meters: Vec::new(),
            tokens: None,
        }];
        assert!(at(&d) == Some(Action::Refresh));

        let now = Instant::now();
        d.refresh(now);
        assert!(d.refreshing(now) && !d.refreshing(now + REFRESH_PATIENCE));
    }

    #[test]
    fn limits_list_each_account_once_under_its_owner() {
        let week = |used, reset| {
            let reading = zenlid_core::Reading {
                window: LimitWindow::Weekly,
                used_percent: used,
                resets_at: Some(reset),
            };
            let mut limits = zenlid_core::Limits::default();
            limits.observe(zenlid_core::LimitSource::Usage, &[reading], 1, 0);
            limits.meters()[0].clone()
        };
        let account = |host, provider: &str, label: &str, meter| Gauges {
            host,
            provider: provider.into(),
            label: label.into(),
            meters: vec![meter],
            tokens: None,
        };
        let mut d = Dashboard::default();
        d.limits.meters = vec![week(0.0, 90_000)];
        d.accounts = vec![
            account(Host::Codex, "", "", week(17.0, 50_000)),
            account(
                Host::Omp,
                "openai-codex",
                "OMP account 1",
                week(18.0, 50_120),
            ),
            account(Host::Omp, "anthropic", "OMP account 1", week(0.0, 90_000)),
            account(Host::Omp, "anthropic", "OMP account 2", week(48.0, 20_000)),
            account(Host::Omp, "zai", "OMP account 1", week(5.0, 50_000)),
        ];
        let rows: Vec<_> = d.limit_rows().iter().map(|r| (r.name, r.label)).collect();
        assert_eq!(
            rows,
            [
                ("Claude Code", ""),
                ("Claude", "OMP account 2"),
                ("Codex", ""),
                ("zai", "OMP account 1"),
            ]
        );
        // The same moment with another use is another account.
        d.accounts[1].meters[0].used_percent = 60.0;
        assert_eq!(d.limit_rows().len(), 5);
        // Without its own agent, an account of Oh My Pi still shows.
        d.limits.meters.clear();
        assert!(d.limit_rows()[0].usage.is_none());
        assert_eq!(d.limit_rows().len(), 5);
    }

    #[test]
    fn limits_of_every_agent_are_one_click_away_while_one_works() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        d.links.claude = true;
        d.links.codex = true;
        hook(&mut d, now, "UserPromptSubmit", "a");
        let sessions = d.panel(Page::Agents);
        let button = |d: &Dashboard| d.target(d.panel(Page::Agents), Page::Agents, 430.0, 24.0);
        assert!(!d.overview());
        assert!(button(&d) == Some(Action::Limits(true)));

        d.show_limits(true, now);
        assert!(d.overview() && d.panel(Page::Agents) != sessions);
        // Codex is connected but has not answered yet.
        let hosts: Vec<_> = d.limit_rows().iter().map(|r| r.host).collect();
        assert_eq!(hosts, [Host::Claude, Host::Codex]);
        assert!(button(&d) == Some(Action::Limits(false)));

        // Claude Code opens its usage although a session of it runs. Codex has no such page.
        let row = |d: &Dashboard, row: f32| {
            let y = LIMITS_TOP + ROW * (row + 0.5);
            d.target(d.panel(Page::Agents), Page::Agents, 200.0, y)
        };
        assert!(row(&d, 0.0) == Some(Action::Usage(Host::Claude, 0)) && row(&d, 9.0).is_none());
        d.show_usage(Host::Claude, 0, now);
        assert!(d.showing_detail() && !d.plain_detail() && d.detail_row().is_none());
        assert!(
            d.target(d.panel(Page::Agents), Page::Agents, 60.0, 78.0)
                == Some(Action::Detail(false))
        );
        d.show_detail(false, now);
        assert!(d.overview());

        // More accounts than fit are scrolled, never cut off.
        for number in 0..9 {
            d.accounts.push(Gauges {
                host: Host::Omp,
                provider: "openai-codex".into(),
                label: format!("OMP account {number}"),
                meters: Vec::new(),
                tokens: None,
            });
        }
        assert_eq!(d.list_count(), 11);
        let NotchMode::Panel(height) = d.panel(Page::Agents) else {
            panic!("limits need a panel");
        };
        assert!(height <= zenlid_core::MAX_PANEL_HEIGHT);
        assert!(d.over_list(Page::Agents, 100.0));
        d.list_step(100);
        assert_eq!(d.offset, 11 - LIMIT_ROWS);

        d.restore_front(now);
        assert!(!d.overview() && d.offset == 0);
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
    fn the_mascot_rests_while_a_request_keeps_waiting() {
        let now = Instant::now();
        let mut d = Dashboard::default();
        hook(&mut d, now, "PermissionRequest", "a");
        assert!(d.notice.is_some() && !d.notice_rests());
        let later = now + NOTICE_LIFETIME;
        assert!(d.deadline(true).is_some_and(|at| at <= later));
        d.update(later, NotchMode::Notice, false, true);
        assert!(d.notice.is_some() && d.notice_rests());
        assert!(d.deadline(true).is_none_or(|at| at > later));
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
            let bytes =
                zenlid_core::encode_hook(Host::Claude, line.as_bytes(), i as u64 + 1).unwrap();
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
    fn viewing_omp_completion_clears_the_banner_but_keeps_the_session() {
        let start = Instant::now();
        let now = start + Duration::from_secs(40);
        let mut d = Dashboard::default();
        d.links.omp = true;
        for (index, (event, at)) in [("Invocation", start), ("Stop", now)]
            .into_iter()
            .enumerate()
        {
            let input = format!(r#"{{"hook_event_name":"{event}","session_id":"test-omp"}}"#);
            let bytes = zenlid_core::encode_hook(Host::Omp, input.as_bytes(), index as u64 + 1)
                .expect("valid OMP event");
            d.sessions.receive(&bytes, at);
            d.project(at);
        }
        for notice in d.sessions.take_notices() {
            d.notify(Notice::Session(notice), true);
        }
        let mode = d.panel(Page::Agents);
        d.update(now, mode, true, true);
        let with_banner = d.panel(Page::Agents);
        let id = d.banner_id;
        assert!(d.banner());
        assert!(d.view_banner(id + 1, now).is_none());
        assert!(d.view_banner(id, now) == Some(Page::Agents));
        d.update(now, with_banner, true, true);
        assert!(d.notice.is_none());
        assert_ne!(d.panel(Page::Agents), with_banner);
        assert!(!matches!(
            d.target(d.panel(Page::Agents), Page::Agents, 270.0, 62.0),
            Some(Action::Banner(_))
        ));
        assert!(matches!(
            d.drawn_banner(),
            Some(Notice::Session(SessionNotice::Done { .. }))
        ));
        let midway = d.moving_top(now + SLIDE / 2);
        assert!(midway > 0.0 && midway < BANNER);
        assert!(
            d.selected()
                .is_some_and(|row| row.host == Host::Omp && row.status == ClaudeStatus::Done)
        );
        d.fx.settle(now + SLIDE);
        assert!(d.drawn_banner().is_none());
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
        fx.enter(start, false);
        assert!(fx.point_at(action, start));
        assert!(!fx.active());
        assert_eq!(fx.hover(Action::Refresh, start), 1.0);

        fx.point_at(None, start);
        fx.enter(start, true);
        fx.point_at(action, start);
        fx.card = Some((1, start));
        assert!(fx.active() && fx.moving());
        assert_eq!(fx.entered(0, start), 0.0);
        fx.settle(start + TURN.max(ENTER + 2 * STAGGER));
        assert!(!fx.active());
        fx.point_at(None, start);
        assert_eq!(fx.hover(Action::Refresh, start), 1.0);
        assert_eq!(fx.hover(Action::Refresh, start + HOVER), 0.0);
        assert!(!fx.moving());

        // The tabs fold up again from where they were when the pointer turned back.
        assert!(fx.reach(true, start) && !fx.reach(true, start));
        let halfway = start + FADE / 3;
        let open = fx.bar(halfway);
        assert!(open > 0.5 && open < 1.0);
        fx.reach(false, halfway);
        assert!((fx.bar(halfway) - open).abs() < 0.01);
        assert_eq!(fx.bar(halfway + FADE), 0.0);
    }

    #[test]
    fn one_session_opens_its_usage_and_several_open_the_list() {
        let now = Instant::now();
        let mut d = Dashboard {
            links: Links {
                claude: true,
                ..Links::default()
            },
            ..Dashboard::default()
        };
        assert_eq!(d.panel(Page::Agents), NotchMode::ExpandedEmpty);
        hook(&mut d, now, "UserPromptSubmit", "a");
        assert_eq!(d.panel(Page::Agents), NotchMode::Panel(304));
        for id in ["b", "c"] {
            hook(&mut d, now, "UserPromptSubmit", id);
        }
        let list = d.panel(Page::Agents);
        assert_eq!(list, NotchMode::Panel(304));
        let at = |d: &Dashboard, x, y| d.target(list, Page::Agents, x, y);
        assert!(matches!(at(&d, 100.0, 90.0), Some(Action::Detail(true))));
        assert!(matches!(at(&d, 494.0, 90.0), Some(Action::Pin(_))));
        let first = d.others().next().unwrap().number;
        assert!(matches!(at(&d, 100.0, 175.0), Some(Action::Select(id)) if id == first));
        d.show_detail(true, now);
        assert!(matches!(at(&d, 60.0, 78.0), Some(Action::Detail(false))));
        assert!(at(&d, 100.0, 175.0).is_none());
        d.restore_front(now);
        assert!(!d.showing_detail());
    }

    #[test]
    fn a_banner_moves_the_controls_with_the_page() {
        let mut d = Dashboard::default();
        d.audio.can_toggle = true;
        d.audio.app = "Player".into();
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));
        d.notice = Some(Notice::Session(SessionNotice::Failed { session: 1 }));
        let mode = d.panel(Page::Music);
        assert_eq!(mode, NotchMode::Panel(328));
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
    fn closed_notch_follows_its_content() {
        let mut d = Dashboard::default();
        let now = Instant::now();
        let fit = |width| Fit {
            width,
            center: 120.0,
            split: 170.0,
        };
        d.fx.enabled = true;
        d.refit(fit(240), now, true);
        assert_eq!(d.compact_mode(), NotchMode::Fitted(240));
        // The content starts from its old place and arrives together with the edges.
        assert_eq!(d.placed(now)[0], 264.0);
        assert_eq!(d.placed(now + FIT), [240.0, 120.0, 170.0]);
        assert!(matches!(
            d.target(d.compact_mode(), Page::Agents, 210.0, 16.0),
            Some(Action::Open(None))
        ));
        d.audio.app = "Browser".into();
        assert!(matches!(
            d.target(d.compact_mode(), Page::Agents, 110.0, 16.0),
            Some(Action::Page(Page::Music))
        ));
        d.config.display.minimal = true;
        assert_eq!(d.compact_mode(), NotchMode::Fitted(240));
        d.paused = Some(now + Duration::from_secs(1));
        assert_eq!(d.compact_mode(), NotchMode::CompactMinimal);
    }

    #[test]
    fn minimal_notch_stays_small_and_the_panel_names_the_model() {
        let mut d = Dashboard::default();
        d.config.display.minimal = true;
        let now = Instant::now();
        assert_eq!(d.compact_mode(), NotchMode::CompactMinimal);
        hook(&mut d, now, "UserPromptSubmit", "demo");
        let id = d.front.unwrap();
        d.usage.model = Some("claude-opus-5".into());
        d.usage.session_id = Some("other".into());
        assert_eq!(d.compact_mode(), NotchMode::CompactMinimal);
        assert!(!d.session_caption(id).contains("claude-opus-5"));
        d.usage.session_id = Some("demo".into());
        assert_eq!(d.compact_mode(), NotchMode::CompactMinimal);
        assert!(d.session_caption(id).starts_with("claude-opus-5 · "));
    }

    #[test]
    fn completed_omp_details_keep_the_reported_model_in_both_project_modes() {
        let mut d = Dashboard::default();
        let now = Instant::now();
        for (at, event) in [
            (1, br#"{"hook_event_name":"Invocation","session_id":"omp-fixture","cwd":"D:/work/example"}"#.as_slice()),
            (2, br#"{"hook_event_name":"Stop","session_id":"omp-fixture","model":"gpt-6.2-sol"}"#.as_slice()),
        ] {
            let bytes = zenlid_core::encode_hook(Host::Omp, event, at).unwrap();
            let received = now + Duration::from_secs(at);
            assert!(d.sessions.receive(&bytes, received));
            d.project(received);
            if at == 1 {
                let id = d.selected().unwrap().number;
                assert_eq!(d.session_caption(id), "Model not reported · Session 1");
            }
        }
        let row = d.selected().unwrap();
        assert_eq!(row.status, ClaudeStatus::Done);
        assert_eq!(d.session_caption(row.number), "gpt-6.2-sol · Session 1");
        d.config.agents.show_project_names = true;
        assert_eq!(d.session_caption(row.number), "gpt-6.2-sol · #1 · example");
    }

    #[test]
    fn notch_only_counts_as_idle_without_playback_work_or_requests() {
        let mut d = Dashboard::default();
        let now = Instant::now();
        let delay = Some(Duration::from_secs(300));
        assert_eq!(d.idle_after(), delay);
        d.audio.app = "Player".into();
        assert_eq!(d.idle_after(), delay);
        d.audio.playing = true;
        assert_eq!(d.idle_after(), None);
        d.paused = Some(now);
        assert_eq!(d.idle_after(), delay);
        d.paused = None;
        d.audio.playing = false;
        hook(&mut d, now, "UserPromptSubmit", "one");
        assert_eq!(d.idle_after(), None);
        hook(&mut d, now, "PermissionRequest", "one");
        assert_eq!(d.idle_after(), None);
        hook(&mut d, now, "Stop", "one");
        assert_eq!(d.idle_after(), delay);
        d.config.general.hide_when_idle_minutes = 0;
        assert_eq!(d.idle_after(), None);
    }

    /// A countdown that ended while nobody was looking.
    fn overdue() -> Timer {
        Timer::from_json(br#"{"minutes":5,"phase":{"running":{"ends_at":1}}}"#).unwrap()
    }

    #[test]
    fn a_running_timer_takes_the_clock_but_leaves_music_in_place() {
        let mut d = Dashboard::default();
        let at = |d: &Dashboard| d.target(NotchMode::Compact, Page::Agents, 60.0, 16.0);
        assert_eq!(d.left(), None);
        d.timer_control(TimerControl::Toggle);
        assert_eq!(d.left(), Some(Page::Timer));
        assert_eq!(d.compact_mode(), NotchMode::Fitted(264));
        assert_eq!(d.idle_after(), None);
        assert!(matches!(at(&d), Some(Action::Page(Page::Timer))));
        d.audio.app = "Player".into();
        assert!(matches!(at(&d), Some(Action::Page(Page::Music))));
        d.audio.app.clear();
        d.timer_control(TimerControl::Toggle);
        assert_eq!(d.left(), Some(Page::Timer));
        assert!(d.idle_after().is_some());
        d.config.timer.enabled = false;
        assert_eq!(d.left(), None);
    }

    #[test]
    fn a_finished_timer_waits_until_the_notch_can_show_it() {
        let now = Instant::now();
        let mut d = Dashboard {
            timer: overdue(),
            paused: Some(now + Duration::from_secs(60)),
            ..Dashboard::default()
        };
        d.update(now, NotchMode::CompactIdle, false, false);
        assert!(!d.timer.clock().active() && d.alarm_deadline().is_none());
        d.discard_transient();
        d.update(
            now + Duration::from_secs(30),
            NotchMode::CompactIdle,
            false,
            false,
        );
        assert!(!d.banner());
        d.update(
            now + Duration::from_secs(61),
            NotchMode::CompactIdle,
            false,
            true,
        );
        let alarm = zenlid_core::timer::Alarm::Countdown(300);
        assert!(d.banner() && d.notice == Some(Notice::Timer(alarm)));
        d.update(
            now + Duration::from_secs(70),
            NotchMode::Notice,
            false,
            true,
        );
        assert_eq!(d.notice, Some(Notice::Timer(alarm)));
        d.update(
            now + Duration::from_secs(71),
            NotchMode::Notice,
            false,
            true,
        );
        assert_eq!(d.notice, None);
    }

    #[test]
    fn timer_buttons_follow_its_state_and_tabs_go_around() {
        let mut d = Dashboard::default();
        d.config.control.enabled = false;
        d.config.weather.enabled = true;
        let at = |d: &Dashboard, x, y| d.target(d.panel(Page::Timer), Page::Timer, x, y);
        let control = |d: &Dashboard, x, y| match at(d, x, y) {
            Some(Action::Timer(control)) => Some(control),
            _ => None,
        };
        let reset = |d: &Dashboard| control(d, 487.0, 122.0) == Some(TimerControl::Reset);
        // Nothing to reset yet, then the phase, then the round.
        assert!(control(&d, 470.0, 180.0) == Some(TimerControl::Skip) && !reset(&d));
        d.timer_control(TimerControl::Toggle);
        // Modes and lengths wait until the timer stops.
        assert!(at(&d, 350.0, 70.0).is_none() && at(&d, 230.0, 180.0).is_none());
        for _ in 0..2 {
            d.timer_control(TimerControl::Skip);
            assert!(reset(&d));
        }
        d.timer_control(TimerControl::Reset);
        assert!(!reset(&d));
        // A focus length is a setting. The other lengths are not.
        d.timer_control(control(&d, 300.0, 180.0).unwrap());
        assert_eq!(
            (d.config.timer.focus_min, d.timer.clock().minutes()),
            (45, 45)
        );

        d.timer_control(control(&d, 270.0, 70.0).unwrap());
        assert!(d.timer.mode() == Mode::Stopwatch && at(&d, 230.0, 180.0).is_none());
        d.timer_control(TimerControl::Toggle);
        assert!(d.timing() && reset(&d) && d.left() == Some(Page::Timer));
        d.timer_control(TimerControl::Reset);
        assert!(!d.timing());

        d.timer_control(control(&d, 350.0, 70.0).unwrap());
        assert!(control(&d, 300.0, 180.0) == Some(TimerControl::Set(10)));
        d.timer_control(TimerControl::Set(1));
        d.timer_control(control(&d, 110.0, 180.0).unwrap());
        assert_eq!(d.timer.clock().minutes(), 1);
        assert_eq!(d.config.timer.focus_min, 45);
        d.timer_control(TimerControl::Toggle);
        assert!(at(&d, 300.0, 180.0).is_none() && reset(&d));
        assert_eq!(d.neighbor(Page::Agents, -1), Some(Page::Weather));
        d.config.weather.enabled = false;
        assert_eq!(d.neighbor(Page::System, 1), Some(Page::Agents));
        d.config.shelf.enabled = true;
        d.config.tabs.order = vec!["timer".into(), "music".into()];
        assert!(
            d.tabs()
                .take(4)
                .eq([Page::Timer, Page::Music, Page::Agents, Page::Shelf])
        );
        d.config.audio.enabled = false;
        d.config.agents.enabled = false;
        d.config.shelf.enabled = false;
        d.config.system.enabled = false;
        assert_eq!(d.neighbor(Page::Timer, 1), None);
    }

    #[test]
    fn a_time_can_be_typed_for_the_timer_and_for_focus() {
        let mut d = Dashboard::default();
        let dial = |d: &Dashboard| d.target(d.panel(Page::Timer), Page::Timer, 270.0, 125.0);
        let typed = |keys: &str| {
            let mut typed = Typed::new(keys == "31");
            keys.chars().for_each(|c| typed.push(c));
            Some(typed)
        };
        let change = Some(Action::Timer(TimerControl::Type));
        assert!(d.timer.mode() == Mode::Focus && dial(&d) == change);
        d.entry = typed("31");
        d.end_entry(true);
        assert_eq!((d.config.timer.focus_min, d.entry.is_none()), (31, true));

        d.timer_control(TimerControl::Mode(Mode::Countdown));
        assert!(dial(&d) == change);
        d.entry = typed("130");
        d.end_entry(true);
        assert_eq!(d.timer.clock().seconds(), 90);
        for (keys, keep) in [("500", false), ("", true)] {
            d.entry = typed(keys);
            d.end_entry(keep);
            assert_eq!(d.timer.clock().seconds(), 90, "{keys}");
        }
        for (step, seconds) in [(1, 150), (-1, 90), (-1, 30), (-1, 30)] {
            d.timer_control(TimerControl::Step(step));
            assert_eq!(d.timer.clock().seconds(), seconds);
        }
        d.timer_control(TimerControl::Toggle);
        assert!(dial(&d).is_none(), "a running timer keeps its time");
        d.timer_control(TimerControl::Reset);
        d.timer_control(TimerControl::Mode(Mode::Stopwatch));
        assert!(dial(&d).is_none(), "a stopwatch has no length");
    }

    #[test]
    fn shelf_tiles_scroll_and_a_smaller_shelf_stays_in_range() {
        let mut d = Dashboard::default();
        d.config.shelf.enabled = true;
        let at = |d: &Dashboard, x, y| match d.target(d.panel(Page::Shelf), Page::Shelf, x, y) {
            Some(Action::Shelf(action)) => Some(action),
            _ => None,
        };
        assert!(at(&d, 78.0, 100.0).is_none() && at(&d, 480.0, 195.0).is_none());
        d.shelf_add((0..7).map(|n| format!("C:\\{n}.txt")).collect());
        let ids: Vec<_> = d.shelf.items().iter().map(|item| item.id).collect();
        assert!(at(&d, 78.0, 100.0) == Some(ShelfAction::Item(ids[0])));
        assert!(at(&d, 120.0, 60.0) == Some(ShelfAction::Remove(ids[0])));
        assert!(at(&d, 126.0, 100.0).is_none());
        assert!(at(&d, 400.0, 170.0) == Some(ShelfAction::Scroll(5)));
        d.shelf_control(ShelfAction::Scroll(5));
        assert!(at(&d, 78.0, 100.0) == Some(ShelfAction::Item(ids[2])));
        d.shelf_control(ShelfAction::Remove(ids[6]));
        assert!(at(&d, 78.0, 100.0) == Some(ShelfAction::Item(ids[1])));
        d.shelf_control(at(&d, 480.0, 195.0).unwrap());
        assert!(d.shelf.items().is_empty() && d.shelf_offset == 0);
    }

    #[test]
    fn copies_move_to_the_top_and_each_row_keeps_its_own_button() {
        let (mut d, now) = (Dashboard::default(), Instant::now());
        d.config.shelf.enabled = true;
        let at = |d: &Dashboard, x, y| match d.target(d.panel(Page::Shelf), Page::Shelf, x, y) {
            Some(Action::Clip(action)) => Some(action),
            _ => None,
        };
        assert!(at(&d, 430.0, 25.0) == Some(ClipAction::Show(true)));
        d.clip_control(ClipAction::Show(true), now);
        // Nothing is kept before somebody asks for it.
        assert!(at(&d, 270.0, 170.0) == Some(ClipAction::Keep) && at(&d, 100.0, 60.0).is_none());
        d.clip_control(ClipAction::Keep, now);
        assert!(at(&d, 270.0, 170.0).is_none() && d.config.keeps_clips());

        let text = |n: u32| Copied::Text(n.to_string());
        (0..7).for_each(|n| d.copied(text(n), now));
        let ids: Vec<_> = d.copies.list.items().iter().map(|clip| clip.id).collect();
        assert!(at(&d, 100.0, 60.0) == Some(ClipAction::Copy(ids[0])));
        assert!(at(&d, 505.0, 60.0 + CLIP_ROW) == Some(ClipAction::Remove(ids[1])));
        assert!(at(&d, 480.0, 260.0) == Some(ClipAction::Clear));
        assert!(d.shelf_wheels(100.0) && !d.shelf_wheels(300.0));
        d.shelf_wheel(99, now);
        assert!(at(&d, 100.0, 60.0) == Some(ClipAction::Copy(ids[2])));
        d.clip_control(ClipAction::Remove(ids[6]), now);
        assert!(at(&d, 100.0, 60.0) == Some(ClipAction::Copy(ids[1])));

        // A copy from here comes back from Windows. Its row stays until its mark was seen.
        d.fx.enabled = true;
        d.take(ids[4], now);
        d.copied(text(2), now);
        assert!(d.copies.list.items()[0].id == ids[4] && d.copies.offset == 0);
        let before = d.clip_place(0, ids[4], now);
        assert!(before > CLIP_TOP && d.clip_place(0, ids[4], now + LINGER) == before);
        assert_eq!(d.clip_place(0, ids[4], now + LINGER + ROWS), CLIP_TOP);
        assert!(d.taken(now).is_some() && d.taken(now + TAKEN).is_none());
        d.clip_control(ClipAction::Clear, now);
        assert!(at(&d, 100.0, 60.0).is_none());
    }

    #[test]
    fn a_held_volume_key_moves_one_bar_that_leaves_after_the_last_change() {
        let (mut d, now) = (Dashboard::default(), Instant::now());
        let loud = |level, muted| Loudness { level, muted };
        d.fx.enabled = true;
        d.show_hud(Level::Volume(loud(0.2, false), loud(0.4, false)), now);
        assert_eq!(d.hud.unwrap().loudness(0.0), [0.2, 0.0]);
        let later = now + HUD_MOTION / 2;
        let shown = d.hud.unwrap().loudness(d.fx.hud(later));
        assert!(shown[0] > 0.3 && shown[0] < 0.4);
        // The next step goes on from what is on the screen, not from the old goal.
        d.show_hud(Level::Volume(loud(0.4, false), loud(0.6, true)), later);
        assert_eq!(d.hud.unwrap().loudness(0.0), shown);
        assert_eq!(d.hud.unwrap().loudness(1.0), [0.6, 1.0]);
        d.update(now + HUD, NotchMode::Hud, false, true);
        assert!(d.hud_until() == Some(later + HUD) && d.deadline(false).is_some());
        d.update(later + HUD, NotchMode::Hud, false, true);
        assert!(d.hud_until().is_none());
        // Caps Lock starts at its other end, whatever was shown before.
        d.show_hud(Level::CapsLock(true), now);
        assert_eq!(d.hud.unwrap().loudness(0.0), [0.0, 0.0]);
        d.paused = Some(now + HUD);
        assert!(d.hud_until().is_none());
    }

    #[test]
    fn weather_asks_for_a_place_and_leaves_the_closed_notch_when_old() {
        let mut d = Dashboard::default();
        d.config.weather.enabled = true;
        let at = |d: &Dashboard| {
            matches!(
                d.target(d.panel(Page::Weather), Page::Weather, 270.0, 150.0),
                Some(Action::Settings)
            )
        };
        assert!(at(&d));
        (d.config.weather.lat, d.config.weather.lon) = (Some(1.0), Some(2.0));
        assert!(!at(&d));
        d.outlook = Outlook::NoLocation;
        assert!(at(&d));
        d.weather = serde_json::from_str(
            r#"{"at":1000,"latitude":1.0,"longitude":2.0,"offset":0,"temperature":20.0,
                "feels":20.0,"humidity":50.0,"wind":3.0,"pressure":1010.0,
                "code":0,"day":true,"hours":[],"days":[]}"#,
        )
        .ok();
        assert!(d.weather.is_some() && !at(&d));
        let week = d.target(d.panel(Page::Weather), Page::Weather, 210.0, 66.0);
        assert!(week == Some(Action::Span(Span::Week)));
        assert!(d.weather_closed(2000).is_some() && d.weather_closed(11_800).is_none());
        d.config.weather.show_closed = false;
        assert!(d.weather_closed(2000).is_none());
    }

    #[test]
    fn only_system_cards_with_a_choice_react_to_clicks() {
        let drive = |letter| zenlid_core::system::Drive {
            letter,
            used: 1,
            total: 2,
            rate: None,
        };
        let mut d = Dashboard::default();
        let at = |d: &Dashboard, x, y| match d.target(d.panel(Page::System), Page::System, x, y) {
            Some(Action::Gauge(part)) => Some(part),
            _ => None,
        };
        // Without a GPU the drive moves up to the third place, and fills that row.
        d.system.push(zenlid_core::system::Sample {
            cpu: Some(5.0),
            memory: Some((1, 2)),
            drives: vec![drive('C'), drive('D')],
            ..Default::default()
        });
        assert_eq!(at(&d, 100.0, 170.0), Some(Part::Disk));
        assert_eq!(at(&d, 400.0, 170.0), Some(Part::Disk));
        assert_eq!(at(&d, 100.0, 80.0), None);
        // Hidden cards leave no gap, and the panel gets shorter.
        let before = d.panel(Page::System);
        d.config.system.cpu = false;
        assert_eq!(at(&d, 100.0, 80.0), None);
        assert_eq!(at(&d, 400.0, 80.0), Some(Part::Disk));
        assert_eq!(at(&d, 270.0, 80.0), None);
        assert!(d.panel(Page::System) != before);
    }

    #[test]
    fn a_dragged_item_only_leaves_the_shelf_when_asked() {
        let mut d = Dashboard::default();
        d.shelf_add(vec!["C:\\a.txt".into(), "C:\\b.txt".into()]);
        let [a, b] = [d.shelf.items()[0].id, d.shelf.items()[1].id];
        d.shelf_dragged(a, true, false);
        d.shelf_dragged(b, false, true);
        assert_eq!(d.shelf.items().len(), 2);
        assert_eq!(d.moved, [b]);
        d.config.shelf.remove_after_drag = true;
        d.shelf_dragged(a, false, false);
        assert!(d.shelf.get(a).is_some());
        d.shelf_dragged(a, true, false);
        assert!(d.shelf.get(a).is_none() && d.shelf.get(b).is_some());
    }

    #[test]
    fn music_source_label_behaves_like_switch_only_with_multiple_sources() {
        let mut d = Dashboard::default();
        d.audio.app = "Player".into();
        let at = |d: &Dashboard, x, y| d.target(d.panel(Page::Music), Page::Music, x, y);
        d.audio.sources = 1;
        assert!(at(&d, 180.0, 99.0).is_none());
        assert!(at(&d, 510.0, 85.0).is_none());
        d.audio.sources = 2;
        for (x, y) in [(180.0, 99.0), (510.0, 85.0)] {
            assert!(matches!(
                at(&d, x, y),
                Some(Action::Player(_, Control::Cycle))
            ));
        }
        assert!(at(&d, 180.0, 77.0).is_none());
        assert!(at(&d, 60.0, 99.0).is_none());
    }

    fn mixed(apps: &[(u64, f32)]) -> Mix {
        Mix {
            device: Some(crate::mixer::Device {
                key: 1,
                name: "Speakers".into(),
                level: 0.5,
                muted: false,
            }),
            apps: apps
                .iter()
                .map(|(key, level)| crate::mixer::App {
                    key: *key,
                    name: format!("App {key}"),
                    level: *level,
                    muted: true,
                    icon: None,
                })
                .collect(),
        }
    }

    #[test]
    fn the_sound_page_sets_what_is_under_the_pointer() {
        let mut d = Dashboard::default();
        assert!(
            d.target(d.panel(Page::Sound), Page::Sound, 100.0, 90.0)
                .is_none()
        );
        d.mix = Some(mixed(&[(7, 0.2), (8, 0.4)]));
        let at = |d: &Dashboard, x, y| match d.target(d.panel(Page::Sound), Page::Sound, x, y) {
            Some(Action::Mix(action)) => Some(action),
            _ => None,
        };
        let (pc, app) = (Channel::Device(1), Channel::App(8));
        let row = mix_row(1)[1] + 10.0;
        assert!(at(&d, 40.0, 80.0) == Some(MixAction::Mute(pc)));
        assert!(at(&d, 300.0, MIX_LINE) == Some(MixAction::Level(pc)));
        assert!(at(&d, 300.0, 60.0).is_none() && at(&d, 100.0, row).is_none());
        assert!(at(&d, 300.0, row) == Some(MixAction::Level(app)));
        assert!(at(&d, 495.0, row) == Some(MixAction::Mute(app)));
        assert!(at(&d, 300.0, mix_row(2)[1] + 10.0).is_none());
        // Both ends are reached, and moving the slider makes the app heard.
        d.mix_to(Page::Sound, app, APP_TRACK.end + 50.0);
        assert_eq!(d.loudness(app), Some((1.0, false)));
        d.mix_to(Page::Sound, app, APP_TRACK.start - 50.0);
        assert_eq!(d.loudness(app), Some((0.0, false)));
        // A reading that is a little late does not pull the slider back.
        d.mix = Some(mixed(&[(8, 0.4), (9, 0.1)]));
        assert_eq!(d.loudness(app), Some((0.0, true)));
        d.mix_drag = None;
        assert_eq!(d.loudness(app), Some((0.4, true)));
        d.mix_control(MixAction::Mute(app));
        assert_eq!(d.loudness(app), Some((0.4, false)));
        // The device went away while its slider was held.
        d.mix = Some(Mix::default());
        d.mix_to(Page::Sound, pc, 200.0);
        assert!(d.loudness(pc).is_none() && d.mix_drag.is_none());
    }

    #[test]
    fn the_wheel_turns_a_row_or_scrolls_over_the_names() {
        let mut d = Dashboard::default();
        let apps: Vec<_> = (10..17).map(|key| (key, 0.5)).collect();
        d.mix = Some(mixed(&apps));
        let row = mix_row(0)[1] + 10.0;
        d.mix_wheel(Page::Sound, 300.0, row, -1);
        let (level, muted) = d.loudness(Channel::App(10)).unwrap();
        assert!((level - 0.52).abs() < 1e-4 && !muted);
        d.mix_wheel(Page::Sound, 300.0, 60.0, 1);
        assert!((d.loudness(Channel::Device(1)).unwrap().0 - 0.48).abs() < 1e-4);
        d.mix_wheel(Page::Sound, 100.0, row, 9);
        assert_eq!(d.mix_offset, 2);
        assert!(d.mix_wheels(Page::Sound, 100.0, row) && !d.mix_wheels(Page::Music, 100.0, row));
        // A page that got shorter shows its rows again.
        d.mix = Some(mixed(&apps[..3]));
        d.mix_scroll(0);
        assert_eq!(d.mix_offset, 0);
        let NotchMode::Panel(height) = d.panel(Page::Sound) else {
            panic!("the page has a height of its own");
        };
        assert!(f32::from(height) - 50.0 >= mix_row(2)[3]);
    }

    #[test]
    fn one_screenshot_is_taken_at_a_time_and_only_a_saved_one_can_be_shown() {
        let (mut d, now) = (Dashboard::default(), Instant::now());
        let at = |d: &Dashboard, x, y| d.target(d.panel(Page::Capture), Page::Capture, x, y);
        assert!(at(&d, 100.0, 100.0) == Some(Action::Shot(What::Screen)));
        assert!(at(&d, 270.0, 100.0) == Some(Action::Shot(What::Area)));
        assert!(at(&d, 440.0, 100.0) == Some(Action::Shot(What::All)));
        assert!(at(&d, 460.0, 185.0).is_none());
        d.capture(What::Area);
        assert!(at(&d, 100.0, 100.0).is_none() && !d.quiet());
        d.captured(Shot::Cancelled, now);
        assert!(at(&d, 100.0, 100.0).is_some() && d.shot.is_none() && d.hud.is_none());
        d.captured(Shot::Failed("The disk is full".into()), now);
        assert!(at(&d, 460.0, 185.0).is_none() && d.hud.is_some());
        let saved = Saved {
            path: r"C:\a.png".into(),
            copied: true,
            art: None,
        };
        d.captured(Shot::Saved(saved), now);
        assert!(at(&d, 460.0, 185.0) == Some(Action::ShowShot));
        assert!(at(&d, 60.0, 185.0) == Some(Action::ShotFile));
        d.capture(What::All);
        assert!(at(&d, 60.0, 185.0).is_none());
    }

    #[test]
    fn the_battery_speaks_up_only_when_it_has_news() {
        let (mut d, now) = (Dashboard::default(), Instant::now());
        let at = |percent, plugged| Some(Battery { percent, plugged });
        assert!(d.charge(at(21, false), true, now) && d.hud.is_none());
        assert!(!d.charge(at(21, false), true, now) && d.hud.is_none());
        d.charge(at(20, false), true, now);
        assert!(d.hud_until() == Some(now + 4 * HUD));
        d.hud = None;
        d.charge(at(20, true), true, now);
        assert!(d.hud_until() == Some(now + 2 * HUD));
        d.hud = None;
        d.charge(at(20, false), false, now);
        d.charge(None, true, now);
        d.charge(at(5, false), true, now);
        assert!(d.hud.is_none());
        d.config.display.hud = false;
        d.charge(at(5, true), true, now);
        assert!(d.hud.is_none());
    }

    #[test]
    fn inline_volume_keeps_its_clicks_separate_from_transport() {
        let mut d = Dashboard::default();
        d.audio.app = "Player".into();
        d.audio.volume = Some(0.5);
        d.audio.shuffle = Some(false);
        d.audio.can_previous = true;
        d.audio.can_toggle = true;
        d.audio.can_next = true;
        d.audio.repeat = Some("Off".into());
        let at = |x, y| d.target(d.panel(Page::Music), Page::Music, x, y);
        let y = TRANSPORT_CENTER_Y;
        let player = |control| Some(Action::Player(d.audio.generation, control));
        assert!(at(32.0, y) == player(Control::Mute));
        for x in [48.0, VOLUME_TRACK.start, VOLUME_TRACK.end, 137.0] {
            assert!(at(x, y) == Some(Action::Volume), "slider at {x}");
            assert!(d.over_volume(Page::Music, x, y));
        }
        assert!(at(100.0, y - 24.0).is_none());
        assert!(!d.over_volume(Page::Music, 100.0, y - 24.0));
        for (x, control) in [
            (170.0, Control::Shuffle),
            (220.0, Control::Previous),
            (270.0, Control::Toggle),
            (320.0, Control::Next),
            (370.0, Control::Repeat),
        ] {
            assert!(at(x, y) == player(control), "transport at {x}");
            assert!(!d.over_volume(Page::Music, x, y));
        }
        assert!(at(510.0, y) == Some(Action::Lyrics));
    }

    #[test]
    fn volume_drag_clamps_and_tracks_the_last_pointer_value() {
        let mut d = Dashboard::default();
        d.audio.volume = Some(0.3);

        let now = Instant::now();
        d.set_volume_from_x(VOLUME_TRACK.start - 1.0);
        assert_eq!(d.volume_slider(now), Some((0.0, 1.0)));
        d.set_volume_from_x(VOLUME_TRACK.end + 12.0);
        assert_eq!(
            d.volume_slider(now + Duration::from_secs(1)),
            Some((1.0, 1.0))
        );
        d.volume_drag = None;
        assert_eq!(
            d.volume_slider(now + Duration::from_secs(1)),
            Some((0.3, 0.0))
        );
    }

    #[test]
    fn music_timeline_requires_seek_support_and_a_valid_duration() {
        let mut d = Dashboard::default();
        d.audio.app = "Player".into();
        let at = |d: &Dashboard| d.target(d.panel(Page::Music), Page::Music, 270.0, 147.0);
        d.audio.duration = Some(180.0);
        assert!(at(&d).is_none());
        d.audio.can_seek = true;
        for duration in [None, Some(0.0), Some(f64::INFINITY), Some(f64::NAN)] {
            d.audio.duration = duration;
            assert!(at(&d).is_none());
        }
        d.audio.duration = Some(180.0);
        assert!(matches!(at(&d), Some(Action::Player(_, Control::Seek))));
    }

    #[test]
    fn no_invisible_controls_when_pages_or_transport_are_disabled() {
        let mut d = Dashboard::default();
        d.config.control.enabled = false;
        d.config.shelf.enabled = true;
        d.config.weather.enabled = true;
        assert!(
            d.target(NotchMode::Panel(288), Page::Music, 270.0, 185.0)
                .is_none()
        );
        d.audio.can_toggle = true;
        assert!(matches!(
            d.target(NotchMode::Panel(288), Page::Music, 270.0, 185.0),
            Some(Action::Player(_, Control::Toggle))
        ));
        d.config.audio.enabled = false;
        assert!(d.page(Page::Music) == Page::Agents);
        d.config.agents.enabled = false;
        assert!(d.page(Page::Music) == Page::Timer);
        d.config.timer.enabled = false;
        assert!(d.page(Page::Music) == Page::Shelf);
        d.config.shelf.enabled = false;
        assert!(d.page(Page::Music) == Page::System);
        d.config.system.enabled = false;
        assert!(d.page(Page::Music) == Page::Weather);
        d.config.weather.enabled = false;
        assert!(matches!(
            d.target(NotchMode::Compact, Page::Agents, 20.0, 16.0),
            Some(Action::Settings)
        ));
    }

    #[test]
    fn lyric_default_offset_is_bounded_and_follows_playback() {
        let mut d = Dashboard::default();
        d.config.audio.online_lyrics = true;
        d.audio.app = "Player".into();
        d.audio.title = "Song A".into();
        d.audio.artist = "Band".into();
        d.audio.duration = Some(180.0);
        d.audio.can_seek = true;
        d.look_up();
        assert_eq!(d.lyric_offset_ms(), 0);
        d.words = Words::Found(
            Lyrics::parse(br#"{"syncedLyrics":"[00:00.20]first"}"#)
                .expect("synthetic synchronized lyrics are valid"),
        );
        d.config.audio.lyrics_offset_ms = 300;
        assert_eq!(d.lyric_offset_ms(), 300);
        d.follow(Instant::now(), true, false);
        assert_eq!(d.line, None, "positive correction delays the first line");

        d.audio.title = "Song B".into();
        d.look_up();
        d.config.audio.lyrics_offset_ms = -200;
        assert_eq!(d.lyric_offset_ms(), -200);
        d.words = Words::Found(
            Lyrics::parse(br#"{"syncedLyrics":"[00:00.20]second"}"#)
                .expect("synthetic synchronized lyrics are valid"),
        );
        d.follow(Instant::now(), true, false);
        assert_eq!(d.line, Some(0), "negative correction advances the line");

        d.config.audio.lyrics_offset_ms = 5_000;
        assert_eq!(
            d.lyric_offset_ms(),
            5_000,
            "the effective correction is capped at five seconds"
        );

        let panel = d.panel(Page::Music);
        d.line = Some(1);
        d.words = Words::Found(
            Lyrics::parse(
                br#"{"syncedLyrics":"[00:00.00]one\n[00:01.00]two\n[00:02.00]three\n[00:03.00]four"}"#,
            )
                .expect("synthetic synchronized lyrics are valid"),
        );

        assert!(
            d.target(panel, Page::Music, 270.0, LYRICS_TOP + 1.5 * LYRIC_ROW)
                == Some(Action::Line(d.audio.generation, 1)),
            "clicking the highlighted line seeks that same line"
        );
        assert!(
            d.target(panel, Page::Music, 270.0, LYRICS_TOP + 2.5 * LYRIC_ROW)
                == Some(Action::Line(d.audio.generation, 2)),
            "the next visible line remains clickable"
        );
        assert!(
            d.target(
                panel,
                Page::Music,
                270.0,
                LYRICS_TOP + 3.0 * LYRIC_ROW + 1.0
            )
            .is_none(),
            "rows below the three-line view are not clickable"
        );
    }

    #[test]
    fn timer_resumed_from_sleep_does_not_auto_start_next_phase() {
        let mut d = Dashboard::default();
        d.timer.apply(zenlid_core::pomodoro::Plan {
            auto_next: true,
            ..Default::default()
        });
        d.timer.toggle(unix_now() - 25 * 60_000 - 100);
        d.suspend_timer();

        d.update(Instant::now(), NotchMode::Panel(262), false, false);
        assert!(d.timer.running(), "a suspended timer waits for resume");
        assert!(
            d.alarm_deadline().is_none(),
            "suspend removes stale timer wakes"
        );

        d.resume_from_sleep();
        d.update(Instant::now(), NotchMode::Panel(262), false, false);
        assert!(
            !d.timer.running(),
            "resuming past the focus deadline leaves the break stopped"
        );
    }

    #[test]
    fn music_preview_stays_visible_over_fullscreen() {
        let d = Dashboard::music_preview();
        assert!(!d.config.general.hide_in_fullscreen);
        assert!(d.runtime.is_none());
        assert_eq!(d.audio.app, "Zenlid preview");
    }

    #[test]
    fn visible_lyric_rows_match_clicks_and_the_current_sweep() {
        let mut d = Dashboard::default();
        d.config.audio.online_lyrics = true;
        d.audio.app = "Player".into();
        d.audio.title = "Song A".into();
        d.audio.artist = "Band".into();
        d.audio.duration = Some(180.0);
        d.audio.can_seek = true;
        d.look_up();
        d.words = Words::Found(
            Lyrics::parse(
                br#"{"syncedLyrics":"[00:00]one\n[00:01]two\n[00:02]x\n[00:03]\u00e9lan ici\n[00:04]five\n[00:05]six\n[00:06]seven"}"#,
            )
            .expect("synthetic synchronized lyrics are valid"),
        );
        let now = Instant::now();
        d.config.audio.lyrics_offset_ms = 100;
        d.follow(now, true, false);
        assert!(d.line.is_none() && d.sweep(0..3, now).is_none());

        let at = |d: &Dashboard, row: usize| {
            d.target(
                d.panel(Page::Music),
                Page::Music,
                270.0,
                d.top() + LYRICS_TOP + (row as f32 + 0.5) * d.lyric_row_height(),
            )
        };
        for row in 0..3 {
            assert_eq!(d.synced_index(row, 7), Some(row));
            assert!(at(&d, row) == Some(Action::Line(0, row)));
        }

        d.config.audio.lyrics_offset_ms = -3_100;
        d.follow(now, true, false);
        assert_eq!(d.line, Some(3));
        for (expanded, expected_start, height) in [(false, 2, 366), (true, 0, 380)] {
            d.config.audio.lyrics_expanded = expanded;
            assert_eq!(d.panel(Page::Music), NotchMode::Panel(height));
            for row in 0..d.lyric_rows() {
                let index = expected_start + row;
                assert_eq!(d.synced_index(row, 7), Some(index));
                assert!(at(&d, row) == Some(Action::Line(0, index)));
            }
            let Words::Found(Lyrics::Synced(lines)) = &d.words else {
                unreachable!("the fixture contains times");
            };
            let center = d.synced_index(d.lyric_rows() / 2, lines.len()).unwrap();
            let shown = &lines[center].text;
            assert_eq!(
                d.sweep(0..shown.len(), now).map(|(text, ..)| text),
                Some(shown.as_str()),
                "the mapped center row must supply the active line's byte range"
            );
            assert!(!matches!(at(&d, d.lyric_rows()), Some(Action::Line(..))));
        }

        d.notice = Some(Notice::Timer(zenlid_core::timer::Alarm::Countdown(60)));
        let panel = d.panel(Page::Music);
        assert_eq!(panel, NotchMode::Panel(zenlid_core::MAX_PANEL_HEIGHT));
        assert!(
            d.top() + LYRICS_TOP + d.lyric_rows() as f32 * d.lyric_row_height()
                <= crate::render::panel_footer_top(panel),
            "the seventh row stays above the footer even with a banner"
        );
        assert!(at(&d, 6) == Some(Action::Line(0, 6)));

        d.audio.title = "Song B".into();
        d.look_up();
        assert!(d.config.audio.lyrics_expanded);
        assert!(d.line.is_none());
        d.words = Words::Found(Lyrics::Plain(vec!["sample".into(); 9]));
        assert!(d.over_words(
            Page::Music,
            d.top() + LYRICS_TOP + 6.5 * d.lyric_row_height()
        ));
        d.words_scroll(20, now);
        assert_eq!(
            d.words_offset, 2,
            "the plain viewport also shows seven lines"
        );

        d.words = Words::Found(
            Lyrics::parse(
                br#"{"syncedLyrics":"[00:00]one\n[00:01]two\n[00:02]three\n[00:03]four\n[00:04]five\n[00:05]six\n[00:06]seven\n[00:07]eight\n[00:08]nine"}"#,
            )
            .expect("synthetic synchronized lyrics are valid"),
        );
        d.line = Some(5);
        d.synced_scroll = None;
        assert_eq!(d.synced_index(0, 9), Some(2));
        d.words_scroll(-20, now);
        assert_eq!(d.synced_index(0, 9), Some(0));
        d.words_scroll(1, now + Duration::from_secs(4));
        d.update(now + Duration::from_secs(5), panel, true, true);
        assert_eq!(d.synced_index(0, 9), Some(1));
        d.line = Some(6);
        assert_eq!(d.deadline(true), Some(now + Duration::from_secs(9)));
        d.update(now + Duration::from_secs(9), panel, true, true);
        assert_eq!(d.synced_index(0, 9), Some(3));
        assert!(d.over_words(
            Page::Music,
            d.top() + LYRICS_TOP + 0.5 * d.lyric_row_height()
        ));
    }

    #[test]
    fn music_hover_reserves_rows_only_when_lyrics_are_available() {
        let mut d = Dashboard::default();
        d.config.audio.online_lyrics = true;
        d.config.audio.lyrics_expanded = true;
        d.audio.app = "Player".into();
        d.look_up();
        assert!(d.unknown && d.patience.is_none());
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));

        d.audio.title = "Song".into();
        d.audio.artist = "Band".into();
        d.audio.duration = Some(180.0);
        d.look_up();
        assert!(!d.unknown && d.track.is_some());
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));
        d.words = Words::Offline;
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));
        d.words = Words::Found(Lyrics::Plain(vec!["sample".into()]));
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(380));
    }

    #[test]
    fn lyrics_belong_to_the_current_song() {
        let mut d = Dashboard::default();
        d.audio.app = "Player".into();
        d.audio.title = "Song".into();
        d.audio.artist = "Band".into();
        d.audio.duration = Some(180.0);
        d.audio.can_seek = true;
        d.look_up();
        assert!(
            d.track.is_none(),
            "names stay on this PC until lyrics are on"
        );
        d.config.audio.online_lyrics = true;
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));
        d.look_up();
        assert!(d.track.is_some());

        let answer = br#"{"syncedLyrics":"[00:00.00]one\n[00:05.00]two\n[00:09.00]three"}"#;
        d.words = Words::Found(Lyrics::parse(answer).unwrap());
        let now = Instant::now();
        d.follow(now, true, false);
        assert_eq!(d.line, Some(0));
        let panel = d.panel(Page::Music);
        let at = |d: &Dashboard, row: f32| {
            d.target(panel, Page::Music, 270.0, LYRICS_TOP + LYRIC_ROW * row)
        };
        assert!(d.target(panel, Page::Music, 510.0, 193.0) == Some(Action::Lyrics));
        // Nothing comes before the first line, and the sung line is in the middle.
        assert!(at(&d, 0.5).is_none());
        assert!(at(&d, 1.5) == Some(Action::Line(0, 0)) && at(&d, 2.5) == Some(Action::Line(0, 1)));
        d.audio.can_seek = false;
        assert!(at(&d, 1.5).is_none());

        // The closed notch only shows words on request, while they are sung.
        d.follow(now, false, true);
        assert!(d.sung.is_none());
        d.config.audio.lyrics_closed = true;
        d.follow(now, false, true);
        assert!(d.sung.is_none());
        d.audio.playing = true;
        d.follow(now, false, true);
        assert_eq!(d.sung, Some(0..3));
        // Words that nobody sees ask for no frames.
        d.config.display.show_music = false;
        d.follow(now, false, true);
        assert!(d.sung.is_none() && d.line_tick.is_none());
        d.config.display.show_music = true;
        d.paused = Some(now + PATIENCE);
        d.follow(now, false, true);
        assert!(d.sung.is_none() && d.line_tick.is_none());
        d.paused = None;
        // Saving power lights up the whole line at once.
        d.fx.enabled = true;
        d.saving = true;
        d.follow(now, false, true);
        assert!(d.sweep(0..3, now) == Some(("one", 3, 3, 1.0)));
        (d.fx.enabled, d.saving) = (false, false);

        // A temporary timeline loss neither blanks the panel nor pretends to play or seek.
        d.audio.can_seek = true;
        d.audio.duration = None;
        d.look_up();
        d.follow(now, true, false);
        assert!(matches!(d.words, Words::Found(_)));
        assert_eq!(d.line, Some(0));
        assert_eq!(d.synced_index(1, 3), Some(0));
        assert!(d.sung.is_none() && d.line_tick.is_none());
        assert!(d.sweep(0..3, now).is_none());
        assert!(at(&d, 1.5).is_none());

        d.audio.duration = Some(180.0);
        d.look_up();
        d.follow(now, true, false);
        assert!(d.sweep(0..3, now).is_some());
        assert!(at(&d, 1.5) == Some(Action::Line(0, 0)));

        d.audio.duration = None;
        d.audio.artist = "Different band".into();
        d.look_up();
        assert!(d.track.is_none() && matches!(d.words, Words::Searching));
        assert!(d.line.is_none(), "the same title is not a recording match");
        // A stream never gets a length, so the wait for it ends.
        assert!(d.deadline(true).is_some() && !d.unknown);
        let later = Instant::now() + PATIENCE;
        d.update(later, panel, true, true);
        assert!(d.unknown);
        d.audio.duration = Some(60.0);
        d.look_up();
        assert!(d.track.is_some() && !d.unknown);

        d.words = Words::Found(Lyrics::Missing);
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));
        d.toggle_lyrics();
        assert_eq!(d.panel(Page::Music), NotchMode::Panel(288));
        d.toggle_lyrics();

        d.words = Words::Found(Lyrics::Plain(vec![String::new(); 5]));
        d.words_scroll(9, now);
        assert_eq!(d.words_offset, 2);
        d.words_scroll(-9, now);
        assert_eq!(d.words_offset, 0);
    }
}
