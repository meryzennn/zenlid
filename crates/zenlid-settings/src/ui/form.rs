//! Native controls retain Windows keyboard navigation, focus indicators and accessibility roles.

use super::skin::px;
use std::{
    cell::{Cell, RefCell},
    path::Path,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        UI::{
            Controls::{EM_SETLIMITTEXT, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE},
            Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, Result, w},
};
use zenlid_core::{
    capture::Shortcut,
    config::{
        ACCENTS, CLOCKS, Config, FRAME_RATES, Fasting, General, IMSAK_MINUTES, Prayer,
        REMIND_MINUTES, THEMES, TITLE_WIDTHS, Tabs, Weather,
    },
    theme::Theme,
    weather::{Place, valid_place},
};
use zenlid_hook::links::{SetupState, SetupStates};

/// IDs of pages have no gaps.
pub const FIRST_PAGE: i32 = CONTROL;
pub const CONTROL: i32 = 4;
pub const FASTING: i32 = 5;
pub const PRAYER: i32 = 6;
pub const LOOK: i32 = 7;
pub const MORE: i32 = 8;
pub const TABS: i32 = 9;
pub const GENERAL: i32 = 10;
pub const AGENTS: i32 = 11;
pub const CLAUDE: i32 = 12;
pub const ALERTS: i32 = 13;
pub const DISPLAY: i32 = 14;
pub const MUSIC: i32 = 15;
pub const TIMER: i32 = 16;
pub const SHELF: i32 = 17;
pub const SYSTEM: i32 = 18;
pub const WEATHER: i32 = 19;
pub const ABOUT: i32 = 20;
pub const HEADING: i32 = 21;
pub const MESSAGE: i32 = 22;
/// From a page that opened inside of another one.
pub const BACK: i32 = 23;
/// Windows sends this ID for Esc as well.
pub const CLOSE: i32 = IDCANCEL.0;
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
pub const SETUP_AGENTS: i32 = 47;
pub const REMOVE_AGENT_HOOKS: i32 = 48;
pub const CHECK: i32 = 49;
pub const GUIDE: i32 = 50;
const PERMISSION: i32 = 51;
const DONE: i32 = 52;
const FAILED: i32 = 53;
const LIMIT: i32 = 54;
const RESET: i32 = 55;
const MINIMUM: i32 = 56;
const THRESHOLDS: i32 = 57;
pub const SCALE: i32 = 58;
pub const OFFSET: i32 = 59;
const AUDIO: i32 = 60;
const ARTWORK: i32 = 61;
const IGNORE: i32 = 62;
pub const LOGS: i32 = 63;
pub const RELEASES: i32 = 64;
const IDLE: i32 = 65;
const COUNTDOWN: i32 = 66;
const SHOW_SHELF: i32 = 67;
const CAPACITY: i32 = 68;
const AFTER_DRAG: i32 = 69;
const SHOW_SYSTEM: i32 = 70;
const FOCUS: i32 = 71;
const SHORT_BREAK: i32 = 72;
const LONG_BREAK: i32 = 73;
const ROUNDS: i32 = 74;
const AUTO_NEXT: i32 = 75;
const SHOW_WEATHER: i32 = 76;
const CLOSED: i32 = 77;
const UNIT: i32 = 78;
const WINDOWS_PLACE: i32 = 79;
pub const CITY: i32 = 80;
const LATITUDE: i32 = 81;
const LONGITUDE: i32 = 82;
/// The first of three buttons with search results.
pub const RESULT: i32 = 83;
pub const LAST_RESULT: i32 = 85;
/// One row per tab in `PAGES`. Its place on the page follows the chosen order.
pub const TAB: i32 = 360;
/// To-do has nothing else to set, so its row is the switch itself.
const TODO: i32 = TAB + 7;
pub const LAST_TAB: i32 = TAB + 8;
const SOUND_NAME: i32 = 92;
pub const SOUND_PLAY: i32 = 93;
pub const SOUND_CHOOSE: i32 = 94;
const SOUND_KIND: i32 = 95;
pub const SOUND_FILE: i32 = SOUND_KIND + 101;
pub const VOLUME: i32 = 96;
const VOLUME_VALUE: i32 = 97;
const LYRICS: i32 = 104;
const CLOSED_LYRICS: i32 = 105;
const NOTCH_MUSIC: i32 = 106;
const NOTCH_AGENTS: i32 = 107;
/// One status row per supported agent.
const LINK_STATE: i32 = 120;
const SETUP_STATE: i32 = 117;
pub const FACE: i32 = 600;
pub const LAST_FACE: i32 = FACE + 9;
const HOURS: i32 = 205;
pub const TINT: i32 = 210;
pub const LAST_TINT: i32 = TINT + 5;
const SHAPE: i32 = 220;
const ROOM: i32 = 225;
const MASCOT: i32 = 230;
const MOODS: i32 = 233;
const HUD: i32 = 235;
const CLIPS: i32 = 236;
pub const WEBSITE: i32 = 237;
/// The parts of the System page, in the order of `parts`.
const PART: i32 = 250;
pub const SCALE_VALUE: i32 = 258;
pub const OFFSET_VALUE: i32 = 259;
pub const THEME: i32 = 260;
pub const LAST_THEME: i32 = THEME + 9;
const GLASS: i32 = 285;
const GLASS_VALUE: i32 = 286;
const SHOW_PRAYER: i32 = 270;
const FROM_WEATHER: i32 = 271;
pub const PRAYER_CITY: i32 = 272;
const PRAYER_PLACE: i32 = 274;
const HANAFI: i32 = 275;
const PRAYER_ALERTS: i32 = 276;
const ADHAN_NAME: i32 = 277;
pub const ADHAN_PLAY: i32 = 278;
pub const ADHAN_CHOOSE: i32 = 279;
pub const ADHAN_CLEAR: i32 = 280;
const REMIND: i32 = 295;
const FPS: i32 = 300;
const SAVING: i32 = 304;
pub const TOUR: i32 = 310;
pub const SCALE_RESET: i32 = 311;
pub const OFFSET_RESET: i32 = 312;
const SHOW_FASTING: i32 = 320;
/// The kinds of fasts, in the order of `fasts`.
const FAST: i32 = 321;
/// Automatic, then `IMSAK_MINUTES`.
const IMSAK: i32 = 325;
/// One day less, automatic, and one day more.
const HIJRI: i32 = 330;
pub const PRAYER_RESULT: i32 = 307;
pub const LAST_PRAYER_RESULT: i32 = 309;
const AUTO_UPDATE: i32 = 231;
pub const UPDATE: i32 = 232;
const MINIMAL: i32 = 112;
const CLOCK: i32 = 113;
const OUTLINE: i32 = 114;
const SHOW_CONTROL: i32 = 340;
/// With a percent sign, and without.
const NUMBER: i32 = 341;
const SHOTS_NAME: i32 = 346;
pub const SHOTS_CHOOSE: i32 = 347;
pub const SHOTS_RESET: i32 = 348;
const COPY_SHOTS: i32 = 349;
/// The field that listens for a combination of keys.
pub const KEYS: i32 = 350;
pub const KEYS_CLEAR: i32 = 351;
const EXPANDED_LYRICS: i32 = 115;
const LYRICS_OFFSET: i32 = 116;

/// Tabs of the notch, the switch that turns each feature on, and its page here. To-do has none.
const PAGES: [(&str, &str, i32, Option<i32>); 9] = [
    ("agents", "Agents", SHOW_AGENTS, Some(AGENTS)),
    ("music", "Music", AUDIO, Some(MUSIC)),
    ("timer", "Timer", COUNTDOWN, Some(TIMER)),
    ("shelf", "Shelf", SHOW_SHELF, Some(SHELF)),
    ("system", "System", SHOW_SYSTEM, Some(SYSTEM)),
    ("weather", "Weather", SHOW_WEATHER, Some(WEATHER)),
    ("prayer", "Prayer times", SHOW_PRAYER, Some(PRAYER)),
    ("tasks", "To-do", TODO, None),
    ("control", "Control Center", SHOW_CONTROL, Some(CONTROL)),
];

/// The page that leads to this one, unless the sidebar does.
pub fn parent(page: i32) -> Option<i32> {
    match page {
        CLAUDE | MORE => Some(AGENTS),
        FASTING => Some(PRAYER),
        MUSIC | TIMER | SHELF | SYSTEM | WEATHER | PRAYER | CONTROL => Some(TABS),
        _ => None,
    }
}

/// Whether this is a button of the sidebar.
pub fn in_sidebar(id: i32) -> bool {
    (FIRST_PAGE..=ABOUT).contains(&id) && parent(id).is_none()
}

/// The page with the settings of a tab.
pub fn tab_page(id: i32) -> Option<i32> {
    PAGES.get(usize::try_from(id - TAB).ok()?)?.3
}

fn title(page: i32) -> &'static str {
    let named = CONTROLS.iter().find(|c| c.1 == page).map(|c| c.4);
    let tab = || PAGES.iter().find(|p| p.3 == Some(page)).map(|p| p.1);
    named.or_else(tab).unwrap_or_default()
}

/// The size in the file that the notch calls 100%.
const DEFAULT_SCALE: u32 = 125;

/// Missing from the Windows metadata.
pub const TBM_GETPOS: u32 = WM_USER;
pub const TBM_GETRANGEMIN: u32 = WM_USER + 1;
pub const TBM_GETRANGEMAX: u32 = WM_USER + 2;

/// Supporting text inside a card, and its label above the card.
pub const HINT: i32 = -1;
pub const SECTION: i32 = -2;

const METERS: [(&str, i32); 3] = [
    ("five_hour", METER),
    ("weekly", METER + 100),
    ("status", METER + 101),
];

const IDLE_DELAYS: [(u32, i32); 4] = [
    (0, IDLE),
    (1, IDLE + 100),
    (5, IDLE + 101),
    (10, IDLE + 102),
];

/// How the time is written: like Windows does, or always the same way.
const HOUR_FORMATS: [(&str, i32); 3] = [("auto", HOURS), ("12", HOURS + 1), ("24", HOURS + 2)];

const SHAPES: [(&str, i32); 2] = [("notch", SHAPE), ("pill", SHAPE + 1)];

const UNITS: [(&str, i32); 2] = [("c", UNIT), ("f", UNIT + 100)];

const ALERT_SOUNDS: [(&str, i32); 3] = [
    ("zenlid", SOUND_KIND),
    ("windows", SOUND_KIND + 100),
    ("file", SOUND_FILE),
];

pub const SIZE: (i32, i32) = (652, 620);
pub const SIDEBAR: i32 = 192;
pub const PANE: [i32; 2] = [214, 418];
/// Where a page starts, below the heading.
pub const PAGE_TOP: i32 = 52;
pub const FOOTER: i32 = 578;
/// The strip at the top that moves the window.
pub const CAPTION: i32 = 40;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Label,
    /// Right-aligned text.
    Value,
    /// Centered text.
    Middle,
    Button,
    /// A checkbox drawn as a row with a switch. A second line is its hint.
    Toggle,
    /// One option of a radio group.
    Segment,
    /// An option that shows what it looks like.
    Tile,
    Slider,
    Edit,
    List,
    Readout,
    /// A field that takes a combination of keys instead of text.
    Keys,
}
use Kind::*;

