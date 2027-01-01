use super::*;
use zenlid_core::NOTICE_LIFETIME;

pub(super) const PEEK_TIMER: usize = usize::MAX - 3;
pub(super) const IDLE_TIMER: usize = usize::MAX - 5;
const SAMPLE_MS: u32 = 50;
/// How long the notch stays after an app covers the screen, before it slides away.
pub(super) const LINGER: Duration = Duration::from_millis(1200);
/// The same with the mascot, which takes its own time.
pub(super) const LINGER_BRIEFLY: Duration = Duration::from_millis(500);
/// From the mascot's arrival until it is asleep and the notch slides away.
const FAREWELL: Duration = Duration::from_millis(1600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Peek {
    Off,
    Hidden(Option<Instant>),
    Showing(Option<Instant>),
    Auto(Instant),
    AutoClosing(Instant),
    /// Still on screen after an app covered it or it went idle, until this moment.
    Leaving(Instant),
}

impl Peek {
    pub(super) fn showing(self) -> bool {
        matches!(
            self,
            Self::Showing(_) | Self::Auto(_) | Self::AutoClosing(_) | Self::Leaving(_)
        )
    }

    pub(super) fn automatic(self) -> bool {
        matches!(self, Self::Auto(_) | Self::AutoClosing(_))
    }

    fn sample(self, inside: bool, now: Instant) -> Self {
        let elapsed = |since: Instant, action: HoverAction| {
            now.saturating_duration_since(since) >= Duration::from_millis(action.delay_ms().into())
        };
        match (self, inside) {
            (Self::Off, _) => Self::Off,
            (Self::Hidden(_), false) => Self::Hidden(None),
            (Self::Hidden(Some(since)), true) if elapsed(since, HoverAction::Open) => {
                Self::Showing(None)
            }
            (Self::Hidden(since), true) => Self::Hidden(since.or(Some(now))),
            (Self::Showing(_), true) => Self::Showing(None),
            (Self::Showing(Some(since)), false) if elapsed(since, HoverAction::Close) => {
                Self::Hidden(None)
            }
            (Self::Showing(since), false) => Self::Showing(since.or(Some(now))),
            (Self::Auto(_) | Self::AutoClosing(_) | Self::Leaving(_), true) => Self::Showing(None),
            (Self::Leaving(until), false) if now >= until => Self::Hidden(None),
            (Self::Leaving(until), false) => Self::Leaving(until),
            (Self::Auto(until), false) if now >= until => Self::AutoClosing(now),
            (Self::Auto(until), false) => Self::Auto(until),
            (Self::AutoClosing(since), false) if elapsed(since, HoverAction::Close) => {
                Self::Hidden(None)
            }
            (Self::AutoClosing(since), false) => Self::AutoClosing(since),
        }
    }
}

/// Where the pointer is, unless a game has hidden it to steer with the mouse.
fn visible_pointer() -> Option<POINT> {
    let mut info = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: The structure states its own size and outlives the call.
    unsafe { GetCursorInfo(&mut info) }.ok()?;
    (info.flags == CURSOR_SHOWING).then_some(info.ptScreenPos)
}

fn at_top_edge(bounds: RECT, point: POINT, width: i32, depth: i32) -> bool {
    let left = bounds.left + (bounds.right - bounds.left - width) / 2;
    (left..left + width).contains(&point.x) && (bounds.top..bounds.top + depth).contains(&point.y)
}

impl Notch {
    pub(super) fn watch_top_edge(&self, hwnd: HWND, enabled: bool) -> Result<()> {
        if enabled == (self.peek.get() != Peek::Off) {
            return Ok(());
        }
        // SAFETY: This timer belongs to the live notch window on its owner thread.
        unsafe {
            if enabled {
                if SetTimer(Some(hwnd), PEEK_TIMER, SAMPLE_MS, None) == 0 {
                    return Err(Error::from_thread());
                }
                self.peek.set(Peek::Hidden(None));
            } else {
                self.peek.set(Peek::Off);
                let _ = KillTimer(Some(hwnd), PEEK_TIMER);
            }
        }
        Ok(())
    }

    pub(super) fn poll_top_edge(&self, hwnd: HWND) -> Result<()> {
        let peek = self.peek.get();
        if peek == Peek::Off {
            return Ok(());
        }
        let (width, ..) = notch_dimensions(NotchMode::CompactIdle, self.dpi.get());
        let depth = ((4 * self.display_dpi.get() + 48) / 96) as i32;
        let inside = visible_pointer().is_some_and(|point| {
            at_top_edge(self.monitor_bounds.get(), point, width, depth)
                // SAFETY: The returned window is only compared.
                || (peek.showing() && unsafe { WindowFromPoint(point) } == hwnd)
        });
        let occupied = peek.showing()
            && (self.seeking()
                || self.volume_adjusting()
                || self.menu_open.get()
                || self.dragging.get()
                || self.typing()
                || self.holding());
        // A locked notch neither comes out nor stays for the pointer, unless a click opened it.
        let open = !self.hidden.get() && self.mode.get().is_panel();
        let inside = inside && (open || !self.locked());
        self.advance_peek(hwnd, inside || occupied, Instant::now())
    }

    pub(super) fn advance_peek(&self, hwnd: HWND, inside: bool, now: Instant) -> Result<()> {
        let previous = self.peek.get();
        let next = previous.sample(inside, now);
        self.peek.set(next);
        match (previous.showing(), next.showing()) {
            (false, true) => {
                self.idle_hide_pending.set(false);
                self.farewell.set(None);
                self.reveal(hwnd, self.panel_mode())
            }
            (true, false) => {
                let waves = matches!(previous, Peek::Leaving(_)) && self.waves();
                let resting = if waves {
                    self.farewell.set(Some(now));
                    NotchMode::Mascot
                } else if matches!(previous, Peek::AutoClosing(_) | Peek::Leaving(_)) {
                    self.concealed_mode()
                } else {
                    self.resting_mode()
                };
                // Keep an idle or covered notch visible through its closing spring.
                if should_animate_hidden_close(
                    self.idle.get(),
                    self.coverage.get() != Coverage::Clear,
                    self.animate.get(),
                ) {
                    self.idle_hide_pending.set(true);
                    let same_mode = self.mode.get() == resting;
                    self.change_mode(hwnd, resting)?;
                    if same_mode {
                        self.steer(|motion| motion.retarget(resting));
                    }
                    self.finish_idle_hide(hwnd)
                } else {
                    self.idle_hide_pending.set(false);
                    self.apply_visibility(hwnd, true)?;
                    self.change_mode(hwnd, resting)
                }
            }
            _ => Ok(()),
        }
    }

    fn reveal(&self, hwnd: HWND, mode: NotchMode) -> Result<()> {
        self.change_mode(hwnd, mode)?;
        if self.animate.get() {
            if self.hidden.get() {
                self.motion.set(NotchMotion::emerge(self.concealed_mode()));
                self.motion_time.set(Instant::now());
            }
            self.steer(|motion| motion.retarget(mode));
        }
        // A topmost fullscreen window may have moved above us while we were hidden.
        self.place(hwnd)?;
        self.apply_visibility(hwnd, false)
    }

    fn concealed_mode(&self) -> NotchMode {
        self.dashboard
            .as_ref()
            .map_or(NotchMode::Compact, |cell| cell.borrow().compact_mode())
    }

    /// Brings a hidden notch out to show the volume or Caps Lock.
    pub(super) fn peek_hud(&self, hwnd: HWND, until: Instant) -> Result<()> {
        let peek = self.peek.get();
        let until = match peek {
            Peek::Auto(notice) => notice.max(until),
            Peek::AutoClosing(_) | Peek::Leaving(_) => until,
            Peek::Hidden(_) if self.hidden.get() => until,
            _ => return Ok(()),
        };
        if self.notices_blocked() {
            return Ok(());
        }
        self.peek.set(Peek::Auto(until));
        if self.hidden.get() {
            self.reveal(hwnd, self.resting_mode())?;
        }
        Ok(())
    }

    pub(super) fn peek_notice(&self, hwnd: HWND, id: u64, now: Instant) -> Result<()> {
        let peek = self.peek.get();
        if self.notices_blocked()
            || peek == Peek::Off
            || self.auto_notice.get() == Some(id)
            || !(self.hidden.get() || peek.automatic() || matches!(peek, Peek::Leaving(_)))
        {
            return Ok(());
        }
        self.auto_notice.set(Some(id));
        self.peek.set(Peek::Auto(now + NOTICE_LIFETIME));
        if self.hidden.get() {
            self.reveal(hwnd, self.resting_mode())?;
        }
        Ok(())
    }
}

fn should_animate_hidden_close(idle: bool, covered: bool, animations: bool) -> bool {
    animations && (idle || covered)
}

impl Notch {
    /// Whether the mascot comes up before the notch hides.
    pub(super) fn waves(&self) -> bool {
        self.preview == Preview::Live
            && self.animate.get()
            && self
                .dashboard
                .as_ref()
                .is_some_and(|cell| cell.borrow().config.display.mascot)
    }

    /// Once the closed notch is at rest, slide it into the screen edge and then hide it.
    pub(super) fn finish_idle_hide(&self, hwnd: HWND) -> Result<()> {
        if !self.idle_hide_pending.get() {
            return Ok(());
        }
        let motion = self.motion.get();
        if self
            .farewell
            .get()
            .is_some_and(|start| start.elapsed() < FAREWELL)
        {
            return Ok(());
        }
        if motion.tucked() {
            self.idle_hide_pending.set(false);
            self.apply_visibility(hwnd, true)?;
            if self.farewell.take().is_some() {
                self.change_mode(hwnd, self.concealed_mode())?;
            }
        } else if !motion.moving() {
            self.steer(NotchMotion::tuck);
        }
        Ok(())
    }

    /// Start, restart or stop the idle countdown, and wake a hidden notch on new activity.
    pub(super) fn refresh_idle(&self, hwnd: HWND) -> Result<()> {
        if self.preview != Preview::Live {
            return Ok(());
        }
        let delay = self.idle_delay();
        if self.idle.get() {
            if delay.is_none() {
                if self.peek.get().showing()
                    || self.dashboard.as_ref().is_some_and(|cell| {
                        let d = cell.borrow();
                        d.notice.is_some() && d.paused.is_none()
                    })
                {
                    return Ok(());
                }
                return self.wake(hwnd);
            }
            return Ok(());
        }
        let delay = delay.filter(|_| !self.in_use());
        if self.idle_wait.replace(delay) == delay {
            return Ok(());
        }
        // SAFETY: This timer belongs to the live notch window on its owner thread.
        unsafe {
            if let Some(delay) = delay {
                if SetTimer(Some(hwnd), IDLE_TIMER, delay.as_millis() as u32, None) == 0 {
                    return Err(Error::from_thread());
                }
            } else {
                let _ = KillTimer(Some(hwnd), IDLE_TIMER);
            }
        }
        Ok(())
    }

    pub(super) fn finish_idle(&self, hwnd: HWND) -> Result<()> {
        // SAFETY: The countdown is one-shot and owned by this window.
        unsafe {
            let _ = KillTimer(Some(hwnd), IDLE_TIMER);
        }
        // A message queued before the countdown was canceled can still arrive.
        if self.idle_wait.take().is_none() || self.idle_delay().is_none() || self.in_use() {
            return self.refresh_idle(hwnd);
        }
        self.idle.set(true);
        self.update_visibility(hwnd)
    }

    pub(super) fn wake(&self, hwnd: HWND) -> Result<()> {
        if self.idle.replace(false) {
            self.update_visibility(hwnd)?;
        }
        Ok(())
    }

    fn idle_delay(&self) -> Option<Duration> {
        self.dashboard.as_ref()?.borrow().idle_after()
    }

    pub(super) fn in_use(&self) -> bool {
        self.tracking_mouse.get() || self.menu_open.get() || self.mode.get().is_panel()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_peek_requires_uninterrupted_dwell_in_both_directions() {
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let hidden = Peek::Hidden(None);
        let pending = hidden.sample(true, at(0));
        assert!(!pending.sample(true, at(199)).showing());
        assert_eq!(pending.sample(false, at(199)), hidden);
        let visible = pending.sample(true, at(200));
        assert!(visible.showing());
        let leaving = visible.sample(false, at(250));
        assert!(leaving.sample(false, at(649)).showing());
        assert_eq!(leaving.sample(false, at(650)), hidden);
        assert_eq!(leaving.sample(true, at(600)), visible);
        assert_eq!(Peek::Off.sample(true, at(650)), Peek::Off);
    }

    #[test]
    fn temporary_notice_peek_hands_off_to_hover_then_closes() {
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let auto = Peek::Auto(at(10_000));

        assert!(auto.showing());
        assert_eq!(auto.sample(false, at(9_999)), auto);
        let closing = auto.sample(false, at(10_000));
        assert_eq!(closing, Peek::AutoClosing(at(10_000)));
        assert!(closing.showing());
        assert_eq!(closing.sample(true, at(10_100)), Peek::Showing(None));
        assert_eq!(closing.sample(false, at(10_399)), closing);
        assert_eq!(closing.sample(false, at(10_400)), Peek::Hidden(None));
    }

    #[test]
    fn covered_notch_lingers_then_leaves_unless_it_is_hovered() {
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        let leaving = Peek::Leaving(at(1_200));

        assert!(leaving.showing() && !leaving.automatic());
        assert_eq!(leaving.sample(false, at(1_199)), leaving);
        assert_eq!(leaving.sample(false, at(1_200)), Peek::Hidden(None));
        assert_eq!(leaving.sample(true, at(1_199)), Peek::Showing(None));
    }

    #[test]
    fn concealed_peek_close_animates_for_idle_and_fullscreen() {
        assert!(should_animate_hidden_close(true, false, true));
        assert!(should_animate_hidden_close(false, true, true));
        assert!(!should_animate_hidden_close(true, false, false));
        assert!(!should_animate_hidden_close(false, false, true));
    }

    #[test]
    fn hotspot_only_covers_the_top_center_of_its_own_monitor() {
        let bounds = RECT {
            left: -1200,
            top: -240,
            right: 0,
            bottom: 840,
        };
        let is_hot = |x, y| at_top_edge(bounds, POINT { x, y }, 176, 4);
        assert!(is_hot(-600, -240));
        assert!(is_hot(-688, -237));
        assert!(!is_hot(-512, -240));
        assert!(!is_hot(-600, -241));
        assert!(!is_hot(-600, -236));
        assert!(!is_hot(0, -240));
    }
}
