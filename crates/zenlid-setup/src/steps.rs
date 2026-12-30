//! What installing and removing consists of. Nothing here asks a question.

use crate::payload::{self, Payload};
use std::{
    env,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, LPARAM, WAIT_OBJECT_0, WPARAM},
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize, IPersistFile,
            },
            Registry::{
                HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW,
                RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
            },
            Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        },
        UI::{
            Shell::{IShellLinkW, ShellLink},
            WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE},
        },
    },
    core::{HSTRING, Interface, PCWSTR, w},
};
use zenlid_hook::{
    config,
    links::{self, Setup},
};

const APP: &str = "zenlid.exe";
const UNINSTALLER: &str = "uninstall.exe";
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const ENTRY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Zenlid");
const NAME: PCWSTR = w!("Zenlid");
const PATIENCE: Duration = Duration::from_secs(10);

fn base(variable: &str) -> io::Result<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::other(format!("Windows does not say where {variable} is.")))
}

fn folder() -> io::Result<PathBuf> {
    Ok(base("LOCALAPPDATA")?.join("Programs").join("Zenlid"))
}

fn shortcut() -> io::Result<PathBuf> {
    let menu = r"Microsoft\Windows\Start Menu\Programs\Zenlid.lnk";
    Ok(base("APPDATA")?.join(menu))
}

/// `--pack OUTPUT FILE…` writes this program and the files into one installer.
pub fn pack(arguments: &[OsString]) -> io::Result<()> {
    let (output, paths) = arguments
        .split_first()
        .ok_or_else(|| io::Error::other("Use --pack OUTPUT FILE…"))?;
    let read = |path: &OsString| {
        let name = Path::new(path).file_name().and_then(|name| name.to_str());
        let name = name.ok_or_else(|| io::Error::other("Unusable name"))?;
        Ok((name.to_owned(), fs::read(path)?))
    };
    let files = paths.iter().map(read).collect::<io::Result<Vec<_>>>()?;
    let files: Vec<_> = files.iter().map(|(n, c)| (n.as_str(), &c[..])).collect();
    let own = fs::read(env::current_exe()?)?;
    fs::write(output, payload::pack(&own, &files)?)
}

/// Asks a window to close and waits until its program has ended.
fn close(class: PCWSTR, title: PCWSTR) -> io::Result<()> {
    // SAFETY: Both strings are terminated. The process handle is closed after the wait.
    unsafe {
        let Ok(window) = FindWindowW(class, title) else {
            return Ok(());
        };
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_SYNCHRONIZE, false, id)?;
        let asked = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        let ended = WaitForSingleObject(process, PATIENCE.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(process);
        asked?;
        if ended {
            Ok(())
        } else {
            Err(io::Error::other(
                "Zenlid is still open. Close it and its Settings, then try again.",
            ))
        }
    }
}

fn close_all() -> io::Result<()> {
    close(w!("Zenlid.Settings"), w!("Zenlid Settings"))?;
    close(w!("Zenlid.Preview"), w!("Zenlid Preview"))
}

/// Puts all files in place, or none. A program that still runs can be renamed, just not
/// overwritten, so the old files step aside first.
fn replace(folder: &Path, files: &[(&str, &[u8])]) -> io::Result<()> {
    let beside = |name: &str, kind| folder.join(format!("{name}.{kind}"));
    for (name, content) in files {
        fs::write(beside(name, "new"), content)?;
    }
    let mut moved = Vec::new();
    let result = files.iter().try_for_each(|(name, _)| {
        let (path, old) = (folder.join(name), beside(name, "old"));
        let _ = fs::remove_file(&old);
        if path.exists() {
            fs::rename(&path, &old)?;
        }
        moved.push((path.clone(), old));
        fs::rename(beside(name, "new"), path)
    });
    for (path, old) in &moved {
        if result.is_err() && old.exists() {
            let _ = fs::remove_file(path);
            let _ = fs::rename(old, path);
        } else {
            // A hook that is running right now keeps its file until the next update.
            let _ = fs::remove_file(old);
        }
    }
    for (name, _) in files {
        let _ = fs::remove_file(beside(name, "new"));
    }
    result
}

fn write(key: PCWSTR, name: PCWSTR, text: &str) -> io::Result<()> {
    let text = HSTRING::from(text);
    let size = ((text.len() + 1) * 2) as u32;
    let data = Some(text.as_ptr().cast());
    // SAFETY: The value is terminated, and the size counts the terminator.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_SZ.0, data, size) }.ok()?;
    Ok(())
}

