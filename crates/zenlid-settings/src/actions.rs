//! Blocking operations run only on the worker, never inside the window procedure.

use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, LPARAM, WPARAM},
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_SZ, RegDeleteKeyValueW,
            RegGetValueW, RegSetKeyValueW,
        },
        UI::{
            Shell::{ExtractIconExW, ShellExecuteW},
            WindowsAndMessaging::{
                DestroyIcon, FindWindowW, HICON, PostMessageW, RegisterWindowMessageW,
                SW_SHOWNORMAL,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};
use zenlid_core::config::Config;
use zenlid_hook::{
    config, connection,
    links::{self, Setup, SetupStates},
    update::{self, Release},
};

pub enum Action {
    Load,
    Save {
        previous: Box<Config>,
        draft: Box<Config>,
        startup_change: Option<bool>,
    },
    Inspect {
        cli: Option<String>,
        check_version: bool,
    },
    Setup(Box<Config>, Setup),
    Agents {
        config: Box<Config>,
    },
    OpenLogs,
    InstallGuide,
    Releases,
    Check,
    Install(Release),
}

pub enum Outcome {
    Loaded(Box<Config>, io::Result<bool>, Option<ClaudeIcon>),
    /// The last part tells whether someone else had changed the file in the meantime.
    Saved(Box<Config>, Option<bool>, bool),
    Inspected(Diagnostics),
    Agents(SetupStates),
    SetupChanged(Box<Config>, SetupStates, Setup),
    /// The version to install, or nothing when this one is the newest.
    Latest(Option<Release>),
    Installing,
    Opened,
}

/// Owned Win32 icon. USER handles can cross threads; the integer is not a pointer to Rust data.
pub struct ClaudeIcon(usize);

impl ClaudeIcon {
    fn load(configured: Option<&str>) -> Option<Self> {
        let exe = connection::find_cli(configured)?;
        let mut icon = HICON::default();
        // SAFETY: The terminated path and the one-icon output slot live through the call.
        let copied =
            unsafe { ExtractIconExW(&HSTRING::from(exe.as_path()), 0, Some(&mut icon), None, 1) };
        if icon.is_invalid() {
            return None;
        }
        (copied == 1).then_some(Self(icon.0 as usize))
    }

    pub fn handle(&self) -> HICON {
        HICON(self.0 as _)
    }
}

impl Drop for ClaudeIcon {
    fn drop(&mut self) {
        // SAFETY: ExtractIconExW handed ownership of this handle to us.
        unsafe {
            let _ = DestroyIcon(self.handle());
        }
    }
}

impl Action {
    pub fn execute(self) -> io::Result<Outcome> {
        match self {
            Self::Load => {
                let cfg = config::load()?;
                let icon = ClaudeIcon::load(cfg.claude.cli_path.as_deref());
                Ok(Outcome::Loaded(Box::new(cfg), startup(None), icon))
            }
            Self::Save {
                previous,
                mut draft,
                startup_change,
            } => {
                draft.validate()?;
                let restore = if let Some(enable) = startup_change {
                    let was_enabled = startup(Some(enable))?;
                    (was_enabled != enable).then_some(was_enabled)
                } else {
                    None
                };
                let mut merged = false;
                let saved = config::save_if_unchanged(&previous, &draft).or_else(|error| {
                    // The notch saves too, for example the length of a focus session.
                    let latest = config::load()?;
                    if latest == *previous {
                        return Err(error);
                    }
                    *draft = Config::merged(&previous, &draft, &latest)?;
                    merged = true;
                    config::save_if_unchanged(&latest, &draft)
                });
                if let Err(error) = saved {
                    if let Some(was_enabled) = restore
                        && startup(Some(was_enabled)).is_err()
                    {
                        return Err(io::Error::other(format!(
                            "{error} Check Windows startup: the previous entry could not be restored."
                        )));
                    }
                    return Err(error);
                }
                draft.recovered = false;
                notify();
                Ok(Outcome::Saved(draft, startup_change, merged))
            }
            Self::Inspect { cli, check_version } => Ok(Outcome::Inspected(Diagnostics::read(
                cli.as_deref(),
                check_version,
            ))),
            Self::Setup(mut cfg, mode) => {
                let states = links::manage(&mut cfg, mode)?;
                notify();
                Ok(Outcome::SetupChanged(cfg, states, mode))
            }
            Self::Agents { config } => Ok(Outcome::Agents(links::states(&config))),
            Self::OpenLogs => {
                let logs = local()?.join("logs");
                fs::create_dir_all(&logs)?;
                open(&HSTRING::from(logs.as_path()))
            }
            Self::InstallGuide => open(w!("https://code.claude.com/docs/en/setup")),
            Self::Check => update::latest().map(Outcome::Latest),
            Self::Install(release) => {
                update::install(&update::download(&release)?)?;
                Ok(Outcome::Installing)
            }
            Self::Releases => open(w!("https://github.com/meryzennn/zenlid/releases")),
        }
    }
}

fn notify() {
    tell(0);
}

/// Asks the notch for the tour. Returns whether it runs.
pub fn show_tour() -> bool {
    tell(1)
}

/// The notch reads its settings again, or shows the tour if `what` is 1.
fn tell(what: usize) -> bool {
    // SAFETY: Static class, title and registered-message strings; no pointers cross processes.
    unsafe {
        let message = RegisterWindowMessageW(w!("Zenlid.Config.Changed"));
        message != 0
            && FindWindowW(w!("Zenlid.Preview"), w!("Zenlid Preview")).is_ok_and(|hwnd| {
                PostMessageW(Some(hwnd), message, WPARAM(what), LPARAM(0)).is_ok()
            })
    }
}

fn local() -> io::Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Zenlid"))
        .ok_or_else(|| io::Error::other("Windows Local AppData is unavailable."))
}

