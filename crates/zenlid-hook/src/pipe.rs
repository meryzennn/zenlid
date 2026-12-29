use std::{
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{
            E_FAIL, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_BUSY,
            ERROR_PIPE_CONNECTED, ERROR_TIMEOUT, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0,
        },
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE,
            FILE_WRITE_DATA, OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile, SECURITY_IDENTIFICATION,
            SECURITY_SQOS_PRESENT, WriteFile,
        },
        System::{
            IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
            Pipes::{
                ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_MESSAGE,
                PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT, WaitNamedPipeW,
            },
            RemoteDesktop::ProcessIdToSessionId,
            Threading::{
                CreateEventW, GetCurrentProcessId, INFINITE, ResetEvent, SetEvent,
                WaitForMultipleObjects, WaitForSingleObject,
            },
        },
    },
    core::{Error, HSTRING, PCWSTR, Result},
};
use zenlid_core::{
    ClaudeSessions, ClaudeSnapshot, DemoEvent, MAX_EVENT_BYTES, agents::Host, encode_hook,
    hook_message_host,
};

use crate::{connection::profile_dir, user::user_sid};
use zenlid_core::{LimitReport, LimitWindow, Reading, parse_status_line};

const READ_TIMEOUT_MS: u32 = 200;
const WRITE_TIMEOUT_MS: u32 = 50;
// Normal delivery takes a few milliseconds. This only bounds a host that writes
// stdin late or a busy pipe, where giving up early would lose a permission notice.
const HOOK_BUDGET: Duration = Duration::from_millis(250);

#[derive(Debug, PartialEq, Eq)]
pub enum Update {
    Demo(DemoEvent),
    Claude(ClaudeSnapshot),
}

pub enum LiveEvent {
    Hook(Vec<u8>),
    StatusLine(Vec<Reading>),
}

/// Claude's traffic is profile-bound. Other agents belong to the Windows user and session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveChannel {
    Claude,
    Agents,
}

impl LiveChannel {
    fn for_host(host: Host) -> Self {
        if host == Host::Claude {
            Self::Claude
        } else {
            Self::Agents
        }
    }
}

const STATUS_PREFIX: &[u8] = b"limits-v1:";

fn live_event(channel: LiveChannel, bytes: &[u8]) -> Option<LiveEvent> {
    if let Some(json) = bytes.strip_prefix(STATUS_PREFIX) {
        if channel != LiveChannel::Claude {
            return None;
        }
        let readings: Vec<Reading> = serde_json::from_slice(json).ok()?;
        if !(1..=2).contains(&readings.len())
            || readings.iter().any(|r| {
                !matches!(r.window, LimitWindow::FiveHour | LimitWindow::Weekly)
                    || !(0.0..=100.0).contains(&r.used_percent)
                    || r.resets_at
                        .is_some_and(|t| !(1..=253402300799).contains(&t))
            })
            || (readings.len() == 2 && readings[0].window == readings[1].window)
        {
            return None;
        }
        return Some(LiveEvent::StatusLine(readings));
    }
    (LiveChannel::for_host(hook_message_host(bytes)?) == channel)
        .then(|| LiveEvent::Hook(bytes.to_vec()))
}

enum Inbox {
    Demo(Option<DemoEvent>),
    Claude(ClaudeSessions),
    Live(LiveChannel, Box<dyn Fn(LiveEvent) + Send>),
}

impl Inbox {
    fn receive(&mut self, bytes: &[u8]) -> bool {
        match self {
            Self::Demo(latest) => {
                let Some(event) = DemoEvent::decode(bytes) else {
                    return false;
                };
                *latest = Some(event);
                true
            }
            Self::Claude(sessions) => sessions.receive(bytes, Instant::now()),
            Self::Live(channel, publish) => {
                if let Some(event) = live_event(*channel, bytes) {
                    publish(event);
                }
                false
            }
        }
    }
}

pub struct Listener {
    ready: Arc<OwnedHandle>,
    stop: Arc<OwnedHandle>,
    inbox: Arc<Mutex<Inbox>>,
    worker: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn start() -> Result<Self> {
        let sid = user_sid()?;
        Self::start_named(&pipe_name(&sid, "demo")?, &sid, Inbox::Demo(None))
    }

    pub fn start_claude() -> Result<Self> {
        let sid = user_sid()?;
        Self::start_named(
            &claude_pipe_name(&sid)?,
            &sid,
            Inbox::Claude(ClaudeSessions::default()),
        )
    }

