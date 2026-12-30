//! The looks of the time: two fonts, and three sets of digits that are drawn by hand.

use super::{
    r#type::{
        Anchor::{self, Start},
        Type,
    },
    *,
};
use crate::dashboard::Dashboard;
use zenlid_core::digits::{BARS, DOTS};

const UNLIT: u32 = 0x1d1d21;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Face {
    Mono,
    Sans,
    Dots,
    Pixels,
    Segments,
}

/// Everything about drawn digits follows from the size of the text beside them.
#[derive(Clone, Copy)]
struct Grid {
    pitch: f32,
    height: f32,
}

impl Grid {
    fn new(face: Face, size: f32) -> Self {
        let pitch = size * 2.0 / 15.0;
        Self {
            pitch,
            height: if face == Face::Segments {
                size * 0.86
            } else {
                pitch * 7.0
            },
        }
    }

    fn digit(self, face: Face) -> f32 {
        if face == Face::Segments {
            self.height * 0.56
        } else {
            self.pitch * 5.0
        }
    }

    fn colon(self, face: Face) -> f32 {
        if face == Face::Segments {
            self.height * 0.16
        } else {
            self.pitch
        }
    }

    fn gap(self, face: Face) -> f32 {
        if face == Face::Segments {
            self.height * 0.22
        } else {
            self.pitch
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
            _ => Self::Mono,
        }
    }

    fn drawn(self) -> bool {
        !matches!(self, Self::Mono | Self::Sans)
    }

    fn digits(self, text: &str, size: f32) -> f32 {
        let grid = Grid::new(self, size);
        let width = |c| {
            if c == ':' {
                grid.colon(self)
            } else {
                grid.digit(self)
            }
        };
        text.chars().map(|c| width(c) + grid.gap(self)).sum::<f32>() - grid.gap(self)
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
        (self.digits(digits, size) + words[0] + words[1]).ceil()
    }
}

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
        self.digits(face, [left, baseline - size * 0.36], digits, size, false);
        if !after.is_empty() {
            word(after, left + face.digits(digits, size) + size * 0.24);
        }
    }

    /// Big digits around a point. The fonts have no big look of their own, so they get dots.
    pub(super) fn dial(&self, face: Face, [x, y]: [f32; 2], text: &str, size: f32) {
        let face = if face.drawn() { face } else { Face::Dots };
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
            x += grid.gap(face)
                + if c == ':' {
                    grid.colon(face)
                } else {
                    grid.digit(face)
                };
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

    fn segments(&self, [x, y]: [f32; 2], grid: Grid, digit: Option<u32>, unlit: bool) {
        let height = grid.height;
        let thick = height * 0.17;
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
        let (right, bottom, middle) =
            (x + grid.digit(Face::Segments), y + height, y + height / 2.0);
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
    ] {
        let [short, long] = ["9:58", "10:58 PM"].map(|time| face.width(&fonts, time, 15.0, 700));
        assert!(0.0 < short && short < long && long <= 78.0, "{long}");
    }
}
