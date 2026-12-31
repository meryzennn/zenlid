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
pub mod digits;
pub mod heat;
pub mod hijri;
pub mod icons;
mod limits;
pub mod lyrics;
mod motion;
mod notices;
pub mod pomodoro;
pub mod prayer;
pub mod shelf;
pub mod system;
pub mod theme;
pub mod timer;
pub mod todo;
pub mod tokens;
mod url;
pub mod version;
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
pub use notices::{Call, LIFETIME as NOTICE_LIFETIME, Moment, Notice, NoticeQueue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchMode {
    /// The closed notch at its widest.
    Compact,
    /// The closed notch as wide as its content, and how far its middle is to the right of the
    /// middle of the screen, in DIP.
    Fitted(u16, i16),
    /// The clock before anything has been measured.
    CompactIdle,
    /// Only a clock, for people who want the notch out of sight.
    CompactMinimal,
    Notice,
    /// The face that says goodbye before the notch hides.
    Mascot,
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
            Self::Compact | Self::Fitted(..) | Self::CompactIdle | Self::CompactMinimal
        )
    }

    /// Returns whether the closed notch shows media, a timer or an agent.
    #[must_use]
    pub const fn is_wide(self) -> bool {
        matches!(self, Self::Compact | Self::Fitted(..))
    }

    /// Returns whether this mode shows an interactive panel.
    #[must_use]
    pub const fn is_panel(self) -> bool {
        matches!(self, Self::Expanded | Self::ExpandedEmpty | Self::Panel(_))
    }
}

/// Radius in DIP of the curves that join the notch to the edge of the screen.
pub const SHOULDER: f64 = 10.0;

/// The most that the closed notch reaches to one side of the middle of the screen, in DIP.
pub const LONGEST_SIDE: u16 = 400;

/// Tallest panel in DIP.
pub const MAX_PANEL_HEIGHT: u16 = 420;

/// Returns width, height and bottom corner radius in physical pixels.
pub fn notch_dimensions(mode: NotchMode, dpi: u32) -> (i32, i32, i32) {
    shape_pixels(mode.shape(), dpi)
}

impl NotchMode {
    /// How far its middle is to the right of the middle of the screen, in DIP.
    pub fn lean(self) -> i16 {
        match self {
            Self::Fitted(_, lean) => lean,
            _ => 0,
        }
    }

    fn shape(self) -> [f64; 3] {
        match self {
            Self::Compact => [600.0, 38.0, 16.0],
            Self::Fitted(width, _) => [f64::from(width), 38.0, 16.0],
            Self::CompactIdle => [276.0, 38.0, 16.0],
            Self::CompactMinimal => [140.0, 34.0, 14.0],
            Self::Notice => [480.0, 72.0, 22.0],
            Self::Mascot => [128.0, 58.0, 20.0],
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
        assert_eq!(notch_dimensions(NotchMode::CompactIdle, 77), (221, 30, 13));
        assert_eq!(notch_dimensions(NotchMode::Compact, 96), (600, 38, 16));
        assert_eq!(notch_dimensions(NotchMode::Compact, 120), (750, 48, 20));
        assert_eq!(notch_dimensions(NotchMode::Notice, 144), (720, 108, 33));
        assert_eq!(notch_dimensions(NotchMode::Expanded, 144), (810, 456, 33));
        assert_eq!(
            notch_dimensions(NotchMode::ExpandedEmpty, 144),
            (810, 351, 33)
        );
    }
}
