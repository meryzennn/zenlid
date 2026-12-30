//! Platform-independent Zenlid logic.

#![forbid(unsafe_code)]

pub mod accounts;
pub mod agents;
pub mod chime;
mod claude;
pub mod claude_settings;
pub mod config;
mod demo_event;
mod demo_sessions;
pub mod icons;
mod limits;
pub mod lyrics;
mod motion;
mod notices;
pub mod pomodoro;
pub mod shelf;
pub mod system;
pub mod timer;
pub mod tokens;
mod url;
pub mod weather;

pub use claude::{
    ClaudeRow, ClaudeSessions, ClaudeSnapshot, ClaudeStatus, ClaudeTool, SessionNotice,
    encode_hook, hook_message_host,
};
pub use demo_event::{DemoEvent, MAX_EVENT_BYTES};
pub use demo_sessions::{
    CARD_TRANSITION_MS, CardFrame, DEMO_SESSIONS, DemoSession, DemoSessions, card_frame,
};
pub use limits::{
    Freshness, LimitAlert, LimitAlertKind, LimitReport, LimitSource, LimitWindow, Limits, Meter,
    Reading, parse_status_line, parse_usage_line,
};
pub use motion::NotchMotion;
pub use notices::{LIFETIME as NOTICE_LIFETIME, Notice, NoticeQueue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchMode {
    Compact,
    /// A clock and short status when neither media nor a session is active.
    CompactIdle,
    /// Only a clock, for people who want the notch out of sight.
    CompactMinimal,
    Notice,
    Expanded,
    /// The shorter panel used for empty pages.
    ExpandedEmpty,
    /// Live panel sized to its content, in DIP up to `MAX_PANEL_HEIGHT`.
    Panel(u16),
}

impl NotchMode {
    /// Returns whether the notch is closed but still visible.
    #[must_use]
    pub const fn is_compact(self) -> bool {
        matches!(
            self,
            Self::Compact | Self::CompactIdle | Self::CompactMinimal
        )
    }

    /// Returns whether this mode shows an interactive panel.
    #[must_use]
    pub const fn is_panel(self) -> bool {
        matches!(self, Self::Expanded | Self::ExpandedEmpty | Self::Panel(_))
    }
}

/// Radius in DIP of the curves that join the notch to the edge of the screen.
pub const SHOULDER: f64 = 10.0;

/// Tallest panel in DIP.
pub const MAX_PANEL_HEIGHT: u16 = 420;

/// Returns width, height and bottom corner radius in physical pixels.
pub fn notch_dimensions(mode: NotchMode, dpi: u32) -> (i32, i32, i32) {
    shape_pixels(mode.shape(), dpi)
}

impl NotchMode {
    fn shape(self) -> [f64; 3] {
        match self {
            Self::Compact => [500.0, 32.0, 14.0],
            Self::CompactIdle => [244.0, 32.0, 14.0],
            Self::CompactMinimal => [136.0, 28.0, 12.0],
            Self::Notice => [480.0, 72.0, 22.0],
            Self::Expanded => [540.0, 304.0, 22.0],
            Self::ExpandedEmpty => [540.0, 234.0, 22.0],
            Self::Panel(height) => [540.0, f64::from(height), 22.0],
        }
    }
}

fn shape_pixels([width, height, radius]: [f64; 3], dpi: u32) -> (i32, i32, i32) {
    let pixels = |dip: f64| (dip * f64::from(dpi) / 96.0).round() as i32;
    (pixels(width), pixels(height), pixels(radius))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notch_dimensions_scale_all_shapes() {
        assert_eq!(notch_dimensions(NotchMode::CompactIdle, 77), (196, 26, 11));
        assert_eq!(notch_dimensions(NotchMode::Compact, 96), (500, 32, 14));
        assert_eq!(notch_dimensions(NotchMode::Compact, 120), (625, 40, 18));
        assert_eq!(notch_dimensions(NotchMode::Notice, 144), (720, 108, 33));
        assert_eq!(notch_dimensions(NotchMode::Expanded, 144), (810, 456, 33));
        assert_eq!(
            notch_dimensions(NotchMode::ExpandedEmpty, 144),
            (810, 351, 33)
        );
    }
}
