use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{E_FAIL, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, WPARAM},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{
            FindWindowExW, GetPropW, PostMessageW, RegisterWindowMessageW, RemovePropW, SetPropW,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};
use zenlid_hook::user::user_sid;

pub const WINDOW_CLASS: PCWSTR = w!("Zenlid.Preview");

pub struct Primary {
    _mutex: OwnedHandle,
    marker: HSTRING,
    pub open_message: u32,
}

impl Primary {
    pub fn start() -> Result<Option<Self>> {
        let sid = user_sid()?;
        let name = HSTRING::from(format!(r"Local\Zenlid.Preview.{sid}"));
        let marker = HSTRING::from(format!("Zenlid.Preview.Open.{sid}"));
        // SAFETY: The message name is a valid NUL-terminated string.
        let open_message = unsafe { RegisterWindowMessageW(&marker) };
        if open_message == 0 {
            return Err(Error::from_thread());
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let (mutex, exists) = open_mutex(&name)?;
            if !exists {
                return Ok(Some(Self {
                    _mutex: mutex,
                    marker,
                    open_message,
                }));
            }
            drop(mutex);
            if notify_existing(&marker, open_message) {
                return Ok(None);
            }
            if Instant::now() >= deadline {
                return Err(Error::new(
                    E_FAIL,
                    "The running Zenlid preview could not be reached",
                ));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    pub fn announce(&self, hwnd: HWND) -> Result<()> {
        // SAFETY: The property belongs to this live HWND and stores its handle as a marker.
        unsafe { SetPropW(hwnd, &self.marker, Some(HANDLE(hwnd.0))) }
    }

    pub fn withdraw(&self, hwnd: HWND) {
        // SAFETY: Called during destruction of our HWND, while its properties are live.
        unsafe {
            let _ = RemovePropW(hwnd, &self.marker);
        }
    }
}

fn notify_existing(marker: &HSTRING, message: u32) -> bool {
    let mut after = None;
    // SAFETY: Enumerate top-level windows by class. Only windows bearing the per-user
    // marker receive a message, and both message arguments are plain zero values.
    unsafe {
        while let Ok(hwnd) = FindWindowExW(None, after, WINDOW_CLASS, PCWSTR::null()) {
            if GetPropW(hwnd, marker) == HANDLE(hwnd.0)
                && PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0)).is_ok()
            {
                return true;
            }
            after = Some(hwnd);
        }
    }
    false
}

fn open_mutex(name: &HSTRING) -> Result<(OwnedHandle, bool)> {
    // SAFETY: A successful call yields an owned handle. Read the existing-object
    // indicator immediately before transferring handle ownership to Rust.
    unsafe {
        let handle = CreateMutexW(None, false, name)?;
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        Ok((OwnedHandle::from_raw_handle(handle.0), exists))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_mutex_is_detected_and_released() {
        let name = HSTRING::from(format!(r"Local\Zenlid.MutexTest.{}", std::process::id()));
        let (first, exists) = open_mutex(&name).unwrap();
        assert!(!exists);
        let (second, exists) = open_mutex(&name).unwrap();
        assert!(exists);
        drop((first, second));
        let (_fresh, exists) = open_mutex(&name).unwrap();
        assert!(!exists);
    }
}
