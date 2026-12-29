mod canvas;
mod form;
mod skin;

use crate::actions::{self, Action, Outcome};
use form::Form;
use std::{
    cell::RefCell,
    io,
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::HDC,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::DRAWITEMSTRUCT,
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_RETURN},
            WindowsAndMessaging::*,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};
use zenlid_core::{
    agents::Host,
    config::Config,
    weather::{Place, SEARCH_HOST, places, search_path},
};
use zenlid_hook::http;

const CLASS: PCWSTR = w!("Zenlid.Settings");
const TITLE: PCWSTR = w!("Zenlid Settings");
const COMPLETED: u32 = WM_APP + 1;
const LAYOUT: u32 = WM_APP + 2;
const FOUND: u32 = WM_APP + 3;
const SEARCH_TIMER: usize = 1;
const PAGE_TIMER: usize = 2;
const SEARCH_DELAY_MS: u32 = 300;
const PAGE_SLIDE_DIP: i32 = 18;
const PAGE_SLIDE_MS: u64 = 180;

fn page_slide_offset(elapsed: Duration) -> i32 {
    let progress = (elapsed.as_secs_f32() * 1000.0 / PAGE_SLIDE_MS as f32).clamp(0.0, 1.0);
    (PAGE_SLIDE_DIP as f32 * (1.0 - progress).powi(3)).round() as i32
}

// State never leaves the owning GUI thread. Native control callbacks can be reentrant.
thread_local! { static UI: RefCell<Option<Settings>> = const { RefCell::new(None) }; }

struct Settings {
    hwnd: HWND,
    form: Form,
    fonts: skin::Fonts,
    page: i32,
    page_motion: Option<(i32, Instant)>,
    current: Option<Box<Config>>,
    startup: Option<bool>,
    pending: Option<Receiver<io::Result<Outcome>>>,
    /// The latest city search. A newer one replaces it.
    search: Option<Receiver<Option<Vec<Place>>>>,
    places: Vec<Place>,
}

impl Settings {
    fn writable(&self) -> bool {
        self.current.as_ref().is_some_and(|cfg| !cfg.read_only())
    }

