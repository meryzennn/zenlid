//! The looks of the time: two fonts, and the digits that are drawn by hand.

use super::{
    r#type::{
        Anchor::{self, Start},
        Type,
    },
    *,
};
use crate::dashboard::Dashboard;
use zenlid_core::digits::{BARS, DOTS, hands};

const UNLIT: u32 = 0x1d1d21;

/// The gas in a tube with numbers.
const NEON: u32 = 0xff8b3d;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Mono,
    Sans,
    Dots,
    Pixels,
    Segments,
    /// Cards that turn over, as at an old station.
    Flip,
    /// Thin numbers that glow.
    Nixie,
    /// Thick round numbers.
    Bubble,
    /// Hands beside the time.
    Analog,
    /// One column of lights for each digit: 8, 4, 2 and 1 from above.
    Binary,
}

/// Everything about drawn digits follows from the size of the text beside them.
#[derive(Clone, Copy)]
struct Grid {
    height: f32,
    digit: f32,
    colon: f32,
    gap: f32,
    /// A dot, or the width of the pen.
    pitch: f32,
}

impl Grid {
    fn new(face: Face, size: f32) -> Self {
        let [height, digit, colon, gap, pitch] = match face {
            Face::Segments => [0.86, 0.4816, 0.1376, 0.1892, 0.1462],
            Face::Flip => [1.16, 0.72, 0.16, 0.09, 0.115],
            Face::Nixie => [0.82, 0.53, 0.1, 0.22, 0.085],
            Face::Bubble => [0.86, 0.62, 0.22, 0.05, 0.21],
            Face::Binary => [1.08, 0.235, 0.08, 0.1, 0.27],
            _ => [14.0 / 15.0, 10.0 / 15.0, 2.0 / 15.0, 2.0 / 15.0, 2.0 / 15.0],
        };
        Self {
            height: size * height,
            digit: size * digit,
            colon: size * colon,
            gap: size * gap,
            pitch: size * pitch,
        }
    }
}

/// Splits `10:58 PM` into what is drawn and what stays text, with its place.
fn parts(text: &str) -> (&str, &str, &str) {
    let drawn = |c: char| c.is_ascii_digit() || c == ':';
    let start = text.find(drawn).unwrap_or(text.len());
    let end = text.rfind(drawn).map_or(start, |end| end + 1);
    (text[..start].trim(), &text[start..end], text[end..].trim())
}

/// The size of `AM` beside drawn digits.
fn aside(size: f32) -> f32 {
    (size * 0.66).max(9.0)
}

impl Face {
    pub(super) fn of(d: &Dashboard) -> Self {
        match d.config.display.clock_style.as_str() {
            "sans" => Self::Sans,
            "dots" => Self::Dots,
            "pixels" => Self::Pixels,
            "segments" => Self::Segments,
            "flip" => Self::Flip,
            "nixie" => Self::Nixie,
            "bubble" => Self::Bubble,
            "analog" => Self::Analog,
            "binary" => Self::Binary,
            _ => Self::Mono,
        }
    }

    fn drawn(self) -> bool {
        !matches!(self, Self::Mono | Self::Sans)
    }

    fn digits(self, text: &str, size: f32) -> f32 {
        let grid = Grid::new(self, size);
        let width = |c| if c == ':' { grid.colon } else { grid.digit };
        text.chars().map(|c| width(c) + grid.gap).sum::<f32>() - grid.gap
    }

    /// Width of a time in whole DIP.
    pub(super) fn width(self, fonts: &Type, text: &str, size: f32, weight: u16) -> f32 {
        if !self.drawn() {
            return fonts
                .measure_in(text, size, weight, self == Self::Mono)
                .ceil();
        }
        let (before, digits, after) = parts(text);
        let words = [before, after].map(|word| {
            if word.is_empty() {
                0.0
            } else {
                fonts.measure(word, aside(size), 650) + size * 0.24
            }
        });
        (self.middle(fonts, digits, size) + words[0] + words[1]).ceil()
    }

    /// Width of the time without the words beside it.
    fn middle(self, fonts: &Type, text: &str, size: f32) -> f32 {
        if self == Self::Analog {
            return size * ROUND + fonts.measure_in(text, size * BESIDE, 700, false);
        }
        self.digits(text, size)
    }
}

/// The small clock with its gap, and the time beside it, as parts of the size.
const ROUND: f32 = 1.2;
const BESIDE: f32 = 0.9;

