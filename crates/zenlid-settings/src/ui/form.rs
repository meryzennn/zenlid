//! Native controls retain Windows keyboard navigation, focus indicators and accessibility roles.

use std::path::Path;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::{
            Controls::EM_SETLIMITTEXT,
            Input::KeyboardAndMouse::{EnableWindow, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, Result, w},
};
use zenlid_core::config::Config;

pub const GENERAL: i32 = 10;
pub const AGENTS: i32 = 11;
pub const CLAUDE: i32 = 12;
pub const ALERTS: i32 = 13;
pub const DISPLAY: i32 = 14;
pub const MUSIC: i32 = 15;
pub const ABOUT: i32 = 16;
pub const BRAND: i32 = 20;
pub const HEADING: i32 = 21;
pub const MESSAGE: i32 = 22;
pub const SAVE: i32 = 23;
pub const RELOAD: i32 = 24;
pub const STARTUP: i32 = 30;
const FULLSCREEN: i32 = 31;
const SOUNDS: i32 = 32;
const SHOW_AGENTS: i32 = 33;
const ROTATE: i32 = 34;
const PROJECTS: i32 = 35;
const DWELL: i32 = 36;
const TRANSITION: i32 = 37;
const MODULE: i32 = 38;
const COST: i32 = 39;
const METER: i32 = 40;
const CLI: i32 = 41;
const FALLBACK: i32 = 42;
pub const PATH: i32 = 43;
pub const VERSION: i32 = 44;
pub const HOOKS: i32 = 45;
pub const RECENT: i32 = 46;
pub const CONNECT: i32 = 47;
pub const DISCONNECT: i32 = 48;
pub const CHECK: i32 = 49;
pub const GUIDE: i32 = 50;
const PERMISSION: i32 = 51;
const DONE: i32 = 52;
const FAILED: i32 = 53;
const LIMIT: i32 = 54;
const RESET: i32 = 55;
const MINIMUM: i32 = 56;
const THRESHOLDS: i32 = 57;
const SCALE: i32 = 58;
const OFFSET: i32 = 59;
const AUDIO: i32 = 60;
const ARTWORK: i32 = 61;
const IGNORE: i32 = 62;
pub const LOGS: i32 = 63;
pub const RELEASES: i32 = 64;

const METERS: [(&str, &str); 3] = [
    ("five_hour", "Five-hour limit"),
    ("weekly", "Weekly limit"),
    ("status", "Session status"),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Label,
    Button,
    Toggle,
    Edit,
    List,
    Readout,
    Choice,
}
use Kind::*;

