use std::cell::{Cell, RefCell};
use std::mem::size_of;
use std::time::{Duration, Instant};

use windows::Win32::{
    Foundation::{
        CloseHandle, E_FAIL, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_FAILED,
        WAIT_OBJECT_0, WPARAM,
    },
    Graphics::{Direct2D::Common::D2D_SIZE_U, Gdi::*},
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
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
            SetProcessDpiAwarenessContext,
        },
        Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
        WindowsAndMessaging::*,
    },
};
use windows::core::{BOOL, Error, PCWSTR, Result, w};
use zenlid_core::{
    CARD_TRANSITION_MS, DemoEvent, DemoSession, DemoSessions, NotchMode, NotchMotion,
    notch_dimensions,
};
use zenlid_hook::pipe::Listener;

use crate::{
    clock::Clock,
    instance::{Primary, WINDOW_CLASS},
    render::{Page, Renderer, View, demo_action_at},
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

struct Notch {
    primary: Option<Primary>,
    watcher: RefCell<Option<Watcher>>,
    display_off: Cell<bool>,
    hidden: Cell<bool>,
    mode: Cell<NotchMode>,
    page: Cell<Page>,
    sessions: Cell<DemoSessions>,
    demo_active: bool,
    card_deadline: Cell<Option<Instant>>,
    rotation: Cell<Option<Rotation>>,
    dpi: Cell<u32>,
    tracking_mouse: Cell<bool>,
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
        self.motion.set(NotchMotion::new(self.mode.get()));
        if hidden {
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
        if self.demo_active
            && self.animate.get()
            && !self.hidden.get()
            && self.mode.get() == NotchMode::Compact
            && self.sessions.get().priority().is_none()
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

    fn resting_mode(&self) -> NotchMode {
        if self.sessions.get().priority().is_some() {
            NotchMode::Notice
        } else {
            NotchMode::Compact
        }
    }

    fn change_mode(&self, hwnd: HWND, mode: NotchMode) -> Result<()> {
        self.cancel_timer(hwnd);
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
            self.arm_cards(hwnd);
        }
        // SAFETY: hwnd is the live window on this thread; no rectangle is borrowed.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        Ok(())
    }

    fn resize(&self, hwnd: HWND) -> Result<()> {
        let shape = self.motion.get().dimensions(self.dpi.get());
        if self.applied_shape.get() == Some(shape) {
            return Ok(());
        }
        let (width, height, radius) = shape;
        let bounds = self.monitor_bounds.get();
        let x = bounds.left + (bounds.right - bounds.left - width) / 2;
        // SAFETY: The HWND is live on this thread and each region is either
        // deleted locally or transferred to Win32 on success.
        unsafe {
            let region = CreateRoundRectRgn(0, 0, width, height, 2 * radius, 2 * radius);
            if region.is_invalid() {
                return Err(Error::from_thread());
            }
            let top = CreateRectRgn(0, 0, width, radius);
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
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                bounds.top,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            )?;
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
        // SAFETY: monitorInfo is the first field of the sized MONITORINFOEXW
        // output buffer. Its device name is NUL-terminated on success.
        let hz = unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY),
                std::ptr::from_mut(&mut monitor).cast(),
            )
            .ok()?;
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
        self.monitor_bounds.set(monitor.monitorInfo.rcMonitor);
        self.applied_shape.set(None);
        self.resize(hwnd)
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
        let mut rect = RECT::default();
        // SAFETY: hwnd belongs to the current thread and rect is valid output storage.
        unsafe {
            GetClientRect(hwnd, &mut rect)?;
        }
        let size = D2D_SIZE_U {
            width: rect.right as u32,
            height: rect.bottom as u32,
        };
        let mut renderer = self.renderer.borrow_mut();
        if renderer.is_none() {
            *renderer = Some(Renderer::new(hwnd, size, self.dpi.get())?);
        }
        let clock = self.clock.borrow();
        let outcome = renderer.as_mut().expect("renderer initialized").draw(View {
            size,
            dpi: self.dpi.get(),
            radius: self.motion.get().dimensions(self.dpi.get()).2,
            mode: self.mode.get(),
            page: self.page.get(),
            sessions: self.sessions.get(),
            demo_active: self.demo_active,
            rotation: self.rotation.get().map(|r| {
                (
                    r.from,
                    r.since
                        .elapsed()
                        .as_millis()
                        .min(u128::from(CARD_TRANSITION_MS)) as u64,
                )
            }),
            clock: &clock,
            demo_pipe_online: self.demo_pipe_online.get(),
        });
        if outcome.is_err() {
            *renderer = None;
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

    fn click(&self, hwnd: HWND, position: LPARAM) -> Result<()> {
        let raw = position.0;
        let dip = |value: isize| f32::from(value as i16) * 96.0 / self.dpi.get() as f32;
        let (x, y) = (dip(raw), dip(raw >> 16));
        match self.mode.get() {
            NotchMode::Compact => {
                self.page
                    .set(if x < 246.0 { Page::Music } else { Page::Agents });
                self.change_mode(hwnd, NotchMode::Expanded)
            }
            NotchMode::Notice => {
                self.page.set(Page::Agents);
                self.change_mode(hwnd, NotchMode::Expanded)
            }
            NotchMode::Expanded if (257.0..289.0).contains(&y) => {
                if (18.0..89.0).contains(&x) {
                    self.page.set(Page::Agents);
                } else if (91.0..155.0).contains(&x) {
                    self.page.set(Page::Music);
                } else if (292.0..429.0).contains(&x) {
                    return self.toggle_demo_notice(hwnd);
                } else if (430.0..522.0).contains(&x) {
                    // SAFETY: This is the owner thread and no renderer is borrowed.
                    return unsafe { DestroyWindow(hwnd) };
                }
                self.change_mode(hwnd, NotchMode::Expanded)
            }
            NotchMode::Expanded if self.page.get() == Page::Agents && self.demo_active => {
                if let Some(session) = demo_action_at(x, y) {
                    self.set_notice(hwnd, session, !self.sessions.get().is_waiting(session))
                } else {
                    Ok(())
                }
            }
            NotchMode::Expanded => Ok(()),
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
            if state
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
                    state.start_timer(hwnd, 200);
                }
            }
            Ok(())
        }
        WM_MOUSELEAVE => {
            state.tracking_mouse.set(false);
            state.cancel_timer(hwnd);
            if !state.hidden.get() && state.mode.get() == NotchMode::Expanded {
                state.start_timer(hwnd, 400);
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
        WM_LBUTTONUP => state.click(hwnd, l),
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
                }
                Ok(())
            }
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            let dpi = if message == WM_DPICHANGED {
                (w.0 & 0xffff) as u32
            } else {
                // SAFETY: hwnd is the window receiving the display-change message.
                unsafe { GetDpiForWindow(hwnd) }
            };
            state.dpi.set(dpi.max(96));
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

pub fn run(smoke: bool, idle: bool) -> Result<()> {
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
        demo_active: !idle,
        card_deadline: Cell::new(None),
        rotation: Cell::new(None),
        dpi: Cell::new(96),
        tracking_mouse: Cell::new(false),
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
            state.dpi.set(GetDpiForWindow(hwnd).max(96));
            state.refresh_display(hwnd)?;
            if smoke {
                return test_shapes(hwnd, &state);
            }
            let listener = Listener::start().ok();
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

fn message_loop(hwnd: HWND, state: &Notch, listener: Option<&Listener>) -> Result<()> {
    let timer = FrameTimer::new()?;
    let mut armed = false;
    let mut last_tick = None;
    let mut message = MSG::default();
    // SAFETY: This is the HWND's owner thread. The wait handle is alive for
    // the entire loop and the stack MSG is valid through Peek and Dispatch.
    unsafe {
        loop {
            if state.motion.get().moving() || state.rotation.get().is_some() {
                if !armed {
                    let now = Instant::now();
                    let deadline = last_tick.unwrap_or(now) + state.frame_interval.get();
                    timer.arm(deadline.saturating_duration_since(now))?;
                    armed = true;
                }
            } else {
                if armed {
                    CancelWaitableTimer(timer.0)?;
                    armed = false;
                }
                last_tick = None;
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
            let wake = MsgWaitForMultipleObjectsEx(
                Some(&handles[..count]),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if wake == WAIT_FAILED {
                return Err(Error::from_thread());
            }
            if armed && wake == WAIT_OBJECT_0 {
                armed = false;
                last_tick = Some(Instant::now());
                state.tick(hwnd)?;
            }
            if let Some(event) = listener
                .filter(|_| wake.0 == WAIT_OBJECT_0.0 + listener_index as u32)
                .and_then(Listener::take_event)
            {
                state.set_notice(
                    hwnd,
                    DemoSession::Claude,
                    event == DemoEvent::PermissionRequest,
                )?;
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
            let mut rect = RECT::default();
            let shape_ok = GetWindowRgn(hwnd, region) != RGN_ERROR
                && GetClientRect(hwnd, &mut rect).is_ok()
                && (rect.right, rect.bottom) == (width, height)
                && PtInRegion(region, 0, 0).as_bool()
                && PtInRegion(region, width / 2, height - 2).as_bool()
                && !PtInRegion(region, 0, height - 1).as_bool()
                && !PtInRegion(region, width - 1, height - 1).as_bool();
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
    let (width, height, _) = notch_dimensions(NotchMode::Notice, state.dpi.get());
    let mut rect = RECT::default();
    // SAFETY: The fixture checks its own live HWND and supplies writable rectangle storage.
    let restored = unsafe {
        IsWindowVisible(hwnd).as_bool()
            && GetForegroundWindow() != hwnd
            && GetClientRect(hwnd, &mut rect).is_ok()
            && (rect.right, rect.bottom) == (width, height)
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
