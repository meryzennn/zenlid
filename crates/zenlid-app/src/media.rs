//! A single MTA owns the session catalog, transport controls and render-session meters.
pub(crate) mod audio;
mod images;
mod player;
mod slider;
mod sources;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
};
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
use windows::core::{Result, RuntimeType};
use zenlid_core::lyrics::Track;

pub use images::{executable, thumbnail};
use player::Timeline;
use sources::{Catalog, Selection, Sources};

#[derive(Clone, Copy, Debug)]
pub enum MediaCommand {
    Next,
    Previous,
    Toggle,
    Shuffle,
    Repeat,
    Seek(f64),
    Mute,
    /// A step up or down, from the wheel.
    Volume(f32),
    /// The exact volume, from the slider.
    Level(f32),
    Cycle,
    Resume,
    Visible(bool),
    ArtworkSize(u32),
}

#[derive(PartialEq, Eq, Hash)]
pub struct Artwork {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Default, Clone, PartialEq)]
pub struct MediaSnapshot {
    pub generation: u64,
    pub available: bool,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub sources: usize,
    pub artwork: Option<Arc<Artwork>>,
    pub duration: Option<f64>,
    pub volume: Option<f32>,
    pub muted: bool,
    pub shuffle: Option<bool>,
    pub repeat: Option<String>,
    pub can_previous: bool,
    pub can_next: bool,
    pub can_toggle: bool,
    pub can_seek: bool,
    toggle: bool,
    timeline: Option<Timeline>,
    obsolete: Option<Timeline>,
}

impl MediaSnapshot {
    pub fn seek_duration(&self) -> Option<f64> {
        self.duration
            .filter(|end| self.can_seek && end.is_finite() && *end > 0.0)
    }

    pub fn position(&self, now: Instant) -> f64 {
        self.timeline.map_or(0.0, |t| t.position(now))
    }

    /// When playback reaches that many seconds, unless it is paused.
    pub fn reaches(&self, seconds: f64, now: Instant) -> Option<Instant> {
        self.timeline?.reaches(seconds, now)
    }

    pub fn track(&self) -> Option<Track> {
        Track::new(&self.title, &self.artist, &self.album, self.duration?)
    }
}

// Tickets never restart at a configuration boundary, including when the worker is replaced.
fn ticket() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Pending {
    cancel: Option<Box<dyn FnOnce() -> Result<()>>>,
    started: Instant,
}

impl Pending {
    fn new(cancel: impl FnOnce() -> Result<()> + 'static) -> Self {
        Self {
            cancel: Some(Box::new(cancel)),
            started: Instant::now(),
        }
    }

    fn expired(&self) -> bool {
        self.started.elapsed() >= Duration::from_secs(5)
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            let _ = cancel();
        }
    }
}

#[derive(Clone, Copy)]
enum Change {
    Sources,
    Metadata(u64),
    Timeline(u64),
}

enum Event {
    Stop,
    Command,
    Changed(Change, Arc<AtomicBool>),
    Manager(u64, Option<Manager>),
    Metadata(u64, Option<Properties>),
    Opened(u64, Option<images::Opened>),
    Image(u64, Option<Vec<u8>>),
    Controlled(u64, Option<Timeline>),
}

fn handler<T: RuntimeType + 'static, A: RuntimeType + 'static>(
    tx: &Sender<Event>,
    change: Change,
) -> TypedEventHandler<T, A> {
    let tx = tx.clone();
    let queued = Arc::new(AtomicBool::new(false));
    TypedEventHandler::new(move |_, _| {
        // Hosts can publish timelines faster than the worker can consume them.
        if !queued.swap(true, Ordering::AcqRel) {
            let _ = tx.send(Event::Changed(change, Arc::clone(&queued)));
        }
        Ok(())
    })
}

type Command = (Option<u64>, MediaCommand);