fn open(target: impl windows::core::Param<PCWSTR>) -> io::Result<Outcome> {
    // SAFETY: Callers supply only fixed HTTPS destinations or the local logs directory, with no arguments.
    let result = unsafe { ShellExecuteW(None, w!("open"), target, None, None, SW_SHOWNORMAL) };
    if result.0 as isize <= 32 {
        return Err(io::Error::other("Windows could not open this location."));
    }
    Ok(Outcome::Opened)
}

// Writes only after an explicit change. Never change another installation's Run command.
fn startup(change: Option<bool>) -> io::Result<bool> {
    const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: PCWSTR = w!("Zenlid");
    let app = env::current_exe()?.with_file_name("zenlid.exe");
    let app_path = app
        .to_str()
        .ok_or_else(|| io::Error::other("Invalid Zenlid path."))?;
    let command = HSTRING::from(format!("\"{app_path}\""));
    let size = ((command.len() + 1) * 2) as u32;
    let mut data = [0u16; 261];
    let mut bytes = size_of_val(&data) as u32;
    // SAFETY: HKCU is predefined. The read buffer has `bytes` bytes, and the write includes the trailing NUL.
    unsafe {
        let result = RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ | RRF_NOEXPAND,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut bytes),
        );
        let installed = result != ERROR_FILE_NOT_FOUND;
        if installed {
            result.ok().map_err(io::Error::other)?;
            if bytes != size || data.get(..command.len()) != Some(&command[..]) {
                return Err(io::Error::other(
                    "A different startup command uses the name Zenlid. Nothing changed.",
                ));
            }
        }
        match change {
            Some(true) if !installed => {
                if !app.is_file() || command.len() > 260 {
                    return Err(io::Error::other(
                        "Windows startup needs zenlid.exe beside Settings and a path under 260 characters.",
                    ));
                }
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    NAME,
                    REG_SZ.0,
                    Some(command.as_ptr().cast()),
                    size,
                )
                .ok()
                .map_err(io::Error::other)?;
            }
            Some(false) if installed => RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
                .ok()
                .map_err(io::Error::other)?,
            _ => {}
        }
        Ok(installed)
    }
}

pub struct Diagnostics {
    pub path: String,
    pub version: String,
    pub hooks: String,
    pub recent: String,
    pub found: bool,
}

