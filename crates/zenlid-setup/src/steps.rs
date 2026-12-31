//! What installing and removing consists of. Nothing here asks a question.

use crate::payload::{self, Payload};
use std::{
    env,
    ffi::{OsStr, OsString},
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
                HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW,
                RegSetKeyValueW,
            },
            Threading::{
                OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess,
                WaitForSingleObject,
            },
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
    startup,
};

const APP: &str = "zenlid.exe";
const UNINSTALLER: &str = "uninstall.exe";
const ENTRY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Zenlid");
const PATIENCE: Duration = Duration::from_secs(5);

fn base(variable: &str) -> io::Result<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::other(format!("Windows does not say where {variable} is.")))
}

/// Where Zenlid is now, if this installer put it there.
pub fn installed() -> Option<PathBuf> {
    text(ENTRY, w!("InstallLocation"))
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute() && folder.join(APP).is_file())
}

/// Where Zenlid is, or where it goes unless the user chooses another folder.
pub fn folder() -> io::Result<PathBuf> {
    match installed() {
        Some(folder) => Ok(folder),
        None => Ok(base("LOCALAPPDATA")?.join("Programs").join("Zenlid")),
    }
}

/// The folder for Zenlid inside of the chosen one. It has to be new or empty, since removing
/// Zenlid clears it again.
pub fn inside(chosen: &Path) -> io::Result<PathBuf> {
    let own = |name: &OsStr| name.eq_ignore_ascii_case("Zenlid");
    let folder = if chosen.file_name().is_some_and(own) {
        chosen.to_owned()
    } else {
        chosen.join("Zenlid")
    };
    let new = !folder.exists();
    if !new && fs::read_dir(&folder)?.next().is_some() {
        let folder = folder.display();
        return Err(io::Error::other(format!(
            "{folder} already has files in it. Choose another folder."
        )));
    }
    let probe = folder.join("zenlid.tmp");
    let usable = fs::create_dir_all(&folder)
        .and_then(|()| fs::write(&probe, b""))
        .and_then(|()| fs::remove_file(&probe));
    if new {
        let _ = fs::remove_dir(&folder);
    }
    usable.map_err(|error| {
        let folder = folder.display();
        io::Error::other(format!(
            "Zenlid cannot be installed in {folder}. Choose another folder.\n\n{error}"
        ))
    })?;
    Ok(folder)
}

/// Whether this installer writes a file of that name, also while it replaces one.
fn is_part(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_lowercase();
    let name = name.trim_end_matches(".old").trim_end_matches(".new");
    name.starts_with("zenlid") || ["license.txt", "third-party.txt", UNINSTALLER].contains(&name)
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

/// Asks a window to close and waits until its program has ended. One that does not answer, such
/// as Settings with an open question, is ended: every file it writes is replaced in one step.
fn close(class: PCWSTR, title: PCWSTR) -> io::Result<()> {
    // SAFETY: Both strings are terminated. The process handle is closed after the wait.
    unsafe {
        let Ok(window) = FindWindowW(class, title) else {
            return Ok(());
        };
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, id)?;
        let asked = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
        let gone = || WaitForSingleObject(process, PATIENCE.as_millis() as u32) == WAIT_OBJECT_0;
        let ended = gone() || (TerminateProcess(process, 0).is_ok() && gone());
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

fn text(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut text = [0u16; 520];
    let mut size = size_of_val(&text) as u32;
    let data = Some(text.as_mut_ptr().cast());
    // SAFETY: The buffer has `size` bytes, and Windows terminates what it writes there.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            data,
            Some(&mut size),
        )
    };
    let length = text.iter().position(|unit| *unit == 0)?;
    read.is_ok()
        .then(|| String::from_utf16_lossy(&text[..length]))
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
pub fn install(payload: &Payload<'_>, folder: &Path, starts: Option<bool>) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    close_all()?;
    let mut files = payload.files.clone();
    files.push((UNINSTALLER, payload.program));
    replace(folder, &files)?;
    register(folder, files.iter().map(|(_, content)| content.len()).sum())?;
    let app = folder.join(APP);
    match starts {
        Some(true) => startup::enable(&app)?,
        Some(false) => forget_startup(&app),
        None => startup::renew(&app),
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
    if startup::enabled(app).is_ok_and(|on| on) {
        let _ = startup::disable();
    }
}

pub fn uninstall(data: bool) -> io::Result<()> {
    let own = env::current_exe()?;
    let folder = folder()?;
    let here = |parent: &Path| parent.as_os_str().eq_ignore_ascii_case(&folder);
    if !own.parent().is_some_and(here) {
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
        if entry.path() != own && is_part(&entry.file_name()) {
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
    fn a_chosen_folder_gets_its_own_and_foreign_files_are_safe() -> io::Result<()> {
        let chosen = env::temp_dir().join(format!("zenlid folder {}", std::process::id()));
        let own = chosen.join("Zenlid");
        assert_eq!(inside(&chosen)?, own);
        assert!(!own.exists());
        fs::create_dir_all(&own)?;
        assert_eq!(inside(&own)?, own);
        fs::write(own.join("README.md"), b"")?;
        assert!(inside(&own).is_err() && inside(&chosen).is_err());
        fs::remove_dir_all(&chosen)?;
        for name in [
            "zenlid.exe",
            "zenlid-hook.exe.old",
            "LICENSE.txt",
            "uninstall.exe",
        ] {
            assert!(is_part(name.as_ref()), "{name}");
        }
        assert!(!is_part("README.md".as_ref()) && !is_part("notes.txt".as_ref()));
        Ok(())
    }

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