type Spec = (i32, i32, Kind, [i32; 4], &'static str);

const fn row(y: i32, height: i32) -> [i32; 4] {
    [PANE[0] + 6, y + 3, PANE[1] - 12, height - 6]
}

const TAB_PITCH: i32 = 44;

const fn tab(index: i32) -> [i32; 4] {
    row(82 + TAB_PITCH * index, TAB_PITCH)
}

/// It ends above the edge that some themes draw around the card below.
const fn section(y: i32) -> [i32; 4] {
    [PANE[0] + 6, y, PANE[1] - 12, 15]
}

// Order is also the native tab order. A zero page denotes persistent window chrome.
#[rustfmt::skip]
const CONTROLS: &[Spec] = &[
    (0, GENERAL, Button, [10, 42, 172, 30], "General"),
    (0, LOOK, Button, [10, 76, 172, 30], "Appearance"),
    (0, DISPLAY, Button, [10, 110, 172, 30], "Display"),
    (0, TABS, Button, [10, 144, 172, 30], "Tabs"),
    (0, AGENTS, Button, [10, 178, 172, 30], "Agents"),
    (0, ALERTS, Button, [10, 212, 172, 30], "Alerts"),
    (0, ABOUT, Button, [10, 584, 172, 30], "About"),
    (0, BACK, Button, [212, 19, 28, 28], "Back"),
    (0, HEADING, Label, [214, 20, 190, 26], "General"),

    (GENERAL, SECTION, Label, section(64), "Startup"),
    (GENERAL, STARTUP, Toggle, row(82, 42), "Start with Windows"),
    (GENERAL, SECTION, Label, section(136), "Auto-hide"),
    (GENERAL, FULLSCREEN, Toggle, row(154, 48), "Hide when maximized or full-screen\nHover at the top center to reveal the notch"),
    (GENERAL, 0, Label, [228, 208, 156, 18], "Hide when idle"),
    (GENERAL, HINT, Label, [228, 226, 156, 18], "No music or active agents"),
    (GENERAL, IDLE, Segment, [391, 213, 56, 26], "Off"),
    (GENERAL, IDLE + 100, Segment, [447, 213, 56, 26], "1 min"),
    (GENERAL, IDLE + 101, Segment, [503, 213, 56, 26], "5 min"),
    (GENERAL, IDLE + 102, Segment, [559, 213, 56, 26], "10 min"),
    (GENERAL, SECTION, Label, section(262), "Interface"),
    (GENERAL, 0, Label, [228, 292, 190, 20], "Language"),
    (GENERAL, 0, Value, [428, 292, 190, 20], "English"),
    (GENERAL, SECTION, Label, section(336), "Mascot"),
    (GENERAL, MOODS, Toggle, row(354, 46), "Show what is going on\nZenlid nods to music, types, waves and carries an umbrella"),
    (GENERAL, MASCOT, Toggle, row(400, 46), "Sleepy goodbye\nZenlid dozes off before the notch hides"),
    (GENERAL, SECTION, Label, section(458), "Updates"),
    (GENERAL, AUTO_UPDATE, Toggle, row(476, 48), "Update automatically\nLooks on GitHub once a day and installs new versions"),

    (LOOK, SECTION, Label, section(64), "Clock"),
    (LOOK, FACE, Tile, [226, 90, 75, 44], "Mono"),
    (LOOK, FACE + 1, Tile, [305, 90, 75, 44], "Clean"),
    (LOOK, FACE + 2, Tile, [384, 90, 75, 44], "Dots"),
    (LOOK, FACE + 3, Tile, [463, 90, 75, 44], "Pixels"),
    (LOOK, FACE + 4, Tile, [542, 90, 75, 44], "Segments"),
    (LOOK, FACE + 5, Tile, [226, 138, 75, 44], "Flip"),
    (LOOK, FACE + 6, Tile, [305, 138, 75, 44], "Nixie"),
    (LOOK, FACE + 7, Tile, [384, 138, 75, 44], "Bubble"),
    (LOOK, FACE + 8, Tile, [463, 138, 75, 44], "Analog"),
    (LOOK, FACE + 9, Tile, [542, 138, 75, 44], "Binary"),
    (LOOK, 0, Label, [228, 193, 150, 20], "Time format"),
    (LOOK, HOURS, Segment, [391, 189, 74, 26], "Windows"),
    (LOOK, HOURS + 1, Segment, [466, 189, 74, 26], "12-hour"),
    (LOOK, HOURS + 2, Segment, [541, 189, 74, 26], "24-hour"),
    (LOOK, SECTION, Label, section(234), "Theme"),
    (LOOK, THEME, Tile, [226, 260, 75, 52], "Black"),
    (LOOK, THEME + 1, Tile, [305, 260, 75, 52], "Graphite"),
    (LOOK, THEME + 2, Tile, [384, 260, 75, 52], "Midnight"),
    (LOOK, THEME + 3, Tile, [463, 260, 75, 52], "Forest"),
    (LOOK, THEME + 4, Tile, [542, 260, 75, 52], "Plum"),
    (LOOK, THEME + 5, Tile, [226, 314, 75, 52], "Light"),
    (LOOK, THEME + 6, Tile, [305, 314, 75, 52], "Glass"),
    (LOOK, THEME + 7, Tile, [384, 314, 75, 52], "Neo brutal"),
    (LOOK, THEME + 8, Tile, [463, 314, 75, 52], "Terminal"),
    (LOOK, THEME + 9, Tile, [542, 314, 75, 52], "Retro"),
    (LOOK, 0, Label, [228, 381, 110, 20], "Glass tint"),
    (LOOK, HINT, Label, [350, 383, 40, 16], "Clear"),
    (LOOK, GLASS, Slider, [390, 379, 150, 24], "Glass tint"),
    (LOOK, HINT, Value, [540, 383, 36, 16], "Dark"),
    (LOOK, GLASS_VALUE, Value, [578, 381, 40, 20], ""),
    (LOOK, SECTION, Label, section(424), "Color and shape"),
    (LOOK, 0, Label, [228, 445, 200, 18], "Accent color"),
    (LOOK, HINT, Label, [228, 463, 200, 18], "Rings and highlights"),
    (LOOK, TINT, Tile, [440, 449, 28, 28], "Orange"),
    (LOOK, TINT + 1, Tile, [470, 449, 28, 28], "Blue"),
    (LOOK, TINT + 2, Tile, [500, 449, 28, 28], "Green"),
    (LOOK, TINT + 3, Tile, [530, 449, 28, 28], "Pink"),
    (LOOK, TINT + 4, Tile, [560, 449, 28, 28], "Purple"),
    (LOOK, TINT + 5, Tile, [590, 449, 28, 28], "Silver"),
    (LOOK, 0, Label, [228, 496, 150, 20], "Shape"),
    (LOOK, SHAPE, Segment, [391, 492, 112, 26], "Notch"),
    (LOOK, SHAPE + 1, Segment, [504, 492, 111, 26], "Floating pill"),
    (LOOK, 0, Label, [228, 536, 160, 20], "Room for song titles"),
    (LOOK, ROOM, Segment, [391, 532, 52, 26], "Short"),
    (LOOK, ROOM + 1, Segment, [443, 532, 68, 26], "Medium"),
    (LOOK, ROOM + 2, Segment, [511, 532, 52, 26], "Long"),
    (LOOK, ROOM + 3, Segment, [563, 532, 52, 26], "Full"),

    (TABS, SECTION, Label, section(64), "Order and visibility"),
    (TABS, TAB, Toggle, tab(0), "Agents"),
    (TABS, TAB + 1, Toggle, tab(1), "Music"),
    (TABS, TAB + 2, Toggle, tab(2), "Timer"),
    (TABS, TAB + 3, Toggle, tab(3), "Shelf"),
    (TABS, TAB + 4, Toggle, tab(4), "System"),
    (TABS, TAB + 5, Toggle, tab(5), "Weather"),
    (TABS, TAB + 6, Toggle, tab(6), "Prayer times"),
    (TABS, TODO, Toggle, tab(7), "To-do"),
    (TABS, LAST_TAB, Toggle, tab(8), "Control Center"),
    (TABS, SECTION, Label, section(488), "The bar has room for five. Point at its last icon to open the rest."),
    (TABS, SECTION, Label, section(508), "Drag or Alt+Up/Down to move. Off also stops the alerts of a page."),

    (AGENTS, CLAUDE, Button, [404, 19, 112, 28], "Claude Code"),
    (AGENTS, MORE, Button, [522, 19, 110, 28], "Agent setup"),
    (AGENTS, SECTION, Label, section(64), "Visibility"),
    (AGENTS, SHOW_AGENTS, Toggle, row(82, 38), "Show Agents in the notch"),
    (AGENTS, MODULE, Toggle, row(120, 38), "Claude Code sessions, usage and limits"),
    (AGENTS, PROJECTS, Toggle, row(158, 38), "Show project names instead of aliases"),
    (AGENTS, COST, Toggle, row(196, 38), "Show estimated API cost"),
    (AGENTS, SECTION, Label, section(246), "Card rotation"),
    (AGENTS, ROTATE, Toggle, row(264, 38), "Rotate active cards"),
    (AGENTS, 0, Label, [228, 313, 286, 20], "Time on each card (2000–10000 ms)"),
    (AGENTS, DWELL, Edit, [530, 307, 88, 30], ""),
    (AGENTS, 0, Label, [228, 353, 286, 20], "Transition (150–600 ms)"),
    (AGENTS, TRANSITION, Edit, [530, 347, 88, 30], ""),
    (AGENTS, SECTION, Label, section(394), "Compact notch"),
    (AGENTS, 0, Label, [228, 424, 158, 20], "Compact card meter"),
    (AGENTS, METER, Segment, [391, 420, 74, 26], "5-hour"),
    (AGENTS, METER + 100, Segment, [466, 420, 74, 26], "Weekly"),
    (AGENTS, METER + 101, Segment, [541, 420, 74, 26], "Status"),
    (AGENTS, HINT, Label, [228, 450, 390, 18], "Uses each host’s own meter; status appears when unavailable."),

    (CLAUDE, SECTION, Label, section(64), "Connection"),
    (CLAUDE, HOOKS, Label, [228, 94, 390, 20], "Hooks not checked"),
    (CLAUDE, RECENT, Label, [228, 116, 390, 36], ""),
    (CLAUDE, GUIDE, Button, [228, 157, 112, 32], "Install guide"),
    (CLAUDE, SECTION, Label, section(210), "Executable"),
    (CLAUDE, 0, Label, [228, 241, 148, 20], "Path to claude.exe"),
    (CLAUDE, HINT, Value, [376, 241, 242, 20], "Leave blank for automatic detection"),
    (CLAUDE, CLI, Edit, [228, 268, 390, 30], ""),
    (CLAUDE, HINT, Label, [228, 309, 60, 18], "Detected"),
    (CLAUDE, PATH, Readout, [289, 309, 329, 18], ""),
    (CLAUDE, VERSION, Label, [228, 343, 250, 20], "Version not checked"),
    (CLAUDE, CHECK, Button, [500, 337, 118, 30], "Check version"),
    (CLAUDE, SECTION, Label, section(391), "Status line"),
    (CLAUDE, FALLBACK, Toggle, row(409, 48), "Status line fallback\nOn agent setup, only if no status line is installed"),

    (MORE, SECTION, Label, section(64), "Supported agents"),
    (MORE, 0, Label, [252, 88, 188, 20], "Claude Code"),
    (MORE, LINK_STATE, Value, [438, 88, 180, 20], ""),
    (MORE, 0, Label, [252, 118, 188, 20], "Codex"),
    (MORE, LINK_STATE + 1, Value, [438, 118, 180, 20], ""),
    (MORE, 0, Label, [252, 148, 188, 20], "Antigravity"),
    (MORE, LINK_STATE + 2, Value, [438, 148, 180, 20], ""),
    (MORE, 0, Label, [252, 178, 188, 20], "Oh My Pi (omp)"),
    (MORE, LINK_STATE + 3, Value, [438, 178, 180, 20], ""),
    (MORE, 0, Label, [252, 208, 188, 20], "OpenCode"),
    (MORE, LINK_STATE + 4, Value, [438, 208, 180, 20], ""),
    (MORE, 0, Label, [252, 238, 188, 20], "Cursor"),
    (MORE, LINK_STATE + 5, Value, [438, 238, 180, 20], ""),
    (MORE, 0, Label, [252, 268, 188, 20], "Pi"),
    (MORE, LINK_STATE + 6, Value, [438, 268, 180, 20], ""),
    (MORE, SECTION, Label, section(308), "Automatic setup"),
    (MORE, SETUP_STATE, Label, [228, 338, 390, 20], "Checking setup…"),
    (MORE, HINT, Label, [228, 362, 390, 38], "New activity appears after restarting the relevant agent. In Codex, review Zenlid’s hooks with /hooks."),
    (MORE, SETUP_AGENTS, Button, [228, 407, 172, 34], "Enable auto setup"),
    (MORE, REMOVE_AGENT_HOOKS, Button, [412, 407, 182, 34], "Remove Zenlid hooks"),
    (MORE, SECTION, Label, section(462), "Prompts, answers and permission decisions stay in the agent."),

    (ALERTS, SECTION, Label, section(64), "Agent activity"),
    (ALERTS, PERMISSION, Toggle, row(82, 42), "Permission requested\nAnswer in the agent itself"),
    (ALERTS, DONE, Toggle, row(124, 32), "Work completed"),
    (ALERTS, 0, Label, [228, 164, 280, 20], "Minimum work time (seconds)"),
    (ALERTS, MINIMUM, Edit, [530, 159, 88, 30], ""),
    (ALERTS, FAILED, Toggle, row(192, 32), "Work failed"),
    (ALERTS, SECTION, Label, section(230), "Usage limits"),
    (ALERTS, LIMIT, Toggle, row(248, 32), "Limit threshold reached"),
    (ALERTS, 0, Label, [228, 288, 250, 20], "Thresholds (% used, e.g. 70, 90)"),
    (ALERTS, THRESHOLDS, Edit, [490, 283, 128, 30], ""),
    (ALERTS, RESET, Toggle, row(316, 32), "Limit reset confirmed"),
    (ALERTS, SECTION, Label, section(354), "Sound"),
    (ALERTS, SOUNDS, Toggle, row(372, 32), "Play a sound with alerts and the timer"),
    (ALERTS, 0, Label, [228, 409, 90, 20], "Volume"),
    (ALERTS, VOLUME, Slider, [330, 407, 236, 24], "Volume"),
    (ALERTS, VOLUME_VALUE, Value, [572, 409, 46, 20], ""),
    (ALERTS, 0, Label, [228, 442, 150, 20], "Alert sound"),
    (ALERTS, SOUND_KIND, Segment, [391, 439, 74, 26], "Zenlid"),
    (ALERTS, SOUND_KIND + 100, Segment, [466, 439, 74, 26], "Windows"),
    (ALERTS, SOUND_FILE, Segment, [541, 439, 74, 26], "My file"),
    (ALERTS, SOUND_NAME, Value, [228, 477, 256, 20], ""),
    (ALERTS, SOUND_PLAY, Button, [492, 473, 50, 28], "Play"),
    (ALERTS, SOUND_CHOOSE, Button, [546, 473, 72, 28], "Choose…"),
    (ALERTS, SECTION, Label, section(512), "Keys"),
    (ALERTS, HUD, Toggle, row(530, 44), "Volume, Caps Lock and battery\nAlso warns when the battery is at 20, 10 and 5%"),

    (DISPLAY, SECTION, Label, section(64), "Size and position"),
    (DISPLAY, 0, Label, [228, 90, 110, 20], "Size"),
    (DISPLAY, SCALE_RESET, Button, [228, 111, 54, 22], "Reset"),
    (DISPLAY, HINT, Label, [366, 90, 50, 16], "Small"),
    (DISPLAY, HINT, Middle, [416, 90, 102, 16], "100% · Default"),
    (DISPLAY, HINT, Value, [510, 90, 60, 16], "Big"),
    (DISPLAY, SCALE, Slider, [358, 106, 218, 24], "Size"),
    (DISPLAY, SCALE_VALUE, Value, [578, 108, 40, 20], ""),
    (DISPLAY, 0, Label, [228, 148, 124, 20], "Distance from top"),
    (DISPLAY, OFFSET_RESET, Button, [228, 169, 54, 22], "Reset"),
    (DISPLAY, HINT, Label, [366, 148, 90, 16], "Screen edge"),
    (DISPLAY, HINT, Value, [510, 148, 60, 16], "Lower"),
    (DISPLAY, OFFSET, Slider, [358, 164, 218, 24], "Distance from top"),
    (DISPLAY, OFFSET_VALUE, Value, [578, 166, 40, 20], ""),
    (DISPLAY, MINIMAL, Toggle, row(198, 44), "Minimal notch\nA smaller pill when nothing is playing"),
    (DISPLAY, OUTLINE, Toggle, row(242, 44), "Contrast outline\nThin edge for dark wallpapers"),
    (DISPLAY, SECTION, Label, section(300), "Show in the closed notch"),
    (DISPLAY, NOTCH_MUSIC, Toggle, row(318, 34), "Music"),
    (DISPLAY, CLOCK, Toggle, row(352, 34), "Date and time"),
    (DISPLAY, CLOSED, Toggle, row(386, 34), "Weather"),
    (DISPLAY, NOTCH_AGENTS, Toggle, row(420, 34), "Agent and its limit"),
    (DISPLAY, SECTION, Label, section(466), "Motion"),
    (DISPLAY, 0, Label, [228, 496, 150, 20], "Frames per second"),
    (DISPLAY, FPS, Segment, [391, 493, 74, 26], "Adaptive"),
    (DISPLAY, FPS + 1, Segment, [465, 493, 50, 26], "30"),
    (DISPLAY, FPS + 2, Segment, [515, 493, 50, 26], "60"),
    (DISPLAY, FPS + 3, Segment, [565, 493, 50, 26], "90"),
    (DISPLAY, 0, Label, [228, 533, 150, 20], "Power saving"),
    (DISPLAY, HINT, Label, [228, 551, 170, 16], "Auto: while on battery"),
    (DISPLAY, SAVING, Segment, [421, 537, 64, 26], "Auto"),
    (DISPLAY, SAVING + 1, Segment, [485, 537, 65, 26], "Off"),
    (DISPLAY, SAVING + 2, Segment, [550, 537, 65, 26], "On"),

    (MUSIC, SECTION, Label, section(64), "Playback"),
    (MUSIC, AUDIO, Toggle, row(82, 42), "Show Music\nSee and control what Windows is playing"),
    (MUSIC, ARTWORK, Toggle, row(124, 42), "Album artwork\nUses the cover from the current player"),
    (MUSIC, SECTION, Label, section(174), "Lyrics"),
    (MUSIC, LYRICS, Toggle, row(192, 42), "Show lyrics\nSends the title, artist, album and length to LRCLIB.net"),
    (MUSIC, CLOSED_LYRICS, Toggle, row(234, 42), "Lyrics in the closed notch\nShows the words being sung in place of the title"),
    (MUSIC, EXPANDED_LYRICS, Toggle, row(276, 38), "Show 7 lyric lines\nOff shows 3 lines"),
    (MUSIC, 0, Label, [228, 319, 290, 19], "Lyrics timing (ms)"),
    (MUSIC, HINT, Label, [228, 338, 290, 18], "Negative is earlier, positive is later, up to 5000"),
    (MUSIC, LYRICS_OFFSET, Edit, [530, 323, 88, 30], ""),
    (MUSIC, SECTION, Label, section(370), "Sources"),
    (MUSIC, 0, Label, [228, 396, 124, 20], "Ignored apps"),
    (MUSIC, HINT, Value, [362, 397, 256, 18], "One app name or ID per line"),
    (MUSIC, IGNORE, List, [228, 420, 390, 56], ""),

    (TIMER, SECTION, Label, section(64), "Focus and countdown"),
    (TIMER, COUNTDOWN, Toggle, row(82, 48), "Show Timer\nTurning this off also stops a running timer"),
    (TIMER, SECTION, Label, section(142), "Focus sessions"),
    (TIMER, 0, Label, [228, 170, 280, 20], "Focus (5–120 min)"),
    (TIMER, FOCUS, Edit, [530, 165, 88, 30], ""),
    (TIMER, 0, Label, [228, 210, 280, 20], "Short break (1–30 min)"),
    (TIMER, SHORT_BREAK, Edit, [530, 205, 88, 30], ""),
    (TIMER, 0, Label, [228, 250, 280, 20], "Long break (5–60 min)"),
    (TIMER, LONG_BREAK, Edit, [530, 245, 88, 30], ""),
    (TIMER, 0, Label, [228, 290, 280, 20], "Sessions before a long break (2–8)"),
    (TIMER, ROUNDS, Edit, [530, 285, 88, 30], ""),
    (TIMER, AUTO_NEXT, Toggle, row(320, 48), "Start the next session automatically\nNever after your PC was asleep"),

    (SHELF, SECTION, Label, section(64), "Files"),
    (SHELF, SHOW_SHELF, Toggle, row(82, 48), "Show Shelf\nDrag files to the notch to keep them at hand"),
    (SHELF, 0, Label, [228, 140, 280, 20], "Items to keep (1–30)"),
    (SHELF, CAPACITY, Edit, [530, 135, 88, 30], ""),
    (SHELF, AFTER_DRAG, Toggle, row(170, 48), "Remove after dragging out\nClears the shelf entry, never the original file"),
    (SHELF, SECTION, Label, section(230), "Clipboard"),
    (SHELF, CLIPS, Toggle, row(248, 48), "Keep what I copy\nThe last 20 texts and files, encrypted. Off also deletes them"),

    (SYSTEM, SECTION, Label, section(64), "Performance"),
    (SYSTEM, SHOW_SYSTEM, Toggle, row(82, 48), "Show System\nMeasures your PC only while this page is open"),
    (SYSTEM, SECTION, Label, section(144), "What it shows"),
    (SYSTEM, PART, Toggle, row(162, 36), "CPU"),
    (SYSTEM, PART + 1, Toggle, row(198, 36), "Memory"),
    (SYSTEM, PART + 2, Toggle, row(234, 36), "GPU"),
    (SYSTEM, PART + 3, Toggle, row(270, 36), "Disk"),
    (SYSTEM, PART + 4, Toggle, row(306, 36), "Network"),
    (SYSTEM, PART + 5, Toggle, row(342, 36), "Time since Windows started"),
    (SYSTEM, PART + 6, Toggle, row(378, 48), "Temperature\nWhere Windows can read it. That is rarely the CPU"),

    (WEATHER, SECTION, Label, section(64), "Forecast"),
    (WEATHER, SHOW_WEATHER, Toggle, row(82, 48), "Show Weather\nSends the area below to Open-Meteo.com twice an hour"),
    (WEATHER, 0, Label, [228, 140, 158, 20], "Temperature"),
    (WEATHER, UNIT, Segment, [391, 137, 112, 26], "Celsius"),
    (WEATHER, UNIT + 100, Segment, [504, 137, 111, 26], "Fahrenheit"),
    (WEATHER, SECTION, Label, section(182), "Location"),
    (WEATHER, WINDOWS_PLACE, Toggle, row(200, 48), "Use Windows location\nWorks only if Windows lets desktop apps see it"),
    (WEATHER, 0, Label, [228, 258, 100, 20], "City"),
    (WEATHER, CITY, Edit, [330, 253, 288, 30], ""),
    (WEATHER, 0, Label, [228, 299, 70, 20], "Latitude"),
    (WEATHER, LATITUDE, Edit, [300, 294, 110, 30], ""),
    (WEATHER, 0, Label, [432, 299, 76, 20], "Longitude"),
    (WEATHER, LONGITUDE, Edit, [508, 294, 110, 30], ""),
    (WEATHER, SECTION, Label, section(342), "Type a city to search on Open-Meteo.com"),
    (WEATHER, RESULT, Button, [214, 363, 418, 27], ""),
    (WEATHER, RESULT + 1, Button, [214, 393, 418, 27], ""),
    (WEATHER, RESULT + 2, Button, [214, 423, 418, 27], ""),

    (PRAYER, FASTING, Button, [546, 19, 86, 28], "Fasting"),
    (PRAYER, SECTION, Label, section(64), "Prayer times"),
    (PRAYER, SHOW_PRAYER, Toggle, row(82, 46), "Show Prayer times\nCalculated on this PC, without the internet"),
    (PRAYER, SECTION, Label, section(140), "Location"),
    (PRAYER, FROM_WEATHER, Toggle, row(158, 46), "Use the location from Weather\nOr turn this off and choose another city"),
    (PRAYER, 0, Label, [228, 215, 60, 20], "City"),
    (PRAYER, PRAYER_CITY, Edit, [300, 210, 318, 30], ""),
    (PRAYER, PRAYER_PLACE, Label, [228, 250, 390, 18], ""),
    (PRAYER, PRAYER_RESULT, Button, [224, 247, 398, 27], ""),
    (PRAYER, PRAYER_RESULT + 1, Button, [224, 276, 398, 27], ""),
    (PRAYER, PRAYER_RESULT + 2, Button, [224, 305, 398, 27], ""),
    (PRAYER, SECTION, Label, section(348), "Calculation"),
    (PRAYER, HANAFI, Toggle, row(366, 46), "Later Asr of the Hanafi school\nThe rest follows the authority of your region"),
    (PRAYER, SECTION, Label, section(424), "Reminder"),
    (PRAYER, PRAYER_ALERTS, Toggle, row(442, 44), "Tell me when it is time\nIn a full-screen game you only hear it"),
    (PRAYER, 0, Label, [228, 498, 150, 20], "Also before"),
    (PRAYER, REMIND, Segment, [391, 494, 56, 26], "Off"),
    (PRAYER, REMIND + 1, Segment, [447, 494, 56, 26], "5 min"),
    (PRAYER, REMIND + 2, Segment, [503, 494, 56, 26], "10 min"),
    (PRAYER, REMIND + 3, Segment, [559, 494, 56, 26], "15 min"),
    (PRAYER, 0, Label, [228, 542, 60, 20], "Sound"),
    (PRAYER, ADHAN_NAME, Value, [290, 542, 134, 20], ""),
    (PRAYER, ADHAN_PLAY, Button, [434, 538, 50, 28], "Play"),
    (PRAYER, ADHAN_CHOOSE, Button, [488, 538, 72, 28], "Choose…"),
    (PRAYER, ADHAN_CLEAR, Button, [564, 538, 54, 28], "Reset"),

    (FASTING, SECTION, Label, section(64), "Prayer times"),
    (FASTING, SHOW_FASTING, Toggle, row(82, 46), "Show fasting\nImsak, iftar and your next fast on the Prayer times page"),
    (FASTING, SECTION, Label, section(140), "Days that you fast"),
    (FASTING, FAST, Toggle, row(158, 36), "Ramadan"),
    (FASTING, FAST + 1, Toggle, row(194, 36), "Mondays and Thursdays"),
    (FASTING, FAST + 2, Toggle, row(230, 46), "White days\nThe 13th, 14th and 15th of each Hijri month"),
    (FASTING, FAST + 3, Toggle, row(276, 46), "Arafah and Ashura\n9 Dhul-Hijjah, and 9 and 10 Muharram"),
    (FASTING, SECTION, Label, section(334), "Imsak"),
    (FASTING, 0, Label, [228, 358, 156, 18], "Minutes before Fajr"),
    (FASTING, HINT, Label, [228, 376, 156, 18], "Auto follows the country"),
    (FASTING, IMSAK, Segment, [391, 363, 45, 26], "Auto"),
    (FASTING, IMSAK + 1, Segment, [436, 363, 45, 26], "Off"),
    (FASTING, IMSAK + 2, Segment, [481, 363, 45, 26], "5"),
    (FASTING, IMSAK + 3, Segment, [526, 363, 45, 26], "10"),
    (FASTING, IMSAK + 4, Segment, [571, 363, 44, 26], "15"),
    (FASTING, SECTION, Label, section(410), "Hijri date"),
    (FASTING, 0, Label, [228, 434, 156, 18], "Move the date"),
    (FASTING, HINT, Label, [228, 452, 156, 18], "If your authority differs"),
    (FASTING, HIJRI, Segment, [391, 439, 75, 26], "−1 day"),
    (FASTING, HIJRI + 1, Segment, [466, 439, 74, 26], "Auto"),
    (FASTING, HIJRI + 2, Segment, [540, 439, 75, 26], "+1 day"),
    (FASTING, HINT, Label, [228, 482, 390, 52], "Auto follows the moon by the rule of your place: MABIMS for Indonesia, Malaysia, Singapore and Brunei, Umm al-Qura elsewhere. An official sighting can still differ by a day."),

    (CONTROL, SECTION, Label, section(64), "Control Center"),
    (CONTROL, SHOW_CONTROL, Toggle, row(82, 48), "Show the Control Center\nSwitches, brightness, the volume of each app, screenshots"),
    (CONTROL, SECTION, Label, section(144), "Volume"),
    (CONTROL, 0, Label, [228, 173, 150, 20], "Show a volume as"),
    (CONTROL, NUMBER, Segment, [391, 169, 112, 26], "64%"),
    (CONTROL, NUMBER + 1, Segment, [504, 169, 111, 26], "64"),
    (CONTROL, SECTION, Label, section(216), "Screenshots"),
    (CONTROL, COPY_SHOTS, Toggle, row(234, 48), "Copy each one\nPaste it with Ctrl+V right after"),
    (CONTROL, 0, Label, [228, 291, 180, 18], "Shortcut for an area"),
    (CONTROL, HINT, Label, [228, 309, 180, 18], "Click the field, press the keys"),
    (CONTROL, KEYS, Keys, [414, 293, 142, 30], "None"),
    (CONTROL, KEYS_CLEAR, Button, [560, 294, 58, 28], "Clear"),
    (CONTROL, 0, Label, [228, 346, 58, 20], "Save in"),
    (CONTROL, SHOTS_NAME, Value, [290, 346, 180, 20], ""),
    (CONTROL, SHOTS_CHOOSE, Button, [480, 342, 76, 28], "Choose…"),
    (CONTROL, SHOTS_RESET, Button, [560, 342, 58, 28], "Reset"),
    (CONTROL, SECTION, Label, section(392), "Pictures are saved as PNG in this folder. The notch is not in them."),

    (ABOUT, SECTION, Label, section(64), "Application"),
    (ABOUT, 0, Label, [290, 95, 170, 20], "Zenlid for Windows"),
    (ABOUT, 0, Value, [460, 95, 158, 20], env!("CARGO_PKG_VERSION")),
    (ABOUT, HINT, Label, [290, 117, 328, 18], "Free and open source under the MIT License"),
    (ABOUT, 0, Label, [228, 161, 190, 20], "Made by 0x5zen"),
    (ABOUT, WEBSITE, Button, [466, 156, 152, 30], "zenlid.0x5zen.dev"),
    (ABOUT, UPDATE, Button, [228, 200, 130, 30], "Check for updates"),
    (ABOUT, RELEASES, Button, [363, 200, 98, 30], "Release notes"),
    (ABOUT, LOGS, Button, [466, 200, 76, 30], "Open logs"),
    (ABOUT, TOUR, Button, [547, 200, 71, 30], "Take tour"),
    (ABOUT, SECTION, Label, section(256), "Data sources"),
    (ABOUT, 0, Label, [228, 287, 390, 20], "Where the numbers come from"),
    (ABOUT, HINT, Label, [228, 313, 390, 56], "Claude Code supplies session events and usage limits. Token counts come from local logs. API cost estimates use Anthropic’s published rates."),
    (ABOUT, HINT, Label, [228, 375, 390, 62], "Windows supplies media controls and artwork. Lyrics by LRCLIB.net. Weather by Open-Meteo.com, licensed under CC BY 4.0. Zenlid does not send diagnostics automatically."),
    (ABOUT, SECTION, Label, section(457), "Fonts: Geist and JetBrains Mono, under the SIL Open Font License."),

    (0, MESSAGE, Label, [220, 584, 406, 34], "Loading settings…"),
    (0, CLOSE, Button, [12, 10, 22, 22], "Close"),
];

type Group = (i32, i32, i32, &'static [i32]);
/// Page, top, bottom and boundaries between rows.
const GROUPS: &[Group] = &[
    (GENERAL, 82, 124, &[]),
    (GENERAL, 154, 250, &[202]),
    (GENERAL, 280, 324, &[]),
    (GENERAL, 354, 446, &[400]),
    (GENERAL, 476, 524, &[]),
    (LOOK, 82, 220, &[184]),
    (LOOK, 252, 412, &[370]),
    (LOOK, 442, 566, &[486, 526]),
    (TABS, 82, 478, &[126, 170, 214, 258, 302, 346, 390, 434]),
    (CONTROL, 82, 130, &[]),
    (CONTROL, 162, 202, &[]),
    (CONTROL, 234, 378, &[282, 334]),
    (AGENTS, 82, 234, &[120, 158, 196]),
    (AGENTS, 264, 382, &[302, 342]),
    (AGENTS, 412, 476, &[]),
    (CLAUDE, 82, 198, &[]),
    (CLAUDE, 228, 379, &[]),
    (CLAUDE, 409, 457, &[]),
    (MORE, 82, 294, &[113, 143, 173, 203, 233, 263]),
    (MORE, 326, 451, &[]),
    (ALERTS, 82, 224, &[124, 156, 192]),
    (ALERTS, 248, 348, &[280, 316]),
    (ALERTS, 372, 504, &[404, 434, 470]),
    (ALERTS, 530, 574, &[]),
    (DISPLAY, 82, 286, &[140, 198, 242]),
    (DISPLAY, 318, 454, &[352, 386, 420]),
    (DISPLAY, 484, 572, &[528]),
    (MUSIC, 82, 166, &[124]),
    (MUSIC, 192, 362, &[234, 276, 314]),
    (MUSIC, 388, 486, &[]),
    (TIMER, 82, 130, &[]),
    (TIMER, 160, 368, &[200, 240, 280, 320]),
    (SHELF, 82, 218, &[130, 170]),
    (SHELF, 248, 296, &[]),
    (PRAYER, 82, 128, &[]),
    (PRAYER, 158, 338, &[204]),
    (PRAYER, 366, 412, &[]),
    (PRAYER, 442, 574, &[486, 530]),
    (FASTING, 82, 128, &[]),
    (FASTING, 158, 322, &[194, 230, 276]),
    (FASTING, 352, 400, &[]),
    (FASTING, 428, 540, &[476]),
    (SYSTEM, 82, 130, &[]),
    (SYSTEM, 162, 426, &[198, 234, 270, 306, 342, 378]),
    (ABOUT, 82, 243, &[149, 193]),
    (WEATHER, 82, 170, &[130]),
    (WEATHER, 200, 330, &[248, 288]),
    (ABOUT, 274, 445, &[]),
];
const SEGMENTS: [(i32, [i32; 4]); 13] = [
    (FASTING, [388, 360, 230, 32]),
    (FASTING, [388, 436, 230, 32]),
    (DISPLAY, [388, 490, 230, 32]),
    (DISPLAY, [418, 534, 200, 32]),
    (PRAYER, [388, 491, 230, 32]),
    (LOOK, [388, 186, 230, 32]),
    (LOOK, [388, 489, 230, 32]),
    (LOOK, [388, 529, 230, 32]),
    (CONTROL, [388, 166, 230, 32]),
    (WEATHER, [388, 134, 230, 32]),
    (ALERTS, [388, 436, 230, 32]),
    (GENERAL, [388, 210, 230, 32]),
    (AGENTS, [388, 417, 230, 32]),
];

pub fn groups(page: i32) -> impl Iterator<Item = ([i32; 4], &'static [i32])> {
    GROUPS
        .iter()
        .filter(move |g| g.0 == page)
        .map(|&(_, top, bottom, rows)| ([PANE[0], top, PANE[1], bottom - top], rows))
}

fn imsak_choices() -> impl Iterator<Item = (Option<u32>, i32)> {
    let minutes = IMSAK_MINUTES.into_iter().map(Some);
    std::iter::once(None).chain(minutes).zip(IMSAK..)
}

/// A button with a city that was found. It is only there while it has one.
fn is_result(id: i32) -> bool {
    (RESULT..=LAST_RESULT).contains(&id) || (PRAYER_RESULT..=LAST_PRAYER_RESULT).contains(&id)
}

/// Rounded fields drawn behind borderless edit controls, with the control's ID.
pub fn fields(page: i32) -> impl Iterator<Item = (i32, [i32; 4])> {
    CONTROLS
        .iter()
        .filter(move |c| c.0 == page && matches!(c.2, Edit | List | Keys))
        .map(|c| (c.1, c.3))
        .chain(
            SEGMENTS
                .iter()
                .filter(move |s| s.0 == page)
                .map(|s| (0, s.1)),
        )
}

pub struct Form {
    controls: Vec<HWND>,
    page: Cell<i32>,
    /// The city that the coordinates belong to.
    chosen: RefCell<Option<Place>>,
    /// Every tab ID, including tabs without a page yet.
    order: RefCell<Vec<String>>,
    /// Where each tab row is now, in pixels. It glides to its place in the order.
    tops: Cell<[i32; PAGES.len()]>,
    sound: RefCell<Option<String>>,
    /// The city for the prayer times, when it differs from the weather.
    prayer_place: RefCell<Option<Place>>,
    adhan: RefCell<Option<String>>,
    /// The folder for screenshots, unless it is the usual one.
    shots: RefCell<Option<String>>,
    shortcut: Cell<Option<Shortcut>>,
}

pub type Invalid = (i32, String);

/// Moves one tab to a place among the tabs with a page. The others keep their order.
fn reordered(order: &[String], tab: &str, to: usize) -> Vec<String> {
    let has_page = |id: &String| PAGES.iter().any(|page| page.0 == id);
    let mut shown: Vec<_> = order.iter().filter(|id| has_page(id)).cloned().collect();
    if let Some(from) = shown.iter().position(|id| id == tab) {
        let tab = shown.remove(from);
        shown.insert(to.min(shown.len()), tab);
    }
    let mut shown = shown.into_iter();
    order
        .iter()
        .map(|id| {
            let next = has_page(id).then(|| shown.next()).flatten();
            next.unwrap_or_else(|| id.clone())
        })
        .collect()
}

impl Form {
    pub fn new(parent: HWND) -> Result<Self> {
        let mut controls = Vec::with_capacity(CONTROLS.len());
        for &(_, id, kind, _, title) in CONTROLS {
            let (class, flags) = match kind {
                // SS_NOPREFIX keeps ampersands in diagnostic strings literal.
                Label => (w!("STATIC"), WINDOW_STYLE(0x80)),
                // SS_ENDELLIPSIS shortens long file names.
                Value => (w!("STATIC"), WINDOW_STYLE(0x4082)),
                Middle => (w!("STATIC"), WINDOW_STYLE(0x81)),
                // TBS_NOTICKS
                Slider => (
                    w!("msctls_trackbar32"),
                    WS_TABSTOP | WS_GROUP | WINDOW_STYLE(0x10),
                ),
                Button => (
                    w!("BUTTON"),
                    WS_TABSTOP | WS_GROUP | WINDOW_STYLE(BS_OWNERDRAW as u32),
                ),
                Toggle => (
                    w!("BUTTON"),
                    WS_TABSTOP | WS_GROUP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                ),
                Segment | Tile => {
                    // The first option starts the group that arrow keys move within.
                    let first = if matches!(
                        id,
                        METER
                            | IDLE
                            | UNIT
                            | SOUND_KIND
                            | FACE
                            | HOURS
                            | TINT
                            | SHAPE
                            | ROOM
                            | THEME
                            | REMIND
                            | IMSAK
                            | HIJRI
                            | FPS
                            | SAVING
                            | NUMBER
                    ) {
                        WS_GROUP | WS_TABSTOP
                    } else {
                        WINDOW_STYLE::default()
                    };
                    (
                        w!("BUTTON"),
                        first | WINDOW_STYLE(BS_AUTORADIOBUTTON as u32),
                    )
                }
                Edit | Readout | List | Keys => {
                    let flags = match kind {
                        List => ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
                        Readout | Keys => ES_AUTOHSCROLL | ES_READONLY,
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
            if matches!(kind, Button | Toggle | Segment | Tile) {
                super::skin::adopt(hwnd)?;
            } else if kind == Slider {
                let (low, high) = match id {
                    SCALE => (100, 150),
                    OFFSET => (0, 120),
                    GLASS => (20, 90),
                    _ => (0, 100),
                };
                send(hwnd, TBM_SETRANGE, 0, high << 16 | low);
                send(hwnd, TBM_SETPAGESIZE, 0, 10);
                super::skin::adopt_slider(hwnd)?;
            } else if kind == Keys {
                super::skin::adopt_keys(hwnd)?;
            } else if kind == List {
                send(hwnd, EM_SETLIMITTEXT, 2 * 1024 * 1024, 0);
            }
            controls.push(hwnd);
        }
        Ok(Self {
            controls,
            page: Cell::new(GENERAL),
            chosen: RefCell::default(),
            order: RefCell::default(),
            tops: Cell::default(),
            sound: RefCell::default(),
            prayer_place: RefCell::default(),
            adhan: RefCell::default(),
            shots: RefCell::default(),
            shortcut: Cell::default(),
        })
    }

    pub fn widgets(&self) -> impl Iterator<Item = (HWND, i32, i32, Kind, [i32; 4])> + '_ {
        CONTROLS
            .iter()
            .zip(&self.controls)
            .map(|(&(page, id, kind, rect, _), &hwnd)| {
                // The heading makes room for the way back.
                let [x, y, w, h] = rect;
                let inner = id == HEADING && parent(self.page.get()).is_some();
                let rect = if inner { [x + 32, y, w, h] } else { rect };
                (hwnd, page, id, kind, rect)
            })
    }

    pub fn handle(&self, id: i32) -> HWND {
        self.controls[CONTROLS
            .iter()
            .position(|c| c.1 == id)
            .expect("control ID belongs to the settings form")]
    }

    pub fn page(&self, selected: i32) {
        super::skin::show_page(self.controls[0], selected, || self.show(selected));
    }

    /// Gives the keyboard a control of this page, if the one that had it is gone.
    pub fn refocus(&self, from: i32) {
        let page = self.page.get();
        let id = if parent(from) == Some(page) {
            let tab = PAGES.iter().position(|p| p.3 == Some(from));
            tab.map_or(from, |index| TAB + index as i32)
        } else if parent(page).is_some() {
            BACK
        } else {
            page
        };
        // SAFETY: Both calls are for windows of this thread.
        unsafe {
            if !IsWindowVisible(GetFocus()).as_bool() {
                let _ = SetFocus(Some(self.handle(id)));
            }
        }
    }

    fn show(&self, selected: i32) {
        self.page.set(selected);
        let mut root = selected;
        while let Some(page) = parent(root) {
            root = page;
        }
        for (hwnd, page, id, _, [x, y, w, h]) in self.widgets() {
            // SAFETY: Each control belongs to this UI thread. USERDATA holds only a selection flag.
            unsafe {
                if id == HEADING {
                    let _ = MoveWindow(hwnd, px(x), px(y), px(w), px(h), false);
                }
                if in_sidebar(id) {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, isize::from(id == root));
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, true);
                }
                let unused = if id == PRAYER_PLACE {
                    !self.text(PRAYER_RESULT).is_empty()
                } else if id == BACK {
                    parent(selected).is_none()
                } else {
                    is_result(id) && self.text(id).is_empty()
                };
                let _ = ShowWindow(
                    hwnd,
                    if (page == 0 || page == selected) && !unused {
                        SW_SHOW
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
        self.set(HEADING, title(selected));
        if let Some(up) = parent(selected) {
            self.set(BACK, &format!("Back to {}", title(up)));
        }
    }

    pub fn enable(&self, writable: bool, startup_known: bool, busy: bool) {
        for (hwnd, _, id, kind, _) in self.widgets() {
            let enabled = match kind {
                Label | Value | Middle | Readout => continue,
                Button if (FIRST_PAGE..=ABOUT).contains(&id) || matches!(id, CLOSE | BACK) => true,
                // A row also leads to the page of its tab.
                Toggle if (TAB..=LAST_TAB).contains(&id) => !busy,
                Button if matches!(id, LOGS | RELEASES | WEBSITE | GUIDE | UPDATE | TOUR) => !busy,
                _ => !busy && writable && (id != STARTUP || startup_known),
            };
            // SAFETY: The live controls are owned by the window on this thread.
            unsafe {
                let _ = EnableWindow(hwnd, enabled);
            }
        }
    }

    pub fn links(&self, states: SetupStates) {
        for (row, state) in (0..).zip(states) {
            let caption = match state {
                SetupState::Disabled => "Disabled",
                SetupState::NotFound => "Not found",
                SetupState::Detected => "Detected · setup needed",
                SetupState::Installed if row == 1 => "Installed · review in Codex",
                SetupState::Installed => "Installed",
                SetupState::Failed => "Couldn't update",
            };
            self.set(LINK_STATE + row, caption);
        }
    }

    pub fn setup(&self, cfg: &Config) {
        let (status, button) = if cfg.agents.auto_setup {
            (
                "Checks for supported agents when Zenlid starts.",
                "Scan again",
            )
        } else {
            (
                "Off. Enable once to set up every detected agent.",
                "Enable auto setup",
            )
        };
        self.set(SETUP_STATE, status);
        self.set(SETUP_AGENTS, button);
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

    /// Tabs with a page, in order.
    fn tabs(&self) -> Vec<&'static str> {
        self.order
            .borrow()
            .iter()
            .filter_map(|id| PAGES.iter().map(|page| page.0).find(|page| page == id))
            .collect()
    }

    fn slot(&self, id: i32) -> Option<usize> {
        self.tabs().iter().position(|&tab| {
            PAGES
                .get((id - TAB) as usize)
                .is_some_and(|page| page.0 == tab)
        })
    }

    fn reorder(&self, id: i32, to: usize) {
        let order = reordered(&self.order.borrow(), PAGES[(id - TAB) as usize].0, to);
        self.order.replace(order);
        self.name_tabs();
    }

    /// Says below the name of a tab that it has no room in the bar.
    fn name_tabs(&self) {
        let mut rows: Vec<_> = (TAB..=LAST_TAB).collect();
        rows.sort_by_key(|&id| self.slot(id));
        rows.retain(|&id| self.checked(id));
        let more = rows.split_off(Tabs::in_bar(rows.len()));
        for (id, (_, name, ..)) in (TAB..).zip(PAGES) {
            let text = if more.contains(&id) {
                format!("{name}\nBehind the last icon of the bar")
            } else {
                name.into()
            };
            if self.text(id) != text {
                self.set(id, &text);
            }
        }
    }

    /// Keeps a dragged row under the pointer and gives it the place that it covers.
    pub fn drag_tab(&self, id: i32, top: i32) {
        let Some(slot) = self.slot(id) else { return };
        let (first, last) = (px(tab(0)[1]), px(tab(PAGES.len() as i32 - 1)[1]));
        let top = top.clamp(first, last);
        self.put_tab(id, top);
        let pitch = px(TAB_PITCH).max(1);
        let to = ((top - first + pitch / 2) / pitch) as usize;
        if to != slot {
            self.reorder(id, to);
        }
    }

    pub fn step_tab(&self, id: i32, down: bool) {
        if let Some(slot) = self.slot(id) {
            let to = if down {
                slot + 1
            } else {
                slot.saturating_sub(1)
            };
            self.reorder(id, to);
        }
    }

    fn put_tab(&self, id: i32, top: i32) {
        let [x, _, w, h] = tab(0);
        let mut tops = self.tops.get();
        tops[(id - TAB) as usize] = top;
        self.tops.set(tops);
        // SAFETY: The row is owned by this window on the current thread.
        unsafe {
            let _ = MoveWindow(self.handle(id), px(x), top, px(w), px(h), true);
        }
    }

    /// Moves the rows by a share of the way to their places, except the one that is held.
    /// Returns whether any of them has farther to go.
    pub fn settle_tabs(&self, held: Option<i32>, share: f32) -> bool {
        let mut moving = false;
        for id in TAB..=LAST_TAB {
            let Some(slot) = self.slot(id).filter(|_| held != Some(id)) else {
                continue;
            };
            let goal = px(tab(slot as i32)[1]);
            let left = goal - self.tops.get()[(id - TAB) as usize];
            let step = (left as f32 * share).round() as i32;
            let step = if step == 0 { left.signum() } else { step };
            if step != 0 || share >= 1.0 {
                self.put_tab(id, goal - left + step);
            }
            moving |= step != left;
        }
        moving
    }

    /// The Tab key visits controls in window order, so that follows the visible order. A
    /// dragged row goes on top of the rows that it passes.
    pub fn stack_tabs(&self, held: Option<i32>) {
        let first = CONTROLS
            .iter()
            .position(|c| c.1 == TAB)
            .expect("tab rows belong to the settings form");
        let mut above = self.controls[first - 1];
        let mut rows: Vec<_> = (TAB..=LAST_TAB).collect();
        rows.sort_by_key(|&id| (held != Some(id), self.slot(id)));
        for id in rows {
            let row = self.handle(id);
            // SAFETY: Both controls are children of this window on the current thread.
            unsafe {
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                let _ = SetWindowPos(row, Some(above), 0, 0, 0, 0, flags);
            }
            above = row;
        }
    }

    pub fn volume(&self) -> u32 {
        self.slider(VOLUME)
    }

    fn slider(&self, id: i32) -> u32 {
        send(self.handle(id), TBM_GETPOS, 0, 0).max(0) as u32
    }

    /// Puts a slider of the Display page back to its default.
    pub fn reset(&self, id: i32) {
        self.slide(id, if id == SCALE { DEFAULT_SCALE } else { 0 });
    }

    fn slide(&self, id: i32, value: u32) {
        send(self.handle(id), TBM_SETPOS, 1, value as isize);
        self.show_value(id);
    }

    /// The number beside a slider. The size counts from the default, which is 125 in the file.
    pub fn show_value(&self, id: i32) {
        let value = self.slider(id);
        let (label, text) = match id {
            SCALE => (SCALE_VALUE, format!("{}%", (value * 100 + 62) / 125)),
            OFFSET => (OFFSET_VALUE, value.to_string()),
            GLASS => (GLASS_VALUE, format!("{value}%")),
            _ => (VOLUME_VALUE, format!("{value}%")),
        };
        self.set(label, &text);
    }

    /// The sound settings on the page, for a trial before they are saved.
    pub fn sound(&self, general: &mut General) {
        general.sound_volume = self.volume();
        general.sound_file.clone_from(&self.sound.borrow());
        for (name, id) in ALERT_SOUNDS {
            if self.checked(id) {
                general.alert_sound = name.into();
            }
        }
    }

    pub fn has_sound_file(&self) -> bool {
        self.sound.borrow().is_some()
    }

    pub fn show_sound(&self, general: &General) {
        for (name, id) in ALERT_SOUNDS {
            self.check(id, name == general.alert_sound);
        }
        let name = general.sound_file.as_deref().map(|file| {
            let name = Path::new(file).file_name();
            name.map_or(file.into(), |name| name.to_string_lossy())
        });
        let name = name.as_deref().unwrap_or("No file chosen");
        self.set(SOUND_NAME, name);
        self.sound.replace(general.sound_file.clone());
    }

    /// Each feature has a switch on its own page and one on the Tabs page. Asking for the
    /// Windows location turns the Weather page on as well.
    pub fn mirror(&self, clicked: i32) {
        if clicked == WINDOWS_PLACE && self.checked(WINDOWS_PLACE) {
            return self.show_weather();
        }
        for ((_, _, switch, _), id) in PAGES.into_iter().zip(TAB..) {
            if clicked == id {
                self.check(switch, self.checked(id));
            } else if clicked == switch {
                self.check(id, self.checked(switch));
            }
        }
        self.name_tabs();
    }

    fn check(&self, id: i32, checked: bool) {
        send(self.handle(id), BM_SETCHECK, usize::from(checked), 0);
    }

    /// A city to look up, unless it is the one already chosen.
    pub fn query(&self) -> Option<String> {
        let text = self.text(CITY).trim().to_string();
        let known = |place: &Place| place.name == text;
        let new = !self.chosen.borrow().as_ref().is_some_and(known);
        (new && (2..=100).contains(&text.chars().count())).then_some(text)
    }

    /// Shows search results on the open page.
    pub fn results(&self, places: &[Place], page: i32) {
        let show = |id, on| {
            // SAFETY: The control belongs to this UI thread.
            unsafe {
                let _ = ShowWindow(self.handle(id), if on { SW_SHOW } else { SW_HIDE });
            }
        };
        for (home, first) in [(WEATHER, RESULT), (PRAYER, PRAYER_RESULT)] {
            for (index, id) in (first..first + 3).enumerate() {
                let place = places.get(index).filter(|_| page == home);
                self.set(id, place.map_or("", |place| &place.label));
                show(id, place.is_some());
            }
        }
        // The chosen city makes room for the ones to choose from.
        show(PRAYER_PLACE, page == PRAYER && places.is_empty());
    }

    pub fn choose(&self, place: Option<Place>) {
        let [city, latitude, longitude] = place.as_ref().map_or_else(Default::default, |p| {
            [
                p.name.clone(),
                p.latitude.to_string(),
                p.longitude.to_string(),
            ]
        });
        // The change notification of the city field compares with this.
        self.chosen.replace(place);
        self.set(CITY, &city);
        self.set(LATITUDE, &latitude);
        self.set(LONGITUDE, &longitude);
    }

    /// Choosing a city also turns the page on.
    pub fn prefer_city(&self) {
        self.check(WINDOWS_PLACE, false);
        self.show_weather();
    }

    fn show_weather(&self) {
        self.check(SHOW_WEATHER, true);
        self.mirror(SHOW_WEATHER);
    }

    fn weather(&self, weather: &mut Weather) -> std::result::Result<(), Invalid> {
        weather.enabled = self.checked(SHOW_WEATHER);
        weather.show_closed = self.checked(CLOSED);
        for (unit, id) in UNITS {
            if self.checked(id) {
                weather.unit = unit.into();
            }
        }
        let [latitude, longitude] =
            [LATITUDE, LONGITUDE].map(|id| self.text(id).trim().to_string());
        let position = if latitude.is_empty() && longitude.is_empty() {
            None
        } else {
            let place = latitude.parse().ok().zip(longitude.parse().ok());
            let place = place.filter(|&(latitude, longitude)| valid_place(latitude, longitude));
            Some(place.ok_or_else(|| {
                let reason = "Use a latitude from -90 to 90 and a longitude from -180 to 180.";
                (LATITUDE, reason.into())
            })?)
        };
        let city = self.text(CITY).trim().to_string();
        let matches = |place: &Place| {
            place.name == city && position == Some((place.latitude, place.longitude))
        };
        if !city.is_empty() && !self.chosen.borrow().as_ref().is_some_and(matches) {
            let reason = "Pick a city from the results, or clear it to use the coordinates.";
            return Err((CITY, reason.into()));
        }
        let automatic = self.checked(WINDOWS_PLACE);
        weather.location_mode = if automatic {
            "auto"
        } else if position.is_some() && city.is_empty() {
            "coordinates"
        } else {
            "city"
        }
        .into();
        weather.city = (!city.is_empty()).then_some(city);
        (weather.lat, weather.lon) = position.unzip();
        Ok(())
    }

    fn checked(&self, id: i32) -> bool {
        send(self.handle(id), BM_GETCHECK, 0, 0) == 1
    }

    pub fn load(&self, cfg: &Config, startup: Option<bool>) {
        let notify = &cfg.claude.notify;
        let shown = |id: &str| !cfg.tabs.hidden.iter().any(|hidden| hidden == id);
        for (id, checked) in [
            (STARTUP, startup.unwrap_or(false)),
            (FULLSCREEN, cfg.general.hide_in_fullscreen),
            (SOUNDS, cfg.general.sounds),
            (AUTO_UPDATE, cfg.general.auto_update),
            (MASCOT, cfg.display.mascot),
            (MOODS, cfg.display.moods),
            (HUD, cfg.display.hud),
            (CLIPS, cfg.shelf.clipboard),
            (PART, cfg.system.cpu),
            (PART + 1, cfg.system.memory),
            (PART + 2, cfg.system.gpu),
            (PART + 3, cfg.system.disk),
            (PART + 4, cfg.system.network),
            (PART + 5, cfg.system.uptime),
            (PART + 6, cfg.system.temperature),
            (SHOW_PRAYER, cfg.prayer.enabled && shown("prayer")),
            (TODO, cfg.tasks.enabled && shown("tasks")),
            (SHOW_CONTROL, cfg.control.enabled && shown("control")),
            (NUMBER, cfg.sound.percent_sign),
            (NUMBER + 1, !cfg.sound.percent_sign),
            (COPY_SHOTS, cfg.capture.copy),
            (FROM_WEATHER, cfg.prayer.use_weather_location),
            (HANAFI, cfg.prayer.hanafi),
            (PRAYER_ALERTS, cfg.prayer.alerts),
            (SHOW_FASTING, cfg.fasting.enabled),
            (FAST, cfg.fasting.ramadan),
            (FAST + 1, cfg.fasting.weekly),
            (FAST + 2, cfg.fasting.white_days),
            (FAST + 3, cfg.fasting.arafah_ashura),
            (MINIMAL, cfg.display.minimal),
            (CLOCK, cfg.display.clock),
            (NOTCH_MUSIC, cfg.display.show_music),
            (NOTCH_AGENTS, cfg.display.show_agents),
            (OUTLINE, cfg.display.outline),
            (SHOW_AGENTS, cfg.agents.enabled && shown("agents")),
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
            (AUDIO, cfg.audio.enabled && shown("music")),
            (ARTWORK, cfg.audio.show_artwork),
            (LYRICS, cfg.audio.online_lyrics),
            (CLOSED_LYRICS, cfg.audio.lyrics_closed),
            (EXPANDED_LYRICS, cfg.audio.lyrics_expanded),
            (COUNTDOWN, cfg.timer.enabled && shown("timer")),
            (AUTO_NEXT, cfg.timer.auto_next),
            (SHOW_SHELF, cfg.shelf.enabled && shown("shelf")),
            (AFTER_DRAG, cfg.shelf.remove_after_drag),
            (SHOW_SYSTEM, cfg.system.enabled && shown("system")),
            (SHOW_WEATHER, cfg.weather.enabled && shown("weather")),
            (CLOSED, cfg.weather.show_closed),
            (WINDOWS_PLACE, cfg.weather.location_mode == "auto"),
        ] {
            self.check(id, checked);
        }
        self.order.replace(cfg.tabs.complete());
        for ((_, _, switch, _), id) in PAGES.into_iter().zip(TAB..) {
            self.check(id, self.checked(switch));
        }
        self.name_tabs();
        self.settle_tabs(None, 1.0);
        self.stack_tabs(None);
        for (id, value) in [
            (VOLUME, cfg.general.sound_volume),
            (SCALE, cfg.display.scale),
            (OFFSET, cfg.display.offset_top),
            (GLASS, cfg.display.glass),
        ] {
            self.slide(id, value);
        }
        self.show_sound(&cfg.general);
        self.show_folder(cfg.capture.folder.as_deref());
        self.show_shortcut(cfg.capture.shortcut.as_deref().and_then(Shortcut::parse));
        for (id, value) in [
            (DWELL, cfg.agents.dwell_ms),
            (TRANSITION, cfg.agents.transition_ms),
            (CAPACITY, cfg.shelf.max_items),
            (FOCUS, cfg.timer.focus_min),
            (SHORT_BREAK, cfg.timer.short_break_min),
            (LONG_BREAK, cfg.timer.long_break_min),
            (ROUNDS, cfg.timer.rounds),
        ] {
            self.set(id, &value.to_string());
        }
        for (unit, id) in UNITS {
            let checked = usize::from(unit == cfg.weather.unit);
            send(self.handle(id), BM_SETCHECK, checked, 0);
        }
        let weather = &cfg.weather;
        self.choose(weather.lat.zip(weather.lon).map(|(latitude, longitude)| {
            let name = weather.city.clone().unwrap_or_default();
            Place {
                label: name.clone(),
                name,
                latitude,
                longitude,
            }
        }));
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
        self.set(LYRICS_OFFSET, &cfg.audio.lyrics_offset_ms.to_string());
        self.set(CLI, cfg.claude.cli_path.as_deref().unwrap_or_default());
        let display = &cfg.display;
        for (name, id) in Self::looks() {
            let mine = match id {
                FACE..=LAST_FACE => &display.clock_style,
                TINT..=LAST_TINT => &display.accent,
                SHAPE..ROOM => &display.style,
                THEME..=LAST_THEME => &display.theme,
                FPS..SAVING => &display.fps,
                SAVING.. => &display.power_saving,
                _ => &display.hours,
            };
            self.check(id, name == mine);
        }
        for (width, id) in TITLE_WIDTHS.into_iter().zip(ROOM..) {
            self.check(id, width == display.title_width);
        }
        for (minutes, id) in REMIND_MINUTES.into_iter().zip(REMIND..) {
            self.check(id, minutes == cfg.prayer.remind_minutes);
        }
        for (minutes, id) in imsak_choices() {
            self.check(id, minutes == cfg.fasting.imsak_minutes);
        }
        for (shift, id) in (-1..=1).zip(HIJRI..) {
            self.check(id, shift == cfg.fasting.hijri_shift);
        }
        let prayer = &cfg.prayer;
        self.show_adhan(prayer.sound_file.as_deref());
        self.choose_prayer_place(prayer.lat.zip(prayer.lon).map(|(latitude, longitude)| {
            let name = prayer.city.clone().unwrap_or_default();
            Place {
                label: name.clone(),
                name,
                latitude,
                longitude,
            }
        }));
        for (minutes, id) in IDLE_DELAYS {
            let checked = usize::from(minutes == cfg.general.hide_when_idle_minutes);
            send(self.handle(id), BM_SETCHECK, checked, 0);
        }
        for (name, id) in METERS {
            let checked = usize::from(name == cfg.claude.right_side);
            send(self.handle(id), BM_SETCHECK, checked, 0);
        }
    }

    pub fn accent(&self) -> Option<u32> {
        let mut choices = ACCENTS.into_iter().zip(TINT..);
        choices.find_map(|((_, color), id)| self.checked(id).then_some(color))
    }

    /// Every named choice of a radio group.
    fn looks() -> impl Iterator<Item = (&'static str, i32)> {
        CLOCKS
            .into_iter()
            .zip(FACE..)
            .chain(HOUR_FORMATS)
            .chain(ACCENTS.into_iter().map(|(name, _)| name).zip(TINT..))
            .chain(SHAPES)
            .chain(THEMES.into_iter().zip(THEME..))
            .chain(FRAME_RATES.into_iter().zip(FPS..))
            .chain(["auto", "off", "on"].into_iter().zip(SAVING..))
    }

    pub fn choose_prayer_place(&self, place: Option<Place>) {
        let text = |of: fn(&Place) -> &String| place.as_ref().map_or("", |place| of(place));
        let (name, label) = (
            text(|place| &place.name).to_owned(),
            text(|place| &place.label).to_owned(),
        );
        // The change notification of the city field compares with this.
        self.prayer_place.replace(place);
        self.set(PRAYER_CITY, &name);
        let hint = "Type a city, then click the right one here.";
        self.set(PRAYER_PLACE, if label.is_empty() { hint } else { &label });
    }

    /// A city to look up for the prayer times, unless it is the one already chosen.
    pub fn prayer_query(&self) -> Option<String> {
        let text = self.text(PRAYER_CITY).trim().to_string();
        let place = self.prayer_place.borrow();
        let new = !place.as_ref().is_some_and(|place| place.name == text);
        (new && (2..=100).contains(&text.chars().count())).then_some(text)
    }

    /// A city of its own replaces the one from Weather.
    pub fn own_prayer_place(&self) {
        self.check(FROM_WEATHER, false);
    }

    /// The default size is easy to hit, since the thumb stays there for a while.
    pub fn settle_size(&self, id: i32) {
        let near = self.slider(id).abs_diff(DEFAULT_SCALE);
        if id == SCALE && (1..=2).contains(&near) {
            send(self.handle(id), TBM_SETPOS, 1, DEFAULT_SCALE as isize);
        }
    }

    pub fn adhan(&self) -> Option<String> {
        self.adhan.borrow().clone()
    }

    pub fn show_adhan(&self, file: Option<&str>) {
        let name = file.map(|file| {
            let name = Path::new(file).file_name();
            name.map_or(file.into(), |name| name.to_string_lossy())
        });
        self.set(ADHAN_NAME, name.as_deref().unwrap_or("Zenlid tone"));
        self.adhan.replace(file.map(str::to_owned));
    }

    pub fn show_folder(&self, folder: Option<&str>) {
        self.set(SHOTS_NAME, folder.unwrap_or(r"Pictures\Zenlid"));
        self.shots.replace(folder.map(str::to_owned));
    }

    pub fn shortcut(&self) -> Option<Shortcut> {
        self.shortcut.get()
    }

    /// A shortcut is of no use without the page.
    pub fn turn_on_capture(&self) {
        self.check(SHOW_CONTROL, true);
        self.mirror(SHOW_CONTROL);
    }

    pub fn show_shortcut(&self, keys: Option<Shortcut>) {
        let text = keys.map(|keys| keys.to_string().replace('+', " + "));
        self.set(KEYS, text.as_deref().unwrap_or("None"));
        self.shortcut.set(keys);
    }

    fn fasting(&self, fasting: &mut Fasting) {
        fasting.enabled = self.checked(SHOW_FASTING);
        fasting.ramadan = self.checked(FAST);
        fasting.weekly = self.checked(FAST + 1);
        fasting.white_days = self.checked(FAST + 2);
        fasting.arafah_ashura = self.checked(FAST + 3);
        // A value from the file that is not among the choices stays.
        if let Some((minutes, _)) = imsak_choices().find(|choice| self.checked(choice.1)) {
            fasting.imsak_minutes = minutes;
        }
        if let Some((shift, _)) = (-1..=1).zip(HIJRI..).find(|choice| self.checked(choice.1)) {
            fasting.hijri_shift = shift;
        }
    }

    fn prayer(&self, prayer: &mut Prayer) -> std::result::Result<(), Invalid> {
        prayer.hanafi = self.checked(HANAFI);
        prayer.alerts = self.checked(PRAYER_ALERTS);
        prayer.use_weather_location = self.checked(FROM_WEATHER);
        prayer.sound_file = self.adhan();
        for (minutes, id) in REMIND_MINUTES.into_iter().zip(REMIND..) {
            if self.checked(id) {
                prayer.remind_minutes = minutes;
            }
        }
        if self.text(PRAYER_CITY).trim().is_empty() {
            (prayer.city, prayer.lat, prayer.lon) = (None, None, None);
            return Ok(());
        }
        if self.prayer_query().is_some() {
            let reason = "Pick a city from the results.";
            return Err((PRAYER_CITY, reason.into()));
        }
        if let Some(place) = self.prayer_place.borrow().as_ref() {
            prayer.city = Some(place.name.clone());
            (prayer.lat, prayer.lon) = (Some(place.latitude), Some(place.longitude));
        }
        Ok(())
    }

    /// The middle of a control, in pixels of the window.
    pub fn center(&self, id: i32) -> POINT {
        let place = CONTROLS.iter().find(|spec| spec.1 == id);
        let [x, y, w, h] = place.map_or([0; 4], |spec| spec.3);
        POINT {
            x: px(x + w / 2),
            y: px(y + h / 2),
        }
    }

    pub fn theme(&self) -> Option<Theme> {
        let mut choices = THEMES.into_iter().zip(THEME..);
        choices.find_map(|(name, id)| self.checked(id).then(|| Theme::from_name(name)))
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
        cfg.display.minimal = self.checked(MINIMAL);
        cfg.display.clock = self.checked(CLOCK);
        cfg.display.show_music = self.checked(NOTCH_MUSIC);
        cfg.display.show_agents = self.checked(NOTCH_AGENTS);
        cfg.display.outline = self.checked(OUTLINE);
        cfg.display.mascot = self.checked(MASCOT);
        cfg.display.moods = self.checked(MOODS);
        cfg.display.hud = self.checked(HUD);
        cfg.shelf.clipboard = self.checked(CLIPS);
        cfg.general.auto_update = self.checked(AUTO_UPDATE);
        // A value from another version has no button, and stays until another one is chosen.
        for (name, id) in Self::looks().filter(|(_, id)| self.checked(*id)) {
            let slot = match id {
                FACE..=LAST_FACE => &mut cfg.display.clock_style,
                TINT..=LAST_TINT => &mut cfg.display.accent,
                SHAPE..ROOM => &mut cfg.display.style,
                THEME..=LAST_THEME => &mut cfg.display.theme,
                FPS..SAVING => &mut cfg.display.fps,
                SAVING.. => &mut cfg.display.power_saving,
                _ => &mut cfg.display.hours,
            };
            *slot = name.into();
        }
        for (width, id) in TITLE_WIDTHS.into_iter().zip(ROOM..) {
            if self.checked(id) {
                cfg.display.title_width = width;
            }
        }
        cfg.general.hide_when_idle_minutes = IDLE_DELAYS
            .iter()
            .find(|(_, id)| self.checked(*id))
            .ok_or_else(|| (IDLE, "Choose when to hide the idle notch.".into()))?
            .0;
        cfg.general.sounds = self.checked(SOUNDS);
        self.sound(&mut cfg.general);
        // A tab can also be hidden by hand in the file. Leave that alone until it is turned on.
        let hidden = &original.tabs.hidden;
        let on = |id: &str, switch, before: bool| {
            self.checked(switch) || (before && hidden.iter().any(|known| known == id))
        };
        for (id, _, switch, _) in PAGES {
            if self.checked(switch) {
                cfg.tabs.hidden.retain(|known| known != id);
            }
        }
        if *self.order.borrow() != original.tabs.complete() {
            cfg.tabs.order.clone_from(&self.order.borrow());
        }
        cfg.agents.enabled = on("agents", SHOW_AGENTS, original.agents.enabled);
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
        cfg.display.scale = self.slider(SCALE);
        cfg.display.offset_top = self.slider(OFFSET);
        cfg.display.glass = self.slider(GLASS);
        cfg.audio.enabled = on("music", AUDIO, original.audio.enabled);
        cfg.audio.show_artwork = self.checked(ARTWORK);
        cfg.audio.online_lyrics = self.checked(LYRICS);
        cfg.audio.lyrics_closed = self.checked(CLOSED_LYRICS);
        cfg.audio.lyrics_expanded = self.checked(EXPANDED_LYRICS);
        cfg.audio.lyrics_offset_ms = self
            .text(LYRICS_OFFSET)
            .trim()
            .parse::<i16>()
            .ok()
            .filter(|offset| (-5_000..=5_000).contains(offset))
            .ok_or_else(|| {
                (
                    LYRICS_OFFSET,
                    "Enter a whole number from −5000 to 5000.".into(),
                )
            })?;
        cfg.timer.enabled = on("timer", COUNTDOWN, original.timer.enabled);
        cfg.timer.focus_min = number(FOCUS, "Focus", 5, 120)?;
        cfg.timer.short_break_min = number(SHORT_BREAK, "Short break", 1, 30)?;
        cfg.timer.long_break_min = number(LONG_BREAK, "Long break", 5, 60)?;
        cfg.timer.rounds = number(ROUNDS, "Sessions", 2, 8)?;
        cfg.timer.auto_next = self.checked(AUTO_NEXT);
        cfg.shelf.enabled = on("shelf", SHOW_SHELF, original.shelf.enabled);
        cfg.shelf.max_items = number(CAPACITY, "Items to keep", 1, 30)?;
        cfg.shelf.remove_after_drag = self.checked(AFTER_DRAG);
        cfg.system.enabled = on("system", SHOW_SYSTEM, original.system.enabled);
        let system = &mut cfg.system;
        for (part, id) in [
            &mut system.cpu,
            &mut system.memory,
            &mut system.gpu,
            &mut system.disk,
            &mut system.network,
            &mut system.uptime,
            &mut system.temperature,
        ]
        .into_iter()
        .zip(PART..)
        {
            *part = self.checked(id);
        }
        cfg.prayer.enabled = on("prayer", SHOW_PRAYER, original.prayer.enabled);
        cfg.tasks.enabled = on("tasks", TODO, original.tasks.enabled);
        cfg.control.enabled = on("control", SHOW_CONTROL, original.control.enabled);
        cfg.sound.percent_sign = self.checked(NUMBER);
        cfg.capture.folder.clone_from(&self.shots.borrow());
        cfg.capture.copy = self.checked(COPY_SHOTS);
        cfg.capture.shortcut = self.shortcut.get().map(|keys| keys.to_string());
        self.prayer(&mut cfg.prayer)?;
        self.fasting(&mut cfg.fasting);
        self.weather(&mut cfg.weather)?;
        cfg.weather.enabled = on("weather", SHOW_WEATHER, original.weather.enabled);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_controls_never_straddle_a_card() {
        for &(page, id, _, [x, y, w, h], title) in CONTROLS.iter().filter(|c| c.0 != 0) {
            assert!(
                x >= PANE[0] && x + w <= PANE[0] + PANE[1] && y + h <= FOOTER,
                "{title:?} ({id}) leaves the page"
            );
            let inside = groups(page).any(|([_, top, _, height], _)| {
                assert!(
                    y + h <= top || y >= top + height || (y >= top && y + h <= top + height),
                    "{title:?} ({id}) crosses the edge of a card on page {page}"
                );
                y >= top && y + h <= top + height
            });
            let bare = id == SECTION || (RESULT..=LAST_RESULT).contains(&id) || y < PAGE_TOP;
            assert_eq!(inside, !bare, "{title:?} ({id}) has the wrong background");
        }
    }

    #[test]
    fn every_control_has_its_own_id() {
        let mut ids: Vec<_> = CONTROLS.iter().map(|c| c.1).filter(|id| *id > 0).collect();
        ids.sort_unstable();
        let twice = ids.windows(2).find(|pair| pair[0] == pair[1]);
        assert_eq!(twice, None);
    }

    #[test]
    fn every_page_has_a_name_and_a_way_to_it() {
        for page in FIRST_PAGE..=ABOUT {
            assert!(!title(page).is_empty(), "{page} has no name");
            let button = CONTROLS.iter().find(|c| c.1 == page).map(|c| c.0);
            let row = PAGES.iter().any(|p| p.3 == Some(page));
            match parent(page) {
                None => assert_eq!(button, Some(0), "{page} is not in the sidebar"),
                Some(TABS) => assert!(row, "{page} has no row"),
                Some(up) => assert_eq!(button, Some(up), "{page} has no button"),
            }
        }
    }

    #[test]
    fn a_dragged_tab_keeps_the_other_tabs_in_order() {
        let order: Vec<_> = ["agents", "music", "later", "timer", "shelf"]
            .map(String::from)
            .into();
        let moved = |tab, to| reordered(&order, tab, to).join(" ");
        assert_eq!(moved("agents", 2), "music timer later agents shelf");
        assert_eq!(moved("shelf", 0), "shelf agents later music timer");
        assert_eq!(moved("music", 9), "agents timer later shelf music");
        assert_eq!(moved("later", 0), order.join(" "));
    }
}
