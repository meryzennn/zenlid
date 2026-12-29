use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    GlobalSystemMediaTransportControlsSessionTimelineProperties as Properties,
};
use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
use windows::core::Result;

use super::{Event, MediaCommand, MediaSnapshot, Pending, Session};

const TICKS: f64 = 10_000_000.0;

#[derive(Clone, Copy, PartialEq)]
struct Sample {
    updated: i64,
    start: i64,
    end: i64,
    position: i64,
    min: i64,
    max: i64,
}

impl Sample {
    fn read(props: &Properties) -> Result<Self> {
        Ok(Self {
            updated: props.LastUpdatedTime()?.UniversalTime,
            start: props.StartTime()?.Duration,
            end: props.EndTime()?.Duration,
            position: props.Position()?.Duration,
            min: props.MinSeekTime()?.Duration,
            max: props.MaxSeekTime()?.Duration,
        })
    }

    fn range(self) -> Option<(i64, i64)> {
        let min = self.start.max(self.min);
        // Some players advertise seeking but only supply start/end.
        let max = if self.max == 0 && self.min == 0 {
            self.end
        } else {
            self.max.min(self.end)
        };
        (max > min).then_some((min, max))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Timeline {
    sample: Sample,
    at: Instant,
    base: f64,
    rate: f64,
    duration: f64,
}

impl Timeline {
    fn anchor(
        sample: Sample,
        now: Instant,
        wall: i64,
        rate: f64,
        previous: Option<Self>,
    ) -> Option<Self> {
        let span = sample.end.checked_sub(sample.start)?;
        if span <= 0 || !(sample.start..=sample.end).contains(&sample.position) || !rate.is_finite()
        {
            return None;
        }
        let duration = span as f64 / TICKS;
        if let Some(old) = previous
            && old.sample.updated == sample.updated
            && old.sample.position == sample.position
        {
            // A status/rate event may carry the old timeline. Do not apply its age again.
            if old.rate == rate && old.sample == sample {
                return Some(old);
            }
            let base = old.position(now).min(duration);
            return Some(Self {
                sample,
                at: now,
                base,
                rate,
                duration,
            });
        }
        let age = wall.checked_sub(sample.updated)? as f64 / TICKS;
        if sample.updated <= 0 || !(-1.0..=duration.min(300.0) + 1.0).contains(&age) {
            return None;
        }
        let base = (sample.position - sample.start) as f64 / TICKS + age.max(0.0) * rate;
        Some(Self {
            sample,
            at: now,
            base: base.clamp(0.0, duration),
            rate,
            duration,
        })
    }

    pub fn position(self, now: Instant) -> f64 {
        let elapsed = now.saturating_duration_since(self.at).as_secs_f64();
        (self.base + elapsed * self.rate).clamp(0.0, self.duration)
    }

    pub fn reaches(self, seconds: f64, now: Instant) -> Option<Instant> {
        let left = (seconds - self.position(now)) / self.rate;
        // Also fails for a paused player, where nothing is left or the wait is endless.
        let left = Duration::try_from_secs_f64(left).ok()?;
        now.checked_add(left)
    }

    fn seek(self, seconds: f64) -> Option<i64> {
        let (min, max) = self.sample.range()?;
        if !seconds.is_finite() {
            return None;
        }
        let offset = (seconds.clamp(0.0, self.duration) * TICKS).round() as i64;
        Some(self.sample.start.saturating_add(offset).clamp(min, max))
    }
}

pub(super) fn update(session: &Session, state: &mut MediaSnapshot, resume: bool) -> Result<()> {
    let info = session.GetPlaybackInfo()?;
    let status = info.PlaybackStatus()?;
    state.playing = status == Status::Playing;
    let rate = if state.playing {
        info.PlaybackRate().and_then(|v| v.Value()).unwrap_or(1.0)
    } else {
        0.0
    };
    let previous = if resume { None } else { state.timeline };
    state.timeline = session
        .GetTimelineProperties()
        .and_then(|p| Sample::read(&p))
        .ok()
        .filter(|sample| state.obsolete.is_none_or(|old| old.sample != *sample))
        .and_then(|sample| {
            state.obsolete = None;
            // SAFETY: This clock returns a FILETIME by value, in the same epoch as WinRT.
            let time = unsafe { GetSystemTimePreciseAsFileTime() };
            let wall = (i64::from(time.dwHighDateTime) << 32) | i64::from(time.dwLowDateTime);
            Timeline::anchor(sample, Instant::now(), wall, rate, previous)
        });
    state.duration = state.timeline.map(|t| t.duration);
    let controls = info.Controls().ok();
    let enabled = |flag: Result<bool>| flag.unwrap_or(false);
    state.can_previous = controls
        .as_ref()
        .is_some_and(|c| enabled(c.IsPreviousEnabled()));
    state.can_next = controls
        .as_ref()
        .is_some_and(|c| enabled(c.IsNextEnabled()));
    state.toggle = controls
        .as_ref()
        .is_some_and(|c| enabled(c.IsPlayPauseToggleEnabled()));
    state.can_toggle = state.toggle
        || controls.as_ref().is_some_and(|c| {
            if state.playing {
                enabled(c.IsPauseEnabled())
            } else {
                enabled(c.IsPlayEnabled())
            }
        });
    state.can_seek = state.timeline.and_then(|t| t.sample.range()).is_some()
        && controls
            .as_ref()
            .is_some_and(|c| enabled(c.IsPlaybackPositionEnabled()));
    state.shuffle = controls
        .as_ref()
        .filter(|c| enabled(c.IsShuffleEnabled()))
        .and_then(|_| info.IsShuffleActive().and_then(|v| v.Value()).ok());
    state.repeat = controls
        .as_ref()
        .filter(|c| enabled(c.IsRepeatEnabled()))
        .and_then(|_| info.AutoRepeatMode().and_then(|v| v.Value()).ok())
        .and_then(|mode| match mode {
            Repeat::None => Some("Off".into()),
            Repeat::List => Some("All".into()),
            Repeat::Track => Some("One".into()),
            _ => None,
        });
    Ok(())
}

pub(super) fn control(
    session: &Session,
    state: &MediaSnapshot,
    cmd: MediaCommand,
    send: Sender<Event>,
    ticket: u64,
) -> Option<Pending> {
    let mut seek = None;
    let op = match cmd {
        MediaCommand::Previous if state.can_previous => session.TrySkipPreviousAsync(),
        MediaCommand::Next if state.can_next => session.TrySkipNextAsync(),
        MediaCommand::Toggle if state.toggle => session.TryTogglePlayPauseAsync(),
        MediaCommand::Toggle if state.can_toggle && state.playing => session.TryPauseAsync(),
        MediaCommand::Toggle if state.can_toggle => session.TryPlayAsync(),
        MediaCommand::Shuffle => session.TryChangeShuffleActiveAsync(!state.shuffle?),
        MediaCommand::Repeat => {
            session.TryChangeAutoRepeatModeAsync(match state.repeat.as_deref()? {
                "Off" => Repeat::List,
                "All" => Repeat::Track,
                _ => Repeat::None,
            })
        }
        MediaCommand::Seek(seconds) if state.can_seek => {
            let mut requested = state.timeline?;
            let target = requested.seek(seconds)?;
            requested.base = (target - requested.sample.start) as f64 / TICKS;
            requested.at = Instant::now();
            seek = Some(requested);
            session.TryChangePlaybackPositionAsync(target)
        }
        _ => return None,
    }
    .ok()?;
    op.when(move |result| {
        let _ = send.send(Event::Controlled(
            ticket,
            seek.filter(|_| result.unwrap_or(false)),
        ));
    })
    .ok()?;
    Some(Pending::new(move || op.Cancel()))
}

pub(super) fn apply_seek(state: &mut MediaSnapshot, sought: Timeline) {
    if let Some(current) = state.timeline
        && current.sample == sought.sample
        && current.at <= sought.at
    {
        state.timeline = Some(sought);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL: i64 = 100_000_000_000;
    const READING: Sample = Sample {
        updated: WALL - 2_000_000,
        start: 0,
        end: 500_000_000,
        position: 20_000_000,
        min: 0,
        max: 500_000_000,
    };

    #[test]
    fn rate_pause_and_resume_do_not_reapply_latency() {
        let now = Instant::now();
        let playing = Timeline::anchor(READING, now, WALL, 1.5, None).unwrap();
        let pause = now + Duration::from_millis(600);
        assert!((playing.position(pause) - 3.2).abs() < 1e-6);
        let paused =
            Timeline::anchor(READING, pause, WALL + 6_000_000, 0.0, Some(playing)).unwrap();
        let resume = pause + Duration::from_secs(15);
        assert!((paused.position(resume) - 3.2).abs() < 1e-6);
        let resumed =
            Timeline::anchor(READING, resume, WALL + 156_000_000, 2.0, Some(paused)).unwrap();
        assert!((resumed.position(resume + Duration::from_secs(1)) - 5.2).abs() < 1e-6);
        assert_eq!(resumed.position(resume + Duration::from_secs(30)), 50.0);
    }

    #[test]
    fn seek_respects_host_origin_and_partial_range_and_rejects_stale_samples() {
        let now = Instant::now();
        let sample = Sample {
            start: 10_000_000,
            min: 15_000_000,
            max: 90_000_000,
            ..READING
        };
        let t = Timeline::anchor(sample, now, WALL, 1.0, None).unwrap();
        assert_eq!(t.seek(-1.0), Some(15_000_000));
        assert_eq!(t.seek(3.0), Some(40_000_000));
        assert_eq!(t.seek(11.0), Some(90_000_000));
        assert_eq!(t.seek(f64::NAN), None);
        assert!(Timeline::anchor(sample, now, WALL + 4_000_000_000, 1.0, None).is_none());
        assert!(
            Timeline::anchor(
                Sample {
                    end: i64::MIN,
                    ..sample
                },
                now,
                WALL,
                1.0,
                None
            )
            .is_none()
        );
    }
}
