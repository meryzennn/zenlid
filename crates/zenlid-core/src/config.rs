//! Versioned, platform-independent user preferences. Enabling a module never connects a host.

use crate::{hijri::Fasts, pomodoro::Plan, system, weather};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io;

pub const VERSION: u64 = 2;
pub const TABS: [&str; 9] = [
    "agents", "music", "timer", "control", "shelf", "tasks", "system", "weather", "prayer",
];
/// Choices for hiding an idle notch, in minutes. Zero keeps it visible.
pub const IDLE_MINUTES: [u32; 4] = [0, 1, 5, 10];
/// Looks of the time in the notch.
pub const CLOCKS: [&str; 10] = [
    "mono", "sans", "dots", "pixels", "segments", "flip", "nixie", "bubble", "analog", "binary",
];
/// Short, medium, long and longest titles beside the clock.
pub const TITLE_WIDTHS: [u32; 4] = [90, 130, 180, 240];
pub const ACCENTS: [(&str, u32); 6] = [
    ("orange", 0xff9f45),
    ("blue", 0x5aa9ff),
    ("green", 0x5fd38a),
    ("pink", 0xff7ab2),
    ("purple", 0xa78bfa),
    ("silver", 0xd8dbe2),
];
/// Looks of the notch and of Settings. `glass` lets the desktop shine through.
pub const THEMES: [&str; 10] = [
    "black", "graphite", "midnight", "forest", "plum", "light", "glass", "brutal", "terminal",
    "retro",
];
/// Minutes from imsak to Fajr. Zero turns imsak off.
pub const IMSAK_MINUTES: [u32; 4] = [0, 5, 10, 15];
/// Minutes between a reminder and the prayer. Zero turns reminders off.
pub const REMIND_MINUTES: [u32; 4] = [0, 5, 10, 15];
/// Maximum number of per-recording lyric corrections kept in settings.
pub const LYRICS_OFFSET_CAPACITY: usize = 32;
/// Maximum lyric timing correction in either direction.
pub const LYRICS_OFFSET_LIMIT_MS: i16 = 5_000;

