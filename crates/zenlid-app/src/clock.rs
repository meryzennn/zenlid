use windows::{
    Win32::{
        Globalization::{
            ENUM_DATE_FORMATS_FLAGS, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
        },
        System::SystemInformation::GetLocalTime,
    },
    core::{PCWSTR, w},
};

#[derive(Default, PartialEq, Eq)]
pub struct Clock {
    pub date: String,
    pub time: String,
}

impl Clock {
    pub fn read() -> (Self, u32) {
        let mut date = [0; 48];
        let mut time = [0; 48];
        // SAFETY: The time is returned by value. The two writable arrays remain
        // alive for the formatting calls, and the fixed format is NUL-terminated.
        let (local, date_chars, time_chars) = unsafe {
            let local = GetLocalTime();
            let date_chars = GetDateFormatEx(
                w!("en-US"),
                ENUM_DATE_FORMATS_FLAGS(0),
                Some(&local),
                w!("ddd d MMM"),
                Some(&mut date),
                PCWSTR::null(),
            );
            let time_chars = GetTimeFormatEx(
                PCWSTR::null(),
                TIME_NOSECONDS,
                Some(&local),
                PCWSTR::null(),
                Some(&mut time),
            );
            (local, date_chars, time_chars)
        };
        let date = String::from_utf16_lossy(&date[..(date_chars - 1).max(0) as usize]);
        let time = if time_chars > 1 {
            String::from_utf16_lossy(&time[..time_chars as usize - 1])
        } else {
            format!("{:02}:{:02}", local.wHour, local.wMinute)
        };
        (
            Self { date, time },
            next_minute_ms(local.wSecond, local.wMilliseconds),
        )
    }
}

fn next_minute_ms(seconds: u16, milliseconds: u16) -> u32 {
    60_000 - u32::from(seconds) * 1000 - u32::from(milliseconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_updates_at_the_next_minute() {
        assert_eq!(next_minute_ms(0, 0), 60_000);
        assert_eq!(next_minute_ms(18, 250), 41_750);
        assert_eq!(next_minute_ms(59, 999), 1);
    }
}
