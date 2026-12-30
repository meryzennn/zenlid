//! One worker reads the limits of the connected agents besides Claude Code.
//!
//! Each agent has a command for this that uses no model. Zenlid never touches a sign-in, and it
//! keeps what it reads in memory only.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::Duration,
};

use serde_json::Value;
use zenlid_core::{
    LimitSource, Limits, Meter,
    accounts::{Account, antigravity, codex, omp},
    agents::{Host, Links},
};

use crate::{
    quota::{Schedule, capture},
    runtime::unix_now,
};

const OUTPUT_BYTES: usize = 1024 * 1024;
/// The app server answers in order, so all questions can go out at once.
const CODEX: &[u8] = br#"{"method":"initialize","id":0,"params":{"clientInfo":{"name":"zenlid","title":"Zenlid","version":"0.1.0"}}}
{"method":"initialized"}
{"method":"account/rateLimits/read","id":1}
"#;

/// An account with the age of its readings.
#[derive(Clone, PartialEq)]
pub struct Gauges {
    pub host: Host,
    pub provider: String,
    pub label: String,
    pub meters: Vec<Meter>,
}

pub enum Check {
    /// Whether an agent works right now.
    Active(bool),
    /// The user asked, or an agent finished.
    Now,
}

pub struct Accounts {
    tx: SyncSender<Check>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Accounts {
    pub fn start(links: Links, publish: impl Fn(Vec<Gauges>) + Send + 'static) -> io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel(8);
        let stop = Arc::new(AtomicBool::new(false));
        let ended = stop.clone();
        let worker = thread::Builder::new()
            .name("zenlid-accounts".into())
            .spawn(move || run(links, &ended, &rx, publish))?;
        Ok(Self {
            tx,
            stop,
            worker: Some(worker),
        })
    }

    pub fn send(&self, check: Check) {
        let _ = self.tx.try_send(check);
    }
}

impl Drop for Accounts {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Wake the worker. A full queue is already awake.
        self.send(Check::Now);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

fn run(links: Links, stop: &AtomicBool, rx: &Receiver<Check>, publish: impl Fn(Vec<Gauges>)) {
    let mut schedule = Schedule::default();
    let mut known: Vec<Gauges> = Vec::new();
    while !stop.load(Ordering::Acquire) {
        let now = unix_now();
        let due = known
            .iter()
            .map(|account| schedule.next(&account.meters))
            .min()
            .unwrap_or_else(|| schedule.next(&[]));
        if due <= now {
            schedule.begin(now);
            let mut answered = false;
            let hosts = Host::OTHERS.into_iter();
            for host in hosts.filter(|host| links.has(*host) && host.reports_limits()) {
                // Without an answer the last numbers stay, and age visibly.
                let accounts = read(host, stop).map(|accounts| {
                    accounts
                        .into_iter()
                        .map(|account| gauges(account, now))
                        .collect()
                });
                answered |= replace_host(&mut known, host, accounts);
            }
            schedule.complete(unix_now(), answered);
            if stop.load(Ordering::Acquire) {
                return;
            }
            publish(known.clone());
            continue;
        }
        match rx.recv_timeout(Duration::from_secs((due - now) as u64)) {
            Ok(Check::Active(active)) => schedule.active = active,
            Ok(Check::Now) => schedule.request(unix_now(), 30),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn gauges(account: Account, now: i64) -> Gauges {
    let mut limits = Limits::default();
    let at = account.at.map_or(now, |at| at.min(now));
    limits.observe(LimitSource::Usage, &account.readings, 1, at);
    Gauges {
        host: account.host,
        provider: account.provider,
        label: account.label,
        meters: limits.meters().to_vec(),
    }
}

fn replace_host(known: &mut Vec<Gauges>, host: Host, accounts: Option<Vec<Gauges>>) -> bool {
    let Some(accounts) = accounts else {
        return false;
    };
    known.retain(|old| old.host != host);
    known.extend(accounts);
    true
}

/// Searches only absolute folders on PATH, never the current one, and then where the agent
/// installs itself.
fn find(names: &[&str], home: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .chain(env::var_os("LOCALAPPDATA").map(|local| Path::new(&local).join(home)))
        .find(|path| path.is_absolute() && path.is_file())
}

fn read(host: Host, stop: &AtomicBool) -> Option<Vec<Account>> {
    let (cli, args): (_, &[&str]) = match host {
        Host::Codex => (
            // npm puts only shims on PATH, so also check the program that they start.
            find(
                &[
                    "codex.exe",
                    r"node_modules\@openai\codex\node_modules\@openai\codex-win32-x64\vendor\x86_64-pc-windows-msvc\bin\codex.exe",
                ],
                r"Programs\OpenAI\Codex\bin\codex.exe",
            )?,
            &["app-server"],
        ),
        Host::Antigravity => (
            find(&["agy.exe"], r"agy\bin\agy.exe")?,
            &["usage", "--json"],
        ),
        Host::Omp => (
            find(&["omp.exe"], r"omp\omp.exe")?,
            &["usage", "--json", "--no-extensions"],
        ),
        Host::Claude | Host::OpenCode | Host::Cursor | Host::Pi => return None,
    };
    let mut command = Command::new(&cli);
    command
        .args(args)
        .current_dir(cli.parent()?)
        .env("ZENLID_PROBE", "1");
    if host == Host::Codex {
        let mut answer = None;
        // The server would run on, so the answer itself ends it.
        let _ = capture(command, CODEX, 30, stop, |line| {
            let message: Value = serde_json::from_slice(line).unwrap_or_default();
            if message["id"] == 1 {
                answer = Some(codex(&message["result"]));
                return Err("");
            }
            Ok(())
        });
        return answer;
    }
    let mut output = Vec::new();
    let done = capture(command, b"", 30, stop, |line| {
        output.extend_from_slice(line);
        if output.len() > OUTPUT_BYTES {
            return Err("");
        }
        Ok(())
    });
    let answer: Value = serde_json::from_slice(&output).ok()?;
    match host {
        _ if done != Ok(true) => None,
        Host::Omp => Some(omp(&answer)),
        _ => Some(antigravity(&answer)),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn gauge(host: Host) -> Gauges {
        Gauges {
            host,
            provider: String::new(),
            label: String::new(),
            meters: Vec::new(),
        }
    }

    #[test]
    fn successful_empty_read_clears_only_that_host() {
        let mut known = vec![gauge(Host::Omp), gauge(Host::Antigravity)];

        assert!(replace_host(&mut known, Host::Omp, Some(Vec::new())));

        assert_eq!(known.len(), 1);
        assert_eq!(known[0].host, Host::Antigravity);
    }

    #[test]
    fn failed_read_keeps_last_host_reading() {
        let mut known = vec![gauge(Host::Omp)];

        assert!(!replace_host(&mut known, Host::Omp, None));

        assert!(known == vec![gauge(Host::Omp)]);
    }
}