    pub fn start_live(
        channel: LiveChannel,
        publish: impl Fn(LiveEvent) + Send + 'static,
    ) -> Result<Self> {
        let sid = user_sid()?;
        Self::start_named(
            &active_pipe_name(&sid, channel)?,
            &sid,
            Inbox::Live(channel, Box::new(publish)),
        )
    }

    fn start_named(name: &HSTRING, sid: &str, initial: Inbox) -> Result<Self> {
        let pipe = create_pipe(name, sid)?;
        let io = event(true)?;
        let ready = Arc::new(event(false)?);
        let stop = Arc::new(event(true)?);
        let inbox = Arc::new(Mutex::new(initial));
        let pending = inbox.clone();
        let wake = ready.clone();
        let cancel = stop.clone();
        let worker = thread::Builder::new()
            .name("zenlid-pipe".into())
            .spawn(move || {
                receive(&pipe, &io, &cancel, |bytes| {
                    // Only the bounded in-memory reducer runs under the lock, never pipe I/O.
                    if !pending.lock().unwrap().receive(bytes) {
                        return;
                    }
                    // SAFETY: The worker holds a reference to the live event.
                    unsafe {
                        let _ = SetEvent(handle(&wake));
                    }
                });
            })
            .map_err(|_| Error::new(E_FAIL, "Could not start the Zenlid pipe listener"))?;
        Ok(Self {
            ready,
            stop,
            inbox,
            worker: Some(worker),
        })
    }

    pub fn ready_handle(&self) -> HANDLE {
        handle(&self.ready)
    }