pub struct Media {
    commands: SyncSender<Command>,
    events: Sender<Event>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Media {
    pub fn start(
        ignored_apps: Vec<String>,
        show_artwork: bool,
        publish: impl Fn(MediaSnapshot) + Send + Sync + 'static,
    ) -> std::io::Result<Self> {
        let (events, rx) = mpsc::channel();
        let (commands, input) = mpsc::sync_channel(32);
        let tx = events.clone();
        let worker = thread::Builder::new()
            .name("zenlid-media".into())
            .spawn(move || {
                // SAFETY: This is a fresh thread. All worker-owned COM references are dropped
                // before its single matching RoUninitialize, including the event receiver.
                if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
                    publish(MediaSnapshot::default());
                    return;
                }
                Worker::new(tx, ignored_apps, show_artwork).run(rx, input, publish);
                // SAFETY: RoInitialize succeeded on this very thread.
                unsafe { RoUninitialize() };
            })?;
        Ok(Self {
            commands,
            events,
            thread: Some(worker),
        })
    }

    pub fn send(&self, command: MediaCommand) {
        self.enqueue((None, command));
    }
    pub fn send_for(&self, generation: u64, command: MediaCommand) {
        self.enqueue((Some(generation), command));
    }
    fn enqueue(&self, command: Command) {
        if self.commands.try_send(command).is_ok() {
            let _ = self.events.send(Event::Command);
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Stop);
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}

type Job = (u64, Pending);

struct Worker {
    tx: Sender<Event>,
    ignored: Vec<String>,
    visible: bool,
    show_artwork: bool,
    edge: u32,
    catalog: Option<Catalog>,
    access: Option<Job>,
    /// A change arrived while an answer was on its way.
    again: bool,
    /// Take the position as it is, such as after sleep.
    resync: bool,
    probe_at: Instant,
    scan_at: Instant,
    /// A command was sent, so look more often until its effect is visible.
    hurry: Instant,
    sources: Sources,
    selected: u64,
    selection: Option<Selection>,
    binding: Option<u64>,
    /// The player's own volume slider, if its window has one.
    slider: Option<slider::Slider>,
    /// A level that the slider was asked for and has not shown yet.
    wish: Option<Wish>,
    /// The level in Windows from before it stood in for the slider.
    lent: Option<f32>,
    seek_slider: Instant,
    slider_tries: u32,
    /// Its minimized window was opened once to look for the slider.
    opened: bool,
    metadata: Option<Job>,
    /// The request follows a reported change, so its answer counts even if it looks the same.
    reread: bool,
    /// The cover of this song was requested.
    covered: bool,
    control: Option<Job>,
    track: i32,
    track_duration: Option<f64>,
    icon: Option<Arc<Artwork>>,
    logo: Option<images::Request>,
    cover: Option<images::Request>,
    fingerprint: Option<u64>,
    previous: Option<u64>,
    retry: Option<Instant>,
    state: MediaSnapshot,
}

/// How long a player may take to move its slider.
const SLIDER_PATIENCE: Duration = Duration::from_millis(700);
/// How long the level has to rest before the window of a minimized player is opened for it.
const SLIDER_REST: Duration = Duration::from_millis(180);

struct Wish {
    level: f32,
    /// What the slider showed when it was asked.
    before: f32,
    since: Instant,
    /// A minimized player was asked once.
    tried: bool,
}

impl Wish {
    /// Some players round to their own steps, so any movement counts as an answer.
    fn granted(&self, shown: f32) -> bool {
        (shown - self.level).abs() < 0.03 || (shown - self.before).abs() > 0.005
    }

    /// The part of the volume in Windows that makes a player with this level sound as wanted.
    /// Windows cannot make it louder than the player itself.
    fn share(&self, shown: f32) -> f32 {
        if shown > 0.0 {
            (self.level / shown).min(1.0)
        } else {
            1.0
        }
    }
}

#[cfg(test)]
#[test]
fn windows_stands_in_for_a_slider_that_does_not_move() {
    let wish = |level| Wish {
        level,
        before: 0.6,
        since: Instant::now(),
        tried: false,
    };
    assert!(!wish(0.3).granted(0.6) && wish(0.3).granted(0.3));
    // A player with steps of a tenth.
    assert!(wish(0.35).granted(0.4));
    assert_eq!(wish(0.3).share(0.6), 0.5);
    assert_eq!([wish(0.9).share(0.6), wish(0.3).share(0.0)], [1.0, 1.0]);
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.repay();
    }
}