impl Diagnostics {
    fn read(configured: Option<&str>, check_version: bool) -> Self {
        let cli = connection::find_cli(configured);
        let connected = connection::is_connected();
        let hooks = if connected {
            "Connected"
        } else {
            "Not connected"
        };
        let fallback = if connection::statusline_installed() {
            "installed"
        } else {
            "off"
        };
        let version = match cli.as_deref() {
            Some(exe) => version(exe, check_version),
            None => "Unavailable".into(),
        };
        Self {
            path: cli
                .as_ref()
                .map(|p| clean(&p.to_string_lossy()))
                .unwrap_or_else(|| "Claude Code not found".into()),
            found: cli.is_some(),
            version,
            hooks: format!("Hooks: {hooks}   ·   Status line: {fallback}"),
            recent: recent_status().unwrap_or_else(|| {
                "Last event: —\r\nLast limits: —  ·  No local diagnostics".into()
            }),
        }
    }
}

/// What the last check found, and the file it belongs to.
#[derive(Deserialize, Serialize)]
struct Checked {
    path: PathBuf,
    modified: SystemTime,
    version: String,
}

/// The version stays known after the first check. A program that has changed since is asked
/// again, and one that was never checked is left alone.
fn version(exe: &Path, check: bool) -> String {
    let modified = fs::metadata(exe).and_then(|file| file.modified());
    let store = local().map(|local| local.join("claude.json"));
    let known: Option<Checked> = store
        .as_ref()
        .ok()
        .and_then(|store| fs::read(store).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    if let Some(known) = known.as_ref().filter(|_| !check)
        && known.path == exe
        && modified.as_ref().is_ok_and(|at| *at == known.modified)
    {
        return clean(&known.version);
    }
    if !check && known.is_none() {
        return "Not checked".into();
    }
    match connection::version(exe) {
        Ok(version) => {
            if let (Ok(store), Ok(modified)) = (store, modified) {
                let checked = Checked {
                    path: exe.to_owned(),
                    modified,
                    version: version.clone(),
                };
                // Without the file, the next visit only has to ask again.
                if let (Some(folder), Ok(bytes)) = (store.parent(), serde_json::to_vec(&checked)) {
                    let _ = fs::create_dir_all(folder).and_then(|()| fs::write(&store, bytes));
                }
            }
            clean(&version)
        }
        Err(error) => format!("Check failed: {}", clean(&error.to_string())),
    }
}

pub fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() && !matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).collect()
}

#[derive(Deserialize)]
struct Status {
    last_event_source: Option<String>,
    last_event_at: Option<i64>,
    last_limits_at: Option<i64>,
    limits_status: Option<String>,
}

fn recent_status() -> Option<String> {
    let file = fs::File::open(local().ok()?.join("status.json")).ok()?;
    let status: Status = serde_json::from_reader((&file).take(16 * 1024)).ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    let limits = status.limits_status.as_deref().filter(|s| !s.is_empty());
    let last_limits = if status.last_limits_at.is_none() {
        let modified = file
            .metadata()
            .ok()?
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .ok()?;
        match limits.filter(|_| (0..=900).contains(&(now - modified.as_secs() as i64))) {
            Some(reason) => format!("—  ·  {}", clean(reason)),
            None => "—".into(),
        }
    } else {
        age(now, status.last_limits_at, Some(limits.unwrap_or("Read")))
    };
    Some(format!(
        "Last event: {}\r\nLast limits: {last_limits}",
        age(
            now,
            status.last_event_at,
            status.last_event_source.as_deref()
        )
    ))
}

fn age(now: i64, time: Option<i64>, label: Option<&str>) -> String {
    let Some(time) = time.filter(|t| (1..=now).contains(t)) else {
        return "—".into();
    };
    let seconds = now - time;
    let age = match seconds {
        0..60 => format!("{seconds}s ago"),
        60..3600 => format!("{}m ago", seconds / 60),
        _ => format!("{}h ago", seconds / 3600),
    };
    if seconds > 6 * 3600 {
        return format!("—  ·  {age} (expired)");
    }
    let stale = if seconds > 900 { " (stale)" } else { "" };
    format!("{}  ·  {age}{stale}", clean(label.unwrap_or("Unknown")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_do_not_imply_freshness_for_expired_or_future_data() {
        assert_eq!(age(30000, Some(30001), Some("Online")), "—");
        assert_eq!(
            age(30000, Some(1), Some("Online")),
            "—  ·  8h ago (expired)"
        );
        assert_eq!(
            age(30000, Some(29000), Some("C\u{202e}LI\r\n")),
            "CLI  ·  16m ago (stale)"
        );
    }
}
