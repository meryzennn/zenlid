use std::sync::atomic::{AtomicU8, Ordering};
use windows::{
    Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        Globalization::{
            ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
        },
        System::{
            SystemInformation::GetLocalTime,
            Time::{FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx},
        },
    },
    core::{PCWSTR, w},
};

/// Hours on the clock, or 0 for the format of Windows.
static HOURS: AtomicU8 = AtomicU8::new(0);

/// Takes `12`, `24` or anything else for the format of Windows.
pub fn follow(hours: &str) {
    HOURS.store(hours.parse().unwrap_or(0), Ordering::Relaxed);
}

#[derive(Default, PartialEq, Eq)]
pub struct Clock {
    pub date: String,
    pub time: String,
}

impl Clock {
    pub fn read() -> (Self, u32) {
        let mut date = [0; 48];
        // SAFETY: The time is returned by value. The writable array remains alive
        // for the formatting call, and the fixed format is NUL-terminated.
        let (local, date_chars) = unsafe {
            let local = GetLocalTime();
            let date_chars = GetDateFormatEx(
                w!("en-US"),
                ENUM_DATE_FORMATS_FLAGS(0),
                Some(&local),
                w!("ddd, d MMM"),
                Some(&mut date),
                PCWSTR::null(),
            );
            (local, date_chars)
        };
        let date = String::from_utf16_lossy(&date[..(date_chars - 1).max(0) as usize]);
        (
            Self {
                date,
                time: label(&local),
            },
            next_minute_ms(local.wSecond, local.wMilliseconds),
        )
    }
}

/// Hours and minutes in the format of the user.
pub fn label(local: &SYSTEMTIME) -> String {
    match HOURS.load(Ordering::Relaxed) {
        12 => {
            let half = if local.wHour < 12 { "AM" } else { "PM" };
            return format!(
                "{}:{:02} {half}",
                (local.wHour + 11) % 12 + 1,
                local.wMinute
            );
        }
        24 => return format!("{:02}:{:02}", local.wHour, local.wMinute),
        _ => {}
    }
    let mut time = [0; 48];
    // SAFETY: The input and the writable array remain alive for the formatting call.
    let chars = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(local),
            PCWSTR::null(),
            Some(&mut time),
        )
    };
    if chars > 1 {
        String::from_utf16_lossy(&time[..chars as usize - 1])
    } else {
        format!("{:02}:{:02}", local.wHour, local.wMinute)
    }
}

/// The time of day at a place, from Unix seconds that already include its offset.
pub fn hour(shifted: i64) -> String {
    utc(shifted).map_or_else(String::new, |at| label(&at))
}

/// The day of the week from Unix seconds that already include an offset. Sunday is 0.
pub fn weekday(shifted: i64) -> usize {
    // The first of January 1970 was a Thursday.
    (shifted.div_euclid(86_400) + 4).rem_euclid(7) as usize
}

fn utc(unix: i64) -> Option<SYSTEMTIME> {
    let ticks = u64::try_from(unix.checked_add(11_644_473_600)?)
        .ok()?
        .checked_mul(10_000_000)?;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    // SAFETY: The input and output are distinct initialized values.
    unsafe { FileTimeToSystemTime(&file, &mut utc) }.ok()?;
    Some(utc)
}

/// Converts Unix seconds to the current time zone.
pub fn local_time(unix: i64) -> Option<SYSTEMTIME> {
    let utc = utc(unix)?;
    let mut local = SYSTEMTIME::default();
    // SAFETY: The output is a distinct initialized value. Windows supplies the current zone.
    unsafe { SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut local) }.ok()?;
    Some(local)
}

/// Seconds between UTC and the local clocks at a moment.
pub fn offset(unix: i64) -> i64 {
    let mut shifted = FILETIME::default();
    let local = local_time(unix);
    // SAFETY: The input and output are distinct initialized values.
    if local.is_none_or(|local| unsafe { SystemTimeToFileTime(&local, &mut shifted) }.is_err()) {
        return 0;
    }
    let ticks = u64::from(shifted.dwHighDateTime) << 32 | u64::from(shifted.dwLowDateTime);
    (ticks / 10_000_000) as i64 - 11_644_473_600 - unix
}

/// The local date as one number, such as 20261229.
pub fn day(unix: i64) -> u32 {
    local_time(unix).map_or(0, |at| {
        u32::from(at.wYear) * 10_000 + u32::from(at.wMonth) * 100 + u32::from(at.wDay)
    })
}

fn next_minute_ms(seconds: u16, milliseconds: u16) -> u32 {
    60_000 - u32::from(seconds) * 1000 - u32::from(milliseconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_follow_the_calendar() {
        // 29 December 2026 is a Tuesday, also in its last second.
        assert_eq!([weekday(1_798_502_400), weekday(1_798_588_799)], [2, 2]);
        assert_eq!(weekday(-1), 3);
    }

    #[test]
    fn local_clocks_are_whole_quarters_away_from_utc() {
        let offset = offset(1_798_502_400);
        assert_eq!(offset % 900, 0);
        assert!((-12 * 3600..=14 * 3600).contains(&offset));
    }

    #[test]
    fn clock_updates_at_the_next_minute() {
        assert_eq!(next_minute_ms(0, 0), 60_000);
        assert_eq!(next_minute_ms(18, 250), 41_750);
        assert_eq!(next_minute_ms(59, 999), 1);
    }
}
