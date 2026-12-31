//! One worker reads the limits and token counts of the connected agents besides Claude Code.
//!
//! Each agent has a command for the limits that uses no model. The Antigravity CLI reports no
//! tokens, so those come from its history, of which only counts, times and response IDs are
//! used. Zenlid never touches a sign-in, and it keeps what it reads in memory only.

use std::{
    cell::Cell,
    collections::{BTreeMap, btree_map::Entry},
    env, fs, io,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::Value;
use zenlid_core::{
    LimitSource, Limits, Meter,
    accounts::{
        Account, Conversation, Tokens, antigravity, antigravity_tokens, codex, codex_tokens, omp,
    },
    agents::{Host, Links},
};

use crate::{
    clock,
    quota::{Schedule, capture},
    runtime::unix_now,
    sqlite::{Access, Database},
    transcripts::{local_date, local_day, plain, profile_root},
};

const OUTPUT_BYTES: usize = 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(30);
/// How long the limits of Codex wait for its token counts, which older versions do not have.
const TOKEN_PATIENCE: Duration = Duration::from_secs(5);
/// Bounds of the Antigravity history. Past one of them there is no number at all.
const MAX_CONVERSATIONS: usize = 1024;
const MAX_STEPS: usize = 65_536;
const MAX_STEP_BYTES: usize = 1024 * 1024;
const MAX_DATABASE_BYTES: u64 = 1024 * 1024 * 1024;
/// All questions can go out at once.
const CODEX: &[u8] = br#"{"method":"initialize","id":0,"params":{"clientInfo":{"name":"zenlid","title":"Zenlid","version":"0.1.0"}}}
{"method":"initialized"}
{"method":"account/rateLimits/read","id":1}
{"method":"account/usage/read","id":2}
"#;

/// An account with the age of its readings.
#[derive(Clone, PartialEq)]
pub struct Gauges {
    pub host: Host,
    pub provider: String,
    pub label: String,
    pub meters: Vec<Meter>,
    /// Only on the first account of an agent, because the counts are for all of them.
    pub tokens: Option<Tokens>,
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

/// Unix seconds at which the local days start that tokens are counted for.
#[derive(Clone, Copy)]
struct Days {
    today: i64,
    /// Six days before today.
    week: i64,
    tomorrow: i64,
}

impl Days {
    fn at(now: i64) -> Option<Self> {
        let (today, tomorrow) = local_day(now, local_date)?;
        // From noon, a changed clock cannot lead to the day beside it.
        let (week, _) = local_day(today + 12 * 3600 - 6 * 86_400, local_date)?;
        Some(Self {
            today,
            week,
            tomorrow,
        })
    }

    fn dates(self) -> RangeInclusive<u32> {
        clock::day(self.week)..=clock::day(self.today)
    }
}

fn run(links: Links, stop: &AtomicBool, rx: &Receiver<Check>, publish: impl Fn(Vec<Gauges>)) {
    let mut schedule = Schedule::default();
    let mut known: Vec<Gauges> = Vec::new();
    let mut history = History::default();
    let mut tomorrow = i64::MAX;
    while !stop.load(Ordering::Acquire) {
        let now = unix_now();
        let due = known
            .iter()
            .map(|account| schedule.next(&account.meters))
            .min()
            .unwrap_or_else(|| schedule.next(&[]))
            // At midnight the tokens of today start again.
            .min(tomorrow);
        if due <= now {
            schedule.begin(now);
            let days = Days::at(now);
            tomorrow = days.map_or(i64::MAX, |days| days.tomorrow);
            let mut answered = false;
            let hosts = Host::OTHERS.into_iter();
            for host in hosts.filter(|host| links.has(*host) && host.reports_limits()) {
                // Without an answer the last numbers stay, and age visibly.
                let (accounts, tokens) = read(host, stop, days).unzip();
                let accounts = accounts.map(|accounts| {
                    accounts
                        .into_iter()
                        .map(|account| gauges(account, now))
                        .collect()
                });
                answered |= replace_host(&mut known, host, accounts);
                if let Some(first) = known.iter_mut().find(|account| account.host == host) {
                    // Tokens have no age to show, so without an answer the old ones go.
                    first.tokens = match host {
                        Host::Antigravity => days.and_then(|days| history.tokens(days, stop)),
                        _ => tokens.flatten(),
                    };
                }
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
        tokens: None,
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

/// When a file was written last, and its size.
#[derive(Clone, Copy, PartialEq)]
struct Written {
    at: SystemTime,
    size: u64,
}

impl Written {
    /// `None` if there is no such file, or if it is a link to another one.
    fn read(path: &Path) -> io::Result<Option<Self>> {
        match fs::symlink_metadata(path) {
            Ok(file) if file.is_file() && plain(&file) => Ok(Some(Self {
                at: file.modified()?,
                size: file.len(),
            })),
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(None),
        }
    }
}

/// A database and the log beside it that holds the newest changes while `agy` runs.
#[derive(Clone, Copy, PartialEq)]
struct Stamp {
    database: Written,
    log: Option<Written>,
}

impl Stamp {
    fn read(database: &Path) -> io::Result<Option<Self>> {
        let log = Written::read(&database.with_extension("db-wal"))?;
        Ok(Written::read(database)?.map(|database| Self { database, log }))
    }

    fn since(&self, unix: i64) -> bool {
        let start = UNIX_EPOCH + Duration::from_secs(unix.max(0) as u64);
        self.database.at >= start || self.log.is_some_and(|log| log.at >= start)
    }
}

/// The conversations of the Antigravity CLI from this week, so that only changed ones are read
/// again.
#[derive(Default)]
struct History {
    conversations: BTreeMap<String, (Stamp, Conversation)>,
}

impl History {
    fn tokens(&mut self, days: Days, stop: &AtomicBool) -> Option<Tokens> {
        let home = PathBuf::from(env::var_os("USERPROFILE")?);
        self.update(
            &home.join(r".gemini\antigravity-cli\conversations"),
            days.week,
            stop,
        )?;
        let conversations = self.conversations.iter();
        Some(antigravity_tokens(
            conversations.map(|(id, (_, conversation))| (id.as_str(), conversation)),
            unix_now(),
            days.today,
            days.week,
        ))
    }

    /// `None` if any conversation is missing, because a sum without it would be wrong.
    fn update(&mut self, folder: &Path, week: i64, stop: &AtomicBool) -> Option<()> {
        profile_root(folder).ok()?;
        let mut recent = BTreeMap::new();
        for entry in fs::read_dir(folder).ok()? {
            let path = entry.ok()?.path();
            if path.extension().is_none_or(|extension| extension != "db") {
                continue;
            }
            // Each file is named after the ID of its conversation.
            let id = path.file_stem()?.to_str()?;
            if let Some(stamp) = Stamp::read(&path).ok()?.filter(|stamp| stamp.since(week)) {
                recent.insert(id.to_owned(), stamp);
            }
            if recent.len() > MAX_CONVERSATIONS {
                return None;
            }
        }
        self.conversations
            .retain(|id, (stamp, _)| recent.get(id) == Some(stamp));
        for (id, stamp) in recent {
            let path = folder.join(format!("{id}.db"));
            if let Entry::Vacant(entry) = self.conversations.entry(id) {
                entry.insert((stamp, conversation(&path, stamp, stop)?));
            }
        }
        Some(())
    }
}

/// Reads one conversation, or nothing if a part of it cannot be understood.
fn conversation(path: &Path, stamp: Stamp, stop: &AtomicBool) -> Option<Conversation> {
    if stamp.database.size > MAX_DATABASE_BYTES {
        return None;
    }
    // Every connection of `agy` keeps a log beside the database.
    let access = match stamp.log {
        Some(_) => Access::Shared,
        None => Access::Still,
    };
    let database = Database::open(path, access)?;
    // `gen_metadata` has a row for each response, but with the whole conversation and without a
    // time. So only count its rows, to notice responses that the steps do not have. The count
    // comes first because `agy` can add both in between.
    let mut expected = 0;
    let counted = database.rows(c"SELECT NULL FROM gen_metadata", |_| {
        expected += 1;
        expected <= MAX_STEPS
    });
    let mut conversation = Conversation::default();
    let mut steps = 0;
    let complete = counted
        && database.rows(
            c"SELECT metadata FROM steps WHERE metadata IS NOT NULL",
            |metadata| {
                steps += 1;
                steps <= MAX_STEPS
                    && metadata.len() <= MAX_STEP_BYTES
                    && !stop.load(Ordering::Acquire)
                    && conversation.record(metadata)
            },
        );
    // Without locks, a change in the meantime can mix old and new pages.
    let settled = access == Access::Shared || Stamp::read(path).ok()? == Some(stamp);
    (complete && settled && conversation.responses() >= expected).then_some(conversation)
}

/// The accounts of one agent, and its tokens if the same command reports them.
fn read(
    host: Host,
    stop: &AtomicBool,
    days: Option<Days>,
) -> Option<(Vec<Account>, Option<Tokens>)> {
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
    let deadline = Cell::new(Instant::now() + PATIENCE);
    if host == Host::Codex {
        let mut limits = None;
        let mut tokens = None;
        // The server would run on, so the answers themselves end it.
        let _ = capture(command, CODEX, &deadline, stop, |line| {
            let message: Value = serde_json::from_slice(line).unwrap_or_default();
            let result = &message["result"];
            if message["id"] == 1 {
                limits = Some(codex(result));
                deadline.set(deadline.get().min(Instant::now() + TOKEN_PATIENCE));
            } else if message["id"] == 2 {
                tokens = Some(days.and_then(|days| codex_tokens(result, &days.dates())));
            }
            if limits.is_some() && tokens.is_some() {
                return Err("");
            }
            Ok(())
        });
        return Some((limits?, tokens.flatten()));
    }
    let mut output = Vec::new();
    let done = capture(command, b"", &deadline, stop, |line| {
        output.extend_from_slice(line);
        if output.len() > OUTPUT_BYTES {
            return Err("");
        }
        Ok(())
    });
    let answer: Value = serde_json::from_slice(&output).ok()?;
    let accounts = match host {
        _ if done != Ok(true) => return None,
        Host::Omp => omp(&answer),
        _ => antigravity(&answer),
    };
    Some((accounts, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sqlite::create;

    fn gauge(host: Host) -> Gauges {
        Gauges {
            host,
            provider: String::new(),
            label: String::new(),
            meters: Vec::new(),
            tokens: None,
        }
    }

    /// The metadata of a step with one response: created at 1000 s, `input` tokens and an ID.
    fn step(input: u8, id: u8) -> String {
        format!("INSERT INTO steps(metadata) VALUES (x'0a0308e8074a0510{input:02x}5a01{id:02x}');")
    }

    #[test]
    fn history_reads_changed_conversations_and_never_sums_up_a_part() {
        let folder = env::temp_dir().join(format!("zenlid-history-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let stop = AtomicBool::new(false);
        let mut history = History::default();
        let total = |history: &History| {
            let files = history.conversations.iter();
            let files = files.map(|(id, (_, conversation))| (id.as_str(), conversation));
            antigravity_tokens(files, 2000, 1000, 1000)
        };
        let schema = "PRAGMA journal_mode=WAL;\
            CREATE TABLE steps(idx INTEGER PRIMARY KEY, metadata BLOB);\
            CREATE TABLE gen_metadata(idx INTEGER PRIMARY KEY, data BLOB);\
            INSERT INTO steps(metadata) VALUES (NULL);\
            INSERT INTO gen_metadata(data) VALUES (NULL);";
        assert!(history.update(&folder, 0, &stop).is_some());
        assert_eq!(total(&history).week, Some(0));

        // One is closed, and `agy` still has the other open.
        drop(create(
            &folder.join("a.db"),
            &format!("{schema}{}", step(5, 1)),
        ));
        let open = create(&folder.join("b.db"), &format!("{schema}{}", step(7, 2)));
        fs::write(folder.join("notes.txt"), "not a database").unwrap();
        assert!(history.update(&folder, 0, &stop).is_some());
        let found = total(&history);
        assert_eq!(found.week, Some(12));
        assert_eq!(found.sessions, [("a".into(), 5), ("b".into(), 7)]);
        assert!(!folder.join("a.db-wal").exists());

        let more = std::ffi::CString::new(step(9, 3)).unwrap();
        assert!(open.rows(&more, |_| true));
        // Unchanged files are kept as they are: this one would now be refused.
        let known = history.conversations.get_mut("a").unwrap();
        known.1 = Conversation::default();
        assert!(history.update(&folder, 0, &stop).is_some());
        assert_eq!(total(&history).week, Some(16));

        // A response without its step, and a file that is no database.
        assert!(open.rows(c"INSERT INTO gen_metadata(data) VALUES (NULL)", |_| true));
        assert!(open.rows(c"INSERT INTO gen_metadata(data) VALUES (NULL)", |_| true));
        assert!(history.update(&folder, 0, &stop).is_none());
        drop(open);
        fs::remove_file(folder.join("b.db")).unwrap();
        assert!(history.update(&folder, 0, &stop).is_some());
        fs::write(folder.join("c.db"), "not a database").unwrap();
        assert!(history.update(&folder, 0, &stop).is_none());
        // Old files are not opened at all.
        assert!(history.update(&folder, unix_now() + 60, &stop).is_some());
        assert!(history.conversations.is_empty());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_week_is_seven_local_dates() {
        let days = Days::at(1_798_600_000).unwrap();
        assert!(days.week < days.today && days.today <= 1_798_600_000);
        assert!(1_798_600_000 < days.tomorrow);
        let mut dates: Vec<u32> = (days.week..days.tomorrow)
            .step_by(3600)
            .map(clock::day)
            .collect();
        dates.dedup();
        assert_eq!(dates.len(), 7);
        assert_eq!(days.dates(), dates[0]..=dates[6]);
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