    /// Consume a demo event or project the current Claude state on a wake or deadline.
    pub fn take_event(&self, page: u8) -> Option<Update> {
        match &mut *self.inbox.lock().unwrap() {
            Inbox::Demo(latest) => latest.take().map(Update::Demo),
            Inbox::Live(..) => None,
            Inbox::Claude(sessions) => {
                Some(Update::Claude(sessions.snapshot(Instant::now(), page)))
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: The stop event lives until the worker exits. Setting it cancels
        // the worker's wait, and the worker completes any pending I/O before exit.
        unsafe {
            let _ = SetEvent(handle(&self.stop));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub fn send(event: DemoEvent, unix_ms: u64) -> Result<()> {
    let name = pipe_name(&user_sid()?, "demo")?;
    let bytes = event
        .encode(unix_ms)
        .map_err(|_| Error::new(E_FAIL, "Could not encode demo event"))?;
    send_message(&name, &bytes)
}

/// Only accept the isolated profile layout from the Phase 0 test procedure.
fn test_profile_id<'a>(config: &'a std::path::Path, local: &std::path::Path) -> Option<&'a str> {
    let profile = config.parent()?;
    let id = profile.file_name()?.to_str()?;
    (local.is_absolute()
        && profile.parent()? == local.join("Zenlid").join("test")
        && config.file_name()? == "claude"
        && id.len() == 32
        && id.bytes().all(|b| b.is_ascii_hexdigit()))
    .then_some(id)
}

fn claude_pipe_name(sid: &str) -> Result<HSTRING> {
    let profile = profile_dir();
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let id = profile
        .as_deref()
        .zip(local.as_deref())
        .and_then(|(config, local)| test_profile_id(config, local))
        .ok_or_else(|| Error::new(E_FAIL, "An isolated Claude test profile is required"))?;
    pipe_name(sid, &format!("claude-{id}"))
}

fn active_pipe_name(sid: &str, channel: LiveChannel) -> Result<HSTRING> {
    let profile = profile_dir();
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    live_pipe_name(sid, channel, profile.as_deref(), local.as_deref())
}

fn live_pipe_name(
    sid: &str,
    channel: LiveChannel,
    profile: Option<&std::path::Path>,
    local: Option<&std::path::Path>,
) -> Result<HSTRING> {
    use std::hash::{DefaultHasher, Hash, Hasher};

    let test_id = profile.zip(local).and_then(|(p, l)| test_profile_id(p, l));
    match (channel, test_id) {
        (LiveChannel::Claude, Some(id)) => pipe_name(sid, &format!("claude-{id}")),
        (LiveChannel::Agents, Some(id)) => pipe_name(sid, &format!("agents-test-{id}")),
        (LiveChannel::Agents, None) => pipe_name(sid, "agents"),
        (LiveChannel::Claude, None) => {
            let profile = profile.ok_or_else(|| Error::new(E_FAIL, "No active Claude profile"))?;
            // The hash separates profiles, not users. The pipe's DACL enforces ownership.
            let mut hasher = DefaultHasher::new();
            profile.to_string_lossy().to_lowercase().hash(&mut hasher);
            pipe_name(sid, &format!("live-{:016x}", hasher.finish()))
        }
    }
}

pub fn send_statusline(input: &[u8]) -> Result<()> {
    let Ok(text) = std::str::from_utf8(input) else {
        return Ok(());
    };
    let LimitReport::Meters { readings, .. } = parse_status_line(text) else {
        return Ok(());
    };
    if readings.is_empty() {
        return Ok(());
    }
    let mut packet = STATUS_PREFIX.to_vec();
    serde_json::to_writer(&mut packet, &readings)
        .map_err(|_| Error::new(E_FAIL, "Invalid usage data"))?;
    deliver_claude(
        &active_pipe_name(&user_sid()?, LiveChannel::Claude)?,
        Instant::now() + HOOK_BUDGET,
        move || Some(packet),
    )
}

pub fn send_hook(host: Host, event_counter: u64) -> Result<()> {
    use std::io::{self, IsTerminal, Read};

    let deadline = Instant::now() + HOOK_BUDGET;
    let name = active_pipe_name(&user_sid()?, LiveChannel::for_host(host))?;
    let stdin = io::stdin();
    if stdin.is_terminal() {
        return Ok(());
    }
    deliver_claude(&name, deadline, move || {
        const MAX_INPUT: usize = 256 * 1024;
        let mut input = Vec::new();
        stdin
            .lock()
            .take(MAX_INPUT as u64 + 1)
            .read_to_end(&mut input)
            .ok()?;
        if input.len() > MAX_INPUT {
            return None;
        }
        encode_hook(host, &input, event_counter)
    })
}

fn remaining_ms(deadline: Instant) -> Result<u32> {
    // Zero means the server's default timeout to WaitNamedPipeW, not a poll.
    let ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis();
    if ms == 0 {
        return Err(Error::from_hresult(ERROR_TIMEOUT.to_hresult()));
    }
    Ok(ms as u32)
}

fn wait_for_slot(name: &HSTRING, timeout_ms: u32) -> Result<()> {
    // SAFETY: The local pipe name is NUL-terminated and live for this bounded wait.
    unsafe { WaitNamedPipeW(name, timeout_ms).ok() }
}

fn deliver_claude(
    name: &HSTRING,
    deadline: Instant,
    read_input: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
) -> Result<()> {
    // Exit at once when no preview is running. A busy pipe is retried after the
    // input is ready, so a slow host never holds the single pipe instance.
    if let Err(error) = wait_for_slot(name, 1)
        && error.code() == ERROR_FILE_NOT_FOUND.to_hresult()
    {
        return Err(error);
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            if let Some(bytes) = read_input() {
                let _ = tx.send(bytes);
            }
        })
        .map_err(|_| Error::new(E_FAIL, "Could not read the hook input"))?;
    let Ok(bytes) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) else {
        return Ok(());
    };
    let pipe = loop {
        match open_client(name) {
            // Another helper may take the slot after each wait. Retry acquisition
            // only, never a write whose delivery is uncertain.
            Err(error) if error.code() == ERROR_PIPE_BUSY.to_hresult() => {
                wait_for_slot(name, remaining_ms(deadline)?)?;
            }
            result => break result?,
        }
    };
    write_message(&pipe, &bytes, remaining_ms(deadline)?)
}

fn open_client(name: &HSTRING) -> Result<OwnedHandle> {
    // SAFETY: The pipe name is local and the resulting handle is owned here.
    // Identification-only SQOS prevents a receiver from acting as this client.
    unsafe {
        let pipe = CreateFileW(
            name,
            FILE_WRITE_DATA.0,
            FILE_SHARE_MODE(0),
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            None,
        )?;
        Ok(OwnedHandle::from_raw_handle(pipe.0))
    }
}

fn send_message(name: &HSTRING, bytes: &[u8]) -> Result<()> {
    write_message(&open_client(name)?, bytes, WRITE_TIMEOUT_MS)
}

fn write_message(pipe: &OwnedHandle, bytes: &[u8], timeout_ms: u32) -> Result<()> {
    let io = event(true)?;
    let transferred = perform_io(handle(pipe), handle(&io), None, timeout_ms, |operation| {
        // SAFETY: The encoded message remains alive until perform_io returns.
        unsafe { WriteFile(handle(pipe), Some(bytes), None, Some(operation)) }
    });
    if transferred == Some(bytes.len() as u32) {
        Ok(())
    } else {
        Err(Error::new(E_FAIL, "The event could not be delivered"))
    }
}

fn receive(
    pipe: &OwnedHandle,
    io: &OwnedHandle,
    stop: &OwnedHandle,
    mut accept: impl FnMut(&[u8]),
) {
    let (pipe, io, stop) = (handle(pipe), handle(io), handle(stop));
    let mut bytes = [0; MAX_EVENT_BYTES];
    // SAFETY: These handles belong to the worker and remain live for the loop.
    while unsafe { WaitForSingleObject(stop, 0) } != WAIT_OBJECT_0 {
        let connected = perform_io(pipe, io, Some(stop), INFINITE, |operation| {
            // SAFETY: perform_io keeps the overlapped connect live until completion.
            unsafe { ConnectNamedPipe(pipe, Some(operation)) }
        });
        if connected.is_none() {
            break;
        }
        let count = perform_io(pipe, io, Some(stop), READ_TIMEOUT_MS, |operation| {
            // SAFETY: The fixed buffer cannot move or be accessed until perform_io returns.
            unsafe { ReadFile(pipe, Some(&mut bytes), None, Some(operation)) }
        });
        if let Some(message) = count.and_then(|n| bytes.get(..n as usize)) {
            accept(message);
        }
        // SAFETY: All I/O for this connection has completed before disconnecting.
        unsafe {
            let _ = DisconnectNamedPipe(pipe);
        }
    }
}

fn perform_io(
    pipe: HANDLE,
    event: HANDLE,
    stop: Option<HANDLE>,
    timeout_ms: u32,
    start: impl FnOnce(*mut OVERLAPPED) -> Result<()>,
) -> Option<u32> {
    let mut operation = OVERLAPPED {
        hEvent: event,
        ..Default::default()
    };
    let pointer = &raw mut operation;
    let mut bytes = 0;
    // SAFETY: The stack operation and the caller's buffer stay live until the
    // operation completes. A timeout or stop first cancels and drains pending I/O.
    unsafe {
        ResetEvent(event).ok()?;
        match start(pointer) {
            Ok(()) => {}
            Err(error)
                if error.code() == ERROR_PIPE_CONNECTED.to_hresult()
                    || error.code() == ERROR_NO_DATA.to_hresult() =>
            {
                return Some(0);
            }
            Err(error) if error.code() == ERROR_IO_PENDING.to_hresult() => {
                let handles = [event, stop.unwrap_or(event)];
                let count = 1 + usize::from(stop.is_some());
                if WaitForMultipleObjects(&handles[..count], false, timeout_ms) != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(pipe, Some(pointer));
                    let _ = GetOverlappedResult(pipe, pointer, &mut bytes, true);
                    return None;
                }
            }
            Err(_) => return None,
        }
        GetOverlappedResult(pipe, pointer, &mut bytes, false).ok()?;
    }
    Some(bytes)
}