impl Renderer {
    /// Writes the time in the chosen look, with the same baseline as text.
    pub(super) fn time(
        &self,
        d: &Dashboard,
        [x, baseline]: [f32; 2],
        text: &str,
        (size, weight): (f32, u16),
        anchor: Anchor,
    ) {
        let face = Face::of(d);
        let width = face.width(&self.fonts, text, size, weight);
        let mut left = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - width / 2.0,
            Anchor::End => x - width,
        };
        if !face.drawn() {
            let style = (size, weight, WHITE);
            self.write_in(
                [left, baseline],
                width + 1.0,
                text,
                style,
                Start,
                face == Face::Mono,
            );
            return;
        }
        let (before, digits, after) = parts(text);
        let small = aside(size);
        let word = |text: &str, left: f32| {
            let width = self.fonts.measure(text, small, 650).ceil();
            self.write(
                [left, baseline],
                width + 1.0,
                text,
                (small, 650, 0xcbcbd1),
                Start,
            );
            width
        };
        if !before.is_empty() {
            left += word(before, left) + size * 0.24;
        }
        let middle = baseline - size * 0.36;
        if face == Face::Analog {
            self.round_clock([left + size * 0.47, middle], size * 0.47, digits);
            let at = [left + size * ROUND, baseline - size * 0.03];
            let style = (size * BESIDE, 700, WHITE);
            self.write_in(at, width, digits, style, Start, false);
        } else {
            self.digits(face, [left, middle], digits, size, false);
        }
        if !after.is_empty() {
            let end = left + face.middle(&self.fonts, digits, size);
            word(after, end + size * 0.24);
        }
    }

    /// A clock with hands. The one for the minutes has the accent color.
    fn round_clock(&self, [x, y]: [f32; 2], radius: f32, time: &str) {
        let pen = radius * 0.2;
        let edge = radius - pen / 2.0;
        let mut circle = D2D1_ELLIPSE {
            radiusX: edge,
            radiusY: edge,
            ..Default::default()
        };
        (circle.point.X, circle.point.Y) = (x, y);
        // SAFETY: The current batch and brush belong to this context.
        unsafe {
            self.brush.SetColor(&color(self.ink(MUTED)));
            self.target
                .DrawEllipse(&circle, &self.brush, pen * 0.8, None);
        }
        let Some([hour, minute]) = hands(time) else {
            return;
        };
        for ([dx, dy], ink) in [(hour, WHITE), (minute, ACCENT)] {
            let to = [x + dx * edge, y + dy * edge];
            self.streak([x, y], to, pen, self.ink(ink), 1.0);
        }
    }

    /// Big digits around a point. Looks that only work beside text get dots.
    pub(super) fn dial(&self, face: Face, [x, y]: [f32; 2], text: &str, size: f32) {
        let face = match face {
            Face::Mono | Face::Sans | Face::Analog | Face::Binary => Face::Dots,
            drawn => drawn,
        };
        let left = x - face.digits(text, size) / 2.0;
        self.digits(face, [left, y], text, size, true);
    }

    /// Unlit parts show how the display is built. They are only worth it at a large size.
    fn digits(&self, face: Face, [mut x, y]: [f32; 2], text: &str, size: f32, unlit: bool) {
        let grid = Grid::new(face, size);
        let top = y - grid.height / 2.0;
        let unlit = unlit && self.contrast.is_none();
        for c in text.chars() {
            match (face, c.to_digit(10)) {
                (Face::Flip | Face::Nixie | Face::Bubble, digit) => {
                    self.written(face, [x, top], grid, digit);
                }
                (Face::Binary, digit) => self.column([x, top], grid, digit),
                (Face::Segments, digit) => self.segments([x, top], grid, digit, unlit),
                (_, Some(digit)) => {
                    for (row, bits) in DOTS[digit as usize].iter().enumerate() {
                        for column in 0..5 {
                            let lit = bits >> (4 - column) & 1 == 1;
                            if lit || unlit {
                                self.dot(face, [x, top], grid.pitch, [column, row], lit);
                            }
                        }
                    }
                }
                (_, None) => {
                    for row in [2, 4] {
                        self.dot(face, [x, top], grid.pitch, [0, row], true);
                    }
                }
            }
            x += grid.gap + if c == ':' { grid.colon } else { grid.digit };
        }
    }

    fn dot(&self, face: Face, [x, y]: [f32; 2], pitch: f32, at: [usize; 2], lit: bool) {
        let [left, top] = [x + pitch * at[0] as f32, y + pitch * at[1] as f32];
        let ink = if lit { self.ink(WHITE) } else { UNLIT };
        if face == Face::Pixels {
            // Large pixels keep a seam. Small ones would only turn gray.
            let seam = if pitch > 4.0 { pitch * 0.1 } else { 0.0 };
            let bounds = [left, top, left + pitch - seam, top + pitch - seam];
            self.fill_card(bounds, 0.0, ink, if lit { 1.0 } else { 0.7 });
        } else {
            let radius = pitch * if lit { 0.5 } else { 0.26 };
            let [x, y] = [left + pitch / 2.0, top + pitch / 2.0];
            let bounds = [x - radius, y - radius, x + radius, y + radius];
            self.fill_card(bounds, radius, ink, 1.0);
        }
    }

    /// A digit from a round pen: on a card, glowing or thick.
    fn written(&self, face: Face, [x, top]: [f32; 2], grid: Grid, digit: Option<u32>) {
        let (height, pen) = (grid.height, grid.pitch);
        let ink = self.ink(if face == Face::Nixie { NEON } else { WHITE });
        let Some(digit) = digit else {
            let radius = (pen * 0.62).min(grid.colon / 2.0);
            let x = x + grid.colon / 2.0;
            for part in [0.32, 0.68] {
                let y = top + height * part;
                let bounds = [x - radius, y - radius, x + radius, y + radius];
                self.fill_card(bounds, radius, ink, 1.0);
            }
            return;
        };
        // The line of the pen is as far inside of the box as the pen is wide.
        let tall = if face == Face::Flip {
            height * 0.58
        } else {
            height
        } - pen;
        let step = tall / 10.0;
        let at = [
            x + grid.digit / 2.0 - 3.0 * step,
            top + (height - tall) / 2.0,
        ];
        if face == Face::Flip && self.contrast.is_none() {
            self.card(
                [x, top, x + grid.digit, top + height],
                height * 0.14,
                SURFACE,
            );
        }
        if face == Face::Nixie {
            for (wide, alpha) in [(4.6, 0.1), (2.6, 0.22)] {
                self.numeral(digit, at, step, pen * wide, (ink, alpha));
            }
        }
        self.numeral(digit, at, step, pen, (ink, 1.0));
        if face == Face::Flip && self.contrast.is_none() {
            // The seam between both halves of the card.
            let (middle, half) = (top + height / 2.0, height * 0.022);
            self.fill_card(
                [x, middle - half, x + grid.digit, middle + half],
                0.0,
                0,
                0.55,
            );
        }
    }

    fn column(&self, [x, top]: [f32; 2], grid: Grid, digit: Option<u32>) {
        let Some(digit) = digit else { return };
        for row in 0..4 {
            let lit = digit >> (3 - row) & 1 == 1;
            let radius = grid.digit / 2.0 * if lit { 1.0 } else { 0.62 };
            let [x, y] = [x + grid.digit / 2.0, top + grid.pitch * (row as f32 + 0.5)];
            let bounds = [x - radius, y - radius, x + radius, y + radius];
            let ink = if lit { WHITE } else { 0x5c5c63 };
            self.fill_card(bounds, radius, self.ink(ink), 1.0);
        }
    }

    fn segments(&self, [x, y]: [f32; 2], grid: Grid, digit: Option<u32>, unlit: bool) {
        let height = grid.height;
        let thick = grid.pitch;
        let bar = |bounds: [f32; 4], lit: bool| {
            let ink = if lit { self.ink(WHITE) } else { UNLIT };
            self.fill_card(bounds, thick * 0.42, ink, 1.0);
        };
        let Some(digit) = digit else {
            for center in [0.32, 0.68] {
                let y = y + height * center - thick / 2.0;
                bar([x, y, x + thick, y + thick], true);
            }
            return;
        };
        let (right, bottom, middle) = (x + grid.digit, y + height, y + height / 2.0);
        // Bars end before the corners, so each one stays separate.
        let cut = thick * 0.55;
        let across = |top: f32| [x + cut, top, right - cut, top + thick];
        let down = |left: f32, top: f32, bottom: f32| [left, top + cut, left + thick, bottom - cut];
        let bars = [
            across(y),
            down(right - thick, y, middle),
            down(right - thick, middle, bottom),
            across(bottom - thick),
            down(x, middle, bottom),
            down(x, y, middle),
            across(middle - thick / 2.0),
        ];
        for (index, bounds) in bars.into_iter().enumerate() {
            let lit = BARS[digit as usize] >> index & 1 == 1;
            if lit || unlit {
                bar(bounds, lit);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn every_look_of_the_time_stays_compact() {
    assert_eq!(parts("10:58 PM"), ("", "10:58", "PM"));
    assert_eq!(parts("오후 3:20"), ("오후", "3:20", ""));
    assert_eq!(parts(""), ("", "", ""));
    let fonts = Type::new().expect("DirectWrite factory");
    for face in [
        Face::Mono,
        Face::Sans,
        Face::Dots,
        Face::Pixels,
        Face::Segments,
        Face::Flip,
        Face::Nixie,
        Face::Bubble,
        Face::Analog,
        Face::Binary,
    ] {
        let [short, long] = ["9:58", "10:58 PM"].map(|time| face.width(&fonts, time, 15.0, 700));
        assert!(0.0 < short && short < long && long <= 78.0, "{long}");
    }
}
