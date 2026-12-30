use std::sync::mpsc::Sender;

use windows::Media::Control::GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status;
use windows::core::Result;

use super::audio::{self, Stream};
use super::{Change, Event, Manager, Session, handler, ticket};

fn media_session(app: &str) -> bool {
    let leaf = app.rsplit(['\\', '/']).next().unwrap_or(app);
    let name = if let Some((family, _)) = leaf.split_once('!') {
        family.split_once('_').map_or(family, |(name, _)| name)
    } else {
        leaf
    };
    !name.is_empty()
        && ![
            "powershell",
            "pwsh",
            "powershell_ise",
            "cmd",
            "conhost",
            "openconsole",
            "windowsterminal",
            "wt",
            "Microsoft.Windows.PowerShell",
            "Microsoft.PowerShell",
            "Microsoft.PowerShellPreview",
            "Microsoft.WindowsTerminal",
            "Microsoft.WindowsTerminalPreview",
            "Microsoft.WindowsTerminalCanary",
        ]
        .iter()
        .any(|utility| audio::same_executable(utility, name))
        && !["voicemeeter", "VB-Audio.Voicemeeter"]
            .iter()
            .any(|prefix| {
                name.get(..prefix.len())
                    .is_some_and(|part| part.eq_ignore_ascii_case(prefix))
            })
}

fn media_stream(stream: &Stream, players: &[Player]) -> bool {
    stream.media_fallback() || players.iter().any(|p| stream.matches(&p.app))
}

pub(super) struct Player {
    pub key: u64,
    pub app: String,
    /// Replaced on every refresh, because Windows can keep an older session ten seconds behind.
    pub session: Session,
    /// The session that reports changes.
    origin: Session,
    pub untitled: bool,
    playing: bool,
    recent: u64,
    playback: Option<i64>,
}

impl Drop for Player {
    fn drop(&mut self) {
        if let Some(token) = self.playback {
            let _ = self.origin.RemovePlaybackInfoChanged(token);
        }
    }
}

/// Reports changes of the selected player.
pub(super) struct Selection {
    session: Session,
    metadata: Option<i64>,
    timeline: Option<i64>,
}

impl Selection {
    pub fn new(player: &Player, tx: &Sender<Event>) -> Self {
        let session = player.session.clone();
        let metadata = session
            .MediaPropertiesChanged(&handler(tx, Change::Metadata(player.key)))
            .ok();
        let timeline = session
            .TimelinePropertiesChanged(&handler(tx, Change::Timeline(player.key)))
            .ok();
        Self {
            session,
            metadata,
            timeline,
        }
    }
}

impl Drop for Selection {
    fn drop(&mut self) {
        if let Some(token) = self.metadata {
            let _ = self.session.RemoveMediaPropertiesChanged(token);
        }
        if let Some(token) = self.timeline {
            let _ = self.session.RemoveTimelinePropertiesChanged(token);
        }
    }
}

pub(super) struct Catalog {
    manager: Manager,
    sessions: Option<i64>,
    current: Option<i64>,
}

impl Catalog {
    pub fn new(manager: Manager, tx: &Sender<Event>) -> Self {
        let sessions = manager.SessionsChanged(&handler(tx, Change::Sources)).ok();
        let current = manager
            .CurrentSessionChanged(&handler(tx, Change::Sources))
            .ok();
        Self {
            manager,
            sessions,
            current,
        }
    }
}

impl Drop for Catalog {
    fn drop(&mut self) {
        if let Some(token) = self.sessions {
            let _ = self.manager.RemoveSessionsChanged(token);
        }
        if let Some(token) = self.current {
            let _ = self.manager.RemoveCurrentSessionChanged(token);
        }
    }
}

#[derive(Default)]
pub(super) struct Sources {
    pub players: Vec<Player>,
    pub streams: Vec<Stream>,
    current: Option<u64>,
    manual: Option<u64>,
}

impl Sources {
    pub fn refresh(
        &mut self,
        manager: &Manager,
        ignored: &[String],
        tx: &Sender<Event>,
    ) -> Result<()> {
        let sessions = manager.GetSessions()?;
        let current = manager.GetCurrentSession().ok();
        let mut next = Vec::new();
        self.current = None;
        for index in 0..sessions.Size()? {
            let session = sessions.GetAt(index)?;
            let Ok(id) = session.SourceAppUserModelId() else {
                continue;
            };
            let app = id.to_string_lossy();
            if !media_session(&app) || ignored.iter().any(|s| audio::same_executable(s, &app)) {
                continue;
            }
            // Sessions of another manager never compare equal. An app rarely has more than one.
            let mut player = if let Some(i) = self.players.iter().position(|p| p.app == app) {
                let mut player = self.players.remove(i);
                player.session = session;
                player
            } else {
                let key = ticket();
                let playback = session
                    .PlaybackInfoChanged(&handler(tx, Change::Sources))
                    .ok();
                Player {
                    key,
                    origin: session.clone(),
                    session,
                    app,
                    playing: false,
                    untitled: false,
                    playback,
                    recent: 0,
                }
            };
            let Ok(status) = player
                .session
                .GetPlaybackInfo()
                .and_then(|i| i.PlaybackStatus())
            else {
                continue;
            };
            if status == Status::Closed {
                continue;
            }
            if current.as_ref() == Some(&player.session) {
                self.current = Some(player.key);
            }
            if !player.playing && status == Status::Playing {
                player.recent = ticket();
            }
            player.playing = status == Status::Playing;
            next.push(player);
        }
        self.players = next;
        Ok(())
    }