impl Worker {
    fn new(tx: Sender<Event>, ignored: Vec<String>, show_artwork: bool) -> Self {
        Self {
            tx,
            ignored,
            visible: true,
            show_artwork,
            edge: 72,
            catalog: None,
            access: None,
            again: false,
            resync: false,
            probe_at: Instant::now(),
            scan_at: Instant::now(),
            hurry: Instant::now(),
            sources: Sources::default(),
            selected: 0,
            selection: None,
            binding: None,
            slider: None,
            wish: None,
            lent: None,
            seek_slider: Instant::now(),
            slider_tries: 0,
            opened: false,
            metadata: None,
            reread: false,
            covered: false,
            control: None,
            track: 0,
            track_duration: None,
            icon: None,
            logo: None,
            cover: None,
            fingerprint: None,
            previous: None,
            retry: None,
            state: MediaSnapshot::default(),
        }
    }

    fn run(
        mut self,
        rx: Receiver<Event>,
        commands: Receiver<Command>,
        publish: impl Fn(MediaSnapshot),
    ) {
        let mut last: Option<MediaSnapshot> = None;
        loop {
            let now = Instant::now();
            if self.visible && now >= self.scan_at {
                self.scan();
                self.scan_at = Instant::now() + self.scan_pause();
            }
            if self.visible && self.access.is_none() && now >= self.probe_at {
                self.probe();
            }
            if self.retry.is_some_and(|at| at <= now) {
                self.retry = None;
                self.previous = None;
                self.request_metadata();
            }
            if self.rested().is_some_and(|at| at <= now) {
                self.settle();
                self.levels();
            }
            if self.visible && last.as_ref() != Some(&self.state) {
                last = Some(self.state.clone());
                publish(self.state.clone());
            }
            let mut deadline = if self.visible {
                self.next_look()
            } else {
                now + Duration::from_secs(3600)
            };
            for at in self.retry.into_iter().chain(self.rested()) {
                deadline = deadline.min(at);
            }
            let event = match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(event) => event,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            match event {
                Event::Stop => break,
                Event::Command => {
                    if let Ok((generation, cmd)) = commands.try_recv()
                        && generation.is_none_or(|g| g == self.state.generation)
                    {
                        self.command(cmd);
                    }
                }
                Event::Changed(change, queued) => {
                    queued.store(false, Ordering::Release);
                    self.changed(change);
                }
                Event::Manager(id, manager) if self.access.as_ref().is_some_and(|j| j.0 == id) => {
                    self.access = None;
                    if let Some(manager) = manager {
                        self.refresh(manager);
                    } else {
                        self.probe_at = Instant::now() + Duration::from_secs(30);
                    }
                    if std::mem::take(&mut self.again) {
                        self.probe();
                    }
                }
                Event::Metadata(id, properties)
                    if self.metadata.as_ref().is_some_and(|j| j.0 == id) =>
                {
                    self.metadata = None;
                    if std::mem::take(&mut self.reread)
                        || properties.as_ref().is_some_and(|p| self.outdated(p))
                    {
                        self.properties(properties);
                    }
                }
                Event::Controlled(id, seek) if self.control.as_ref().is_some_and(|j| j.0 == id) => {
                    self.control = None;
                    if let Some(t) = seek {
                        player::apply_seek(&mut self.state, t);
                    }
                    self.probe();
                }
                Event::Opened(id, stream) => {
                    let tx = self.tx.clone();
                    if let Some(job) = self.image_job(id) {
                        *job = stream.and_then(|s| images::Request::read(id, s, tx));
                    }
                }
                Event::Image(id, bytes) => self.image(id, bytes),
                _ => {} // Completion of a canceled or superseded request.
            }
        }
    }

    /// When to look again without an event. An answer that is on its way is one, and `scan`
    /// gives up on an answer that never comes.
    fn next_look(&self) -> Instant {
        if self.access.is_some() {
            self.scan_at
        } else {
            self.scan_at.min(self.probe_at)
        }
    }

    /// Players report themselves. Without one, only a program that Windows does not know as a
    /// player can start to sound, and that can wait.
    fn scan_pause(&self) -> Duration {
        let quiet =
            self.sources.players.is_empty() && !self.sources.streams.iter().any(|s| s.active);
        Duration::from_secs(if quiet { 5 } else { 1 })
    }

