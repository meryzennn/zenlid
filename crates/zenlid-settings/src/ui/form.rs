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

/// Supporting text on a card, and a note directly on the page.
pub const HINT: i32 = -1;
pub const NOTE: i32 = -2;

const METERS: [(&str, i32); 3] = [
    ("five_hour", METER),
    ("weekly", METER + 100),
    ("status", METER + 101),
];

pub const SIZE: (i32, i32) = (720, 600);

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Label,
    /// Right-aligned text.
    Value,
    Button,
    /// A checkbox drawn as a card with a switch. A second line is its hint.
    Toggle,
    /// One option of a radio group.
    Segment,
    Edit,
    List,
    Readout,
}
use Kind::*;

type Spec = (i32, i32, Kind, [i32; 4], &'static str);
// Order is also the native tab order. A zero page denotes persistent window chrome.
#[rustfmt::skip]
const CONTROLS: &[Spec] = &[
    (0, BRAND, Label, [52, 17, 100, 30], "Zenlid"),
    (0, GENERAL, Button, [10, 66, 148, 36], "General"),
    (0, AGENTS, Button, [10, 106, 148, 36], "Agents"),
    (0, CLAUDE, Button, [10, 146, 148, 32], "Claude Code"),
    (0, ALERTS, Button, [10, 180, 148, 32], "Alerts"),
    (0, DISPLAY, Button, [10, 216, 148, 36], "Display"),
    (0, MUSIC, Button, [10, 256, 148, 36], "Music"),
    (0, ABOUT, Button, [10, 296, 148, 36], "About"),
    (0, HEADING, Label, [190, 17, 500, 30], "General"),

    (GENERAL, STARTUP, Toggle, [188, 64, 508, 58], "Start with Windows\nThis Windows account only"),
    (GENERAL, FULLSCREEN, Toggle, [188, 128, 508, 58], "Hide in full screen\nOnly when an app fills the primary monitor"),
    (GENERAL, SOUNDS, Toggle, [188, 192, 508, 58], "Notification sounds\nPlays with each alert that is turned on"),
    (GENERAL, 0, Label, [204, 269, 200, 20], "Language"),
    (GENERAL, 0, Value, [480, 269, 200, 20], "English"),

    (AGENTS, SHOW_AGENTS, Toggle, [188, 64, 508, 46], "Show Agents in the notch"),
    (AGENTS, MODULE, Toggle, [188, 115, 508, 46], "Claude Code sessions, usage and limits"),
    (AGENTS, PROJECTS, Toggle, [188, 166, 508, 46], "Show project names instead of aliases"),
    (AGENTS, COST, Toggle, [188, 217, 508, 46], "Show estimated API cost"),
    (AGENTS, ROTATE, Toggle, [188, 268, 508, 46], "Rotate active cards"),
    (AGENTS, 0, Label, [204, 332, 340, 20], "Time on each card (2000–10000 ms)"),
    (AGENTS, DWELL, Edit, [588, 326, 92, 32], ""),
    (AGENTS, 0, Label, [204, 383, 340, 20], "Transition (150–600 ms)"),
    (AGENTS, TRANSITION, Edit, [588, 377, 92, 32], ""),
    (AGENTS, 0, Label, [204, 434, 190, 20], "Right side of the notch"),
    (AGENTS, METER, Segment, [421, 431, 84, 26], "5-hour"),
    (AGENTS, METER + 100, Segment, [507, 431, 84, 26], "Weekly"),
    (AGENTS, METER + 101, Segment, [593, 431, 84, 26], "Status"),

    (CLAUDE, HOOKS, Label, [204, 77, 476, 20], "Hooks not checked"),
    (CLAUDE, RECENT, Label, [204, 99, 476, 36], ""),
    (CLAUDE, CONNECT, Button, [204, 143, 112, 32], "Connect"),
    (CLAUDE, DISCONNECT, Button, [324, 143, 112, 32], "Disconnect"),
    (CLAUDE, GUIDE, Button, [444, 143, 112, 32], "Install guide"),
    (CLAUDE, 0, Label, [204, 206, 130, 20], "Path to claude.exe"),
    (CLAUDE, HINT, Value, [360, 207, 320, 18], "Leave blank to find it automatically"),
    (CLAUDE, CLI, Edit, [204, 232, 476, 32], ""),
    (CLAUDE, HINT, Label, [204, 277, 62, 18], "Detected"),
    (CLAUDE, PATH, Readout, [270, 277, 410, 18], ""),
    (CLAUDE, VERSION, Label, [204, 311, 340, 20], "Version not checked"),
    (CLAUDE, CHECK, Button, [556, 305, 124, 32], "Check version"),
    (CLAUDE, FALLBACK, Toggle, [188, 358, 508, 58], "Status line fallback\nInstalled on the next Connect, unless you already have a status line"),

    (ALERTS, PERMISSION, Toggle, [188, 64, 508, 58], "Permission requested\nAnswer in Claude Code"),
    (ALERTS, DONE, Toggle, [188, 127, 508, 46], "Work completed"),
    (ALERTS, 0, Label, [204, 191, 340, 20], "Minimum work time (seconds)"),
    (ALERTS, MINIMUM, Edit, [588, 185, 92, 32], ""),
    (ALERTS, FAILED, Toggle, [188, 229, 508, 46], "Work failed"),
    (ALERTS, LIMIT, Toggle, [188, 280, 508, 46], "Limit threshold reached"),
    (ALERTS, 0, Label, [204, 344, 328, 20], "Percent used, increasing, for example 70, 90"),
    (ALERTS, THRESHOLDS, Edit, [540, 338, 140, 32], ""),
    (ALERTS, RESET, Toggle, [188, 382, 508, 46], "Limit reset confirmed"),

    (DISPLAY, 0, Label, [204, 77, 200, 20], "Monitor"),
    (DISPLAY, 0, Value, [440, 77, 240, 20], "Windows primary display"),
    (DISPLAY, 0, Label, [204, 128, 340, 20], "Notch size (100–150%)"),
    (DISPLAY, SCALE, Edit, [588, 122, 92, 32], ""),
    (DISPLAY, 0, Label, [204, 179, 340, 20], "Distance from the top (0–120 DIP)"),
    (DISPLAY, OFFSET, Edit, [588, 173, 92, 32], ""),
    (DISPLAY, NOTE, Label, [204, 224, 476, 40], "The notch stays centered and follows your primary display when it changes. A distance of 0 attaches it to the top edge."),

    (MUSIC, AUDIO, Toggle, [188, 64, 508, 58], "Show Music\nSee and control what Windows is playing"),
    (MUSIC, ARTWORK, Toggle, [188, 128, 508, 58], "Album artwork\nUses the cover from the current player"),
    (MUSIC, 0, Label, [204, 204, 130, 20], "Ignored apps"),
    (MUSIC, HINT, Value, [360, 205, 320, 18], "One app name or ID per line"),
    (MUSIC, IGNORE, List, [204, 232, 476, 172], ""),

    (ABOUT, 0, Label, [204, 77, 240, 20], "Zenlid for Windows"),
    (ABOUT, 0, Value, [480, 77, 200, 20], env!("CARGO_PKG_VERSION")),
    (ABOUT, HINT, Label, [204, 99, 476, 18], "License not yet selected"),
    (ABOUT, RELEASES, Button, [204, 129, 152, 32], "Updates on GitHub"),
    (ABOUT, LOGS, Button, [364, 129, 152, 32], "Open logs folder"),
    (ABOUT, 0, Label, [204, 192, 476, 20], "Where the numbers come from"),
    (ABOUT, HINT, Label, [204, 216, 476, 54], "Claude Code supplies session events and usage limits. Token counts come from local logs. API cost estimates use Anthropic's published rates."),
    (ABOUT, HINT, Label, [204, 258, 476, 38], "Windows supplies media controls and artwork. Zenlid does not send diagnostics automatically."),

    (0, MESSAGE, Label, [190, 500, 506, 38], "Loading settings…"),
    (0, RELOAD, Button, [474, 550, 104, 34], "Reload"),
    (0, SAVE, Button, [588, 550, 108, 34], "Save"),
];

/// Cards behind rows that are not a single control, and the radio group's field.
const CARDS: &[(i32, [i32; 4])] = &[
    (GENERAL, [188, 256, 508, 46]),
    (AGENTS, [188, 319, 508, 46]),
    (AGENTS, [188, 370, 508, 46]),
    (AGENTS, [188, 421, 508, 46]),
    (CLAUDE, [188, 64, 508, 124]),
    (CLAUDE, [188, 194, 508, 158]),
    (ALERTS, [188, 178, 508, 46]),
    (ALERTS, [188, 331, 508, 46]),
    (DISPLAY, [188, 64, 508, 46]),
    (DISPLAY, [188, 115, 508, 46]),
    (DISPLAY, [188, 166, 508, 46]),
    (MUSIC, [188, 192, 508, 228]),
    (ABOUT, [188, 64, 508, 110]),
    (ABOUT, [188, 180, 508, 132]),
];
const SEGMENTS: (i32, [i32; 4]) = (AGENTS, [418, 428, 262, 32]);

pub fn cards(page: i32) -> impl Iterator<Item = [i32; 4]> {
    CARDS.iter().filter(move |c| c.0 == page).map(|c| c.1)
}

/// Rounded fields drawn behind borderless edit controls, with the control's ID.
pub fn fields(page: i32) -> impl Iterator<Item = (i32, [i32; 4])> {
    CONTROLS
        .iter()
        .filter(move |c| c.0 == page && matches!(c.2, Edit | List))
        .map(|c| (c.1, c.3))
        .chain((SEGMENTS.0 == page).then_some((0, SEGMENTS.1)))
}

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
                Value => (w!("STATIC"), WINDOW_STYLE(0x82)),
                Button => (
                    w!("BUTTON"),
                    WS_TABSTOP | WS_GROUP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                ),
                Toggle => (
                    w!("BUTTON"),
                    WS_TABSTOP | WS_GROUP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                ),
                Segment => {
                    // The first option starts the group that arrow keys move within.
                    let first = if id == METER {
                        WS_GROUP | WS_TABSTOP
                    } else {
                        WINDOW_STYLE::default()
                    };
                    (
                        w!("BUTTON"),
                        first | WINDOW_STYLE(BS_AUTORADIOBUTTON as u32),
                    )
                }
                Edit | Readout | List => {
                    let flags = match kind {
                        List => ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
                        Readout => ES_AUTOHSCROLL | ES_READONLY,
                        _ => ES_AUTOHSCROLL,
                    };
                    (
                        w!("EDIT"),
                        WS_TABSTOP | WS_GROUP | WINDOW_STYLE(flags as u32),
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
            if matches!(kind, Button | Toggle | Segment) {
                super::skin::adopt(hwnd)?;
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
        super::skin::show_page(self.controls[0], selected);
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
            CLAUDE => "Agents › Claude Code".into(),
            ALERTS => "Agents › Alerts".into(),
            _ => self.text(selected),
        };
        self.set(HEADING, &title);
    }

    pub fn enable(&self, writable: bool, startup_known: bool, busy: bool) {
        for (hwnd, _, id, kind, _) in self.widgets() {
            let enabled = match kind {
                Label | Value | Readout => continue,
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
        for (name, id) in METERS {
            let checked = usize::from(name == cfg.claude.right_side);
            send(self.handle(id), BM_SETCHECK, checked, 0);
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
        cfg.claude.right_side = METERS
            .iter()
            .find(|(_, id)| self.checked(*id))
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
