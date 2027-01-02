//! Notices when the volume of the PC or Caps Lock changes.
//!
//! Windows calls back for the volume. Nothing reports Caps Lock without also telling which
//! other keys are pressed, so its state is read after there was some input, and nothing else.
use crate::transcripts::{event, handle};
use std::{
    ffi::c_void,
    io,
    os::windows::io::OwnedHandle,
    sync::{Arc, OnceLock},
    thread,
};
use windows::{
    Win32::{
        Foundation::{E_NOINTERFACE, PROPERTYKEY, S_OK, WAIT_OBJECT_0, WAIT_TIMEOUT},
        Media::Audio::{
            AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, EDataFlow, ERole,
            Endpoints::{
                IAudioEndpointVolume, IAudioEndpointVolumeCallback,
                IAudioEndpointVolumeCallback_Vtbl,
            },
            IMMDeviceEnumerator, IMMNotificationClient, IMMNotificationClient_Vtbl,
            MMDeviceEnumerator, eMultimedia, eRender,
        },
        System::{
            Com::{
                CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
            },
            Threading::{SetEvent, WaitForMultipleObjects},
        },
        UI::Input::KeyboardAndMouse::{GetKeyState, GetLastInputInfo, LASTINPUTINFO, VK_CAPITAL},
    },
    core::{GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, Result},
};

use zenlid_core::battery::Battery;

/// Soon enough for a key that was just pressed.
const LOOK_MS: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// From 0 to 1, as Windows shows it.
    pub level: f32,
    pub muted: bool,
}

impl Loudness {
    pub fn percent(self) -> u32 {
        (self.level * 100.0).round() as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    /// Before and after the change.
    Volume(Loudness, Loudness),
    CapsLock(bool),
    /// The charger came or went, or the battery runs low.
    Battery(Battery),
    Shot {
        saved: bool,
        copied: bool,
    },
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

/// Reports changes only, never what it finds first.
pub fn watch(publish: impl Fn(Level) + Send + 'static) -> io::Result<Watch> {
    Watch::start("zenlid-hud", move |stop| {
        // SAFETY: This thread is new. The call is balanced below, after every COM object.
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() {
                let _ = run(stop, publish);
                CoUninitialize();
            }
        }
    })
}

/// Set by callbacks of the audio service, which may arrive late. That is why they live forever.
static CHANGED: OnceLock<OwnedHandle> = OnceLock::new();
static SWITCHED: OnceLock<OwnedHandle> = OnceLock::new();

fn ring(bell: &OnceLock<OwnedHandle>) -> HRESULT {
    if let Some(event) = bell.get() {
        // SAFETY: The event is never closed.
        unsafe {
            let _ = SetEvent(handle(event));
        }
    }
    S_OK
}

fn bell(slot: &'static OnceLock<OwnedHandle>) -> io::Result<&'static OwnedHandle> {
    if slot.get().is_none() {
        let _ = slot.set(event(false)?);
    }
    Ok(slot.get().expect("just set"))
}

/// A COM object without state, so it can live forever and ignore its reference count.
#[repr(C)]
struct Listener<T: 'static>(&'static T);

impl<T> Listener<T> {
    fn raw(&'static self) -> *mut c_void {
        std::ptr::from_ref(self).cast_mut().cast()
    }
}

static VOLUME: Listener<IAudioEndpointVolumeCallback_Vtbl> =
    Listener(&IAudioEndpointVolumeCallback_Vtbl {
        base__: base::<IAudioEndpointVolumeCallback>(),
        OnNotify: volume_changed,
    });
static DEVICES: Listener<IMMNotificationClient_Vtbl> = Listener(&IMMNotificationClient_Vtbl {
    base__: base::<IMMNotificationClient>(),
    OnDeviceStateChanged: state_changed,
    OnDeviceAdded: device,
    OnDeviceRemoved: device,
    OnDefaultDeviceChanged: default_changed,
    OnPropertyValueChanged: property_changed,
});

const fn base<T: Interface>() -> IUnknown_Vtbl {
    IUnknown_Vtbl {
        QueryInterface: query::<T>,
        AddRef: count,
        Release: count,
    }
}

unsafe extern "system" fn query<T: Interface>(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: COM passes a valid IID and output slot. The static object never goes away.
    unsafe {
        let known = *iid == T::IID || *iid == IUnknown::IID;
        *out = if known { this } else { std::ptr::null_mut() };
        if known { S_OK } else { E_NOINTERFACE }
    }
}

unsafe extern "system" fn count(_: *mut c_void) -> u32 {
    1
}
unsafe extern "system" fn volume_changed(
    _: *mut c_void,
    _: *mut AUDIO_VOLUME_NOTIFICATION_DATA,
) -> HRESULT {
    ring(&CHANGED)
}
unsafe extern "system" fn default_changed(
    _: *mut c_void,
    flow: EDataFlow,
    role: ERole,
    _: PCWSTR,
) -> HRESULT {
    if flow == eRender && role == eMultimedia {
        return ring(&SWITCHED);
    }
    S_OK
}
unsafe extern "system" fn state_changed(_: *mut c_void, _: PCWSTR, _: DEVICE_STATE) -> HRESULT {
    S_OK
}
unsafe extern "system" fn device(_: *mut c_void, _: PCWSTR) -> HRESULT {
    S_OK
}
unsafe extern "system" fn property_changed(_: *mut c_void, _: PCWSTR, _: PROPERTYKEY) -> HRESULT {
    S_OK
}

/// The volume of the device that plays now.
struct Speakers(IAudioEndpointVolume);

impl Speakers {
    fn open(devices: &IMMDeviceEnumerator) -> Result<Self> {
        // SAFETY: COM is initialized on this thread, and the listener lives forever.
        unsafe {
            let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let listener = VOLUME.raw();
            volume.RegisterControlChangeNotify(IAudioEndpointVolumeCallback::from_raw_borrowed(
                &listener,
            ))?;
            Ok(Self(volume))
        }
    }

