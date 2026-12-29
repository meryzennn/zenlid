//! Asks Open-Meteo for the forecast twice an hour while the Weather page is on.

use crate::runtime::unix_now;
use std::{
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};
use windows::{
    Devices::Geolocation::{GeolocationAccessStatus, Geolocator},
    Foundation::TimeSpan,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};
use zenlid_core::weather::{FORECAST_HOST, Forecast, Source, forecast_path};
use zenlid_hook::http;

const REFRESH: i64 = 30 * 60;
const RETRY: i64 = 2 * 60;

pub enum Report {
    Forecast(Forecast),
    /// No answer. The last forecast still stands.
    Offline,
    /// Windows does not share the position.
    NoLocation,
}

/// Reports until the returned handle is dropped. A message asks for a check, such as
/// after the PC wakes up.
pub fn start(
    source: Source,
    known: Option<i64>,
    report: impl Fn(Report) + Send + 'static,
) -> Sender<()> {
    let (handle, wake) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("zenlid-weather".into())
        .spawn(move || {
            let mut due = known.map_or(0, |at| at + REFRESH);
            let mut failures = 0;
            loop {
                let now = unix_now();
                // The second case is a clock that was set back.
                if now >= due || due - now > REFRESH {
                    let result = fetch(source);
                    failures = if matches!(result, Report::Forecast(_)) {
                        0
                    } else {
                        failures + 1
                    };
                    due = unix_now()
                        + match failures {
                            0 => REFRESH,
                            n => (RETRY << (n - 1).min(4)).min(REFRESH),
                        };
                    // The feature may have been turned off during the request.
                    if wake.try_recv() == Err(mpsc::TryRecvError::Disconnected) {
                        return;
                    }
                    report(result);
                }
                let wait = u64::try_from(due - unix_now()).unwrap_or(0);
                match wake.recv_timeout(Duration::from_secs(wait)) {
                    // The network is likely back after waking up.
                    Ok(()) if failures > 0 => due = 0,
                    Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
    handle
}

fn fetch(source: Source) -> Report {
    let (latitude, longitude) = match source {
        Source::Place(latitude, longitude) => (latitude, longitude),
        Source::Windows => match position() {
            Some(position) => position,
            None => return Report::NoLocation,
        },
    };
    http::get(FORECAST_HOST, &forecast_path(latitude, longitude))
        .ok()
        .and_then(|bytes| Forecast::parse(&bytes, unix_now(), latitude, longitude))
        .map_or(Report::Offline, Report::Forecast)
}

/// The rough position, if the user lets desktop apps have it.
fn position() -> Option<(f64, f64)> {
    // SAFETY: This worker owns its apartment and balances a successful start below.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.ok()?;
    let seconds = |n: i64| TimeSpan {
        Duration: n * 10_000_000,
    };
    let found = (|| {
        if Geolocator::RequestAccessAsync()?.join()? != GeolocationAccessStatus::Allowed {
            return Ok(None);
        }
        let position = Geolocator::new()?
            .GetGeopositionAsyncWithAgeAndTimeout(seconds(REFRESH), seconds(20))?
            .join()?;
        let at = position.Coordinate()?.Point()?.Position()?;
        // An exact position is never needed, so it is not kept either.
        let round = |degrees: f64| (degrees * 100.0).round() / 100.0;
        windows::core::Result::Ok(Some((round(at.Latitude), round(at.Longitude))))
    })();
    // SAFETY: All interfaces are released, and the start above succeeded on this thread.
    unsafe {
        RoUninitialize();
    }
    found.ok().flatten()
}
