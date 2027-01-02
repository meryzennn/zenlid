//! The volume of the PC and of each app, like the volume mixer of Windows.
//!
//! It only works while the Sound page is open.

use crate::media::{
    self, Artwork,
    audio::{self, Stream},
};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    ptr,
    sync::{
        Arc,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::S_OK,
        Media::Audio::{
            Endpoints::IAudioEndpointVolume, IAudioSessionControl2, IAudioSessionManager2,
            IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eMultimedia,
            eRender,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize, STGM_READ,
        },
    },
    core::{Interface, Result},
};

/// Other programs change volumes too, and apps come and go.
const EVERY: Duration = Duration::from_millis(400);
/// Edge of an icon in pixels, enough for 150%.
const ICON: u32 = 40;

/// The device that Windows plays to.
#[derive(Clone, PartialEq)]
pub struct Device {
    pub key: u64,
    pub name: String,
    pub level: f32,
    pub muted: bool,
}

/// One program, or the sounds of Windows itself.
#[derive(Clone, PartialEq)]
pub struct App {
    pub key: u64,
    pub name: String,
    pub level: f32,
    pub muted: bool,
    pub icon: Option<Arc<Artwork>>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Mix {
    pub device: Option<Device>,
    pub apps: Vec<App>,
}

/// How much of the mixer someone looks at. Finding every app costs about five times as much.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Device,
    Apps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    /// The volume of Windows on the device with this key.
    Device(u64),
    App(u64),
}

/// A new volume. What is left out stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub channel: Channel,
    pub level: Option<f32>,
    pub muted: Option<bool>,
}

pub(crate) fn key(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// Streams of one program are one row. A muted stream does not hide one that is heard.
fn grouped(streams: Vec<App>) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    for stream in streams {
        match apps.iter_mut().find(|app| app.key == stream.key) {
            Some(app) => {
                app.level = app.level.max(stream.level);
                app.muted &= stream.muted;
            }
            None => apps.push(stream),
        }
    }
    apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.key));
    apps
}

/// Reports until the returned handle is dropped, and takes new volumes.
pub fn watch(scope: Scope, report: impl Fn(Mix) + Send + 'static) -> Sender<Set> {
    let (handle, wishes) = mpsc::channel::<Set>();
    let _ = thread::Builder::new()
        .name("zenlid-mixer".into())
        .spawn(move || {
            // SAFETY: This thread is new. The call is balanced below, after every COM object.
            unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
            }
            let mut mixer = Mixer::default();
            let mut last = None;
            loop {
                let mix = mixer.read(scope);
                if last.as_ref() != Some(&mix) {
                    report(mix.clone());
                    last = Some(mix);
                }
                match wishes.recv_timeout(EVERY) {
                    Ok(set) => {
                        mixer.set(set);
                        // A drag sends more of them than anyone can hear.
                        wishes.try_iter().for_each(|set| mixer.set(set));
                        // The page already shows what it asked for, so it always hears back.
                        last = None;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            drop(mixer);
            // SAFETY: Balances the call above on this thread.
            unsafe { CoUninitialize() };
        });
    handle
}

#[derive(Default)]
struct Mixer {
    streams: Vec<(u64, Stream)>,
    system: Option<ISimpleAudioVolume>,
    icons: HashMap<PathBuf, Option<Arc<Artwork>>>,
}

/// The sounds of Windows have no program of their own.
const SYSTEM: &str = "System sounds";

fn device() -> Result<IMMDevice> {
    // SAFETY: COM is initialized on this thread.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia)
    }
}

fn identity(device: &IMMDevice) -> Result<u64> {
    // SAFETY: The identifier is terminated, and belongs to us until it is freed.
    unsafe {
        let id = device.GetId()?;
        let text = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        Ok(key(text?))
    }
}

fn describe(device: &IMMDevice) -> Result<Device> {
    // SAFETY: COM is initialized on this thread, and all calls return plain values.
    unsafe {
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let name = device
            .OpenPropertyStore(STGM_READ)
            .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName));
        Ok(Device {
            key: identity(device)?,
            name: name.map_or_else(|_| "Speakers".into(), |name| name.to_string()),
            level: volume.GetMasterVolumeLevelScalar()?.clamp(0.0, 1.0),
            muted: volume.GetMute()?.as_bool(),
        })
    }
}

