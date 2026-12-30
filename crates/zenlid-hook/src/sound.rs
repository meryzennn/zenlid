//! Alert sounds at a chosen volume, shared by the notch and its Settings.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
};
use windows::{
    Win32::{
        Media::{
            Audio::{PlaySoundW, SND_ALIAS, SND_MEMORY, SND_NODEFAULT, SND_SYNC},
            Multimedia::mciSendStringW,
        },
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
    },
    core::{HSTRING, PCWSTR, w},
};
use zenlid_core::chime;

/// A whole song would outlast the alert it belongs to.
const LONGEST_MS: u32 = 10_000;

pub enum Sound {
    /// The chosen file, or the Windows notification sound.
    Alert(Option<String>),
    Timer,
}

/// Plays on a thread of its own. A sound that is still playing is not started again.
pub fn play(sound: Sound, volume: u32) {
    static ALERT: AtomicBool = AtomicBool::new(false);
    static TIMER: AtomicBool = AtomicBool::new(false);
    let playing = match sound {
        Sound::Alert(_) => &ALERT,
        Sound::Timer => &TIMER,
    };
    if volume == 0 || playing.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = thread::Builder::new().name("sound".into()).spawn(move || {
        match sound {
            Sound::Timer => timer(volume),
            Sound::Alert(file) => {
                if !file.is_some_and(|file| play_file(&file, volume)) {
                    windows_alert(volume);
                }
            }
        }
        playing.store(false, Ordering::Release);
    });
    if started.is_err() {
        playing.store(false, Ordering::Release);
    }
}

fn timer(volume: u32) {
    let wav = chime::timer(volume as f32 / 100.0);
    // SAFETY: The complete WAV file stays alive because SND_SYNC returns after playback.
    unsafe {
        let _ = PlaySoundW(
            PCWSTR(wav.as_ptr().cast()),
            None,
            SND_MEMORY | SND_SYNC | SND_NODEFAULT,
        );
    }
}

fn windows_alert(volume: u32) {
    // The alias has no volume, so a quieter alert plays the file behind it.
    if volume < 100 {
        if let Some(file) = windows_file() {
            play_file(&file, volume);
        }
        return;
    }
    // SAFETY: The alias is a static string and no audio buffer is involved.
    unsafe {
        let _ = PlaySoundW(
            w!("SystemNotification"),
            None,
            SND_ALIAS | SND_SYNC | SND_NODEFAULT,
        );
    }
}

/// Nothing means that the person turned this sound off in Windows.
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
fn play_file(path: &str, volume: u32) -> bool {
    // A quote cannot be part of a file name, and would end the argument early.
    if path.contains('"')
        || command(&format!("open \"{path}\" type mpegvideo alias zenlid")).is_none()
    {
        return false;
    }
    command(&format!("setaudio zenlid volume to {}", volume * 10));
    command("set zenlid time format milliseconds");
    let length = command("status zenlid length").and_then(|text| text.parse::<u32>().ok());
    let end = length.unwrap_or(LONGEST_MS).min(LONGEST_MS);
    let played = command(&format!("play zenlid to {end} wait")).is_some();
    command("close zenlid");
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
        assert!(!play_file(r"C:\zenlid\missing.mp3", 0));
        assert!(!play_file("C:\\a\" alias other", 0));
    }
}
