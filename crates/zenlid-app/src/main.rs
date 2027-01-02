#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod accounts;
#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod clock;
#[cfg(windows)]
mod control;
#[cfg(windows)]
mod dashboard;
#[cfg(windows)]
mod files;
#[cfg(windows)]
mod hud;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod lyrics;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod mixer;
#[cfg(windows)]
mod presence;
#[cfg(windows)]
mod quota;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod runtime;
#[cfg(windows)]
mod sqlite;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod transcripts;
#[cfg(windows)]
mod visibility;
#[cfg(windows)]
mod weather;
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
            Some("--demo") => Preview::Demo,
            Some("--benchmark-b01") => Preview::BenchmarkIdle,
            Some("--benchmark-b02") => Preview::BenchmarkWorking,
            Some("--benchmark-b03") => Preview::BenchmarkPanel,
            Some("--idle-preview") => Preview::Idle,
            Some("--empty-preview") => Preview::EmptyPanel,
            Some("--claude-preview") => Preview::Claude,
            Some("--music-preview") => Preview::Music,
            None => Preview::Live,
            _ => return std::process::ExitCode::FAILURE,
        };
        if let Err(error) = window::run(mode) {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}
