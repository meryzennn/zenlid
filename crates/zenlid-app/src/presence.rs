//! Notices when an agent is gone. A closed terminal ends its agent before it can report that.

use windows::{
    Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    },
    core::Owned,
};
use zenlid_core::agents::{Host, Links};

/// Claude Code is missing on purpose: from npm it runs as `node.exe`, and `claude.exe` can
/// also be Claude Desktop. Pi always runs as `node.exe`.
fn host(exe: &str) -> Option<Host> {
    let exe = exe.to_ascii_lowercase();
    let named = |name| exe.starts_with(name);
    if named("codex") {
        Some(Host::Codex)
    } else if named("antigravity") || exe == "agy.exe" {
        Some(Host::Antigravity)
    } else if exe == "omp.exe" {
        Some(Host::Omp)
    } else if named("opencode") {
        Some(Host::OpenCode)
    } else if exe == "cursor.exe" {
        Some(Host::Cursor)
    } else {
        None
    }
}

/// Which agents have a process, or `None` if Windows does not say.
fn running() -> Option<Links> {
    let mut found = Links::default();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: The snapshot handle is owned here and closed on return. `entry` states its own
    // size and outlives every call that fills it.
    unsafe {
        let snapshot = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut next = Process32FirstW(*snapshot, &mut entry);
        next.as_ref().ok()?;
        while next.is_ok() {
            let name = &entry.szExeFile;
            let end = name.iter().position(|&c| c == 0).unwrap_or(name.len());
            if let Some(host) = host(&String::from_utf16_lossy(&name[..end])) {
                found.set(host, true);
            }
            next = Process32NextW(*snapshot, &mut entry);
        }
    }
    Some(found)
}

/// Agents with sessions on the notch.
// shortcut: one process keeps all sessions of its agent, use process IDs from the hooks if
// closing one of several terminals has to count.
#[derive(Default)]
pub struct Presence {
    wanted: Links,
    /// Only an agent that was seen can be gone. Others may run under another name.
    seen: Links,
}

impl Presence {
    pub fn watch(&mut self, wanted: Links) {
        self.wanted = wanted;
        for host in Host::ALL {
            self.seen.set(host, self.seen.has(host) && wanted.has(host));
        }
    }

    /// The agents that exited since the last check. Costs nothing without sessions.
    pub fn exited(&mut self) -> Option<Links> {
        if !self.wanted.any() {
            return None;
        }
        self.compare(running()?)
    }

    fn compare(&mut self, running: Links) -> Option<Links> {
        let mut gone = Links::default();
        for host in Host::ALL {
            let here = self.wanted.has(host) && running.has(host);
            gone.set(host, self.seen.has(host) && !here);
            self.seen.set(host, here);
        }
        gone.any().then_some(gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_agent_that_was_seen_can_exit_and_only_once() {
        let codex = Links {
            codex: true,
            ..Links::default()
        };
        let both = Links { omp: true, ..codex };
        let mut presence = Presence::default();
        presence.watch(both);
        // Oh My Pi reports but has no process with its name, so it is never gone.
        assert_eq!(presence.compare(codex), None);
        assert_eq!(presence.compare(Links::default()), Some(codex));
        assert_eq!(presence.compare(Links::default()), None);

        presence.compare(codex);
        presence.watch(Links::default());
        presence.watch(codex);
        assert_eq!(presence.compare(Links::default()), None);
    }

    #[test]
    fn windows_lists_processes_and_names_map_to_their_agent() {
        assert!(running().is_some());
        assert_eq!(host("Codex.exe"), Some(Host::Codex));
        assert_eq!(host("codex-x86_64-pc-windows-msvc.exe"), Some(Host::Codex));
        assert_eq!(host("agy.exe"), Some(Host::Antigravity));
        assert_eq!(host("omp.exe"), Some(Host::Omp));
        assert_eq!(host("opencode.exe"), Some(Host::OpenCode));
        assert_eq!(host("node.exe"), None);
        assert_eq!(host("claude.exe"), None);
    }
}
