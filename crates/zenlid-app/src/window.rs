use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::time::{Duration, Instant};

use crate::{
    capture::What,
    dashboard::{Action, Control, Dashboard, ShelfAction},
    runtime::{self, Command, Runtime},
};
use windows::Win32::{
    Foundation::{
        CloseHandle, D2DERR_RECREATE_TARGET, E_FAIL, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
        POINT, RECT, WAIT_FAILED, WAIT_OBJECT_0, WPARAM,
    },
    Graphics::{
        Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET},
        Gdi::*,
    },
    System::{
        LibraryLoader::GetModuleHandleW,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CancelWaitableTimer, CreateWaitableTimerExW,
            INFINITE, SYNCHRONIZATION_SYNCHRONIZE, SetWaitableTimer, TIMER_MODIFY_STATE,
        },
    },
    UI::{
        Controls::WM_MOUSELEAVE,
        HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
            SetProcessDpiAwarenessContext,
        },
        Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY},
        WindowsAndMessaging::*,
    },
};
use windows::core::{BOOL, Error, PCWSTR, Result, w};
use zenlid_core::{
    CARD_TRANSITION_MS, ClaudeSnapshot, ClaudeStatus, DemoEvent, DemoSession, DemoSessions,
    NotchMode, NotchMotion, capture::Shortcut, notch_dimensions,
};
use zenlid_hook::pipe::{Listener, Update};
mod live;
mod menu;
mod peek;
mod shelf;
mod tray;
mod typing;

use peek::{IDLE_TIMER, LINGER, LINGER_BRIEFLY, PEEK_TIMER, Peek};

use crate::{
    clock::Clock,
    instance::{Primary, WINDOW_CLASS},
    render::{
        DemoAction, DemoLimits, EXIT_PREVIEW_X, NotchShape, PANEL_TABS, Page, Renderer,
        TEST_LIMITS_X, TEST_NOTICE_X, View, canvas_size, claude_page_at, demo_action_at,
        over_audio_button, over_demo_panel_rows, over_demo_rows, over_notice_banner,
        panel_footer_top,
    },
    visibility::{self, Coverage, REFRESH_VISIBILITY, Watcher, display_off},
};

const CLOCK_TIMER: usize = usize::MAX;
const CARD_TIMER: usize = usize::MAX - 1;
const RENDER_TIMER: usize = usize::MAX - 2;
const VISIBILITY_TIMER: usize = usize::MAX - 4;
const RENDER_RETRY_MS: u32 = 250;
const VISIBILITY_SETTLE_MS: u32 = 150;
const CARD_DWELL_MS: u32 = 4_000;
// Transitions last under half a second, so they follow the display instead of saving frames.
const MAX_MOTION_FPS: u32 = 240;
const SAVING_FPS: u32 = 30;
const FALLBACK_REFRESH_HZ: u32 = 60;
// Suppression flags for Measure-NotchIdle.ps1 and the native smoke check.
const IDLE_HIDDEN: PCWSTR = w!("Zenlid.Idle.Hidden");

#[derive(Clone, Copy, PartialEq, Eq)]
enum HoverAction {
    Open,
    Close,
}

impl HoverAction {
    /// A locked notch opens with a click only.
    fn at(mode: NotchMode, inside: bool, locked: bool) -> Option<Self> {
        match (mode, inside) {
            (_, true) if locked => None,
            // A notice may wait for minutes, and must not lock the notch.
            (NotchMode::Notice | NotchMode::Hud, true) => Some(Self::Open),
            (mode, true) if mode.is_compact() => Some(Self::Open),
            (mode, false) if mode.is_panel() => Some(Self::Close),
            _ => None,
        }
    }

    fn delay_ms(self) -> u32 {
        match self {
            Self::Open => 200,
            Self::Close => 400,
        }
    }
}

#[derive(Clone, Copy)]
struct HoverTimer {
    id: usize,
    action: HoverAction,
    due: Instant,
}
fn motion_after_visibility_change(
    motion: NotchMotion,
    mode: NotchMode,
    hidden: bool,
) -> NotchMotion {
    if hidden {
        NotchMotion::new(mode)
    } else {
        motion
    }
}