fn pipe_name(sid: &str, channel: &str) -> Result<HSTRING> {
    let mut session = 0;
    // SAFETY: The current PID is live and session is a valid output location.
    unsafe {
        ProcessIdToSessionId(GetCurrentProcessId(), &mut session)?;
    }
    Ok(HSTRING::from(format!(
        r"\\.\pipe\zenlid-{sid}-{session}-{channel}"
    )))
}

fn create_pipe(name: &HSTRING, sid: &str) -> Result<OwnedHandle> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})"));
    // SAFETY: The descriptor is allocated by Windows and stays live until
    // CreateNamedPipeW returns. The pipe handle is owned on success.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            ..Default::default()
        };
        let pipe = CreateNamedPipeW(
            name,
            PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            MAX_EVENT_BYTES as u32,
            WRITE_TIMEOUT_MS,
            Some(&security),
        );
        let result = if pipe.is_invalid() {
            Err(Error::from_thread())
        } else {
            Ok(OwnedHandle::from_raw_handle(pipe.0))
        };
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        result
    }
}

fn event(manual_reset: bool) -> Result<OwnedHandle> {
    // SAFETY: The unnamed, non-inheritable event handle is owned on success.
    unsafe {
        let event = CreateEventW(None, manual_reset, false, PCWSTR::null())?;
        Ok(OwnedHandle::from_raw_handle(event.0))
    }
}

