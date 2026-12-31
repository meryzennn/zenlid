//! The volume slider inside a player's own window, reached through Windows accessibility.
//!
//! Windows only offers a second volume on top of it, so moving that one leaves the player's
//! slider behind. Browsers are left out: this would switch on accessibility for every page.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationRangeValuePattern, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_RangeValuePatternId, UIA_SliderControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowPlacement, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible, LWA_ALPHA, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE,
    SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPlacement, ShowWindowAsync,
    WINDOWPLACEMENT, WPF_ASYNCWINDOWPLACEMENT, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};
use windows::core::{BOOL, Result};

/// A player that hangs must not hold up the media worker.
const PATIENCE_MS: u32 = 300;

pub(super) struct Slider {
    window: HWND,
    pattern: IUIAutomationRangeValuePattern,
    low: f64,
    high: f64,
    /// From 0 to 1, as last read.
    pub level: f32,
}

impl Slider {
    /// Looks through these windows of a player.
    pub fn find(windows: &[HWND]) -> Option<Self> {
        let inside = |window: &HWND| Self::inside(*window).ok().flatten();
        windows.iter().find_map(inside)
    }

    fn inside(window: HWND) -> Result<Option<Self>> {
        // SAFETY: The worker has initialized the MTA, and every interface stays on its thread.
        unsafe {
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            // Otherwise every new level would also take the keyboard to the player.
            automation.SetAutoSetFocus(false)?;
            automation.SetConnectionTimeout(PATIENCE_MS)?;
            automation.SetTransactionTimeout(PATIENCE_MS)?;
            let slider = automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_SliderControlTypeId.0),
            )?;
            let found = automation
                .ElementFromHandle(window)?
                .FindAll(TreeScope_Descendants, &slider)?;
            for index in 0..found.Length()? {
                let element = found.GetElement(index)?;
                if !is_volume(&element.CurrentName()?.to_string()) {
                    continue;
                }
                let Ok(pattern) = element
                    .GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId)
                else {
                    continue;
                };
                let (low, high) = (pattern.CurrentMinimum()?, pattern.CurrentMaximum()?);
                if pattern.CurrentIsReadOnly()?.as_bool() || high <= low {
                    continue;
                }
                let mut slider = Self {
                    window,
                    pattern,
                    low,
                    high,
                    level: 0.0,
                };
                if slider.read() {
                    return Ok(Some(slider));
                }
            }
            Ok(None)
        }
    }

    /// Whether the player draws its window. A hidden one accepts a value and never applies it.
    pub fn reachable(&self) -> bool {
        shows(self.window)
    }

    /// Like `reach_minimized`, for the window that this one is in.
    pub fn set_minimized(&self, level: f32) -> Option<Self> {
        reach_minimized(self.window, Some(level))
    }

    /// Returns whether the slider still exists.
    pub fn read(&mut self) -> bool {
        // The last level stays true while the window is hidden, but its content may be gone.
        // SAFETY: A slider whose window is gone reports an error.
        unsafe {
            if !self.reachable() {
                return IsWindow(Some(self.window)).as_bool();
            }
            let value = self.pattern.CurrentValue();
            if let Ok(value) = value {
                self.level = ((value - self.low) / (self.high - self.low)).clamp(0.0, 1.0) as f32;
            }
            value.is_ok()
        }
    }

    /// Returns whether the player accepted the level. Only `read` tells whether it follows.
    pub fn ask(&self, level: f32) -> bool {
        let level = f64::from(level.clamp(0.0, 1.0));
        // SAFETY: The value lies within the range that the slider reported.
        unsafe {
            self.pattern
                .SetValue(self.low + (self.high - self.low) * level)
        }
        .is_ok()
    }
}

/// The visible windows of the programs that `wanted` accepts, minimized ones included.
pub(super) fn windows(wanted: impl Fn(&Path, &str) -> bool) -> Vec<HWND> {
    let mut windows = Vec::<HWND>::new();
    // SAFETY: Enumeration is synchronous, and the callback only gets this live vector.
    unsafe {
        let list = LPARAM((&raw mut windows) as isize);
        let _ = EnumWindows(Some(collect), list);
    }
    let mut known = Vec::<(u32, bool)>::new();
    windows.retain(|window| {
        let mut pid = 0;
        // SAFETY: The window is only queried, and one that is gone reports no process.
        unsafe { GetWindowThreadProcessId(*window, Some(&mut pid)) };
        if let Some((_, wanted)) = known.iter().find(|(known, _)| *known == pid) {
            return *wanted;
        }
        let wanted = super::audio::process(pid).is_some_and(|(path, id)| wanted(&path, &id));
        known.push((pid, wanted));
        wanted
    });
    windows
}

