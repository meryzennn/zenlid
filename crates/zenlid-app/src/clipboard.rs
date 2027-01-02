//! Reads what is copied, for the history on the Shelf page, and copies screenshots.
//!
//! A program can mark a copy as private, as password managers do. Those are never read.
use std::{io, ptr, sync::mpsc, thread, time::Duration};
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HLOCAL, HWND, LPARAM, LocalFree, WPARAM},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
                RemoveClipboardFormatListener, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{CF_DIB, CF_HDROP, CF_UNICODETEXT},
            Threading::GetCurrentThreadId,
        },
        UI::{
            Shell::{DragQueryFileW, HDROP},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
                PostThreadMessageW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_QUIT,
            },
        },
    },
    core::{Error, PCWSTR, Result, w},
};
use zenlid_core::clips::{Copied, MAX_TEXT};

/// Dropping it ends the watch.
pub struct Clipboard {
    thread: u32,
    worker: Option<thread::JoinHandle<()>>,
}

impl Clipboard {
    /// Reports every copy from now on.
    pub fn start(publish: impl Fn(Copied) + Send + 'static) -> io::Result<Self> {
        let (ready, started) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("zenlid-clipboard".into())
            .spawn(move || run(&ready, publish))?;
        // Nothing is sent when the window could not be made.
        let thread = started.recv().map_err(io::Error::other)?;
        Ok(Self {
            thread,
            worker: Some(worker),
        })
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        // SAFETY: The thread has a message queue and runs until it gets this message.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// A window that nobody sees, for a thread that has none. The caller destroys it.
fn hidden_window() -> Result<HWND> {
    // SAFETY: The class belongs to Windows, and its name is terminated.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
    }
}

fn run(ready: &mpsc::Sender<u32>, publish: impl Fn(Copied)) {
    let Ok(window) = hidden_window() else { return };
    // SAFETY: The window belongs to this thread, which listens, pumps its messages and destroys
    // it. The message outlives each call.
    unsafe {
        if AddClipboardFormatListener(window).is_ok() {
            let _ = ready.send(GetCurrentThreadId());
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                if message.message == WM_CLIPBOARDUPDATE {
                    if let Some(copied) = read(window) {
                        publish(copied);
                    }
                } else {
                    DispatchMessageW(&message);
                }
            }
            let _ = RemoveClipboardFormatListener(window);
        }
        let _ = DestroyWindow(window);
    }
}

/// An open clipboard.
pub struct Open(());

impl Open {
    pub fn new(window: HWND) -> Option<Self> {
        // SAFETY: Windows checks the window. Dropping the value closes the clipboard again.
        unsafe { OpenClipboard(Some(window)) }
            .ok()
            .map(|()| Self(()))
    }

    /// The text, unless it has more than `most` UTF-16 units.
    pub fn text(&self, most: usize) -> Option<String> {
        let units = self.data(CF_UNICODETEXT.0.into(), |bytes| {
            let (units, _) = bytes.as_chunks::<2>();
            let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
            let ends = units.take_while(|unit| *unit != 0);
            ends.take(most + 1).collect::<Vec<u16>>()
        })?;
        (units.len() <= most).then(|| String::from_utf16_lossy(&units))
    }

    fn files(&self) -> Option<Vec<String>> {
        // SAFETY: The clipboard owns the list and keeps it while it is open. Each buffer has the
        // length that the shell reported, and the terminator.
        unsafe {
            let list = HDROP(GetClipboardData(CF_HDROP.0.into()).ok()?.0);
            let paths = (0..DragQueryFileW(list, u32::MAX, None)).filter_map(|index| {
                let mut name = vec![0; DragQueryFileW(list, index, None) as usize + 1];
                let length = DragQueryFileW(list, index, Some(&mut name)) as usize;
                String::from_utf16(&name[..length]).ok()
            });
            Some(paths.collect())
        }
    }

    /// Whether the program that copied this wants it kept out of histories.
    fn private(&self) -> bool {
        // SAFETY: The names are terminated, and the calls take plain numbers.
        let format = |name: PCWSTR| unsafe { RegisterClipboardFormatW(name) };
        // SAFETY: As above.
        let has = |name| unsafe { IsClipboardFormatAvailable(format(name)) }.is_ok();
        let allowed = || {
            let flag = self.data(format(w!("CanIncludeInClipboardHistory")), |bytes| {
                bytes.iter().take(4).any(|byte| *byte != 0)
            });
            flag.unwrap_or(true)
        };
        has(w!("ExcludeClipboardContentFromMonitorProcessing"))
            || has(w!("Clipboard Viewer Ignore"))
            || !allowed()
    }