    fn navigate(&mut self, page: i32) {
        if let Some((previous, _)) = self.page_motion.take() {
            // SAFETY: This timer belongs to the live Settings window on this thread.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), PAGE_TIMER);
            }
            self.form.page_offset(previous, 0);
        }
        let animate = skin::animations_enabled();
        self.form
            .page_at(page, if animate { PAGE_SLIDE_DIP } else { 0 });
        if animate {
            // SAFETY: This timer posts to our live window and has no callback.
            if unsafe { SetTimer(Some(self.hwnd), PAGE_TIMER, 16, None) } != 0 {
                self.page_motion = Some((page, Instant::now()));
            } else {
                self.form.page_offset(page, 0);
            }
        }
    }

    fn page_frame(&mut self) {
        let Some((page, started)) = self.page_motion else {
            return;
        };
        let offset = page_slide_offset(started.elapsed());
        self.form.page_offset(page, offset);
        if offset == 0 {
            self.page_motion = None;
            // SAFETY: This timer belongs to the live Settings window on this thread.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), PAGE_TIMER);
            }
        }
    }

    fn start(&mut self, action: Action, progress: &str) {
        let (tx, rx) = mpsc::sync_channel(1);
        let window = self.hwnd.0 as usize;
        let worker = thread::Builder::new()
            .name("settings-io".into())
            .spawn(move || {
                if tx.send(action.execute()).is_ok() {
                    // SAFETY: No data or pointers cross this message. Close waits for the pending reply.
                    unsafe {
                        let _ =
                            PostMessageW(Some(HWND(window as _)), COMPLETED, WPARAM(0), LPARAM(0));
                    }
                }
            });
        match worker {
            Ok(_) => {
                self.pending = Some(rx);
                self.form
                    .enable(self.writable(), self.startup.is_some(), true);
                self.form.set(form::MESSAGE, progress);
            }
            Err(error) => self.error(&error),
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
            Err(invalid) => self.page = self.form.invalid(invalid),
        }
    }

    fn completed(&mut self) {
        let Some(rx) = &self.pending else { return };
        let Ok(result) = rx.try_recv() else { return };
        self.pending = None;
        match result {
            Err(error) => self.error(&error),
            Ok(Outcome::Loaded(cfg, startup, icon)) => {
                skin::set_claude_icon(self.form.handle(form::CLAUDE), icon);
                self.startup = startup.as_ref().ok().copied();
                self.form.load(&cfg, self.startup);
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
                } else {
                    self.form.set(
                        form::MESSAGE,
                        "Save applies changes to the notch without restarting.",
                    );
                }
                self.current = Some(cfg);
                if self.page == form::CLAUDE && self.writable() {
                    self.inspect(false);
                }
            }
            Ok(Outcome::Saved(cfg, startup)) => {
                self.startup = startup.or(self.startup);
                let reconnect = self.current.as_ref().is_some_and(|old| {
                    old.claude.statusline_fallback != cfg.claude.statusline_fallback
                });
                self.current = Some(cfg);
                if reconnect {
                    self.form.set(
                        form::MESSAGE,
                        "Saved. Use Disconnect, then Connect to change the installed status line.",
                    );
                } else if self.page == form::CLAUDE {
                    self.inspect(false);
                } else {
                    self.form.set(form::MESSAGE, "Settings saved.");
                }
            }
            Ok(Outcome::Inspected(info)) => {
                self.form.set(form::PATH, &info.path);
                self.form
                    .set(form::VERSION, &format!("Version: {}", info.version));
                self.form.set(form::HOOKS, &info.hooks);
                self.form.set(form::RECENT, &info.recent);
                self.form.set(
                    form::MESSAGE,
                    if info.found {
                        "Check version runs claude.exe --version. Save changes before connecting."
                    } else {
                        "Claude Code not found. Set its path or open the install guide."
                    },
                );
            }
            Ok(Outcome::HooksChanged) => {
                let cli = self
                    .current
                    .as_ref()
                    .and_then(|cfg| cfg.claude.cli_path.clone());
                self.start(
                    Action::Inspect {
                        cli,
                        check_version: false,
                    },
                    "Refreshing hook status…",
                );
            }
            Ok(Outcome::Links(states, changed)) => {
                self.form.links(states);
                let message = match changed {
                    Some((Host::Codex, true)) => "Connected. Run /hooks in Codex and trust Zenlid.",
                    Some((_, true)) => "Connected. New sessions appear in the notch.",
                    Some((_, false)) => "Disconnected.",
                    None => "Each agent only reports after you connect it.",
                };
                self.form.set(form::MESSAGE, message);
            }
            Ok(Outcome::Opened) => self.form.set(form::MESSAGE, "Opened in Windows."),
        }
        self.form.enable(
            self.writable(),
            self.startup.is_some(),
            self.pending.is_some(),
        );
    }

    fn show_places(&mut self, places: Vec<Place>) {
        self.form.results(&places, self.page == form::WEATHER);
        self.places = places;
    }

    fn find_city(&mut self) {
        self.search = None;
        self.show_places(Vec::new());
        let Some(query) = self.form.query() else {
            return;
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
            None => "Open-Meteo.com cannot be reached. Enter coordinates or try again.",
            Some(places) if places.is_empty() => "No city found. Check the spelling.",
            Some(_) => "Pick a city from the results.",
        };
        self.form.set(form::MESSAGE, message);
        self.show_places(answer.unwrap_or_default());
    }

    fn confirm(&self, question: &str) -> bool {
        // SAFETY: This owner and both strings remain valid for the synchronous dialog.
        unsafe {
            MessageBoxW(
                Some(self.hwnd),
                &HSTRING::from(question),
                TITLE,
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
            ) == IDYES
        }
    }

    fn discard(&self) -> bool {
        let Some(original) = self.current.as_deref().filter(|cfg| !cfg.read_only()) else {
            return true;
        };
        (self.form.startup_change(self.startup).is_none()
            && self
                .form
                .draft(original, self.startup)
                .is_ok_and(|draft| &draft == original))
            || self.confirm("Discard unsaved changes?")
    }

    fn command(&mut self, id: i32) {
        if self.pending.is_some() {
            return;
        }
        match id {
            id if id == IDCANCEL.0 => {
                if self.discard() {
                    // SAFETY: This is our top-level window on its creating thread, with no operation pending.
                    unsafe { let _ = DestroyWindow(self.hwnd); }
                }
            }
            form::MORE..=form::ABOUT => {
                let leaving = matches!(self.page, form::CLAUDE | form::MORE) && id != self.page;
                if self.page != id {
                    self.page = id;
                    self.navigate(id);
                }
                if self.writable() {
                    if id == form::CLAUDE {
                        self.inspect(false);
                    } else if id == form::MORE {
                        self.start(Action::Links, "Checking the agents…");
                    } else if leaving {
                        self.form.set(form::MESSAGE, "Save applies changes to the notch without restarting.");
                    }
                }
            }
            form::RESULT..=form::LAST_RESULT => {
                if let Some(place) = self.places.get((id - form::RESULT) as usize) {
                    self.form.choose(Some(place.clone()));
                    self.form.prefer_city();
                    self.show_places(Vec::new());
                    self.form.set(form::MESSAGE, "Save applies changes to the notch without restarting.");
                }
            }
            form::LINK..=form::LAST_LINK if self.writable() => {
                let host = Host::OTHERS[(id - form::LINK) as usize];
                let name = host.name();
                if self.form.is_linked(id) {
                    if self.confirm(&format!("Remove Zenlid from {name}?")) {
                        self.start(Action::Link(host, false), "Disconnecting…");
                    }
                } else if !self.current.as_ref().is_some_and(|cfg| cfg.agents.enabled) {
                    self.form.set(form::MESSAGE, "Show Agents in the notch, then save before connecting.");
                } else {
                    let what = if host == Host::Omp { "extension" } else { "hooks" };
                    if self.confirm(&format!("Install Zenlid’s passive {what} for {name}?\n\nZenlid learns when a session starts, waits or ends, and the name of its folder. It cannot answer or change anything.")) {
                        self.start(Action::Link(host, true), "Connecting…");
                    }
                }
            }
            form::UP..=form::LAST_DOWN => self.form.move_tab(id),
            form::RELOAD if self.discard() => self.start(Action::Load, "Reloading settings…"),
            form::LOGS => self.start(Action::OpenLogs, "Opening logs…"),
            form::RELEASES => self.start(Action::Releases, "Opening GitHub…"),
            form::GUIDE => self.start(Action::InstallGuide, "Opening the Claude Code guide…"),
            form::CHECK if self.writable() => self.inspect(true),
            form::SAVE | form::CONNECT if self.writable() => {
                let Some(original) = self.current.as_deref() else { return };
                let draft = match self.form.draft(original, self.startup) {
                    Ok(draft) => draft,
                    Err(invalid) => { self.page = self.form.invalid(invalid); return }
                };
                let startup_change = self.form.startup_change(self.startup);
                if id == form::SAVE {
                    self.start(Action::Save { previous: Box::new(original.clone()), draft: Box::new(draft), startup_change }, "Saving settings…");
                } else if &draft != original || startup_change.is_some() {
                    self.form.set(form::MESSAGE, "Save changes before connecting Claude Code.");
                } else if !draft.agents.enabled || !draft.claude.enabled {
                    self.form.set(form::MESSAGE, "Enable Agents and Claude Code, then save before connecting.");
                } else {
                    let extra = if draft.claude.statusline_fallback { " and the status line fallback" } else { "" };
                    if self.confirm(&format!("Install Zenlid’s passive hooks{extra} in the current Claude Code profile?\n\nZenlid reads local token statistics. Checking usage can cause the Claude CLI to contact Claude services. Permissions stay in Claude Code.")) {
                        self.start(Action::Connect { cli: draft.claude.cli_path, fallback: draft.claude.statusline_fallback }, "Connecting Claude Code…");
                    }
                }
            }
            form::DISCONNECT if self.writable() && self.confirm("Remove Zenlid’s hooks and status line from the current Claude Code profile?") => {
                self.start(Action::Disconnect, "Disconnecting Claude Code…");
            }
            _ => {
                self.form.mirror(id);
                if id == form::OUTLINE {
                    // SAFETY: The parent window is live on this UI thread.
                    unsafe {
                        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(
                            Some(self.hwnd),
                            None,
                            true,
                        );
                    }
                }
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
                let outline = UI.with(|slot| {
                    slot.try_borrow()
                        .ok()
                        .and_then(|state| state.as_ref().map(|ui| ui.form.outline()))
                        .unwrap_or(true)
                });
                skin::background(HDC(w.0 as _), outline);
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
            WM_COMMAND if matches!((w.0 >> 16) as u32, EN_SETFOCUS | EN_KILLFOCUS) => {
                skin::field_focus(hwnd);
            }
            WM_COMMAND
                if (w.0 >> 16) as u32 == EN_CHANGE && (w.0 & 0xffff) as i32 == form::CITY =>
            {
                SetTimer(Some(hwnd), SEARCH_TIMER, SEARCH_DELAY_MS, None);
            }
            WM_COMMAND if w.0 >> 16 != BN_CLICKED as usize => return LRESULT(0),
            WM_COMMAND | WM_CLOSE | WM_TIMER | COMPLETED | LAYOUT | FOUND => {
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
                        WM_TIMER if w.0 == PAGE_TIMER => ui.page_frame(),
                        WM_TIMER => ui.find_city(),
                        FOUND => ui.found_city(),
                        LAYOUT => {
                            if let Err(error) = ui.fonts.layout(hwnd, &ui.form, false) {
                                ui.form.set(form::MESSAGE, &error.to_string());
                            }
                        }
                        WM_CLOSE => ui.command(IDCANCEL.0),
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
        if let Ok(existing) = FindWindowW(CLASS, TITLE) {
            if IsIconic(existing).as_bool() {
                let _ = ShowWindow(existing, SW_RESTORE);
            }
            let _ = SetForegroundWindow(existing);
            return Ok(());
        }
        let _graphics = canvas::Session::start()?;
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
            pending: None,
            search: None,
            page_motion: None,
            places: Vec::new(),
        };
        ui.start(Action::Load, "Loading settings…");
        UI.with(|slot| slot.replace(Some(ui)));
        if !skin::animations_enabled() || AnimateWindow(hwnd, 220, AW_CENTER | AW_ACTIVATE).is_err()
        {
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
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err(Error::from_thread()),
                0 => break,
                _ => {}
            }
            if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_RETURN.0 as usize {
                let focus = GetFocus();
                let id = GetDlgCtrlID(focus);
                if matches!(
                    id,
                    form::MORE
                        ..=form::ABOUT
                            | form::UP..=form::LAST_DOWN
                            | form::LINK..=form::LAST_LINK
                            | form::SAVE
                            | form::RELOAD
                            | form::CONNECT
                            | form::DISCONNECT
                            | form::CHECK
                            | form::GUIDE
                            | form::LOGS
                            | form::RELEASES
                            | form::RESULT..=form::LAST_RESULT
                ) {
                    SendMessageW(focus, BM_CLICK, None, None);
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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_page_slide_starts_offset_and_settles() {
        assert_eq!(page_slide_offset(Duration::ZERO), PAGE_SLIDE_DIP);
        assert!(page_slide_offset(Duration::from_millis(60)) < PAGE_SLIDE_DIP);
        assert!(
            page_slide_offset(Duration::from_millis(60))
                > page_slide_offset(Duration::from_millis(120))
        );
        assert_eq!(page_slide_offset(Duration::from_millis(PAGE_SLIDE_MS)), 0);
    }
}
