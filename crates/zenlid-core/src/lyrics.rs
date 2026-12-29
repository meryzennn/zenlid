//! Time-stamped lyrics: what to ask LRCLIB, and which line is being sung.

use crate::url;
use serde::Deserialize;
use std::ops::Range;

pub const HOST: &str = "lrclib.net";

/// What identifies a recording. LRCLIB accepts lengths that differ by two seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Track {
    title: String,
    artist: String,
    album: String,
    seconds: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Seconds from the start of the song.
    pub at: f64,
    /// Empty while nobody sings.
    pub text: String,
    /// When singing reaches a byte of the text, from the first to the last one.
    pub marks: Vec<(f64, usize)>,
}

impl Line {
    fn new(at: f64, text: String) -> Self {
        Self {
            at,
            text,
            marks: Vec::new(),
        }
    }

    /// Without times for each word, singing runs at an even pace.
    fn pace(&mut self, next: Option<f64>) {
        if self.marks.is_empty() {
            // Singers rarely stretch a line over the whole pause that follows it.
            let end = self.at + 1.0 + columns(&self.text) as f64 * 0.12;
            let end = next.map_or(end, |next| end.min(next));
            self.marks = vec![(self.at, 0), (end, self.text.len())];
        }
    }

    pub fn end(&self) -> f64 {
        self.marks.last().map_or(self.at, |mark| mark.0)
    }

    /// The part being sung as start and end in the text, and how much of it is done.
    pub fn progress(&self, position: f64) -> (usize, usize, f32) {
        let next = self.marks.partition_point(|mark| mark.0 <= position);
        let Some(&(until, end)) = self.marks.get(next) else {
            return (self.text.len(), self.text.len(), 1.0);
        };
        let Some(&(from, start)) = next.checked_sub(1).and_then(|i| self.marks.get(i)) else {
            return (0, end, 0.0);
        };
        (start, end, ((position - from) / (until - from)) as f32)
    }