#[derive(Clone, Copy)]
struct Rotation {
    from: DemoSession,
    since: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    Live,
    BenchmarkIdle,
    BenchmarkWorking,
    BenchmarkPanel,
    Demo,
    Smoke,
    Idle,
    EmptyPanel,
    Claude,
    Music,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NoticeSource {
    Demo(DemoSession),
    Claude(u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Live(Action),
    Open(Page),
    Notice(NoticeSource),
    Audio,
    Tab(Page),
    ClaudePage(u8),
    Demo(DemoSession, DemoAction),
    TestNotice,
    TestLimits,
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WheelTarget {
    Volume,
    Timer,
    Tasks,
    Shelf,
    Words,
    Mixer,
    Sessions,
    ClaudePages,
    Tabs,
}

#[derive(Clone, Copy)]
struct WheelGesture {
    target: WheelTarget,
    remainder: i32,
    last: Instant,
}

impl WheelGesture {
    // Expire a partial gesture on the next input, never by waking the idle UI.
    const GAP: Duration = Duration::from_millis(250);

    fn recent(previous: Option<Self>, now: Instant) -> Option<Self> {
        previous.filter(|gesture| now.duration_since(gesture.last) < Self::GAP)
    }

    fn claude_target(previous: Option<Self>, last_page: u8) -> WheelTarget {
        // A SessionEnd can shrink the list while the touchpad is still scrolling.
        if last_page > 0 || previous.is_some_and(|g| g.target == WheelTarget::ClaudePages) {
            WheelTarget::ClaudePages
        } else {
            WheelTarget::Tabs
        }
    }

    fn advance(
        previous: Option<Self>,
        target: WheelTarget,
        delta: i32,
        now: Instant,
    ) -> (Self, i32) {
        let accumulated = delta
            + previous
                .filter(|gesture| gesture.target == target)
                .map_or(0, |gesture| gesture.remainder);
        let unit = WHEEL_DELTA as i32;
        (
            Self {
                target,
                remainder: accumulated % unit,
                last: now,
            },
            accumulated / unit,
        )
    }

    fn page(&mut self, current: u8, last_page: u8, steps: i32) -> u8 {
        let page = (i32::from(current) + steps).clamp(0, i32::from(last_page)) as u8;
        // Discard overscroll, so reversing direction works immediately.
        if (page == 0 && self.remainder < 0) || (page == last_page && self.remainder > 0) {
            self.remainder = 0;
        }
        page
    }
}

struct Notch {
    primary: Option<Primary>,
    taskbar_created: u32,
    config_changed: u32,
    dashboard: Option<RefCell<Dashboard>>,
    watcher: RefCell<Option<Watcher>>,
    display_off: Cell<bool>,
    suspended: Cell<bool>,
    hidden: Cell<bool>,
    /// Hidden for lack of activity; new activity can bring the notch back.
    idle: Cell<bool>,
    idle_hide_pending: Cell<bool>,
    /// When the mascot came up to say goodbye.
    farewell: Cell<Option<Instant>>,
    idle_wait: Cell<Option<Duration>>,
    /// Coverage on the notch monitor, after applying the user preference.
    coverage: Cell<Coverage>,
    /// Whether workers should keep reporting activity, on screen or not.
    listening: Cell<bool>,
    peek: Cell<Peek>,
    auto_notice: Cell<Option<u64>>,
    menu_open: Cell<bool>,
    /// A shelf item is on its way to another program.
    dragging: Cell<bool>,
    /// Screenshots do not see the notch.
    unseen: Cell<bool>,
    /// The combination of keys that Windows reports to us.
    shortcut: Cell<Option<Shortcut>>,
    press_at: Cell<POINT>,
    last_click: Cell<Option<(u64, Instant)>>,
    mode: Cell<NotchMode>,
    page: Cell<Page>,
    /// Where the pointer was last over the notch, in DIP from its top.
    pointer_y: Cell<f32>,
    /// The page to go back to from all pages.
    before: Cell<Page>,
    sessions: Cell<DemoSessions>,
    demo_limits: Cell<DemoLimits>,
    preview: Preview,
    claude: Cell<Option<ClaudeSnapshot>>,
    claude_page: Cell<u8>,
    card_deadline: Cell<Option<Instant>>,
    rotation: Cell<Option<Rotation>>,
    /// Scale before the product's compact layout factor, for physical placement and the tray.
    display_dpi: Cell<u32>,
    dpi: Cell<u32>,
    tracking_mouse: Cell<bool>,
    /// Who had the keyboard before the notch.
    typed_from: Cell<HWND>,
    typed_half: Cell<u16>,
    pressed: Cell<Option<(Target, Option<DemoSession>)>>,
    readable: Cell<Option<DemoSession>>,
    list_only: Cell<bool>,
    wheel: Cell<Option<WheelGesture>>,
    timer: Cell<Option<HoverTimer>>,
    next_timer: Cell<usize>,
    renderer: RefCell<Option<Renderer>>,
    render_pending: Cell<bool>,
    clock: RefCell<Clock>,
    demo_pipe_online: Cell<bool>,
    animate: Cell<bool>,
    motion: Cell<NotchMotion>,
    motion_time: Cell<Instant>,
    monitor_bounds: Cell<RECT>,
    refresh_hz: Cell<u32>,
    applied_shape: Cell<Option<RegionShape>>,
}

impl Notch {
    fn update_visibility(&self, hwnd: HWND) -> Result<()> {
        let hide = self
            .dashboard
            .as_ref()
            .is_none_or(|cell| cell.borrow().config.general.hide_in_fullscreen);
        let coverage = if !self.suspended.get() && hide {
            self.watcher
                .borrow()
                .as_ref()
                .map_or(Coverage::Clear, |watcher| {
                    watcher.coverage(hwnd, self.monitor_bounds.get())
                })
        } else {
            Coverage::Clear
        };
        // Only a real full-screen app interrupts the tour.
        let tours = self
            .dashboard
            .as_ref()
            .is_some_and(|cell| cell.borrow().tour.is_some());
        let coverage = match coverage {
            Coverage::Maximized if tours => Coverage::Clear,
            coverage => coverage,
        };
        self.apply_suppression(hwnd, coverage)
    }

    fn notices_blocked(&self) -> bool {
        self.coverage.get() == Coverage::Fullscreen
            || self.display_off.get()
            || self.suspended.get()
    }

    fn apply_suppression(&self, hwnd: HWND, coverage: Coverage) -> Result<()> {
        let off = self.display_off.get();
        let suspended = self.suspended.get();
        let was_peeking = self.peek.get().showing();
        let previous = self.coverage.replace(coverage);
        if coverage == Coverage::Fullscreen && previous != Coverage::Fullscreen {
            // A notice never stays over a game, not even to close.
            if self.peek.get().automatic() {
                self.peek.set(Peek::Hidden(None));
                self.idle_hide_pending.set(false);
            }
        }
        let conceal = coverage != Coverage::Clear || self.idle.get();
        let watched = self.peek.get() != Peek::Off;
        self.watch_top_edge(
            hwnd,
            self.preview == Preview::Live && conceal && !off && !suspended,
        )?;
        if !watched && self.peek.get() != Peek::Off && !self.hidden.get() {
            let wait = if coverage == Coverage::Clear {
                Duration::ZERO
            } else if self.waves() {
                LINGER_BRIEFLY
            } else {
                LINGER
            };
            self.peek.set(Peek::Leaving(Instant::now() + wait));
        }
        let suppress = suspended || off || (conceal && !self.peek.get().showing());
        let hide_pending = self.idle_hide_pending.get()
            && conceal
            && !off
            && !suspended
            && !self.peek.get().showing();
        if hide_pending {
            // Keep a concealed peek visible until its close spring reaches rest.
            return Ok(());
        }
        self.idle_hide_pending.set(false);
        let waving = self.farewell.take().is_some();
        if !suppress && self.motion.get().tucking() {
            // The screen cleared while the notch was sliding away.
            self.steer(|motion| motion.retarget(self.mode.get()));
        }
        if self.preview.fixed() || self.preview == Preview::Smoke {
            // SAFETY: The property on our live HWND holds a suppression code,
            // not a dereferenceable pointer or a foreground window handle.
            unsafe {
                if suppress {
                    let flags = if suspended {
                        4
                    } else {
                        usize::from(coverage != Coverage::Clear) | (usize::from(off) << 1)
                    };
                    let value = HANDLE(std::ptr::without_provenance_mut(flags));
                    SetPropW(hwnd, IDLE_HIDDEN, Some(value))?;
                } else if self.hidden.get() {
                    let _ = RemovePropW(hwnd, IDLE_HIDDEN);
                }
            }
        }
        self.apply_visibility(hwnd, suppress)?;
        if waving && !self.mode.get().is_panel() {
            self.change_mode(hwnd, self.resting_mode())?;
        }
        if was_peeking && !self.peek.get().showing() && !suppress {
            self.refresh_hover(hwnd, pointer_inside(hwnd));
        }
        Ok(())
    }

    fn suspend(&self, hwnd: HWND) -> Result<()> {
        self.suspended.set(true);
        if let Some(dashboard) = &self.dashboard {
            dashboard.borrow_mut().suspend_timer();
        }
        self.renderer.take();
        self.update_visibility(hwnd)?;
        // Reopen only on new input after waking, preserving the selected tab.
        self.change_mode(hwnd, self.resting_mode())
    }

    fn resume(&self, hwnd: HWND) -> Result<()> {
        self.suspended.set(false);
        if let Some(dashboard) = &self.dashboard {
            dashboard.borrow_mut().resume_from_sleep();
        }
        self.send(Command::Resume);
        // An automatic wake does not imply the monitor is back on. Leave its
        // visibility under the separate session-display notification.
        self.refresh_display(hwnd)?;
        self.refresh_clock(hwnd);
        self.update_visibility(hwnd)?;
        self.update_live(hwnd, false)
    }

    fn apply_visibility(&self, hwnd: HWND, hidden: bool) -> Result<()> {
        let unchanged = self.hidden.replace(hidden) == hidden;
        let listening = !hidden || !self.notices_blocked();
        if self.listening.replace(listening) != listening {
            self.send(Command::Visible(listening));
        }
        if unchanged {
            return Ok(());
        }
        self.cancel_timer(hwnd);
        self.stop_cards(hwnd);
        self.tracking_mouse.set(false);
        self.pressed.set(None);
        self.wheel.set(None);
        self.motion.set(motion_after_visibility_change(
            self.motion.get(),
            self.mode.get(),
            hidden,
        ));
        // Come back the way it left, unless a peek has already set the notch in motion.
        if !hidden && self.animate.get() && !self.preview.fixed() && !self.motion.get().moving() {
            self.motion.set(NotchMotion::emerge(self.mode.get()));
            self.motion_time.set(Instant::now());
        }
        if let Some(cell) = &self.dashboard {
            let mut d = cell.borrow_mut();
            d.cancel_motion();
            d.hover = None;
            d.seek = None;
            (d.volume_drag, d.mix_drag, d.light_drag) = (None, None, None);
            if hidden {
                d.discard_transient();
            }
        }
        if hidden {
            self.watch_system();
            self.mark_workload(hwnd, false)?;
            self.cancel_render_retry(hwnd);
            {
                let mut renderer = self.renderer.borrow_mut();
                if let Some(existing) = renderer.as_mut()
                    && let Err(error) = existing.hide_ring()
                {
                    if !device_lost(&error) {
                        return Err(error);
                    }
                    *renderer = None;
                }
            }
            // SAFETY: Hide only our window and cancel its own clock timer.
            unsafe {
                let _ = KillTimer(Some(hwnd), CLOCK_TIMER);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        } else {
            self.update_live(hwnd, false)?;
            self.resize(hwnd)?;
            self.refresh_clock(hwnd);
            self.draw(hwnd)?;
            // SAFETY: Restore our window without changing desktop activation.
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            self.arm_cards(hwnd);
            if self.mode.get().is_panel()
                && !pointer_inside(hwnd)
                && self.preview != Preview::EmptyPanel
                && !self.preview.benchmark()
            {
                self.start_hover(hwnd, HoverAction::Close, Instant::now());
            }
        }
        Ok(())
    }

    fn set_notice(&self, hwnd: HWND, session: DemoSession, active: bool) -> Result<()> {
        let mut sessions = self.sessions.get();
        if !sessions.set_waiting(session, active) {
            return Ok(());
        }
        self.sessions.set(sessions);
        self.list_only.set(false);
        // A banner click can survive queue changes only if its source remains
        // the same at release. Other controls may have changed their action.
        if !matches!(self.pressed.get(), Some((Target::Notice(_), _))) {
            self.pressed.set(None);
        }
        self.wheel.set(None);
        let mode = self.mode.get();
        let resting = self.resting_mode();
        let target = if mode.is_panel() {
            self.panel_mode()
        } else {
            resting
        };
        if mode != target {
            return self.change_mode(hwnd, target);
        }
        if !self.hidden.get() {
            // SAFETY: This live HWND belongs to the current thread.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        Ok(())
    }

    fn toggle_demo_notice(&self, hwnd: HWND) -> Result<()> {
        if let Some(session) = self.sessions.get().priority() {
            self.set_notice(hwnd, session, false)
        } else {
            self.set_notice(hwnd, DemoSession::Claude, true)
        }
    }

    fn stop_cards(&self, hwnd: HWND) {
        self.rotation.set(None);
        if self.card_deadline.take().is_some() {
            // SAFETY: The current thread owns the HWND and its card timer.
            unsafe {
                let _ = KillTimer(Some(hwnd), CARD_TIMER);
            }
        }
    }

    fn set_animations(&self, hwnd: HWND, enabled: bool) -> Result<()> {
        if self.animate.replace(enabled) == enabled {
            return Ok(());
        }
        if let Some(d) = &self.dashboard {
            d.borrow_mut().cancel_motion();
        }
        self.update_live(hwnd, false)?;
        if enabled {
            self.arm_cards(hwnd);
        } else {
            self.idle_hide_pending.set(false);
            // Keep the last readable card when stopping between presented frames.
            if self.rotation.get().is_some()
                && let Some(session) = self.readable.get()
            {
                let mut sessions = self.sessions.get();
                sessions.select(session);
                self.sessions.set(sessions);
            }
            self.stop_cards(hwnd);
            if self.farewell.take().is_some() {
                self.mode.set(self.resting_mode());
            }
            self.motion.set(NotchMotion::new(self.mode.get()));
            if !self.hidden.get() {
                self.resize(hwnd)?;
            }
        }
        if !self.hidden.get() {
            // SAFETY: Repaint our live window to switch between a static ring and
            // the compositor animation, even when the region already matches.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        Ok(())
    }

    fn arm_cards(&self, hwnd: HWND) {
        if matches!(self.preview, Preview::Demo | Preview::Smoke)
            && self.animate.get()
            && !self.hidden.get()
            && self.mode.get() == NotchMode::Compact
            && !self.tracking_mouse.get()
            && self.sessions.get().can_rotate()
        {
            let deadline = Instant::now() + Duration::from_millis(u64::from(CARD_DWELL_MS));
            // SAFETY: The timer posts to this live HWND without a callback.
            if unsafe { SetTimer(Some(hwnd), CARD_TIMER, CARD_DWELL_MS, None) } != 0 {
                self.card_deadline.set(Some(deadline));
            }
        }
    }

    fn rotate_cards(&self, hwnd: HWND) {
        let now = Instant::now();
        let Some(deadline) = self.card_deadline.get() else {
            return;
        };
        if now < deadline {
            let remaining = (deadline - now).as_millis() as u32 + 1;
            // SAFETY: Replace a stale or early timer without blocking the owner thread.
            unsafe {
                let _ = SetTimer(Some(hwnd), CARD_TIMER, remaining, None);
            }
            return;
        }
        self.stop_cards(hwnd);
        let mut sessions = self.sessions.get();
        if let Some(from) = sessions.rotate() {
            self.sessions.set(sessions);
            self.rotation.set(Some(Rotation { from, since: now }));
        }
    }

    fn claude_deadline(&self) -> Option<Instant> {
        if let Some(d) = &self.dashboard {
            return if self.listening.get() {
                d.borrow().deadline(self.tracking_mouse.get())
            } else {
                d.borrow().alarm_deadline()
            };
        }
        let snapshot = self.claude.get()?;
        if self.hidden.get() {
            return None;
        }
        if self.claude_page.get() != snapshot.page {
            // Page changes use the same projection path as a timer or pipe wake.
            return Some(Instant::now());
        }
        let tick = match self.mode.get() {
            NotchMode::Compact => snapshot.compact_tick,
            mode if mode.is_panel() && self.page.get() == Page::Agents => snapshot.next_tick,
            _ => None,
        };
        snapshot.next_change.into_iter().chain(tick).min()
    }

    fn demo_active(&self) -> bool {
        matches!(self.preview, Preview::Demo | Preview::Smoke) && self.claude.get().is_none()
    }

    fn notice_source(&self) -> Option<NoticeSource> {
        if let Some(snapshot) = self.claude.get() {
            let front = snapshot.compact?;
            (front.status == ClaudeStatus::Waiting).then_some(NoticeSource::Claude(front.number))
        } else {
            self.sessions.get().priority().map(NoticeSource::Demo)
        }
    }

    fn resting_mode(&self) -> NotchMode {
        if self.farewell.get().is_some() {
            return NotchMode::Mascot;
        }
        if let Some(cell) = &self.dashboard {
            let d = cell.borrow();
            // The tour stays open until it is over.
            if d.tour.is_some() || d.typing.is_some() {
                return d.panel(self.page.get());
            }
            return if d.notice.is_some() && d.paused.is_none() {
                NotchMode::Notice
            } else if d.hud_until().is_some() {
                NotchMode::Hud
            } else {
                d.compact_mode()
            };
        }
        if self.notice_source().is_some() {
            NotchMode::Notice
        } else {
            NotchMode::Compact
        }
    }
    fn panel_mode(&self) -> NotchMode {
        if let Some(cell) = &self.dashboard {
            let d = cell.borrow();
            let wanted = d.panel(self.page.get());
            return if self.tracking_mouse.get() && d.tour.is_none() {
                held_panel(self.mode.get(), wanted, self.pointer_y.get())
            } else {
                wanted
            };
        }
        let empty = !self.demo_active()
            && self.sessions.get().priority().is_none()
            && match self.page.get() {
                Page::Agents => self.claude.get().is_none_or(|snapshot| snapshot.total == 0),
                _ => self
                    .claude
                    .get()
                    .is_none_or(|snapshot| snapshot.waiting == 0),
            };
        if empty {
            NotchMode::ExpandedEmpty
        } else {
            NotchMode::Expanded
        }
    }

    fn change_mode(&self, hwnd: HWND, mode: NotchMode) -> Result<()> {
        // Another song or limit only moves the edges. A click or a hover goes on.
        if !self.hidden.get()
            && self.mode.get() != mode
            && matches!(
                (self.mode.get(), mode),
                (NotchMode::Fitted(_), NotchMode::Fitted(_))
            )
        {
            self.mode.set(mode);
            if self.animate.get() {
                let near = self.tracking_mouse.get() && !self.locked();
                self.steer(|motion| {
                    if near {
                        motion.swell(mode);
                    } else {
                        motion.retarget(mode);
                    }
                });
            } else {
                self.motion.set(NotchMotion::new(mode));
            }
            return self.resize(hwnd).map(drop);
        }
        self.cancel_timer(hwnd);
        // A notice can resize the panel in the middle of a drag.
        if !self.seeking() && !self.volume_adjusting() {
            self.pressed.set(None);
        }
        self.wheel.set(None);
        if !mode.is_panel() {
            self.list_only.set(false);
            self.claude_page.set(0);
            if self.page.get() == Page::All {
                self.page.set(self.before.get());
            }
        } else if !self.mode.get().is_panel() {
            self.inspect_shelf();
        }
        if self.mode.get().is_panel() != mode.is_panel() {
            self.send(Command::Panel(mode.is_panel()));
        }
        if self.hidden.get() {
            self.mode.set(mode);
            self.motion.set(NotchMotion::new(mode));
            return Ok(());
        }
        let previous = self.mode.replace(mode);
        if previous != mode {
            if let Some(cell) = &self.dashboard {
                let mut d = cell.borrow_mut();
                if !mode.is_panel() {
                    d.cancel_motion();
                    d.hover = None;
                    d.restore_front(Instant::now());
                }
                if std::mem::discriminant(&previous) != std::mem::discriminant(&mode) {
                    d.fx.enter(Instant::now(), self.animate.get());
                }
                d.rotation = None;
                d.update(
                    Instant::now(),
                    mode,
                    self.tracking_mouse.get(),
                    self.animate.get(),
                );
            }
            self.stop_cards(hwnd);
            self.watch_system();
            if self.animate.get() {
                self.steer(|motion| motion.retarget(mode));
            } else {
                self.motion.set(NotchMotion::new(mode));
            }
            self.resize(hwnd)?;
            // Stay above other topmost windows whenever the shape changes.
            self.place(hwnd)?;
            self.arm_cards(hwnd);
        }
        // SAFETY: hwnd is the live window on this thread; no rectangle is borrowed.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        self.refresh_idle(hwnd)
    }

    /// Content is laid out for the target shape and never follows the moving edges.
    fn content_left(&self) -> i32 {
        let (width, ..) = notch_dimensions(self.mode.get(), self.dpi.get());
        (canvas_size(self.dpi.get()).0 - width) / 2
    }

    fn content_point(&self, x: i32, y: i32) -> (f32, f32) {
        let dip = 96.0 / self.dpi.get() as f32;
        ((x - self.content_left()) as f32 * dip, y as f32 * dip)
    }

    fn shape(&self) -> NotchShape {
        let pill = self
            .dashboard
            .as_ref()
            .is_some_and(|cell| cell.borrow().pill());
        NotchShape::new(self.motion.get().dimensions_dip(), self.dpi.get(), pill)
    }

    /// Only the region follows the motion. Moving the HWND as well would not be
    /// synchronized with the presented frame, which makes the content shake.
    fn resize(&self, hwnd: HWND) -> Result<bool> {
        let shape = RegionShape::new(self.shape(), self.dpi.get());
        if self.applied_shape.get() == Some(shape) {
            return Ok(false);
        }
        let region = shape.region()?;
        // SAFETY: The HWND is live on this thread. Win32 takes the region only on success.
        unsafe {
            if SetWindowRgn(hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
                return Err(Error::new(E_FAIL, "Could not set the notch region"));
            }
            self.applied_shape.set(Some(shape));
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        Ok(true)
    }

    fn refresh_layout(&self, hwnd: HWND) -> Result<()> {
        self.refresh_display(hwnd)?;
        self.update_visibility(hwnd)?;
        if !self.hidden.get() {
            self.refresh_hover(hwnd, pointer_inside(hwnd));
        }
        Ok(())
    }

    fn refresh_display(&self, hwnd: HWND) -> Result<()> {
        let mut monitor = MONITORINFOEXW::default();
        monitor.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut display = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let (mut dpi, mut dpi_y) = (0, 0);
        // SAFETY: monitorInfo is the first field of the sized MONITORINFOEXW
        // output buffer. Its device name is NUL-terminated on success. Both DPI
        // outputs are live stack integers.
        let hz = unsafe {
            // The notch belongs to the main display, wherever the window was before.
            // Windows always places that display's top-left corner at the origin.
            let handle = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            GetMonitorInfoW(handle, std::ptr::from_mut(&mut monitor).cast()).ok()?;
            // Windows does not send WM_DPICHANGED to this kind of popup when the
            // scale changes, and its window DPI stays stale. Ask the monitor.
            GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y)?;
            if EnumDisplaySettingsW(
                PCWSTR(monitor.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut display,
            )
            .as_bool()
                && display.dmDisplayFrequency > 1
            {
                display.dmDisplayFrequency
            } else {
                FALLBACK_REFRESH_HZ
            }
        };
        self.refresh_hz.set(hz);
        let scale = self
            .dashboard
            .as_ref()
            .map_or(100, |d| d.borrow().config.display.scale);
        let layout_dpi = (dpi.max(96) * scale + 50) / 100;
        self.display_dpi.set(layout_dpi);
        self.dpi.set(if self.dashboard.is_some() {
            // At 100%, the live surface uses 80% of the design grid. Keep offsets in DIP.
            (layout_dpi * 4 + 2) / 5
        } else {
            layout_dpi
        });
        self.send(Command::Artwork((self.dpi.get() * 72 + 48) / 96));
        self.monitor_bounds.set(monitor.monitorInfo.rcMonitor);
        self.applied_shape.set(None);
        self.resize(hwnd)?;
        self.place(hwnd)
    }

    fn place(&self, hwnd: HWND) -> Result<()> {
        let bounds = self.monitor_bounds.get();
        let (width, height) = canvas_size(self.dpi.get());
        let offset = self.dashboard.as_ref().map_or(0, |cell| {
            let d = cell.borrow();
            d.config.display.offset_top + 6 * u32::from(d.pill())
        });
        // SAFETY: The HWND is live on this thread. The region already limits
        // painting and hit testing to the current shape.
        unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                bounds.left + (bounds.right - bounds.left - width) / 2,
                bounds.top + ((offset * self.display_dpi.get() + 48) / 96) as i32,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        }
    }

    /// Time between two frames, while anything moves.
    fn frame_interval(&self) -> Option<Duration> {
        let cap = self.dashboard.as_ref().and_then(|d| {
            let d = d.borrow();
            let cap = d.config.display.frame_cap();
            if d.saving { Some(SAVING_FPS) } else { cap }
        });
        let moves =
            self.motion.get().moving() || self.rotation.get().is_some() || self.live_animation();
        let most = if moves {
            cap.unwrap_or(MAX_MOTION_FPS)
        } else {
            let scene = self.scene_fps()?;
            scene.min(cap.unwrap_or(scene))
        };
        Some(motion_interval(self.refresh_hz.get(), most))
    }

    /// Frames per second of a picture that moves for as long as its page is open.
    fn scene_fps(&self) -> Option<u32> {
        self.dashboard.as_ref()?.borrow().scene_fps()
    }

    fn tick(&self, hwnd: HWND) -> Result<()> {
        let now = Instant::now();
        let mut motion = self.motion.get();
        motion.advance(now.saturating_duration_since(self.motion_time.replace(now)));
        let was_moving = self.motion.replace(motion).moving();
        if !self.resize(hwnd)? && (was_moving || self.scene_fps().is_some()) {
            // Fractional steps still need painting when the binary clip stays the same.
            // SAFETY: Repaint the live window owned by this thread.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        self.live_frame(hwnd, now)?;
        if let Some(rotation) = self.rotation.get() {
            if now.saturating_duration_since(rotation.since).as_millis()
                >= u128::from(CARD_TRANSITION_MS)
            {
                self.rotation.set(None);
                self.arm_cards(hwnd);
            }
            // SAFETY: Repaint the card using the live HWND owned by this thread.
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        // SAFETY: UpdateWindow dispatches any invalidated paint on the owner
        // thread. No renderer or motion state is borrowed across the call.
        unsafe {
            let _ = UpdateWindow(hwnd);
        }
        self.finish_idle_hide(hwnd)?;
        Ok(())
    }

    fn draw(&self, hwnd: HWND) -> Result<()> {
        self.paint_with(hwnd, Renderer::draw)
    }

    fn paint_with(
        &self,
        hwnd: HWND,
        paint: impl FnOnce(&mut Renderer, View<'_>) -> Result<()>,
    ) -> Result<()> {
        if self.render_pending.get() {
            return Ok(());
        }
        match self.draw_once(hwnd, paint) {
            Err(error) if device_lost(&error) => self.defer_render(hwnd),
            result => result,
        }
    }

    fn defer_render(&self, hwnd: HWND) -> Result<()> {
        // SAFETY: This timer belongs to our live HWND and has no callback.
        if unsafe { SetTimer(Some(hwnd), RENDER_TIMER, RENDER_RETRY_MS, None) } == 0 {
            return Err(Error::from_thread());
        }
        self.render_pending.set(true);
        Ok(())
    }

    fn cancel_render_retry(&self, hwnd: HWND) -> bool {
        if !self.render_pending.replace(false) {
            return false;
        }
        // SAFETY: This timer was installed for this live window by its owner thread.
        unsafe {
            let _ = KillTimer(Some(hwnd), RENDER_TIMER);
        }
        true
    }

    fn draw_once(
        &self,
        hwnd: HWND,
        paint: impl FnOnce(&mut Renderer, View<'_>) -> Result<()>,
    ) -> Result<()> {
        let mut renderer = self.renderer.borrow_mut();
        if renderer.is_none() {
            *renderer = Some(Renderer::new(hwnd, self.dpi.get())?);
        }
        let clock = self.clock.borrow();
        let rotation = self.rotation.get().map(|r| {
            (
                r.from,
                r.since
                    .elapsed()
                    .as_millis()
                    .min(u128::from(CARD_TRANSITION_MS)) as u64,
            )
        });
        let now = Instant::now();
        let shape = self.shape();
        let dashboard = self.dashboard.as_ref().map(|cell| cell.borrow());
        let outcome = paint(
            renderer.as_mut().expect("renderer initialized"),
            View {
                shape,
                content_left: self.content_left(),
                dpi: self.dpi.get(),
                mode: self.mode.get(),
                page: self.page.get(),
                sessions: self.sessions.get(),
                list_only: self.list_only.get(),
                demo_active: self.demo_active(),
                demo_limits: self.demo_limits.get(),
                animate: self.animate.get() && dashboard.as_ref().is_none_or(|d| !d.saving),
                claude: self.claude.get(),
                rotation,
                clock: &clock,
                demo_pipe_online: self.demo_pipe_online.get(),
                empty_preview: self.preview == Preview::EmptyPanel,
                dashboard: dashboard.as_deref(),
                down: match self.pressed.get() {
                    Some((Target::Live(action), _)) => Some(action),
                    _ => None,
                },
                moving: self.motion.get().moving(),
                farewell: self.farewell.get(),
                now,
            },
        );
        drop(dashboard);
        if outcome.is_err() {
            *renderer = None;
            self.mark_workload(hwnd, false)?;
        } else if let Some(cell) = &self.dashboard {
            let mut d = cell.borrow_mut();
            let (id, frame) = d.frame(now);
            d.readable = id.filter(|_| frame.text_alpha > 0.0);
            drop(d);
            self.mark_workload(hwnd, renderer.as_ref().is_some_and(Renderer::ring_active))?;
        } else if self.preview == Preview::Demo && self.mode.get() == NotchMode::Compact {
            self.readable
                .set(self.sessions.get().readable_front(rotation));
        }
        outcome
    }

    fn refresh_colors(&self, hwnd: HWND) -> Result<()> {
        let mut renderer = self.renderer.borrow_mut();
        let Some(existing) = renderer.as_mut() else {
            return Ok(());
        };
        match existing.refresh_colors() {
            Ok(true) if !self.hidden.get() => {
                // SAFETY: The next paint uses the new palette on this live HWND.
                unsafe { InvalidateRect(Some(hwnd), None, false).ok() }
            }
            Ok(_) => Ok(()),
            Err(error) if device_lost(&error) => {
                *renderer = None;
                if !self.hidden.get() {
                    self.defer_render(hwnd)?;
                }
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn refresh_clock(&self, hwnd: HWND) {
        if self.hidden.get() {
            return;
        }
        let (clock, next_ms) = Clock::read();
        let changed = *self.clock.borrow() != clock;
        if changed {
            self.clock.replace(clock);
        }
        // SAFETY: Reset the minute timer on this live HWND, with no callback.
        unsafe {
            let _ = SetTimer(Some(hwnd), CLOCK_TIMER, next_ms, None);
            if changed {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
    }

    fn cancel_timer(&self, hwnd: HWND) {
        if let Some(timer) = self.timer.take() {
            // SAFETY: This timer ID was installed for this live HWND on this thread.
            unsafe {
                let _ = KillTimer(Some(hwnd), timer.id);
            }
        }
    }

    /// Whether only a click opens the notch.
    fn locked(&self) -> bool {
        self.dashboard
            .as_ref()
            .is_some_and(|cell| cell.borrow().config.general.locked)
    }

    /// Answer the pointer at once. The panel itself opens after a short stay.
    fn swell(&self, over: bool) {
        let mode = self.mode.get();
        let still = !self.animate.get() || self.hidden.get() || (over && self.locked());
        if still || !mode.is_compact() {
            return;
        }
        self.steer(|motion| {
            if over {
                motion.swell(mode);
            } else {
                motion.retarget(mode);
            }
        });
    }

    /// Change where the shape is heading from where it is now.
    fn steer(&self, aim: impl FnOnce(&mut NotchMotion)) {
        let now = Instant::now();
        let mut motion = self.motion.get();
        motion.advance(now.saturating_duration_since(self.motion_time.replace(now)));
        aim(&mut motion);
        self.motion.set(motion);
    }

    fn start_hover(&self, hwnd: HWND, action: HoverAction, now: Instant) {
        self.cancel_timer(hwnd);
        // A notch that came out on its own watches the pointer itself to go back.
        let returns = action == HoverAction::Close && self.peek.get().showing();
        let locked = action == HoverAction::Open && self.locked();
        if returns || locked || self.menu_open.get() || self.dragging.get() {
            return;
        }
        let id = self.next_timer.get();
        self.next_timer
            .set(if id == IDLE_TIMER - 1 { 1 } else { id + 1 });
        let delay = action.delay_ms();
        // SAFETY: The timeout posts WM_TIMER to this window and has no callback.
        if unsafe { SetTimer(Some(hwnd), id, delay, None) } != 0 {
            self.timer.set(Some(HoverTimer {
                id,
                action,
                due: now + Duration::from_millis(u64::from(delay)),
            }));
        }
    }

    fn refresh_hover(&self, hwnd: HWND, inside: bool) {
        let next =
            if self.hidden.get() || self.preview.fixed() || self.seeking() || self.dragging.get() {
                None
            } else {
                HoverAction::at(self.mode.get(), inside, self.locked())
            };
        if self
            .timer
            .get()
            .is_some_and(|timer| next == Some(timer.action))
        {
            return;
        }
        self.cancel_timer(hwnd);
        // If a layout change moved the open panel away from the pointer, it
        // still needs to close, even if the OS doesn't send a leave message.
        if next == Some(HoverAction::Close) {
            self.start_hover(hwnd, HoverAction::Close, Instant::now());
        }
    }

    fn fire_hover(&self, hwnd: HWND, id: usize, inside: bool, now: Instant) -> Result<()> {
        let Some(timer) = self.timer.get().filter(|timer| timer.id == id) else {
            return Ok(());
        };
        if HoverAction::at(self.mode.get(), inside, self.locked()) != Some(timer.action) {
            self.cancel_timer(hwnd);
            return Ok(());
        }
        if now < timer.due {
            let ms = (timer.due - now).as_nanos().div_ceil(1_000_000) as u32;
            // SAFETY: Reschedule only this window's own timer to reach the same deadline.
            if unsafe { SetTimer(Some(hwnd), id, ms, None) } == 0 {
                self.cancel_timer(hwnd);
            }
            return Ok(());
        }
        let mode = match timer.action {
            HoverAction::Open => self.panel_mode(),
            HoverAction::Close => self.resting_mode(),
        };
        self.change_mode(hwnd, mode)
    }

    fn target(&self, position: LPARAM) -> Option<Target> {
        let raw = position.0;
        let (x, y) = self.content_point(raw as i16 as i32, (raw >> 16) as i16 as i32);
        let mode = self.mode.get();
        if let Some(cell) = &self.dashboard {
            return cell
                .borrow()
                .target(mode, self.page.get(), x, y)
                .map(Target::Live);
        }
        if mode == NotchMode::Compact {
            return Some(Target::Open(
                if x < 246.0 && self.preview != Preview::Claude {
                    Page::Music
                } else {
                    Page::Agents
                },
            ));
        }
        if mode == NotchMode::Notice {
            return self.notice_source().map(Target::Notice);
        }
        if !mode.is_panel() {
            return None;
        }
        if self.demo_active() && over_audio_button(x, y) {
            return Some(Target::Audio);
        }
        if over_notice_banner(x, y)
            && let Some(source) = self.notice_source()
        {
            return Some(Target::Notice(source));
        }
        let footer_top = panel_footer_top(mode);
        if (footer_top..footer_top + 36.0).contains(&y) {
            if self.preview == Preview::Demo
                && self.page.get() == Page::Agents
                && TEST_LIMITS_X.contains(&x)
            {
                return Some(Target::TestLimits);
            }
            if !matches!(self.preview, Preview::Claude | Preview::EmptyPanel)
                && TEST_NOTICE_X.contains(&x)
            {
                return Some(Target::TestNotice);
            }
            for &(tab, _, left, right) in &PANEL_TABS {
                if (left..right).contains(&x) {
                    return Some(Target::Tab(tab));
                }
            }
            if EXIT_PREVIEW_X.contains(&x) {
                return Some(Target::Exit);
            }
            return if self.page.get() == Page::Agents {
                claude_page_at(&self.claude.get()?, x).map(Target::ClaudePage)
            } else {
                None
            };
        }
        if self.page.get() == Page::Agents && self.demo_active() {
            return demo_action_at(self.sessions.get(), self.list_only.get(), x, y)
                .map(|(session, action)| Target::Demo(session, action));
        }
        None
    }

    fn release(&self, hwnd: HWND, position: LPARAM) -> Result<()> {
        if self.seeking() {
            return self.release_seek(hwnd, position);
        }
        if self.volume_adjusting() {
            return self.release_volume(hwnd, position);
        }
        let held = self.holding();
        let Some((target, readable)) = self.pressed.take() else {
            return Ok(());
        };
        if held {
            self.let_go(hwnd);
        }
        // SAFETY: Repaint this live window without the pressed control.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        let released = self.target(position);
        if released != Some(target)
            && !matches!(
                (target, released),
                (
                    Target::Live(Action::Open(_)),
                    Some(Target::Live(Action::Open(_)))
                )
            )
        {
            return Ok(());
        }
        match target {
            Target::Live(action) => self.live_action(hwnd, action),
            Target::Open(page) | Target::Tab(page) => {
                if target == Target::Open(Page::Agents) && self.preview == Preview::Demo {
                    self.list_only.set(readable.is_none());
                    if let Some(session) = readable {
                        let mut sessions = self.sessions.get();
                        sessions.select(session);
                        self.sessions.set(sessions);
                    }
                }
                self.page.set(page);
                self.change_mode(hwnd, self.panel_mode())
            }
            Target::Audio => {
                self.page.set(Page::Music);
                self.change_mode(hwnd, self.panel_mode())
            }
            Target::ClaudePage(page) => {
                self.claude_page.set(page);
                Ok(())
            }
            Target::Notice(_) => {
                self.claude_page.set(0);
                self.page.set(Page::Agents);
                self.change_mode(hwnd, self.panel_mode())
            }
            Target::TestNotice => self.toggle_demo_notice(hwnd),
            Target::TestLimits => {
                self.demo_limits.set(self.demo_limits.get().next());
                // SAFETY: Invalidate only our live window; the selection and queue are unchanged.
                unsafe { InvalidateRect(Some(hwnd), None, false).ok() }
            }
            Target::Exit => {
                // SAFETY: This is the owner thread and no renderer is borrowed.
                unsafe { DestroyWindow(hwnd) }
            }
            Target::Demo(session, action) => {
                let mut sessions = self.sessions.get();
                match action {
                    DemoAction::Select => sessions.select(session),
                    DemoAction::TogglePin => sessions.toggle_pin(session),
                    DemoAction::ToggleRequest => {
                        return self.set_notice(hwnd, session, !sessions.is_waiting(session));
                    }
                }
                self.show_selection(hwnd, sessions);
                Ok(())
            }
        }
    }

    fn show_selection(&self, hwnd: HWND, sessions: DemoSessions) {
        self.sessions.set(sessions);
        self.list_only.set(false);
        // SAFETY: This live HWND belongs to the current thread.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    fn scroll(&self, hwnd: HWND, w: WPARAM, l: LPARAM) {
        if self.pressed.get().is_some() || self.hidden.get() {
            return;
        }
        let mut point = POINT {
            x: l.0 as i16 as i32,
            y: (l.0 >> 16) as i16 as i32,
        };
        // SAFETY: Wheel messages supply screen coordinates. Check the actual window
        // region before converting this local POINT to client pixels.
        unsafe {
            if WindowFromPoint(point) != hwnd || !ScreenToClient(hwnd, &mut point).as_bool() {
                return;
            }
        }
        let (x, y) = self.content_point(point.x, point.y);
        let now = Instant::now();
        let previous = WheelGesture::recent(self.wheel.get(), now);
        if self.dashboard.is_some() {
            if let Err(e) =
                self.live_scroll(hwnd, x, y, -i32::from((w.0 >> 16) as i16), previous, now)
            {
                eprintln!("{e}");
            }
            return;
        }
        let target = match self.mode.get() {
            NotchMode::Compact if self.demo_active() && x >= 246.0 => WheelTarget::Sessions,
            mode if mode.is_panel()
                && self.demo_active()
                && self.page.get() == Page::Agents
                && over_demo_panel_rows(self.sessions.get(), self.list_only.get(), x, y) =>
            {
                WheelTarget::Sessions
            }
            mode if mode.is_panel() && self.page.get() == Page::Agents && over_demo_rows(x, y) => {
                self.claude.get().map_or(WheelTarget::Tabs, |snapshot| {
                    WheelGesture::claude_target(previous, snapshot.last_page())
                })
            }
            mode if mode.is_panel() => WheelTarget::Tabs,
            _ => {
                self.wheel.set(None);
                return;
            }
        };
        let delta = -i32::from((w.0 >> 16) as i16);
        let (mut gesture, steps) = WheelGesture::advance(previous, target, delta, now);
        if target == WheelTarget::ClaudePages
            && let Some(snapshot) = self.claude.get()
        {
            let page = gesture.page(self.claude_page.get(), snapshot.last_page(), steps);
            self.claude_page.set(page);
        }
        self.wheel.set(Some(gesture));
        match target {
            WheelTarget::Sessions if steps != 0 => {
                let mut sessions = self.sessions.get();
                if !sessions.can_rotate() {
                    self.wheel.set(None);
                    return;
                }
                if let Some(session) = self
                    .readable
                    .get()
                    .filter(|_| self.rotation.get().is_some())
                {
                    sessions.select(session);
                }
                if sessions.step(steps) {
                    self.stop_cards(hwnd);
                    self.show_selection(hwnd, sessions);
                    self.arm_cards(hwnd);
                }
            }
            WheelTarget::Tabs if steps % 2 != 0 => {
                self.page.set(match self.page.get() {
                    Page::Agents => Page::Music,
                    _ => Page::Agents,
                });
                // SAFETY: The live panel is owned by the message thread.
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            _ => {}
        }
    }
}

/// Win32 uses this same silhouette for both clip and hit testing, including the
/// small fringe that keeps its binary region clear of the anti-aliased contour.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RegionShape {
    left: i32,
    right: i32,
    bottom: i32,
    radius: i32,
    shoulder: i32,
    pad: i32,
}

impl RegionShape {
    fn new(shape: NotchShape, dpi: u32) -> Self {
        let scale = dpi as f32 / 96.0;
        Self {
            left: (shape.left * scale).floor() as i32,
            right: (shape.right * scale).ceil() as i32,
            bottom: (shape.height * scale).ceil() as i32,
            radius: (shape.radius * scale).floor() as i32,
            shoulder: (shape.shoulder * scale).ceil() as i32,
            pad: NotchShape::clip_padding(dpi),
        }
    }

    fn region(self) -> Result<HRGN> {
        let Self {
            left,
            right,
            bottom,
            radius,
            shoulder,
            pad,
        } = self;
        let curve = 2 * (radius + pad);
        // SAFETY: Every region is created here and deleted, except the one that the caller gets.
        unsafe {
            // Rounded GDI regions omit the last row and column in addition
            // to the usual exclusive right and bottom bounds.
            let shape = CreateRoundRectRgn(
                left - pad,
                -pad,
                right + pad + 1,
                bottom + pad + 1,
                curve,
                curve,
            );
            let mut complete = !shape.is_invalid();
            let mut combine = |part: HRGN, how| {
                complete &= CombineRgn(Some(shape), Some(shape), Some(part), how) != RGN_ERROR;
                let _ = DeleteObject(part.into());
            };
            if shoulder > 0 {
                combine(CreateRectRgn(left - pad, 0, right + pad, radius), RGN_OR);
                combine(
                    CreateRectRgn(
                        left - shoulder - pad,
                        0,
                        right + shoulder + pad,
                        shoulder + pad,
                    ),
                    RGN_OR,
                );
                // Shift the concave cuts out and down rather than shrinking them
                // in place, which would leave thin clickable strips at the ends.
                for x in [left - pad - 2 * shoulder, right + pad] {
                    combine(
                        CreateEllipticRgn(x, pad, x + 2 * shoulder, pad + 2 * shoulder),
                        RGN_DIFF,
                    );
                }
            }
            combine(
                CreateRectRgn(
                    left - shoulder - pad,
                    0,
                    right + shoulder + pad,
                    bottom + pad,
                ),
                RGN_AND,
            );
            if complete {
                Ok(shape)
            } else {
                let _ = DeleteObject(shape.into());
                Err(Error::new(E_FAIL, "Could not create the notch region"))
            }
        }
    }
}

fn device_lost(error: &Error) -> bool {
    matches!(
        error.code(),
        D2DERR_RECREATE_TARGET | DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET
    )
}

/// A shorter page would leave the pointer outside, and the notch would close on a click in its
/// bar. So the panel keeps its height until the pointer is back over the content.
fn held_panel(shown: NotchMode, wanted: NotchMode, y: f32) -> NotchMode {
    let (now, next) = (panel_footer_top(shown), panel_footer_top(wanted));
    if shown.is_panel() && now > next && y >= next - 8.0 {
        NotchMode::Panel((now + 50.0) as u16)
    } else {
        wanted
    }
}

fn pointer_inside(hwnd: HWND) -> bool {
    let mut point = POINT::default();
    // SAFETY: point is valid output storage; WindowFromPoint uses the window region.
    unsafe { GetCursorPos(&mut point).is_ok() && WindowFromPoint(point) == hwnd }
}

fn animations_enabled() -> bool {
    let mut enabled = BOOL(0);
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL into this stack buffer.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && enabled.as_bool()
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Win32 supplies a valid CREATESTRUCTW for WM_NCCREATE, and run
        // passes a Notch whose lifetime covers all messages through destruction.
        unsafe {
            let create = &*(l.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
            return DefWindowProcW(hwnd, message, w, l);
        }
    }
    // SAFETY: Only WM_NCCREATE sets this pointer. It is cleared at WM_NCDESTROY.
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Notch).as_ref() };
    let Some(state) = state else {
        // SAFETY: Forward the unmodified Win32 message to the default procedure.
        return unsafe { DefWindowProcW(hwnd, message, w, l) };
    };

    let outcome = match message {
        REFRESH_VISIBILITY => {
            // Activation can arrive before the foreground app finishes sizing its window. Until
            // the recheck, a window that is dragged along does not ask for a look at each step.
            // SAFETY: This one-shot recheck posts only to the live notch HWND.
            if unsafe { SetTimer(Some(hwnd), VISIBILITY_TIMER, VISIBILITY_SETTLE_MS, None) } == 0 {
                visibility::listen_again();
            }
            state.update_visibility(hwnd)
        }
        runtime::DATA => state.update_live(hwnd, true),
        tray::MESSAGE if state.preview == Preview::Live => state.tray(hwnd, l.0 as u32),
        message if message == state.config_changed => {
            // Settings asks for the tour with the same message.
            if w.0 == 1 {
                state.guide(hwnd)
            } else {
                state.send(Command::Reload);
                Ok(())
            }
        }
        WM_POWERBROADCAST if w.0 == PBT_APMSUSPEND as usize => state.suspend(hwnd),
        WM_POWERBROADCAST
            if w.0 == PBT_APMRESUMEAUTOMATIC as usize
                || (w.0 == PBT_APMRESUMESUSPEND as usize && state.suspended.get()) =>
        {
            state.resume(hwnd)
        }
        WM_POWERBROADCAST if w.0 == PBT_POWERSETTINGCHANGE as usize => {
            // SAFETY: This message supplies a power-setting notification buffer.
            if let Some(off) = unsafe { display_off(l) } {
                state.display_off.set(off);
                state.update_visibility(hwnd)
            } else {
                state.read_battery(hwnd)
            }
        }
        WM_POWERBROADCAST if w.0 == PBT_APMPOWERSTATUSCHANGE as usize => state.read_battery(hwnd),
        WM_HOTKEY if w.0 == live::SHOT_KEY as usize => {
            state.live_action(hwnd, Action::Shot(What::Area))
        }
        message
            if !state.preview.fixed()
                && state
                    .primary
                    .as_ref()
                    .is_some_and(|primary| primary.open_message == message) =>
        {
            state
                .wake(hwnd)
                .and_then(|()| state.change_mode(hwnd, state.panel_mode()))
        }
        WM_CHAR if state.typing() => state.type_unit(hwnd, w.0 as u16),
        WM_KEYDOWN if state.typing() => state.type_key(hwnd, VIRTUAL_KEY(w.0 as u16)),
        WM_KILLFOCUS if state.typing() => {
            state.stop_typing(hwnd);
            state.update_live(hwnd, false)
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: This is WM_PAINT for the owning thread; the same PAINTSTRUCT
            // is used by EndPaint after drawing.
            unsafe {
                BeginPaint(hwnd, &mut paint);
            }
            let result = if state.hidden.get() {
                Ok(())
            } else {
                state.draw(hwnd)
            };
            // SAFETY: Paired with BeginPaint for this HWND above.
            unsafe {
                let _ = EndPaint(hwnd, &paint);
            }
            result
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL
            if state.preview.fixed() =>
        {
            Ok(())
        }
        WM_MOUSEWHEEL => {
            state.scroll(hwnd, w, l);
            Ok(())
        }
        WM_LBUTTONDOWN => {
            state.cancel_timer(hwnd);
            state.wheel.set(None);
            state
                .pressed
                .set(state.target(l).map(|target| (target, state.readable.get())));
            state.press_live(hwnd, l)
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => {
            state.pressed.set(None);
            if let Some(d) = &state.dashboard {
                let mut d = d.borrow_mut();
                d.seek = None;
                d.volume_drag = None;
                d.mix_drag = None;
                d.light_drag = None;
            }
            Ok(())
        }
        WM_MOUSEMOVE if state.starts_drag(l) => state.drag_out(hwnd),
        WM_MOUSEMOVE => {
            let entering = !state.hidden.get() && !state.tracking_mouse.get();
            if entering {
                state.cancel_timer(hwnd);
                let mut event = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: event is writable and describes this live window.
                state
                    .tracking_mouse
                    .set(unsafe { TrackMouseEvent(&mut event) }.is_ok());
                if state.mode.get().is_compact() {
                    if state.tracking_mouse.get() && state.card_deadline.get().is_some() {
                        state.stop_cards(hwnd);
                    }
                    if state.pressed.get().is_none() {
                        state.swell(true);
                        state.start_hover(hwnd, HoverAction::Open, Instant::now());
                    }
                }
            }
            // A notice can also arrive below a pointer that is already there.
            if matches!(state.mode.get(), NotchMode::Notice | NotchMode::Hud)
                && !state.hidden.get()
                && state.timer.get().is_none()
                && state.pressed.get().is_none()
                && !state.preview.fixed()
            {
                state.start_hover(hwnd, HoverAction::Open, Instant::now());
            }
            state.live_pointer(hwnd, l).and_then(|()| {
                if entering {
                    state.update_live(hwnd, false)
                } else {
                    Ok(())
                }
            })
        }
        WM_MOUSELEAVE
            if state.seeking()
                || state.volume_adjusting()
                || state.holding()
                || state.dragging.get() =>
        {
            state.tracking_mouse.set(false);
            Ok(())
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse.set(false);
            state.swell(false);
            if let Some(cell) = &state.dashboard {
                let mut d = cell.borrow_mut();
                d.hover = None;
                d.fx.point_at(None, Instant::now());
                d.fx.reach(false, Instant::now());
            }
            state.pressed.set(None);
            state.wheel.set(None);
            state.cancel_timer(hwnd);
            if !state.hidden.get()
                && state.mode.get().is_panel()
                && state.preview != Preview::EmptyPanel
                && !state.preview.fixed()
            {
                state.start_hover(hwnd, HoverAction::Close, Instant::now());
            } else if state.rotation.get().is_none() {
                state.arm_cards(hwnd);
            }
            state.update_live(hwnd, false)
        }
        WM_TIMER if w.0 == CLOCK_TIMER => {
            state.refresh_clock(hwnd);
            Ok(())
        }
        WM_TIMER if w.0 == PEEK_TIMER => state.poll_top_edge(hwnd),
        WM_TIMER if w.0 == IDLE_TIMER => state.finish_idle(hwnd),
        WM_TIMER if w.0 == VISIBILITY_TIMER => {
            // SAFETY: Stop the recheck before classifying the foreground window.
            unsafe {
                let _ = KillTimer(Some(hwnd), VISIBILITY_TIMER);
            }
            visibility::listen_again();
            state.update_visibility(hwnd)
        }
        WM_TIMER if w.0 == RENDER_TIMER => {
            if state.cancel_render_retry(hwnd) && !state.hidden.get() {
                // Retry once after giving the driver time to recover. If that
                // fails, return the real error rather than running an idle loop.
                state.draw_once(hwnd, Renderer::draw)
            } else {
                Ok(())
            }
        }
        WM_TIMER if w.0 == CARD_TIMER => {
            state.rotate_cards(hwnd);
            Ok(())
        }
        WM_TIMER if state.timer.get().is_some_and(|timer| timer.id == w.0) => {
            state.fire_hover(hwnd, w.0, pointer_inside(hwnd), Instant::now())
        }
        WM_LBUTTONUP => state.release(hwnd, l),
        WM_RBUTTONUP if state.preview == Preview::Live => match state.target(l) {
            Some(Target::Live(Action::Shelf(ShelfAction::Item(id) | ShelfAction::Remove(id)))) => {
                state.shelf_menu(hwnd, id)
            }
            _ => state.menu(hwnd),
        },
        WM_RBUTTONUP if state.preview == Preview::Claude => Ok(()),
        WM_RBUTTONUP => state.toggle_demo_notice(hwnd),
        WM_TIMECHANGE => {
            state.send(Command::ClockChanged);
            state.refresh_clock(hwnd);
            Ok(())
        }
        WM_SYSCOLORCHANGE | WM_THEMECHANGED => state.refresh_colors(hwnd),
        WM_SETTINGCHANGE => {
            state.send(Command::ClockChanged);
            state.refresh_clock(hwnd);
            state
                .refresh_colors(hwnd)
                .and_then(|()| state.set_animations(hwnd, animations_enabled()))
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => state.refresh_layout(hwnd),
        // Explorer also sends this after some primary-display DPI changes.
        message if message == state.taskbar_created => {
            let result = state.refresh_layout(hwnd);
            if state.preview == Preview::Live {
                tray::show(hwnd, state.display_dpi.get());
            }
            result
        }
        WM_DESTROY => {
            if state.preview == Preview::Live {
                tray::remove(hwnd);
                shelf::unregister(hwnd);
            }
            state.watcher.take();
            let _ = state.watch_top_edge(hwnd, false);
            state.cancel_timer(hwnd);
            state.cancel_render_retry(hwnd);
            state.stop_cards(hwnd);
            state.motion.set(NotchMotion::new(state.mode.get()));
            // SAFETY: The main window is being destroyed on its owner thread.
            unsafe {
                let _ = KillTimer(Some(hwnd), CLOCK_TIMER);
                let _ = KillTimer(Some(hwnd), VISIBILITY_TIMER);
                let _ = KillTimer(Some(hwnd), IDLE_TIMER);
                PostQuitMessage(0);
            }
            Ok(())
        }
        WM_NCDESTROY => {
            if let Some(primary) = &state.primary {
                primary.withdraw(hwnd);
            }
            // SAFETY: Clear our pointer before releasing the last window message.
            unsafe {
                if state.preview.benchmark() {
                    let _ = RemovePropW(hwnd, w!("Zenlid.Benchmark"));
                }
                if state.preview.fixed() || state.preview == Preview::Smoke {
                    let _ = RemovePropW(hwnd, IDLE_HIDDEN);
                }
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                return DefWindowProcW(hwnd, message, w, l);
            }
        }
        // SAFETY: Forward unhandled messages to Win32 unchanged.
        _ => return unsafe { DefWindowProcW(hwnd, message, w, l) },
    };
    if let Err(error) = outcome {
        eprintln!("{error}");
        // SAFETY: Signal a fatal platform error on this window's owner thread.
        unsafe {
            PostQuitMessage(1);
        }
    }
    LRESULT(if message == WM_POWERBROADCAST { 1 } else { 0 })
}

pub fn run(preview: Preview) -> Result<()> {
    let smoke = preview == Preview::Smoke;
    let primary = if matches!(
        preview,
        Preview::Smoke | Preview::EmptyPanel | Preview::Music
    ) {
        None
    } else {
        let Some(primary) = Primary::start()? else {
            return Ok(());
        };
        Some(primary)
    };
    // SAFETY: The registered shell message name is a NUL-terminated string.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    // SAFETY: The shared message name is static and NUL-terminated.
    let config_changed = unsafe { RegisterWindowMessageW(w!("Zenlid.Config.Changed")) };
    if taskbar_created == 0 || config_changed == 0 {
        return Err(Error::from_thread());
    }
    let dashboard = if preview == Preview::Live {
        Some(RefCell::new(Dashboard::default()))
    } else if preview.benchmark() {
        Some(RefCell::new(Dashboard::benchmark(
            preview == Preview::BenchmarkWorking,
            preview == Preview::BenchmarkPanel,
        )))
    } else if preview == Preview::Music {
        Some(RefCell::new(Dashboard::music_preview()))
    } else {
        None
    };
    let initial_mode = if preview == Preview::BenchmarkPanel {
        NotchMode::Panel(zenlid_core::MAX_PANEL_HEIGHT)
    } else if preview == Preview::EmptyPanel {
        NotchMode::ExpandedEmpty
    } else if preview == Preview::Music {
        dashboard
            .as_ref()
            .map_or(NotchMode::Compact, |cell| cell.borrow().panel(Page::Music))
    } else if matches!(preview, Preview::Live | Preview::BenchmarkIdle) {
        NotchMode::CompactIdle
    } else {
        NotchMode::Compact
    };
    let state = Notch {
        primary,
        taskbar_created,
        config_changed,
        dashboard,
        watcher: RefCell::new(None),
        display_off: Cell::new(false),
        suspended: Cell::new(false),
        hidden: Cell::new(!smoke),
        idle: Cell::new(false),
        idle_hide_pending: Cell::new(false),
        farewell: Cell::new(None),
        idle_wait: Cell::new(None),
        coverage: Cell::new(Coverage::Clear),
        listening: Cell::new(true),
        peek: Cell::new(Peek::Off),
        auto_notice: Cell::new(None),
        menu_open: Cell::new(false),
        dragging: Cell::new(false),
        unseen: Cell::new(false),
        shortcut: Cell::new(None),
        press_at: Cell::new(POINT::default()),
        last_click: Cell::new(None),
        mode: Cell::new(initial_mode),
        page: Cell::new(if preview == Preview::Music {
            Page::Music
        } else {
            Page::Agents
        }),
        sessions: Cell::new(DemoSessions::default()),
        demo_limits: Cell::new(DemoLimits::Full),
        preview,
        claude: Cell::new((preview == Preview::Claude).then(ClaudeSnapshot::default)),
        pointer_y: Cell::new(0.0),
        before: Cell::new(Page::Agents),
        claude_page: Cell::new(0),
        card_deadline: Cell::new(None),
        rotation: Cell::new(None),
        display_dpi: Cell::new(96),
        dpi: Cell::new(96),
        typed_from: Cell::new(HWND::default()),
        typed_half: Cell::new(0),
        tracking_mouse: Cell::new(false),
        pressed: Cell::new(None),
        readable: Cell::new(None),
        list_only: Cell::new(false),
        wheel: Cell::new(None),
        timer: Cell::new(None),
        next_timer: Cell::new(1),
        renderer: RefCell::new(None),
        render_pending: Cell::new(false),
        clock: RefCell::new(Clock::default()),
        demo_pipe_online: Cell::new(false),
        animate: Cell::new(!smoke && animations_enabled()),
        motion: Cell::new(NotchMotion::new(initial_mode)),
        motion_time: Cell::new(Instant::now()),
        monitor_bounds: Cell::new(RECT::default()),
        refresh_hz: Cell::new(FALLBACK_REFRESH_HZ),
        applied_shape: Cell::new(None),
    };
    // SAFETY: DPI awareness is set before the first window. The Notch stays at
    // this address until the HWND is destroyed, including on the error path.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let window_class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: WINDOW_CLASS,
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&window_class) == 0 {
            return Err(Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            WINDOW_CLASS,
            w!("Zenlid Preview"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            Some(std::ptr::from_ref(&state).cast()),
        )?;
        let result = (|| {
            state.refresh_display(hwnd)?;
            if smoke {
                return test_shapes(hwnd, &state);
            }
            let listener = match preview {
                Preview::EmptyPanel
                | Preview::Live
                | Preview::BenchmarkIdle
                | Preview::BenchmarkWorking
                | Preview::BenchmarkPanel
                | Preview::Music => None,
                Preview::Claude => Some(Listener::start_claude()?),
                _ => Listener::start().ok(),
            };
            state.demo_pipe_online.set(listener.is_some());
            state.watcher.replace(Some(Watcher::new(hwnd)));
            state.update_visibility(hwnd)?;
            if preview == Preview::Live
                && let Some(cell) = &state.dashboard
            {
                let mut d = cell.borrow_mut();
                d.runtime = Some(
                    Runtime::start(hwnd)
                        .map_err(|_| Error::new(E_FAIL, "Could not start background services"))?,
                );
                // Over a maximized window the notch hides but must still hear the player.
                d.send(Command::Visible(state.listening.get()));
                d.send(Command::Artwork((state.dpi.get() * 72 + 48) / 96));
            }
            // The shell can dispatch messages to us here, so no dashboard borrow may be held.
            if preview == Preview::Live {
                tray::show(hwnd, state.display_dpi.get());
                // Everything else still works if another component blocks drag and drop.
                let _ = shelf::register(hwnd);
            }
            if let Some(primary) = &state.primary {
                primary.announce(hwnd)?;
            }
            message_loop(hwnd, &state, listener.as_ref())
        })();
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = DestroyWindow(hwnd);
        }
        if let Some(cell) = state.dashboard
            && let Some(runtime) = cell.into_inner().runtime
        {
            runtime.shutdown();
        }
        result
    }
}

struct FrameTimer(HANDLE);

impl FrameTimer {
    fn new() -> Result<Self> {
        let access = TIMER_MODIFY_STATE.0 | SYNCHRONIZATION_SYNCHRONIZE.0;
        // SAFETY: A private, automatic-reset timer is created with no inherited handle.
        unsafe {
            CreateWaitableTimerExW(
                None,
                PCWSTR::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                access,
            )
            .or_else(|_| CreateWaitableTimerExW(None, PCWSTR::null(), 0, access))
            .map(Self)
        }
    }

    fn arm(&self, delay: Duration) -> Result<()> {
        let due = -((delay.as_nanos() / 100).max(1) as i64);
        // SAFETY: The owned handle is valid and due points to a relative deadline
        // in units of 100 ns. A zero period arms it once without a callback.
        unsafe { SetWaitableTimer(self.0, &due, 0, None, None, false) }
    }
}

impl Drop for FrameTimer {
    fn drop(&mut self) {
        // SAFETY: The handle is private to this object and is no longer used.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn power() -> Option<SYSTEM_POWER_STATUS> {
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: Windows fills the local structure during the call.
    unsafe { GetSystemPowerStatus(&mut power) }.ok()?;
    Some(power)
}

fn on_battery() -> bool {
    power().is_some_and(|power| power.ACLineStatus == 0)
}

fn motion_interval(refresh_hz: u32, most: u32) -> Duration {
    // Use whole refresh periods so the budget does not alternate between one and two refreshes.
    let refreshes = refresh_hz.div_ceil(most);
    Duration::from_secs_f64(f64::from(refreshes) / f64::from(refresh_hz))
}

/// Keep the cadence through minor jitter, but never arm a missed slot.
fn next_frame(planned: Instant, interval: Duration, now: Instant) -> Instant {
    let next = planned + interval;
    if next <= now { now + interval } else { next }
}

fn message_loop(hwnd: HWND, state: &Notch, listener: Option<&Listener>) -> Result<()> {
    let timer = FrameTimer::new()?;
    let mut armed = false;
    let mut last_frame = None;
    let mut message = MSG::default();
    // SAFETY: This is the HWND's owner thread. The wait handle is alive for
    // the entire loop and the stack MSG is valid through Peek and Dispatch.
    unsafe {
        loop {
            if let Some(interval) = state.frame_interval() {
                if !armed {
                    let now = Instant::now();
                    // A shape change draws its first frame when the motion starts.
                    let planned = last_frame.unwrap_or(if state.motion.get().moving() {
                        state.motion_time.get()
                    } else {
                        now
                    });
                    let due = next_frame(planned, interval, now);
                    timer.arm(due.saturating_duration_since(now))?;
                    last_frame = Some(due);
                    armed = true;
                }
            } else {
                if armed {
                    CancelWaitableTimer(timer.0)?;
                    armed = false;
                }
                last_frame = None;
            }
            let mut handles = [HANDLE::default(); 2];
            let listener_index = usize::from(armed);
            if armed {
                handles[0] = timer.0;
            }
            if let Some(listener) = listener {
                handles[listener_index] = listener.ready_handle();
            }
            let count = listener_index + usize::from(listener.is_some());
            let deadline = state.claude_deadline();
            let timeout = deadline.map_or(INFINITE, |at| {
                // Round up so a fractional millisecond never spins the message loop.
                at.saturating_duration_since(Instant::now())
                    .as_nanos()
                    .div_ceil(1_000_000) as u32
            });
            let wake = MsgWaitForMultipleObjectsEx(
                Some(&handles[..count]),
                timeout,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if wake == WAIT_FAILED {
                return Err(Error::from_thread());
            }
            if armed && wake == WAIT_OBJECT_0 {
                armed = false;
                state.tick(hwnd)?;
            }
            if state.dashboard.is_some() && deadline.is_some_and(|at| Instant::now() >= at) {
                state.update_live(hwnd, false)?;
            }
            if let Some(event) = listener
                .filter(|_| {
                    wake.0 == WAIT_OBJECT_0.0 + listener_index as u32
                        || deadline.is_some_and(|at| Instant::now() >= at)
                })
                .and_then(|listener| listener.take_event(state.claude_page.get()))
            {
                match event {
                    Update::Demo(event) => state.set_notice(
                        hwnd,
                        DemoSession::Claude,
                        event == DemoEvent::PermissionRequest,
                    )?,
                    Update::Claude(snapshot) => {
                        state.claude_page.set(snapshot.page);
                        state.claude.set(Some(snapshot));
                        let current = state.mode.get();
                        let target = if current.is_panel() {
                            state.panel_mode()
                        } else {
                            state.resting_mode()
                        };
                        if current != target {
                            state.change_mode(hwnd, target)?;
                        } else if !state.hidden.get() {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
            }
            // Bound each batch so sustained pointer input cannot starve the frame clock.
            for _ in 0..32 {
                if !PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
                if message.message == WM_QUIT {
                    return if message.wParam.0 == 0 {
                        Ok(())
                    } else {
                        Err(Error::new(E_FAIL, "The notch message loop failed"))
                    };
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

fn test_hover(hwnd: HWND, state: &Notch) -> Result<()> {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let timer_id = || {
        state
            .timer
            .get()
            .map(|timer| timer.id)
            .ok_or_else(|| Error::new(E_FAIL, "The hover timer was not installed"))
    };
    let expect = |mode| {
        if state.mode.get() == mode {
            Ok(())
        } else {
            Err(Error::new(
                E_FAIL,
                "The notch changed mode at the wrong time",
            ))
        }
    };

    state.change_mode(hwnd, NotchMode::Compact)?;
    state.start_hover(hwnd, HoverAction::Open, start);
    let cancelled = timer_id()?;
    state.fire_hover(hwnd, cancelled, false, at(199))?;
    state.start_hover(hwnd, HoverAction::Open, start);
    let open = timer_id()?;
    state.fire_hover(hwnd, cancelled, true, at(200))?;
    expect(NotchMode::Compact)?;
    state.refresh_hover(hwnd, true);
    state.fire_hover(hwnd, open, true, at(199))?;
    expect(NotchMode::Compact)?;
    state.fire_hover(hwnd, open, true, at(200))?;
    expect(NotchMode::Expanded)?;

    state.start_hover(hwnd, HoverAction::Close, at(200));
    let cancelled = timer_id()?;
    state.refresh_hover(hwnd, true);
    state.fire_hover(hwnd, cancelled, false, at(600))?;
    expect(NotchMode::Expanded)?;
    state.start_hover(hwnd, HoverAction::Close, at(200));
    let close = timer_id()?;
    state.refresh_hover(hwnd, false);
    state.fire_hover(hwnd, close, false, at(599))?;
    expect(NotchMode::Expanded)?;
    state.fire_hover(hwnd, close, false, at(600))?;
    expect(NotchMode::Compact)?;

    // The same goes for a notch that shows a notice.
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    state.change_mode(hwnd, state.resting_mode())?;
    expect(NotchMode::Notice)?;
    state.start_hover(hwnd, HoverAction::Open, at(600));
    let open = timer_id()?;
    state.fire_hover(hwnd, open, true, at(799))?;
    expect(NotchMode::Notice)?;
    state.fire_hover(hwnd, open, true, at(800))?;
    expect(NotchMode::Expanded)?;
    state.sessions.set(DemoSessions::default());
    state.change_mode(hwnd, NotchMode::Compact)?;

    state.start_hover(hwnd, HoverAction::Open, at(600));
    let (_, height, _) = notch_dimensions(NotchMode::Compact, state.dpi.get());
    let position = LPARAM(((height / 2) << 16 | (state.content_left() + 8)) as isize);
    // SAFETY: Both synthetic mouse messages target the fixture's own HWND.
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(position));
        SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(position));
    }
    expect(NotchMode::Expanded)?;
    if state.page.get() != Page::Music || state.timer.get().is_some() {
        return Err(Error::new(E_FAIL, "A click did not open Music immediately"));
    }
    state.page.set(Page::Agents);
    Ok(())
}

fn test_reduced_motion(hwnd: HWND, state: &Notch) -> Result<()> {
    state.change_mode(hwnd, NotchMode::Compact)?;
    for (frame_ms, expected) in [
        (40, DemoSession::Codex),
        (140, DemoSession::Claude),
        (200, DemoSession::Claude),
    ] {
        state.sessions.set(DemoSessions::default());
        state.set_animations(hwnd, true)?;
        state.draw(hwnd)?;
        let mut sessions = state.sessions.get();
        let from = sessions.rotate().expect("an unpinned demo can rotate");
        state.sessions.set(sessions);
        state.rotation.set(Some(Rotation {
            from,
            since: Instant::now(),
        }));
        state
            .readable
            .set(sessions.readable_front(Some((from, frame_ms))));

        state.set_animations(hwnd, false)?;
        state.rotate_cards(hwnd); // A timer from before the toggle must do nothing.
        state.draw(hwnd)?;
        if state.sessions.get().front() != expected
            || state.rotation.get().is_some()
            || state.card_deadline.get().is_some()
        {
            return Err(Error::new(
                E_FAIL,
                "The reduced-motion card did not stay still",
            ));
        }
    }

    state.set_animations(hwnd, true)?;
    if state.rotation.get().is_some() || state.card_deadline.get().is_none() {
        return Err(Error::new(E_FAIL, "Card dwell did not restart cleanly"));
    }
    state.change_mode(hwnd, NotchMode::Expanded)?;
    let mut motion = state.motion.get();
    motion.advance(Duration::from_millis(120));
    state.motion.set(motion);
    state.resize(hwnd)?;
    state.draw(hwnd)?;
    state.set_animations(hwnd, false)?;
    if state.motion.get().moving()
        || state.motion.get().dimensions(state.dpi.get())
            != notch_dimensions(NotchMode::Expanded, state.dpi.get())
        || state.applied_shape.get() != Some(RegionShape::new(state.shape(), state.dpi.get()))
    {
        return Err(Error::new(E_FAIL, "The panel did not snap to its target"));
    }

    state.set_notice(hwnd, DemoSession::Claude, true)?;
    state.change_mode(hwnd, state.resting_mode())?;
    state.draw(hwnd)?;
    if state.mode.get() != NotchMode::Notice
        || state.sessions.get().priority() != Some(DemoSession::Claude)
    {
        return Err(Error::new(
            E_FAIL,
            "Reduced motion suppressed a pending notice",
        ));
    }
    state.sessions.set(DemoSessions::default());
    Ok(())
}

fn test_demo_interactions(hwnd: HWND, state: &Notch) -> Result<()> {
    let point = |x: i32, y: i32| {
        let dpi = state.dpi.get() as i32;
        let x = state.content_left() + x * dpi / 96;
        LPARAM(((y * dpi / 96) << 16 | x) as isize)
    };
    let click = |x: i32, y: i32| {
        let position = point(x, y);
        // SAFETY: Synthetic mouse messages target only the smoke fixture's HWND.
        unsafe {
            SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(position));
            SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(position));
        }
    };

    state.claude.set(None);
    state.page.set(Page::Agents);
    state.list_only.set(false);
    state.sessions.set(DemoSessions::default());
    state.change_mode(hwnd, NotchMode::Expanded)?;

    // The first compact non-front row is Claude; selecting it promotes its card.
    click(150, 170);
    if state.sessions.get().front() != DemoSession::Claude
        || state.sessions.get().pinned().is_some()
    {
        return Err(Error::new(
            E_FAIL,
            "A compact demo row did not select its agent",
        ));
    }

    // The top of the pin control remains clickable when no banner is shown.
    click(380, 80);
    if state.sessions.get().pinned() != Some(DemoSession::Claude) {
        return Err(Error::new(E_FAIL, "The featured demo card did not pin"));
    }

    // With Claude featured, Codex is the first compact row and can request attention.
    click(460, 170);
    if state.sessions.get().priority() != Some(DemoSession::Codex)
        || state.sessions.get().pinned() != Some(DemoSession::Claude)
    {
        return Err(Error::new(
            E_FAIL,
            "A compact demo row did not request attention over the pinned front",
        ));
    }

    // The banner is passive: opening Agents leaves its request queued.
    click(150, 70);
    if state.page.get() != Page::Agents
        || state.sessions.get().priority() != Some(DemoSession::Codex)
    {
        return Err(Error::new(
            E_FAIL,
            "The demo banner changed its pending request",
        ));
    }

    // Priority restores the original row positions; Codex is again at y=96.
    click(460, 118);
    if state.sessions.get().priority().is_some()
        || state.sessions.get().front() != DemoSession::Claude
        || state.sessions.get().pinned() != Some(DemoSession::Claude)
    {
        return Err(Error::new(
            E_FAIL,
            "Clearing demo attention did not restore the pinned front",
        ));
    }

    state.sessions.set(DemoSessions::default());
    state.list_only.set(false);
    Ok(())
}

fn test_notice_navigation(hwnd: HWND, state: &Notch) -> Result<()> {
    let point = |x: i32, y: i32| {
        let dpi = state.dpi.get() as i32;
        let x = state.content_left() + x * dpi / 96;
        LPARAM(((y * dpi / 96) << 16 | x) as isize)
    };
    let mouse = |message, position| {
        // SAFETY: Synthetic mouse messages go only to the fixture's own window.
        unsafe {
            SendMessageW(
                hwnd,
                message,
                Some(WPARAM(usize::from(message == WM_LBUTTONDOWN))),
                Some(position),
            );
        }
    };
    let press = |message| {
        let (x, y) = if state.mode.get() == NotchMode::Notice {
            (410, 36)
        } else {
            (150, 70)
        };
        mouse(message, point(x, y));
    };
    let audio_click = |release| {
        mouse(WM_LBUTTONDOWN, point(506, 28));
        mouse(WM_LBUTTONUP, release);
    };
    state.page.set(Page::Agents);
    state.change_mode(hwnd, NotchMode::Expanded)?;
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    state.draw(hwnd)?;
    audio_click(point(314, 273));
    if state.page.get() != Page::Agents {
        return Err(Error::new(
            E_FAIL,
            "A drag between two Music controls triggered navigation",
        ));
    }
    audio_click(point(506, 28));
    if state.page.get() != Page::Music
        || state.sessions.get().priority() != Some(DemoSession::Claude)
    {
        return Err(Error::new(
            E_FAIL,
            "Audio shortcut did not preserve the pending notice",
        ));
    }
    press(WM_LBUTTONDOWN);
    state.set_notice(hwnd, DemoSession::Codex, true)?;
    // The new request arrives during a held press. Leaving starts the close
    // deadline; returning cancels it, but must not restore the dragged click.
    // SAFETY: Synthetic input targets this fixture's own HWND.
    unsafe { SendMessageW(hwnd, WM_MOUSELEAVE, None, None) };
    mouse(WM_MOUSEMOVE, point(314, 273));
    mouse(WM_LBUTTONUP, point(314, 273));
    if state.page.get() != Page::Music
        || state.mode.get() != NotchMode::Expanded
        || state.sessions.get().waiting_count() != 2
        || state.timer.get().is_some()
        || state.pressed.get().is_some()
    {
        return Err(Error::new(
            E_FAIL,
            "Returning during a drag changed the page, closed the panel, or retained a stale click",
        ));
    }
    // A fresh click on the still-current banner navigates, but leaves both
    // requests queued for Claude to resolve.
    press(WM_LBUTTONDOWN);
    press(WM_LBUTTONUP);
    if state.page.get() != Page::Agents || state.sessions.get().waiting_count() != 2 {
        return Err(Error::new(
            E_FAIL,
            "A fresh click on the demo banner did not open Agents without changing the queue",
        ));
    }

    state.page.set(Page::Music);
    press(WM_LBUTTONDOWN);
    state.set_notice(hwnd, DemoSession::Claude, false)?;
    press(WM_LBUTTONUP);
    if state.page.get() != Page::Music {
        return Err(Error::new(
            E_FAIL,
            "The click navigated to a different demo request",
        ));
    }
    state.sessions.set(DemoSessions::default());

    let set_claude = |number| {
        let row = zenlid_core::ClaudeRow {
            host: zenlid_core::agents::Host::Claude,
            number,
            status: ClaudeStatus::Waiting,
            elapsed_seconds: None,
            tool: None,
        };
        state.claude.set(Some(ClaudeSnapshot {
            rows: [Some(row), None, None],
            compact: Some(row),
            total: 1,
            waiting: 1,
            ..Default::default()
        }));
    };
    set_claude(1);
    press(WM_LBUTTONDOWN);
    set_claude(2);
    press(WM_LBUTTONUP);
    if state.page.get() != Page::Music {
        return Err(Error::new(
            E_FAIL,
            "The click navigated to a different Claude request",
        ));
    }
    press(WM_LBUTTONDOWN);
    press(WM_LBUTTONUP);
    if state.page.get() != Page::Agents {
        return Err(Error::new(
            E_FAIL,
            "The current Claude banner did not open Agents",
        ));
    }

    audio_click(point(506, 28));
    if state.page.get() != Page::Agents {
        return Err(Error::new(
            E_FAIL,
            "Claude-only preview exposed the demo audio shortcut",
        ));
    }
    state.change_mode(hwnd, NotchMode::Notice)?;
    press(WM_LBUTTONDOWN);
    set_claude(3);
    press(WM_LBUTTONUP);
    if state.mode.get() != NotchMode::Notice {
        return Err(Error::new(
            E_FAIL,
            "The compact notice click followed a different Claude session",
        ));
    }
    press(WM_LBUTTONDOWN);
    press(WM_LBUTTONUP);
    if state.mode.get() != NotchMode::Expanded
        || state.page.get() != Page::Agents
        || state.notice_source() != Some(NoticeSource::Claude(3))
    {
        return Err(Error::new(
            E_FAIL,
            "The review label did not open Agents with the request still pending",
        ));
    }
    state.claude.set(None);
    Ok(())
}

fn test_render_recovery(hwnd: HWND, state: &Notch) -> Result<()> {
    let mut sessions = DemoSessions::default();
    sessions.toggle_pin(DemoSession::Codex);
    state.sessions.set(sessions);
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    state.page.set(Page::Music);
    state.change_mode(hwnd, NotchMode::Expanded)?;
    state.draw(hwnd)?;
    for code in [
        D2DERR_RECREATE_TARGET,
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
    ] {
        state.paint_with(hwnd, |_, _| Err(Error::from_hresult(code)))?;
        state.draw(hwnd)?;
        if !state.render_pending.get() || state.renderer.borrow().is_some() {
            return Err(Error::new(
                E_FAIL,
                "A paint interrupted the device recovery delay",
            ));
        }
        // SAFETY: Deliver the retry message to the fixture's own live window.
        unsafe {
            SendMessageW(hwnd, WM_TIMER, Some(WPARAM(RENDER_TIMER)), None);
        }
        if state.render_pending.get()
            || state.renderer.borrow().is_none()
            || state.mode.get() != NotchMode::Expanded
            || state.page.get() != Page::Music
            || state.sessions.get().pinned() != Some(DemoSession::Codex)
            || state.sessions.get().priority() != Some(DemoSession::Claude)
        {
            return Err(Error::new(
                E_FAIL,
                "Renderer recovery did not preserve the current panel",
            ));
        }
    }

    state.paint_with(hwnd, |_, _| {
        Err(Error::from_hresult(DXGI_ERROR_DEVICE_RESET))
    })?;
    state.apply_visibility(hwnd, true)?;
    if state.render_pending.get() {
        return Err(Error::new(
            E_FAIL,
            "A hidden preview retained its renderer retry",
        ));
    }
    state.apply_visibility(hwnd, false)?;
    if state.renderer.borrow().is_none() || state.render_pending.get() {
        return Err(Error::new(
            E_FAIL,
            "Restoring the preview did not recreate the renderer",
        ));
    }
    state.sessions.set(DemoSessions::default());
    state.page.set(Page::Agents);
    Ok(())
}

fn test_suspend_resume(hwnd: HWND, state: &Notch) -> Result<()> {
    use windows::{Win32::System::SystemServices::GUID_SESSION_DISPLAY_STATUS, core::GUID};

    #[repr(C)]
    struct DisplaySetting {
        kind: GUID,
        bytes: u32,
        status: u32,
    }
    let power = |event, data| {
        // SAFETY: The fixture owns this HWND. DisplaySetting supplies the Win32
        // notification header and payload, valid until SendMessageW returns.
        unsafe { SendMessageW(hwnd, WM_POWERBROADCAST, Some(WPARAM(event as usize)), data) };
    };
    let display = |status| {
        let data = DisplaySetting {
            kind: GUID_SESSION_DISPLAY_STATUS,
            bytes: 4,
            status,
        };
        power(
            PBT_POWERSETTINGCHANGE,
            Some(LPARAM((&raw const data) as isize)),
        );
    };
    let visibility = || {
        // SAFETY: Both queries read this fixture's live HWND.
        unsafe {
            (
                IsWindowVisible(hwnd).as_bool(),
                GetPropW(hwnd, IDLE_HIDDEN).0 as usize,
            )
        }
    };
    let check = |expected| {
        if visibility() == expected {
            Ok(())
        } else {
            Err(Error::new(
                E_FAIL,
                "Wrong preview visibility after a power notification",
            ))
        }
    };

    state.page.set(Page::Music);
    state.change_mode(hwnd, NotchMode::Expanded)?;
    state.set_notice(hwnd, DemoSession::Codex, true)?;
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    power(PBT_APMSUSPEND, None);
    check((false, 4))?;
    display(1);
    check((false, 4))?; // Display updates cannot wake a suspended notch.
    // SAFETY: Simulate the Shell's registered notification on this fixture only.
    unsafe {
        SendMessageW(hwnd, state.taskbar_created, None, None);
    }
    check((false, 4))?;
    display(0);
    state.set_notice(hwnd, DemoSession::Codex, false)?;
    power(PBT_APMRESUMEAUTOMATIC, None);
    check((false, 2))?; // A background wake does not turn the screen on.
    display(1);
    check((true, 0))?;
    power(PBT_APMRESUMESUSPEND, None);
    if state.mode.get() != NotchMode::Notice
        || state.page.get() != Page::Music
        || state.sessions.get().waiting_count() != 1
        || state.sessions.get().priority() != Some(DemoSession::Claude)
    {
        return Err(Error::new(
            E_FAIL,
            "Resume did not preserve the current tab and pending request",
        ));
    }
    state.set_notice(hwnd, DemoSession::Claude, false)?;
    power(PBT_APMSUSPEND, None);
    check((false, 4))?;
    power(PBT_APMRESUMEAUTOMATIC, None);
    check((true, 0))?;
    if state.mode.get() != NotchMode::Compact {
        return Err(Error::new(E_FAIL, "Resume reopened a cleared notice"));
    }
    state.page.set(Page::Agents);
    Ok(())
}

fn test_peek_window(hwnd: HWND, state: &Notch) -> Result<()> {
    state.apply_visibility(hwnd, true)?;
    state.watch_top_edge(hwnd, true)?;
    let now = Instant::now();
    let at = |ms| now + Duration::from_millis(ms);
    let visible = || {
        // SAFETY: This only reads a window owned by the smoke fixture.
        unsafe { IsWindowVisible(hwnd).as_bool() }
    };
    state.advance_peek(hwnd, true, at(0))?;
    state.advance_peek(hwnd, true, at(199))?;
    if visible() {
        return Err(Error::new(
            E_FAIL,
            "Fullscreen reveal did not wait for hover",
        ));
    }
    state.advance_peek(hwnd, true, at(200))?;
    // SAFETY: Only compares the current foreground window to the fixture.
    if !visible() || !state.mode.get().is_panel() || unsafe { GetForegroundWindow() } == hwnd {
        return Err(Error::new(
            E_FAIL,
            "Fullscreen reveal did not open without activation",
        ));
    }
    state.advance_peek(hwnd, false, at(250))?;
    state.advance_peek(hwnd, false, at(649))?;
    if !visible() {
        return Err(Error::new(
            E_FAIL,
            "Fullscreen reveal did not wait before closing",
        ));
    }
    state.advance_peek(hwnd, false, at(650))?;
    if visible() || state.mode.get().is_panel() {
        return Err(Error::new(E_FAIL, "Fullscreen reveal did not hide again"));
    }

    state.apply_suppression(hwnd, Coverage::Maximized)?;
    state.watch_top_edge(hwnd, true)?;
    let animations = state.animate.get();
    state.set_animations(hwnd, true)?;
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    state.peek_notice(hwnd, 1, now)?;
    let mut motion = state.motion.get();
    motion.advance(Duration::from_secs(2));
    state.motion.set(motion);
    state.advance_peek(hwnd, false, at(9_999))?;
    if !visible() {
        return Err(Error::new(
            E_FAIL,
            "Maximized app hid a notice before ten seconds",
        ));
    }
    state.advance_peek(hwnd, false, at(10_000))?;
    state.advance_peek(hwnd, false, at(10_400))?;
    if !visible() || !state.motion.get().moving() {
        return Err(Error::new(
            E_FAIL,
            "Automatic notice skipped the closing spring",
        ));
    }
    let settle = || {
        let mut motion = state.motion.get();
        motion.advance(Duration::from_secs(2));
        state.motion.set(motion);
        state.finish_idle_hide(hwnd)
    };
    settle()?;
    if !visible() || !state.motion.get().tucking() {
        return Err(Error::new(E_FAIL, "Notch vanished without sliding away"));
    }
    settle()?;
    if visible() {
        return Err(Error::new(E_FAIL, "Unattended notice did not hide again"));
    }

    state.peek_notice(hwnd, 2, at(10_401))?;
    if !visible() {
        return Err(Error::new(E_FAIL, "A second notice did not reveal"));
    }
    state.apply_suppression(hwnd, Coverage::Fullscreen)?;
    state.watch_top_edge(hwnd, true)?;
    state.peek_notice(hwnd, 3, at(10_402))?;
    if visible() {
        return Err(Error::new(E_FAIL, "A notice covered a fullscreen app"));
    }
    state.set_notice(hwnd, DemoSession::Claude, false)?;
    state.set_animations(hwnd, animations)?;
    state.apply_suppression(hwnd, Coverage::Clear)
}

fn test_shapes(hwnd: HWND, state: &Notch) -> Result<()> {
    for mode in [
        NotchMode::Compact,
        NotchMode::CompactIdle,
        NotchMode::CompactMinimal,
        NotchMode::Notice,
        NotchMode::Expanded,
        NotchMode::ExpandedEmpty,
    ] {
        let empty = mode == NotchMode::ExpandedEmpty;
        if empty {
            state.page.set(Page::Agents);
            state.claude.set(Some(ClaudeSnapshot::default()));
        }
        state.change_mode(hwnd, mode)?;
        state.draw(hwnd)?;
        if empty {
            state.claude.set(None);
        }
        let clip = RegionShape::new(state.shape(), state.dpi.get());
        // SAFETY: The temporary HRGN is separate from the region owned by Win32.
        // The HWND is still live and GetWindowRgn copies into writable storage.
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.is_invalid() {
                return Err(Error::from_thread());
            }
            let RegionShape {
                left,
                right,
                bottom,
                radius,
                shoulder,
                pad,
            } = clip;
            let center = (left + right) / 2;
            let hit = |x, y| PtInRegion(region, x, y).as_bool();
            let shape_ok = GetWindowRgn(hwnd, region) != RGN_ERROR
                && hit(left - shoulder, 0)
                && hit(right + shoulder - 1, 0)
                && hit(center, bottom)
                && hit(left - 1, radius)
                && hit(right, radius)
                && !hit(left - shoulder - pad - 1, 0)
                && !hit(right + shoulder + pad, 0)
                && !hit(center, bottom + pad)
                && !hit(left - pad, bottom - 1)
                && !hit(right + pad - 1, bottom - 1);
            let _ = DeleteObject(region.into());
            if !shape_ok {
                return Err(Error::new(E_FAIL, "Unexpected window size or region"));
            }
        }
    }
    test_hover(hwnd, state)?;
    test_reduced_motion(hwnd, state)?;
    test_demo_interactions(hwnd, state)?;
    test_notice_navigation(hwnd, state)?;
    test_render_recovery(hwnd, state)?;
    test_peek_window(hwnd, state)?;
    test_suspend_resume(hwnd, state)?;
    state.change_mode(hwnd, NotchMode::Compact)?;
    // Exercise changes of reason while still hidden without turning a monitor off.
    for (coverage, off, expected) in [
        (Coverage::Fullscreen, false, 1),
        (Coverage::Fullscreen, true, 3),
        (Coverage::Clear, true, 2),
    ] {
        state.display_off.set(off);
        state.apply_suppression(hwnd, coverage)?;
        // SAFETY: The fixture reads an integer property from its own live window.
        if unsafe { GetPropW(hwnd, IDLE_HIDDEN) }.0 as usize != expected {
            return Err(Error::new(E_FAIL, "Incorrect preview suppression flags"));
        }
    }
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    // SAFETY: The fixture owns this live HWND.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return Err(Error::new(
            E_FAIL,
            "A notice exposed the suppressed preview",
        ));
    }
    state.display_off.set(false);
    state.apply_suppression(hwnd, Coverage::Clear)?;
    // SAFETY: The fixture checks its own live HWND.
    let restored = unsafe {
        IsWindowVisible(hwnd).as_bool()
            && GetPropW(hwnd, IDLE_HIDDEN).0.is_null()
            && GetForegroundWindow() != hwnd
            && state.motion.get().dimensions(state.dpi.get())
                == notch_dimensions(NotchMode::Notice, state.dpi.get())
            && state.applied_shape.get() == Some(RegionShape::new(state.shape(), state.dpi.get()))
    };
    state.apply_visibility(hwnd, true)?;
    if !restored {
        return Err(Error::new(
            E_FAIL,
            "The withheld notice did not restore without activation",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_stays_below_the_pointer_until_it_is_back_over_the_content() {
        let (tall, short) = (NotchMode::Panel(344), NotchMode::Panel(262));
        // A click in the bar of the tall page, and another one after it.
        assert_eq!(held_panel(tall, short, 312.0), tall);
        assert_eq!(held_panel(tall, NotchMode::ExpandedEmpty, 312.0), tall);
        assert_eq!(held_panel(tall, short, 100.0), short);
        assert_eq!(held_panel(short, tall, 230.0), tall);
        assert_eq!(held_panel(NotchMode::Compact, short, 312.0), short);
        assert_eq!(
            held_panel(NotchMode::ExpandedEmpty, NotchMode::Panel(225), 200.0),
            NotchMode::Panel(234)
        );
    }

    #[test]
    fn a_locked_notch_ignores_the_pointer_but_still_closes() {
        for mode in [NotchMode::Compact, NotchMode::Notice] {
            assert!(HoverAction::at(mode, true, false) == Some(HoverAction::Open));
            assert!(HoverAction::at(mode, true, true).is_none());
        }
        let open = NotchMode::Expanded;
        assert!(HoverAction::at(open, false, true) == Some(HoverAction::Close));
    }

    #[test]
    fn region_clears_fractional_contours_without_filling_transparent_corners() -> Result<()> {
        let mut motion = NotchMotion::new(NotchMode::CompactIdle);
        motion.swell(NotchMode::CompactIdle);
        motion.advance(Duration::from_millis(33));

        for dpi in [77, 120, 144] {
            let scale = dpi as f32 / 96.0;
            for pill in [false, true] {
                let shape = NotchShape::new(motion.dimensions_dip(), dpi, pill);
                let clip = RegionShape::new(shape, dpi);
                let region = clip.region()?;
                let halo = 0.5 + 1.0 / scale;
                let hit = |x: f32, y: f32| {
                    // SAFETY: The temporary region is live until these samples are finished.
                    unsafe {
                        PtInRegion(
                            region,
                            (x * scale).floor() as i32,
                            (y * scale).floor() as i32,
                        )
                        .as_bool()
                    }
                };
                let symmetric_hit = |x, y| hit(x, y) && hit(shape.left + shape.right - x, y);
                let uncovered = (0..=8).find_map(|step| {
                    let (sin, cos) = (step as f32 * std::f32::consts::FRAC_PI_2 / 8.0).sin_cos();
                    let x = shape.left + shape.radius - (shape.radius + halo) * cos;
                    let y = shape.radius - (shape.radius + halo) * sin;
                    if !symmetric_hit(x, shape.height - y) {
                        return Some(("bottom", step, x, shape.height - y));
                    }
                    let (x, y) = if pill {
                        (x, y)
                    } else {
                        let s = shape.shoulder;
                        (shape.left - s + (s - halo) * sin, s - (s - halo) * cos)
                    };
                    (y >= 0.0 && !symmetric_hit(x, y)).then_some(("top", step, x, y))
                });
                let outside_stays_clickable = !hit(shape.left - 1.0, shape.height + 1.0)
                    && !hit(shape.right + 1.0, shape.height + 1.0)
                    && !hit((shape.left + shape.right) / 2.0, shape.height + 6.0)
                    && !hit(shape.left - shape.shoulder - 6.0, 0.0);
                // SAFETY: This test owns the temporary region.
                unsafe {
                    let _ = DeleteObject(region.into());
                }
                assert_eq!(uncovered, None, "contour clipped at {dpi} dpi, pill={pill}");
                assert!(
                    outside_stays_clickable,
                    "transparent surroundings blocked at {dpi} dpi, pill={pill}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn wheel_fractions_only_combine_on_the_same_surface_before_the_gap() {
        let start = Instant::now();
        let (first, steps) = WheelGesture::advance(None, WheelTarget::Sessions, 60, start);
        assert_eq!(steps, 0);
        let finish = |delay, target| {
            let now = start + Duration::from_millis(delay);
            WheelGesture::advance(WheelGesture::recent(Some(first), now), target, 60, now).1
        };
        assert_eq!(finish(249, WheelTarget::Sessions), 1);
        assert_eq!(finish(250, WheelTarget::Sessions), 0);
        assert_eq!(finish(40, WheelTarget::Tabs), 0);
    }

    #[test]
    fn shrinking_list_retains_the_wheel_until_the_gesture_ends() {
        let now = Instant::now();
        let target = WheelGesture::claude_target(None, 1);
        let (gesture, _) = WheelGesture::advance(None, target, 120, now);
        let route = |delay| {
            WheelGesture::claude_target(WheelGesture::recent(Some(gesture), now + delay), 0)
        };
        assert!(route(Duration::from_millis(20)) == WheelTarget::ClaudePages);
        assert!(route(WheelGesture::GAP) == WheelTarget::Tabs);
    }

    #[test]
    fn wheel_overscroll_does_not_swallow_the_first_reverse_step() {
        let now = Instant::now();
        for (page, delta) in [(0, -60), (2, 60)] {
            let target = WheelTarget::ClaudePages;
            let (mut edge, steps) = WheelGesture::advance(None, target, delta, now);
            assert_eq!(edge.page(page, 2, steps), page);
            let (mut reverse, steps) = WheelGesture::advance(Some(edge), target, -2 * delta, now);
            assert_eq!(reverse.page(page, 2, steps), 1);
        }
    }

    #[test]
    fn idle_wake_preserves_retargeted_motion_while_hide_snaps() {
        let mode = NotchMode::Panel(300);
        let mut motion = NotchMotion::new(NotchMode::CompactIdle);
        motion.retarget(mode);

        assert!(motion_after_visibility_change(motion, mode, false).moving());
        assert!(!motion_after_visibility_change(motion, mode, true).moving());
    }

    #[test]
    fn motion_budget_adapts_to_whole_refresh_periods() {
        for (refresh_hz, target_fps) in [
            (30, 30),
            (60, 60),
            (75, 75),
            (100, 100),
            (144, 144),
            (165, 165),
            (240, 240),
            (360, 180),
        ] {
            let interval = motion_interval(refresh_hz, MAX_MOTION_FPS);
            assert!(
                (interval.as_secs_f64() * f64::from(target_fps) - 1.0).abs() < 1e-7,
                "{refresh_hz} Hz: {interval:?}, expected {target_fps} FPS"
            );
        }
    }

    #[test]
    fn late_wakes_keep_the_frame_cadence_and_stalls_do_not_burst() {
        let start = Instant::now();
        let interval = motion_interval(165, MAX_MOTION_FPS);
        let mut due = start;
        for _ in 0..55 {
            let late = due + Duration::from_micros(400);
            due = next_frame(due, interval, late);
        }
        assert_eq!(due, start + interval * 55);
        for delay in [
            interval,
            interval + Duration::from_micros(400),
            Duration::from_millis(200),
        ] {
            let stalled = due + delay;
            let resumed = next_frame(due, interval, stalled);
            assert_eq!(resumed, stalled + interval, "delay: {delay:?}");
            assert_eq!(next_frame(resumed, interval, resumed), resumed + interval);
        }
    }
}
