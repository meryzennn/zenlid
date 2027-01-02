//! Numbers as small displays draw them, shared by the notch and the previews in Settings.

use crate::icons::Step::{self, Arc, Close, Cubic, Line, Move};

/// Digits of 5 by 7 dots, one row per number with the leftmost dot in the highest bit.
pub const DOTS: [[u8; 7]; 10] = [
    [
        0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
    ],
    [
        0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
    ],
    [
        0b10001, 0b10001, 0b10001, 0b11111, 0b00001, 0b00001, 0b00001,
    ],
    [
        0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110,
    ],
    [
        0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b11111, 0b00001, 0b00010, 0b00100, 0b00100, 0b00100, 0b00100,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
    ],
    [
        0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110,
    ],
];

/// The bars that light up for each number: top, both on the right from above, bottom, both on
/// the left from below, and the middle one.
pub const BARS: [u8; 10] = [
    0b0111111, 0b0000110, 0b1011011, 0b1001111, 0b1100110, 0b1101101, 0b1111101, 0b0000111,
    0b1111111, 0b1101111,
];

/// Numbers as one line for a round pen, in a box that is 6 wide and 10 high.
pub const LINES: [&[Step]; 10] = [
    &[
        Move(0.0, 3.0),
        Arc(6.0, 3.0, 3.0, 3.0, false),
        Line(6.0, 7.0),
        Arc(0.0, 7.0, 3.0, 3.0, false),
        Close,
    ],
    &[Move(1.0, 2.0), Line(3.5, 0.0), Line(3.5, 10.0)],
    &[
        Move(0.2, 2.8),
        Arc(5.8, 2.8, 2.8, 2.8, false),
        Cubic(5.8, 5.4, 1.6, 7.2, 0.1, 10.0),
        Line(6.0, 10.0),
    ],
    &[
        Move(0.4, 0.0),
        Line(5.6, 0.0),
        Line(2.9, 3.8),
        Arc(0.1, 8.2, 3.1, 3.1, true),
    ],
    &[
        Move(4.5, 10.0),
        Line(4.5, 0.0),
        Line(0.0, 7.0),
        Line(6.0, 7.0),
    ],
    &[
        Move(5.5, 0.0),
        Line(1.0, 0.0),
        Line(0.6, 4.6),
        Arc(0.0, 8.1, 3.15, 3.15, true),
    ],
    &[
        Move(4.6, 0.0),
        Cubic(2.0, 1.6, 0.0, 4.2, 0.0, 7.0),
        Arc(6.0, 7.0, 3.0, 3.0, false),
        Arc(0.0, 7.0, 3.0, 3.0, false),
    ],
    &[Move(0.0, 0.0), Line(6.0, 0.0), Line(2.2, 10.0)],
    &[
        Move(3.0, 0.0),
        Arc(3.0, 4.6, 2.3, 2.3, false),
        Arc(3.0, 0.0, 2.3, 2.3, false),
        Close,
        Move(3.0, 4.6),
        Arc(3.0, 10.0, 2.7, 2.7, false),
        Arc(3.0, 4.6, 2.7, 2.7, false),
        Close,
    ],
    &[
        Move(1.4, 10.0),
        Cubic(4.0, 8.4, 6.0, 5.8, 6.0, 3.0),
        Arc(0.0, 3.0, 3.0, 3.0, false),
        Arc(6.0, 3.0, 3.0, 3.0, false),
    ],
];

/// Where the hands for the hour and the minute point, from the middle of a clock with the radius 1.
/// The time is written as `10:58`.
#[must_use]
pub fn hands(time: &str) -> Option<[[f32; 2]; 2]> {
    let (hour, minute) = time.split_once(':')?;
    let (hour, minute): (f32, f32) = (hour.parse().ok()?, minute.parse().ok()?);
    Some(
        [(hour / 12.0 + minute / 720.0, 0.5), (minute / 60.0, 0.78)].map(|(turn, length)| {
            let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
            [sin * length, -cos * length]
        }),
    )
}

#[cfg(test)]
#[test]
fn the_hands_point_where_the_time_says() {
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 0.01;
    let [hour, minute] = hands("3:00").unwrap();
    assert!(near(hour, [0.5, 0.0]) && near(minute, [0.0, -0.78]));
    let [hour, minute] = hands("18:30").unwrap();
    assert!(hour[0] < 0.0 && hour[1] > 0.4 && near(minute, [0.0, 0.78]));
    assert!(hands("").is_none() && hands("soon").is_none());
}
