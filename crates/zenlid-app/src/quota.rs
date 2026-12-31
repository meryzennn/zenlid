//! One worker owns the active account, its meter cache, and at most one CLI child.

use std::{
    cell::Cell,
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Read, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{ChildStdout, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows::{
    Win32::{
        Foundation::{ERROR_BROKEN_PIPE, HANDLE},
        System::{
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
                SetInformationJobObject,
            },
            Pipes::PeekNamedPipe,
            Threading::CREATE_NO_WINDOW,
        },
    },
    core::PCWSTR,
};
use zenlid_core::{LimitAlert, LimitReport, LimitSource, Limits, Meter, Reading};
use zenlid_hook::{config, connection};

use crate::runtime::unix_now;

const PAUSED: &str = "Limit checks paused: possible model activity";
const FAILED: &str = "Claude limit check failed";
const SIGN_IN: &str = "Check your Claude sign-in";
const CHECKING: &str = "Checking limits…";
const MISSING: &str = "Claude CLI not found";
const DISCONNECTED: &str = "Claude disconnected";
const CACHE_BYTES: u64 = 64 * 1024;
const OUTPUT_BYTES: usize = 1024 * 1024;

pub enum QuotaCommand {
    Manual,
    Activity(bool),
    Finished,
    Resume,
    StatusLine(Vec<Reading>),
}

#[derive(Default)]
pub struct QuotaUpdate {
    pub meters: Vec<Meter>,
    pub alerts: Vec<LimitAlert>,
    pub status: String,
}

struct Request {
    sent: i64,
    instant: Instant,
    command: QuotaCommand,
}

pub struct Quota {
    tx: SyncSender<Request>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Quota {
    pub fn start(
        profile: PathBuf,
        cli: Option<PathBuf>,
        thresholds: Vec<u8>,
        publish: impl Fn(QuotaUpdate) + Send + 'static,
    ) -> io::Result<Self> {
        let root = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| io::Error::other("Local AppData is unavailable"))?
            .join("Zenlid");
        let (tx, rx) = mpsc::sync_channel(32);
        let stop = Arc::new(AtomicBool::new(false));
        let context = Probe {
            profile,
            cli,
            root,
            stop: stop.clone(),
        };
        let worker = thread::Builder::new()
            .name("zenlid-limits".into())
            .spawn(move || run(context, thresholds, rx, publish))?;
        Ok(Self {
            tx,
            stop,
            worker: Some(worker),
        })
    }

    pub fn send(&self, command: QuotaCommand) {
        let _ = self.tx.try_send(Request {
            sent: unix_now(),
            instant: Instant::now(),
            command,
        });
    }
}

impl Drop for Quota {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Wake recv_timeout even when no probes are scheduled. A full queue is already awake.
        self.send(QuotaCommand::Resume);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

#[derive(Default)]
pub struct Schedule {
    pub active: bool,
    started: Option<i64>,
    requested: Option<i64>,
    retry: Option<i64>,
    failures: usize,
}

impl Schedule {
    pub fn request(&mut self, at: i64, gap: i64) {
        let at = self.started.map_or(at, |last| at.max(last + gap));
        self.requested = Some(self.requested.map_or(at, |old| old.min(at)));
    }

    pub fn next(&self, meters: &[Meter]) -> i64 {
        if let Some(retry) = self.retry {
            return retry;
        }
        let Some(last) = self.started else { return 0 };
        let periodic = last + if self.active { 300 } else { 1800 };
        meters
            .iter()
            .filter_map(|m| m.resets_at)
            .map(|reset| reset + 30)
            .filter(|&due| due > last)
            .chain(self.requested)
            .min()
            .unwrap_or(periodic)
            .min(periodic)
    }

    pub fn begin(&mut self, now: i64) {
        self.started = Some(now);
        self.requested = None;
        self.retry = None;
    }

    pub fn complete(&mut self, now: i64, success: bool) {
        const BACKOFF: [i64; 4] = [60, 120, 240, 900];
        if success {
            self.failures = 0;
        } else {
            self.retry = Some(now + BACKOFF[self.failures]);
            self.failures = (self.failures + 1).min(BACKOFF.len() - 1);
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Cache<T> {
    version: u8,
    context: u64,
    paused: bool,
    meters: T,
}

struct State {
    path: PathBuf,
    context: Option<u64>,
    paused: bool,
    limits: Limits,
    generation: u64,
    status: &'static str,
}

impl State {
    fn new(root: &Path, thresholds: Vec<u8>) -> Self {
        Self {
            path: root.join("limits.json"),
            context: None,
            paused: false,
            limits: Limits::new(thresholds),
            generation: 0,
            status: CHECKING,
        }
    }

    fn load(&self) -> Option<Cache<Vec<Meter>>> {
        let mut bytes = Vec::new();
        fs::File::open(&self.path)
            .ok()?
            .take(CACHE_BYTES + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 > CACHE_BYTES {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    }

    // Never publish even a stale observation before checking its origin.
    fn select(&mut self, context: u64, allow_status: bool, now: i64) -> bool {
        if self.context == Some(context) {
            return false;
        }
        self.context = Some(context);
        self.limits.clear();
        self.paused = false;
        if let Some(cache) = self
            .load()
            .filter(|c| c.version == 1 && c.context == context)
        {
            self.paused = cache.paused;
            if let Some(source) = cache.meters.first().map(|m| m.source)
                && (source != LimitSource::StatusLine || allow_status)
                && self.limits.restore(cache.meters, source, now)
            {
                return true;
            }
            if self.paused {
                return true;
            }
        }
        let _ = fs::remove_file(&self.path);
        true
    }

    fn save(&self) -> io::Result<()> {
        let Some(context) = self.context else {
            return Ok(());
        };
        let cache = Cache {
            version: 1,
            context,
            paused: self.paused,
            meters: self.limits.meters(),
        };
        let tmp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec(&cache)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }

    fn observe(&mut self, source: LimitSource, readings: &[Reading], now: i64) -> Vec<LimitAlert> {
        // Status-line IPC has no verified account ID. Fallback replaces the entire
        // source rather than filling gaps from a potentially different account.
        if self
            .limits
            .meters()
            .first()
            .is_some_and(|m| m.source != source)
        {
            self.limits.clear();
        }
        self.generation += 1;
        let alerts = self.limits.observe(source, readings, self.generation, now);
        self.status = if self.save().is_err() {
            "Cannot save limit cache"
        } else {
            ""
        };
        alerts
    }

    fn update(&self, alerts: Vec<LimitAlert>) -> QuotaUpdate {
        QuotaUpdate {
            meters: self.limits.meters().to_vec(),
            alerts,
            status: if self.paused { PAUSED } else { self.status }.into(),
        }
    }
}

fn run(probe: Probe, thresholds: Vec<u8>, rx: Receiver<Request>, publish: impl Fn(QuotaUpdate)) {
    let mut state = State::new(&probe.root, thresholds);
    let mut schedule = Schedule::default();
    let fallback = connection::statusline_installed()
        && config::load().is_ok_and(|cfg| cfg.claude.statusline_fallback);
    if fs::create_dir_all(&probe.root).is_err() {
        state.status = "Limit cache unavailable";
        publish(state.update(vec![]));
        return;
    }
    if probe.cli.is_none() {
        state.select(probe.key(None), fallback, unix_now());
        state.status = MISSING;
    }
    publish(state.update(vec![]));
    let mut primary = false;
    let mut completed = None;
    while !probe.stopped() {
        let now = unix_now();
        let meters = state.limits.meters();
        let check = (probe.cli.is_some() && !state.paused).then(|| schedule.next(meters));
        if check.is_some_and(|due| due <= now) {
            schedule.begin(now);
            let report = probe.check(&mut state, fallback, &publish);
            if probe.stopped() {
                break;
            }
            let now = unix_now();
            completed = Some(Instant::now());
            primary = report.is_ok();
            schedule.complete(now, primary);
            let alerts = match report {
                Ok(readings) => state.observe(LimitSource::Usage, &readings, now),
                Err(status) => {
                    state.status = status;
                    if status == PAUSED {
                        state.paused = true;
                        let _ = state.save();
                    } else if matches!(status, SIGN_IN | DISCONNECTED) {
                        state.limits.clear();
                        state.context = None;
                        let _ = fs::remove_file(&state.path);
                    }
                    vec![]
                }
            };
            publish(state.update(alerts));
            if state.status == DISCONNECTED {
                break;
            }
            continue;
        }
        let next = meters
            .iter()
            .filter_map(|m| m.next_change(now))
            .chain(check)
            .min();
        let Request {
            sent,
            instant,
            command,
        } = match next {
            Some(deadline) => match rx.recv_timeout(Duration::from_secs((deadline - now) as u64)) {
                Ok(message) => message,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    publish(state.update(vec![]));
                    continue;
                }
            },
            None => match rx.recv() {
                Ok(message) => message,
                Err(_) => break,
            },
        };
        if probe.stopped() {
            break;
        }
        match command {
            QuotaCommand::Activity(active) => schedule.active = active,
            QuotaCommand::Finished => schedule.request(sent + 5, 60),
            QuotaCommand::Manual | QuotaCommand::Resume => {
                // Clicks during a running check are satisfied by that check.
                if completed.is_none_or(|at| instant > at) {
                    schedule.request(sent, 15);
                }
                if matches!(command, QuotaCommand::Resume) {
                    publish(state.update(vec![]));
                }
            }
            QuotaCommand::StatusLine(readings) => {
                if !fallback
                    || primary
                    || readings.is_empty()
                    || !readings
                        .iter()
                        .all(|r| r.valid_for(LimitSource::StatusLine))
                {
                    continue;
                }
                let alerts = state.observe(LimitSource::StatusLine, &readings, sent);
                publish(state.update(alerts));
            }
        }
    }
}

struct Probe {
    profile: PathBuf,
    cli: Option<PathBuf>,
    root: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Probe {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    // Only an opaque local discriminator reaches the cache. No paths, account fields or CLI output.
    fn key(&self, member: Option<(&str, Option<&str>)>) -> u64 {
        let mut hash = DefaultHasher::new();
        (&self.profile, &self.cli, member).hash(&mut hash);
        hash.finish()
    }

    fn login_context(&self) -> Result<u64, &'static str> {
        let mut login = Vec::new();
        let ok = self.execute(&["auth", "status"], 5, |line| {
            login.extend_from_slice(line);
            Ok(())
        })?;
        if !ok {
            return Err(SIGN_IN);
        }
        let auth: Value = serde_json::from_slice(&login).map_err(|_| SIGN_IN)?;
        let member = verified_member(&auth, &self.profile).ok_or(SIGN_IN)?;
        Ok(self.key(Some((member, auth["orgId"].as_str()))))
    }

    fn check(
        &self,
        state: &mut State,
        fallback: bool,
        publish: &impl Fn(QuotaUpdate),
    ) -> Result<Vec<Reading>, &'static str> {
        let context = self.login_context()?;
        if state.select(context, fallback, unix_now()) {
            state.status = CHECKING;
            publish(state.update(vec![]));
        }
        if state.paused {
            return Err(PAUSED);
        }
        let mut stream = UsageStream::new();
        let ok = self.execute(
            &[
                "-p",
                "/usage",
                "--output-format",
                "stream-json",
                "--verbose",
                "--safe-mode",
                "--no-session-persistence",
            ],
            30,
            |line| stream.line(line),
        )?;
        if !ok {
            return Err(FAILED);
        }
        if !connection::is_connected() {
            return Err(DISCONNECTED);
        }
        stream.finish()
    }

    fn execute(
        &self,
        args: &[&str],
        seconds: u64,
        line: impl FnMut(&[u8]) -> Result<(), &'static str>,
    ) -> Result<bool, &'static str> {
        let cli = self
            .cli
            .as_deref()
            .filter(|p| {
                p.is_absolute()
                    && p.extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            })
            .ok_or(MISSING)?;
        let cwd = self.root.join("probe");
        fs::create_dir_all(&cwd).map_err(|_| FAILED)?;
        if fs::read_dir(&cwd).map_err(|_| FAILED)?.next().is_some() {
            return Err("Claude probe folder is not empty");
        }
        let mut command = Command::new(cli);
        command
            .args(args)
            .current_dir(cwd)
            // Inherit CLAUDE_CONFIG_DIR as is. Setting it, even to the default profile, makes
            // the CLI skip ~/.claude.json and report the account as null.
            .env("ZENLID_PROBE", "1");
        for name in [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "CLAUDE_CODE_OAUTH_TOKEN",
            "ANTHROPIC_BASE_URL",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "CLAUDE_CODE_USE_FOUNDRY",
        ] {
            command.env_remove(name);
        }
        if connection::profile_dir().as_deref() != Some(&self.profile)
            || !connection::is_connected()
            || self.stopped()
        {
            return Err(DISCONNECTED);
        }
        let deadline = Cell::new(Instant::now() + Duration::from_secs(seconds));
        capture(command, b"", &deadline, &self.stop, line)
    }
}

/// Runs one hidden command and passes on its output line by line. Everything that it started
/// ends with it, also when `line` or `stop` ends it early. `line` may move the deadline.
pub fn capture(
    mut command: Command,
    input: &[u8],
    deadline: &Cell<Instant>,
    stop: &AtomicBool,
    mut line: impl FnMut(&[u8]) -> Result<(), &'static str>,
) -> Result<bool, &'static str> {
    command
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(if input.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let job = kill_on_close_job().map_err(|_| FAILED)?;
    let mut child = command.spawn().map_err(|_| FAILED)?;
    // SAFETY: Both handles are live and owned for the duration of the call.
    if unsafe {
        AssignProcessToJobObject(HANDLE(job.as_raw_handle()), HANDLE(child.as_raw_handle()))
    }
    .is_err()
    {
        let _ = child.kill();
        return Err(FAILED);
    }
    let mut stdin = child.stdin.take();
    if let Some(stdin) = &mut stdin {
        // The few lines fit the pipe, so this cannot block. It stays open until the end.
        stdin.write_all(input).map_err(|_| FAILED)?;
    }
    let mut stdout = child.stdout.take().ok_or(FAILED)?;
    let mut pending = Vec::new();
    let mut remaining = OUTPUT_BYTES;
    loop {
        if stop.load(Ordering::Acquire) {
            return Err(DISCONNECTED);
        }
        if Instant::now() >= deadline.get() {
            return Err("Claude limit check timed out");
        }
        let exit = child.try_wait().map_err(|_| FAILED)?;
        let bytes = available(&stdout).map_err(|_| FAILED)?;
        if bytes > remaining {
            return Err(PAUSED);
        }
        if bytes > 0 {
            // Sole reader: never wait for EOF from a descendant holding the writer open.
            let start = pending.len();
            remaining -= (&mut stdout)
                .take(bytes as u64)
                .read_to_end(&mut pending)
                .map_err(|_| FAILED)?;
            let mut consumed = 0;
            for (i, &byte) in pending.iter().enumerate().skip(start) {
                if byte == b'\n' {
                    line(&pending[consumed..=i])?;
                    consumed = i + 1;
                }
            }
            pending.drain(..consumed);
        }
        if let Some(exit) = exit {
            if !pending.is_empty() {
                line(&pending)?;
            }
            return Ok(exit.success());
        }
        if bytes == 0 {
            thread::park_timeout(Duration::from_millis(25));
        }
    }
}

fn kill_on_close_job() -> windows::core::Result<OwnedHandle> {
    // SAFETY: No inherited attributes or name. Transfer the freshly created handle once.
    let job = unsafe { OwnedHandle::from_raw_handle(CreateJobObjectW(None, PCWSTR::null())?.0) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: The class, initialized struct and byte count match, and the job stays open.
    unsafe {
        SetInformationJobObject(
            HANDLE(job.as_raw_handle()),
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        )?;
    }
    Ok(job)
}

fn available(stdout: &ChildStdout) -> windows::core::Result<usize> {
    let mut bytes = 0;
    // SAFETY: The borrowed pipe outlives the call; the only output is a writable u32.
    match unsafe {
        PeekNamedPipe(
            HANDLE(stdout.as_raw_handle()),
            None,
            0,
            None,
            Some(&mut bytes),
            None,
        )
    } {
        Ok(()) => Ok(bytes as usize),
        Err(e) if e.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
        Err(e) => Err(e),
    }
}

fn verified_member<'a>(auth: &'a Value, profile: &Path) -> Option<&'a str> {
    if auth["loggedIn"] != true
        || auth["authMethod"] != "claude.ai"
        || auth
            .get("configDirectory")
            .is_some_and(|dir| dir.as_str().map(Path::new) != Some(profile))
    {
        return None;
    }
    auth["accountId"]
        .as_str()
        .or_else(|| auth["email"].as_str())
        .filter(|s| !s.trim().is_empty())
}

fn model_activity(event: &Value) -> bool {
    let positive = |v: &Value| v.as_f64().is_some_and(|n| n > 0.0);
    let usage = |v: &Value| {
        [
            "input_tokens",
            "output_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
        ]
        .iter()
        .any(|key| positive(&v[*key]))
    };
    match event["type"].as_str() {
        Some("assistant") => {
            let report = &event["usage_report"];
            report.is_null()
                || positive(&report["session"]["total_api_duration_ms"])
                || positive(&report["session"]["total_cost_usd"])
                || usage(&event["message"]["usage"])
        }
        Some("result") => {
            positive(&event["duration_api_ms"])
                || positive(&event["total_cost_usd"])
                || usage(&event["usage"])
        }
        _ => false,
    }
}

struct UsageStream {
    report: LimitReport,
    malformed: bool,
}

impl UsageStream {
    fn new() -> Self {
        Self {
            report: LimitReport::Absent,
            malformed: false,
        }
    }

    fn line(&mut self, line: &[u8]) -> Result<(), &'static str> {
        if line.trim_ascii().is_empty() {
            return Ok(());
        }
        let Ok(event) = serde_json::from_slice::<Value>(line) else {
            self.malformed = true;
            return Ok(());
        };
        if model_activity(&event) {
            return Err(PAUSED);
        }
        let current = LimitSource::Usage.parse(&event);
        if current != LimitReport::Absent {
            self.report = current;
        }
        Ok(())
    }

    fn finish(self) -> Result<Vec<Reading>, &'static str> {
        match self.report {
            LimitReport::Absent if !self.malformed => Err("Claude did not report limits"),
            LimitReport::Absent | LimitReport::Invalid => Err("Invalid Claude limit report"),
            LimitReport::Unavailable => Err("Claude limits unavailable"),
            LimitReport::Meters { readings, .. } if !readings.is_empty() => Ok(readings),
            LimitReport::Meters { invalid, .. } if invalid > 0 => Err("Invalid Claude meters"),
            LimitReport::Meters { unknown, .. } if unknown > 0 => {
                Err("No recognized Claude meters")
            }
            LimitReport::Meters { .. } => Err("No Claude meters reported"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zenlid_core::{Freshness, LimitAlertKind, LimitWindow};

    fn usage(percent: f64, reset: i64) -> [Reading; 1] {
        [Reading {
            window: LimitWindow::FiveHour,
            used_percent: percent,
            resets_at: Some(reset),
        }]
    }

    #[test]
    fn schedules_coalesced_checks_from_start_and_backoff_from_completion() {
        let mut plan = Schedule::default();
        assert_eq!(plan.next(&[]), 0);
        plan.begin(100);
        assert_eq!(plan.next(&[]), 1900);
        plan.active = true;
        assert_eq!(plan.next(&[]), 400);
        let mut limits = Limits::default();
        limits.observe(LimitSource::Usage, &usage(45.0, 180), 1, 100);
        assert_eq!(plan.next(limits.meters()), 210);
        plan.request(105, 60);
        assert_eq!(plan.next(limits.meters()), 160);
        plan.request(110, 15);
        plan.request(140, 15);
        assert_eq!(plan.next(limits.meters()), 115);
        plan.begin(210);
        assert_eq!(plan.next(limits.meters()), 510);
        let mut at = 210;
        for delay in [60, 120, 240, 900, 900] {
            plan.complete(at + 2, false);
            at += delay + 2;
            assert_eq!(plan.next(limits.meters()), at);
            plan.begin(at);
        }
        plan.complete(at + 2, true);
        assert_eq!(plan.next(limits.meters()), at + 300);
    }

    #[test]
    fn a_line_can_shorten_the_wait_for_the_next_one() {
        let mut command = Command::new("cmd.exe");
        command.args(["/c", "echo 1& ping -n 30 127.0.0.1 >nul"]);
        let start = Instant::now();
        let deadline = Cell::new(start + Duration::from_secs(60));
        let mut lines = 0;
        let done = capture(command, b"", &deadline, &AtomicBool::new(false), |_| {
            lines += 1;
            deadline.set(Instant::now());
            Ok(())
        });
        assert!(done.is_err() && lines == 1);
        assert!(start.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn stream_checks_cost_even_after_a_valid_report() {
        let parse_output = |stdout: &[u8]| {
            let mut stream = UsageStream::new();
            for line in stdout.split(|&c| c == b'\n') {
                stream.line(line)?;
            }
            stream.finish()
        };
        let line = r#"{"type":"assistant","usage_report":{"rate_limits":{"limits":[{"kind":"session","percent":0},{"kind":"weekly_all","percent":101}]}}}"#;
        let readings = parse_output(format!("bad line\n{line}\r\n").as_bytes()).unwrap();
        assert_eq!(readings[0].used_percent, 0.0);
        for signal in [
            r#"{"type":"result","usage":{"cache_read_input_tokens":1}}"#,
            r#"{"type":"assistant","usage_report":{"session":{"total_cost_usd":0.02}}}"#,
            r#"{"type":"assistant","message":{"content":"synthetic"}}"#,
        ] {
            assert_eq!(
                parse_output(format!("{line}\n{signal}").as_bytes()),
                Err(PAUSED)
            );
        }
        assert_ne!(parse_output(b"{}"), parse_output(b"bad"));
        assert_ne!(
            parse_output(br#"{"type":"assistant","usage_report":{"rate_limits":null}}"#),
            parse_output(br#"{"type":"assistant","usage_report":{"rate_limits":{"limits":[]}}}"#)
        );
    }

    #[test]
    fn login_and_cache_context_are_profile_and_member_specific() {
        let mut probe = Probe {
            profile: PathBuf::from(r"C:\synthetic"),
            cli: Some("test.exe".into()),
            root: PathBuf::new(),
            stop: Arc::default(),
        };
        let auth = serde_json::json!({"loggedIn":true,"authMethod":"claude.ai","accountId":"sample","configDirectory":"C:\\synthetic"});
        let member = verified_member(&auth, &probe.profile).unwrap();
        let context = probe.key(Some((member, None)));
        assert_ne!(context, probe.key(Some(("other", None))));
        assert_ne!(context, probe.key(Some((member, Some("team")))));
        probe.profile = PathBuf::from(r"C:\other");
        assert!(verified_member(&auth, &probe.profile).is_none());
        assert_ne!(context, probe.key(Some((member, None))));
    }

    #[test]
    fn restart_retains_age_and_alerts_but_never_mixes_sources_or_accounts() {
        let root = env::temp_dir().join(format!("zenlid-quota-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let new = || State::new(&root, vec![80]);
        let mut first = new();
        first.select(101, false, 100);
        let alert = first.observe(LimitSource::Usage, &usage(83.0, 2000), 100);
        assert_eq!(alert[0].kind, LimitAlertKind::Reached(80));
        let mut restored = new();
        restored.select(101, true, 1100);
        assert_eq!(
            restored.limits.meters()[0].freshness(1100),
            Freshness::Stale
        );
        assert!(
            restored
                .observe(LimitSource::Usage, &usage(86.0, 2000), 1101)
                .is_empty()
        );
        let weekly = Reading {
            window: LimitWindow::Weekly,
            used_percent: 12.0,
            resets_at: None,
        };
        restored.observe(LimitSource::StatusLine, &[weekly], 1102);
        let mut fallback = new();
        fallback.select(101, true, 1103);
        assert_eq!(fallback.limits.meters().len(), 1);
        assert_eq!(fallback.limits.meters()[0].window, LimitWindow::Weekly);
        let mut disabled = new();
        disabled.select(101, false, 1104);
        assert!(disabled.limits.meters().is_empty());
        fallback.paused = true;
        fallback.save().unwrap();
        let mut paused = new();
        paused.select(101, true, 1105);
        assert!(paused.paused);
        paused.select(102, true, 1106);
        assert!(paused.limits.meters().is_empty());
        assert!(!paused.paused);
        assert!(!paused.path.exists());
        fs::remove_dir(root).unwrap();
    }
}