    fn scan(&mut self) {
        if self.access.as_ref().is_some_and(|j| j.1.expired()) {
            self.access = None;
        }
        if self.control.as_ref().is_some_and(|j| j.1.expired()) {
            self.control = None;
        }
        if self.cover.as_ref().is_some_and(images::Request::expired) {
            self.cover = None;
        }
        if self.logo.as_ref().is_some_and(images::Request::expired) {
            self.logo = None;
        }
        self.sources.scan_audio(&self.ignored);
        self.follow_slider();
        self.choose();
        if self.metadata.as_ref().is_some_and(|j| j.1.expired()) {
            self.metadata = None;
            if std::mem::take(&mut self.reread) {
                self.properties(None);
            }
        }
    }

    /// Asks Windows for the current sessions. Those from an earlier answer, and their events,
    /// can be ten seconds late for some players.
    fn probe(&mut self) {
        if self.access.is_some() {
            self.again = true;
            return;
        }
        let now = Instant::now();
        let pause = if now < self.hurry {
            120
        } else if self.sources.players.is_empty() {
            5000 // A new player is also reported by an event.
        } else {
            1000
        };
        self.probe_at = now + Duration::from_millis(pause);
        self.access = Manager::RequestAsync().ok().and_then(|op| {
            let id = ticket();
            let tx = self.tx.clone();
            op.when(move |m| {
                let _ = tx.send(Event::Manager(id, m.ok()));
            })
            .ok()?;
            Some((id, Pending::new(move || op.Cancel())))
        });
    }

    fn changed(&mut self, change: Change) {
        // Becoming visible starts with a new look at everything.
        if !self.visible {
            return;
        }
        match change {
            Change::Sources => self.probe(),
            Change::Timeline(key) if self.selected == key => self.probe(),
            Change::Metadata(key) if self.selected == key => {
                self.retry = None;
                self.request_metadata();
            }
            _ => {}
        }
    }

    fn refresh(&mut self, manager: Manager) {
        if self
            .sources
            .refresh(&manager, &self.ignored, &self.tx)
            .is_err()
        {
            self.catalog = None;
            self.sources.players.clear();
        } else if self.catalog.is_none() {
            self.catalog = Some(Catalog::new(manager, &self.tx));
        }
        // The volume of a new player comes with the next scan.
        self.scan_at = self.scan_at.min(Instant::now() + self.scan_pause());
        self.choose();
        let resync = std::mem::take(&mut self.resync);
        self.playback(resync);
        if self.metadata.is_none() && (self.state.playing || Instant::now() < self.hurry) {
            self.read_metadata();
        }
    }

    fn choose(&mut self) {
        let key = self.sources.choose(self.selected).unwrap_or_default();
        let binding = self.sources.stream(key).map(|s| s.key);
        if key != self.selected {
            self.repay();
            self.wish = None;
            self.selection = None;
            self.control = None;
            self.metadata = None;
            self.retry = None;
            self.cover = None;
            self.previous = None;
            self.fingerprint = None;
            self.track = 0;
            self.track_duration = None;
            self.selected = key;
            self.slider = None;
            self.seek_slider = Instant::now();
            self.slider_tries = 0;
            self.opened = false;
            self.state = MediaSnapshot {
                generation: ticket(),
                ..Default::default()
            };
            self.selection = self
                .sources
                .player(key)
                .map(|p| Selection::new(p, &self.tx));
            self.icon();
            self.playback(true);
            self.request_metadata();
        } else if binding != self.binding {
            // The title can stay the same while the render session moves to a new device.
            self.state.generation = ticket();
            if binding.is_some() && self.icon.is_none() && self.logo.is_none() {
                self.icon();
            }
        }
        self.state.available = self.catalog.is_some() || key != 0;
        self.state.sources = self.sources.count();
        self.levels();
    }

    /// Reads the player's own slider, which can also be moved in the player.
    fn follow_slider(&mut self) {
        if !self.state.playing && self.wish.is_none() {
            return;
        }
        if self.slider.as_mut().is_some_and(|slider| !slider.read()) {
            self.slider = None;
        }
        self.settle();
        let now = Instant::now();
        if self.slider.is_some() || now < self.seek_slider {
            return;
        }
        // Some players only build this information once somebody has asked for it.
        self.slider_tries += 1;
        let pause = if self.slider_tries < 4 { 2 } else { 30 };
        self.seek_slider = now + Duration::from_secs(pause);
        let Some(stream) = self.sources.volume_targets(self.selected).next() else {
            return;
        };
        if audio::is_browser(stream.name()) {
            return;
        }
        let (path, app) = (stream.path.clone(), stream.app_id.clone());
        let windows = slider::windows(|other, id| {
            other == path || (!app.is_empty() && app.eq_ignore_ascii_case(id))
        });
        self.slider = slider::Slider::find(&windows);
        if self.slider.is_none() && !self.opened {
            // A player that was minimized early may not have a slider until it draws once.
            self.opened = true;
            let mut windows = windows.into_iter();
            self.slider = windows.find_map(|window| slider::reach_minimized(window, None));
        }
    }

