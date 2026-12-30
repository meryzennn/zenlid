//! The few questions, asked with the dialogs of Windows.

use std::io;
use windows::{
    Win32::{
        Foundation::HINSTANCE,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Controls::{
                TASKDIALOG_BUTTON, TASKDIALOG_COMMON_BUTTON_FLAGS, TASKDIALOGCONFIG,
                TASKDIALOGCONFIG_0, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON,
                TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT, TDF_USE_COMMAND_LINKS,
                TDF_VERIFICATION_FLAG_CHECKED, TaskDialogIndirect,
            },
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
        },
    },
    core::{BOOL, HSTRING, PCWSTR, w},
};

const CHOSEN: i32 = 100;

struct Question<'a> {
    title: &'a str,
    text: &'a str,
    button: &'a str,
    check: Option<(&'a str, bool)>,
    other: TASKDIALOG_COMMON_BUTTON_FLAGS,
}

/// Returns the state of the checkbox once the button is chosen, and nothing otherwise.
fn ask(question: &Question<'_>) -> io::Result<Option<bool>> {
    let [title, text, button] = [question.title, question.text, question.button].map(HSTRING::from);
    let check = HSTRING::from(question.check.map_or("", |(check, _)| check));
    let button = [TASKDIALOG_BUTTON {
        nButtonID: CHOSEN,
        pszButtonText: PCWSTR(button.as_ptr()),
    }];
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
            cButtons: 1,
            pButtons: button.as_ptr(),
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
    Ok((pressed == CHOSEN).then_some(checked.as_bool()))
}

/// Whether Zenlid should start with Windows, or nothing when the user does not want it.
pub fn welcome() -> io::Result<Option<bool>> {
    let title = concat!("Install Zenlid ", env!("CARGO_PKG_VERSION"), "?");
    ask(&Question {
        title,
        text: "A notch for Windows with your music, coding agents, timer, files, weather and PC.",
        button: "Install Zenlid\nJust for you. No administrator needed.",
        check: Some(("Start Zenlid with Windows", true)),
        other: TDCBF_CANCEL_BUTTON,
    })
}

/// Whether to open Zenlid now.
pub fn done() -> io::Result<bool> {
    let answer = ask(&Question {
        title: "Zenlid is installed",
        text: "Look at the top center of your screen. A right click on the tray icon opens Settings.",
        button: "Open Zenlid",
        check: None,
        other: TDCBF_CLOSE_BUTTON,
    })?;
    Ok(answer.is_some())
}

/// Whether the settings go too, or nothing when Zenlid stays.
pub fn remove() -> io::Result<Option<bool>> {
    ask(&Question {
        title: "Remove Zenlid?",
        text: "This also takes Zenlid’s hooks out of your agents. Their own settings stay.",
        button: "Remove Zenlid",
        check: Some(("Delete my Zenlid settings too", false)),
        other: TDCBF_CANCEL_BUTTON,
    })
}

pub fn removed() -> io::Result<()> {
    ask(&Question {
        title: "Zenlid is removed",
        text: "Thank you for giving it a try.",
        button: "Close",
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
