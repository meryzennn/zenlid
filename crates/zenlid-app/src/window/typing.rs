//! The keyboard for the line on the To-do page and the time on the Timer page. The notch only has it after a click there, and
//! gives it back to the program that had it before.

use super::*;
use crate::{
    clipboard::Open,
    dashboard::{TimerControl, TodoAction},
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, SetFocus, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_END, VK_ESCAPE, VK_HOME,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_V,
};
use zenlid_core::{clips::MAX_TEXT, timer::Typed};

impl Notch {
    pub(super) fn typing(&self) -> bool {
        self.dashboard
            .as_ref()
            .is_some_and(|cell| cell.borrow().typing.is_some())
    }

    /// The page that has the keyboard. Another one takes it away.
    pub(super) fn typed_page(&self) -> Page {
        let cell = self.dashboard.as_ref();
        if cell.is_some_and(|cell| cell.borrow().entry.is_some()) {
            Page::Timer
        } else {
            Page::Tasks
        }
    }

    pub(super) fn start_typing(&self, hwnd: HWND) {
        let Some(cell) = &self.dashboard else { return };
        // SAFETY: The person has just clicked this window, so Windows lets it come forward.
        unsafe {
            let before = GetForegroundWindow();
            if before != hwnd {
                self.typed_from.set(before);
            }
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            if GetForegroundWindow() != hwnd {
                return;
            }
        }
        cell.borrow_mut().typing = Some(Instant::now());
    }

    /// Ends the typing. The text stays for later.
    pub(super) fn stop_typing(&self, hwnd: HWND) {
        let Some(cell) = &self.dashboard else { return };
        {
            let mut d = cell.borrow_mut();
            if d.typing.take().is_none() {
                return;
            }
            d.end_entry(true);
        }
        let before = self.typed_from.replace(HWND::default());
        // SAFETY: Windows checks both handles. Another program that already came forward keeps
        // the keyboard.
        unsafe {
            if GetForegroundWindow() == hwnd && !before.is_invalid() {
                let _ = SetForegroundWindow(before);
            }
        }
        self.refresh_hover(hwnd, pointer_inside(hwnd));
    }

    /// Takes one UTF-16 unit. Characters outside the basic plane come in two halves.
    // shortcut: Windows places the candidates of an input method for Chinese or Japanese in a
    // corner. Report the caret with `ImmSetCompositionWindow` when somebody needs that.
    pub(super) fn type_unit(&self, hwnd: HWND, unit: u16) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        let half = self.typed_half.replace(0);
        let text = match unit {
            0xd800..0xdc00 => {
                self.typed_half.set(unit);
                return Ok(());
            }
            0xdc00..0xe000 => String::from_utf16_lossy(&[half, unit]),
            // Control characters are handled as keys.
            0..0x20 | 0x7f => return Ok(()),
            unit => String::from_utf16_lossy(&[unit]),
        };
        {
            let mut d = cell.borrow_mut();
            if let Some(typed) = &mut d.entry {
                text.chars().for_each(|c| typed.push(c));
            } else {
                d.draft.insert(&text);
            }
            d.typing = Some(Instant::now());
        }
        self.update_live(hwnd, false)
    }

    pub(super) fn type_key(&self, hwnd: HWND, key: VIRTUAL_KEY) -> Result<()> {
        let Some(cell) = &self.dashboard else {
            return Ok(());
        };
        // SAFETY: Reads the key state that belongs to the current message.
        let control = unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0;
        if key == VK_ESCAPE {
            cell.borrow_mut().end_entry(false);
            self.stop_typing(hwnd);
            return self.update_live(hwnd, false);
        }
        if cell.borrow().entry.is_some() {
            match key {
                VK_RETURN => {
                    let typed = cell.borrow().entry.as_ref().map(Typed::seconds);
                    self.stop_typing(hwnd);
                    // Without a new time, nobody asked for the old one to start.
                    if typed.is_some_and(|seconds| seconds > 0) {
                        cell.borrow_mut().timer_control(TimerControl::Toggle);
                    }
                }
                VK_BACK => {
                    if let Some(typed) = &mut cell.borrow_mut().entry {
                        typed.backspace();
                    }
                }
                _ => return Ok(()),
            }
            return self.update_live(hwnd, false);
        }
        let pasted = if key == VK_V && control {
            Open::new(hwnd)
                .and_then(|c| c.text(MAX_TEXT))
                .unwrap_or_default()
        } else {
            String::new()
        };
        {
            let mut d = cell.borrow_mut();
            let now = Instant::now();
            match key {
                VK_RETURN => d.todo_control(TodoAction::Add, now),
                VK_BACK if control => d.draft.backspace_word(),
                VK_BACK => d.draft.backspace(),
                VK_DELETE => d.draft.delete(),
                VK_LEFT => d.draft.go(-1),
                VK_RIGHT => d.draft.go(1),
                VK_HOME => d.draft.go(isize::MIN),
                VK_END => d.draft.go(isize::MAX),
                VK_V if control => d.draft.insert(&pasted),
                _ => return Ok(()),
            }
            d.typing = Some(now);
        }
        self.update_live(hwnd, false)
    }
}