fn handle(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_TIMEOUT_MS: u32 = 2000;

    #[test]
    fn live_channel_rejects_free_form_data_and_invalid_limits() {
        let channel = LiveChannel::Claude;
        assert!(live_event(channel, b"{\"prompt\":\"private\"}\n").is_none());
        let packet = |percent| {
            format!(
                "limits-v1:[{{\"window\":\"five_hour\",\"used_percent\":{percent},\"resets_at\":null}}]"
            )
        };
        assert!(live_event(channel, packet(101).as_bytes()).is_none());
        assert!(live_event(LiveChannel::Agents, packet(80).as_bytes()).is_none());
        assert!(
            matches!(live_event(channel, packet(80).as_bytes()), Some(LiveEvent::StatusLine(r)) if r[0].used_percent==80.0)
        );
    }

    #[test]
    fn omp_crosses_claude_profile_boundaries_without_leaking_test_events() {
        use std::{path::Path, sync::mpsc, time::SystemTime};

        let sid = user_sid().unwrap();
        let local = Path::new(r"C:\fixture");
        let profile = Path::new(r"C:\fixture\first");
        let other_profile = Path::new(r"C:\fixture\second");
        let resolve = |channel, config| live_pipe_name(&sid, channel, config, Some(local)).unwrap();
        let shared = resolve(LiveChannel::Agents, Some(profile));
        assert_eq!(shared, resolve(LiveChannel::Agents, Some(other_profile)));
        assert_eq!(shared, resolve(LiveChannel::Agents, None));
        assert_ne!(
            resolve(LiveChannel::Claude, Some(profile)),
            resolve(LiveChannel::Claude, Some(other_profile)),
        );

        let id = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let test_profile = local
            .join("Zenlid/test")
            .join(format!("{id:032x}"))
            .join("claude");
        let name = resolve(LiveChannel::Agents, Some(&test_profile));
        assert_ne!(name, shared);
        assert_ne!(name, resolve(LiveChannel::Claude, Some(&test_profile)));
        let (send, received) = mpsc::channel();
        let _listener = Listener::start_named(
            &name,
            &sid,
            Inbox::Live(
                LiveChannel::Agents,
                Box::new(move |event| send.send(event).unwrap()),
            ),
        )
        .unwrap();

        let fixture =
            br#"{"hook_event_name":"Invocation","session_id":"fixture","model":"synthetic-model"}"#;
        wait_for_client_slot(&name);
        send_message(&name, &encode_hook(Host::Claude, fixture, 1).unwrap()).unwrap();
        wait_for_client_slot(&name);
        send_message(&name, &encode_hook(Host::Omp, fixture, 2).unwrap()).unwrap();
        let LiveEvent::Hook(bytes) = received.recv_timeout(Duration::from_secs(2)).unwrap() else {
            panic!("expected an OMP hook");
        };
        assert_eq!(hook_message_host(&bytes), Some(Host::Omp));
        assert!(live_event(LiveChannel::Claude, &bytes).is_none());
    }

    fn test_listener(scenario: &str, inbox: Inbox) -> (Listener, HSTRING) {
        let sid = user_sid().unwrap();
        let name = HSTRING::from(format!(
            r"\\.\pipe\zenlid-ipc-test-{}-{scenario}",
            std::process::id(),
        ));
        (Listener::start_named(&name, &sid, inbox).unwrap(), name)
    }

    fn wait_for_client_slot(name: &HSTRING) {
        // SAFETY: The name is a live NUL-terminated buffer for the bounded wait.
        unsafe { WaitNamedPipeW(name, TEST_TIMEOUT_MS).ok().unwrap() }
    }

    #[test]
    fn rejects_malformed_input_and_recovers_from_a_stalled_client() {
        let (listener, name) = test_listener("delivery", Inbox::Demo(None));
        wait_for_client_slot(&name);
        send_message(&name, b"{invalid json}\n").unwrap();
        wait_for_client_slot(&name);
        assert_eq!(listener.take_event(0), None);

        let stalled = open_client(&name).unwrap();
        wait_for_client_slot(&name);
        send_message(&name, &DemoEvent::PermissionRequest.encode(0).unwrap()).unwrap();
        // SAFETY: The listener owns the ready event throughout this bounded wait.
        let wake = unsafe { WaitForSingleObject(listener.ready_handle(), TEST_TIMEOUT_MS) };
        assert_eq!(wake, WAIT_OBJECT_0);
        assert_eq!(
            listener.take_event(0),
            Some(Update::Demo(DemoEvent::PermissionRequest))
        );
        drop(stalled);
    }

    #[test]
    fn newest_demo_state_survives_a_burst() {
        let (listener, name) = test_listener("latest", Inbox::Demo(None));
        for event in [
            DemoEvent::PermissionRequest,
            DemoEvent::PermissionRequest,
            DemoEvent::SessionEnd,
        ] {
            wait_for_client_slot(&name);
            send_message(&name, &event.encode(0).unwrap()).unwrap();
        }
        wait_for_client_slot(&name);
        assert_eq!(
            listener.take_event(0),
            Some(Update::Demo(DemoEvent::SessionEnd))
        );
        assert_eq!(listener.take_event(0), None);
    }

    #[test]
    fn simultaneous_and_late_hooks_are_all_delivered() {
        const HOOKS: usize = 24;
        let (listener, name) = test_listener("burst", Inbox::Claude(ClaudeSessions::default()));
        wait_for_client_slot(&name);
        let timeout = Duration::from_millis(u64::from(TEST_TIMEOUT_MS));
        let start = Arc::new(std::sync::Barrier::new(HOOKS));
        let hooks: Vec<_> = (0..HOOKS)
            .map(|i| {
                let (name, start) = (name.clone(), start.clone());
                thread::spawn(move || {
                    start.wait();
                    deliver_claude(&name, Instant::now() + timeout, move || {
                        // Half of the hosts write their input after the helper starts.
                        thread::sleep(Duration::from_millis(40 * (i as u64 % 2)));
                        let json = format!(
                            r#"{{"hook_event_name":"PermissionRequest","session_id":"s{i}"}}"#
                        );
                        encode_hook(Host::Claude, json.as_bytes(), 1)
                    })
                })
            })
            .collect();
        for hook in hooks {
            hook.join().unwrap().unwrap();
        }
        wait_for_client_slot(&name);
        let Some(Update::Claude(snapshot)) = listener.take_event(0) else {
            unreachable!()
        };
        assert_eq!(snapshot.waiting, HOOKS);
    }

    #[test]
    fn stalled_input_does_not_block_another_sessions_permission_request() {
        let (listener, name) =
            test_listener("parallel-hooks", Inbox::Claude(ClaudeSessions::default()));
        wait_for_client_slot(&name);
        let timeout = Duration::from_millis(u64::from(TEST_TIMEOUT_MS));
        let (reading, started) = std::sync::mpsc::sync_channel(1);
        let (release, blocked) = std::sync::mpsc::sync_channel(1);
        let first = name.clone();
        let slow = thread::spawn(move || {
            deliver_claude(&first, Instant::now() + timeout, move || {
                reading.send(()).unwrap();
                blocked.recv_timeout(timeout).ok()?;
                encode_hook(
                    Host::Claude,
                    br#"{"hook_event_name":"UserPromptSubmit","session_id":"slow"}"#,
                    1,
                )
            })
        });
        started.recv_timeout(timeout).unwrap();
        deliver_claude(&name, Instant::now() + timeout, || {
            encode_hook(
                Host::Claude,
                br#"{"hook_event_name":"PermissionRequest","session_id":"fast"}"#,
                2,
            )
        })
        .unwrap();
        wait_for_client_slot(&name);
        let Some(Update::Claude(before)) = listener.take_event(0) else {
            unreachable!()
        };
        assert_eq!((before.total, before.waiting), (1, 1));
        release.send(()).unwrap();
        slow.join().unwrap().unwrap();
        wait_for_client_slot(&name);
        let Some(Update::Claude(after)) = listener.take_event(0) else {
            unreachable!()
        };
        assert_eq!((after.total, after.waiting), (2, 1));
        assert_eq!(after.compact, before.compact);
    }

    #[test]
    fn shutdown_cancels_a_pending_connection() {
        let (listener, name) = test_listener("shutdown", Inbox::Demo(None));
        wait_for_client_slot(&name);
        let (finished, wait) = std::sync::mpsc::channel();
        thread::spawn(move || {
            drop(listener);
            finished.send(()).unwrap();
        });
        wait.recv_timeout(Duration::from_millis(u64::from(TEST_TIMEOUT_MS)))
            .unwrap();
        assert!(open_client(&name).is_err());
    }
}
