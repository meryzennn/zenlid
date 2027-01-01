//! What was copied lately, newest first.

use crate::limits::unsafe_char;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const MAX_CLIPS: usize = 20;
/// Longer texts are not kept, in UTF-16 units.
pub const MAX_TEXT: usize = 100_000;
/// Enough to fill a row.
const LINE: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Copied {
    Text(String),
    Files(Vec<String>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Link,
    /// A color such as `#ff9f45`.
    Color(u32),
    Files,
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub id: u64,
    pub what: Arc<Copied>,
    pub kind: Kind,
    /// One line of it, without characters that could change how the row reads.
    pub line: String,
    /// What the line leaves out, or empty.
    pub detail: String,
}

#[derive(Debug, Default)]
pub struct Clips {
    items: Vec<Clip>,
    next: u64,
}

impl Clips {
    #[must_use]
    pub fn items(&self) -> &[Clip] {
        &self.items
    }

    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Clip> {
        self.items.iter().find(|clip| clip.id == id)
    }

    /// Everything that is kept, for the file.
    #[must_use]
    pub fn saved(&self) -> Vec<Arc<Copied>> {
        self.items.iter().map(|clip| clip.what.clone()).collect()
    }

    /// Puts something on top. What was there before only moves. Returns whether that changed
    /// anything.
    pub fn add(&mut self, what: Arc<Copied>) -> bool {
        if what.is_blank() {
            return false;
        }
        let clip = match self.items.iter().position(|clip| clip.what == what) {
            Some(0) => return false,
            Some(index) => self.items.remove(index),
            None => {
                self.next += 1;
                let (kind, line, detail) = what.describe();
                Clip {
                    id: self.next,
                    what,
                    kind,
                    line,
                    detail,
                }
            }
        };
        self.items.insert(0, clip);
        self.items.truncate(MAX_CLIPS);
        true
    }

    pub fn remove(&mut self, id: u64) -> Option<Clip> {
        let index = self.items.iter().position(|clip| clip.id == id)?;
        Some(self.items.remove(index))
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}

impl Copied {
    fn is_blank(&self) -> bool {
        match self {
            Self::Text(text) => text.trim().is_empty(),
            Self::Files(paths) => paths.is_empty(),
        }
    }

    fn describe(&self) -> (Kind, String, String) {
        match self {
            Self::Files(paths) => {
                let name = |path: &String| {
                    let name = path.trim_end_matches('\\').rsplit('\\').next();
                    name.filter(|name| !name.is_empty())
                        .unwrap_or(path)
                        .to_owned()
                };
                let names: Vec<_> = paths.iter().take(8).map(name).collect();
                let detail = match paths.len() {
                    1 => String::new(),
                    count => format!("{count} files"),
                };
                (Kind::Files, one_line(&names.join(", ")), detail)
            }
            Self::Text(text) => {
                let text = text.trim();
                let lines = text.lines().count();
                let kind = if let Some(rgb) = color(text) {
                    Kind::Color(rgb)
                } else if is_link(text) {
                    Kind::Link
                } else {
                    Kind::Text
                };
                let detail = if lines > 1 {
                    format!("{lines} lines")
                } else {
                    String::new()
                };
                (kind, one_line(text), detail)
            }
        }
    }
}

fn one_line(text: &str) -> String {
    let mut line = String::new();
    // Long texts have far more words than fit, so look at the first ones only.
    for word in text.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
        }
        let room = LINE.saturating_sub(line.chars().count());
        line.extend(word.chars().filter(|c| !unsafe_char(*c)).take(room));
        if room == 0 {
            break;
        }
    }
    line
}

fn is_link(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    rest.is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

fn color(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        3 => Some([8, 4, 0].into_iter().fold(0, |rgb, shift| {
            (rgb << 8) | (((value >> shift) & 0xf) * 0x11)
        })),
        6 => Some(value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Arc<Copied> {
        Arc::new(Copied::Text(text.into()))
    }

    #[test]
    fn the_newest_copy_is_on_top_and_old_ones_leave() {
        let mut clips = Clips::default();
        assert!(!clips.add(text(" \r\n ")) && !clips.add(Arc::new(Copied::Files(vec![]))));
        for n in 0..25 {
            assert!(clips.add(text(&n.to_string())));
        }
        assert_eq!(clips.items().len(), MAX_CLIPS);
        assert_eq!(clips.items()[19].line, "5");
        // The same again changes nothing. An older one comes back up and stays the same row.
        assert!(!clips.add(text("24")));
        let id = clips.items()[3].id;
        assert!(clips.add(text("21")));
        assert_eq!((clips.items()[0].id, clips.items().len()), (id, MAX_CLIPS));
        assert_eq!(clips.remove(id).unwrap().line, "21");
        assert!(clips.get(id).is_none() && clips.remove(id).is_none());
    }

    #[test]
    fn a_row_tells_what_was_copied() {
        let look = |what: Copied| what.describe();
        let text = |text: &str| look(Copied::Text(text.into()));
        assert_eq!(
            text("  fn main() {\r\n\tbody\r\n}\r\n"),
            (Kind::Text, "fn main() { body }".into(), "3 lines".into())
        );
        // A name that would read backwards, and a text without any space.
        assert_eq!(text("a\u{202e}b\u{0}c").1, "abc");
        assert_eq!(text(&"é".repeat(5_000)).1.chars().count(), 100);
        assert_eq!(text("https://zenlid.app/a?b=1").0, Kind::Link);
        assert_eq!(text("https://a b").0, Kind::Text);
        assert_eq!(text("#F80").0, Kind::Color(0xff_88_00));
        assert_eq!(text("#1a2B3c").0, Kind::Color(0x1a_2b_3c));
        assert_eq!(text("#12345").0, Kind::Text);
        assert_eq!(text("#+12345").0, Kind::Text);
        let files =
            |paths: &[&str]| look(Copied::Files(paths.iter().map(|p| (*p).into()).collect()));
        assert_eq!(
            files(&["C:\\a\\b.txt"]),
            (Kind::Files, "b.txt".into(), String::new())
        );
        assert_eq!(files(&["C:\\"]).1, "C:");
        assert_eq!(
            files(&["C:\\a\\b.txt", "C:\\a\\dir\\"]),
            (Kind::Files, "b.txt, dir".into(), "2 files".into())
        );
    }
}
