#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod actions;
#[cfg(windows)]
mod ui;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    if let Err(error) = ui::run() {
        use windows::{
            Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
            core::{HSTRING, w},
        };
        // SAFETY: The dialog is unowned and both strings live through the synchronous call.
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(error.to_string()),
                w!("Zenlid Settings"),
                MB_ICONERROR,
            );
        }
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
