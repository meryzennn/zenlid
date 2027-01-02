use std::{
    cell::Cell,
    mem::{offset_of, size_of},
    ptr,
};

use windows::{
    Win32::{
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
            SystemServices::{GUID_BATTERY_PERCENTAGE_REMAINING, GUID_SESSION_DISPLAY_STATUS},
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            WindowsAndMessaging::*,
        },
    },
    core::BOOL,
};

pub const REFRESH_VISIBILITY: u32 = WM_APP + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Coverage {
    Clear,
    Maximized,
    Fullscreen,
}

thread_local! {
    static RECEIVER: Cell<HWND> = const { Cell::new(HWND(ptr::null_mut())) };
    /// A look was asked for. What changes until `listen_again` is part of the next one.
    static PENDING: Cell<bool> = const { Cell::new(false) };
}

/// Lets the next change of a window ask for a look again.
pub fn listen_again() {
    PENDING.set(false);
}

pub struct Watcher {
    foreground_hook: HWINEVENTHOOK,
    geometry_hook: HWINEVENTHOOK,
    power: [Option<HPOWERNOTIFY>; 2],
}

impl Watcher {
    pub fn new(hwnd: HWND) -> Self {
        RECEIVER.set(hwnd);
        // SAFETY: Register only out-of-context events for the current desktop.
        // The recipient HWND is live on this thread until the watcher is dropped.
        let (foreground_hook, geometry_hook, power) = unsafe {
            let foreground = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(window_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            let geometry = SetWinEventHook(
                EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(window_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            let power = [
                GUID_SESSION_DISPLAY_STATUS,
                GUID_BATTERY_PERCENTAGE_REMAINING,
            ]
            .map(|setting| {
                let to = HANDLE(hwnd.0);
                RegisterPowerSettingNotification(to, &setting, DEVICE_NOTIFY_WINDOW_HANDLE).ok()
            });
            (foreground, geometry, power)
        };
        Self {
            foreground_hook,
            geometry_hook,
            power,
        }
    }

    pub fn coverage(&self, hwnd: HWND, bounds: RECT) -> Coverage {
        monitor_coverage(hwnd, bounds)
    }

    fn window_coverage(window: HWND, hwnd: HWND, bounds: RECT) -> Coverage {
        // SAFETY: Both HWNDs are queried, not retained. A window that disappears
        // makes the visibility checks fail closed.
        unsafe {
            if window == hwnd
                || window == GetDesktopWindow()
                || window == GetShellWindow()
                || is_desktop_worker(window)
                || !IsWindowVisible(window).as_bool()
                || IsIconic(window).as_bool()
                || MonitorFromWindow(window, MONITOR_DEFAULTTONULL)
                    != MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL)
            {
                return Coverage::Clear;
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED,
                (&raw mut cloaked).cast(),
                size_of::<u32>() as u32,
            )
            .is_ok()
                && cloaked != 0
            {
                return Coverage::Clear;
            }
            if client_covers_monitor(window, bounds) {
                Coverage::Fullscreen
            } else if IsZoomed(window).as_bool() {
                Coverage::Maximized
            } else {
                Coverage::Clear
            }
        }
    }
}

struct FullscreenSearch {
    notch: HWND,
    bounds: RECT,
    coverage: Coverage,
}

unsafe extern "system" fn find_fullscreen(window: HWND, data: LPARAM) -> BOOL {
    // SAFETY: `EnumWindows` calls synchronously with the live search state below.
    let search = unsafe { &mut *(data.0 as *mut FullscreenSearch) };
    search.coverage = search.coverage.max(Watcher::window_coverage(
        window,
        search.notch,
        search.bounds,
    ));
    BOOL::from(search.coverage != Coverage::Fullscreen)
}

fn monitor_coverage(notch: HWND, bounds: RECT) -> Coverage {
    let mut search = FullscreenSearch {
        notch,
        bounds,
        coverage: Coverage::Clear,
    };
    // SAFETY: The callback's data points to `search`, which stays live through EnumWindows.
    unsafe {
        let _ = EnumWindows(Some(find_fullscreen), LPARAM((&raw mut search) as isize));
    }
    search.coverage
}

impl Drop for Watcher {
    fn drop(&mut self) {
        RECEIVER.set(HWND::default());
        PENDING.set(false);
        // SAFETY: The registrations belong to this thread and are released once.
        unsafe {
            for hook in [self.geometry_hook, self.foreground_hook] {
                if !hook.is_invalid() {
                    let _ = UnhookWinEvent(hook);
                }
            }
            for power in self.power.into_iter().flatten() {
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
            EVENT_OBJECT_DESTROY
                | EVENT_OBJECT_HIDE
                | EVENT_OBJECT_SHOW
                | EVENT_OBJECT_STATECHANGE
                | EVENT_OBJECT_LOCATIONCHANGE
        ) || object != OBJID_WINDOW.0
            || child != 0
        {
            return;
        }
        let recipient = RECEIVER.get();
        if recipient.is_invalid() || event != EVENT_OBJECT_DESTROY {
            // SAFETY: The event HWND is queried only to compare its monitor with the live notch.
            let same_monitor = unsafe {
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONULL)
                    == MonitorFromWindow(recipient, MONITOR_DEFAULTTONULL)
            };
            if !same_monitor {
                return;
            }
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

/// The start of the class of the window that chooses a part of the screen.
const PICKER: [u16; 11] = {
    let (name, mut wide, mut at) = (b"Zenlid.Pick", [0; 11], 0);
    while at < wide.len() {
        wide[at] = name[at] as u16;
        at += 1;
    }
    wide
};

/// Focus on the desktop can land on a captionless `WorkerW` spanning every monitor. Choosing a
/// part of the screen covers all of it as well, but not for long.
fn is_desktop_worker(window: HWND) -> bool {
    let mut class = [0u16; 16];
    // SAFETY: Windows writes at most the buffer length and tolerates a dead HWND.
    let length = unsafe { GetClassNameW(window, &mut class) };
    class[..length.unsigned_abs() as usize]
        .iter()
        .copied()
        .eq("WorkerW".encode_utf16())
        || class.starts_with(&PICKER)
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
    fn maximized_and_borderless_windows_suppress_on_their_monitor() {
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
                    Watcher::window_coverage(app, notch, primary),
                    expected,
                    "{screen:?}"
                );
            };
            for monitor in monitors {
                check(
                    monitor,
                    if monitor == primary {
                        Coverage::Fullscreen
                    } else {
                        Coverage::Clear
                    },
                );
            }
            check(
                RECT {
                    bottom: primary.bottom - 1,
                    ..primary
                },
                Coverage::Clear,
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
            assert_eq!(
                Watcher::window_coverage(captioned, notch, primary),
                Coverage::Clear
            );
            let _ = ShowWindow(captioned, SW_MAXIMIZE);
            assert_eq!(
                Watcher::window_coverage(captioned, notch, primary),
                Coverage::Maximized
            );
            assert_ne!(
                monitor_coverage(notch, primary),
                Coverage::Clear,
                "a maximized non-foreground window must suppress the notch"
            );
            check(primary, Coverage::Fullscreen);
            assert_eq!(monitor_coverage(notch, primary), Coverage::Fullscreen);
            let _ = ShowWindow(captioned, SW_RESTORE);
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
                // Windows keeps a captioned window within one screen unless it is not asked.
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW | SWP_NOSENDCHANGING,
            )
            .unwrap();
            assert_eq!(
                Watcher::window_coverage(captioned, notch, primary),
                Coverage::Fullscreen
            );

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
            assert_eq!(
                Watcher::window_coverage(desktop, notch, primary),
                Coverage::Clear
            );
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
