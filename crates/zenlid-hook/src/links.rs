//! Manages passive host hooks after opt-in, without changing any foreign entries.

use crate::{
    config,
    connection::{self, rewrite, snapshot},
};
use std::{
    env, io,
    path::{Path, PathBuf},
};
use zenlid_core::{
    agents::{Hooks, Host, Links},
    config::Config,
};

/// First words of the extension, by which it is recognized after an update of Zenlid.
const MARK: &[u8] = b"// Installed by Zenlid.";

fn absolute(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// The folder where an agent keeps its settings, even if it does not exist.
/// An explicit but unusable choice never falls back to another profile.
fn folder(host: Host) -> Option<PathBuf> {
    let home = || absolute("USERPROFILE");
    let chosen = |name: &str, default: &str| match env::var_os(name) {
        Some(_) => absolute(name),
        None => home().map(|home| home.join(default)),
    };
    match host {
        Host::Claude => connection::profile_dir(),
        Host::Codex => chosen("CODEX_HOME", ".codex"),
        Host::Antigravity => home().map(|home| home.join(r".gemini\config")),
        Host::Omp => chosen("PI_CODING_AGENT_DIR", r".omp\agent"),
        Host::OpenCode => {
            chosen("XDG_CONFIG_HOME", ".config").map(|config| config.join("opencode"))
        }
        Host::Cursor => home().map(|home| home.join(".cursor")),
        // Pi and Oh My Pi both read this variable, so only one of them can be moved with it.
        Host::Pi => home().map(|home| home.join(r".pi\agent")),
    }
}

fn file(host: Host) -> io::Result<PathBuf> {
    let name = match host {
        Host::Omp | Host::Pi => r"extensions\zenlid.js",
        Host::OpenCode => r"plugins\zenlid.js",
        _ => "hooks.json",
    };
    folder(host)
        .map(|folder| folder.join(name))
        .ok_or_else(|| io::Error::other("The settings folder of this agent is not usable."))
}

fn hooks(host: Host) -> io::Result<Hooks> {
    let helper = env::current_exe()?.with_file_name("zenlid-hook.exe");
    if !helper.is_file() {
        return Err(io::Error::other(
            "Reinstall Zenlid: zenlid-hook.exe is missing.",
        ));
    }
    let helper = helper
        .to_str()
        .ok_or_else(|| io::Error::other("Invalid Zenlid installation path."))?;
    Hooks::new(host, helper)
}

/// Whether the agent seems to be in use on this PC.
fn is_installed(host: Host) -> bool {
    let parent = |folder: PathBuf| folder.parent().map(|p| p.join("antigravity-cli"));
    let app = |folder: PathBuf| folder.parent().map(|p| p.join("antigravity"));
    match host {
        Host::Antigravity => [folder(host).and_then(parent), folder(host).and_then(app)]
            .into_iter()
            .flatten()
            .any(|path| path.is_dir()),
        _ => folder(host).is_some_and(|path| path.is_dir()),
    }
}

fn is_connected(host: Host) -> bool {
    if host == Host::Claude {
        return connection::is_connected();
    }
    let check = || {
        let saved = snapshot(&file(host)?)?;
        let hooks = hooks(host)?;
        io::Result::Ok(saved.is_some_and(|saved| {
            if host.scripted() {
                saved.bytes == hooks.extension().as_bytes()
            } else {
                hooks.is_connected(&saved.bytes)
            }
        }))
    };
    check().unwrap_or(false)
}

/// What Settings can verify without claiming the host has loaded its hook.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetupState {
    Disabled,
    NotFound,
    Detected,
    Installed,
    Failed,
}

/// The explicit global actions in Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setup {
    Enable,
    Remove,
}

pub type SetupStates = [SetupState; Host::ALL.len()];

fn wanted(cfg: &Config, host: Host) -> bool {
    cfg.agents.enabled && (host != Host::Claude || cfg.claude.enabled)
}

