mod canvas;
mod form;
mod pace;
mod skin;
mod stage;

use crate::actions::{self, Action, Outcome};
use form::Form;
use std::{
    cell::{Cell, RefCell},
    io,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::HDC,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Controls::{
                DRAWITEMSTRUCT,
                Dialogs::{
                    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
                    OFN_NOCHANGEDIR, OPENFILENAMEW,
                },
                ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TB_ENDTRACK,
            },
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::{
                GetFocus, GetKeyState, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
                RegisterHotKey, SetFocus, UnregisterHotKey, VIRTUAL_KEY, VK_BACK, VK_CONTROL,
                VK_DELETE, VK_MENU, VK_RETURN, VK_SHIFT,
            },
            Shell::{
                FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog,
                IFileOpenDialog, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{Error, HSTRING, PCWSTR, PWSTR, Result, w},
};
use zenlid_core::{
    agents::Host,
    capture::Shortcut,
    chime::Tone,
    config::{Config, General},
    weather::{Place, SEARCH_HOST, places, search_path},
};
use zenlid_hook::{
    http,
    links::{Setup, SetupState, SetupStates},
    sound,
    update::Release,
};

const CLASS: PCWSTR = w!("Zenlid.Settings");
const TITLE: PCWSTR = w!("Zenlid Settings");
const COMPLETED: u32 = WM_APP + 1;
const LAYOUT: u32 = WM_APP + 2;
const FOUND: u32 = WM_APP + 3;
/// A tab row moves. The low word is its ID, the high word is one of the following.
const MOVE_TAB: u32 = WM_APP + 4;
const SAVED: u32 = WM_APP + 5;
/// Something that this window paints is on its way.
const FRAME: u32 = WM_APP + 6;
/// Someone pressed a key in the field for the shortcut.
const PRESSED: u32 = WM_APP + 8;
/// The window is open, so there is time to prepare its page changes.
const READY: u32 = WM_APP + 7;
const TAB_DRAGGED: usize = 0;
const TAB_DROPPED: usize = 1;
const TAB_UP: usize = 2;
const TAB_DOWN: usize = 3;
const SEARCH_TIMER: usize = 1;
const PAGE_TIMER: usize = 2;
const SAVE_TIMER: usize = 4;
const SEARCH_DELAY_MS: u32 = 300;
/// A click settles at once, a number may still get another digit.
const CLICK_DELAY_MS: u32 = 120;
const TYPING_DELAY_MS: u32 = 800;
const FOLLOW_DELAY_MS: u32 = 30;

// State never leaves the owning GUI thread. Native control callbacks can be reentrant.
thread_local! { static UI: RefCell<Option<Settings>> = const { RefCell::new(None) }; }

struct Settings {
    hwnd: HWND,
    form: Form,
    fonts: skin::Fonts,
    page: i32,
    /// The tab row under the pointer while it is dragged.
    held: Option<i32>,
    current: Option<Box<Config>>,
    startup: Option<bool>,
    /// What the last look at the agents found.
    links: Option<SetupStates>,
    pending: Option<Receiver<io::Result<Outcome>>>,
    /// A save runs beside everything else, so the controls stay usable.
    saving: Option<Receiver<io::Result<Outcome>>>,
    /// Whether the message explains why something is not saved.
    unsaved: bool,
    closing: bool,
    trial: Tone,
    /// The latest city search. A newer one replaces it.
    search: Option<Receiver<Option<Vec<Place>>>>,
    places: Vec<Place>,
    /// The new version that the last check found.
    release: Option<Release>,
    /// When the last frame was painted.
    framed: Cell<Instant>,
}

impl Settings {
    fn writable(&self) -> bool {
        self.current.as_ref().is_some_and(|cfg| !cfg.read_only())
    }

    fn navigate(&mut self, page: i32) {
        let stay = if skin::animations_enabled() {
            stage::turn(self.hwnd, || self.form.page(page))
        } else {
            self.form.page(page);
            None
        };
        self.keep_cover(stay);
    }

    fn keep_cover(&self, stay: Option<Duration>) {
        if let Some(stay) = stay {
            // SAFETY: This timer posts to our live window and has no callback.
            unsafe {
                SetTimer(Some(self.hwnd), PAGE_TIMER, stay.as_millis() as u32, None);
            }
        }
    }

    fn page_arrived(&self) {
        // SAFETY: This timer belongs to the live Settings window on this thread.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), PAGE_TIMER);
        }
        stage::uncover();
    }

    /// One step of everything that this window paints itself.
    fn frame(&self) {
        pace::taken();
        let switches = skin::slide();
        // The same speed on every display.
        let since = self.framed.replace(Instant::now()).elapsed();
        let share = 1.0 - (-since.min(Duration::from_millis(40)).as_secs_f32() / 0.045).exp();
        let tabs = self.form.settle_tabs(self.held, share);
        if !switches && !tabs {
            pace::stop();
        }
    }

    /// Takes back a change to settings that cannot be saved. Their rows still lead to pages.
    fn undo_read_only(&self) -> bool {
        let Some(cfg) = self.current.as_ref().filter(|cfg| cfg.read_only()) else {
            return false;
        };
        self.form.load(cfg, self.startup);
        true
    }

    fn move_tab(&mut self, id: i32, how: usize, top: i32) {
        if self.undo_read_only() {
            return;
        }
        match how {
            TAB_DRAGGED => {
                if self.held.replace(id) != Some(id) {
                    self.form.stack_tabs(self.held);
                }
                self.form.drag_tab(id, top);
            }
            TAB_DROPPED => self.held = None,
            _ => self.form.step_tab(id, how == TAB_DOWN),
        }
        if self.held.is_none() {
            self.form.stack_tabs(None);
            self.touch(CLICK_DELAY_MS);
        }
        if skin::animations_enabled() {
            pace::start(self.hwnd, FRAME);
        } else {
            self.form.settle_tabs(self.held, 1.0);
        }
    }

    /// This window wears the accent color that is chosen on it.
    fn recolor(&self) {
        let theme = self.form.theme().unwrap_or_default();
        if let Some(accent) = self.form.accent() {
            skin::recolor(self.hwnd, theme, accent);
        }
    }

    /// Takes a combination of keys, unless another program has it already.
    fn press(&self, key: u16) {
        // SAFETY: The call takes a plain key and returns a plain number.
        let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0.into()) } < 0;
        let modifiers = [VK_CONTROL, VK_MENU, VK_SHIFT];
        if modifiers.iter().any(|modifier| modifier.0 == key) {
            return;
        }
        if [VK_BACK.0, VK_DELETE.0].contains(&key) {
            return self.take_shortcut(None);
        }
        let [ctrl, alt, shift] = modifiers.map(held);
        let keys = u8::try_from(key)
            .ok()
            .and_then(|key| Shortcut::new(ctrl, alt, shift, key));
        let Some(keys) = keys else {
            let hint = "Hold Ctrl+Shift or Alt+Shift with a letter or digit, or Ctrl or Alt with an F key.";
            return self.form.set(form::MESSAGE, hint);
        };
        if self.form.shortcut() == Some(keys) {
            return;
        }
        let all = [(ctrl, MOD_CONTROL), (alt, MOD_ALT), (shift, MOD_SHIFT)];
        let all = all.into_iter().filter(|(on, _)| *on);
        let all = all.fold(MOD_NOREPEAT, |all, (_, one)| all | one);
        // SAFETY: The window belongs to this thread. This only asks whether the combination is
        // free, and gives it back at once.
        let free = unsafe {
            let free = RegisterHotKey(Some(self.hwnd), 1, all, keys.key.into()).is_ok();
            let _ = UnregisterHotKey(Some(self.hwnd), 1);
            free
        };
        if free {
            self.take_shortcut(Some(keys));
        } else {
            let message = format!("Another program uses {keys}. Try another combination.");
            self.form.set(form::MESSAGE, &message);
        }
    }

    fn take_shortcut(&self, keys: Option<Shortcut>) {
        self.form.show_shortcut(keys);
        if keys.is_some() {
            self.form.turn_on_capture();
        }
        self.form.set(form::MESSAGE, "");
        self.touch(CLICK_DELAY_MS);
    }

    fn choose_file(&self) -> Option<String> {
        let mut path = [0u16; 1024];
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: self.hwnd,
            lpstrFilter: w!("Audio files\0*.mp3;*.wav;*.wma\0\0"),
            lpstrFile: PWSTR(path.as_mut_ptr()),
            nMaxFile: path.len() as u32,
            lpstrTitle: w!("Choose an alert sound"),
            Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR,
            ..Default::default()
        };
        // SAFETY: The sized structure, its static strings and the path buffer live through
        // the modal dialog, which terminates the path.
        let chosen = unsafe { GetOpenFileNameW(&mut dialog) }.as_bool();
        chosen.then(|| {
            let len = path.iter().position(|unit| *unit == 0).unwrap_or_default();
            String::from_utf16_lossy(&path[..len])
        })
    }

    fn choose_folder(&self) -> Option<String> {
        // SAFETY: COM is started for this thread and stopped after the last object is gone. The
        // path is terminated, and belongs to us until it is freed.
        unsafe {
            let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let choose = || -> Result<String> {
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                dialog.SetOptions(FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
                dialog.SetTitle(w!("Choose a folder for screenshots"))?;
                dialog.Show(Some(self.hwnd))?;
                let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let text = path.to_string();
                CoTaskMemFree(Some(path.0.cast()));
                Ok(text?)
            };
            let chosen = choose().ok();
            if ready {
                CoUninitialize();
            }
            chosen
        }
    }

    fn choose_sound(&self) {
        let mut general = self.sound();
        if let Some(file) = self.choose_file() {
            general.sound_file = Some(file);
            general.alert_sound = "file".into();
            self.form
                .set(form::MESSAGE, "Alerts play up to 10 seconds of this file.");
        } else if general.sound_file.is_none() {
            general.alert_sound = "zenlid".into();
        }
        self.form.show_sound(&general);
        self.touch(CLICK_DELAY_MS);
    }

    fn choose_adhan(&self) {
        if let Some(file) = self.choose_file() {
            self.form.show_adhan(Some(&file));
            self.touch(CLICK_DELAY_MS);
        }
    }

    /// Plays the sound of a prayer, or stops it.
    fn try_adhan(&self) {
        if sound::playing() {
            sound::stop();
        } else {
            sound::play_prayer(self.form.adhan().as_deref(), self.form.volume());
        }
    }

    fn sound(&self) -> General {
        let mut general = General::default();
        self.form.sound(&mut general);
        general
    }

    /// Plays both of Zenlid's sounds in turn. The other choices have only one.
    fn try_sound(&mut self) {
        let general = self.sound();
        let zenlid = general.alert_sound == "zenlid";
        if zenlid {
            self.form.set(
                form::MESSAGE,
                if self.trial == Tone::Attention {
                    "This plays when an agent needs you."
                } else {
                    "This plays when work is finished."
                },
            );
        }
        sound::play(self.trial, &general);
        self.trial = if zenlid && self.trial == Tone::Attention {
            Tone::Done
        } else {
            Tone::Attention
        };
    }

    fn slid(&mut self, id: i32, released: bool) {
        self.form.settle_size(id);
        self.form.show_value(id);
        if id == form::VOLUME {
            sound::set_volume(self.form.volume());
            if released && !sound::playing() {
                sound::play(Tone::Done, &self.sound());
            }
            return self.touch(CLICK_DELAY_MS);
        }
        // The notch follows the thumb, as fast as the file can be written.
        if self.saving.is_none() {
            self.save();
        } else {
            self.touch(FOLLOW_DELAY_MS);
        }
    }

    fn run(&self, action: Action, done: u32) -> io::Result<Receiver<io::Result<Outcome>>> {
        let (tx, rx) = mpsc::sync_channel(1);
        let window = self.hwnd.0 as usize;
        thread::Builder::new()
            .name("settings-io".into())
            .spawn(move || {
                if tx.send(action.execute()).is_ok() {
                    // SAFETY: No data or pointers cross this message. Close waits for the pending reply.
                    unsafe {
                        let _ = PostMessageW(Some(HWND(window as _)), done, WPARAM(0), LPARAM(0));
                    }
                }
            })?;
        Ok(rx)
    }

    fn start(&mut self, action: Action, progress: &str) {
        match self.run(action, COMPLETED) {
            Ok(rx) => {
                self.pending = Some(rx);
                self.form
                    .enable(self.writable(), self.startup.is_some(), true);
                self.form.set(form::MESSAGE, progress);
            }
            Err(error) => self.error(&error),
        }
    }

    /// Saves a little later, so that one word or one drag is one save.
    fn touch(&self, delay: u32) {
        // SAFETY: This timer posts to our live window and has no callback.
        unsafe {
            SetTimer(Some(self.hwnd), SAVE_TIMER, delay, None);
        }
    }

    fn save(&mut self) {
        // SAFETY: This timer belongs to the live Settings window on this thread.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), SAVE_TIMER);
        }
        if self.pending.is_some() || self.saving.is_some() {
            return self.touch(CLICK_DELAY_MS);
        }
        let Some(original) = self.current.clone().filter(|cfg| !cfg.read_only()) else {
            return self.finish();
        };
        let startup_change = self.form.startup_change(self.startup);
        match self.form.draft(&original, self.startup) {
            Err((_, reason)) => {
                let question = skin::Question {
                    title: "Close without saving?",
                    text: &reason,
                    agents: Vec::new(),
                    points: &[],
                    yes: "Close anyway",
                    no: "Go back",
                    danger: true,
                };
                if self.closing && self.confirm(&question) {
                    return self.finish();
                }
                self.closing = false;
                self.unsaved = true;
                self.form
                    .set(form::MESSAGE, &format!("Not saved. {reason}"));
            }
            Ok(draft) if draft == *original && startup_change.is_none() => {
                if std::mem::take(&mut self.unsaved) {
                    self.form.set(form::MESSAGE, "");
                }
                self.finish();
            }
            Ok(draft) => {
                let action = Action::Save {
                    previous: original,
                    draft: Box::new(draft),
                    startup_change,
                };
                match self.run(action, SAVED) {
                    Ok(rx) => self.saving = Some(rx),
                    Err(error) => self.error(&error),
                }
            }
        }
    }

    fn saved(&mut self) {
        let Some(result) = self.saving.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        self.saving = None;
        match result {
            Ok(outcome) => {
                self.outcome(outcome);
                // Something may have changed again in the meantime.
                if self.closing {
                    self.save();
                }
            }
            Err(error) => {
                self.closing = false;
                self.error(&error);
                // Show what is really in effect, together with the reason.
                let reason = actions::clean(&error.to_string());
                self.unsaved = true;
                self.start(Action::Load, &reason);
            }
        }
    }

    fn finish(&self) {
        if self.closing {
            if skin::animations_enabled() {
                skin::glide(self.hwnd, false);
            }
            // SAFETY: This is our top-level window on its creating thread, with no operation pending.
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    fn error(&self, error: &io::Error) {
        let reason = actions::clean(&error.to_string());
        self.form.set(form::MESSAGE, &reason);
        if reason.chars().count() > 96 {
            // SAFETY: The window owns this modal dialog, and the error is plain text.
            unsafe {
                MessageBoxW(Some(self.hwnd), &HSTRING::from(reason), TITLE, MB_ICONERROR);
            }
        }
    }

    fn inspect(&mut self, check_version: bool) {
        match self.form.cli() {
            Ok(cli) => self.start(
                Action::Inspect { cli, check_version },
                "Checking Claude Code…",
            ),
            Err((_, reason)) => self.form.set(form::MESSAGE, &reason),
        }
    }

    fn inspect_agents(&mut self) {
        if let Some(config) = self.current.clone() {
            self.start(Action::Agents { config }, "Checking the agents…");
        }
    }

    fn completed(&mut self) {
        let Some(rx) = &self.pending else { return };
        let Ok(result) = rx.try_recv() else { return };
        self.pending = None;
        match result {
            Err(error) => self.error(&error),
            Ok(outcome) => self.outcome(outcome),
        }
        self.form.enable(
            self.writable(),
            self.startup.is_some(),
            self.pending.is_some(),
        );
    }

    fn outcome(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Loaded(cfg, startup) => {
                self.startup = startup.as_ref().ok().copied();
                self.form.load(&cfg, self.startup);
                self.recolor();
                if cfg.read_only() {
                    self.form.set(
                        form::MESSAGE,
                        "Newer settings version. Read only; update Zenlid to view its values.",
                    );
                } else if cfg.recovered {
                    self.form.set(
                        form::MESSAGE,
                        "Damaged settings archived as config.broken*.json. Defaults restored.",
                    );
                } else if let Err(error) = startup {
                    self.error(&error);
                } else if !std::mem::take(&mut self.unsaved) {
                    self.form.set(form::MESSAGE, "");
                }
                self.form.setup(&cfg);
                self.current = Some(cfg);
                if self.page == form::CLAUDE && self.writable() {
                    self.inspect(false);
                } else if self.page == form::MORE && self.writable() {
                    self.inspect_agents();
                }
            }
            Outcome::Saved(cfg, startup, merged) => {
                self.startup = startup.or(self.startup);
                self.unsaved = false;
                if merged {
                    self.form.load(&cfg, self.startup);
                    self.recolor();
                }
                let changed = |part: fn(&Config) -> (bool, Option<&str>)| {
                    let old = self.current.as_deref();
                    old.is_some_and(|old| part(old) != part(&cfg))
                };
                let reconnect = changed(|cfg| (cfg.claude.statusline_fallback, None));
                let moved = changed(|cfg| (false, cfg.claude.cli_path.as_deref()));
                let agents = changed(|cfg| (cfg.agents.enabled, None));
                self.current = Some(cfg);
                if reconnect {
                    self.form.set(
                        form::MESSAGE,
                        "Open Agents › Agent setup and scan again to update the status line.",
                    );
                } else if moved && self.page == form::CLAUDE && self.pending.is_none() {
                    self.inspect(false);
                } else if agents && self.page == form::MORE && self.pending.is_none() {
                    self.inspect_agents();
                } else {
                    self.form.set(form::MESSAGE, "");
                }
            }
            Outcome::Inspected(info) => {
                self.form.set(form::PATH, &info.path);
                self.form
                    .set(form::VERSION, &format!("Version: {}", info.version));
                self.form.set(form::HOOKS, &info.hooks);
                self.form.set(form::RECENT, &info.recent);
                self.form.set(
                    form::MESSAGE,
                    if info.found {
                        "Check version runs claude.exe --version. Manage hooks in Agents › Agent setup."
                    } else {
                        "Claude Code not found. Set its path or open the install guide."
                    },
                );
            }
            Outcome::Agents(states) => {
                self.form.links(states);
                self.links = Some(states);
                self.form.set(form::MESSAGE, "Agent status checked.");
            }
            Outcome::SetupChanged(cfg, states, mode) => {
                self.form.setup(&cfg);
                self.form.links(states);
                self.links = Some(states);
                self.current = Some(cfg);
                let message = if states.contains(&SetupState::Failed) {
                    "Some hooks couldn’t be updated. Check the agent rows."
                } else if mode == Setup::Remove {
                    "Automatic setup off. Removed matching Zenlid hooks."
                } else if !states.contains(&SetupState::Installed) {
                    "Automatic setup enabled. Start a supported agent, then scan again."
                } else {
                    "Hooks installed. Restart agents that were already open."
                };
                self.form.set(form::MESSAGE, message);
            }
            Outcome::Latest(release) => {
                let (button, message) = match &release {
                    Some(new) => (
                        format!("Install {}", new.version),
                        format!("Zenlid {} is available.", new.version),
                    ),
                    None => ("Check for updates".into(), "Zenlid is up to date.".into()),
                };
                self.form.set(form::UPDATE, &button);
                self.form.set(form::MESSAGE, &message);
                self.release = release;
            }
            Outcome::Installing => {
                self.form.set(form::UPDATE, "Check for updates");
                self.form
                    .set(form::MESSAGE, "Installing. Zenlid restarts by itself.");
            }
            Outcome::Opened => self.form.set(form::MESSAGE, "Opened in Windows."),
        }
    }

    fn show_places(&mut self, places: Vec<Place>) {
        self.form.results(&places, self.page);
        self.places = places;
    }

    fn find_city(&mut self) {
        self.search = None;
        self.show_places(Vec::new());
        let query = if self.page == form::PRAYER {
            self.form.prayer_query()
        } else {
            self.form.query()
        };
        let Some(query) = query else {
            return self.touch(CLICK_DELAY_MS);
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let window = self.hwnd.0 as usize;
        let worker = thread::Builder::new()
            .name("city-search".into())
            .spawn(move || {
                let answer = http::get(SEARCH_HOST, &search_path(&query));
                if tx.send(answer.ok().and_then(|b| places(&b))).is_ok() {
                    // SAFETY: No data or pointers cross this message.
                    unsafe {
                        let _ = PostMessageW(Some(HWND(window as _)), FOUND, WPARAM(0), LPARAM(0));
                    }
                }
            });
        if worker.is_ok() {
            self.search = Some(rx);
            self.form.set(form::MESSAGE, "Searching for the city…");
        }
    }

    fn found_city(&mut self) {
        let Some(answer) = self.search.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        self.search = None;
        let message = match &answer {
            None if self.page == form::PRAYER => {
                "Open-Meteo.com cannot be reached. Try again later."
            }
            None => "Open-Meteo.com cannot be reached. Enter coordinates or try again.",
            Some(places) if places.is_empty() => "No city found. Check the spelling.",
            Some(_) => "Pick a city from the results.",
        };
        self.form.set(form::MESSAGE, message);
        self.show_places(answer.unwrap_or_default());
    }

    fn confirm(&self, question: &skin::Question<'_>) -> bool {
        let fonts = [form::HEADING, form::SETUP_AGENTS, form::MESSAGE];
        skin::ask(self.hwnd, fonts.map(|id| self.form.handle(id)), question)
    }

    fn may_connect(&self) -> bool {
        let found = |state| matches!(state, SetupState::Detected | SetupState::Installed);
        let agents = Host::ALL.into_iter().zip(self.links.into_iter().flatten());
        self.confirm(&skin::Question {
            title: "Connect your agents?",
            text: "",
            agents: agents
                .filter_map(|(host, state)| found(state).then_some(host))
                .collect(),
            points: &[
                "See what they do and when they need you",
                "Limits come from each agent’s own command",
                "Zenlid adds its hooks and keeps yours",
                "Prompts and permission decisions stay in the agent",
            ],
            yes: "Connect",
            no: "Not now",
            danger: false,
        })
    }

    fn may_disconnect(&self) -> bool {
        self.confirm(&skin::Question {
            title: "Remove Zenlid’s hooks?",
            text: "",
            agents: Vec::new(),
            points: &[
                "The notch no longer shows your agents",
                "Automatic setup turns off",
                "Hooks that are not from Zenlid stay",
            ],
            yes: "Remove hooks",
            no: "Keep them",
            danger: true,
        })
    }

    fn command(&mut self, id: i32) {
        if id == form::CLOSE {
            self.closing = true;
            return self.save();
        }
        if self.pending.is_some() {
            return;
        }
        match id {
            form::FIRST_PAGE..=form::ABOUT => {
                let leaving = matches!(self.page, form::CLAUDE | form::MORE) && id != self.page;
                if self.page != id {
                    let from = std::mem::replace(&mut self.page, id);
                    self.navigate(id);
                    self.form.refocus(from);
                }
                if self.writable() {
                    if id == form::CLAUDE {
                        self.inspect(false);
                    } else if id == form::MORE {
                        self.inspect_agents();
                    } else if leaving {
                        self.form.set(form::MESSAGE, "");
                    }
                }
            }
            form::BACK => {
                if let Some(up) = form::parent(self.page) {
                    self.command(up);
                }
            }
            form::KEYS_CLEAR => self.take_shortcut(None),
            form::RESULT..=form::LAST_RESULT => {
                if let Some(place) = self.places.get((id - form::RESULT) as usize) {
                    self.form.choose(Some(place.clone()));
                    self.form.prefer_city();
                    self.show_places(Vec::new());
                    self.touch(CLICK_DELAY_MS);
                }
            }
            form::PRAYER_RESULT..=form::LAST_PRAYER_RESULT => {
                let place = self.places.get((id - form::PRAYER_RESULT) as usize);
                if let Some(place) = place.cloned() {
                    self.form.choose_prayer_place(Some(place));
                    self.form.own_prayer_place();
                    self.form.set(form::MESSAGE, "");
                    self.show_places(Vec::new());
                    self.touch(CLICK_DELAY_MS);
                }
            }
            form::SETUP_AGENTS | form::REMOVE_AGENT_HOOKS if self.writable() => {
                let Some(cfg) = self.current.as_ref() else {
                    return;
                };
                if id == form::REMOVE_AGENT_HOOKS {
                    if self.may_disconnect() {
                        self.start(
                            Action::Setup(cfg.clone(), Setup::Remove),
                            "Removing Zenlid hooks…",
                        );
                    }
                } else if !cfg.agents.enabled {
                    self.form.set(
                        form::MESSAGE,
                        "Enable Agents and save before setting up hooks.",
                    );
                } else if cfg.agents.auto_setup || self.may_connect() {
                    self.start(
                        Action::Setup(cfg.clone(), Setup::Enable),
                        "Setting up agents…",
                    );
                }
            }
            // A dialog would miss the end of a save, and then nothing could be saved again.
            form::SOUND_CHOOSE | form::ADHAN_CHOOSE | form::SHOTS_CHOOSE
                if self.saving.is_some() => {}
            form::SOUND_CHOOSE => self.choose_sound(),
            form::SOUND_FILE if !self.form.has_sound_file() => self.choose_sound(),
            form::SOUND_PLAY => self.try_sound(),
            form::ADHAN_CHOOSE => self.choose_adhan(),
            form::ADHAN_PLAY => self.try_adhan(),
            form::ADHAN_CLEAR => {
                self.form.show_adhan(None);
                self.touch(CLICK_DELAY_MS);
            }
            form::SHOTS_CHOOSE => {
                if let Some(folder) = self.choose_folder() {
                    self.form.show_folder(Some(&folder));
                    self.touch(CLICK_DELAY_MS);
                }
            }
            form::SHOTS_RESET => {
                self.form.show_folder(None);
                self.touch(CLICK_DELAY_MS);
            }
            form::LOGS => self.start(Action::OpenLogs, "Opening logs…"),
            form::RELEASES => self.start(Action::Releases, "Opening GitHub…"),
            form::WEBSITE => self.start(Action::Website, "Opening the website…"),
            form::UPDATE => match self.release.take() {
                Some(release) => self.start(Action::Install(release), "Downloading the update…"),
                None => self.start(Action::Check, "Looking for a new version…"),
            },
            form::SCALE_RESET | form::OFFSET_RESET => {
                let slider = if id == form::SCALE_RESET {
                    form::SCALE
                } else {
                    form::OFFSET
                };
                self.form.reset(slider);
                self.slid(slider, true);
            }
            form::TOUR => {
                if !actions::show_tour() {
                    self.form.set(form::MESSAGE, "Start Zenlid first.");
                }
            }
            form::GUIDE => self.start(Action::InstallGuide, "Opening the Claude Code guide…"),
            form::CHECK if self.writable() => self.inspect(true),
            _ if self.undo_read_only() => {}
            _ => {
                self.form.mirror(id);
                if (form::TINT..=form::LAST_TINT).contains(&id)
                    || (form::THEME..=form::LAST_THEME).contains(&id)
                {
                    let from = self.form.center(id);
                    let stay = if skin::animations_enabled() {
                        stage::wash(self.hwnd, from, || self.recolor())
                    } else {
                        self.recolor();
                        None
                    };
                    self.keep_cover(stay);
                }
                self.touch(CLICK_DELAY_MS);
            }
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: Win32 supplies the documented handles and temporary data for each message.
    // Pointer parameters are used only within this call and never stored or sent to workers.
    unsafe {
        match msg {
            WM_ERASEBKGND => {
                skin::background(HDC(w.0 as _));
                return LRESULT(1);
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let brush = skin::control(
                    HDC(w.0 as _),
                    HWND(l.0 as _),
                    matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX),
                );
                return LRESULT(brush.0 as isize);
            }
            WM_DRAWITEM if l.0 != 0 => {
                skin::button(&*(l.0 as *const DRAWITEMSTRUCT));
                return LRESULT(1);
            }
            WM_DPICHANGED | WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
                if msg == WM_DPICHANGED && l.0 != 0 {
                    let rect = &*(l.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                let _ = PostMessageW(Some(hwnd), LAYOUT, WPARAM(0), LPARAM(0));
            }
            WM_NCCALCSIZE if w.0 != 0 => {
                // The page fills the whole window, so there is no title bar above it.
                return LRESULT(0);
            }
            WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, w, LPARAM(-1)),
            WM_NCHITTEST => {
                let mut at = RECT::default();
                let _ = GetWindowRect(hwnd, &mut at);
                let y = i32::from((l.0 >> 16) as i16) - at.top;
                let caption = y < skin::px(form::CAPTION);
                return LRESULT(if caption { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_COMMAND if matches!((w.0 >> 16) as u32, EN_SETFOCUS | EN_KILLFOCUS) => {
                skin::field_focus(hwnd);
                if (w.0 >> 16) as u32 == EN_KILLFOCUS {
                    SetTimer(Some(hwnd), SAVE_TIMER, CLICK_DELAY_MS, None);
                }
            }
            WM_COMMAND
                if (w.0 >> 16) as u32 == EN_CHANGE
                    && matches!((w.0 & 0xffff) as i32, form::CITY | form::PRAYER_CITY) =>
            {
                SetTimer(Some(hwnd), SEARCH_TIMER, SEARCH_DELAY_MS, None);
            }
            WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => {
                SetTimer(Some(hwnd), SAVE_TIMER, TYPING_DELAY_MS, None);
            }
            WM_COMMAND if w.0 >> 16 != BN_CLICKED as usize => return LRESULT(0),
            WM_COMMAND | WM_CLOSE | WM_TIMER | WM_HSCROLL | COMPLETED | LAYOUT | FOUND | SAVED
            | FRAME | READY | PRESSED | MOVE_TAB => {
                if msg == WM_TIMER && w.0 == SEARCH_TIMER {
                    let _ = KillTimer(Some(hwnd), SEARCH_TIMER);
                }
                UI.with(|slot| {
                    let Ok(mut state) = slot.try_borrow_mut() else {
                        return;
                    };
                    let Some(ui) = state.as_mut() else { return };
                    match msg {
                        COMPLETED => ui.completed(),
                        WM_TIMER if w.0 == PAGE_TIMER => ui.page_arrived(),
                        FRAME => ui.frame(),
                        READY => stage::prepare(),
                        PRESSED => ui.press(w.0 as u16),
                        WM_TIMER if w.0 == SAVE_TIMER => ui.save(),
                        WM_TIMER => ui.find_city(),
                        SAVED => ui.saved(),
                        FOUND => ui.found_city(),
                        WM_HSCROLL => {
                            let id = GetDlgCtrlID(HWND(l.0 as _));
                            ui.slid(id, (w.0 & 0xffff) as u32 == TB_ENDTRACK);
                        }
                        MOVE_TAB => ui.move_tab((w.0 & 0xffff) as i32, w.0 >> 16, l.0 as i32),
                        LAYOUT => {
                            if let Err(error) = ui.fonts.layout(hwnd, &ui.form, false) {
                                ui.form.set(form::MESSAGE, &error.to_string());
                            }
                        }
                        WM_CLOSE => ui.command(form::CLOSE),
                        _ => ui.command((w.0 & 0xffff) as i32),
                    }
                });
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
        LRESULT(0)
    }
}

pub fn run() -> Result<()> {
    // SAFETY: DPI mode is selected before any HWND is created. The registered procedure stays
    // live for the process, and this thread owns the window, controls and message queue.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        // The tour in the notch opens one of its topics.
        let page = std::env::args()
            .nth(1)
            .and_then(|page| match page.as_str() {
                "tabs" => Some(form::TABS),
                "setup" => Some(form::MORE),
                "look" => Some(form::LOOK),
                "control" => Some(form::CONTROL),
                _ => None,
            });
        if let Ok(existing) = FindWindowW(CLASS, TITLE) {
            if IsIconic(existing).as_bool() {
                let _ = ShowWindow(existing, SW_RESTORE);
            }
            let _ = SetForegroundWindow(existing);
            if let Some(page) = page {
                let _ = PostMessageW(Some(existing), WM_COMMAND, WPARAM(page as usize), LPARAM(0));
            }
            return Ok(());
        }
        let _graphics = canvas::Session::start()?;
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        })
        .ok()?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpfnWndProc: Some(window_proc),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            // Controls appear together with the background instead of one by one.
            WS_EX_COMPOSITED,
            CLASS,
            TITLE,
            skin::style(),
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            form::SIZE.0,
            form::SIZE.1,
            None,
            None,
            Some(instance),
            None,
        )?;
        skin::window_icon(hwnd);
        // A click needs no focus frame. The first Tab press brings it back.
        let hide = UIS_SET | UISF_HIDEFOCUS << 16;
        SendMessageW(hwnd, WM_CHANGEUISTATE, Some(WPARAM(hide as usize)), None);
        skin::load_font()?;
        let form = Form::new(hwnd)?;
        let mut fonts = skin::Fonts::default();
        fonts.layout(hwnd, &form, true)?;
        form.page(form::GENERAL);
        let first = form.handle(form::GENERAL);
        let mut ui = Settings {
            hwnd,
            form,
            fonts,
            page: form::GENERAL,
            current: None,
            startup: None,
            links: None,
            pending: None,
            saving: None,
            unsaved: false,
            closing: false,
            trial: Tone::Attention,
            search: None,
            held: None,
            places: Vec::new(),
            release: None,
            framed: Cell::new(Instant::now()),
        };
        ui.start(Action::Load, "Loading settings…");
        UI.with(|slot| slot.replace(Some(ui)));
        if skin::animations_enabled() {
            skin::glide(hwnd, true);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        // Show focus outlines from the start only when the keyboard opened this window.
        SendMessageW(
            hwnd,
            WM_CHANGEUISTATE,
            Some(WPARAM(UIS_INITIALIZE as usize)),
            None,
        );
        let _ = SetFocus(Some(first));
        let _ = PostMessageW(Some(hwnd), READY, WPARAM(0), LPARAM(0));
        if let Some(page) = page {
            let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(page as usize), LPARAM(0));
        }
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err(Error::from_thread()),
                0 => {
                    stage::close();
                    break;
                }
                _ => {}
            }
            if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_RETURN.0 as usize {
                let focus = GetFocus();
                let id = GetDlgCtrlID(focus);
                if matches!(
                    id,
                    form::FIRST_PAGE
                        ..=form::ABOUT
                            | form::SOUND_PLAY..=form::SOUND_CHOOSE
                            | form::ADHAN_PLAY..=form::ADHAN_CLEAR
                            | form::SHOTS_CHOOSE..=form::SHOTS_RESET
                            | form::CLOSE
                            | form::BACK
                            | form::KEYS_CLEAR
                            | form::SETUP_AGENTS
                            | form::REMOVE_AGENT_HOOKS
                            | form::CHECK
                            | form::GUIDE
                            | form::LOGS
                            | form::RELEASES
                            | form::WEBSITE
                            | form::UPDATE
                            | form::TOUR
                            | form::SCALE_RESET
                            | form::OFFSET_RESET
                            | form::RESULT..=form::LAST_RESULT
                            | form::PRAYER_RESULT..=form::LAST_PRAYER_RESULT
                ) {
                    SendMessageW(focus, BM_CLICK, None, None);
                    continue;
                }
                if let Some(page) = form::tab_page(id) {
                    let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(page as usize), LPARAM(0));
                    continue;
                }
            }
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        UI.with(|slot| slot.take());
    }
    Ok(())
}
