//! The few questions, asked with the dialogs of Windows.

use crate::steps;
use std::{
    io,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::HINSTANCE,
        System::{
            Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Controls::{
                TASKDIALOG_BUTTON, TASKDIALOG_COMMON_BUTTON_FLAGS, TASKDIALOGCONFIG,
                TASKDIALOGCONFIG_0, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON,
                TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT, TDF_USE_COMMAND_LINKS,
                TDF_VERIFICATION_FLAG_CHECKED, TaskDialogIndirect,
            },
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Shell::{
                FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog,
                SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};

const CHOSEN: i32 = 100;
const SECOND: i32 = 101;

struct Question<'a> {
    title: &'a str,
    text: &'a str,
    button: &'a str,
    second: Option<&'a str>,
    check: Option<(&'a str, bool)>,
    other: TASKDIALOG_COMMON_BUTTON_FLAGS,
}

/// Returns the state of the checkbox once the first button is chosen, and nothing otherwise.
fn ask(question: &Question<'_>) -> io::Result<Option<bool>> {
    show(question).map(|(pressed, checked)| (pressed == CHOSEN).then_some(checked))
}

/// Returns the button and the state of the checkbox.
fn show(question: &Question<'_>) -> io::Result<(i32, bool)> {
    let [title, text, button] = [question.title, question.text, question.button].map(HSTRING::from);
    let check = HSTRING::from(question.check.map_or("", |(check, _)| check));
    let second = HSTRING::from(question.second.unwrap_or_default());
    let buttons = [(CHOSEN, &button), (SECOND, &second)].map(|(id, text)| TASKDIALOG_BUTTON {
        nButtonID: id,
        pszButtonText: PCWSTR(text.as_ptr()),
    });
    let mut flags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS | TDF_SIZE_TO_CONTENT;
    if question.check.is_some_and(|(_, on)| on) {
        flags |= TDF_VERIFICATION_FLAG_CHECKED;
    }
    let (mut pressed, mut checked) = (0, BOOL(0));
    // SAFETY: The sized structure, its strings and buttons live through the modal dialog, and
    // both results are local. The icon is a resource of this program.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            hInstance: HINSTANCE(GetModuleHandleW(None)?.0),
            dwFlags: flags,
            dwCommonButtons: question.other,
            pszWindowTitle: w!("Zenlid"),
            Anonymous1: TASKDIALOGCONFIG_0 {
                pszMainIcon: PCWSTR(1 as _),
            },
            pszMainInstruction: PCWSTR(title.as_ptr()),
            pszContent: PCWSTR(text.as_ptr()),
            cButtons: 1 + u32::from(question.second.is_some()),
            pButtons: buttons.as_ptr(),
            nDefaultButton: CHOSEN,
            pszVerificationText: if check.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(check.as_ptr())
            },
            ..Default::default()
        };
        TaskDialogIndirect(&config, Some(&mut pressed), None, Some(&mut checked))?;
    }
    Ok((pressed, checked.as_bool()))
}

/// Where Zenlid goes and whether it starts with Windows, or nothing when the user does not want
/// it. The hooks of the agents name the folder, so an installed Zenlid stays where it is.
pub fn welcome(mut folder: PathBuf, installed: bool) -> io::Result<Option<(PathBuf, bool)>> {
    let title = concat!("Install Zenlid ", env!("CARGO_PKG_VERSION"), "?");
    let mut startup = true;
    loop {
        let place = folder.display();
        let text = if installed {
            format!(
                "This replaces the Zenlid in {place}\n\nTo move it, remove it in Windows \
                 Settings first. Your settings stay."
            )
        } else {
            format!(
                "A notch for Windows with your music, coding agents, timer, files, weather and \
                 PC.\n\nFolder: {place}"
            )
        };
        let (pressed, checked) = show(&Question {
            title,
            text: &text,
            button: "Install Zenlid\nJust for you. No administrator needed.",
            second: (!installed).then_some("Choose another folder"),
            check: Some(("Start Zenlid with Windows", startup)),
            other: TDCBF_CANCEL_BUTTON,
        })?;
        startup = checked;
        match pressed {
            CHOSEN => return Ok(Some((folder, startup))),
            SECOND => {
                if let Some(chosen) = pick()? {
                    match steps::inside(&chosen) {
                        Ok(inside) => folder = inside,
                        Err(reason) => error(&reason.to_string()),
                    }
                }
            }
            _ => return Ok(None),
        }
    }
}

/// A folder from the dialog of Windows, or nothing when the user goes back.
fn pick() -> io::Result<Option<PathBuf>> {
    // SAFETY: COM is started for this thread and stopped after the last object is gone. The
    // path belongs to this call and is copied before Windows gets it back.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let choose = || -> windows::core::Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dialog.SetTitle(w!("Where should Zenlid go?"))?;
            // Closing the dialog is an error for Windows, but not for us.
            if dialog.Show(None).is_err() {
                return Ok(None);
            }
            let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let text = path.to_hstring();
            CoTaskMemFree(Some(path.0.cast()));
            Ok(Some(PathBuf::from(text.to_os_string())))
        };
        let chosen = choose();
        CoUninitialize();
        Ok(chosen?)
    }
}

/// Whether to open Zenlid now.
pub fn done() -> io::Result<bool> {
    let answer = ask(&Question {
        title: "Zenlid is installed",
        text: "Look at the top center of your screen. A right click on the tray icon opens Settings.",
        button: "Open Zenlid",
        second: None,
        check: None,
        other: TDCBF_CLOSE_BUTTON,
    })?;
    Ok(answer.is_some())
}

/// Whether the settings go too, or nothing when Zenlid stays. An old folder can go without the
/// Zenlid that is in use elsewhere.
pub fn remove(other: Option<&Path>) -> io::Result<Option<bool>> {
    if let Some(other) = other {
        let other = other.display();
        return ask(&Question {
            title: "Remove this old copy of Zenlid?",
            text: &format!("The Zenlid in {other} stays, and so do your settings."),
            button: "Remove the old copy",
            second: None,
            check: None,
            other: TDCBF_CANCEL_BUTTON,
        });
    }
    ask(&Question {
        title: "Remove Zenlid?",
        text: "This also takes Zenlid’s hooks out of your agents. Their own settings stay.",
        button: "Remove Zenlid",
        second: None,
        check: Some(("Delete my Zenlid settings too", false)),
        other: TDCBF_CANCEL_BUTTON,
    })
}

/// `left` still has this program in it, which cannot delete itself while it runs.
pub fn removed(left: Option<&Path>) -> io::Result<()> {
    let text = left.map_or("Thank you for giving it a try.".into(), |left| {
        format!("You can delete the folder {} now.", left.display())
    });
    ask(&Question {
        title: "Zenlid is removed",
        text: &text,
        button: "Close",
        second: None,
        check: None,
        other: TASKDIALOG_COMMON_BUTTON_FLAGS(0),
    })
    .map(drop)
}

pub fn error(reason: &str) {
    // SAFETY: The dialog has no owner, and both strings live through the call.
    unsafe {
        MessageBoxW(None, &HSTRING::from(reason), w!("Zenlid"), MB_ICONERROR);
    }
}
