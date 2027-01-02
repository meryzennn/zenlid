use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, S_FALSE, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, AudioSessionStateExpired, DEVICE_STATE_ACTIVE, IAudioSessionControl2,
    IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, eRender,
};
use windows::Win32::Storage::Packaging::Appx::{
    APPLICATION_USER_MODEL_ID_MAX_LENGTH, GetApplicationUserModelId,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR, Result};

pub(crate) struct Stream {
    pub key: u64,
    pub id: String,
    pub path: PathBuf,
    pub app_id: String,
    pub active: bool,
    pub peak: f32,
    meter: Option<IAudioMeterInformation>,
    volume: Option<ISimpleAudioVolume>,
}

impl Stream {
    pub fn name(&self) -> &str {
        file_name(&self.path)
    }

    /// Audio alone identifies a source only for known browsers and media players.
    pub fn media_fallback(&self) -> bool {
        let name = self.name();
        is_browser(name)
            || [
                "Spotify",
                "AppleMusic",
                "iTunes",
                "Rustify",
                "vlc",
                "mpv",
                "foobar2000",
                "MusicBee",
                "wmplayer",
                "Music.UI",
            ]
            .iter()
            .any(|app| name.eq_ignore_ascii_case(app))
    }

    pub fn matches(&self, source: &str) -> bool {
        belongs(&self.path, &self.app_id, source)
    }

    pub fn sample(&mut self) {
        self.peak = self
            .meter
            .as_ref()
            .and_then(|meter| {
                // SAFETY: The meter is queried from this session and stays on its MTA thread.
                unsafe { meter.GetPeakValue().ok() }
            })
            .filter(|p| p.is_finite())
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
    }

    pub fn levels(&self) -> Option<(f32, bool)> {
        let volume = self.volume.as_ref()?;
        // SAFETY: Only ISimpleAudioVolume from this audio session, never an endpoint.
        unsafe {
            Some((
                volume.GetMasterVolume().ok()?,
                volume.GetMute().ok()?.as_bool(),
            ))
        }
    }

    /// An app that has quit ignores this.
    pub fn set_levels(&self, level: Option<f32>, muted: bool) {
        let Some(volume) = &self.volume else { return };
        // SAFETY: Only this app's own session changes. Null means no event context.
        unsafe {
            if let Some(level) = level {
                let _ = volume.SetMasterVolume(level.clamp(0.0, 1.0), ptr::null());
            }
            let _ = volume.SetMute(muted, ptr::null());
        }
    }
}

fn file_name(path: &Path) -> &str {
    path.file_stem().and_then(|s| s.to_str()).unwrap_or("")
}

/// Whether a program is the source that Windows media controls name.
pub(super) fn belongs(path: &Path, app_id: &str, source: &str) -> bool {
    !source.is_empty()
        && (source.eq_ignore_ascii_case(app_id)
            || path
                .to_str()
                .is_some_and(|p| p.eq_ignore_ascii_case(source))
            || same_executable(file_name(path), source))
}

pub(super) fn is_browser(name: &str) -> bool {
    [
        "chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "chromium", "arc", "zen",
    ]
    .iter()
    .any(|app| name.eq_ignore_ascii_case(app))
}

fn stem(value: &str) -> &str {
    match value.rsplit_once('.') {
        Some((name, ext)) if ext.eq_ignore_ascii_case("exe") => name,
        _ => value,
    }
}

/// The name to show for an app that may only be known by its file.
pub(crate) fn label(app: &str) -> String {
    let mut name = stem(app.rsplit(['\\', '/']).next().unwrap_or(app)).to_owned();
    if let Some(first) = name.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    name
}

pub(super) fn same_executable(name: &str, source: &str) -> bool {
    !name.is_empty() && stem(name).eq_ignore_ascii_case(stem(source))
}

pub(super) fn process(pid: u32) -> Option<(PathBuf, String)> {
    let mut path = [0u16; 32_768];
    let mut path_len = path.len() as u32;
    let mut app = [0u16; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize + 1];
    let mut app_len = app.len() as u32;
    // SAFETY: Both capacities are in UTF-16 units. The handle stays live for both queries
    // and is closed before checking the results, including on query failure.
    let (image, packaged) = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let image = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut path_len,
        );
        let packaged =
            GetApplicationUserModelId(handle, &mut app_len, Some(PWSTR(app.as_mut_ptr())));
        let _ = CloseHandle(handle);
        (image, packaged)
    };
    image.ok()?;
    let path = PathBuf::from(OsString::from_wide(&path[..path_len as usize]));
    let id = if packaged == ERROR_SUCCESS {
        String::from_utf16_lossy(&app[..app_len.saturating_sub(1) as usize])
    } else {
        String::new()
    };
    Some((path, id))
}

