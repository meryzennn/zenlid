//! Explicit Claude Code connection management. Passive hooks never edit a profile.

use std::{
    env, fs,
    io::{self, Read, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::{GENERIC_WRITE, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{
            CREATE_NEW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT,
            FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
            FILE_SHARE_MODE, FILE_SHARE_READ, MoveFileW, REPLACE_FILE_FLAGS, ReplaceFileW,
        },
        System::{Pipes::PeekNamedPipe, Threading::CREATE_NO_WINDOW},
    },
    core::HSTRING,
};
use zenlid_core::claude_settings::{Change, Installation, parse_version};

const MAX_SETTINGS: u64 = 4 * 1024 * 1024;

/// Never fall back to another profile if an explicit override is invalid.
pub fn profile_dir() -> Option<PathBuf> {
    let path = match env::var_os("CLAUDE_CONFIG_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env::var_os("USERPROFILE")?).join(".claude"),
    };
    path.is_absolute().then_some(path)
}

fn native_cli(path: &Path) -> bool {
    path.is_absolute()
        && path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(std::ffi::OsStr::new("claude.exe")))
        && path.is_file()
}

/// Search only absolute PATH entries, never the current directory or shell shims.
/// npm puts only shims on PATH, so also check the native executable they start.
pub fn find_cli(configured: Option<&str>) -> Option<PathBuf> {
    if let Some(path) = configured {
        let path = Path::new(path);
        return native_cli(path).then(|| path.to_owned());
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .flat_map(|dir| {
            [
                dir.join("claude.exe"),
                dir.join(r"node_modules\@anthropic-ai\claude-code\bin\claude.exe"),
            ]
        })
        .chain(
            env::var_os("USERPROFILE")
                .map(|home| PathBuf::from(home).join(r".local\bin\claude.exe")),
        )
        .find(|path| native_cli(path))
}

fn cli_version(cli: &Path) -> io::Result<[u32; 3]> {
    if !native_cli(cli) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select an absolute path to claude.exe.",
        ));
    }
    let mut child = Command::new(cli)
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let result = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            stopped => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(stopped.err().unwrap_or_else(|| {
                    io::Error::new(io::ErrorKind::TimedOut, "Claude version check timed out.")
                }));
            }
        }
    };
    let invalid = || io::Error::other("Could not verify the Claude Code version.");
    if !result.success() {
        return Err(invalid());
    }
    // Don't wait for EOF from descendants that may have inherited the pipe.
    let stdout = child.stdout.ok_or_else(invalid)?;
    let mut bytes = [0u8; 256];
    let mut count = 0;
    // SAFETY: stdout owns the pipe and the output buffer covers exactly the advertised size.
    unsafe {
        PeekNamedPipe(
            HANDLE(stdout.as_raw_handle()),
            Some(bytes.as_mut_ptr().cast()),
            bytes.len() as u32,
            Some(&mut count),
            None,
            None,
        )
        .map_err(|_| invalid())?;
    }
    if count as usize == bytes.len() {
        return Err(invalid());
    }
    std::str::from_utf8(&bytes[..count as usize])
        .ok()
        .and_then(parse_version)
        .ok_or_else(invalid)
}

/// Version diagnostics expose only a validated number, never CLI output.
pub fn version(cli: &Path) -> io::Result<String> {
    let [major, minor, patch] = cli_version(cli)?;
    Ok(format!("{major}.{minor}.{patch}"))
}

fn installation() -> io::Result<Installation> {
    let path = env::current_exe()?.with_file_name("zenlid-hook.exe");
    Installation::new(
        path.to_str()
            .ok_or_else(|| io::Error::other("Invalid Zenlid installation path."))?,
    )
}

fn settings_path() -> io::Result<PathBuf> {
    profile_dir()
        .map(|dir| dir.join("settings.json"))
        .ok_or_else(|| io::Error::other("Set an absolute Claude profile directory."))
}