    fn data<R>(&self, format: u32, read: impl FnOnce(&[u8]) -> R) -> Option<R> {
        // SAFETY: The clipboard owns the memory and keeps it while it is open. It is read within
        // the size of its block and unlocked again.
        unsafe {
            let block = HGLOBAL(GetClipboardData(format).ok()?.0);
            let start = GlobalLock(block).cast::<u8>();
            if start.is_null() {
                return None;
            }
            let result = read(std::slice::from_raw_parts(start, GlobalSize(block)));
            let _ = GlobalUnlock(block);
            Some(result)
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: This value opened the clipboard on this thread.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

/// Replaces what is on the clipboard with one copy in several formats, the best one first.
pub fn put(window: HWND, formats: &[(u32, &[u8])]) -> Result<()> {
    let _clipboard = Open::new(window).ok_or_else(Error::from_thread)?;
    // SAFETY: The clipboard is open. Every block has room for its bytes, and belongs to the
    // clipboard after success.
    unsafe {
        EmptyClipboard()?;
        for (format, bytes) in formats {
            let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            let target = GlobalLock(block);
            let stored = if target.is_null() {
                Err(Error::from_thread())
            } else {
                ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
                let _ = GlobalUnlock(block);
                SetClipboardData(*format, Some(HANDLE(block.0)))
            };
            if let Err(error) = stored {
                let _ = GlobalFree(Some(block));
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Copies a picture from a thread without a window: as PNG, and as a bitmap for programs that
/// do not know that.
pub fn put_picture(png: &[u8], bitmap: &[u8]) -> Result<()> {
    let window = hidden_window()?;
    // SAFETY: The name is terminated.
    let name = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    let result = patiently(|| put(window, &[(name, png), (CF_DIB.0.into(), bitmap)]).ok());
    // SAFETY: The window belongs to this thread. The clipboard keeps what it was given.
    unsafe {
        let _ = DestroyWindow(window);
    }
    result.ok_or_else(Error::from_thread)
}

/// Another program can hold the clipboard for a moment.
fn patiently<T>(attempt: impl Fn() -> Option<T>) -> Option<T> {
    (1..=6).find_map(|count| {
        attempt().or_else(|| {
            thread::sleep(Duration::from_millis(10 * count));
            None
        })
    })
}

fn read(window: HWND) -> Option<Copied> {
    let clipboard = patiently(|| Open::new(window))?;
    if clipboard.private() {
        return None;
    }
    // SAFETY: The call takes a plain number.
    if unsafe { IsClipboardFormatAvailable(CF_HDROP.0.into()) }.is_ok() {
        return clipboard.files().map(Copied::Files);
    }
    clipboard.text(MAX_TEXT).map(Copied::Text)
}

/// Encrypts for this Windows account only.
pub fn seal(bytes: &[u8]) -> Option<Vec<u8>> {
    crypt(bytes, |input, output| {
        // SAFETY: Both blobs are live for the call, and Windows allocates the result.
        unsafe {
            CryptProtectData(
                input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                output,
            )
        }
    })
}

pub fn unseal(bytes: &[u8]) -> Option<Vec<u8>> {
    crypt(bytes, |input, output| {
        // SAFETY: Both blobs are live for the call, and Windows allocates the result.
        unsafe {
            CryptUnprotectData(
                input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                output,
            )
        }
    })
}

fn crypt(
    bytes: &[u8],
    work: impl FnOnce(&CRYPT_INTEGER_BLOB, &mut CRYPT_INTEGER_BLOB) -> windows::core::Result<()>,
) -> Option<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().ok()?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    work(&input, &mut output).ok()?;
    // SAFETY: After success the block has that many bytes and belongs to us until it is freed.
    unsafe {
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_history_opens_again_and_does_not_show_its_text() {
        let text = b"a secret that somebody copied";
        let sealed = seal(text).unwrap();
        assert!(!sealed.windows(6).any(|part| part == b"secret"));
        assert_eq!(unseal(&sealed).unwrap(), text);
        assert!(unseal(text).is_none() && unseal(&[]).is_none());
    }
}
