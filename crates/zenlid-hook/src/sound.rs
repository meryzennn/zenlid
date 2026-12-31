//! Alert sounds at a chosen volume, shared by the notch and its Settings.

use std::{
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::{
            Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC},
            Multimedia::mciSendStringW,
        },
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
    },
    core::{HSTRING, PCWSTR, w},
};
use zenlid_core::{
    chime::{self, Tone},
    config::General,
};

/// A whole song would outlast the alert it belongs to.
const LONGEST: Duration = Duration::from_secs(10);

/// Percent. A file that is playing follows it at once.
static VOLUME: AtomicU32 = AtomicU32::new(100);
/// The newest sound. An older file stops when it sees another number.
static NEWEST: AtomicU32 = AtomicU32::new(0);

/// How many sounds are playing.
static PLAYING: AtomicU32 = AtomicU32::new(0);

pub fn playing() -> bool {
    PLAYING.load(Ordering::Relaxed) > 0
}

pub fn set_volume(percent: u32) {
    VOLUME.store(percent.min(100), Ordering::Relaxed);
}

/// A whole call to prayer, but not an album.
const LONGEST_PRAYER: Duration = Duration::from_secs(6 * 60);

/// Ends whatever plays from a file.
pub fn stop() {
    NEWEST.fetch_add(1, Ordering::Relaxed);
}

/// Plays the file for a prayer to its end, or Zenlid's own tone.
pub fn play_prayer(file: Option<&str>, volume: u32) {
    set_volume(volume);
    if volume > 0 {
        start(Tone::Prayer, file.map(str::to_owned), LONGEST_PRAYER);
    } else {
        stop();
    }
}

/// Plays on a thread of its own, in place of an older sound.
pub fn play(tone: Tone, general: &General) {
    set_volume(general.sound_volume);
    if general.sound_volume == 0 {
        return stop();
    }
    let file = match (tone, general.alert_sound.as_str()) {
        (Tone::Timer | Tone::Prayer, _) => None,
        (_, "file") => general.sound_file.clone(),
        (_, "windows") => match windows_file() {
            Some(file) => Some(file),
            // The person turned this sound off in Windows.
            None => return stop(),
        },
        _ => None,
    };
    start(tone, file, LONGEST);
}

fn start(tone: Tone, file: Option<String>, longest: Duration) {
    let ticket = NEWEST.fetch_add(1, Ordering::Relaxed) + 1;
    PLAYING.fetch_add(1, Ordering::Relaxed);
    let started = thread::Builder::new().name("sound".into()).spawn(move || {
        if !file.is_some_and(|file| play_file(&file, ticket, longest)) {
            play_tone(tone);
        }
        PLAYING.fetch_sub(1, Ordering::Relaxed);
    });
    // Without a thread there is no sound, and the alert itself still shows.
    if started.is_err() {
        PLAYING.fetch_sub(1, Ordering::Relaxed);
    }
}

fn play_tone(tone: Tone) {
    let wav = chime::wav(tone, VOLUME.load(Ordering::Relaxed) as f32 / 100.0);
    // SAFETY: The complete WAV file stays alive because SND_SYNC returns after playback.
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(wav.as_ptr().cast()),
            None,
            SND_MEMORY | SND_SYNC | SND_NODEFAULT,
        );
    }
}

fn windows_file() -> Option<String> {
    let mut path = [0u16; 520];
    let mut bytes = size_of_val(&path) as u32;
    // SAFETY: The size matches the buffer. Windows expands variables and terminates the text.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"AppEvents\Schemes\Apps\.Default\SystemNotification\.Current"),
            None,
            RRF_RT_REG_SZ,
            None,
            Some(path.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    }
    .ok()
    .ok()?;
    let len = path.iter().position(|unit| *unit == 0)?;
    (len > 0).then(|| String::from_utf16_lossy(&path[..len]))
}

/// Returns whether Windows could open the file.
fn play_file(path: &str, ticket: u32, longest: Duration) -> bool {
    let name = format!("zenlid{ticket}");
    // A quote cannot be part of a file name, and would end the argument early.
    if path.contains('"')
        || command(&format!("open \"{path}\" type mpegvideo alias {name}")).is_none()
    {
        return false;
    }
    command(&format!("set {name} time format milliseconds"));
    let length = command(&format!("status {name} length"))
        .and_then(|text| text.parse().ok())
        .map_or(longest, Duration::from_millis)
        .min(longest);
    let mut level = VOLUME.load(Ordering::Relaxed);
    let set = |level| command(&format!("setaudio {name} volume to {}", level * 10));
    set(level);
    let played = command(&format!("play {name}")).is_some();
    let started = Instant::now();
    // Only this thread may command the player, so it also looks after the volume.
    while played && started.elapsed() < length && NEWEST.load(Ordering::Relaxed) == ticket {
        thread::sleep(Duration::from_millis(30));
        let now = VOLUME.load(Ordering::Relaxed);
        if now != level {
            level = now;
            set(level);
        }
    }
    command(&format!("close {name}"));
    played
}

fn command(text: &str) -> Option<String> {
    let mut answer = [0u16; 64];
    // SAFETY: The command is terminated text and the answer buffer carries its own length.
    let status = unsafe { mciSendStringW(&HSTRING::from(text), Some(&mut answer), None) };
    let len = answer.iter().position(|unit| *unit == 0)?;
    (status == 0).then(|| String::from_utf16_lossy(&answer[..len]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_or_unreadable_file_falls_back() {
        assert!(!play_file(r"C:\zenlid\missing.mp3", 0, LONGEST));
        assert!(!play_file("C:\\a\" alias other", 0, LONGEST));
    }
}
