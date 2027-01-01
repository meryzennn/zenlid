//! Reads what is copied, for the history on the Shelf page.
//!
//! A program can mark a copy as private, as password managers do. Those are never read.
use std::{io, sync::mpsc, thread, time::Duration};
use windows::{
    Win32::{
        Foundation::{HGLOBAL, HLOCAL, HWND, LPARAM, LocalFree, WPARAM},
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, GetClipboardData,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
                RemoveClipboardFormatListener,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{CF_HDROP, CF_UNICODETEXT},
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
    core::{PCWSTR, w},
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

fn run(ready: &mpsc::Sender<u32>, publish: impl Fn(Copied)) {
    // SAFETY: The window belongs to this thread, which listens, pumps its messages and destroys
    // it. The names are terminated, and the message outlives each call.
    unsafe {
        let Ok(window) = CreateWindowExW(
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
        ) else {
            return;
        };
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

fn read(window: HWND) -> Option<Copied> {
    // The program that copies can still hold it for a moment.
    let clipboard = (1..=6).find_map(|attempt| {
        Open::new(window).or_else(|| {
            thread::sleep(Duration::from_millis(10 * attempt));
            None
        })
    })?;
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
