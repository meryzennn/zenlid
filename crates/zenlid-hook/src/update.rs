//! Fetches a new version from GitHub and hands over to its installer.
//!
//! The hash comes from GitHub over HTTPS, like the file. It catches a broken or swapped
//! download, but it is no signature: whoever controls the repository controls the update.

use crate::http;
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};
use windows::Win32::Security::Cryptography::*;
pub use zenlid_core::version::Release;
use zenlid_core::version::{HOST, INSTALLER, PATH, newest};

const LIMIT: usize = 64 * 1024 * 1024;

/// A newer version, or nothing. Blocks, so keep it off UI threads.
pub fn latest() -> io::Result<Option<Release>> {
    let unreachable = |_| io::Error::other("GitHub cannot be reached. Try again later.");
    let answer = http::get(HOST, PATH).map_err(unreachable)?;
    newest(&answer, env!("CARGO_PKG_VERSION"))
        .map_err(|_| io::Error::other("GitHub sent an answer that Zenlid does not understand."))
}

struct Hash(BCRYPT_HASH_HANDLE);

impl Hash {
    fn new() -> io::Result<Self> {
        let mut hash = BCRYPT_HASH_HANDLE::default();
        // SAFETY: The pseudo handle needs no cleanup, and the result is a local handle.
        unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut hash, None, None, 0) }.ok()?;
        Ok(Self(hash))
    }

    fn add(&mut self, bytes: &[u8]) -> io::Result<()> {
        // SAFETY: The hash is live, and the slice is only read.
        unsafe { BCryptHashData(self.0, bytes, 0) }.ok()?;
        Ok(())
    }

    fn finish(self) -> io::Result<[u8; 32]> {
        let mut bytes = [0; 32];
        // SAFETY: SHA-256 fills exactly this buffer.
        unsafe { BCryptFinishHash(self.0, &mut bytes, 0) }.ok()?;
        Ok(bytes)
    }
}

impl Drop for Hash {
    fn drop(&mut self) {
        // SAFETY: This value owns the handle.
        unsafe {
            let _ = BCryptDestroyHash(self.0);
        }
    }
}

fn folder() -> io::Result<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("Zenlid").join("update"))
        .ok_or_else(|| io::Error::other("Windows Local AppData is unavailable."))
}

/// Saves the installer once its hash is right. A wrong file is deleted.
pub fn download(release: &Release) -> io::Result<PathBuf> {
    let folder = folder()?;
    fs::create_dir_all(&folder)?;
    let path = folder.join(INSTALLER);
    let mut hash = Hash::new()?;
    let mut file = fs::File::create(&path)?;
    let fetched = http::download("github.com", &release.path, LIMIT, |part| {
        hash.add(part)?;
        file.write_all(part)
    });
    drop(file);
    let right = fetched.and_then(|()| Ok(hash.finish()? == release.sha256));
    if let Ok(true) = right {
        return Ok(path);
    }
    let _ = fs::remove_file(&path);
    Err(match right {
        Ok(_) => io::Error::other("The download does not match its hash. Nothing was installed."),
        Err(error) => io::Error::other(format!("The download failed: {error}")),
    })
}

/// Starts the installer without questions. It closes Zenlid, replaces it and opens it again.
pub fn install(installer: &Path) -> io::Result<()> {
    Command::new(installer).arg("--update").spawn().map(drop)
}

/// How long after the start the first look happens, between two looks, and after a failure.
const FIRST: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(24 * 3600);
const AGAIN: Duration = Duration::from_secs(3600);

/// Looks for new versions until the returned handle is dropped, and reports an installer that
/// is ready to run. A version is only tried once, so a failed update cannot repeat forever.
pub fn watch(ready: impl Fn(PathBuf) + Send + 'static) -> Sender<()> {
    let (handle, stopped) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("zenlid-update".into())
        .spawn(move || {
            let mut wait = FIRST;
            while stopped.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
                wait = AGAIN;
                let Ok(release) = latest() else { continue };
                wait = EVERY;
                let Some(release) = release.filter(|release| !tried(&release.version)) else {
                    continue;
                };
                match download(&release) {
                    Ok(path) => {
                        if fs::write(path.with_file_name(TRIED), &release.version).is_ok() {
                            ready(path);
                        }
                    }
                    Err(_) => wait = AGAIN,
                }
            }
        });
    handle
}

const TRIED: &str = "tried.txt";

fn tried(version: &str) -> bool {
    folder().is_ok_and(|folder| {
        fs::read_to_string(folder.join(TRIED)).is_ok_and(|tried| tried == version)
    })
}

/// Whether this copy came from the installer. Only such a copy updates itself, so a build
/// from source or an unpacked archive stays what it is.
pub fn installed() -> bool {
    env::current_exe().is_ok_and(|exe| exe.with_file_name("uninstall.exe").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches_a_known_value() {
        let mut hash = Hash::new().unwrap();
        hash.add(b"a").unwrap();
        hash.add(b"bc").unwrap();
        let bytes = hash.finish().unwrap();
        assert_eq!(bytes[..4], [0xba, 0x78, 0x16, 0xbf]);
    }
}
