use std::{
    cell::Cell,
    mem::{offset_of, size_of},
    ptr,
};

use windows::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Gdi::{ClientToScreen, MONITOR_DEFAULTTONULL, MonitorFromWindow},
    },
    System::{
        Power::{
            HPOWERNOTIFY, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
            UnregisterPowerSettingNotification,
        },
        SystemServices::GUID_SESSION_DISPLAY_STATUS,
    },
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::*,
    },
};

pub const REFRESH_VISIBILITY: u32 = WM_APP + 1;

thread_local! {
    static RECEIVER: Cell<HWND> = const { Cell::new(HWND(ptr::null_mut())) };
    static PENDING: Cell<bool> = const { Cell::new(false) };
}

pub struct Watcher {
    foreground_hook: HWINEVENTHOOK,
    geometry_hook: Cell<HWINEVENTHOOK>,
    foreground_thread: Cell<u32>,
    power: Option<HPOWERNOTIFY>,
}

impl Watcher {
    pub fn new(hwnd: HWND) -> Self {
        RECEIVER.set(hwnd);
        // SAFETY: Register only out-of-context events for the current desktop.
        // The recipient HWND is live on this thread until the watcher is dropped.
        let (foreground_hook, power) = unsafe {
            let foreground = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(window_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            let power = RegisterPowerSettingNotification(
                HANDLE(hwnd.0),
                &GUID_SESSION_DISPLAY_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            )
            .ok();
            (foreground, power)
        };
        Self {
            foreground_hook,
            geometry_hook: Cell::new(HWINEVENTHOOK::default()),
            foreground_thread: Cell::new(0),
            power,
        }
    }

    pub fn fullscreen_on_monitor(&self, hwnd: HWND, bounds: RECT) -> bool {
        PENDING.set(false);
        // SAFETY: The foreground HWND and these query buffers are used only for
        // this observation. A window that disappears makes the queries fail safe.
        unsafe {
            let active = GetForegroundWindow();
            let thread = if active.is_invalid() {
                0
            } else {
                GetWindowThreadProcessId(active, None)
            };
            self.watch_geometry(thread);
            thread != 0 && Self::is_fullscreen(active, hwnd, bounds)
        }
    }

    fn is_fullscreen(active: HWND, hwnd: HWND, bounds: RECT) -> bool {
        // SAFETY: Both HWNDs are queried, not retained. All output buffers are
        // local and a disappearing foreground window fails the visibility checks.
        unsafe {
            if active == hwnd
                || active == GetDesktopWindow()
                || active == GetShellWindow()
                || is_desktop_worker(active)
                || !IsWindowVisible(active).as_bool()
                || IsIconic(active).as_bool()
                || MonitorFromWindow(active, MONITOR_DEFAULTTONULL)
                    != MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL)
            {
                return false;
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                active,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return false;
            }
            client_covers_monitor(active, bounds)
        }
    }

    fn watch_geometry(&self, thread: u32) {
        if self.foreground_thread.replace(thread) == thread {
            return;
        }
        let old = self.geometry_hook.take();
        // SAFETY: Change the subscription on the registering thread. Filter by
        // the foreground thread so other applications do not wake the UI.
        unsafe {
            if !old.is_invalid() {
                let _ = UnhookWinEvent(old);
            }
            if thread != 0 {
                self.geometry_hook.set(SetWinEventHook(
                    EVENT_OBJECT_STATECHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    None,
                    Some(window_event),
                    0,
                    thread,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                ));
            }
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        RECEIVER.set(HWND::default());
        PENDING.set(false);
        // SAFETY: The registrations belong to this thread and are released once.
        unsafe {
            for hook in [self.geometry_hook.get(), self.foreground_hook] {
                if !hook.is_invalid() {
                    let _ = UnhookWinEvent(hook);
                }
            }
            if let Some(power) = self.power {
                let _ = UnregisterPowerSettingNotification(power);
            }
        }
    }
}

unsafe extern "system" fn window_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND {
        if !matches!(
            event,
            EVENT_OBJECT_STATECHANGE | EVENT_OBJECT_LOCATIONCHANGE
        ) || object != OBJID_WINDOW.0
            || child != 0
        {
            return;
        }
        // SAFETY: The returned handle is only compared, never dereferenced.
        let foreground = unsafe { GetForegroundWindow() };
        if hwnd != foreground {
            return;
        }
    }
    let recipient = RECEIVER.get();
    if !recipient.is_invalid() && !PENDING.replace(true) {
        // SAFETY: Only a fixed message with no borrowed data is posted.
        if unsafe { PostMessageW(Some(recipient), REFRESH_VISIBILITY, WPARAM(0), LPARAM(0)) }
            .is_err()
        {
            PENDING.set(false);
        }
    }
}