fn inspect(check: fn(&Installation, &[u8]) -> bool) -> bool {
    let Ok(path) = settings_path() else {
        return false;
    };
    let Ok(Some(snapshot)) = snapshot(&path) else {
        return false;
    };
    installation().is_ok_and(|helper| check(&helper, &snapshot.bytes))
}

pub fn is_connected() -> bool {
    inspect(Installation::is_connected)
}

pub fn statusline_installed() -> bool {
    inspect(Installation::statusline_installed)
}

pub fn connect(cli: &Path, statusline: bool) -> io::Result<()> {
    let path = settings_path()?;
    if !env::current_exe()?
        .with_file_name("zenlid-hook.exe")
        .is_file()
    {
        return Err(io::Error::other(
            "Reinstall Zenlid: zenlid-hook.exe is missing.",
        ));
    }
    update(
        &path,
        &installation()?,
        Change::Connect {
            version: cli_version(cli)?,
            statusline,
        },
    )
}

pub fn disconnect() -> io::Result<()> {
    update(&settings_path()?, &installation()?, Change::Disconnect)
}

#[derive(PartialEq)]
pub(crate) struct Snapshot {
    modified: u64,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) fn snapshot(path: &Path) -> io::Result<Option<Snapshot>> {
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_DELETE).0)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(io::Error::other("Agent settings must be a regular file."));
    }
    let mut bytes = Vec::new();
    file.take(MAX_SETTINGS + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_SETTINGS {
        return Err(io::Error::other("Agent settings exceed 4 MB."));
    }
    Ok(Some(Snapshot {
        modified: metadata.last_write_time(),
        bytes,
    }))
}

fn private_stage(path: &Path) -> io::Result<fs::File> {
    let sid = crate::user::user_sid().map_err(io::Error::other)?;
    let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})"));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: Windows owns the descriptor through CreateFileW; the unique new
    // file handle is transferred to File. A failed create never opens an existing file.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
        .map_err(io::Error::other)?;
        let security = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            ..Default::default()
        };
        let file = CreateFileW(
            &HSTRING::from(path),
            GENERIC_WRITE.0,
            FILE_SHARE_MODE(0),
            Some(&security),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        );
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        file.map(|handle| fs::File::from_raw_handle(handle.0))
            .map_err(io::Error::other)
    }
}

/// The file name with an addition, for files that belong beside it.
fn beside(path: &Path, addition: &str) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::other("Invalid settings path."))?;
    Ok(path.with_file_name(format!("{name}.zenlid-{addition}")))
}

fn backups(path: &Path) -> io::Result<Vec<PathBuf>> {
    let prefix = beside(path, "backup-")?;
    let (Some(dir), Some(prefix)) = (path.parent(), prefix.file_name().and_then(|n| n.to_str()))
    else {
        return Ok(Vec::new());
    };
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix(prefix))
            .is_some_and(|time| time.len() == 19 && time.bytes().all(|b| b.is_ascii_digit()))
            && entry.file_type()?.is_file()
        {
            paths.push(entry.path());
        }
    }
    paths.sort_unstable_by(|a, b| b.cmp(a));
    Ok(paths)
}

fn conflict() -> io::Error {
    io::Error::other("The agent changed its settings meanwhile. Try again.")
}

fn edit_lock(path: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
        .open(beside(path, "lock")?)
}

/// Removes a standalone hook only if it still matches the inspected file.
pub(crate) fn remove_file(path: &Path, expected: &Snapshot) -> io::Result<()> {
    let _lock = edit_lock(path)?;
    if snapshot(path)?.as_ref() != Some(expected) {
        return Err(conflict());
    }
    fs::remove_file(path)
}

fn update(path: &Path, helper: &Installation, change: Change) -> io::Result<()> {
    rewrite(
        path,
        |input| helper.edit(input, change),
        |current, before| {
            matches!(change, Change::Disconnect) && helper.restores_exactly(current, before)
        },
    )
}