type Spec = (i32, i32, Kind, [i32; 4], &'static str);
// Order is also the native tab order. A zero page denotes persistent window chrome.
const CONTROLS: &[Spec] = &[
    (0, BRAND, Label, [24, 18, 130, 34], "Zenlid"),
    (0, GENERAL, Button, [12, 68, 140, 36], "General"),
    (0, AGENTS, Button, [12, 110, 140, 36], "Agents"),
    (0, CLAUDE, Button, [12, 152, 140, 36], "    Claude Code"),
    (0, ALERTS, Button, [12, 194, 140, 36], "    Alerts"),
    (0, DISPLAY, Button, [12, 236, 140, 36], "Display"),
    (0, MUSIC, Button, [12, 278, 140, 36], "Music"),
    (0, ABOUT, Button, [12, 320, 140, 36], "About"),
    (0, HEADING, Label, [188, 16, 460, 36], "General"),
    (
        GENERAL,
        STARTUP,
        Toggle,
        [204, 78, 446, 32],
        "Start Zenlid when I sign in to Windows",
    ),
    (
        GENERAL,
        0,
        Label,
        [222, 112, 416, 42],
        "Applies to this Windows account only.",
    ),
    (
        GENERAL,
        FULLSCREEN,
        Toggle,
        [204, 160, 446, 32],
        "Hide in full screen",
    ),
    (
        GENERAL,
        0,
        Label,
        [222, 194, 416, 42],
        "Only when an app fills the primary monitor.",
    ),
    (
        GENERAL,
        SOUNDS,
        Toggle,
        [204, 244, 446, 32],
        "Play notification sounds",
    ),
    (GENERAL, 0, Label, [204, 322, 440, 40], "Language: English"),
    (
        AGENTS,
        SHOW_AGENTS,
        Toggle,
        [204, 70, 438, 28],
        "Show Agents in the notch",
    ),
    (
        AGENTS,
        MODULE,
        Toggle,
        [204, 104, 438, 28],
        "Enable Claude Code sessions, usage and limits",
    ),
    (
        AGENTS,
        0,
        Label,
        [222, 135, 414, 44],
        "Use Claude Code in the sidebar to connect. Pin a session in the notch to keep its card visible.",
    ),
    (
        AGENTS,
        PROJECTS,
        Toggle,
        [204, 181, 438, 28],
        "Show project names instead of aliases",
    ),
    (
        AGENTS,
        COST,
        Toggle,
        [204, 215, 438, 28],
        "Show estimated API cost",
    ),
    (
        AGENTS,
        ROTATE,
        Toggle,
        [204, 249, 438, 28],
        "Rotate active cards when Windows animations are on",
    ),
    (
        AGENTS,
        0,
        Label,
        [204, 292, 292, 24],
        "Time on each card (2000–10000 ms)",
    ),
    (AGENTS, DWELL, Edit, [508, 288, 130, 27], ""),
    (
        AGENTS,
        0,
        Label,
        [204, 329, 292, 24],
        "Transition (150–600 ms)",
    ),
    (AGENTS, TRANSITION, Edit, [508, 325, 130, 27], ""),
    (
        AGENTS,
        0,
        Label,
        [204, 366, 218, 24],
        "Right side of the notch",
    ),
    (AGENTS, METER, Choice, [446, 362, 192, 128], ""),
    (
        CLAUDE,
        0,
        Label,
        [204, 70, 436, 24],
        "Path to claude.exe (blank for automatic detection)",
    ),
    (CLAUDE, CLI, Edit, [204, 94, 434, 27], ""),
    (
        CLAUDE,
        FALLBACK,
        Toggle,
        [204, 127, 438, 28],
        "Use the status line as a fallback on Connect",
    ),
    (CLAUDE, CONNECT, Button, [204, 163, 122, 34], "Connect"),
    (
        CLAUDE,
        DISCONNECT,
        Button,
        [334, 163, 140, 34],
        "Disconnect",
    ),
    (CLAUDE, GUIDE, Button, [482, 163, 156, 34], "Install guide"),
    (
        CLAUDE,
        HOOKS,
        Label,
        [204, 210, 436, 24],
        "Hooks not checked",
    ),
    (CLAUDE, 0, Label, [204, 242, 88, 22], "Detected"),
    (CLAUDE, PATH, Readout, [298, 238, 340, 26], ""),
    (
        CLAUDE,
        VERSION,
        Label,
        [204, 277, 260, 44],
        "Version not checked",
    ),
    (CLAUDE, CHECK, Button, [474, 272, 164, 34], "Check version"),
    (CLAUDE, RECENT, Label, [204, 324, 438, 68], ""),
    (
        ALERTS,
        PERMISSION,
        Toggle,
        [204, 74, 438, 30],
        "Permission requested (respond in Claude Code)",
    ),
    (ALERTS, DONE, Toggle, [204, 116, 438, 30], "Work completed"),
    (
        ALERTS,
        0,
        Label,
        [222, 163, 278, 24],
        "Minimum work time (seconds)",
    ),
    (ALERTS, MINIMUM, Edit, [508, 159, 130, 27], ""),
    (ALERTS, FAILED, Toggle, [204, 199, 438, 30], "Work failed"),
    (
        ALERTS,
        LIMIT,
        Toggle,
        [204, 241, 438, 30],
        "Limit threshold reached",
    ),
    (
        ALERTS,
        0,
        Label,
        [222, 288, 214, 24],
        "Percent used (1–100)",
    ),
    (ALERTS, THRESHOLDS, Edit, [446, 284, 192, 27], ""),
    (
        ALERTS,
        0,
        Label,
        [222, 316, 416, 24],
        "Use increasing percentages, for example 70, 90.",
    ),
    (
        ALERTS,
        RESET,
        Toggle,
        [204, 352, 438, 30],
        "Limit reset confirmed",
    ),
    (
        DISPLAY,
        0,
        Label,
        [204, 82, 434, 25],
        "Monitor: Windows primary display",
    ),
    (
        DISPLAY,
        0,
        Label,
        [204, 118, 432, 56],
        "The notch follows your primary display when it changes. It stays centered at the top.",
    ),
    (
        DISPLAY,
        0,
        Label,
        [204, 192, 292, 24],
        "Notch size (100–150%)",
    ),
    (DISPLAY, SCALE, Edit, [508, 188, 130, 27], ""),
    (
        DISPLAY,
        0,
        Label,
        [204, 248, 292, 24],
        "Distance from the top (0–120 DIP)",
    ),
    (DISPLAY, OFFSET, Edit, [508, 244, 130, 27], ""),
    (
        DISPLAY,
        0,
        Label,
        [204, 324, 432, 54],
        "Save to apply the new position immediately. Set the distance to 0 to return to the top edge.",
    ),
    (
        MUSIC,
        AUDIO,
        Toggle,
        [204, 76, 438, 32],
        "Show Music and enable playback controls",
    ),
    (
        MUSIC,
        ARTWORK,
        Toggle,
        [204, 122, 438, 32],
        "Show album artwork from the current player",
    ),
    (
        MUSIC,
        0,
        Label,
        [204, 180, 434, 26],
        "Ignored apps (one app name or ID per line)",
    ),
    (MUSIC, IGNORE, List, [204, 209, 434, 166], ""),
    (
        ABOUT,
        0,
        Label,
        [204, 80, 432, 54],
        concat!(
            "Zenlid for Windows   ·   ",
            env!("CARGO_PKG_VERSION"),
            "\r\nLicense not yet selected."
        ),
    ),
    (
        ABOUT,
        0,
        Label,
        [204, 153, 432, 78],
        "Claude Code supplies session events and usage limits. Token counts come from local logs. API cost estimates use Anthropic's published rates.",
    ),
    (
        ABOUT,
        0,
        Label,
        [204, 245, 432, 60],
        "Windows supplies media controls and artwork. Zenlid does not send diagnostics automatically.",
    ),
    (
        ABOUT,
        RELEASES,
        Button,
        [204, 327, 208, 36],
        "Updates on GitHub",
    ),
    (ABOUT, LOGS, Button, [426, 327, 212, 36], "Open logs folder"),
    (0, MESSAGE, Label, [188, 414, 464, 48], "Loading settings…"),
    (0, RELOAD, Button, [390, 468, 122, 34], "Reload"),
    (0, SAVE, Button, [522, 468, 132, 34], "Save"),
];

pub struct Form {
    controls: Vec<HWND>,
}

pub type Invalid = (i32, String);

impl Form {
    pub fn new(parent: HWND) -> Result<Self> {
        let mut controls = Vec::with_capacity(CONTROLS.len());
        for &(_, id, kind, _, title) in CONTROLS {
            let (class, flags) = match kind {
                // SS_NOPREFIX keeps ampersands in diagnostic strings literal.
                Label => (w!("STATIC"), WINDOW_STYLE(0x80)),
                Button => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32)),
                Toggle => (
                    w!("BUTTON"),
                    WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                ),
                Choice => (
                    w!("COMBOBOX"),
                    WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                ),
                Edit | Readout | List => {
                    let flags = match kind {
                        List => ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
                        Readout => ES_AUTOHSCROLL | ES_READONLY,
                        _ => ES_AUTOHSCROLL,
                    };
                    let scroll = if kind == List {
                        WS_VSCROLL
                    } else {
                        WINDOW_STYLE::default()
                    };
                    (
                        w!("EDIT"),
                        WS_TABSTOP | WS_BORDER | scroll | WINDOW_STYLE(flags as u32),
                    )
                }
            };
            // SAFETY: Built-in classes copy the title. The parent owns the children; HMENU is a child ID.
            let hwnd = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    class,
                    &HSTRING::from(title),
                    WS_CHILD | flags,
                    0,
                    0,
                    0,
                    0,
                    Some(parent),
                    Some(HMENU(id as usize as _)),
                    None,
                    None,
                )?
            };
            if kind == Choice {
                for (_, label) in METERS {
                    let item = HSTRING::from(label);
                    send(hwnd, CB_ADDSTRING, 0, item.as_ptr() as isize);
                }
            } else if kind == List {
                send(hwnd, EM_SETLIMITTEXT, 2 * 1024 * 1024, 0);
            }
            controls.push(hwnd);
        }
        Ok(Self { controls })
    }

    pub fn widgets(&self) -> impl Iterator<Item = (HWND, i32, i32, Kind, [i32; 4])> + '_ {
        CONTROLS
            .iter()
            .zip(&self.controls)
            .map(|(&(page, id, kind, rect, _), &hwnd)| (hwnd, page, id, kind, rect))
    }

    pub fn handle(&self, id: i32) -> HWND {
        self.controls[CONTROLS
            .iter()
            .position(|c| c.1 == id)
            .expect("control ID belongs to the settings form")]
    }

    pub fn page(&self, selected: i32) {
        for (hwnd, page, id, _, _) in self.widgets() {
            // SAFETY: Each control belongs to this UI thread. USERDATA holds only a selection flag.
            unsafe {
                if (GENERAL..=ABOUT).contains(&id) {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, isize::from(id == selected));
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
                }
                let _ = ShowWindow(
                    hwnd,
                    if page == 0 || page == selected {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
        let title = match selected {
            CLAUDE => "Agents  /  Claude Code".into(),
            ALERTS => "Claude Code  /  Alerts".into(),
            _ => self.text(selected),
        };
        self.set(HEADING, &title);
    }

    pub fn enable(&self, writable: bool, startup_known: bool, busy: bool) {
        for (hwnd, _, id, kind, _) in self.widgets() {
            let enabled = match kind {
                Label | Readout => continue,
                Button if (GENERAL..=ABOUT).contains(&id) => true,
                Button if matches!(id, LOGS | RELEASES | GUIDE | RELOAD) => !busy,
                _ => !busy && writable && (id != STARTUP || startup_known),
            };
            // SAFETY: The live controls are owned by the window on this thread.
            unsafe {
                let _ = EnableWindow(hwnd, enabled);
            }
        }
    }

    pub fn set(&self, id: i32, value: &str) {
        // SAFETY: The control copies the terminated text before returning.
        unsafe {
            let _ = SetWindowTextW(self.handle(id), &HSTRING::from(value));
        }
    }

    fn text(&self, id: i32) -> String {
        let hwnd = self.handle(id);
        // SAFETY: These controls only change on this thread. The slice includes space for the NUL.
        unsafe {
            let mut units = vec![0; GetWindowTextLengthW(hwnd) as usize + 1];
            let len = GetWindowTextW(hwnd, &mut units) as usize;
            String::from_utf16_lossy(&units[..len])
        }
    }

    fn checked(&self, id: i32) -> bool {
        send(self.handle(id), BM_GETCHECK, 0, 0) == 1
    }

    pub fn invalid(&self, (id, reason): Invalid) -> i32 {
        let page = CONTROLS.iter().find(|c| c.1 == id).map_or(GENERAL, |c| c.0);
        self.page(page);
        self.set(MESSAGE, &reason);
        // SAFETY: The failing field is visible and owned by this window.
        unsafe {
            let _ = SetFocus(Some(self.handle(id)));
        }
        page
    }

    pub fn load(&self, cfg: &Config, startup: Option<bool>) {
        let notify = &cfg.claude.notify;
        for (id, checked) in [
            (STARTUP, startup.unwrap_or(false)),
            (FULLSCREEN, cfg.general.hide_in_fullscreen),
            (SOUNDS, cfg.general.sounds),
            (SHOW_AGENTS, cfg.agents.enabled),
            (ROTATE, cfg.agents.rotation == "auto"),
            (PROJECTS, cfg.agents.show_project_names),
            (MODULE, cfg.claude.enabled),
            (COST, cfg.claude.show_cost),
            (FALLBACK, cfg.claude.statusline_fallback),
            (PERMISSION, notify.permission),
            (DONE, notify.done),
            (FAILED, notify.failed),
            (LIMIT, notify.limit),
            (RESET, notify.reset),
            (AUDIO, cfg.audio.enabled),
            (ARTWORK, cfg.audio.show_artwork),
        ] {
            send(self.handle(id), BM_SETCHECK, usize::from(checked), 0);
        }
        for (id, value) in [
            (DWELL, cfg.agents.dwell_ms),
            (TRANSITION, cfg.agents.transition_ms),
            (SCALE, cfg.display.scale),
            (OFFSET, cfg.display.offset_top),
        ] {
            self.set(id, &value.to_string());
        }
        self.set(MINIMUM, &cfg.claude.done_min_seconds.to_string());
        self.set(
            THRESHOLDS,
            &cfg.claude
                .thresholds
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(", "),
        );
        self.set(IGNORE, &cfg.audio.ignored_apps.join("\r\n"));
        self.set(CLI, cfg.claude.cli_path.as_deref().unwrap_or_default());
        if let Some(index) = METERS.iter().position(|m| m.0 == cfg.claude.right_side) {
            send(self.handle(METER), CB_SETCURSEL, index, 0);
        }
    }

    pub fn startup_change(&self, startup: Option<bool>) -> Option<bool> {
        let checked = self.checked(STARTUP);
        startup.filter(|&old| old != checked).map(|_| checked)
    }

    pub fn cli(&self) -> std::result::Result<Option<String>, Invalid> {
        let text = self.text(CLI);
        if text.is_empty() {
            return Ok(None);
        }
        let path = Path::new(&text);
        if !path.is_absolute()
            || !path
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case(std::ffi::OsStr::new("claude.exe")))
            || text.contains(char::is_control)
        {
            return Err((
                CLI,
                "Use the full path to claude.exe or leave it blank.".into(),
            ));
        }
        Ok(Some(text))
    }

    pub fn draft(
        &self,
        original: &Config,
        startup: Option<bool>,
    ) -> std::result::Result<Config, Invalid> {
        let mut cfg = original.clone();
        if let Some(enable) = self.startup_change(startup) {
            cfg.general.start_with_windows = enable;
        }
        cfg.general.hide_in_fullscreen = self.checked(FULLSCREEN);
        cfg.general.sounds = self.checked(SOUNDS);
        cfg.agents.enabled = self.checked(SHOW_AGENTS);
        cfg.agents.show_project_names = self.checked(PROJECTS);
        cfg.agents.rotation = if self.checked(ROTATE) { "auto" } else { "off" }.into();
        let number = |id, name: &str, min, max| {
            self.text(id)
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| (min..=max).contains(n))
                .ok_or_else(|| {
                    (
                        id,
                        format!("{name}: enter a whole number from {min} to {max}."),
                    )
                })
        };
        cfg.agents.dwell_ms = number(DWELL, "Time on each card", 2_000, 10_000)?;
        cfg.agents.transition_ms = number(TRANSITION, "Transition", 150, 600)?;
        cfg.claude.enabled = self.checked(MODULE);
        cfg.claude.show_cost = self.checked(COST);
        cfg.claude.statusline_fallback = self.checked(FALLBACK);
        cfg.claude.cli_path = self.cli()?;
        let index = send(self.handle(METER), CB_GETCURSEL, 0, 0) as usize;
        cfg.claude.right_side = METERS
            .get(index)
            .ok_or_else(|| (METER, "Choose a meter or status.".into()))?
            .0
            .into();
        let notify = &mut cfg.claude.notify;
        notify.permission = self.checked(PERMISSION);
        notify.done = self.checked(DONE);
        notify.failed = self.checked(FAILED);
        notify.limit = self.checked(LIMIT);
        notify.reset = self.checked(RESET);
        cfg.claude.done_min_seconds = self
            .text(MINIMUM)
            .trim()
            .parse()
            .map_err(|_| (MINIMUM, "Enter whole seconds, 0 or more.".into()))?;
        cfg.claude.thresholds = self
            .text(THRESHOLDS)
            .split(',')
            .map(|s| s.trim().parse())
            .collect::<std::result::Result<_, _>>()
            .map_err(|_| (THRESHOLDS, "Separate whole percentages with commas.".into()))?;
        cfg.display.scale = number(SCALE, "Notch size", 100, 150)?;
        cfg.display.offset_top = number(OFFSET, "Distance from top", 0, 120)?;
        cfg.audio.enabled = self.checked(AUDIO);
        cfg.audio.show_artwork = self.checked(ARTWORK);
        cfg.audio.ignored_apps = self
            .text(IGNORE)
            .lines()
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .collect();
        if cfg
            .audio
            .ignored_apps
            .iter()
            .any(|s| s.contains(char::is_control))
        {
            return Err((
                IGNORE,
                "Use one app name or ID per line, without tabs or control characters.".into(),
            ));
        }
        cfg.validate()
            .map_err(|error| (THRESHOLDS, error.to_string()))?;
        Ok(cfg)
    }
}

fn send(hwnd: HWND, message: u32, w: usize, l: isize) -> isize {
    // SAFETY: Private callers use native messages with scalar arguments or synchronous, live text.
    unsafe { SendMessageW(hwnd, message, Some(WPARAM(w)), Some(LPARAM(l))).0 }
}
