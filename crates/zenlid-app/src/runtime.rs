//! The window never waits for files, child processes, COM or named pipes.
use crate::{
    accounts::{Accounts, Check, Gauges},
    capture::{self, Shot, What, Wish},
    clipboard::{self, Clipboard},
    control::{self, Controls, Turn},
    files::{self, Inspect, Look},
    hud::{self, Level},
    lyrics,
    media::{Media, MediaCommand, MediaSnapshot},
    mixer::{self, Mix, Scope, Set},
    presence::Presence,
    quota::{Quota, QuotaCommand, QuotaUpdate},
    system,
    transcripts::{Transcripts, UsageSnapshot},
    weather::{self, Report},
};
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::{
        Memory::{HeapOptimizeResources, HeapSetInformation, SetProcessWorkingSetSizeEx},
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2},
        Threading::GetCurrentProcess,
    },
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};
use zenlid_core::{
    agents::Links,
    chime::Tone,
    clips::Copied,
    config::Config,
    lyrics::{Lyrics, Track},
    system::Sample,
    timer::Timer,
    todo::Todo,
    weather::{Forecast, Source},
};
use zenlid_hook::{
    config, connection, links,
    pipe::{Listener, LiveChannel, LiveEvent},
    sound, update,
};

pub const DATA: u32 = WM_APP + 19;