    /// When singing reaches a byte of the text.
    fn time_of(&self, byte: usize) -> f64 {
        for pair in self.marks.windows(2) {
            let ((from, start), (until, end)) = (pair[0], pair[1]);
            if byte <= end {
                let part = (byte - start.min(byte)) as f64 / (end - start).max(1) as f64;
                return from + (until - from) * part;
            }
        }
        self.end()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Lyrics {
    Synced(Vec<Line>),
    Plain(Vec<String>),
    Instrumental,
    Missing,
}

/// Seconds without singing that are shown as a pause.
const PAUSE: f64 = 5.0;
/// Words that describe an upload rather than a recording.
const UPLOAD: [&str; 12] = [
    "official",
    "video",
    "audio",
    "lyric",
    "lyrics",
    "visualizer",
    "visualiser",
    "clip",
    "mv",
    "hd",
    "hq",
    "4k",
];
/// Words that name another recording, whose lines come at other times.
const RECORDING: [&str; 10] = [
    "live",
    "remix",
    "acoustic",
    "cover",
    "instrumental",
    "version",
    "edit",
    "demo",
    "sped",
    "slowed",
];

impl Track {
    /// Stable, non-cryptographic identity for local per-recording preferences.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut feed = |bytes: &[u8]| {
            for byte in (bytes.len() as u64)
                .to_le_bytes()
                .into_iter()
                .chain(bytes.iter().copied())
            {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        feed(self.title.as_bytes());
        feed(self.artist.as_bytes());
        feed(self.album.as_bytes());
        feed(&self.seconds.to_le_bytes());
        hash
    }
}

impl Track {
    /// Returns nothing if the player shares too little to find the right recording.
    #[must_use]
    pub fn new(title: &str, artist: &str, album: &str, seconds: f64) -> Option<Self> {
        let known = !title.is_empty() && !artist.is_empty() && (1.0..36_000.0).contains(&seconds);
        known.then(|| Self {
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            seconds: seconds.round() as u32,
        })
    }

    /// Checks the player metadata without requiring a currently available duration.
    #[must_use]
    pub fn matches_metadata(&self, title: &str, artist: &str, album: &str) -> bool {
        self.title == title && self.artist == artist && self.album == album
    }

    /// Requests to try in order, starting with the names exactly as the player gives them.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        let title = recording_title(&self.title);
        let artist = self.artist.trim_end_matches(" - Topic");
        let artist = artist.trim_end_matches("VEVO").trim();
        let mut names = vec![
            (
                self.title.as_str(),
                self.artist.as_str(),
                self.album.as_str(),
            ),
            (&self.title, &self.artist, ""),
            (&title, artist, ""),
        ];
        // Video sites often put the artist in the title and the uploader in its place.
        if let Some((left, right)) = title.split_once(" - ").or(title.split_once(" – ")) {
            names.push((right.trim(), left.trim(), ""));
        }
        if let Some((first, _)) = artist.split_once(", ") {
            names.push((&title, first, ""));
        }
        let mut paths = Vec::new();
        for (title, artist, album) in names {
            if title.is_empty() || artist.is_empty() {
                continue;
            }
            let mut path = String::from("/api/get?track_name=");
            url::escape(&mut path, title);
            path.push_str("&artist_name=");
            url::escape(&mut path, artist);
            if !album.is_empty() {
                path.push_str("&album_name=");
                url::escape(&mut path, album);
            }
            path.push_str(&format!("&duration={}", self.seconds));
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
        paths
    }
}

/// Drops notes such as "(Official Video)", but keeps "(Live)" and "(Remix)".
fn recording_title(title: &str) -> String {
    let mut kept = String::new();
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[']) {
        let close = if rest[open..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(length) = rest[open..].find(close) else {
            break;
        };
        let end = open + length + 1;
        let note = rest[open..end].to_lowercase();
        let has = |list: &[&str]| {
            note.split(|c: char| !c.is_alphanumeric())
                .any(|word| list.contains(&word))
        };
        let upload = has(&UPLOAD) && !has(&RECORDING);
        kept.push_str(&rest[..if upload { open } else { end }]);
        rest = &rest[end..];
    }
    kept.push_str(rest);
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Lyrics {
    /// Reads the answer to one of `Track::paths`.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Answer {
            instrumental: Option<bool>,
            plain_lyrics: Option<String>,
            synced_lyrics: Option<String>,
            has_word_sync: Option<bool>,
            lyricsfile: Option<String>,
        }
        let answer: Answer = serde_json::from_slice(bytes).ok()?;
        if answer.instrumental == Some(true) {
            return Some(Self::Instrumental);
        }
        let words = answer
            .lyricsfile
            .filter(|_| answer.has_word_sync == Some(true))
            .and_then(|file| words(&file));
        let lines =
            words.unwrap_or_else(|| lines(answer.synced_lyrics.as_deref().unwrap_or_default()));
        if lines.iter().any(|line| !line.text.is_empty()) {
            return Some(Self::Synced(lines));
        }
        let plain = answer.plain_lyrics.unwrap_or_default();
        let plain: Vec<_> = plain.trim().lines().map(clean).collect();
        Some(if plain.is_empty() {
            Self::Missing
        } else {
            Self::Plain(plain)
        })
    }
}

fn clean(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    text.trim().into()
}

/// Reads LRC text. One line can have several times, and unknown tags are left out.
fn lines(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut offset = 0.0;
    for row in text.lines() {
        let mut rest = row.trim();
        let first = lines.len();
        while let Some((tag, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            if let Some(at) = stamp(tag) {
                lines.push(Line::new(at, String::new()));
            } else if let Some(ms) = tag.strip_prefix("offset:") {
                offset = ms.trim().parse::<i32>().map_or(0.0, f64::from) / 1000.0;
            } else {
                break;
            }
            rest = after.trim_start();
        }
        if lines.len() == first {
            continue;
        }
        let mut sung = String::new();
        // Some files also time every word, as in "<00:12.30> word".
        for (i, part) in rest.split('<').enumerate() {
            match part.split_once('>') {
                Some((tag, word)) if stamp(tag).is_some() => sung.push_str(word),
                _ => {
                    if i != 0 {
                        sung.push('<');
                    }
                    sung.push_str(part);
                }
            }
        }
        let sung = clean(&sung);
        for line in &mut lines[first..] {
            line.text.clone_from(&sung);
        }
    }
    for line in &mut lines {
        // A positive offset shows the lines sooner.
        line.at = (line.at - offset).max(0.0);
    }
    lines.sort_by(|a, b| a.at.total_cmp(&b.at));
    drop_short_pauses(&mut lines);
    for i in 0..lines.len() {
        let next = lines.get(i + 1).map(|line| line.at);
        lines[i].pace(next);
    }
    lines
}

/// Reads the times of each word from LRCLIB's own format. It is YAML, but always written in
/// the same shape, so anything unexpected leaves the song with times for each line only.
fn words(file: &str) -> Option<Vec<Line>> {
    fn close(lines: &mut Vec<Line>, end: f64) -> Option<()> {
        let Some(line) = lines.last_mut() else {
            return Some(());
        };
        line.text.truncate(line.text.trim_end().len());
        let length = line.text.len();
        line.marks.push((end.max(line.end()), length));
        for mark in &mut line.marks {
            mark.1 = mark.1.min(length);
        }
        let ordered = line.marks.is_sorted_by_key(|mark| mark.0);
        let pause = Line::new(line.end(), String::new());
        lines.push(pause);
        ordered.then_some(())
    }
    let mut rows = file.lines();
    rows.find(|row| *row == "lines:")?;
    let mut lines = Vec::new();
    let mut end = 0.0;
    let mut word = 0;
    for row in rows {
        if let Some(start) = row.strip_prefix("  start_ms: ") {
            close(&mut lines, end)?;
            lines.push(Line::new(seconds(start)?, String::new()));
        } else if let Some(value) = row.strip_prefix("  end_ms: ") {
            end = seconds(value)?;
        } else if let Some(text) = row.strip_prefix("  - text: ") {
            let line = lines.last_mut()?;
            word = line.text.len();
            line.text.push_str(&scalar(text)?);
        } else if let Some(start) = row.strip_prefix("    start_ms: ") {
            lines.last_mut()?.marks.push((seconds(start)?, word));
        } else if !(row.starts_with("- text: ") || row == "  words:") {
            if row.starts_with([' ', '-']) {
                return None;
            }
            break;
        }
    }
    close(&mut lines, end)?;
    drop_short_pauses(&mut lines);
    // Every line needs its words, or some of the song would be missing.
    let complete = lines
        .windows(2)
        .all(|pair| !(pair[0].text.is_empty() && pair[1].text.is_empty()));
    (complete && !lines.is_empty()).then_some(lines)
}

fn seconds(ms: &str) -> Option<f64> {
    Some(f64::from(ms.parse::<u32>().ok()?) / 1000.0)
}

/// Text in one of the three ways that YAML writes it on one line.
fn scalar(text: &str) -> Option<String> {
    let text = if let Some(quoted) = text.strip_prefix('\'') {
        quoted.strip_suffix('\'')?.replace("''", "'")
    } else if text.starts_with('"') {
        serde_json::from_str(text).ok()?
    } else if text.starts_with(['|', '>']) {
        return None;
    } else {
        text.into()
    };
    (!text.contains(char::is_control)).then_some(text)
}

/// A short pause would only hide the line that follows it.
fn drop_short_pauses(lines: &mut Vec<Line>) {
    let mut i = 1;
    while i < lines.len() {
        if lines[i - 1].text.is_empty() && lines[i].at - lines[i - 1].at < PAUSE {
            lines.remove(i - 1);
        } else {
            i += 1;
        }
    }
}

/// Minutes and seconds, such as "01:23.45".
fn stamp(tag: &str) -> Option<f64> {
    let (minutes, seconds) = tag.split_once(':')?;
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if !digits(minutes) || !digits(seconds) {
        return None;
    }
    let seconds: f64 = seconds.parse().ok()?;
    let minutes: u16 = minutes.parse().ok()?;
    (seconds < 60.0).then(|| f64::from(minutes) * 60.0 + seconds)
}

/// The line being sung.
#[must_use]
pub fn current(lines: &[Line], position: f64) -> Option<usize> {
    lines
        .partition_point(|line| line.at <= position)
        .checked_sub(1)
}

/// The part of the current line to show in `width` columns, and when it changes.
#[must_use]
pub fn sung(lines: &[Line], position: f64, width: usize) -> (Option<Range<usize>>, Option<f64>) {
    let index = current(lines, position);
    let next = lines.get(index.map_or(0, |i| i + 1)).map(|line| line.at);
    let Some(line) = index.map(|i| &lines[i]).filter(|l| !l.text.is_empty()) else {
        return (None, next);
    };
    let mut pieces = pieces(&line.text, width).into_iter().peekable();
    while let Some(piece) = pieces.next() {
        let Some(following) = pieces.peek() else {
            return (Some(piece), next);
        };
        let end = line.time_of(following.start);
        if position < end {
            return (Some(piece), Some(end));
        }
    }
    (None, next)
}

/// East Asian letters are about twice as wide as Latin ones.
fn columns(text: &str) -> usize {
    text.chars()
        .map(|c| if c < '\u{1100}' { 1 } else { 2 })
        .sum()
}

/// Splits between words where possible. Returns at least one piece.
fn pieces(text: &str, width: usize) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut start = 0;
    while columns(&text[start..]) > width {
        let rest = &text[start..];
        let mut used = 0;
        let fits = rest
            .char_indices()
            .find(|(_, c)| {
                used += columns(c.encode_utf8(&mut [0; 4]));
                used > width
            })
            .map_or(rest.len(), |(at, _)| at);
        let end = if rest[fits..].starts_with(' ') {
            fits
        } else {
            rest[..fits].rfind(' ').unwrap_or(fits)
        };
        if end == 0 {
            break;
        }
        pieces.push(start..start + end);
        start += rest.len() - rest[end..].trim_start().len();
    }
    pieces.push(start..text.len());
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_become_lines_in_order() {
        let parse = |json: &str| Lyrics::parse(json.as_bytes());
        let text = "[ar:Someone]\\n[offset:+500]\\n[00:10.50][01:02.5] Twice\\n\
            [00:20.00]\\n[01:01.00]\\n[00:05.00]<00:05.00> Word <00:05.40> by word < 3\\n[bad] no\\nplain";
        let Some(Lyrics::Synced(lines)) = parse(&format!(
            r#"{{"instrumental":false,"plainLyrics":"x","syncedLyrics":"{text}"}}"#
        )) else {
            panic!("expected timed lines");
        };
        let read: Vec<_> = lines.iter().map(|l| (l.at, l.text.as_str())).collect();
        assert_eq!(
            read,
            [
                (4.5, "Word  by word < 3"),
                (10.0, "Twice"),
                (19.5, ""),
                (62.0, "Twice")
            ]
        );
        assert_eq!(current(&lines, 4.4), None);
        assert_eq!(current(&lines, 10.0), Some(1));
        assert_eq!(current(&lines, 900.0), Some(3));
        assert_eq!(
            parse(r#"{"plainLyrics":"\nOne\n\nTwo\n","syncedLyrics":null}"#),
            Some(Lyrics::Plain(vec![
                "One".into(),
                String::new(),
                "Two".into()
            ]))
        );
        assert_eq!(
            parse(r#"{"instrumental":true}"#),
            Some(Lyrics::Instrumental)
        );
        assert_eq!(parse(r#"{"plainLyrics":""}"#), Some(Lyrics::Missing));
        assert_eq!(parse("<html>"), None);
        assert_eq!(stamp("99999999999:00"), None);
        assert_eq!(stamp("00:61"), None);
    }

    #[test]
    fn a_long_line_passes_in_pieces() {
        let mut lines = [(10.0, "one two three four"), (14.0, ""), (20.0, "last")]
            .map(|(at, text)| Line::new(at, text.into()));
        lines[0].pace(Some(14.0));
        let sung = |lines: &[Line], at, width| {
            let (part, change) = sung(lines, at, width);
            let line = current(lines, at).map(|i| lines[i].text.clone());
            (part.map(|part| line.unwrap()[part].to_owned()), change)
        };
        let show = |text: &str| Some(text.to_owned());
        assert_eq!(sung(&lines, 0.0, 9), (None, Some(10.0)));
        let (first, change) = sung(&lines, 10.0, 9);
        assert_eq!(first, show("one two"));
        let change = change.unwrap();
        assert!(change > 10.5 && change < 13.0);
        assert_eq!(sung(&lines, change, 9).0, show("three"));
        assert_eq!(sung(&lines, 13.9, 9), (show("four"), Some(14.0)));
        assert_eq!(sung(&lines, 15.0, 9), (None, Some(20.0)));
        assert_eq!(sung(&lines, 99.0, 9), (show("last"), None));
        let split = |text: &'static str, width| -> Vec<_> {
            pieces(text, width)
                .into_iter()
                .map(|part| &text[part])
                .collect()
        };
        assert_eq!(split("長い歌詞の行", 6), ["長い歌", "詞の行"]);
        assert_eq!(split("abcdefgh", 3), ["abc", "def", "gh"]);
        assert_eq!(split("長", 1), ["長"]);
    }

    #[test]
    fn words_have_their_own_times() {
        let file = "version: '1.0'\nlines:\n- text: It's now\n  start_ms: 1000\n  end_ms: 3000\n  \
            words:\n  - text: 'It''s '\n    start_ms: 1000\n  - text: now\n    start_ms: 2000\n\
            - text: '\"Go\"'\n  start_ms: 9000\n  end_ms: 9500\n  words:\n  - text: '\"Go\"'\n    \
            start_ms: 9000\nplain: x\n";
        let lines = words(file).unwrap();
        let read: Vec<_> = lines.iter().map(|l| (l.at, l.text.as_str())).collect();
        assert_eq!(
            read,
            [(1.0, "It's now"), (3.0, ""), (9.0, "\"Go\""), (9.5, "")]
        );
        assert_eq!(lines[0].progress(1.5), (0, 5, 0.5));
        assert_eq!(lines[0].progress(2.5), (5, 8, 0.5));
        assert_eq!(lines[0].progress(3.0), (8, 8, 1.0));
        assert_eq!(lines[0].time_of(5), 2.0);
        // Anything else falls back to the times of whole lines.
        for damaged in [
            file.replace("start_ms: 2000", "start_ms: soon"),
            file.replace("start_ms: 2000", "start_ms: 900"),
            file.replace("text: now", "text: |-"),
            file.replace("  words:", "  other:"),
        ] {
            let answer = serde_json::json!({
                "syncedLyrics": "[00:01.00] It's now", "hasWordSync": true, "lyricsfile": damaged
            });
            let Some(Lyrics::Synced(lines)) = Lyrics::parse(answer.to_string().as_bytes()) else {
                panic!("expected timed lines");
            };
            assert_eq!(lines.len(), 1);
        }
        assert_eq!(scalar("'open"), None);
        assert_eq!(scalar(r#""a\"b""#).unwrap(), "a\"b");
    }

    #[test]
    fn fingerprints_are_stable_and_distinguish_recording_metadata() {
        let track =
            Track::new("Song", "Band", "Album", 180.0).expect("the synthetic track is valid");
        let same =
            Track::new("Song", "Band", "Album", 180.0).expect("the synthetic track is valid");
        let different =
            Track::new("Song", "Band", "Live Album", 180.0).expect("the synthetic track is valid");
        assert_eq!(track.fingerprint(), same.fingerprint());
        assert_ne!(track.fingerprint(), different.fingerprint());
    }

    #[test]
    fn a_track_is_looked_up_by_ever_simpler_names() {
        assert!(Track::new("Song", "", "", 200.0).is_none());
        assert!(Track::new("Song", "Band", "", f64::NAN).is_none());
        let track = |title, artist, album| Track::new(title, artist, album, 200.4).unwrap();
        assert_eq!(
            track("A&B", "Band", "LP").paths(),
            [
                "/api/get?track_name=A%26B&artist_name=Band&album_name=LP&duration=200",
                "/api/get?track_name=A%26B&artist_name=Band&duration=200",
            ]
        );
        let video = track("Band - Song (Live) [Official Video]", "BandVEVO", "").paths();
        assert_eq!(
            video.last().unwrap(),
            "/api/get?track_name=Song%20%28Live%29&artist_name=Band&duration=200"
        );
        assert_eq!(
            recording_title("Song (Official Live Video)"),
            "Song (Official Live Video)"
        );
        assert_eq!(recording_title("Song (HD"), "Song (HD");
    }
}
