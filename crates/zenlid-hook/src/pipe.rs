use std::{
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    thread::{self, JoinHandle},
};

use windows::{
    Win32::{
        Foundation::{
            E_FAIL, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL,
            LocalFree, WAIT_OBJECT_0,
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
                PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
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
use zenlid_core::{DemoEvent, MAX_EVENT_BYTES};

use crate::user::user_sid;

const READ_TIMEOUT_MS: u32 = 200;
const WRITE_TIMEOUT_MS: u32 = 50;

pub struct Listener {
    ready: Arc<OwnedHandle>,
    stop: Arc<OwnedHandle>,
    latest: Arc<AtomicU8>,
    worker: Option<JoinHandle<()>>,
}

impl Listener {
    pub fn start() -> Result<Self> {
        let sid = user_sid()?;
        Self::start_named(&demo_pipe_name(&sid)?, &sid)
    }

    fn start_named(name: &HSTRING, sid: &str) -> Result<Self> {
        let pipe = create_pipe(name, sid)?;
        let io = event(true)?;
        let ready = Arc::new(event(false)?);
        let stop = Arc::new(event(true)?);
        let latest = Arc::new(AtomicU8::new(0));
        let pending = latest.clone();
        let wake = ready.clone();
        let cancel = stop.clone();
        let worker = thread::Builder::new()
            .name("zenlid-demo-pipe".into())
            .spawn(move || {
                receive(&pipe, &io, &cancel, |event| {
                    // The demo has one session, so its newest state supersedes older states.
                    let value = match event {
                        DemoEvent::PermissionRequest => 1,
                        DemoEvent::SessionEnd => 2,
                    };
                    pending.store(value, Ordering::Release);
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
            latest,
            worker: Some(worker),
        })
    }

    pub fn ready_handle(&self) -> HANDLE {
        handle(&self.ready)
    }

    pub fn take_event(&self) -> Option<DemoEvent> {
        match self.latest.swap(0, Ordering::AcqRel) {
            1 => Some(DemoEvent::PermissionRequest),
            2 => Some(DemoEvent::SessionEnd),
            _ => None,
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
    let name = demo_pipe_name(&user_sid()?)?;
    let bytes = event
        .encode(unix_ms)
        .map_err(|_| Error::new(E_FAIL, "Could not encode demo event"))?;
    send_message(&name, &bytes)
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
    let io = event(true)?;
    let pipe = open_client(name)?;
    let transferred = perform_io(
        handle(&pipe),
        handle(&io),
        None,
        WRITE_TIMEOUT_MS,
        |operation| {
            // SAFETY: The encoded message remains alive until perform_io returns.
            unsafe { WriteFile(handle(&pipe), Some(bytes), None, Some(operation)) }
        },
    );
    if transferred == Some(bytes.len() as u32) {
        Ok(())
    } else {
        Err(Error::new(E_FAIL, "The demo event could not be delivered"))
    }
}

fn receive(
    pipe: &OwnedHandle,
    io: &OwnedHandle,
    stop: &OwnedHandle,
    mut accept: impl FnMut(DemoEvent),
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
        if let Some(event) = count
            .and_then(|n| bytes.get(..n as usize))
            .and_then(DemoEvent::decode)
        {
            accept(event);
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

fn demo_pipe_name(sid: &str) -> Result<HSTRING> {
    let mut session = 0;
    // SAFETY: The current PID is live and session is a valid output location.
    unsafe {
        ProcessIdToSessionId(GetCurrentProcessId(), &mut session)?;
    }
    Ok(HSTRING::from(format!(
        r"\\.\pipe\zenlid-{sid}-{session}-demo"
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
    use std::time::Duration;
    use windows::Win32::System::Pipes::WaitNamedPipeW;

    const TEST_TIMEOUT_MS: u32 = 2000;

    fn test_listener(scenario: &str) -> (Listener, HSTRING) {
        let sid = user_sid().unwrap();
        let name = HSTRING::from(format!(
            r"\\.\pipe\zenlid-ipc-test-{}-{scenario}",
            std::process::id(),
        ));
        (Listener::start_named(&name, &sid).unwrap(), name)
    }

    fn wait_for_client_slot(name: &HSTRING) {
        // SAFETY: The name is a live NUL-terminated buffer for the bounded wait.
        unsafe { WaitNamedPipeW(name, TEST_TIMEOUT_MS).ok().unwrap() }
    }

    #[test]
    fn rejects_malformed_input_and_recovers_from_a_stalled_client() {
        let (listener, name) = test_listener("delivery");
        wait_for_client_slot(&name);
        send_message(&name, b"{invalid json}\n").unwrap();
        wait_for_client_slot(&name);
        assert_eq!(listener.take_event(), None);

        let stalled = open_client(&name).unwrap();
        wait_for_client_slot(&name);
        send_message(&name, &DemoEvent::PermissionRequest.encode(0).unwrap()).unwrap();
        // SAFETY: The listener owns the ready event throughout this bounded wait.
        let wake = unsafe { WaitForSingleObject(listener.ready_handle(), TEST_TIMEOUT_MS) };
        assert_eq!(wake, WAIT_OBJECT_0);
        assert_eq!(listener.take_event(), Some(DemoEvent::PermissionRequest));
        drop(stalled);
    }

    #[test]
    fn newest_demo_state_survives_a_burst() {
        let (listener, name) = test_listener("latest");
        for event in [
            DemoEvent::PermissionRequest,
            DemoEvent::PermissionRequest,
            DemoEvent::SessionEnd,
        ] {
            wait_for_client_slot(&name);
            send_message(&name, &event.encode(0).unwrap()).unwrap();
        }
        wait_for_client_slot(&name);
        assert_eq!(listener.take_event(), Some(DemoEvent::SessionEnd));
        assert_eq!(listener.take_event(), None);
    }

    #[test]
    fn shutdown_cancels_a_pending_connection() {
        let (listener, name) = test_listener("shutdown");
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
