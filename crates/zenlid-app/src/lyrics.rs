//! Looks up the lyrics of the current song at LRCLIB. Nothing is written to disk.

use std::{
    collections::VecDeque,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use zenlid_core::lyrics::{HOST, Lyrics, Track};
use zenlid_hook::http;

/// Songs that are skipped within this time are not looked up.
const SETTLE: Duration = Duration::from_millis(500);
const RETRY: Duration = Duration::from_secs(30);
const RETRY_MAX: Duration = Duration::from_secs(600);
const REMEMBERED: usize = 32;

/// Looks up each track that is sent until the handle is dropped. Reports nothing found as
/// `Lyrics::Missing`, and a failed attempt as `None` before trying again.
pub fn start(report: impl Fn(Track, Option<Lyrics>) + Send + 'static) -> Sender<Track> {
    let (handle, tracks) = mpsc::channel::<Track>();
    let _ = thread::Builder::new()
        .name("zenlid-lyrics".into())
        .spawn(move || {
            let mut known = VecDeque::<(Track, Lyrics)>::new();
            let mut due = Instant::now();
            // Applies to all songs, unlike the wait before a song is looked up.
            let mut blocked = due;
            let mut delay = RETRY;
            let mut wanted = None;
            loop {
                let received = if wanted.is_some() {
                    tracks.recv_timeout(due.saturating_duration_since(Instant::now()))
                } else {
                    tracks.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                match received {
                    Ok(track) => {
                        let found = known.iter().find(|(known, _)| *known == track);
                        if let Some((_, lyrics)) = found {
                            report(track, Some(lyrics.clone()));
                            wanted = None;
                        } else {
                            wanted = Some(track);
                            due = blocked.max(Instant::now() + SETTLE);
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => {
                        let Some(track) = wanted.take() else { continue };
                        match find(&track) {
                            Ok(lyrics) => {
                                delay = RETRY;
                                known.truncate(REMEMBERED - 1);
                                known.push_front((track.clone(), lyrics.clone()));
                                report(track, Some(lyrics));
                            }
                            Err(wait) => {
                                due = Instant::now() + wait.unwrap_or(delay);
                                if wait.is_some() {
                                    blocked = due;
                                }
                                delay = (delay * 2).min(RETRY_MAX);
                                report(track.clone(), None);
                                wanted = Some(track);
                            }
                        }
                    }
                }
            }
        });
    handle
}

/// Fails with the time to wait, if the server asked for one.
fn find(track: &Track) -> Result<Lyrics, Option<Duration>> {
    for path in track.paths() {
        let reply = http::request(HOST, &path).map_err(|_| None)?;
        match reply.status {
            200 => match Lyrics::parse(&reply.body).ok_or(None)? {
                Lyrics::Missing => {}
                lyrics => return Ok(lyrics),
            },
            404 => {}
            _ => {
                let seconds = reply.retry_after.map(|s| u64::from(s.min(86_400)));
                return Err(seconds.map(Duration::from_secs));
            }
        }
    }
    Ok(Lyrics::Missing)
}