pub enum Command {
    Reload,
    Resume,
    ClockChanged,
    Settings,
    /// Settings at one of its pages.
    SettingsAt(&'static str),
    /// The tour for new users is over.
    Toured,
    Sound(Tone),
    Visible(bool),
    /// The panel opened or closed.
    Panel(bool),
    Artwork(u32),
    Select(Option<String>, Option<i64>),
    Quota(QuotaCommand),
    Media(u64, MediaCommand),
    Lyrics(Track),
    ShowLyrics(bool),
    /// Whether only a click opens the notch.
    Lock(bool),
    /// The length of a focus session.
    FocusMinutes(u32),
    Diagnostics(Diagnostics),
    SaveTimer(Timer),
    SaveShelf(Vec<String>),
    SaveTodo(Todo),
    SaveClips(Vec<Arc<Copied>>),
    /// Whether copies are kept.
    KeepClips(bool),
    Inspect(Vec<Inspect>),
    Open(String),
    Reveal(String),
    /// Read the PC while the System page is visible.
    Watch(bool),
    /// Read the volumes while a page shows them.
    Mix(Option<Scope>),
    SetVolume(Set),
    /// Read the switches of Windows while the Control Center is visible.
    Control(bool),
    Turn(Turn),
    Capture(What),
    /// The agents that have sessions on the notch.
    Present(Links),
    /// Run the installer of a new version, which closes this one.
    Update(PathBuf),
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SavedShelf {
    paths: Vec<String>,
}

#[derive(Default, Clone, PartialEq, serde::Serialize)]
pub struct Diagnostics {
    pub last_event_source: &'static str,
    pub last_event_at: Option<i64>,
    pub last_limits_at: Option<i64>,
    pub limits_status: String,
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub fn unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub enum Change {
    Config(Box<Config>, Links, &'static str),
    Hook(LiveEvent, Instant),
    /// These agents are no longer running.
    Exited(Links),
    Limits(QuotaUpdate),
    Accounts(Vec<Gauges>),
    Usage(UsageSnapshot),
    Audio(MediaSnapshot),
    /// Nothing means that the attempt failed and will be repeated.
    Lyrics(Track, Option<Lyrics>),
    Timer(Timer),
    Shelf(Vec<String>),
    Todo(Todo),
    /// Something was copied just now.
    Copied(Copied),
    /// What was copied before Zenlid started.
    Clips(Vec<Copied>),
    Hud(Level),
    Look(u64, Look),
    System(Sample),
    Mix(Mix),
    Controls(Controls),
    Shot(Shot),
    Weather(Source, Report),
    /// The installer of a new version is ready.
    Update(PathBuf),
    /// Zenlid runs for the first time.
    Welcome,
    Error(&'static str),
}

#[derive(Clone)]
struct Publisher {
    hwnd: usize,
    tx: SyncSender<Change>,
}
impl Publisher {
    fn post(&self, change: Change) {
        // Only workers may block on this bounded queue. Dropping the receiver releases them.
        if self.tx.send(change).is_ok() {
            // SAFETY: No borrowed data crosses the window boundary; DATA only wakes the receiver.
            unsafe {
                let _ = PostMessageW(Some(HWND(self.hwnd as *mut _)), DATA, WPARAM(0), LPARAM(0));
            }
        }
    }
}

pub struct Runtime {
    pub changes: Receiver<Change>,
    commands: SyncSender<Command>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Runtime {
    pub fn start(hwnd: HWND) -> std::io::Result<Self> {
        let (tx, changes) = mpsc::sync_channel(128);
        let (commands, rx) = mpsc::sync_channel(128);
        let publish = Publisher {
            hwnd: hwnd.0 as usize,
            tx,
        };
        let worker = thread::Builder::new()
            .name("zenlid-services".into())
            .spawn(move || run(rx, publish))?;
        Ok(Self {
            changes,
            commands,
            worker: Some(worker),
        })
    }
    /// Whether there was room for it.
    pub fn send(&self, cmd: Command) -> bool {
        self.commands.try_send(cmd).is_ok()
    }
    // Only after the last HWND has been destroyed.
    pub fn shutdown(mut self) {
        drop(self.commands);
        drop(self.changes);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Marks that the tour has been shown. Settings that exist do the same.
const TOURED: &str = "tour.json";
/// The history of copies, encrypted.
const CLIPS: &str = "clipboard.dat";

fn settings(page: &str) -> std::io::Result<()> {
    let exe = std::env::current_exe()?.with_file_name("zenlid-settings.exe");
    let page = Some(page).filter(|page| !page.is_empty());
    std::process::Command::new(exe).args(page).spawn()?;
    Ok(())
}

/// Replaces a small state file in one step, so a crash never leaves half of it.
fn store(dir: &std::path::Path, name: &str, value: &impl serde::Serialize) {
    if let Ok(bytes) = serde_json::to_vec(value) {
        replace(dir, name, &bytes);
    }
}

fn replace(dir: &std::path::Path, name: &str, bytes: &[u8]) {
    let tmp = dir.join(format!("{name}.tmp"));
    if fs::create_dir_all(dir).is_ok() && fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(tmp, dir.join(name));
    }
}

/// Changes one setting from the notch. If this fails, reading the settings again takes back
/// what the notch already shows.
fn change(edit: impl FnOnce(&mut Config)) {
    let _ = config::load().and_then(|old| {
        let mut new = old.clone();
        edit(&mut new);
        config::save_if_unchanged(&old, &new)
    });
}

/// How long the notch has to be closed before its memory is looked at.
const REST: Duration = Duration::from_secs(20);
/// Pages that are in use come back within seconds, so do not take them away all the time.
const REST_AGAIN: Duration = Duration::from_secs(180);
/// What a closed notch may hold, in bytes. Task Manager shows the same number.
const AT_REST: usize = 10 << 20;

/// Gives memory back that only the start, an open panel or a new song needed, and returns when
/// to look again. Windows leaves it with the program otherwise, also once it is free.
fn tidy_memory() -> Duration {
    let mut held = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        ..Default::default()
    };
    // The version of this request, and no flags.
    let optimize = [1u32, 0];
    // SAFETY: The handle stands for this process. Both structures outlive their calls, which get
    // their sizes. Without a heap, the request goes to all of them.
    unsafe {
        let process = GetCurrentProcess();
        let known = K32GetProcessMemoryInfo(process, (&raw mut held).cast(), held.cb).as_bool();
        if !known || held.PrivateWorkingSetSize <= AT_REST {
            return REST;
        }
        let _ = HeapSetInformation(
            None,
            HeapOptimizeResources,
            Some(optimize.as_ptr().cast()),
            size_of_val(&optimize),
        );
        let all = usize::MAX;
        let _ = SetProcessWorkingSetSizeEx(process, all, all, Default::default());
    }
    REST_AGAIN
}

fn run(rx: Receiver<Command>, out: Publisher) {
    let mut previous: Option<Config> = None;
    let mut linked = Links::default();
    let mut fallback = false;
    let mut visible = true;
    let mut art = 144;
    let mut claude_listener = None;
    let mut agents_listener = None;
    let mut quota: Option<Quota> = None;
    let mut accounts: Option<Accounts> = None;
    let mut scanner: Option<Transcripts> = None;
    let mut media: Option<Media> = None;
    // Dropping the handle ends the readings.
    let mut _monitor = None;
    let mut mixer = None;
    let mut controls = None;
    let mut forecasts = None;
    let mut updates = None;
    let mut words = None;
    let mut hud = None;
    let mut copies = None;
    let mut presence = Presence::default();
    let mut active = false;
    let mut selection = (None::<String>, None);
    let path = config::path().ok();
    let local = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Zenlid"));
    let saved = |name| fs::read(local.as_ref()?.join(name)).ok();
    if path.as_ref().is_some_and(|path| !path.exists()) && saved(TOURED).is_none() {
        out.post(Change::Welcome);
    }
    let profile_settings = connection::profile_dir().map(|p| p.join("settings.json"));
    let stamp = || {
        let modified = |p: &std::path::PathBuf| fs::metadata(p).ok()?.modified().ok();
        (
            path.as_ref().and_then(modified),
            profile_settings.as_ref().and_then(modified),
        )
    };
    let mut modified = None;
    let mut check = Instant::now();
    let mut reload = true;
    // Nothing while the panel is open.
    let mut rest = Some(Instant::now() + REST);
    loop {
        if reload || Instant::now() >= check {
            let next = stamp();
            reload |= modified != Some(next);
            modified = Some(next);
            if let Some(gone) = presence.exited() {
                out.post(Change::Exited(gone));
            }
            if rest.is_some_and(|at| Instant::now() >= at) {
                rest = Some(Instant::now() + tidy_memory());
            }
            check = Instant::now() + Duration::from_secs(3);
        }
        if reload {
            reload = false;
            let (cfg, mut status) = match config::load() {
                Ok(c) => (c, ""),
                Err(_) => (Config::default(), "Settings unavailable"),
            };
            if previous.is_none() && status.is_empty() {
                links::on_startup(&cfg);
            }
            let enabled =
                cfg.agents.enabled && cfg.claude.enabled && status.is_empty() && !cfg.read_only();
            let profile = connection::profile_dir();
            let online = enabled && profile.is_some() && connection::is_connected();
            fallback =
                online && cfg.claude.statusline_fallback && connection::statusline_installed();
            let mut now_linked = if cfg.agents.enabled && status.is_empty() && !cfg.read_only() {
                links::connected()
            } else {
                Links::default()
            };
            now_linked.claude = online;
            let restart = online != linked.claude;
            let restart_limits = restart
                || previous.as_ref().is_none_or(|old| {
                    old.claude.cli_path != cfg.claude.cli_path
                        || old.claude.thresholds != cfg.claude.thresholds
                        || old.claude.statusline_fallback != cfg.claude.statusline_fallback
                });
            let restart_audio = previous
                .as_ref()
                .is_none_or(|old| old.audio.restarts(&cfg.audio));
            // Join old producers before publishing the configuration boundary. All earlier
            // messages are consumed before the UI clears profile-specific state.
            let others = Links {
                claude: false,
                ..now_linked
            };
            if others
                != (Links {
                    claude: false,
                    ..linked
                })
            {
                drop(agents_listener.take());
                drop(accounts.take());
            }
            if restart {
                drop(claude_listener.take());
                drop(scanner.take());
                selection = (None, None);
                active = false;
            }
            if restart_limits {
                drop(quota.take());
            }
            if restart_audio {
                drop(media.take());
            }
            linked = now_linked;
            if cfg.recovered {
                status = "Damaged settings archived. Defaults restored.";
            }
            if cfg.read_only() {
                status = "Newer settings version. Read only.";
            }
            out.post(Change::Config(Box::new(cfg.clone()), linked, status));
            // Saved state depends on the limits and lengths in the settings.
            if previous.is_none() {
                let timer = saved("timer.json").and_then(|bytes| Timer::from_json(&bytes));
                if let Some(timer) = timer {
                    out.post(Change::Timer(timer));
                }
                let shelf = saved("shelf.json")
                    .and_then(|bytes| serde_json::from_slice::<SavedShelf>(&bytes).ok());
                if let Some(shelf) = shelf {
                    out.post(Change::Shelf(shelf.paths));
                }
                let todo = saved("todo.json");
                if let Some(todo) = todo.and_then(|bytes| serde_json::from_slice(&bytes).ok()) {
                    out.post(Change::Todo(todo));
                }
            }
            let source = cfg.weather.source();
            if previous
                .as_ref()
                .is_none_or(|old| old.weather.source() != source)
            {
                forecasts = source.map(|source| {
                    let known = saved("weather.json")
                        .and_then(|bytes| serde_json::from_slice::<Forecast>(&bytes).ok())
                        .filter(|forecast| forecast.fits(source));
                    let at = known.as_ref().map(|forecast| forecast.at);
                    if let Some(forecast) = known {
                        out.post(Change::Weather(source, Report::Forecast(forecast)));
                    }
                    let (p, dir) = (out.clone(), local.clone());
                    weather::start(source, at, move |report| {
                        if let (Report::Forecast(forecast), Some(dir)) = (&report, &dir) {
                            store(dir, "weather.json", forecast);
                        }
                        p.post(Change::Weather(source, report));
                    })
                });
                // The file knows a place. It has no use once the page is off.
                if source.is_none()
                    && let Some(dir) = &local
                {
                    let _ = fs::remove_file(dir.join("weather.json"));
                }
            }
            let updating = cfg.general.auto_update && !cfg.read_only() && status.is_empty();
            if !updating {
                updates = None;
            } else if updates.is_none() && update::installed() {
                let p = out.clone();
                updates = Some(update::watch(move |path| p.post(Change::Update(path))));
            }
            if others.any() && accounts.is_none() {
                let p = out.clone();
                accounts =
                    Accounts::start(others, move |found| p.post(Change::Accounts(found))).ok();
                if let Some(a) = &accounts {
                    a.send(Check::Active(active));
                }
            }
            for (enabled, channel, listener) in [
                (online, LiveChannel::Claude, &mut claude_listener),
                (others.any(), LiveChannel::Agents, &mut agents_listener),
            ] {
                if enabled && listener.is_none() {
                    let p = out.clone();
                    *listener = Listener::start_live(channel, move |event| {
                        p.post(Change::Hook(event, Instant::now()))
                    })
                    .ok();
                    if listener.is_none() {
                        out.post(Change::Error("Agent event listener unavailable"));
                    }
                }
            }
            if let Some(profile) = profile.filter(|_| online) {
                if scanner.is_none() {
                    let p = out.clone();
                    scanner =
                        Transcripts::start(profile.clone(), move |u| p.post(Change::Usage(u))).ok();
                    if let Some(s) = &scanner {
                        s.select(selection.0.as_deref(), selection.1);
                    } else {
                        out.post(Change::Error("Token history unavailable"));
                    }
                }
                if quota.is_none() {
                    let cli = connection::find_cli(cfg.claude.cli_path.as_deref());
                    let p = out.clone();
                    quota = Quota::start(profile, cli, cfg.claude.thresholds.clone(), move |q| {
                        p.post(Change::Limits(q))
                    })
                    .ok();
                    if let Some(q) = &quota {
                        q.send(QuotaCommand::Activity(active));
                    } else {
                        out.post(Change::Error("Limit updates unavailable"));
                    }
                }
            }
            if !(cfg.audio.enabled && cfg.audio.online_lyrics) {
                words = None;
            } else if words.is_none() {
                let p = out.clone();
                words = Some(lyrics::start(move |track, found| {
                    p.post(Change::Lyrics(track, found));
                }));
            }
            if !cfg.display.hud {
                hud = None;
            } else if hud.is_none() {
                let p = out.clone();
                hud = hud::watch(move |level| p.post(Change::Hud(level))).ok();
            }
            if cfg.keeps_clips() {
                if copies.is_none() {
                    let known = saved(CLIPS).and_then(|bytes| clipboard::unseal(&bytes));
                    if let Some(known) = known.and_then(|b| serde_json::from_slice(&b).ok()) {
                        out.post(Change::Clips(known));
                    }
                    let p = out.clone();
                    copies = Clipboard::start(move |copied| p.post(Change::Copied(copied))).ok();
                }
            } else {
                copies = None;
                // Settings that cannot be read are no wish to forget everything.
                if status.is_empty()
                    && let Some(dir) = &local
                {
                    let _ = fs::remove_file(dir.join(CLIPS));
                }
            }
            if cfg.audio.enabled && media.is_none() {
                let p = out.clone();
                media = Media::start(
                    cfg.audio.ignored_apps.clone(),
                    cfg.audio.show_artwork,
                    move |m| p.post(Change::Audio(m)),
                )
                .ok();
                if let Some(m) = &media {
                    m.send(MediaCommand::ArtworkSize(art));
                    m.send(MediaCommand::Visible(visible));
                }
            }
            previous = Some(cfg);
        }
        let cmd = match rx.recv_timeout(check.saturating_duration_since(Instant::now())) {
            Ok(cmd) => cmd,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
        };
        match cmd {
            Command::Reload => reload = true,
            Command::Update(path) => {
                if update::install(&path).is_err() {
                    out.post(Change::Error("Update failed"));
                }
            }
            Command::Settings => {
                if settings("").is_err() {
                    out.post(Change::Error("Cannot open Zenlid Settings"));
                }
            }
            Command::SettingsAt(page) => {
                if settings(page).is_err() {
                    out.post(Change::Error("Cannot open Zenlid Settings"));
                }
            }
            Command::Toured => {
                if let Some(dir) = &local {
                    store(dir, TOURED, &true);
                }
            }
            Command::Sound(tone) => {
                if let Some(cfg) = &previous {
                    if tone == Tone::Prayer {
                        let file = cfg.prayer.sound_file.as_deref();
                        sound::play_prayer(file, cfg.general.sound_volume);
                    } else {
                        sound::play(tone, &cfg.general);
                    }
                }
            }
            Command::ClockChanged => {
                if let Some(s) = &scanner {
                    s.refresh();
                }
            }
            Command::Resume => {
                if let Some(m) = &media {
                    m.send(MediaCommand::Resume);
                }
                if let Some(s) = &scanner {
                    s.refresh();
                }
                if let Some(q) = &quota {
                    q.send(QuotaCommand::Resume);
                }
                if let Some(a) = &accounts {
                    a.send(Check::Now);
                }
                if let Some(wake) = &forecasts {
                    let _ = wake.send(());
                }
            }
            Command::Visible(v) => {
                visible = v;
                if let Some(m) = &media {
                    m.send(MediaCommand::Visible(v));
                }
            }
            Command::Panel(open) => rest = (!open).then(|| Instant::now() + REST),
            Command::Artwork(edge) => {
                art = edge;
                if let Some(m) = &media {
                    m.send(MediaCommand::ArtworkSize(edge));
                }
            }
            Command::Media(generation, cmd) => {
                if let Some(m) = &media {
                    m.send_for(generation, cmd);
                }
            }
            Command::ShowLyrics(on) => {
                change(|cfg| cfg.audio.online_lyrics = on);
                reload = true;
            }
            Command::Lock(on) => {
                change(|cfg| cfg.general.locked = on);
                reload = true;
            }
            Command::FocusMinutes(minutes) => {
                change(|cfg| cfg.timer.focus_min = minutes);
                reload = true;
            }
            Command::Lyrics(track) => {
                if let Some(words) = &words {
                    let _ = words.send(track);
                }
            }
            Command::Quota(cmd) => {
                if matches!(cmd, QuotaCommand::StatusLine(_)) && !fallback {
                    continue;
                }
                if let QuotaCommand::Activity(v) = &cmd {
                    active = *v;
                }
                if let Some(a) = &accounts {
                    match cmd {
                        QuotaCommand::Activity(on) => a.send(Check::Active(on)),
                        QuotaCommand::Manual | QuotaCommand::Finished => a.send(Check::Now),
                        QuotaCommand::Resume | QuotaCommand::StatusLine(_) => {}
                    }
                }
                if let Some(q) = &quota {
                    q.send(cmd);
                }
            }
            Command::Select(id, reset) => {
                selection = (id, reset);
                if let Some(s) = &scanner {
                    s.select(selection.0.as_deref(), reset);
                }
            }
            Command::Diagnostics(d) => {
                if let Some(dir) = &local {
                    store(dir, "status.json", &d);
                }
            }
            Command::SaveTimer(timer) => {
                if let Some(dir) = &local {
                    store(dir, "timer.json", &timer);
                }
            }
            Command::SaveTodo(todo) => {
                if let Some(dir) = &local {
                    store(dir, "todo.json", &todo);
                }
            }
            Command::SaveClips(clips) => {
                // The history can have been turned off in the meantime.
                if copies.is_some()
                    && let Some(dir) = &local
                {
                    let clips: Vec<&Copied> = clips.iter().map(AsRef::as_ref).collect();
                    let sealed = serde_json::to_vec(&clips)
                        .ok()
                        .and_then(|bytes| clipboard::seal(&bytes));
                    if let Some(sealed) = sealed {
                        replace(dir, CLIPS, &sealed);
                    }
                }
            }
            Command::KeepClips(on) => {
                change(|cfg| cfg.shelf.clipboard = on);
                reload = true;
            }
            Command::SaveShelf(paths) => {
                if let Some(dir) = &local {
                    store(dir, "shelf.json", &SavedShelf { paths });
                }
            }
            Command::Inspect(items) => {
                let p = out.clone();
                files::inspect(items, art, move |id, look| p.post(Change::Look(id, look)));
            }
            Command::Present(hosts) => {
                presence.watch(hosts);
                if let Some(gone) = presence.exited() {
                    out.post(Change::Exited(gone));
                }
            }
            Command::Open(path) => files::open(path),
            Command::Reveal(path) => files::reveal(&path),
            Command::Mix(scope) => {
                mixer = scope.map(|scope| {
                    let p = out.clone();
                    mixer::watch(scope, move |mix| p.post(Change::Mix(mix)))
                });
            }
            Command::Control(on) => {
                controls = on.then(|| {
                    let p = out.clone();
                    control::watch(move |now| p.post(Change::Controls(now)))
                });
            }
            Command::Turn(turn) => {
                if let Some(controls) = &controls {
                    let _ = controls.send(turn);
                }
            }
            Command::SetVolume(set) => {
                if let Some(mixer) = &mixer {
                    let _ = mixer.send(set);
                }
            }
            Command::Capture(what) => {
                let cfg = previous.as_ref().map(|cfg| &cfg.capture);
                let wish = Wish {
                    folder: cfg.and_then(|cfg| cfg.folder.clone()),
                    copy: cfg.is_some_and(|cfg| cfg.copy),
                    edge: art * 2,
                };
                let p = out.clone();
                if let Err(error) =
                    capture::start(what, wish, move |shot| p.post(Change::Shot(shot)))
                {
                    out.post(Change::Shot(Shot::Failed(error.to_string())));
                }
            }
            Command::Watch(on) => {
                _monitor = on.then(|| {
                    let p = out.clone();
                    system::watch(move |sample| p.post(Change::System(sample)))
                });
            }
        }
    }
}