// Each object keeps its own unknown keys, including nested provider and notification settings.
macro_rules! section {
    ($name:ident { $($(#[$attr:meta])* $field:ident: $ty:ty = $default:expr),* $(,)? }) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name {
            $($(#[$attr])* pub $field: $ty,)*
            #[serde(flatten)]
            extra: Map<String, Value>,
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)* extra: Map::new() }
            }
        }
    };
}

section!(Config {
    version: u64 = VERSION,
    agents: Agents = Agents::default(),
    general: General = General::default(),
    display: Display = Display::default(),
    claude: Claude = Claude::default(),
    tabs: Tabs = Tabs::default(),
    audio: Audio = Audio::default(),
    timer: Timer = Timer::default(),
    shelf: Shelf = Shelf::default(),
    system: System = System::default(),
    weather: Weather = Weather::default(),
    prayer: Prayer = Prayer::default(),
    fasting: Fasting = Fasting::default(),
    tasks: Tasks = Tasks::default(),
    sound: Sound = Sound::default(),
    capture: Capture = Capture::default(),
    control: ControlCenter = ControlCenter::default(),
    #[serde(skip)]
    recovered: bool = false,
});
section!(Agents {
    enabled: bool = true,
    /// Permission to install and refresh Zenlid's passive hooks on startup.
    auto_setup: bool = false,
    rotation: String = "auto".into(),
    dwell_ms: u32 = 4_000,
    transition_ms: u32 = 320,
    respect_reduced_motion: bool = true,
    show_project_names: bool = false,
    providers: Providers = Providers::default(),
});
section!(Providers {
    codex: bool = false,
    antigravity: bool = false,
    gemini_cli: bool = false,
    copilot_cli: bool = false,
});
section!(General {
    start_with_windows: bool = true,
    hide_in_fullscreen: bool = true,
    hide_when_idle_minutes: u32 = 5,
    sounds: bool = true,
    /// Loudness of alerts and the timer in percent.
    sound_volume: u32 = 100,
    /// What alerts play: `zenlid`, `windows` or `file`.
    alert_sound: String = "zenlid".into(),
    /// The audio file for `alert_sound`. It stays here while another sound is chosen.
    sound_file: Option<String> = None,
    /// Only a click opens the notch, never the pointer alone.
    locked: bool = false,
    language: String = "en".into(),
    /// Looks for a new version on GitHub once a day and installs it.
    auto_update: bool = true,
});
section!(Display {
    monitor: String = "primary".into(),
    scale: u32 = 125,
    offset_top: u32 = 0,
    style: String = "notch".into(),
    /// Draws a thin edge around the notch for contrast.
    outline: bool = true,
    /// Shrinks the closed notch to a clock while nothing plays.
    minimal: bool = false,
    /// What the closed notch shows. The weather has its own `show_closed`.
    clock: bool = true,
    show_music: bool = true,
    show_agents: bool = true,
    /// Shows the volume and Caps Lock for a moment when they change.
    hud: bool = true,
    /// How the time is drawn: one of `CLOCKS`.
    clock_style: String = "mono".into(),
    /// `auto` follows Windows. `12` and `24` do not.
    hours: String = "auto".into(),
    /// Room for a song in the closed notch, in DIP: one of `TITLE_WIDTHS`.
    title_width: u32 = 130,
    /// The color of rings, warnings and highlights: one of `ACCENTS`.
    accent: String = "orange".into(),
    /// Shows a sleepy Zenlid before the notch leaves the screen.
    mascot: bool = true,
    /// Lets the mascot show what is going on: music, work, weather or a prayer.
    moods: bool = true,
    /// One of `THEMES`.
    theme: String = "black".into(),
    /// How dark the glass is, in percent.
    glass: u32 = 55,
    /// Most frames per second: `adaptive`, `30`, `60` or `90`.
    fps: String = "adaptive".into(),
    /// `auto` saves while the PC runs on battery, `on` always and `off` never.
    power_saving: String = "auto".into(),
});
impl Display {
    /// The chosen color, or the default for a name from another version.
    #[must_use]
    pub fn accent_color(&self) -> u32 {
        let known = ACCENTS.iter().find(|(name, _)| *name == self.accent);
        known.map_or(ACCENTS[0].1, |(_, color)| *color)
    }
}
section!(Claude {
    enabled: bool = true,
    cli_path: Option<String> = None,
    thresholds: Vec<u8> = vec![70, 90],
    right_side: String = "five_hour".into(),
    notify: Notify = Notify::default(),
    done_min_seconds: u64 = 30,
    statusline_fallback: bool = false,
    answer_permissions: bool = false,
    show_cost: bool = true,
});
section!(Notify {
    permission: bool = true,
    done: bool = true,
    failed: bool = true,
    limit: bool = true,
    reset: bool = true,
});
section!(Tabs {
    order: Vec<String> = TABS.into_iter().map(String::from).collect(),
    hidden: Vec<String> = Vec::new(),
});

impl Tabs {
    /// As many tabs as the bar has room for beside the button for the rest.
    pub const BAR: usize = 5;

    /// How many of the tabs that are on stand in the bar. One more than fits would only trade
    /// places with the button.
    #[must_use]
    pub fn in_bar(on: usize) -> usize {
        if on > Self::BAR + 1 { Self::BAR } else { on }
    }

    /// The saved order, followed by tabs that it does not know yet.
    #[must_use]
    pub fn complete(&self) -> Vec<String> {
        let missing = TABS
            .iter()
            .filter(|id| !self.order.iter().any(|known| known == *id));
        let mut order = self.order.clone();
        order.extend(missing.map(ToString::to_string));
        order
    }
}

section!(Audio {
    enabled: bool = true,
    ignored_apps: Vec<String> = Vec::new(),
    show_artwork: bool = true,
    lyrics: bool = false,
    /// Shows lyrics from LRCLIB, which gets the names and length of each song.
    online_lyrics: bool = false,
    lyrics_closed: bool = false,
    /// Shows seven lyric rows in the Music panel instead of three.
    lyrics_expanded: bool = false,
    /// Default correction for synchronized lyrics; negative values show them earlier.
    lyrics_offset_ms: i16 = 0,
    /// Opaque local fingerprints and timing corrections; never stores song names or lyrics.
    lyrics_offsets: Vec<(String, i16)> = Vec::new(),
});

impl Audio {
    /// Whether the media worker has to start again.
    #[must_use]
    pub fn restarts(&self, other: &Self) -> bool {
        self.enabled != other.enabled
            || self.ignored_apps != other.ignored_apps
            || self.show_artwork != other.show_artwork
    }
}

section!(Timer {
    enabled: bool = true,
    focus_min: u32 = 25,
    short_break_min: u32 = 5,
    long_break_min: u32 = 15,
    rounds: u32 = 4,
    auto_next: bool = false,
});

impl Timer {
    #[must_use]
    pub fn plan(&self) -> Plan {
        Plan {
            focus: self.focus_min,
            short_break: self.short_break_min,
            long_break: self.long_break_min,
            rounds: self.rounds,
            auto_next: self.auto_next,
        }
    }
}

section!(Tasks {
    enabled: bool = false,
});

section!(Sound {
    /// Writes a volume as `64%` rather than `64`.
    percent_sign: bool = true,
});

impl Sound {
    /// A level from 0 to 1 as the notch writes it.
    #[must_use]
    pub fn number(&self, level: f32) -> String {
        let sign = if self.percent_sign { "%" } else { "" };
        format!("{}{sign}", (level * 100.0).round())
    }
}

section!(Capture {
    /// Where screenshots go. Without one, a folder of Zenlid inside of Pictures.
    folder: Option<String> = None,
    /// Puts every screenshot on the clipboard as well.
    copy: bool = true,
    /// Takes an area from anywhere, like `Ctrl+Shift+S`.
    shortcut: Option<String> = None,
});

section!(ControlCenter {
    enabled: bool = true,
});

// Shelf, Weather, Prayer times and To-do wait until someone turns them on, so that a new
// notch is not crowded.
section!(Shelf {
    enabled: bool = false,
    max_items: u32 = 30,
    remove_after_drag: bool = false,
    /// Keeps the last copies beside the files. It waits for a yes, because people copy secrets.
    clipboard: bool = false,
});

section!(System {
    enabled: bool = true,
    cpu: bool = true,
    memory: bool = true,
    gpu: bool = true,
    disk: bool = true,
    network: bool = true,
    uptime: bool = true,
    temperature: bool = true,
});

/// Choices for `display.fps`.
pub const FRAME_RATES: [&str; 4] = ["adaptive", "30", "60", "90"];

impl Display {
    /// The most frames per second, or none to follow the display.
    #[must_use]
    pub fn frame_cap(&self) -> Option<u32> {
        FRAME_RATES[1..]
            .iter()
            .find(|rate| **rate == self.fps)
            .and_then(|rate| rate.parse().ok())
    }
}

impl System {
    #[must_use]
    pub fn shows(&self, part: system::Part) -> bool {
        match part {
            system::Part::Cpu => self.cpu,
            system::Part::Memory => self.memory,
            system::Part::Gpu => self.gpu,
            system::Part::Disk => self.disk,
        }
    }
}

section!(Prayer {
    enabled: bool = false,
    /// Later Asr of the Hanafi school.
    hanafi: bool = false,
    use_weather_location: bool = true,
    city: Option<String> = None,
    lat: Option<f64> = None,
    lon: Option<f64> = None,
    /// One of `REMIND_MINUTES`.
    remind_minutes: u32 = 10,
    alerts: bool = true,
    /// An audio file for the time of prayer. Without one, Zenlid plays its own tone.
    sound_file: Option<String> = None,
});

// Shown on the Prayer page, so it follows its switch.
section!(Fasting {
    enabled: bool = true,
    /// One of `IMSAK_MINUTES`. Without one, the country decides.
    imsak_minutes: Option<u32> = None,
    ramadan: bool = true,
    /// Mondays and Thursdays.
    weekly: bool = false,
    /// The 13th, 14th and 15th of each Hijri month.
    white_days: bool = false,
    arafah_ashura: bool = false,
    /// Days added to the calculated Hijri date, for people who follow another decision.
    hijri_shift: i32 = 0,
});

impl Fasting {
    #[must_use]
    pub fn fasts(&self) -> Fasts {
        Fasts {
            ramadan: self.ramadan,
            weekly: self.weekly,
            white_days: self.white_days,
            arafah_ashura: self.arafah_ashura,
        }
    }
}

section!(Weather {
    enabled: bool = false,
    location_mode: String = "city".into(),
    city: Option<String> = None,
    lat: Option<f64> = None,
    lon: Option<f64> = None,
    unit: String = "c".into(),
    show_closed: bool = true,
});

impl Weather {
    /// Where to ask for, or nothing while the page is off or no place is known.
    #[must_use]
    pub fn source(&self) -> Option<weather::Source> {
        if !self.enabled {
            None
        } else if self.location_mode == "auto" {
            Some(weather::Source::Windows)
        } else {
            Some(weather::Source::Place(self.lat?, self.lon?))
        }
    }

    #[must_use]
    pub fn place(&self) -> &str {
        match self.location_mode.as_str() {
            "auto" => "Current location",
            "city" => self.city.as_deref().unwrap_or("Saved location"),
            _ => "Saved location",
        }
    }
}

/// Whether this is a full Windows path. The core also runs where such paths mean nothing.
fn absolute(path: &str) -> bool {
    let drive = path.as_bytes().get(..3).is_some_and(|start| {
        start[0].is_ascii_alphabetic() && start[1] == b':' && matches!(start[2], b'\\' | b'/')
    });
    (drive || path.starts_with(r"\\")) && !path.contains(char::is_control)
}

fn invalid(reason: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

impl Config {
    /// The history of copies has its place on the Shelf page, and ends without it.
    #[must_use]
    pub fn keeps_clips(&self) -> bool {
        let hidden = self.tabs.hidden.iter().any(|id| id == "shelf");
        self.shelf.enabled && self.shelf.clipboard && !hidden
    }

    /// Read without writing a migration back. Newer schemas are opaque to this build.
    pub fn from_json(bytes: &[u8]) -> io::Result<Self> {
        let mut value: Value = serde_json::from_slice(bytes)?;
        let doc = value
            .as_object_mut()
            .ok_or_else(|| invalid("Expected a settings object."))?;
        let version = match doc.get("version") {
            None => 1,
            Some(v) => v
                .as_u64()
                .filter(|v| *v > 0)
                .ok_or_else(|| invalid("Invalid settings version."))?,
        };
        if version > VERSION {
            let mut config = Self {
                version,
                ..Self::default()
            };
            config.agents.enabled = false;
            config.audio.enabled = false;
            config.timer.enabled = false;
            config.shelf.enabled = false;
            config.system.enabled = false;
            config.weather.enabled = false;
            config.prayer.enabled = false;
            config.control.enabled = false;
            config.claude.enabled = false;
            return Ok(config);
        }
        if let Some(agents) = doc.get_mut("agents").and_then(Value::as_object_mut) {
            for (key, range) in [("dwell_ms", 2_000..=10_000), ("transition_ms", 150..=600)] {
                if !agents
                    .get(key)
                    .and_then(Value::as_u64)
                    .is_some_and(|v| range.contains(&v))
                {
                    agents.remove(key);
                }
            }
        }
        if let Some(general) = doc.get_mut("general").and_then(Value::as_object_mut) {
            let number = |key| general.get(key).and_then(Value::as_u64);
            let idle = number("hide_when_idle_minutes")
                .is_some_and(|v| IDLE_MINUTES.iter().any(|m| u64::from(*m) == v));
            let volume = number("sound_volume").is_some_and(|v| v <= 100);
            for (key, valid) in [("hide_when_idle_minutes", idle), ("sound_volume", volume)] {
                if !valid {
                    general.remove(key);
                }
            }
            // A build in between only had the file.
            if !general.contains_key("alert_sound")
                && general.get("sound_file").is_some_and(Value::is_string)
            {
                general.insert("alert_sound".into(), "file".into());
            }
        }
        // Sound and Screenshots were pages of their own. They are a part of the Control Center
        // now, which is on until someone turns it off there.
        let mut moved = false;
        let hidden = doc
            .get("tabs")
            .and_then(|tabs| tabs.get("hidden")?.as_array())
            .is_some_and(|hidden| hidden.iter().any(|id| id == "capture"));
        for name in ["sound", "capture"] {
            let Some(page) = doc.get_mut(name).and_then(Value::as_object_mut) else {
                continue;
            };
            let on = page.remove("enabled");
            moved |= on.is_some();
            // Its keys were not in use, so they stay with the programs that have them.
            if name == "capture" && (hidden || on == Some(Value::Bool(false))) {
                page.remove("shortcut");
            }
        }
        let mut config: Self = serde_json::from_value(value)?;
        if moved {
            config.control.enabled = true;
            config.tabs.hidden.retain(|id| id != "control");
        }
        config.version = VERSION;
        config.display.monitor = "primary".into();
        for list in [&mut config.tabs.order, &mut config.tabs.hidden] {
            let mut seen = [false; TABS.len()];
            list.retain_mut(|id| {
                if version == 1 && id == "claude" {
                    *id = "agents".into();
                }
                TABS.iter()
                    .position(|tab| tab == id)
                    .is_some_and(|i| !std::mem::replace(&mut seen[i], true))
            });
        }
        config.validate()?;
        Ok(config)
    }

    /// Applies what changed from `base` to `mine` on top of `theirs`, so two writers of
    /// different settings both keep their change.
    pub fn merged(base: &Self, mine: &Self, theirs: &Self) -> io::Result<Self> {
        fn apply(base: &Value, mine: &Value, theirs: &mut Value) {
            if let (Value::Object(base), Value::Object(mine), Value::Object(theirs)) =
                (base, mine, &mut *theirs)
            {
                for (key, value) in mine {
                    let before = base.get(key).unwrap_or(&Value::Null);
                    if before != value {
                        apply(before, value, theirs.entry(key).or_insert(Value::Null));
                    }
                }
            } else {
                *theirs = mine.clone();
            }
        }
        let mut merged = serde_json::to_value(theirs)?;
        apply(
            &serde_json::to_value(base)?,
            &serde_json::to_value(mine)?,
            &mut merged,
        );
        Self::from_json(&serde_json::to_vec(&merged)?)
    }

    pub fn read_only(&self) -> bool {
        self.version > VERSION
    }

    /// Check edits before committing them, without silently correcting user input.
    pub fn validate(&self) -> io::Result<()> {
        if self.version != VERSION {
            return Err(invalid(
                "This settings version cannot be saved by this build.",
            ));
        }
        if !matches!(self.agents.rotation.as_str(), "auto" | "off")
            || !(2_000..=10_000).contains(&self.agents.dwell_ms)
            || !(150..=600).contains(&self.agents.transition_ms)
        {
            return Err(invalid(
                "Use 2000–10000 ms between cards and 150–600 ms for transitions.",
            ));
        }
        if !(100..=150).contains(&self.display.scale) || self.display.offset_top > 120 {
            return Err(invalid(
                "Use a scale of 100–150% and a top offset of 0–120 DIP.",
            ));
        }
        if !matches!(
            self.general.alert_sound.as_str(),
            "zenlid" | "windows" | "file"
        ) {
            return Err(invalid(
                "Choose the Zenlid sound, the Windows sound or a file.",
            ));
        }
        if !IDLE_MINUTES.contains(&self.general.hide_when_idle_minutes) {
            return Err(invalid(
                "Hide the idle notch after 1, 5 or 10 minutes, or never.",
            ));
        }
        let thresholds = &self.claude.thresholds;
        if thresholds.is_empty()
            || thresholds.iter().any(|v| !(1..=100).contains(v))
            || thresholds.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(invalid(
                "Enter increasing, unique percentages from 1 to 100, e.g. 70, 90.",
            ));
        }
        if !matches!(
            self.claude.right_side.as_str(),
            "five_hour" | "weekly" | "status"
        ) {
            return Err(invalid(
                "Choose the five-hour limit, weekly limit or status.",
            ));
        }
        for list in [&self.tabs.order, &self.tabs.hidden] {
            if list
                .iter()
                .enumerate()
                .any(|(i, id)| !TABS.contains(&id.as_str()) || list[..i].contains(id))
            {
                return Err(invalid("Tab names must be known and unique."));
            }
        }
        if !(5..=120).contains(&self.timer.focus_min)
            || !(1..=30).contains(&self.timer.short_break_min)
            || !(5..=60).contains(&self.timer.long_break_min)
            || !(2..=8).contains(&self.timer.rounds)
        {
            return Err(invalid(
                "Use 5–120 min of focus, breaks of 1–30 and 5–60 min, and 2–8 sessions.",
            ));
        }
        let place = match (self.weather.lat, self.weather.lon) {
            (Some(latitude), Some(longitude)) => weather::valid_place(latitude, longitude),
            (None, None) => true,
            _ => false,
        };
        if !place
            || !matches!(
                self.weather.location_mode.as_str(),
                "city" | "coordinates" | "auto"
            )
            || !matches!(self.weather.unit.as_str(), "c" | "f")
            || self
                .weather
                .city
                .as_deref()
                .is_some_and(|s| s.trim().is_empty() || s.contains(char::is_control))
        {
            return Err(invalid("Choose a city or enter valid coordinates."));
        }
        if self
            .capture
            .folder
            .as_deref()
            .is_some_and(|folder| !absolute(folder))
        {
            return Err(invalid("Choose a folder on this PC or the network."));
        }
        if !(1..=30).contains(&self.shelf.max_items) {
            return Err(invalid("Shelf capacity must be between 1 and 30 items."));
        }
        if self
            .audio
            .ignored_apps
            .iter()
            .any(|app| app.trim().is_empty() || app.contains(char::is_control))
        {
            return Err(invalid("Enter an app name or ID on each line."));
        }
        let offsets = &self.audio.lyrics_offsets;
        if !(-LYRICS_OFFSET_LIMIT_MS..=LYRICS_OFFSET_LIMIT_MS)
            .contains(&self.audio.lyrics_offset_ms)
            || offsets.len() > LYRICS_OFFSET_CAPACITY
            || offsets.iter().enumerate().any(|(i, (key, offset))| {
                key.len() != 16
                    || !key
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                    || *offset == 0
                    || !(-LYRICS_OFFSET_LIMIT_MS..=LYRICS_OFFSET_LIMIT_MS).contains(offset)
                    || offsets[..i].iter().any(|(known, _)| known == key)
            })
        {
            return Err(invalid("Lyric timing preferences are invalid."));
        }
        if self
            .claude
            .cli_path
            .as_deref()
            .is_some_and(|s| s.trim().is_empty() || s.contains(char::is_control))
        {
            return Err(invalid("Use a Claude executable path or leave it blank."));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_writers_keep_their_own_change() {
        let base = Config::default();
        let (mut mine, mut theirs) = (base.clone(), base.clone());
        mine.general.sound_volume = 40;
        mine.general.sound_file = Some("C:\\a.mp3".into());
        theirs.timer.focus_min = 50;
        theirs.general.hide_when_idle_minutes = 1;
        let merged = Config::merged(&base, &mine, &theirs).unwrap();
        assert_eq!(merged.general.sound_volume, 40);
        assert_eq!(merged.general.sound_file, mine.general.sound_file);
        assert_eq!(merged.timer.focus_min, 50);
        assert_eq!(merged.general.hide_when_idle_minutes, 1);
    }

    #[test]
    fn a_sound_file_from_before_the_choice_stays_in_use() {
        let sound = |json: &str| {
            Config::from_json(json.as_bytes())
                .unwrap()
                .general
                .alert_sound
        };
        assert_eq!(
            sound(r#"{"version":2,"general":{"sound_file":"C:\\a.mp3"}}"#),
            "file"
        );
        assert_eq!(
            sound(r#"{"version":2,"general":{"sound_file":null}}"#),
            "zenlid"
        );
    }
    use serde_json::json;

    #[test]
    fn migration_preserves_preferences_and_nested_unknowns_without_connecting() {
        let config = Config::from_json(
            br#"{
            "version":1, "custom":[1,2], "agents":{"providers":{"other":true}},
            "tabs":{"order":["music","claude","agents","music"],"hidden":["agents","claude"]},
            "claude":{"enabled":false,"notify":{"future":42,"done":false},"extra":"ok"},
            "audio":{"show_artwork":false}, "display":{"monitor":"cursor"}
        }"#,
        )
        .unwrap();
        let result = serde_json::to_value(&config).unwrap();
        assert_eq!(result["custom"], json!([1, 2]));
        assert_eq!(result["agents"]["providers"]["other"], true);
        assert_eq!(result["claude"]["notify"]["future"], 42);
        assert_eq!(result["claude"]["extra"], "ok");
        assert_eq!(config.tabs.order, ["music", "agents"]);
        assert_eq!(config.tabs.hidden, ["agents"]);
        assert_eq!(config.display.monitor, "primary");
        assert!(
            !config.claude.enabled && !config.claude.notify.done && !config.agents.providers.codex
        );
        assert!(!config.audio.show_artwork && !config.audio.online_lyrics);
    }

    #[test]
    fn future_schema_is_read_only_even_with_changed_field_types() {
        let config = Config::from_json(br#"{"version":3,"agents":"different"}"#).unwrap();
        assert!(config.read_only() && config.validate().is_err());
        assert!(!config.claude.enabled && !config.audio.enabled);
    }

    #[test]
    fn an_older_tab_order_gains_new_tabs_at_the_end() {
        let config = Config::from_json(
            br#"{"version":2,"tabs":{"order":["timer","tasks","agents","music","shelf"]}}"#,
        )
        .unwrap();
        let complete = config.tabs.complete();
        assert_eq!(
            complete,
            [
                "timer", "tasks", "agents", "music", "shelf", "control", "system", "weather",
                "prayer"
            ]
        );
        assert_eq!(Tabs::default().complete(), TABS);
    }

    #[test]
    fn sound_and_screenshots_moved_into_the_control_center() {
        let old = br#"{"version":2,"sound":{"enabled":true,"percent_sign":false},
            "capture":{"enabled":false,"copy":false,"shortcut":"Ctrl+Shift+S"},"control":{"enabled":false},
            "tabs":{"order":["sound","control","timer"],"hidden":["capture","control"]}}"#;
        let mut config = Config::from_json(old).unwrap();
        assert!(config.control.enabled && !config.sound.percent_sign && !config.capture.copy);
        assert!(config.capture.shortcut.is_none(), "it was not in use");
        assert_eq!(config.tabs.order, ["control", "timer"]);
        assert!(config.tabs.hidden.is_empty());
        let used = br#"{"version":2,"capture":{"enabled":true,"shortcut":"Ctrl+Shift+S"}}"#;
        let used = Config::from_json(used).unwrap();
        assert_eq!(used.capture.shortcut.as_deref(), Some("Ctrl+Shift+S"));
        // Turned off after that, it stays off.
        config.control.enabled = false;
        let saved = serde_json::to_vec(&config).unwrap();
        assert!(!Config::from_json(&saved).unwrap().control.enabled);

        let mut config = Config::from_json(br#"{"version":2,"audio":{"enabled":true}}"#).unwrap();
        assert!(config.control.enabled);
        assert_eq!(config.sound.number(0.637), "64%");
        config.sound.percent_sign = false;
        assert_eq!(config.sound.number(1.0), "100");
        for (folder, fits) in [
            (r"D:\Pictures\é", true),
            (r"\\server\share", true),
            ("", false),
            (r"Pictures", false),
            ("C:\\a\nb", false),
        ] {
            config.capture.folder = Some(folder.into());
            assert_eq!(config.validate().is_ok(), fits, "{folder:?}");
        }
    }

    #[test]
    fn default_notch_uses_full_design_grid() {
        assert_eq!(Display::default().scale, 125);
    }

    #[test]
    fn notch_outline_defaults_on_and_round_trips() {
        let old = Config::from_json(br#"{"version":2,"display":{"scale":125}}"#)
            .expect("older settings load");
        assert!(old.display.outline);

        let mut config = old;
        config.display.outline = false;
        let saved = serde_json::to_vec(&config).expect("settings serialize");
        let restored = Config::from_json(&saved).expect("saved outline restores");
        assert!(!restored.display.outline);
    }

    #[test]
    fn unknown_idle_delay_falls_back_without_losing_other_settings() {
        for (saved, expected) in [("0", 0), ("10", 10), ("7", 5), ("-1", 5), ("\"soon\"", 5)] {
            let json = format!(
                r#"{{"version":2,"general":{{"sounds":false,"hide_when_idle_minutes":{saved}}}}}"#
            );
            let config = Config::from_json(json.as_bytes()).unwrap();
            assert_eq!(config.general.hide_when_idle_minutes, expected, "{saved}");
            assert!(!config.general.sounds);
        }
    }

    #[test]
    fn invalid_card_timing_falls_back_without_losing_other_settings() {
        let config = Config::from_json(
            br#"{"agents":{"dwell_ms":-1,"transition_ms":50000,"enabled":false}}"#,
        )
        .unwrap();
        assert_eq!(config.agents.dwell_ms, 4000);
        assert_eq!(config.agents.transition_ms, 320);
        assert!(!config.agents.enabled);
    }

    #[test]
    fn lyric_row_preference_defaults_off_and_round_trips() {
        let mut config = Config::from_json(br#"{"audio":{"online_lyrics":true}}"#)
            .expect("older settings load without a row preference");
        assert!(!config.audio.lyrics_expanded);
        config.audio.lyrics_expanded = true;
        let saved = serde_json::to_vec(&config).expect("settings serialize");
        let restored = Config::from_json(&saved).expect("saved row preference restores");
        assert!(restored.audio.lyrics_expanded);
    }

    #[test]
    fn default_lyric_offset_is_bounded() {
        let mut config = Config::default();
        config.audio.lyrics_offset_ms = -LYRICS_OFFSET_LIMIT_MS;
        let saved = serde_json::to_vec(&config).expect("settings serialize");
        let restored = Config::from_json(&saved).expect("saved sync offset restores");
        assert_eq!(restored.audio.lyrics_offset_ms, -LYRICS_OFFSET_LIMIT_MS);

        for offset in [-LYRICS_OFFSET_LIMIT_MS, LYRICS_OFFSET_LIMIT_MS] {
            config.audio.lyrics_offset_ms = offset;
            assert!(config.validate().is_ok());
        }
        for offset in [-LYRICS_OFFSET_LIMIT_MS - 1, LYRICS_OFFSET_LIMIT_MS + 1] {
            config.audio.lyrics_offset_ms = offset;
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn lyric_offsets_accept_only_bounded_unique_fingerprints() {
        let mut config = Config::default();
        config.audio.lyrics_offsets = vec![("0123456789abcdef".into(), 5_000)];
        assert!(config.validate().is_ok());
        let saved = serde_json::to_vec(&config).expect("settings serialize");
        let restored = Config::from_json(&saved).expect("saved lyric correction restores");
        assert_eq!(restored.audio.lyrics_offsets, config.audio.lyrics_offsets);

        for offsets in [
            vec![("0123456789abcdef".into(), -5_001)],
            vec![("0123456789abcdef".into(), i16::MIN)],
            vec![("not-a-fingerprint".into(), 100)],
            vec![
                ("0123456789abcdef".into(), 100),
                ("0123456789abcdef".into(), 200),
            ],
            (0..=LYRICS_OFFSET_CAPACITY)
                .map(|index| (format!("{index:016x}"), 100))
                .collect(),
        ] {
            config.audio.lyrics_offsets = offsets;
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn out_of_range_or_ambiguous_values_do_not_reach_the_app() {
        for input in [
            r#"{"claude":{"thresholds":[10,10]}}"#,
            r#"{"claude":{"thresholds":[100,90]}}"#,
            r#"{"claude":{"thresholds":[0,101]}}"#,
            r#"{"display":{"scale":151}}"#,
            r#"{"display":{"offset_top":121}}"#,
            r#"{"shelf":{"max_items":0}}"#,
            r#"{"general":{"sounds":"no"}}"#,
            r#"{"version":0}"#,
        ] {
            assert!(Config::from_json(input.as_bytes()).is_err(), "{input}");
        }
    }
}
