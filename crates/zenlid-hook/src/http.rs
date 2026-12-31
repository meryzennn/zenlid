//! Small HTTPS requests through the client that Windows brings along.

use std::{ffi::c_void, io, ptr::null_mut};
use windows::{
    Win32::Networking::WinHttp::*,
    core::{HSTRING, PCWSTR, w},
};

const LIMIT: usize = 2 * 1024 * 1024;
const TIMEOUT_MS: i32 = 10_000;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> io::Result<Self> {
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Each handle comes from WinHTTP and is closed once.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub struct Reply {
    pub status: u32,
    /// Seconds to wait before the next request.
    pub retry_after: Option<u32>,
    pub body: Vec<u8>,
}

/// Fetches a path from a host. Only a complete answer with status 200 counts.
pub fn get(host: &str, path: &str) -> io::Result<Vec<u8>> {
    let reply = request(host, path)?;
    if reply.status != 200 {
        return Err(io::Error::other(format!("status {}", reply.status)));
    }
    Ok(reply.body)
}

/// Blocks for a few seconds at worst, so keep it off UI threads. Redirects are not followed.
pub fn request(host: &str, path: &str) -> io::Result<Reply> {
    let mut body = Vec::new();
    let (status, retry_after) = fetch(host, path, false, LIMIT, |part| {
        body.extend_from_slice(part);
        Ok(())
    })?;
    Ok(Reply {
        status,
        retry_after,
        body,
    })
}

/// Hands out a file in parts. GitHub redirects to its storage, and WinHTTP only follows that
/// from HTTPS to HTTPS.
pub fn download(
    host: &str,
    path: &str,
    limit: usize,
    save: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<()> {
    match fetch(host, path, true, limit, save)? {
        (200, _) => Ok(()),
        (status, _) => Err(io::Error::other(format!("status {status}"))),
    }
}

fn fetch(
    host: &str,
    path: &str,
    follow: bool,
    limit: usize,
    mut save: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<(u32, Option<u32>)> {
    let agent = concat!(
        "Zenlid/",
        env!("CARGO_PKG_VERSION"),
        " (https://github.com/meryzennn/zenlid)"
    );
    // SAFETY: All strings are terminated and outlive the synchronous calls that read them.
    // Handles close in reverse order. Every buffer is passed with its own length.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            &HSTRING::from(agent),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS)?;
        let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            &HSTRING::from(path),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy = if follow {
            WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP
        } else {
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER
        };
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&policy.to_ne_bytes()),
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, null_mut())?;
        let number = |header| {
            let mut value = 0u32;
            let mut size = size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                request.0,
                header | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&raw mut value).cast()),
                &mut size,
                null_mut(),
            )
            .map(|()| value)
        };
        let status = number(WINHTTP_QUERY_STATUS_CODE)?;
        let retry_after = number(WINHTTP_QUERY_RETRY_AFTER).ok();
        let mut total = 0;
        let mut chunk = [0u8; 8192];
        loop {
            let mut read = 0;
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut read,
            )?;
            if read == 0 {
                return Ok((status, retry_after));
            }
            total += read as usize;
            if total > limit {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            save(&chunk[..read as usize])?;
        }
    }
}