    fn read(&self) -> Result<Loudness> {
        // SAFETY: The interface is live and both calls return plain values.
        unsafe {
            Ok(Loudness {
                level: self.0.GetMasterVolumeLevelScalar()?.clamp(0.0, 1.0),
                muted: self.0.GetMute()?.as_bool(),
            })
        }
    }
}

impl Drop for Speakers {
    fn drop(&mut self) {
        let listener = VOLUME.raw();
        // SAFETY: The same listener was registered when this was opened.
        unsafe {
            let listener = IAudioEndpointVolumeCallback::from_raw_borrowed(&listener);
            let _ = self.0.UnregisterControlChangeNotify(listener);
        }
    }
}

fn run(stop: &OwnedHandle, publish: impl Fn(Level)) -> Result<()> {
    let (changed, switched) = (bell(&CHANGED)?, bell(&SWITCHED)?);
    // SAFETY: COM is initialized on this thread, and the listener lives forever.
    let devices: IMMDeviceEnumerator = unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let listener = DEVICES.raw();
        devices.RegisterEndpointNotificationCallback(IMMNotificationClient::from_raw_borrowed(
            &listener,
        ))?;
        devices
    };
    let mut speakers = Speakers::open(&devices).ok();
    let mut volume = speakers.as_ref().and_then(|s| s.read().ok());
    let mut keys = Keys::default();
    keys.changed();
    loop {
        let events = [handle(stop), handle(switched), handle(changed)];
        // SAFETY: All three events are live for the whole wait.
        let woken = unsafe { WaitForMultipleObjects(&events, false, LOOK_MS) };
        if woken == WAIT_TIMEOUT {
            if let Some(on) = keys.changed() {
                publish(Level::CapsLock(on));
            }
        } else if woken.0 == WAIT_OBJECT_0.0 + 1 {
            // Another device has a volume of its own, which nobody has just changed.
            drop(speakers.take());
            speakers = Speakers::open(&devices).ok();
            volume = speakers.as_ref().and_then(|s| s.read().ok());
        } else if woken.0 == WAIT_OBJECT_0.0 + 2 {
            let now = speakers.as_ref().and_then(|s| s.read().ok());
            if let (Some(old), Some(new)) = (volume, now)
                && (old.percent(), old.muted) != (new.percent(), new.muted)
            {
                publish(Level::Volume(old, new));
            }
            volume = now;
        } else {
            break;
        }
    }
    let listener = DEVICES.raw();
    // SAFETY: The same listener was registered above.
    unsafe {
        devices.UnregisterEndpointNotificationCallback(IMMNotificationClient::from_raw_borrowed(
            &listener,
        ))
    }
}

/// Caps Lock, as far as it is known.
#[derive(Default)]
struct Keys {
    /// When Windows saw the last input.
    input: u32,
    caps: Option<bool>,
}

impl Keys {
    /// The new state after a change.
    fn changed(&mut self) -> Option<bool> {
        let mut last = LASTINPUTINFO {
            cbSize: size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // SAFETY: The structure states its own size and outlives the call.
        let known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
        if known && last.dwTime == self.input {
            return None;
        }
        self.input = last.dwTime;
        // Windows only keeps this state up to date for threads that receive keys. A new thread
        // starts with the state of the keyboard.
        // SAFETY: The call takes a plain key and returns a plain number.
        let look = || unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0;
        let on = thread::Builder::new().spawn(look).ok()?.join().ok()?;
        let before = self.caps.replace(on);
        before.is_some_and(|before| before != on).then_some(on)
    }
}