    /// When a new level for a minimized player has rested long enough to hand it over.
    fn rested(&self) -> Option<Instant> {
        let wish = self.wish.as_ref().filter(|wish| !wish.tried)?;
        let waits = self.slider.as_ref().is_some_and(|s| !s.reachable());
        waits.then(|| wish.since + SLIDER_REST)
    }

    /// Lets Windows change the volume while the player ignores its own slider, as many do while
    /// they are minimized. Once the slider follows again, Windows gets its level back.
    fn settle(&mut self) {
        let (Some(wish), Some(slider)) = (&mut self.wish, &self.slider) else {
            return;
        };
        if slider.reachable() {
            if wish.granted(slider.level) {
                self.wish = None;
                return self.repay();
            }
            if wish.since.elapsed() < SLIDER_PATIENCE {
                return;
            }
            slider.ask(wish.level);
        } else if !wish.tried && wish.since.elapsed() >= SLIDER_REST {
            wish.tried = true;
            if let Some(moved) = slider.set_minimized(wish.level) {
                (self.slider, self.wish) = (Some(moved), None);
                return self.repay();
            }
            // It must not get louder all of a sudden once the player listens again.
            wish.level = wish.level.min(slider.level);
        }
        let share = wish.share(slider.level);
        for stream in self.sources.volume_targets(self.selected) {
            if let Some((level, muted)) = stream.levels() {
                let whole = *self.lent.get_or_insert(level);
                stream.set_levels(Some(whole * share), muted);
            }
        }
    }

    fn repay(&mut self) {
        let Some(level) = self.lent.take() else {
            return;
        };
        for stream in self.sources.volume_targets(self.selected) {
            if let Some((_, muted)) = stream.levels() {
                stream.set_levels(Some(level), muted);
            }
        }
    }

    fn levels(&mut self) {
        let stream = self.sources.stream(self.selected);
        self.binding = stream.map(|s| s.key);
        // What is heard comes first when an app has several streams.
        let levels = self
            .sources
            .volume_targets(self.selected)
            .filter_map(|stream| Some((stream.active, stream.levels()?)))
            .max_by_key(|(active, _)| *active)
            .map(|(_, levels)| levels);
        // A wish counts at once, or the slider in the notch would jump back.
        let wish = self.wish.as_ref().map(|wish| wish.level);
        let own = wish.or(self.slider.as_ref().map(|slider| slider.level));
        self.state.volume = own.or(levels.map(|v| v.0));
        self.state.muted = levels.is_some_and(|v| v.1);
        if self.selection.is_none() {
            self.state.playing = stream.is_some_and(|s| s.active);
        }
    }

    fn playback(&mut self, reset: bool) {
        if let Some(p) = self.sources.player(self.selected)
            && player::update(&p.session, &mut self.state, reset).is_err()
        {
            self.state.playing = false;
            self.state.toggle = false;
            self.state.can_seek = false;
            self.state.can_toggle = false;
            self.state.can_next = false;
            self.state.can_previous = false;
            self.state.repeat = None;
            self.state.shuffle = None;
            self.state.duration = None;
            self.state.timeline = None;
        }
    }