/// Focus on the desktop can land on a captionless `WorkerW` spanning every monitor.
fn is_desktop_worker(window: HWND) -> bool {
    let mut class = [0u16; 16];
    // SAFETY: Windows writes at most the buffer length and tolerates a dead HWND.
    let length = unsafe { GetClassNameW(window, &mut class) };
    class[..length.unsigned_abs() as usize]
        .iter()
        .copied()
        .eq("WorkerW".encode_utf16())
}

fn client_covers_monitor(window: HWND, monitor: RECT) -> bool {
    let mut client = RECT::default();
    let mut top_left = POINT::default();
    let mut bottom_right = POINT::default();
    // SAFETY: The live HWND and local coordinate buffers are queried synchronously.
    unsafe {
        if GetClientRect(window, &mut client).is_err() {
            return false;
        }
        top_left.x = client.left;
        top_left.y = client.top;
        bottom_right.x = client.right;
        bottom_right.y = client.bottom;
        if !ClientToScreen(window, &mut top_left).as_bool()
            || !ClientToScreen(window, &mut bottom_right).as_bool()
        {
            return false;
        }
    }
    covers_monitor(
        RECT {
            left: top_left.x,
            top: top_left.y,
            right: bottom_right.x,
            bottom: bottom_right.y,
        },
        monitor,
    )
}

fn covers_monitor(frame: RECT, monitor: RECT) -> bool {
    frame.left <= monitor.left
        && frame.top <= monitor.top
        && frame.right >= monitor.right
        && frame.bottom >= monitor.bottom
}