/// Finds the slider of a minimized player, and sets it to `level` if there is one. Many players
/// only listen while they draw, so the window opens for a moment, invisible and without the
/// keyboard, and is minimized again.
pub(super) fn reach_minimized(window: HWND, level: Option<f32>) -> Option<Slider> {
    let _open = Opened::new(window)?;
    let wait = || thread::sleep(Duration::from_millis(15));
    let end = Instant::now() + Duration::from_millis(700);
    while Instant::now() < end {
        wait();
        if !shows(window) {
            continue;
        }
        // The slider can be a new one after the window was minimized.
        let Some(mut found) = Slider::inside(window).ok().flatten() else {
            continue;
        };
        let Some(level) = level else {
            return Some(found);
        };
        let before = found.level;
        if !found.ask(level) {
            return None;
        }
        for _ in 0..20 {
            wait();
            let moved = found.read() && (found.level - before).abs() > 0.005;
            if moved || (found.level - level).abs() < 0.03 {
                return Some(found);
            }
        }
        return None;
    }
    None
}

/// Whether a window is drawn, as far as Windows knows.
fn shows(window: HWND) -> bool {
    // SAFETY: Both only query a window, and one that is gone is not visible.
    unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() }
}

/// A minimized window that is open, but cannot be seen or clicked. Dropping it undoes all of it.
struct Opened {
    window: HWND,
    placement: WINDOWPLACEMENT,
    style: isize,
}

impl Opened {
    fn new(window: HWND) -> Option<Self> {
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: Only a window of a player is changed, and `drop` restores what it had.
        unsafe {
            if !IsIconic(window).as_bool() || !IsWindowVisible(window).as_bool() {
                return None;
            }
            GetWindowPlacement(window, &mut placement).ok()?;
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
            let layered = WS_EX_LAYERED.0 as isize;
            // A window with a transparency of its own is left alone.
            if style == 0 || style & layered != 0 {
                return None;
            }
            let hidden = layered | (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE).0 as isize;
            let opened = Self {
                window,
                placement,
                style,
            };
            opened.animate(false);
            SetWindowLongPtrW(window, GWL_EXSTYLE, style | hidden);
            SetLayeredWindowAttributes(window, COLORREF(0), 0, LWA_ALPHA).ok()?;
            let _ = ShowWindowAsync(window, SW_SHOWNOACTIVATE);
            Some(opened)
        }
    }

    fn animate(&self, on: bool) {
        let off = BOOL::from(!on);
        // SAFETY: The value is live for the call. A refusal only keeps the animation.
        unsafe {
            let _ = DwmSetWindowAttribute(
                self.window,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                (&raw const off).cast(),
                size_of::<BOOL>() as u32,
            );
        }
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        self.placement.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
        self.placement.flags |= WPF_ASYNCWINDOWPLACEMENT;
        // SAFETY: These are the values that the window had before.
        unsafe {
            let _ = SetWindowPlacement(self.window, &self.placement);
            // It stays invisible until it is minimized again.
            for _ in 0..40 {
                if IsIconic(self.window).as_bool() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            let _ = SetLayeredWindowAttributes(self.window, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(self.window, GWL_EXSTYLE, self.style);
        }
        self.animate(true);
    }
}

fn is_volume(name: &str) -> bool {
    let name = name.to_lowercase();
    ["volume", "lautstärke", "громкость", "音量", "볼륨"]
        .iter()
        .any(|word| name.contains(word))
}

unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `find` passes its own vector and waits for the enumeration.
    unsafe {
        if IsWindowVisible(window).as_bool() {
            (*(list.0 as *mut Vec<HWND>)).push(window);
        }
    }
    BOOL(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_volume_slider_is_recognized() {
        for name in [
            "Volume",
            "Change volume",
            "Ubah volume",
            "Lautstärke ändern",
        ] {
            assert!(is_volume(name), "{name}");
        }
        for name in ["", "Seek", "Library width", "Change progress"] {
            assert!(!is_volume(name), "{name}");
        }
    }
}
