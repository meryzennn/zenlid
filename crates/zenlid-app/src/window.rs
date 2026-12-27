use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::time::{Duration, Instant};

use windows::Win32::{
    Foundation::{
        CloseHandle, E_FAIL, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_FAILED,
        WAIT_OBJECT_0, WPARAM,
    },
    Graphics::Gdi::*,
    System::{
        LibraryLoader::GetModuleHandleW,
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
        Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
        WindowsAndMessaging::*,
    },
};
use windows::core::{BOOL, Error, PCWSTR, Result, w};
use zenlid_core::{
    CARD_TRANSITION_MS, ClaudeSnapshot, DemoEvent, DemoSession, DemoSessions, NotchMode,
    NotchMotion, notch_dimensions,
};
use zenlid_hook::pipe::{Listener, Update};

use crate::{
    clock::Clock,
    instance::{Primary, WINDOW_CLASS},
    render::{
        DemoAction, Page, Renderer, View, canvas_size, claude_page_at, demo_action_at,
        over_demo_rows,
    },
    visibility::{REFRESH_VISIBILITY, Watcher, display_off},
};

const CLOCK_TIMER: usize = usize::MAX;
const CARD_TIMER: usize = usize::MAX - 1;
const CARD_DWELL_MS: u32 = 4_000;

#[derive(Clone, Copy)]
struct Rotation {
    from: DemoSession,
    since: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    Demo,
    Smoke,
    Idle,
    Claude,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Open(Page),
    Notice,
    Tab(Page),
    ClaudePage(u8),
    Demo(DemoSession, DemoAction),
    TestNotice,
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WheelTarget {
    Sessions,
    ClaudePages,
    Tabs,
}

struct Notch {
    primary: Option<Primary>,
    watcher: RefCell<Option<Watcher>>,
    display_off: Cell<bool>,
    hidden: Cell<bool>,
    mode: Cell<NotchMode>,
    page: Cell<Page>,
    sessions: Cell<DemoSessions>,
    preview: Preview,
    claude: Cell<Option<ClaudeSnapshot>>,
    claude_page: Cell<u8>,
    card_deadline: Cell<Option<Instant>>,
    rotation: Cell<Option<Rotation>>,
    dpi: Cell<u32>,
    tracking_mouse: Cell<bool>,
    pressed: Cell<Option<(Target, Option<DemoSession>)>>,
    readable: Cell<Option<DemoSession>>,
    list_only: Cell<bool>,
    wheel: Cell<Option<(WheelTarget, i32)>>,
    timer: Cell<Option<usize>>,
    next_timer: Cell<usize>,
    renderer: RefCell<Option<Renderer>>,
    clock: RefCell<Clock>,
    demo_pipe_online: Cell<bool>,
    animate: Cell<bool>,
    motion: Cell<NotchMotion>,
    motion_time: Cell<Instant>,
    monitor_bounds: Cell<RECT>,
    frame_interval: Cell<Duration>,
    applied_shape: Cell<Option<(i32, i32, i32)>>,
}

impl Notch {
    fn update_visibility(&self, hwnd: HWND) -> Result<()> {
        let fullscreen =
            self.watcher.borrow().as_ref().is_some_and(|watcher| {
                watcher.fullscreen_on_monitor(hwnd, self.monitor_bounds.get())
            });
        self.apply_visibility(hwnd, self.display_off.get() || fullscreen)
    }

