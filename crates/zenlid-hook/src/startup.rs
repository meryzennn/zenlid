//! Starting Zenlid when its user signs in.
//!
//! Windows opens the programs under its `Run` key one after another and waits for each of them,
//! so Zenlid could come minutes after the desktop. A task does not wait in that line. The key
//! remains for a PC that refuses the task, and for what older versions left there.

use crate::user::user_sid;
use std::{
    io,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            Registry::{
                HKEY_CURRENT_USER, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
                RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
            },
            TaskScheduler::{
                IExecAction, ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE,
                TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler,
            },
            Variant::VARIANT,
        },
    },
    core::{BSTR, HSTRING, Interface, PCWSTR, Result, w},
};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("Zenlid");

/// Whether `app` starts with Windows. Another copy of Zenlid under the same name is an error.
pub fn enabled(app: &Path) -> io::Result<bool> {
    let found = [task().unwrap_or_default(), entry()];
    if found.iter().flatten().any(|other| !same(other, app)) {
        return Err(io::Error::other(
            "A different startup command uses the name Zenlid. Nothing changed.",
        ));
    }
    Ok(found.iter().any(Option::is_some))
}

pub fn enable(app: &Path) -> io::Result<()> {
    if !app.is_file() {
        return Err(io::Error::other(
            "Windows startup needs zenlid.exe beside Settings.",
        ));
    }
    if register(app).is_ok() {
        return remove_entry();
    }
    let command = HSTRING::from(format!("\"{}\"", app.display()));
    if command.len() > 260 {
        return Err(io::Error::other(
            "Windows startup needs a path under 260 characters.",
        ));
    }
    let size = ((command.len() + 1) * 2) as u32;
    let data = Some(command.as_ptr().cast());
    // SAFETY: The value is terminated, and the size counts the terminator.
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, data, size) }.ok()?;
    Ok(())
}

pub fn disable() -> io::Result<()> {
    // SAFETY: The name is a live string.
    scheduled(|tasks, name| unsafe { missing_is_fine(tasks.DeleteTask(name, 0)) })?;
    remove_entry()
}

/// Moves what an older version left under `Run` to a task, unless the user has switched it off
/// in Task Manager. If that fails, the old entry still works.
pub fn renew(app: &Path) {
    if entry().is_some_and(|entry| same(&entry, app)) && !blocked() {
        let _ = enable(app);
    }
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b)
}

fn missing_is_fine(result: Result<()>) -> Result<()> {
    result.or_else(|error| {
        if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() {
            Ok(())
        } else {
            Err(error)
        }
    })
}

/// Opens the folder of tasks. All users of a PC share it, so the name has the user in it.
fn scheduled<T>(work: impl FnOnce(&ITaskFolder, &BSTR) -> Result<T>) -> Result<T> {
    let name = BSTR::from(format!("Zenlid-{}", user_sid()?));
    // SAFETY: COM is started for this thread if it was not already, and stopped as often as it
    // was started, after the last object is gone.
    unsafe {
        let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let open = || {
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let none = VARIANT::default();
            service.Connect(&none, &none, &none, &none)?;
            service.GetFolder(&BSTR::from("\\"))
        };
        let result = open().and_then(|tasks| work(&tasks, &name));
        if started {
            CoUninitialize();
        }
        result
    }
}

/// The program that the task starts, if there is one and it is on.
fn task() -> Result<Option<PathBuf>> {
    // SAFETY: COM runs during this call, and the output string is writable.
    scheduled(|tasks, name| unsafe {
        let Ok(task) = tasks.GetTask(name) else {
            return Ok(None);
        };
        if !task.Enabled()?.as_bool() {
            return Ok(None);
        }
        let action: IExecAction = task.Definition()?.Actions()?.get_Item(1)?.cast()?;
        let mut path = BSTR::new();
        action.Path(&mut path)?;
        Ok(Some(path.to_string().into()))
    })
}

fn register(app: &Path) -> Result<()> {
    let task = BSTR::from(definition(app, &user_sid()?));
    // SAFETY: COM runs during this call, and all strings live through it.
    scheduled(|tasks, name| unsafe {
        let none = VARIANT::default();
        tasks
            .RegisterTask(
                name,
                &task,
                TASK_CREATE_OR_UPDATE.0,
                &none,
                &none,
                TASK_LOGON_INTERACTIVE_TOKEN,
                &none,
            )
            .map(drop)
    })
}

/// Without these settings Windows gives a task a low priority, stops it after three days and
/// does not start it on battery.
fn definition(app: &Path, sid: &str) -> String {
    // The other special characters cannot be in a path.
    let app = app.display().to_string().replace('&', "&amp;");
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Starts Zenlid when you sign in.</Description></RegistrationInfo>
<Triggers><LogonTrigger><UserId>{sid}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="User"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
<Actions Context="User"><Exec><Command>{app}</Command></Exec></Actions>
</Task>"#
    )
}

/// The program under `Run`.
fn entry() -> Option<PathBuf> {
    let mut text = [0u16; 520];
    let mut size = size_of_val(&text) as u32;
    let kind = RRF_RT_REG_SZ | RRF_NOEXPAND;
    let data = Some(text.as_mut_ptr().cast());
    // SAFETY: The buffer has `size` bytes, and Windows terminates what it writes there.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            kind,
            None,
            data,
            Some(&mut size),
        )
    };
    if read == ERROR_FILE_NOT_FOUND {
        return None;
    }
    let length = text.iter().position(|unit| *unit == 0).unwrap_or(0);
    let command = String::from_utf16_lossy(&text[..length]);
    Some(command.trim_matches('"').into())
}

fn remove_entry() -> io::Result<()> {
    // SAFETY: Both names are terminated.
    let removed = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
    Ok(missing_is_fine(removed.ok())?)
}

/// Task Manager keeps the choice of the user beside the key. An odd first byte means off.
fn blocked() -> bool {
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    let mut state = [0u8; 12];
    let mut size = size_of_val(&state) as u32;
    let data = Some(state.as_mut_ptr().cast());
    // SAFETY: The buffer has `size` bytes.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            NAME,
            RRF_RT_REG_BINARY,
            None,
            data,
            Some(&mut size),
        )
    };
    read.is_ok() && state[0] % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_names_its_user_and_survives_an_ampersand_in_the_path() {
        let task = definition(Path::new(r"D:\Me & you\Zenlid\zenlid.exe"), "S-1-5-21-1");
        assert!(task.contains(r"<Command>D:\Me &amp; you\Zenlid\zenlid.exe</Command>"));
        // Without a user in the trigger, only an administrator may add the task.
        assert!(task.contains("<LogonTrigger><UserId>S-1-5-21-1</UserId>"));
    }
}
