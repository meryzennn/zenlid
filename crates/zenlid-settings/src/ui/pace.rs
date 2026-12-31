//! Frames in step with the display, for the few things that the window paints itself.

use std::{
    sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst},
    thread,
    time::Duration,
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Graphics::Dwm::DwmFlush,
    UI::WindowsAndMessaging::PostMessageW,
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static WAITING: AtomicBool = AtomicBool::new(false);
static TURN: AtomicU32 = AtomicU32::new(0);

/// Sends `message` once per frame of the display until `stop`.
pub fn start(hwnd: HWND, message: u32) {
    if ACTIVE.swap(true, SeqCst) {
        return;
    }
    let turn = TURN.fetch_add(1, SeqCst) + 1;
    let window = hwnd.0 as usize;
    let spawned = thread::Builder::new()
        .name("settings-frames".into())
        .spawn(move || {
            while ACTIVE.load(SeqCst) && TURN.load(SeqCst) == turn {
                // SAFETY: Waits for the compositor. No pointers cross the message.
                unsafe {
                    if DwmFlush().is_err() {
                        thread::sleep(Duration::from_millis(8));
                    }
                    // A slow frame must not leave a queue of late ones behind it.
                    if !WAITING.swap(true, SeqCst) {
                        let window = Some(HWND(window as _));
                        let _ = PostMessageW(window, message, WPARAM(0), LPARAM(0));
                    }
                }
            }
        });
    if spawned.is_err() {
        ACTIVE.store(false, SeqCst);
    }
}

/// The window handles a frame now, and the next one may follow.
pub fn taken() {
    WAITING.store(false, SeqCst);
}

pub fn stop() {
    ACTIVE.store(false, SeqCst);
}