    fn command(&mut self, cmd: MediaCommand) {
        match cmd {
            MediaCommand::Visible(false) => self.visible = false,
            MediaCommand::Visible(true) | MediaCommand::Resume => {
                if matches!(cmd, MediaCommand::Visible(true)) {
                    if self.visible {
                        return;
                    }
                    self.visible = true;
                }
                self.sources.scan_audio(&self.ignored);
                self.resync = true;
                self.probe();
                if self.metadata.is_none() {
                    self.request_metadata();
                }
            }
            MediaCommand::ArtworkSize(edge) => {
                let edge = edge.clamp(1, 1024);
                if self.edge != edge {
                    self.edge = edge;
                    self.icon();
                    if self.show_artwork && self.metadata.is_none() {
                        self.request_metadata();
                    }
                }
            }
            MediaCommand::Cycle => {
                self.sources.cycle(self.selected);
                self.choose();
            }
            MediaCommand::Mute | MediaCommand::Volume(_) | MediaCommand::Level(_) => {
                let Some(level) = self.state.volume else {
                    return;
                };
                let (level, muted) = match cmd {
                    MediaCommand::Volume(step) => (level + step, self.state.muted),
                    MediaCommand::Level(level) => (level, self.state.muted),
                    _ => (level, !self.state.muted),
                };
                if level.is_finite() {
                    // The volume in Windows comes on top, so only one of them may move.
                    let asked = match &self.slider {
                        _ if matches!(cmd, MediaCommand::Mute) => true,
                        Some(slider) => !slider.reachable() || slider.ask(level),
                        None => false,
                    };
                    if matches!(cmd, MediaCommand::Mute) || !asked {
                        for stream in self.sources.volume_targets(self.selected) {
                            stream.set_levels((!asked).then_some(level), muted);
                        }
                    }
                    if !asked {
                        (self.slider, self.wish, self.lent) = (None, None, None);
                    } else if !matches!(cmd, MediaCommand::Mute)
                        && let Some(slider) = &self.slider
                    {
                        self.wish = Some(Wish {
                            level: level.clamp(0.0, 1.0),
                            before: slider.level,
                            since: Instant::now(),
                            tried: false,
                        });
                        self.settle();
                    }
                    self.levels();
                }
            }
            _ => {
                if let Some(p) = self.sources.player(self.selected) {
                    let id = ticket();
                    if let Some(op) =
                        player::control(&p.session, &self.state, cmd, self.tx.clone(), id)
                    {
                        self.control = Some((id, op));
                        self.hurry = Instant::now() + Duration::from_millis(1500);
                        self.probe_at = Instant::now();
                    }
                }
            }
        }
    }

    fn request_metadata(&mut self) {
        if self.sources.player(self.selected).is_none() {
            return;
        }
        self.cover = None;
        self.reread = true;
        self.read_metadata();
        if self.metadata.is_none() {
            self.reread = false;
            self.properties(None);
        }
    }

    fn read_metadata(&mut self) {
        let Some(p) = self.sources.player(self.selected) else {
            return;
        };
        self.metadata = p.session.TryGetMediaPropertiesAsync().ok().and_then(|op| {
            let tx = self.tx.clone();
            let id = ticket();
            op.when(move |props| {
                let _ = tx.send(Event::Metadata(id, props.ok()));
            })
            .ok()?;
            Some((id, Pending::new(move || op.Cancel())))
        });
    }

    /// Whether an unprompted answer tells anything new.
    fn outdated(&self, p: &Properties) -> bool {
        self.state.title != text(p.Title())
            || self.state.artist != text(p.Artist())
            || self.state.album != text(p.AlbumTitle())
            || (self.show_artwork && !self.covered && p.Thumbnail().is_ok())
    }

    fn properties(&mut self, props: Option<Properties>) {
        let mut title = String::new();
        let mut artist = String::new();
        let mut album = String::new();
        let mut track = 0;
        if let Some(p) = &props {
            title = text(p.Title());
            artist = text(p.Artist());
            album = text(p.AlbumTitle());
            track = p.TrackNumber().unwrap_or_default();
        }
        if let Some(p) = self
            .sources
            .players
            .iter_mut()
            .find(|p| p.key == self.selected)
        {
            p.untitled = title.is_empty();
        }
        let duration_changed = self
            .track_duration
            .zip(self.state.duration)
            .is_some_and(|(a, b)| (a - b).abs() > 2.0);
        if self.state.title != title
            || self.state.artist != artist
            || self.state.album != album
            || self.track != track
            || duration_changed
        {
            self.state.generation = ticket();
            self.control = None;
            self.previous = self.fingerprint.take();
            self.covered = false;
            self.state.artwork.clone_from(&self.icon);
            if !self.state.title.is_empty() && !duration_changed {
                self.state.obsolete = self.state.timeline.take();
            }
            self.state.title = title;
            self.state.artist = artist;
            self.state.album = album;
            self.track = track;
            self.playback(true);
        }
        self.track_duration = self.state.duration;
        if self.show_artwork && !self.state.title.is_empty() {
            self.cover = props
                .and_then(|p| p.Thumbnail().ok())
                .and_then(|reference| images::Request::open(&reference, self.tx.clone()));
            self.covered |= self.cover.is_some();
        }
        if self.state.title.is_empty() {
            self.choose();
        }
    }

