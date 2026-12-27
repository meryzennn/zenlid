//! Platform-independent Zenlid logic.

#![forbid(unsafe_code)]

mod claude;
mod demo_event;
mod demo_sessions;
mod motion;

pub use claude::{
    ClaudeRow, ClaudeSessions, ClaudeSnapshot, ClaudeStatus, ClaudeTool, encode_claude_hook,
};
pub use demo_event::{DemoEvent, MAX_EVENT_BYTES};
pub use demo_sessions::{CARD_TRANSITION_MS, DEMO_SESSIONS, DemoSession, DemoSessions, card_frame};
pub use motion::NotchMotion;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotchMode {
    Compact,
    Notice,
    Expanded,
}

/// Returns width, height and bottom corner radius in physical pixels.
pub fn notch_dimensions(mode: NotchMode, dpi: u32) -> (i32, i32, i32) {
    shape_pixels(mode.shape(), dpi)
}

impl NotchMode {
    const fn shape(self) -> [f64; 3] {
        match self {
            Self::Compact => [440.0, 32.0, 14.0],
            Self::Notice => [480.0, 72.0, 22.0],
            Self::Expanded => [540.0, 304.0, 22.0],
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
    fn notch_dimensions_scale_all_three_shapes() {
        assert_eq!(notch_dimensions(NotchMode::Compact, 96), (440, 32, 14));
        assert_eq!(notch_dimensions(NotchMode::Compact, 120), (550, 40, 18));
        assert_eq!(notch_dimensions(NotchMode::Notice, 144), (720, 108, 33));
        assert_eq!(notch_dimensions(NotchMode::Expanded, 144), (810, 456, 33));
    }
}
