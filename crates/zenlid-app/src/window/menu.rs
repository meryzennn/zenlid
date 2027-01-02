//! The menu of a right click on the notch or on the icon near the Windows clock.
//!
//! It is a window of its own, so that it can lie outside of the notch and wear its theme. With
//! high contrast or a screen reader, the plain menu of Windows takes its place, since that one
//! tells such programs what it contains.

use super::*;
use crate::render::menu::{Entry, Frame, row_at, row_top};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN, VK_END,
    VK_ESCAPE, VK_HOME, VK_LBUTTON, VK_RBUTTON, VK_RETURN, VK_SPACE, VK_TAB, VK_UP,
};
use windows::core::HSTRING;
use zenlid_core::icons::Icon;

const CLASS: PCWSTR = w!("Zenlid.Menu");
const UNFOLD: f32 = 0.24;
const FOLD: f32 = 0.13;
/// How long a chosen row lights up before the menu closes.
const FLASH: f32 = 0.14;
/// Nothing in the menu moves for longer than this after it opened or got a new row.
const SETTLE: f32 = 0.9;
/// The mascot waves for a while.
const WAVE: f32 = 4.0;

/// What the window procedure tells the loop of the menu.
struct Input {
    dpi: u32,
    count: usize,
    enabled: Vec<bool>,
    letters: Vec<char>,
    hot: Cell<Option<usize>>,
    chosen: Cell<Option<usize>>,
    closed: Cell<bool>,
}

impl Input {
    fn over(&self, l: LPARAM) -> Option<usize> {
        let y = (l.0 >> 16) as i16;
        let row = row_at(f32::from(y) * 96.0 / self.dpi as f32, self.count);
        row.filter(|row| self.enabled[*row])
    }

    /// Goes to the next row that can be chosen, around the end.
    fn step(&self, by: isize) {
        let count = self.count as isize;
        let start = match self.hot.get() {
            Some(row) => row as isize,
            None if by > 0 => -1,
            None => count,
        };
        let rows = (1..=count).map(|n| (start + by * n).rem_euclid(count) as usize);
        if let Some(row) = rows.into_iter().find(|row| self.enabled[*row]) {
            self.hot.set(Some(row));
        }
    }

    fn key(&self, key: VIRTUAL_KEY) {
        match key {
            VK_ESCAPE => self.closed.set(true),
            VK_DOWN | VK_TAB => self.step(1),
            VK_UP => self.step(-1),
            VK_HOME => {
                self.hot.set(None);
                self.step(1);
            }
            VK_END => {
                self.hot.set(None);
                self.step(-1);
            }
            VK_RETURN | VK_SPACE => self.chosen.set(self.hot.get()),
            _ => {}
        }
    }

    /// The first letter of a row chooses it, as in the menus of Windows.
    fn letter(&self, unit: u32) {
        let letter = char::from_u32(unit).map(|letter| letter.to_ascii_lowercase());
        let row = self.letters.iter().position(|own| Some(*own) == letter);
        if let Some(row) = row.filter(|row| self.enabled[*row]) {
            self.hot.set(Some(row));
            self.chosen.set(Some(row));
        }
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: `show` keeps the input alive until it has destroyed this window, on this thread.
    let input = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Input).as_ref() };
    let Some(input) = input else {
        // SAFETY: Forwards what Windows passed in.
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    };
    match msg {
        WM_MOUSEMOVE => {
            input.hot.set(input.over(l));
            let mut leave = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: The structure is complete and only read during the call.
            unsafe {
                let _ = TrackMouseEvent(&mut leave);
            }
        }
        WM_MOUSELEAVE => input.hot.set(None),
        WM_LBUTTONUP | WM_RBUTTONUP => input.chosen.set(input.over(l)),
        WM_KEYDOWN => input.key(VIRTUAL_KEY(w.0 as u16)),
        WM_CHAR => input.letter(w.0 as u32),
        WM_ACTIVATE if w.0 & 0xffff == 0 => input.closed.set(true),
        WM_CLOSE | WM_DESTROY => input.closed.set(true),
        // SAFETY: Forwards what Windows passed in.
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    LRESULT(0)
}