fn found(cfg: &Config, host: Host) -> bool {
    is_installed(host)
        && (host != Host::Claude || connection::find_cli(cfg.claude.cli_path.as_deref()).is_some())
}

fn state(cfg: &Config, host: Host) -> SetupState {
    if !wanted(cfg, host) {
        SetupState::Disabled
    } else if is_connected(host) {
        SetupState::Installed
    } else if found(cfg, host) {
        SetupState::Detected
    } else {
        SetupState::NotFound
    }
}

pub fn states(cfg: &Config) -> SetupStates {
    Host::ALL.map(|host| state(cfg, host))
}

/// The user must opt in; startup never trusts a stale copy of that permission.
pub fn on_startup(cfg: &Config) {
    if automatic(cfg) {
        let _ = config::with_saved_config(|saved| {
            if automatic(saved) {
                apply(saved, Setup::Enable);
            }
        });
    }
}

fn automatic(cfg: &Config) -> bool {
    !cfg.read_only() && cfg.agents.enabled && cfg.agents.auto_setup
}

/// Persists consent before writing hooks, and cancels automatic setup before removing them.
pub fn manage(cfg: &mut Config, mode: Setup) -> io::Result<SetupStates> {
    if mode == Setup::Enable && !cfg.agents.enabled {
        return Err(io::Error::other(
            "Enable Agents in Settings and save first.",
        ));
    }
    let mut next = cfg.clone();
    next.agents.auto_setup = mode == Setup::Enable;
    next.recovered = false;
    let states = config::save_setup(cfg, &next, || apply(&next, mode))?;
    *cfg = next;
    Ok(states)
}

fn apply(cfg: &Config, mode: Setup) -> SetupStates {
    Host::ALL.map(|host| {
        let result = match mode {
            Setup::Enable => install(cfg, host),
            Setup::Remove if host == Host::Claude => connection::disconnect(),
            Setup::Remove => set(host, false),
        };
        if result.is_ok() {
            state(cfg, host)
        } else {
            SetupState::Failed
        }
    })
}

fn install(cfg: &Config, host: Host) -> io::Result<()> {
    if !wanted(cfg, host) || !is_installed(host) {
        return Ok(());
    }
    if host == Host::Claude {
        if connection::is_connected()
            && connection::statusline_installed() == cfg.claude.statusline_fallback
        {
            return Ok(());
        }
        let Some(cli) = connection::find_cli(cfg.claude.cli_path.as_deref()) else {
            return Ok(());
        };
        connection::connect(&cli, cfg.claude.statusline_fallback).or_else(|e| {
            // An existing foreign status line must not prevent the passive hooks.
            if cfg.claude.statusline_fallback && e.kind() == io::ErrorKind::AlreadyExists {
                connection::connect(&cli, false)
            } else {
                Err(e)
            }
        })
    } else {
        set(host, true)
    }
}

/// The agents that are connected, not counting Claude Code.
#[must_use]
pub fn connected() -> Links {
    let mut links = Links::default();
    for host in Host::OTHERS {
        links.set(host, is_connected(host));
    }
    links
}

pub fn set(host: Host, connect: bool) -> io::Result<()> {
    let path = file(host)?;
    if connect && !is_installed(host) {
        return Err(io::Error::other(format!(
            "{} was not found. Start it once, then try again.",
            host.name()
        )));
    }
    if !connect && snapshot(&path)?.is_none() {
        return Ok(());
    }
    let hooks = hooks(host)?;
    if host.scripted() {
        return extension(&path, &hooks, connect);
    }
    edit_hooks(&path, &hooks, connect)
}

fn edit_hooks(path: &Path, hooks: &Hooks, connect: bool) -> io::Result<()> {
    let edit = |input: &[u8], connect| hooks.edit(input, connect);
    rewrite(
        path,
        |input| edit(input, connect),
        |current, before| {
            !connect
                && matches!(edit(before, false), Ok(None))
                && matches!(edit(before, true), Ok(Some(bytes)) if bytes == current)
        },
    )
}