/// The caller must pass Win32's WM_POWERBROADCAST / PBT_POWERSETTINGCHANGE buffer.
pub unsafe fn display_off(l: LPARAM) -> Option<bool> {
    let setting = l.0 as *const POWERBROADCAST_SETTING;
    if setting.is_null() {
        return None;
    }
    // SAFETY: Win32 supplies the fixed header and DataLength bytes of payload
    // for this notification, valid through the current window procedure.
    let (kind, bytes) = unsafe {
        (
            (&raw const (*setting).PowerSetting).read_unaligned(),
            (&raw const (*setting).DataLength).read_unaligned(),
        )
    };
    if kind != GUID_SESSION_DISPLAY_STATUS || bytes != 4 {
        return None;
    }
    // SAFETY: The header reports exactly four bytes at the flexible payload offset.
    let value = unsafe {
        (l.0 as *const u8)
            .add(offset_of!(POWERBROADCAST_SETTING, Data))
            .cast::<u32>()
            .read_unaligned()
    };
    match value {
        0 => Some(true),
        1 | 2 => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_requires_the_whole_monitor_including_negative_coordinates() {
        let screen = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert!(covers_monitor(screen, screen));
        assert!(!covers_monitor(
            RECT {
                bottom: 1040,
                ..screen
            },
            screen
        ));
        assert!(!covers_monitor(
            RECT {
                left: 0,
                right: 1920,
                ..screen
            },
            screen
        ));
    }

    #[test]
    fn borderless_window_only_suppresses_the_notch_on_its_own_monitor() {
        use windows::{
            Win32::Foundation::LRESULT,
            Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
            core::{BOOL, w},
        };

        unsafe extern "system" fn collect(
            _: HMONITOR,
            _: HDC,
            rect: *mut RECT,
            data: LPARAM,
        ) -> BOOL {
            // SAFETY: Enumeration is synchronous. The pointer comes from the
            // exclusive vector below, and Windows supplies one valid monitor rect.
            unsafe { (*(data.0 as *mut Vec<RECT>)).push(*rect) };
            BOOL(1)
        }

        let mut monitors = Vec::<RECT>::new();
        // SAFETY: The callback borrows the vector only during enumeration. Both
        // test windows live on this thread and are never activated or made opaque.
        unsafe {
            EnumDisplayMonitors(
                None,
                None,
                Some(collect),
                LPARAM((&raw mut monitors) as isize),
            )
            .ok()
            .unwrap();
            let primary = *monitors.iter().find(|m| m.left == 0 && m.top == 0).unwrap();
            let create = || {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                    w!("STATIC"),
                    w!("Zenlid visibility test"),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap()
            };
            let notch = create();
            let app = create();
            SetLayeredWindowAttributes(app, Default::default(), 0, LWA_ALPHA).unwrap();
            let captioned = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("Zenlid captioned borderless test"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let check = |screen: RECT, expected| {
                SetWindowPos(
                    app,
                    None,
                    screen.left,
                    screen.top,
                    screen.right - screen.left,
                    screen.bottom - screen.top,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
                )
                .unwrap();
                assert_eq!(
                    Watcher::is_fullscreen(app, notch, primary),
                    expected,
                    "{screen:?}"
                );
            };
            for monitor in monitors {
                check(monitor, monitor == primary);
            }
            check(
                RECT {
                    bottom: primary.bottom - 1,
                    ..primary
                },
                false,
            );
            SetWindowPos(
                captioned,
                None,
                primary.left,
                primary.top,
                primary.right - primary.left,
                primary.bottom - primary.top,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
            )
            .unwrap();
            assert!(!Watcher::is_fullscreen(captioned, notch, primary));
            let mut client = RECT {
                right: primary.right - primary.left,
                bottom: primary.bottom - primary.top,
                ..Default::default()
            };
            AdjustWindowRect(&mut client, WS_OVERLAPPEDWINDOW, false).unwrap();
            SetWindowPos(
                captioned,
                None,
                primary.left + client.left,
                primary.top + client.top,
                client.right - client.left,
                client.bottom - client.top,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW,
            )
            .unwrap();
            assert!(Watcher::is_fullscreen(captioned, notch, primary));

            unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
                // SAFETY: Forwards the arguments Windows supplied, unchanged.
                unsafe { DefWindowProcW(h, m, w, l) }
            }
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(plain),
                lpszClassName: w!("WorkerW"),
                ..Default::default()
            });
            let desktop = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                w!("WorkerW"),
                w!(""),
                WS_POPUP | WS_VISIBLE,
                primary.left,
                primary.top,
                primary.right - primary.left,
                primary.bottom - primary.top,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            assert!(!Watcher::is_fullscreen(desktop, notch, primary));
            DestroyWindow(desktop).unwrap();
            DestroyWindow(captioned).unwrap();
            DestroyWindow(app).unwrap();
            DestroyWindow(notch).unwrap();
        }
    }

    #[test]
    fn handles_off_on_and_dimmed_without_changing_the_system() {
        #[repr(C)]
        struct TestNotification {
            setting: windows::core::GUID,
            length: u32,
            value: u32,
        }
        for (value, expected) in [
            (0, Some(true)),
            (1, Some(false)),
            (2, Some(false)),
            (3, None),
        ] {
            let packet = TestNotification {
                setting: GUID_SESSION_DISPLAY_STATUS,
                length: 4,
                value,
            };
            // SAFETY: The stack packet matches the notification's prefix and payload.
            let actual = unsafe { display_off(LPARAM(ptr::from_ref(&packet) as isize)) };
            assert_eq!(actual, expected);
        }
    }
}
