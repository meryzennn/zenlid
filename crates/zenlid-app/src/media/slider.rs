//! The volume slider inside a player's own window, reached through Windows accessibility.
//!
//! Windows only offers a second volume on top of it, so moving that one leaves the player's
//! slider behind. Browsers are left out: this would switch on accessibility for every page.

use std::path::Path;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationRangeValuePattern, TreeScope_Descendants,
    UIA_ControlTypePropertyId, UIA_RangeValuePatternId, UIA_SliderControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{BOOL, Result};

/// A player that hangs must not hold up the media worker.
const PATIENCE_MS: u32 = 300;

pub(super) struct Slider {
    pattern: IUIAutomationRangeValuePattern,
    low: f64,
    high: f64,
    /// From 0 to 1, as last read or set.
    pub level: f32,
}

impl Slider {
    /// Looks through the windows of the programs that `wanted` accepts.
    pub fn find(wanted: impl Fn(&Path, &str) -> bool) -> Option<Self> {
        let mut windows = Vec::<HWND>::new();
        // SAFETY: Enumeration is synchronous, and the callback only gets this live vector.
        unsafe {
            let list = LPARAM((&raw mut windows) as isize);
            EnumWindows(Some(collect), list).ok()?;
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
            .into_iter()
            .find_map(|window| Self::inside(window).ok().flatten())
    }

    fn inside(window: HWND) -> Result<Option<Self>> {
        // SAFETY: The worker has initialized the MTA, and every interface stays on its thread.
        unsafe {
            let automation: IUIAutomation2 =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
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

    /// Returns whether the slider still exists.
    pub fn read(&mut self) -> bool {
        // SAFETY: A slider whose window is gone reports an error.
        let value = unsafe { self.pattern.CurrentValue() };
        if let Ok(value) = value {
            self.level = ((value - self.low) / (self.high - self.low)).clamp(0.0, 1.0) as f32;
        }
        value.is_ok()
    }

    pub fn set(&mut self, level: f32) -> bool {
        let level = level.clamp(0.0, 1.0);
        let value = self.low + (self.high - self.low) * f64::from(level);
        // SAFETY: The value lies within the range that the slider reported.
        let moved = unsafe { self.pattern.SetValue(value) }.is_ok();
        if moved {
            self.level = level;
        }
        moved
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