    fn apply_visibility(&self, hwnd: HWND, hidden: bool) -> Result<()> {
        if self.hidden.replace(hidden) == hidden {
            return Ok(());
        }
        self.cancel_timer(hwnd);
        self.stop_cards(hwnd);
        self.tracking_mouse.set(false);
        self.pressed.set(None);
        self.wheel.set(None);
        self.motion.set(NotchMotion::new(self.mode.get()));
        if hidden {
            if let Some(renderer) = self.renderer.borrow_mut().as_mut() {
                renderer.hide_ring()?;
            }
            // SAFETY: Hide only our window and cancel its own clock timer.
            unsafe {
                let _ = KillTimer(Some(hwnd), CLOCK_TIMER);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        } else {
            self.resize(hwnd)?;
            self.refresh_clock(hwnd);
            self.draw(hwnd)?;
            // SAFETY: Restore our window without changing desktop activation.
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            self.arm_cards(hwnd);
            if self.mode.get() == NotchMode::Expanded && !pointer_inside(hwnd) {
                self.start_timer(hwnd, 400);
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
        self.pressed.set(None);
        self.wheel.set(None);
        if self.mode.get() == NotchMode::Expanded {
            if !self.hidden.get() {
                // SAFETY: This live HWND belongs to the current thread.
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            Ok(())
        } else {
            self.change_mode(hwnd, self.resting_mode())
        }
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
            NotchMode::Expanded if self.page.get() == Page::Agents => snapshot.next_tick,
            _ => None,
        };
        snapshot.next_change.into_iter().chain(tick).min()
    }

    fn resting_mode(&self) -> NotchMode {
        if self.sessions.get().priority().is_some()
            || self
                .claude
                .get()
                .is_some_and(|snapshot| snapshot.waiting > 0)
        {
            NotchMode::Notice
        } else {
            NotchMode::Compact
        }
    }

    fn change_mode(&self, hwnd: HWND, mode: NotchMode) -> Result<()> {
        self.cancel_timer(hwnd);
        self.pressed.set(None);
        self.wheel.set(None);
        if mode != NotchMode::Expanded {
            self.list_only.set(false);
            self.claude_page.set(0);
        }
        if self.hidden.get() {
            self.mode.set(mode);
            self.motion.set(NotchMotion::new(mode));
            return Ok(());
        }
        if self.mode.replace(mode) != mode {
            self.stop_cards(hwnd);
            if self.animate.get() {
                let now = Instant::now();
                let mut motion = self.motion.get();
                motion.advance(now.saturating_duration_since(self.motion_time.replace(now)));
                motion.retarget(mode);
                self.motion.set(motion);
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
        Ok(())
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

    fn shape_rect(&self) -> RECT {
        let (width, height, _) = self.motion.get().dimensions(self.dpi.get());
        let left = (canvas_size(self.dpi.get()).0 - width) / 2;
        RECT {
            left,
            top: 0,
            right: left + width,
            bottom: height,
        }
    }

    /// Only the region follows the motion. Moving the HWND as well would not be
    /// synchronized with the presented frame, which makes the content shake.
    fn resize(&self, hwnd: HWND) -> Result<()> {
        let shape = self.motion.get().dimensions(self.dpi.get());
        if self.applied_shape.get() == Some(shape) {
            return Ok(());
        }
        let radius = shape.2;
        let RECT {
            left,
            right,
            bottom,
            ..
        } = self.shape_rect();
        // SAFETY: The HWND is live on this thread and each region is either
        // deleted locally or transferred to Win32 on success.
        unsafe {
            // GDI leaves out the last row and column of a rounded region.
            let region = CreateRoundRectRgn(left, 0, right + 1, bottom + 1, 2 * radius, 2 * radius);
            if region.is_invalid() {
                return Err(Error::from_thread());
            }
            let top = CreateRectRgn(left, 0, right, radius);
            let combined = if top.is_invalid() {
                false
            } else {
                let combined =
                    CombineRgn(Some(region), Some(region), Some(top), RGN_OR) != RGN_ERROR;
                let _ = DeleteObject(top.into());
                combined
            };
            if !combined || SetWindowRgn(hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
                return Err(Error::new(E_FAIL, "Could not set the notch region"));
            }
            self.applied_shape.set(Some(shape));
            let _ = InvalidateRect(Some(hwnd), None, false);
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
            let handle = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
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
                60
            }
        };
        self.frame_interval
            .set(Duration::from_secs_f64(1.0 / f64::from(hz)));
        self.dpi.set(dpi.max(96));
        self.monitor_bounds.set(monitor.monitorInfo.rcMonitor);
        self.applied_shape.set(None);
        self.resize(hwnd)?;
        self.place(hwnd)
    }

    fn place(&self, hwnd: HWND) -> Result<()> {
        let bounds = self.monitor_bounds.get();
        let (width, height) = canvas_size(self.dpi.get());
        // SAFETY: The HWND is live on this thread. The region already limits
        // painting and hit testing to the current shape.
        unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                bounds.left + (bounds.right - bounds.left - width) / 2,
                bounds.top,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )
        }
    }

    fn tick(&self, hwnd: HWND) -> Result<()> {
        let now = Instant::now();
        let mut motion = self.motion.get();
        motion.advance(now.saturating_duration_since(self.motion_time.replace(now)));
        self.motion.set(motion);
        self.resize(hwnd)?;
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
        Ok(())
    }

    fn draw(&self, hwnd: HWND) -> Result<()> {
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
        let outcome = renderer.as_mut().expect("renderer initialized").draw(View {
            shape: self.shape_rect(),
            content_left: self.content_left(),
            dpi: self.dpi.get(),
            radius: self.motion.get().dimensions(self.dpi.get()).2,
            mode: self.mode.get(),
            page: self.page.get(),
            sessions: self.sessions.get(),
            list_only: self.list_only.get(),
            demo_active: matches!(self.preview, Preview::Demo | Preview::Smoke),
            animate: self.animate.get(),
            claude: self.claude.get(),
            rotation,
            clock: &clock,
            demo_pipe_online: self.demo_pipe_online.get(),
        });
        if outcome.is_err() {
            *renderer = None;
        } else if self.preview == Preview::Demo && self.mode.get() == NotchMode::Compact {
            self.readable
                .set(self.sessions.get().readable_front(rotation));
        }
        outcome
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
        if let Some(id) = self.timer.take() {
            // SAFETY: This timer ID was installed for this live HWND on this thread.
            unsafe {
                let _ = KillTimer(Some(hwnd), id);
            }
        }
    }

    fn start_timer(&self, hwnd: HWND, milliseconds: u32) {
        self.cancel_timer(hwnd);
        let id = self.next_timer.get();
        self.next_timer
            .set(if id == CARD_TIMER - 1 { 1 } else { id + 1 });
        // SAFETY: The timeout posts WM_TIMER to this window and has no callback.
        if unsafe { SetTimer(Some(hwnd), id, milliseconds, None) } != 0 {
            self.timer.set(Some(id));
        }
    }

    fn target(&self, position: LPARAM) -> Option<Target> {
        let raw = position.0;
        let (x, y) = self.content_point(raw as i16 as i32, (raw >> 16) as i16 as i32);
        match self.mode.get() {
            NotchMode::Compact => Some(Target::Open(
                if x < 246.0 && self.preview != Preview::Claude {
                    Page::Music
                } else {
                    Page::Agents
                },
            )),
            NotchMode::Notice => Some(Target::Notice),
            NotchMode::Expanded
                if (18.0..522.0).contains(&x)
                    && (52.0..88.0).contains(&y)
                    && self.claude.get().is_some_and(|s| s.waiting > 0) =>
            {
                Some(Target::Notice)
            }
            NotchMode::Expanded if (257.0..289.0).contains(&y) => {
                if (18.0..89.0).contains(&x) {
                    Some(Target::Tab(Page::Agents))
                } else if (91.0..155.0).contains(&x) {
                    Some(Target::Tab(Page::Music))
                } else if self.preview != Preview::Claude && (292.0..429.0).contains(&x) {
                    Some(Target::TestNotice)
                } else if (430.0..522.0).contains(&x) {
                    Some(Target::Exit)
                } else if self.page.get() == Page::Agents {
                    claude_page_at(&self.claude.get()?, x).map(Target::ClaudePage)
                } else {
                    None
                }
            }
            NotchMode::Expanded
                if self.page.get() == Page::Agents && self.preview == Preview::Demo =>
            {
                demo_action_at(x, y).map(|(session, action)| Target::Demo(session, action))
            }
            NotchMode::Expanded => None,
        }
    }

    fn release(&self, hwnd: HWND, position: LPARAM) -> Result<()> {
        let Some((target, readable)) = self.pressed.take() else {
            return Ok(());
        };
        if self.target(position) != Some(target) {
            return Ok(());
        }
        match target {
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
                self.change_mode(hwnd, NotchMode::Expanded)
            }
            Target::ClaudePage(page) => {
                self.claude_page.set(page);
                Ok(())
            }
            Target::Notice => {
                self.claude_page.set(0);
                self.page.set(Page::Agents);
                self.change_mode(hwnd, NotchMode::Expanded)
            }
            Target::TestNotice => self.toggle_demo_notice(hwnd),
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
        let target = match self.mode.get() {
            NotchMode::Compact if self.preview == Preview::Demo && x >= 246.0 => {
                WheelTarget::Sessions
            }
            NotchMode::Expanded
                if self.preview == Preview::Demo
                    && self.page.get() == Page::Agents
                    && over_demo_rows(x, y) =>
            {
                WheelTarget::Sessions
            }
            NotchMode::Expanded
                if self.page.get() == Page::Agents
                    && self.claude.get().is_some_and(|s| s.last_page() > 0)
                    && over_demo_rows(x, y) =>
            {
                WheelTarget::ClaudePages
            }
            NotchMode::Expanded => WheelTarget::Tabs,
            _ => return,
        };
        let remainder = self
            .wheel
            .get()
            .filter(|(last, _)| *last == target)
            .map_or(0, |(_, d)| d);
        let delta = remainder - (w.0 >> 16) as i16 as i32;
        let unit = WHEEL_DELTA as i32;
        self.wheel.set(Some((target, delta % unit)));
        let steps = delta / unit;
        if steps == 0 {
            return;
        }
        match target {
            WheelTarget::Sessions => {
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
            WheelTarget::ClaudePages => {
                if let Some(snapshot) = self.claude.get() {
                    let page = i32::from(self.claude_page.get()) + steps;
                    self.claude_page
                        .set(page.clamp(0, i32::from(snapshot.last_page())) as u8);
                }
            }
            WheelTarget::Tabs if steps % 2 != 0 => {
                self.page.set(match self.page.get() {
                    Page::Agents => Page::Music,
                    Page::Music => Page::Agents,
                });
                // SAFETY: The live panel is owned by the message thread.
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            WheelTarget::Tabs => {}
        }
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
        REFRESH_VISIBILITY => state.update_visibility(hwnd),
        WM_POWERBROADCAST if w.0 == PBT_POWERSETTINGCHANGE as usize => {
            // SAFETY: This message supplies a power-setting notification buffer.
            if let Some(off) = unsafe { display_off(l) } {
                state.display_off.set(off);
                state.update_visibility(hwnd)
            } else {
                Ok(())
            }
        }
        message
            if state.preview != Preview::Idle
                && state
                    .primary
                    .as_ref()
                    .is_some_and(|primary| primary.open_message == message) =>
        {
            state.change_mode(hwnd, NotchMode::Expanded)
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
            if !state.hidden.get() && state.draw(hwnd).is_err() {
                let _ = state.draw(hwnd);
            }
            // SAFETY: Paired with BeginPaint for this HWND above.
            unsafe {
                let _ = EndPaint(hwnd, &paint);
            }
            Ok(())
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP | WM_MOUSEWHEEL
            if state.preview == Preview::Idle =>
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
            Ok(())
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => {
            state.pressed.set(None);
            Ok(())
        }
        WM_MOUSEMOVE => {
            if !state.hidden.get() && !state.tracking_mouse.get() {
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
                if state.mode.get() == NotchMode::Compact {
                    if state.tracking_mouse.get() && state.card_deadline.get().is_some() {
                        state.stop_cards(hwnd);
                    }
                    if state.pressed.get().is_none() {
                        state.start_timer(hwnd, 200);
                    }
                }
            }
            Ok(())
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse.set(false);
            state.pressed.set(None);
            state.wheel.set(None);
            state.cancel_timer(hwnd);
            if !state.hidden.get() && state.mode.get() == NotchMode::Expanded {
                state.start_timer(hwnd, 400);
            } else if state.rotation.get().is_none() {
                state.arm_cards(hwnd);
            }
            Ok(())
        }
        WM_TIMER if w.0 == CLOCK_TIMER => {
            state.refresh_clock(hwnd);
            Ok(())
        }
        WM_TIMER if w.0 == CARD_TIMER => {
            state.rotate_cards(hwnd);
            Ok(())
        }
        WM_TIMER if state.timer.get() == Some(w.0) => {
            state.cancel_timer(hwnd);
            match (state.mode.get(), pointer_inside(hwnd)) {
                (NotchMode::Compact, true) => state.change_mode(hwnd, NotchMode::Expanded),
                (NotchMode::Expanded, false) => state.change_mode(hwnd, state.resting_mode()),
                _ => Ok(()),
            }
        }
        WM_LBUTTONUP => state.release(hwnd, l),
        WM_RBUTTONUP if state.preview == Preview::Claude => Ok(()),
        WM_RBUTTONUP => state.toggle_demo_notice(hwnd),
        WM_TIMECHANGE => {
            state.refresh_clock(hwnd);
            Ok(())
        }
        WM_SETTINGCHANGE => {
            state.refresh_clock(hwnd);
            let enabled = animations_enabled();
            let was_enabled = state.animate.replace(enabled);
            if was_enabled && !enabled {
                state.stop_cards(hwnd);
                state.motion.set(NotchMotion::new(state.mode.get()));
                let outcome = state.resize(hwnd);
                // SAFETY: Clearing a card frame may require repaint even if the shape is unchanged.
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                outcome
            } else {
                if enabled && !was_enabled {
                    state.arm_cards(hwnd);
                    // SAFETY: Rebuild the activity visual on this live window's next paint.
                    unsafe {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                Ok(())
            }
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            state.cancel_timer(hwnd);
            let outcome = state
                .refresh_display(hwnd)
                .and_then(|()| state.update_visibility(hwnd));
            if !state.hidden.get()
                && state.mode.get() == NotchMode::Expanded
                && !pointer_inside(hwnd)
            {
                state.start_timer(hwnd, 400);
            }
            outcome
        }
        WM_DESTROY => {
            state.watcher.take();
            state.cancel_timer(hwnd);
            state.stop_cards(hwnd);
            state.motion.set(NotchMotion::new(state.mode.get()));
            // SAFETY: The main window is being destroyed on its owner thread.
            unsafe {
                let _ = KillTimer(Some(hwnd), CLOCK_TIMER);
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
    let primary = if smoke {
        None
    } else {
        let Some(primary) = Primary::start()? else {
            return Ok(());
        };
        Some(primary)
    };
    let state = Notch {
        primary,
        watcher: RefCell::new(None),
        display_off: Cell::new(false),
        hidden: Cell::new(!smoke),
        mode: Cell::new(NotchMode::Compact),
        page: Cell::new(Page::Agents),
        sessions: Cell::new(DemoSessions::default()),
        preview,
        claude: Cell::new((preview == Preview::Claude).then(ClaudeSnapshot::default)),
        claude_page: Cell::new(0),
        card_deadline: Cell::new(None),
        rotation: Cell::new(None),
        dpi: Cell::new(96),
        tracking_mouse: Cell::new(false),
        pressed: Cell::new(None),
        readable: Cell::new(None),
        list_only: Cell::new(false),
        wheel: Cell::new(None),
        timer: Cell::new(None),
        next_timer: Cell::new(1),
        renderer: RefCell::new(None),
        clock: RefCell::new(Clock::default()),
        demo_pipe_online: Cell::new(false),
        animate: Cell::new(!smoke && animations_enabled()),
        motion: Cell::new(NotchMotion::new(NotchMode::Compact)),
        motion_time: Cell::new(Instant::now()),
        monitor_bounds: Cell::new(RECT::default()),
        frame_interval: Cell::new(Duration::from_millis(17)),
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
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY),
            &mut monitor,
        )
        .ok()?;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            WINDOW_CLASS,
            w!("Zenlid Preview"),
            WS_POPUP,
            monitor.rcMonitor.left,
            monitor.rcMonitor.top,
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
            let listener = if preview == Preview::Claude {
                Some(Listener::start_claude()?)
            } else {
                Listener::start().ok()
            };
            state.demo_pipe_online.set(listener.is_some());
            state.watcher.replace(Some(Watcher::new(hwnd)));
            state.update_visibility(hwnd)?;
            if let Some(primary) = &state.primary {
                primary.announce(hwnd)?;
            }
            message_loop(hwnd, &state, listener.as_ref())
        })();
        if IsWindow(Some(hwnd)).as_bool() {
            let _ = DestroyWindow(hwnd);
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

/// Step from the planned time so late wakes do not add up to missed refreshes.
/// After a stall longer than one interval, resume now instead of catching up.
fn next_frame(planned: Instant, interval: Duration, now: Instant) -> Instant {
    let next = planned + interval;
    if now > next + interval { now } else { next }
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
            if state.motion.get().moving() || state.rotation.get().is_some() {
                if !armed {
                    let now = Instant::now();
                    // A shape change draws its first frame when the motion starts.
                    let planned = last_frame.unwrap_or(if state.motion.get().moving() {
                        state.motion_time.get()
                    } else {
                        now
                    });
                    let due = next_frame(planned, state.frame_interval.get(), now);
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
                        let target = state.resting_mode();
                        if state.mode.get() != NotchMode::Expanded && state.mode.get() != target {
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

fn test_shapes(hwnd: HWND, state: &Notch) -> Result<()> {
    for mode in [NotchMode::Compact, NotchMode::Notice, NotchMode::Expanded] {
        state.change_mode(hwnd, mode)?;
        state.draw(hwnd)?;
        let (width, height, _) = notch_dimensions(mode, state.dpi.get());
        // SAFETY: The temporary HRGN is separate from the region owned by Win32.
        // The HWND is still live and GetWindowRgn copies into writable storage.
        unsafe {
            let region = CreateRectRgn(0, 0, 0, 0);
            if region.is_invalid() {
                return Err(Error::from_thread());
            }
            let left = state.content_left();
            let hit = |x, y| PtInRegion(region, left + x, y).as_bool();
            let shape_ok = GetWindowRgn(hwnd, region) != RGN_ERROR
                && hit(0, 0)
                && hit(width - 1, 0)
                && hit(width / 2, height - 1)
                && !hit(-1, 0)
                && !hit(width, 0)
                && !hit(width / 2, height)
                && !hit(0, height - 1)
                && !hit(width - 1, height - 1);
            let _ = DeleteObject(region.into());
            if !shape_ok {
                return Err(Error::new(E_FAIL, "Unexpected window size or region"));
            }
        }
    }
    state.change_mode(hwnd, NotchMode::Compact)?;
    state.apply_visibility(hwnd, true)?;
    state.set_notice(hwnd, DemoSession::Claude, true)?;
    // SAFETY: The fixture owns this live HWND.
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return Err(Error::new(
            E_FAIL,
            "A notice exposed the suppressed preview",
        ));
    }
    state.apply_visibility(hwnd, false)?;
    // SAFETY: The fixture checks its own live HWND.
    let restored = unsafe {
        IsWindowVisible(hwnd).as_bool()
            && GetForegroundWindow() != hwnd
            && state.applied_shape.get()
                == Some(notch_dimensions(NotchMode::Notice, state.dpi.get()))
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
    fn late_wakes_keep_the_refresh_grid_and_stalls_do_not_burst() {
        let start = Instant::now();
        let interval = Duration::from_micros(6_060);
        let mut due = start;
        for _ in 0..165 {
            let late = due + Duration::from_micros(400);
            due = next_frame(due, interval, late);
        }
        assert_eq!(due, start + interval * 165);
        let stalled = due + Duration::from_millis(200);
        assert_eq!(next_frame(due, interval, stalled), stalled);
        assert_eq!(next_frame(stalled, interval, stalled), stalled + interval);
    }
}
