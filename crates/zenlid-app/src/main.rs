#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod clock;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod visibility;
#[cfg(windows)]
mod window;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    {
        let mode = std::env::args_os().nth(1);
        let smoke = mode.as_deref() == Some(std::ffi::OsStr::new("--smoke-test"));
        let idle = mode.as_deref() == Some(std::ffi::OsStr::new("--idle-preview"));
        if let Err(error) = window::run(smoke, idle) {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