    pub fn scan_audio(&mut self, ignored: &[String]) {
        let mut streams =
            audio::enumerate(ignored, |s| media_stream(s, &self.players)).unwrap_or_default();
        for stream in &mut streams {
            stream.key = self
                .streams
                .iter()
                .find(|s| s.id == stream.id)
                .map_or_else(ticket, |s| s.key);
        }
        self.streams = streams;
    }

    pub fn player(&self, key: u64) -> Option<&Player> {
        self.players.iter().find(|p| p.key == key)
    }

    fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.players.iter().map(|p| p.key).chain(
            self.streams
                .iter()
                .filter(|s| {
                    s.active
                        && s.media_fallback()
                        && !self.players.iter().any(|p| s.matches(&p.app))
                })
                .map(|s| s.key),
        )
    }

    pub fn count(&self) -> usize {
        self.keys().count()
    }

    pub fn cycle(&mut self, key: u64) {
        let next = {
            let mut keys = self.keys();
            keys.find(|k| *k == key)
                .and_then(|_| keys.next())
                .or_else(|| self.keys().next())
        };
        self.manual = next;
    }

    pub fn choose(&mut self, selected: u64) -> Option<u64> {
        if let Some(key) = self.manual
            && self.keys().any(|k| k == key)
        {
            return Some(key);
        }
        self.manual = None;
        let loudest = self
            .streams
            .iter()
            .filter(|s| s.active && s.peak > 0.0 && media_stream(s, &self.players))
            .max_by(|a, b| a.peak.total_cmp(&b.peak));
        let playing = self.players.iter().filter(|p| p.playing).max_by_key(|p| {
            (
                loudest.is_some_and(|s| s.matches(&p.app)),
                Some(p.key) == self.current,
                p.recent,
            )
        });
        if let Some(p) = playing
            && (!p.untitled || loudest.is_none())
        {
            return Some(p.key);
        }
        if let Some(stream) = loudest {
            return Some(
                self.players
                    .iter()
                    .filter(|p| stream.matches(&p.app))
                    .max_by_key(|p| (p.playing, Some(p.key) == self.current, p.recent))
                    .map_or(stream.key, |p| p.key),
            );
        }
        self.keys()
            .find(|k| *k == selected)
            .or(self.current.filter(|k| self.player(*k).is_some()))
            .or_else(|| self.players.iter().max_by_key(|p| p.recent).map(|p| p.key))
    }

    /// Everything that the app of this source plays. A browser has one stream per output
    /// or profile, and turning down only one of them would seem to do nothing.
    pub fn volume_targets(&self, key: u64) -> impl Iterator<Item = &Stream> {
        let app = self.player(key).map(|player| player.app.as_str());
        let name = self
            .streams
            .iter()
            .find(|stream| stream.key == key)
            .map(Stream::name);
        self.streams.iter().filter(move |stream| match app {
            Some(app) => stream.matches(app),
            None => name.is_some_and(|name| stream.name().eq_ignore_ascii_case(name)),
        })
    }

    pub fn stream(&self, key: u64) -> Option<&Stream> {
        let Some(player) = self.player(key) else {
            return self
                .streams
                .iter()
                .find(|s| s.key == key && s.active && s.media_fallback());
        };
        let mut matches = self.streams.iter().filter(|s| s.matches(&player.app));
        let stream = matches.next()?;
        // Multiple browser tabs and multiple endpoints both invalidate this binding.
        if matches.next().is_some()
            || self
                .players
                .iter()
                .any(|p| p.key != key && stream.matches(&p.app))
        {
            return None;
        }
        Some(stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_sessions_exclude_utilities_but_keep_media_hosts() {
        for app in [
            "",
            "PowerShell",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.EXE",
            "pwsh.exe",
            "Microsoft.PowerShell_8wekyb3d8bbwe!App",
            "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe!App",
            "voicemeeter8x64.exe",
            "VoicemeeterMacroButtons.exe",
        ] {
            assert!(!media_session(app), "{app}");
        }
        for app in [
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
            "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App",
            "Rustify.exe",
            "Brave",
            "OtherPlayer.exe",
        ] {
            assert!(media_session(app), "{app}");
        }
    }
}