fn system_sounds(device: &IMMDevice) -> Result<Option<ISimpleAudioVolume>> {
    // SAFETY: Every index lies within the collection, and no object leaves this thread.
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for index in 0..sessions.GetCount()? {
            let session: IAudioSessionControl2 = sessions.GetSession(index)?.cast()?;
            if session.IsSystemSoundsSession() == S_OK {
                return session.cast().map(Some);
            }
        }
        Ok(None)
    }
}

impl Mixer {
    fn read(&mut self, scope: Scope) -> Mix {
        let device = device().ok();
        if scope == Scope::Device {
            return Mix {
                device: device.and_then(|device| describe(&device).ok()),
                apps: Vec::new(),
            };
        }
        self.system = device
            .as_ref()
            .and_then(|device| system_sounds(device).ok().flatten());
        let streams = audio::enumerate(&[], |_| true).unwrap_or_default();
        self.streams = streams
            .into_iter()
            .map(|stream| (key(&stream.path), stream))
            .collect();
        // An icon is only read once for as long as its program has a row.
        self.icons
            .retain(|path, _| self.streams.iter().any(|(_, s)| s.path == *path));
        let mut apps = Vec::new();
        for (key, stream) in &self.streams {
            let Some((level, muted)) = stream.levels() else {
                continue;
            };
            let icon = self
                .icons
                .entry(stream.path.clone())
                .or_insert_with(|| media::executable(&stream.path, ICON).map(Arc::new));
            apps.push(App {
                key: *key,
                name: audio::label(stream.name()),
                level,
                muted,
                icon: icon.clone(),
            });
        }
        let mut apps = grouped(apps);
        // SAFETY: Both calls return plain values of a live session.
        let system = self.system.as_ref().and_then(|volume| unsafe {
            let muted = volume.GetMute().ok()?.as_bool();
            Some((volume.GetMasterVolume().ok()?, muted))
        });
        if let Some((level, muted)) = system {
            let app = App {
                key: key(SYSTEM),
                name: SYSTEM.into(),
                level,
                muted,
                icon: None,
            };
            apps.insert(0, app);
        }
        Mix {
            device: device.and_then(|device| describe(&device).ok()),
            apps,
        }
    }

    /// A device or an app that is gone ignores this.
    fn set(&self, set: Set) {
        let level = set
            .level
            .filter(|level| level.is_finite())
            .map(|level| level.clamp(0.0, 1.0));
        match set.channel {
            Channel::Device(wanted) => {
                let _ = set_device(wanted, level, set.muted);
            }
            Channel::App(wanted) if wanted == key(SYSTEM) => {
                let Some(volume) = &self.system else { return };
                // SAFETY: The session is live on this thread. Null means no event context.
                unsafe {
                    if let Some(level) = level {
                        let _ = volume.SetMasterVolume(level, ptr::null());
                    }
                    if let Some(muted) = set.muted {
                        let _ = volume.SetMute(muted, ptr::null());
                    }
                }
            }
            Channel::App(wanted) => {
                for (_, stream) in self.streams.iter().filter(|(key, _)| *key == wanted) {
                    if let Some((_, muted)) = stream.levels() {
                        stream.set_levels(level, set.muted.unwrap_or(muted));
                    }
                }
            }
        }
    }
}

/// Another device can have taken over since the person saw the slider. It keeps its volume.
fn set_device(wanted: u64, level: Option<f32>, muted: Option<bool>) -> Result<()> {
    let device = device()?;
    if identity(&device)? != wanted {
        return Ok(());
    }
    // SAFETY: COM is initialized on this thread. Null means no event context.
    unsafe {
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        if let Some(level) = level {
            volume.SetMasterVolumeLevelScalar(level, ptr::null())?;
        }
        if let Some(muted) = muted {
            volume.SetMute(muted, ptr::null())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_of_one_program_are_one_row_that_keeps_its_place() {
        let stream = |name: &str, level, muted| App {
            key: key(name.to_lowercase()),
            name: name.into(),
            level,
            muted,
            icon: None,
        };
        let names = |apps: &[App]| apps.iter().map(|app| app.name.clone()).collect::<Vec<_>>();
        let apps = grouped(vec![
            stream("Spotify", 0.4, false),
            stream("chrome", 0.2, true),
            stream("Chrome", 0.9, false),
        ]);
        assert_eq!(names(&apps), ["chrome", "Spotify"]);
        assert!(apps[0].level == 0.9 && !apps[0].muted);
        let louder = grouped(vec![
            stream("Spotify", 1.0, false),
            stream("chrome", 0.1, true),
        ]);
        assert_eq!(names(&louder), names(&apps));
        assert!(louder[0].muted);
    }
}