    fn icon(&mut self) {
        self.logo = None;
        self.icon = None;
        let stream = self.sources.stream(self.selected);
        let id = self
            .sources
            .player(self.selected)
            .map(|p| p.app.as_str())
            .or_else(|| stream.map(|s| s.app_id.as_str()))
            .unwrap_or_default();
        let app = if id.is_empty() {
            None
        } else {
            images::app(id, self.edge, self.tx.clone())
        };
        if let Some((name, request)) = app {
            self.state.app = audio::label(&name);
            self.logo = request;
        } else {
            self.state.app = audio::label(stream.map_or(id, audio::Stream::name));
        }
        if let Some(stream) = stream {
            self.icon = images::executable(&stream.path, self.edge).map(Arc::new);
        }
        if self.fingerprint.is_none() {
            self.state.artwork.clone_from(&self.icon);
        }
    }

    fn image_job(&mut self, id: u64) -> Option<&mut Option<images::Request>> {
        [&mut self.cover, &mut self.logo]
            .into_iter()
            .find(|j| j.as_ref().is_some_and(|r| r.id == id))
    }

    fn image(&mut self, id: u64, bytes: Option<Vec<u8>>) {
        let cover = self.cover.as_ref().is_some_and(|r| r.id == id);
        let Some(job) = self.image_job(id) else {
            return;
        };
        *job = None;
        let Some(image) = bytes.and_then(|b| images::decode(&b, self.edge)) else {
            return;
        };
        if cover {
            self.accept_cover(image);
        } else {
            self.icon = Some(Arc::new(image));
            if self.fingerprint.is_none() {
                self.state.artwork.clone_from(&self.icon);
            }
        }
    }

    fn accept_cover(&mut self, image: Artwork) {
        let mut hasher = DefaultHasher::new();
        image.hash(&mut hasher);
        let hash = hasher.finish();
        if self.previous.take() == Some(hash) {
            // Some players publish the next title before replacing the thumbnail.
            self.retry = Some(Instant::now() + Duration::from_millis(300));
        } else if self.fingerprint != Some(hash) {
            self.fingerprint = Some(hash);
            self.state.artwork = Some(Arc::new(image));
        }
    }
}

fn text(value: Result<windows::core::HSTRING>) -> String {
    let Ok(value) = value else {
        return String::new();
    };
    let units = &value[..value.len().min(1024)];
    let text = String::from_utf16_lossy(units);
    if text.trim().len() == text.len() {
        text
    } else {
        text.trim().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_answer_does_not_keep_the_worker_busy() {
        let (tx, _rx) = mpsc::channel();
        let mut worker = Worker::new(tx, vec![], true);
        let now = Instant::now();
        worker.scan_at = now + worker.scan_pause();
        worker.probe_at = now;
        assert_eq!(worker.next_look(), now);
        worker.access = Some((1, Pending::new(|| Ok(()))));
        assert_eq!(worker.next_look(), now + Duration::from_secs(5));
    }

    #[test]
    fn repeated_cover_waits_for_one_reread_then_accepts_same_album() {
        let (tx, _rx) = mpsc::channel();
        let mut worker = Worker::new(tx, vec![], true);
        let image = || Artwork {
            width: 1,
            height: 1,
            bgra: vec![24, 8, 42, 255],
        };
        worker.accept_cover(image());
        worker.state.title = "A".into();
        worker.properties(None);
        assert!(worker.state.artwork.is_none());
        worker.accept_cover(image());
        assert!(worker.state.artwork.is_none());
        assert!(worker.retry.is_some());
        worker.accept_cover(image());
        assert_eq!(
            worker.state.artwork.as_deref().map(|a| &a.bgra),
            Some(&image().bgra)
        );
    }
}
