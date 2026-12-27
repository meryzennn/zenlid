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
        use window::Preview;

        let mode = match std::env::args_os()
            .nth(1)
            .as_deref()
            .and_then(|s| s.to_str())
        {
            Some("--smoke-test") => Preview::Smoke,
            Some("--idle-preview") => Preview::Idle,
            Some("--claude-preview") => Preview::Claude,
            _ => Preview::Demo,
        };
        if let Err(error) = window::run(mode) {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
