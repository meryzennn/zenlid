use super::*;

pub(super) const PEEK_TIMER: usize = usize::MAX - 3;
const SAMPLE_MS: u32 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Peek {
    Off,
    Hidden(Option<Instant>),
    Showing(Option<Instant>),
}

impl Peek {
    pub(super) fn showing(self) -> bool {
        matches!(self, Self::Showing(_))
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
        }
    }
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
        let mut point = POINT::default();
        // SAFETY: The stack point is valid and the HWND returned by WindowFromPoint is only compared.
        let inside = unsafe {
            GetCursorPos(&mut point).is_ok()
                && (at_top_edge(self.monitor_bounds.get(), point, width, depth)
                    || (peek.showing() && WindowFromPoint(point) == hwnd))
        };
        let occupied = peek.showing() && (self.seeking() || self.menu_open.get());
        self.advance_peek(hwnd, inside || occupied, Instant::now())
    }

    pub(super) fn advance_peek(&self, hwnd: HWND, inside: bool, now: Instant) -> Result<()> {
        let previous = self.peek.get();
        let next = previous.sample(inside, now);
        self.peek.set(next);
        match (previous.showing(), next.showing()) {
            (false, true) => {
                self.change_mode(hwnd, self.panel_mode())?;
                // A topmost fullscreen window may have moved above us while we were hidden.
                self.place(hwnd)?;
                self.apply_visibility(hwnd, false)
            }
            (true, false) => {
                self.apply_visibility(hwnd, true)?;
                self.change_mode(hwnd, self.resting_mode())
            }
            _ => Ok(()),
        }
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
