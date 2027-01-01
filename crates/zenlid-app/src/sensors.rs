//! Notices when a program uses the microphone or the camera.
//!
//! Windows records this for its own privacy page, in the registry of the user. Only whether a
//! device is in use leaves this file, never which program uses it.
use crate::transcripts::{event, handle};
use std::{io, os::windows::io::OwnedHandle, sync::Arc, thread};
use windows::{
    Win32::{
        Foundation::WAIT_OBJECT_0,
        System::{
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_READ, REG_NOTIFY_CHANGE_LAST_SET,
                REG_NOTIFY_CHANGE_NAME, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW,
                RegNotifyChangeKeyValue, RegOpenKeyExW,
            },
            SystemInformation::{GetSystemTimePreciseAsFileTime, GetTickCount64},
            Threading::{INFINITE, SetEvent, WaitForMultipleObjects},
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

const RECORDS: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";
const MICROPHONE: [PCWSTR; 2] = [w!("microphone"), w!("microphone\\NonPackaged")];
const CAMERA: [PCWSTR; 2] = [w!("webcam"), w!("webcam\\NonPackaged")];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InUse {
    pub microphone: bool,
    pub camera: bool,
}

/// Reports what is in use now and after every change.
pub fn watch(publish: impl Fn(InUse) + Send + 'static) -> io::Result<Watch> {
    watch_at(RECORDS.into(), publish)
}

fn watch_at(records: HSTRING, publish: impl Fn(InUse) + Send + 'static) -> io::Result<Watch> {
    Watch::start("zenlid-sensors", move |stop| {
        let _ = run(&records, stop, publish);
    })
}

/// A worker that waits for events of Windows. Dropping it ends the watch.
pub struct Watch {
    stop: Arc<OwnedHandle>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Watch {
    /// The work has to return once the event is set.
    pub fn start(name: &str, work: impl FnOnce(&OwnedHandle) + Send + 'static) -> io::Result<Self> {
        let stop = Arc::new(event(true)?);
        let stopped = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name(name.into())
            .spawn(move || work(&stopped))?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: The event lives until the worker has been joined.
        unsafe {
            let _ = SetEvent(handle(&*self.stop));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run(
    records: &HSTRING,
    stop: &OwnedHandle,
    publish: impl Fn(InUse),
) -> windows::core::Result<()> {
    let root = Key::open(HKEY_CURRENT_USER, PCWSTR(records.as_ptr()))?;
    let changed = event(false)?;
    let mut last = None;
    loop {
        // Asked for before reading, so a change in between is not lost.
        // SAFETY: The key and the event outlive the request, which ends with the key.
        unsafe {
            RegNotifyChangeKeyValue(
                root.0,
                true,
                REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
                Some(handle(&changed)),
                true,
            )
        }
        .ok()?;
        let now = root.read();
        if last != Some(now) {
            last = Some(now);
            publish(now);
        }
        // SAFETY: Both events are live for the whole wait.
        let woken =
            unsafe { WaitForMultipleObjects(&[handle(stop), handle(&changed)], false, INFINITE) };
        if woken.0 != WAIT_OBJECT_0.0 + 1 {
            return Ok(());
        }
    }
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: This is the only owner of an open key.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

impl Key {
    fn open(parent: HKEY, path: PCWSTR) -> windows::core::Result<Self> {
        let mut key = HKEY::default();
        // SAFETY: The path is terminated and the result is writable.
        unsafe { RegOpenKeyExW(parent, path, None, KEY_READ, &mut key) }.ok()?;
        Ok(Self(key))
    }

    fn read(&self) -> InUse {
        // SAFETY: These calls take no arguments and return plain numbers.
        let (time, up) = unsafe { (GetSystemTimePreciseAsFileTime(), GetTickCount64()) };
        let now = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
        let started = now.saturating_sub(up * 10_000);
        let used = |device: [PCWSTR; 2]| {
            device
                .into_iter()
                .filter_map(|path| Self::open(self.0, path).ok())
                .any(|programs| programs.any_in_use(started))
        };
        InUse {
            microphone: used(MICROPHONE),
            camera: used(CAMERA),
        }
    }

    /// Whether one of the programs below this key uses its device.
    fn any_in_use(&self, started: u64) -> bool {
        // Names of keys have at most 255 characters.
        let mut name = [0u16; 256];
        for index in 0.. {
            let mut length = name.len() as u32;
            let buffer = Some(PWSTR(name.as_mut_ptr()));
            // SAFETY: The buffer has `length` units, and Windows terminates the name in it.
            let found = unsafe {
                RegEnumKeyExW(self.0, index, buffer, &mut length, None, None, None, None)
            };
            if found.is_err() {
                break;
            }
            let program = PCWSTR(name.as_ptr());
            let begun = self.time(program, w!("LastUsedTimeStart"));
            let ended = self.time(program, w!("LastUsedTimeStop"));
            if begun
                .zip(ended)
                .is_some_and(|(begun, ended)| in_use(begun, ended, started))
                && !relays(&String::from_utf16_lossy(&name[..length as usize]))
            {
                return true;
            }
        }
        false
    }

    fn time(&self, program: PCWSTR, name: PCWSTR) -> Option<u64> {
        let mut value = 0u64;
        let mut size = size_of::<u64>() as u32;
        let data = Some((&raw mut value).cast());
        // SAFETY: Both names are terminated, and the value has `size` bytes.
        unsafe {
            RegGetValueW(
                self.0,
                program,
                name,
                RRF_RT_REG_QWORD,
                None,
                data,
                Some(&mut size),
            )
        }
        .is_ok()
        .then_some(value)
    }
}

/// The end is zero during use. It also stays zero when the PC lost its power meanwhile, so
/// what began before Windows started does not count.
fn in_use(begun: u64, ended: u64, started: u64) -> bool {
    ended == 0 && begun > started
}

/// A mixer holds the microphone all day to pass it on. The programs that listen to it have
/// records of their own.
/// shortcut: only VoiceMeeter is known, add other mixers when somebody uses one.
fn relays(program: &str) -> bool {
    let file = program.rsplit('#').next().unwrap_or(program);
    file.get(..11)
        .is_some_and(|name| name.eq_ignore_ascii_case("voicemeeter"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, time::Duration};
    use windows::Win32::System::Registry::{REG_QWORD, RegDeleteTreeW, RegSetKeyValueW};

    #[test]
    fn a_program_counts_from_its_start_until_its_end() {
        let root = HSTRING::from(format!("Software\\Zenlid.Test.{}", std::process::id()));
        let set = |program: &str, name: PCWSTR, value: u64| {
            let key = HSTRING::from(format!("{root}\\{program}"));
            let data = Some((&raw const value).cast());
            // SAFETY: The names are terminated, and the value has eight bytes.
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_QWORD.0, data, 8) }
                .ok()
                .unwrap();
        };
        let (begun, ended) = (w!("LastUsedTimeStart"), w!("LastUsedTimeStop"));
        let future = u64::MAX / 4;
        // Left over from before Windows started, and a mixer.
        set("microphone\\NonPackaged\\C:#old.exe", begun, 1);
        set("microphone\\NonPackaged\\C:#old.exe", ended, 0);
        let mixer = "microphone\\NonPackaged\\C:#VB#voicemeeter8x64.exe";
        set(mixer, begun, future);
        set(mixer, ended, 0);

        let (tx, rx) = mpsc::channel();
        let sensors = watch_at(root.clone(), move |used| {
            let _ = tx.send(used);
        })
        .unwrap();
        let next = || rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let quiet = InUse::default();
        assert_eq!(next(), quiet);

        let call = "microphone\\NonPackaged\\C:#call.exe";
        set(call, begun, future);
        set(call, ended, 0);
        let listening = InUse {
            microphone: true,
            camera: false,
        };
        assert_eq!(next(), listening);
        // The first camera program ever adds the key for cameras.
        set("webcam\\Camera_8wekyb3d8bbwe", begun, future);
        set("webcam\\Camera_8wekyb3d8bbwe", ended, 0);
        assert_eq!(
            next(),
            InUse {
                camera: true,
                ..listening
            }
        );
        set(call, ended, future + 1);
        set("webcam\\Camera_8wekyb3d8bbwe", ended, future + 1);
        let last = std::iter::repeat_with(next).find(|used| *used == quiet);
        assert_eq!(last, Some(quiet));

        drop(sensors);
        // SAFETY: The name is terminated and belongs to this test alone.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &root) }
            .ok()
            .unwrap();
    }
}