fn number(name: PCWSTR, value: u32) -> io::Result<()> {
    let data = Some((&raw const value).cast());
    // SAFETY: The value is a DWORD that lives through the call.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, name, REG_DWORD.0, data, 4) }.ok()?;
    Ok(())
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

/// Lets Windows list Zenlid under its installed apps.
fn register(folder: &Path, bytes: usize) -> io::Result<()> {
    let uninstaller = quoted(&folder.join(UNINSTALLER));
    let app = folder.join(APP);
    for (name, value) in [
        (w!("DisplayName"), "Zenlid"),
        (w!("DisplayVersion"), env!("CARGO_PKG_VERSION")),
        (w!("Publisher"), "meryzennn"),
        (w!("URLInfoAbout"), "https://github.com/meryzennn/zenlid"),
        (w!("DisplayIcon"), &app.display().to_string()),
        (w!("InstallLocation"), &folder.display().to_string()),
        (w!("UninstallString"), &uninstaller),
        (
            w!("QuietUninstallString"),
            &format!("{uninstaller} --quiet"),
        ),
    ] {
        write(ENTRY, name, value)?;
    }
    number(w!("EstimatedSize"), (bytes / 1024) as u32)?;
    number(w!("NoModify"), 1)?;
    number(w!("NoRepair"), 1)
}

fn link(path: &Path, target: &Path) -> io::Result<()> {
    // SAFETY: COM is started for this thread and stopped after the last object is gone. All
    // strings are terminated and copied.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let save = || -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target))?;
            link.SetDescription(w!("A notch for Windows"))?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(path), true)
        };
        let result = save();
        CoUninitialize();
        Ok(result?)
    }
}

/// An update keeps the choice about starting with Windows.
pub fn install(payload: &Payload<'_>, startup: Option<bool>) -> io::Result<()> {
    let folder = folder()?;
    fs::create_dir_all(&folder)?;
    close_all()?;
    let mut files = payload.files.clone();
    files.push((UNINSTALLER, payload.program));
    replace(&folder, &files)?;
    register(
        &folder,
        files.iter().map(|(_, content)| content.len()).sum(),
    )?;
    let app = folder.join(APP);
    match startup {
        Some(true) => write(RUN, NAME, &quoted(&app))?,
        Some(false) => forget_startup(&app),
        None => {}
    }
    let shortcut = shortcut()?;
    if let Some(menu) = shortcut.parent() {
        fs::create_dir_all(menu)?;
    }
    link(&shortcut, &app)
}

pub fn open() -> io::Result<()> {
    Command::new(folder()?.join(APP)).spawn().map(drop)
}

/// Another copy of Zenlid may have its own entry, which stays.
fn forget_startup(app: &Path) {
    let mut text = [0u16; 520];
    let mut size = size_of_val(&text) as u32;
    let data = Some(text.as_mut_ptr().cast());
    // SAFETY: The buffer has `size` bytes, and Windows terminates what it writes there.
    unsafe {
        let read = RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            None,
            data,
            Some(&mut size),
        );
        let length = text.iter().position(|unit| *unit == 0).unwrap_or(0);
        if read.is_ok() && String::from_utf16_lossy(&text[..length]) == quoted(app) {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
        }
    }
}

pub fn uninstall(data: bool) -> io::Result<()> {
    let own = env::current_exe()?;
    let folder = folder()?;
    if own.parent() != Some(&folder) {
        return Err(io::Error::other(
            "This installer has no files. Download it again.",
        ));
    }
    close_all()?;
    // The hooks name the helper in this folder, so they go while it is still there.
    let _ = config::load().and_then(|mut config| links::manage(&mut config, Setup::Remove));
    forget_startup(&folder.join(APP));
    let _ = fs::remove_file(shortcut()?);
    for entry in fs::read_dir(&folder)?.flatten() {
        if entry.path() != own {
            let _ = fs::remove_file(entry.path());
        }
    }
    if data {
        for variable in ["APPDATA", "LOCALAPPDATA"] {
            let _ = fs::remove_dir_all(base(variable)?.join("Zenlid"));
        }
    }
    // A running program cannot delete itself, but it can move out of the way. Windows clears
    // the temporary folder.
    let away = env::temp_dir().join(format!("zenlid-uninstall-{}.exe", std::process::id()));
    if fs::rename(&own, away).is_ok() {
        let _ = fs::remove_dir(&folder);
    }
    // SAFETY: The path is a fixed key of this program.
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, ENTRY) }.ok()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_replaced_together_or_not_at_all() -> io::Result<()> {
        let folder = env::temp_dir().join(format!("zenlid setup {}", std::process::id()));
        fs::create_dir_all(folder.join("b.exe"))?;
        fs::write(folder.join("a.exe"), b"old")?;
        replace(&folder, &[("a.exe", b"new")])?;
        assert_eq!(fs::read(folder.join("a.exe"))?, b"new");
        // A folder that is in use as the target of the second file stops the whole update.
        fs::write(folder.join("b.exe").join("file"), b"")?;
        fs::create_dir_all(folder.join("b.exe.old").join("full"))?;
        assert!(replace(&folder, &[("a.exe", b"newer"), ("b.exe", b"x")]).is_err());
        assert_eq!(fs::read(folder.join("a.exe"))?, b"new");
        assert!(!folder.join("a.exe.new").exists() && !folder.join("a.exe.old").exists());
        fs::remove_dir_all(&folder)
    }
}