/// Where the menu opens: beside the pointer, inside the screen, and upward near its bottom.
fn place(at: POINT, [width, height]: [i32; 2], area: RECT) -> (POINT, bool) {
    let up = at.y + height > area.bottom;
    let x = if at.x + width > area.right {
        at.x - width
    } else {
        at.x
    };
    let y = if up { at.y - height } else { at.y };
    let place = POINT {
        x: x.clamp(area.left, (area.right - width).max(area.left)),
        y: y.clamp(area.top, (area.bottom - height).max(area.top)),
    };
    (place, up)
}

fn screen_reader() -> bool {
    let mut on = BOOL::default();
    // SAFETY: The query writes one BOOL.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some(std::ptr::from_mut(&mut on).cast()),
            Default::default(),
        )
    };
    asked.is_ok() && on.as_bool()
}

impl Notch {
    /// Shows a menu at the pointer and returns the chosen position, counting from 1.
    pub(super) fn popup(&self, hwnd: HWND, entries: &[Entry]) -> Result<i32> {
        if self.menu_open.get() {
            // The loop of the open menu brought this click here. One menu is enough.
            // SAFETY: Both strings are static, and the message has no data.
            unsafe {
                if let Ok(menu) = FindWindowW(CLASS, None) {
                    let _ = PostMessageW(Some(menu), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            return Ok(0);
        }
        self.cancel_timer(hwnd);
        let mut at = POINT::default();
        // SAFETY: The output slot is valid for the call. Windows refuses while another desktop
        // is in front, and then the click itself tells where it was.
        unsafe {
            if GetCursorPos(&mut at).is_err() {
                let place = GetMessagePos();
                (at.x, at.y) = (i32::from(place as i16), i32::from((place >> 16) as i16));
            }
        }
        // The menu takes the keyboard, and has to give it back to the same program.
        self.stop_typing(hwnd);
        self.menu_open.set(true);
        let plain = crate::render::high_contrast() || screen_reader();
        let choice = if plain {
            plain_menu(hwnd, at, entries)
        } else {
            self.own_menu(hwnd, at, entries)
                .or_else(|_| plain_menu(hwnd, at, entries))
        };
        self.menu_open.set(false);
        choice
    }

    fn own_menu(&self, owner: HWND, at: POINT, entries: &[Entry]) -> Result<i32> {
        // SAFETY: Reads the monitor at a point, into sized and valid output slots.
        let (dpi, area) = unsafe {
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(monitor, &mut info).ok()?;
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same)?;
            (dpi, info.rcMonitor)
        };
        let input = Input {
            dpi,
            count: entries.len(),
            enabled: entries.iter().map(|entry| entry.enabled).collect(),
            letters: entries
                .iter()
                .filter_map(|entry| entry.label.chars().next())
                .map(|letter| letter.to_ascii_lowercase())
                .collect(),
            hot: Cell::new(None),
            chosen: Cell::new(None),
            closed: Cell::new(false),
        };
        // SAFETY: The class has a static name and lives as long as the process. A second
        // registration fails without an effect. This thread owns the window, which is
        // destroyed before `input` goes away.
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: CLASS,
                lpfnWndProc: Some(menu_proc),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            };
            RegisterClassW(&class);
            let menu = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                CLASS,
                w!("Zenlid menu"),
                WS_POPUP,
                at.x,
                at.y,
                1,
                1,
                Some(owner),
                None,
                Some(instance),
                None,
            )?;
            SetWindowLongPtrW(menu, GWLP_USERDATA, std::ptr::from_ref(&input) as isize);
            let choice = self.run_menu(owner, menu, at, area, entries, &input);
            SetWindowLongPtrW(menu, GWLP_USERDATA, 0);
            let _ = DestroyWindow(menu);
            choice
        }
    }

    fn run_menu(
        &self,
        owner: HWND,
        menu: HWND,
        at: POINT,
        area: RECT,
        entries: &[Entry],
        input: &Input,
    ) -> Result<i32> {
        let Some(cell) = &self.dashboard else {
            return Ok(0);
        };
        let mut notch = self.renderer.borrow_mut();
        if notch.is_none() {
            // It was not drawn yet, or the graphics device went away.
            *notch = Some(Renderer::new(owner, self.dpi.get())?);
        }
        let notch_renderer = notch.as_ref().expect("renderer initialized");
        let blur = notch_renderer.has_glass();
        let size = notch_renderer.menu_size(entries);
        let pixels = size.map(|dip| (dip * input.dpi as f32 / 96.0).ceil() as i32);
        let mut renderer = notch_renderer.beside(menu, input.dpi, pixels)?;
        // The notch goes on drawing below the menu.
        drop(notch);
        let clock = FrameTimer::new()?;
        let mut due = None;
        let (place, up) = place(at, pixels, area);
        let animate = self.animate.get();
        let count = entries.len();

        // SAFETY: Both windows belong to this thread. The person has just clicked here, so
        // Windows lets the menu come forward. It then gets the keys, and a click elsewhere
        // takes that away again, which closes it.
        let before = unsafe {
            SetWindowPos(
                menu,
                Some(HWND_TOPMOST),
                place.x,
                place.y,
                pixels[0],
                pixels[1],
                SWP_NOACTIVATE,
            )?;
            GetForegroundWindow()
        };

        let start = Instant::now();
        let mut hot: Option<(usize, Instant)> = None;
        let mut light = [row_top(0, count), 0.0];
        let mut picked: Option<(usize, Instant)> = None;
        let mut folding: Option<Instant> = None;
        let mut last = start;
        let mut shown = false;
        let choice = loop {
            let now = Instant::now();
            let since = |at: Instant| now.saturating_duration_since(at).as_secs_f32();
            let step = since(last).min(0.05);
            last = now;
            if picked.is_none() && folding.is_none() {
                let row = input.hot.get();
                if row != hot.map(|hot| hot.0) {
                    hot = row.map(|row| (row, now));
                }
                if let Some(row) = input.chosen.take() {
                    picked = Some((row, now));
                    hot = hot.filter(|hot| hot.0 == row).or(Some((row, now)));
                } else if input.closed.get() {
                    folding = Some(now);
                }
            }
            if folding.is_none() && picked.is_some_and(|(_, at)| since(at) >= FLASH) {
                folding = Some(now);
            }
            let done = folding.is_some_and(|at| since(at) >= FOLD);
            if done || (!animate && (picked.is_some() || folding.is_some())) {
                break picked.map_or(0, |(row, _)| row as i32 + 1);
            }

            // The light glides to the row, and starts where it is needed.
            let goal = hot.map_or(light[0], |(row, _)| row_top(row, count));
            let level = if hot.is_some() { 1.0 } else { 0.0 };
            if light[1] < 0.02 || !animate {
                light[0] = goal;
            }
            let share = if animate {
                1.0 - (-step / 0.022).exp()
            } else {
                1.0
            };
            light[0] += (goal - light[0]) * share;
            light[1] += (level - light[1]) * share;

            let t = if animate { since(start) } else { 10.0 };
            let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
            // Glass cannot grow upward, since its blur starts at the top of the window.
            let open = if up && blur { 1.0 } else { ease(t / UNFOLD) };
            let fold = folding.map_or(0.0, |at| (since(at) / FOLD).min(1.0));
            let frame = Frame {
                entries,
                size,
                up,
                t,
                open: open * (1.0 - fold * fold),
                hot: hot.map(|(row, at)| (row, if animate { since(at) } else { 10.0 })),
                light,
                picked: picked.map(|(_, at)| since(at)),
            };
            renderer.menu(&frame, &cell.borrow(), blur)?;
            if !shown {
                shown = true;
                // SAFETY: The first picture is ready, so nothing empty appears.
                unsafe {
                    let _ = ShowWindow(menu, SW_SHOWNA);
                    let _ = SetForegroundWindow(menu);
                }
            }

            let waves = hot.is_some_and(|(row, at)| {
                matches!(entries[row].icon, Icon::Zenlid) && since(at) < WAVE
            });
            let fresh = since(start) < SETTLE || hot.is_some_and(|(_, at)| since(at) < SETTLE);
            let gliding = (goal - light[0]).abs() > 0.1 || (level - light[1]).abs() > 0.01;
            let moves =
                animate && (fresh || waves || gliding || picked.is_some() || folding.is_some());
            // The notch has its own pace, and its message loop waits for this one.
            due = self.frame_interval().map(|interval| {
                let now = Instant::now();
                due.map_or_else(|| now + interval, |due: Instant| due.min(now + interval))
            });
            if !self.menu_messages(menu, moves, due.map(|due| (&clock, due)))? {
                break 0;
            }
            if let (Some(at), Some(interval)) = (due, self.frame_interval())
                && Instant::now() >= at
            {
                due = Some(next_frame(at, interval, Instant::now()));
                self.tick(owner)?;
            }
        };
        // SAFETY: Windows checks both handles. Whoever came forward meanwhile stays there.
        unsafe {
            if GetForegroundWindow() == menu && !before.is_invalid() {
                let _ = SetForegroundWindow(before);
            }
        }
        Ok(choice)
    }

    /// Handles what came in. Waits first when the menu stands still, at most until the next
    /// frame of the notch. Returns whether the program goes on.
    fn menu_messages(
        &self,
        menu: HWND,
        moves: bool,
        frame: Option<(&FrameTimer, Instant)>,
    ) -> Result<bool> {
        // SAFETY: Only this thread's queue, its own window and a live timer are used.
        unsafe {
            let front = GetForegroundWindow() == menu;
            if !moves {
                // Windows may refuse to bring the menu forward. Then nobody reports a click
                // elsewhere, so it has to look.
                let wait = if front { INFINITE } else { 60 };
                if let Some((timer, at)) = frame {
                    timer.arm(at.saturating_duration_since(Instant::now()))?;
                }
                let handle = frame.map(|(timer, _)| timer.0);
                MsgWaitForMultipleObjectsEx(
                    Some(handle.as_slice()),
                    wait,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
            }
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam.0 as i32);
                    return Ok(false);
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let pressed = [VK_LBUTTON, VK_RBUTTON]
                .iter()
                .any(|button| GetAsyncKeyState(button.0.into()) < 0);
            // A click on the notch does not take the keys from the menu either.
            if pressed && !pointer_inside(menu) {
                let _ = PostMessageW(Some(menu), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        Ok(true)
    }
}

/// The menu of Windows.
fn plain_menu(hwnd: HWND, at: POINT, entries: &[Entry]) -> Result<i32> {
    // SAFETY: The labels outlive the calls that copy them. TrackPopupMenu returns an integer
    // command, and the menu stays owned here until it has closed.
    unsafe {
        let menu = CreatePopupMenu()?;
        let selected = (|| -> Result<i32> {
            for (id, entry) in (1..).zip(entries) {
                let flags = if entry.enabled {
                    MF_STRING
                } else {
                    MF_STRING | MF_GRAYED
                };
                AppendMenuW(menu, flags, id, &HSTRING::from(entry.label))?;
            }
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            Ok(TrackPopupMenu(menu, flags, at.x, at.y, None, hwnd, None).0)
        })();
        let _ = DestroyMenu(menu);
        selected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::menu::ROW;

    fn input() -> Input {
        Input {
            dpi: 144,
            count: 3,
            enabled: vec![false, true, true],
            letters: vec!['o', 'c', 'q'],
            hot: Cell::new(None),
            chosen: Cell::new(None),
            closed: Cell::new(false),
        }
    }

    #[test]
    fn keys_skip_what_cannot_be_chosen() {
        let input = input();
        input.key(VK_RETURN);
        assert_eq!(input.chosen.get(), None);
        for (key, row) in [
            (VK_DOWN, 1),
            (VK_DOWN, 2),
            (VK_DOWN, 1),
            (VK_UP, 2),
            (VK_HOME, 1),
        ] {
            input.key(key);
            assert_eq!(input.hot.get(), Some(row));
        }
        input.key(VK_RETURN);
        assert_eq!(input.chosen.take(), Some(1));
        input.letter('o' as u32);
        assert_eq!(input.chosen.get(), None);
        input.letter('Q' as u32);
        assert_eq!(input.chosen.get(), Some(2));
        input.key(VK_ESCAPE);
        assert!(input.closed.get());
    }

    #[test]
    fn the_pointer_is_measured_in_the_scale_of_the_screen() {
        let input = input();
        let at = |dip: f32| LPARAM(((dip * 1.5) as isize) << 16);
        assert_eq!(input.over(at(row_top(1, 3) + ROW / 2.0)), Some(1));
        assert_eq!(input.over(at(row_top(0, 3) + ROW / 2.0)), None);
    }

    #[test]
    fn the_menu_stays_on_the_screen() {
        let area = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let open = |x, y| {
            let (at, up) = place(POINT { x, y }, [200, 160], area);
            (at.x, at.y, up)
        };
        assert_eq!(open(-1000, 30), (-1000, 30, false));
        assert_eq!(open(-50, 1060), (-250, 900, true));
        assert_eq!(open(-1919, 100), (-1919, 100, false));
    }
}