fn identify(control: &IAudioSessionControl2) -> Result<Option<Stream>> {
    let mut pid = 0;
    // SAFETY: The vtable belongs to this live interface; pid is writable. The generated
    // GetProcessId wrapper loses AUDCLNT_S_NO_SINGLE_PROCESS, which must forbid writes.
    let (state, single, id) = unsafe {
        let state = control.GetState()?;
        if state == AudioSessionStateExpired || control.IsSystemSoundsSession() != S_FALSE {
            return Ok(None);
        }
        let status = (control.vtable().GetProcessId)(control.as_raw(), &mut pid);
        status.ok()?;
        let raw = control.GetSessionInstanceIdentifier()?;
        let id = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        (state, status == S_OK, id?)
    };
    let Some((path, app_id)) = process(pid) else {
        return Ok(None);
    };
    let active = state == AudioSessionStateActive;
    Ok(Some(Stream {
        key: 0,
        id,
        path,
        app_id,
        active,
        peak: 0.0,
        meter: active.then(|| control.cast().ok()).flatten(),
        volume: single.then(|| control.cast().ok()).flatten(),
    }))
}

pub(crate) fn enumerate(
    ignored: &[String],
    is_media: impl Fn(&Stream) -> bool,
) -> Result<Vec<Stream>> {
    let mut streams = Vec::new();
    // SAFETY: The worker has initialized the MTA. Every index is bounded by its own
    // collection; no Core Audio object is transferred to callbacks or the UI.
    unsafe {
        let devices: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
        let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..outputs.GetCount()? {
            let manager: IAudioSessionManager2 =
                outputs.Item(i)?.Activate(CLSCTX_INPROC_SERVER, None)?;
            let sessions = manager.GetSessionEnumerator()?;
            for j in 0..sessions.GetCount()? {
                let control = sessions.GetSession(j)?.cast()?;
                if let Some(mut stream) = identify(&control)?
                    && is_media(&stream)
                    && !ignored.iter().any(|app| stream.matches(app))
                {
                    stream.sample();
                    streams.push(stream);
                }
            }
        }
    }
    Ok(streams)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_fallback_skips_utilities_and_preserves_player_selection() {
        let stream = |key, name: &str, peak| Stream {
            key,
            id: key.to_string(),
            path: name.into(),
            app_id: String::new(),
            active: true,
            peak,
            meter: None,
            volume: None,
        };
        let mut sources = super::super::Sources::default();
        sources.streams.extend([
            stream(1, "Spotify.exe", 0.2),
            stream(2, "brave.exe", 0.8),
            stream(3, "voicemeeter8x64.exe", 1.0),
            stream(4, "PowerShell.exe", 1.0),
            stream(5, "Game.exe", 1.0),
        ]);
        assert_eq!(sources.count(), 2);
        assert_eq!(sources.choose(0), Some(2));
        sources.cycle(2);
        assert_eq!(sources.choose(2), Some(1));
        sources.streams.remove(0);
        assert_eq!(sources.choose(1), Some(2));
        assert_eq!(sources.volume_targets(2).count(), 1);
        sources.streams.push(stream(6, "BRAVE.exe", 0.1));
        assert_eq!(sources.volume_targets(2).count(), 2);
        assert_eq!(sources.volume_targets(9).count(), 0);
        sources.streams.retain(|s| s.key != 2 && s.key != 6);
        assert_eq!(sources.count(), 0);
        assert_eq!(sources.choose(2), None);
    }

    #[test]
    fn audio_fallback_recognizes_player_executable_names() {
        let mut stream = Stream {
            key: 0,
            id: String::new(),
            path: PathBuf::new(),
            app_id: String::new(),
            active: true,
            peak: 0.0,
            meter: None,
            volume: None,
        };
        for path in [
            r"C:\Apps\APPLEMusic.exe",
            r"C:\Apps\Rustify.exe",
            r"C:\Apps\vlc.exe",
        ] {
            stream.path = path.into();
            assert!(stream.media_fallback(), "{path}");
        }
        stream.path = "SpotifyHelper.exe".into();
        assert!(!stream.media_fallback());
    }

    #[test]
    fn only_exact_process_identities_match() {
        let stream = Stream {
            key: 1,
            id: "s1".into(),
            path: r"C:\Player\Player.exe".into(),
            app_id: "Store_1!Player".into(),
            active: true,
            peak: 0.7,
            meter: None,
            volume: None,
        };
        for id in [
            "player",
            "Player.EXE",
            "Store_1!Player",
            r"C:\Player\Player.exe",
        ] {
            assert!(stream.matches(id), "{id}");
        }
        for id in [
            "",
            "play",
            "NotPlayer",
            "Store_2!Player",
            r"D:\Other\Player.exe",
        ] {
            assert!(!stream.matches(id), "{id}");
        }
    }

    #[test]
    fn labels_never_show_a_file_name() {
        assert_eq!(label("Rustify.exe"), "Rustify");
        assert_eq!(label(r"C:\Apps\spotify.EXE"), "Spotify");
        assert_eq!(label("Media Player"), "Media Player");
        assert_eq!(label("é.exe"), "é");
        assert_eq!(label(""), "");
    }
}