/// Replaces a settings file in one step and keeps the last three versions beside it.
/// `restores` tells whether the backup only lacks what Zenlid added to the current file.
pub(crate) fn rewrite(
    path: &Path,
    edit: impl Fn(&[u8]) -> io::Result<Option<Vec<u8>>>,
    restores: impl Fn(&[u8], &[u8]) -> bool,
) -> io::Result<()> {
    let original = snapshot(path)?;
    let input = original.as_ref().map_or(b"{}".as_slice(), |s| &s.bytes);
    let Some(mut output) = edit(input).map_err(|e| {
        if e.kind() == io::ErrorKind::InvalidData {
            io::Error::new(e.kind(), format!("{e} Location: {}", path.display()))
        } else {
            e
        }
    })?
    else {
        return Ok(());
    };
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing settings folder."))?;
    fs::create_dir_all(dir)?;
    let _lock = edit_lock(path)?;
    let previous = backups(path)?;
    for backup in previous.iter().take(3) {
        if let Some(saved) = snapshot(backup)?
            && restores(input, &saved.bytes)
        {
            output = saved.bytes;
            break;
        }
    }
    if output.len() as u64 > MAX_SETTINGS || edit(&output)?.is_some() {
        return Err(io::Error::other("Cannot safely apply the settings change."));
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stage = beside(path, &format!("{stamp}.tmp"))?;
    let backup = beside(path, &format!("backup-{stamp:019}"))?;
    let mut file = private_stage(&stage)?;
    let result = (|| {
        file.write_all(&output)?;
        file.sync_all()?;
        drop(file);
        commit(path, &stage, &backup, original.as_ref(), &output)
    })();
    if result.is_err() {
        let _ = fs::remove_file(stage);
    }
    result?;
    for old in previous.iter().skip(2) {
        fs::remove_file(old)?;
    }
    Ok(())
}

fn commit(
    path: &Path,
    stage: &Path,
    backup: &Path,
    original: Option<&Snapshot>,
    output: &[u8],
) -> io::Result<()> {
    let staged = snapshot(stage)?.ok_or_else(conflict)?;
    if staged.bytes != output || backup.try_exists()? || snapshot(path)?.as_ref() != original {
        return Err(conflict());
    }
    let dest = HSTRING::from(path);
    let source = HSTRING::from(stage);
    let saved = HSTRING::from(backup);
    if original.is_some() {
        // SAFETY: All paths remain live. ReplaceFile preserves the destination DACL
        // and moves the actual displaced file (not a stale copy) to the backup.
        let replaced =
            unsafe { ReplaceFileW(&dest, &source, &saved, REPLACE_FILE_FLAGS(0), None, None) };
        if let Err(error) = replaced {
            if !path.try_exists()? && backup.try_exists()? {
                // SAFETY: MoveFile cannot overwrite a newly arrived user file.
                unsafe { MoveFileW(&saved, &dest) }.map_err(io::Error::other)?;
            }
            return Err(io::Error::other(error));
        }
    } else {
        // The logical baseline for a new profile is an empty object.
        let mut baseline = private_stage(backup)?;
        let result = (|| {
            baseline.write_all(b"{}")?;
            baseline.sync_all()?;
            drop(baseline);
            // SAFETY: Both paths are live; MoveFile fails if another writer created settings first.
            unsafe { MoveFileW(&source, &dest) }.map_err(io::Error::other)
        })();
        if result.is_err() {
            let _ = fs::remove_file(backup);
        }
        result?;
    }
    let current = snapshot(path)?.ok_or_else(conflict)?;
    let displaced = if original.is_some() {
        snapshot(backup)?
    } else {
        None
    };
    if current.bytes == output && displaced.as_ref() == original {
        return Ok(());
    }

    // A failed verification or a late swap must not roll back a subsequent user edit.
    if (displaced.is_some() || original.is_none())
        && current.modified == staged.modified
        && snapshot(path)? == Some(current)
    {
        let recovery = stage.with_extension("recovery");
        // SAFETY: All names are live and distinct. Keep even a last-moment external edit.
        unsafe {
            ReplaceFileW(
                &dest,
                &saved,
                &HSTRING::from(recovery.as_path()),
                REPLACE_FILE_FLAGS(0),
                None,
                None,
            )
        }
        .map_err(io::Error::other)?;
        if snapshot(&recovery)?.is_some_and(|s| s.bytes == output) {
            fs::remove_file(recovery)?;
        }
    }
    Err(conflict())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONNECT: Change = Change::Connect {
        version: [2, 1, 335],
        statusline: true,
    };

    fn fixture(label: &str) -> io::Result<(PathBuf, Installation)> {
        let dir = env::temp_dir().join(format!(
            "zenlid {label} 測試 {}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        Ok((dir, Installation::new(r"C:\Zenlid 測試\zenlid-hook.exe")?))
    }

    #[test]
    fn duplicate_connect_restores_original_bytes_and_limits_backups() -> io::Result<()> {
        let (dir, helper) = fixture("roundtrip")?;
        let path = dir.join("settings.json");
        let original = b"\xef\xbb\xbf{\"z\":12345678901234567890123456789,\"hooks\":{\"Stop\":[],\"Custom\":[{}]},\"a\":false}\r\n";
        fs::write(&path, original)?;
        for _ in 0..2 {
            update(&path, &helper, CONNECT)?;
            let installed = fs::read(&path)?;
            assert!(helper.is_connected(&installed));
            assert!(helper.statusline_installed(&installed));
            let saved = backups(&path)?;
            update(&path, &helper, CONNECT)?;
            assert_eq!(backups(&path)?, saved);
            assert_eq!(fs::read(&path)?, installed);
            update(&path, &helper, Change::Disconnect)?;
            assert_eq!(fs::read(&path)?, original);
        }
        assert_eq!(backups(&path)?.len(), 3);
        fs::remove_dir_all(dir)
    }

    #[test]
    fn concurrent_changes_are_not_overwritten_or_reverted() -> io::Result<()> {
        let (dir, helper) = fixture("concurrent")?;
        let path = dir.join("settings.json");
        update(&path, &helper, CONNECT)?;
        let before = snapshot(&path)?;
        let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        doc["external"] = true.into();
        let edited = serde_json::to_vec(&doc)?;
        fs::write(&path, &edited)?;
        let stage = dir.join("prepared");
        fs::write(&stage, b"{}")?;
        assert!(commit(&path, &stage, &dir.join("backup"), before.as_ref(), b"{}").is_err());
        assert_eq!(fs::read(&path)?, edited);
        update(&path, &helper, Change::Disconnect)?;
        let after: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(after, serde_json::json!({"external":true}));
        fs::remove_dir_all(dir)
    }

    #[test]
    fn invalid_conflicting_and_write_locked_profiles_are_untouched() -> io::Result<()> {
        let (dir, helper) = fixture("protected")?;
        let path = dir.join("settings.json");
        for input in ["{", r#"{"statusLine":{"type":"command","command":"old"}}"#] {
            fs::write(&path, input)?;
            assert!(update(&path, &helper, CONNECT).is_err());
            assert_eq!(fs::read_to_string(&path)?, input);
        }
        fs::write(&path, "{}")?;
        let blocked = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(&path)?;
        assert!(update(&path, &helper, CONNECT).is_err());
        drop(blocked);
        assert_eq!(fs::read(&path)?, b"{}");
        assert!(backups(&path)?.is_empty());
        fs::remove_dir_all(dir)
    }

    #[test]
    fn configured_cli_never_falls_back_to_a_shell_or_relative_path() -> io::Result<()> {
        let (dir, _) = fixture("discovery")?;
        for name in ["claude.cmd", "claude.exe"] {
            let path = dir.join(name);
            fs::write(&path, [])?;
            assert_eq!(find_cli(path.to_str()).is_some(), name == "claude.exe");
        }
        assert!(find_cli(Some("claude.exe")).is_none());
        fs::remove_dir_all(dir)
    }
}
