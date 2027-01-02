//! What a screenshot covers and what its file is called.

/// A part of the desktop in pixels. Displays to the left of the main one have negative places.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    /// The area between two corners, in whichever direction it was dragged.
    #[must_use]
    pub fn between(a: (i32, i32), b: (i32, i32)) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            width: (a.0 - b.0).abs(),
            height: (a.1 - b.1).abs(),
        }
    }

    /// The part that lies in `outer`, unless nothing does.
    #[must_use]
    pub fn inside(self, outer: Self) -> Option<Self> {
        let (x, y) = (self.x.max(outer.x), self.y.max(outer.y));
        let right = (self.x + self.width).min(outer.x + outer.width);
        let bottom = (self.y + self.height).min(outer.y + outer.height);
        (right > x && bottom > y).then_some(Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        })
    }

    #[must_use]
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// A name that sorts by time: year, month, day, hour, minute and second. `copy` counts files
/// of the same second from 1.
#[must_use]
pub fn file_name([year, month, day, hour, minute, second]: [u16; 6], copy: u32) -> String {
    let time = format!("{year:04}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}");
    match copy {
        1 => format!("Screenshot {time}.png"),
        _ => format!("Screenshot {time} ({copy}).png"),
    }
}

/// A combination of keys that works in every program, written like `Ctrl+Shift+S`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The number that Windows gives the key: a letter, a digit, or F1 to F11.
    pub key: u8,
}

const F1: u8 = 0x70;

impl Shortcut {
    /// It would be gone from every other program. So a letter or digit needs Shift besides Ctrl
    /// or Alt, and not both of those, which type letters like @ on many keyboards. F4 closes
    /// things, and Windows keeps F12 to itself.
    #[must_use]
    pub fn new(ctrl: bool, alt: bool, shift: bool, key: u8) -> Option<Self> {
        let free = if key.is_ascii_uppercase() || key.is_ascii_digit() {
            shift && ctrl != alt
        } else {
            (F1..F1 + 11).contains(&key) && key != F1 + 3 && (ctrl || alt)
        };
        free.then_some(Self {
            ctrl,
            alt,
            shift,
            key,
        })
    }

    /// Reads back what `to_string` has written.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (held, key) = text.rsplit_once('+')?;
        let key = match *key.as_bytes() {
            [key] => key,
            [b'F', ..] => key[1..].parse::<u8>().ok()?.checked_add(F1 - 1)?,
            _ => return None,
        };
        let has = |name| held.split('+').any(|part| part == name);
        let found = Self::new(has("Ctrl"), has("Alt"), has("Shift"), key)?;
        (found.to_string() == text).then_some(found)
    }
}

impl std::fmt::Display for Shortcut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if on {
                f.write_str(name)?;
            }
        }
        if self.key >= F1 {
            write!(f, "F{}", self.key - F1 + 1)
        } else {
            write!(f, "{}", char::from(self.key))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shortcut_reads_back_and_never_takes_a_plain_key() {
        for text in [
            "Ctrl+Shift+S",
            "Alt+Shift+4",
            "Ctrl+Alt+Shift+F11",
            "Ctrl+F1",
        ] {
            assert_eq!(Shortcut::parse(text).unwrap().to_string(), text);
        }
        for text in [
            "",
            "S",
            "Shift+S",
            "Ctrl+",
            "Ctrl+s",
            "Ctrl+F12",
            "Ctrl+F0",
            "Ctrl+F255",
            "Ctrl+é",
            "Shift+Ctrl+S",
            "Win+Ctrl+S",
            "Ctrl+Ctrl+S",
            "Ctrl+S",
            "Alt+F4",
            "Ctrl+F4",
            "Ctrl+Alt+Q",
        ] {
            assert_eq!(Shortcut::parse(text), None, "{text}");
        }
        assert_eq!(Shortcut::new(false, false, true, b'S'), None);
    }

    #[test]
    fn an_area_can_be_dragged_in_any_direction_and_stays_on_the_desktop() {
        let area = Area::between((-10, 50), (-110, 20));
        let same = Area::between((-110, 20), (-10, 50));
        assert_eq!(area, same);
        assert_eq!(
            (area.x, area.y, area.width, area.height),
            (-110, 20, 100, 30)
        );
        let screen = Area {
            x: -100,
            y: 0,
            width: 200,
            height: 40,
        };
        let part = area.inside(screen).unwrap();
        assert_eq!(
            (part.x, part.y, part.width, part.height),
            (-100, 20, 90, 20)
        );
        assert!(screen.contains((-100, 0)) && !screen.contains((100, 0)));
        // A click without a drag has no size.
        assert_eq!(Area::between((5, 5), (5, 5)).inside(screen), None);
    }

    #[test]
    fn names_sort_by_time_and_never_repeat() {
        let time = [2027, 1, 2, 9, 4, 5];
        assert_eq!(file_name(time, 1), "Screenshot 2027-01-02 09.04.05.png");
        assert_eq!(file_name(time, 2), "Screenshot 2027-01-02 09.04.05 (2).png");
    }
}