/// The extension is a file of our own, so it is only ever replaced or removed as a whole.
fn extension(path: &Path, hooks: &Hooks, connect: bool) -> io::Result<()> {
    let foreign = || io::Error::other("Another extension uses the name zenlid.js.");
    if !connect {
        return match snapshot(path)? {
            Some(saved) if saved.bytes.starts_with(MARK) => connection::remove_file(path, &saved),
            Some(_) => Err(foreign()),
            None => Ok(()),
        };
    }
    let output = hooks.extension();
    rewrite(
        path,
        |input| {
            if input == output.as_bytes() {
                Ok(None)
            } else if input.starts_with(MARK) || (input == b"{}" && !path.try_exists()?) {
                Ok(Some(output.as_bytes().to_vec()))
            } else {
                Err(foreign())
            }
        },
        |_, _| false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn the_extension_never_replaces_a_foreign_file() -> io::Result<()> {
        let dir = env::temp_dir().join(format!("zenlid extension {}", std::process::id()));
        let path = dir.join(r"extensions\zenlid.js");
        let hooks = Hooks::new(Host::Omp, r"C:\My Apps\zenlid-hook.exe")?;
        extension(&path, &hooks, false)?;
        extension(&path, &hooks, true)?;
        let first = snapshot(&path)?;
        extension(&path, &hooks, true)?;
        assert!(snapshot(&path)? == first);
        let text = fs::read(&path)?;
        assert!(text.starts_with(MARK) && text == hooks.extension().as_bytes());
        assert!(String::from_utf8_lossy(&text).contains("\"C:/My Apps/zenlid-hook.exe\""));
        extension(&path, &hooks, false)?;
        assert!(!path.exists());
        fs::write(&path, b"// Installed by Zenlid.\n// Old version")?;
        extension(&path, &hooks, true)?;
        assert_eq!(fs::read(&path)?, text);
        fs::write(&path, b"{}")?;
        assert!(extension(&path, &hooks, true).is_err());
        assert!(extension(&path, &hooks, false).is_err());
        assert_eq!(fs::read(&path)?, b"{}");
        fs::remove_dir_all(dir)
    }

    #[test]
    fn codex_and_antigravity_keep_foreign_hooks_and_restore_original_bytes() -> io::Result<()> {
        let dir = env::temp_dir().join(format!("zenlid agent setup {}", std::process::id()));
        fs::create_dir(&dir)?;
        for host in [Host::Codex, Host::Antigravity] {
            let path = dir.join(host.id());
            let hooks = Hooks::new(host, r"C:\My Apps\zenlid-hook.exe")?;
            let original: &[u8] = if host == Host::Codex {
                br#"{ "hooks": { "Stop": [{"hooks":[{"type":"command","command":"my-hook"}]}] }, "other": true }"#
            } else {
                br#"{ "my-hook": { "Stop": [{"type":"command","command":"my-hook"}] } }"#
            };
            fs::write(&path, original)?;
            edit_hooks(&path, &hooks, true)?;
            let first = fs::read(&path)?;
            assert!(hooks.is_connected(&first));
            assert!(String::from_utf8_lossy(&first).contains("my-hook"));
            edit_hooks(&path, &hooks, true)?;
            assert_eq!(fs::read(&path)?, first);
            edit_hooks(&path, &hooks, false)?;
            assert_eq!(fs::read(&path)?, original);
        }
        fs::remove_dir_all(dir)
    }

    #[test]
    fn startup_requires_saved_consent_and_the_agents_module() -> io::Result<()> {
        let mut cfg = Config::from_json(br#"{"version":2,"agents":{"enabled":true}}"#)?;
        assert!(!automatic(&cfg));
        cfg.agents.auto_setup = true;
        assert!(automatic(&cfg));
        cfg.agents.enabled = false;
        assert!(!automatic(&cfg));
        Ok(())
    }
}
