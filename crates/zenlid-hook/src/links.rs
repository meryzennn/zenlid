//! Connects the agents besides Claude Code. Each one only starts to report after the user
//! asks for it, and only Zenlid's own entries are ever changed.

use crate::connection::{self, rewrite, snapshot};
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use zenlid_core::agents::{Hooks, Host, Links};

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
    }
}

fn file(host: Host) -> io::Result<PathBuf> {
    let name = if host == Host::Omp {
        r"extensions\zenlid.js"
    } else {
        "hooks.json"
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
#[must_use]
pub fn is_installed(host: Host) -> bool {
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

#[must_use]
pub fn is_connected(host: Host) -> bool {
    let check = || {
        let saved = snapshot(&file(host)?)?;
        let hooks = hooks(host)?;
        io::Result::Ok(saved.is_some_and(|saved| {
            if host == Host::Omp {
                saved.bytes == hooks.extension().as_bytes()
            } else {
                hooks.is_connected(&saved.bytes)
            }
        }))
    };
    check().unwrap_or(false)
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
    let hooks = hooks(host)?;
    if host == Host::Omp {
        return extension(&path, &hooks, connect);
    }
    let edit = |input: &[u8], connect| hooks.edit(input, connect);
    rewrite(
        &path,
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
    let saved = snapshot(path)?;
    if let Some(saved) = &saved
        && !saved.bytes.starts_with(MARK)
    {
        return Err(io::Error::other(format!(
            "Another extension uses the name {}.",
            path.display()
        )));
    }
    if !connect {
        return saved.map_or(Ok(()), |_| fs::remove_file(path));
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // A name without a script extension is never loaded, not even half written.
    let stage = path.with_extension("tmp");
    let write = || {
        let mut file = fs::File::create(&stage)?;
        file.write_all(hooks.extension().as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&stage, path)
    };
    write().inspect_err(|_| {
        let _ = fs::remove_file(&stage);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_never_replaces_a_foreign_file() -> io::Result<()> {
        let dir = env::temp_dir().join(format!("zenlid extension {}", std::process::id()));
        let path = dir.join(r"extensions\zenlid.js");
        let hooks = Hooks::new(Host::Omp, r"C:\My Apps\zenlid-hook.exe")?;
        extension(&path, &hooks, false)?;
        for _ in 0..2 {
            extension(&path, &hooks, true)?;
        }
        let text = fs::read(&path)?;
        assert!(text.starts_with(MARK) && text == hooks.extension().as_bytes());
        assert!(String::from_utf8_lossy(&text).contains("\"C:/My Apps/zenlid-hook.exe\""));
        extension(&path, &hooks, false)?;
        assert!(!path.exists());
        fs::write(&path, "export default () => {}")?;
        assert!(extension(&path, &hooks, true).is_err());
        assert!(extension(&path, &hooks, false).is_err());
        assert!(path.exists());
        fs::remove_dir_all(dir)
    }
}
