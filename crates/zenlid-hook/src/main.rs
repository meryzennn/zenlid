#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::{env, io::Write, process::ExitCode};

    if env::var_os("ZENLID_PROBE").is_some() {
        return ExitCode::SUCCESS;
    }
    let mut args = env::args_os().skip(1);
    let (Some(arg), host, None) = (args.next(), args.next(), args.next()) else {
        return ExitCode::SUCCESS;
    };
    if arg == "connect" || arg == "disconnect" || arg == "version" {
        if let Err(error) = manage(&arg, host.as_deref()) {
            let _ = writeln!(std::io::stderr(), "zenlid-hook: {error}");
            return ExitCode::FAILURE;
        }
    } else if arg == "--version" {
        let _ = writeln!(
            std::io::stdout(),
            "zenlid-hook {}",
            env!("CARGO_PKG_VERSION")
        );
    } else if host.is_none() {
        passive(&arg);
    }
    ExitCode::SUCCESS
}

#[cfg(windows)]
fn manage(arg: &std::ffi::OsStr, host: Option<&std::ffi::OsStr>) -> std::io::Result<()> {
    use std::io::{self, Write};
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            UI::WindowsAndMessaging::{FindWindowW, PostMessageW, RegisterWindowMessageW},
        },
        core::w,
    };
    use zenlid_core::agents::Host;
    use zenlid_hook::{config, connection, links};

    if let Some(host) = host {
        let host = host
            .to_str()
            .and_then(Host::from_id)
            .filter(|_| arg != "version")
            .ok_or_else(|| {
                io::Error::other("Use codex, antigravity, omp, opencode, cursor or pi.")
            })?;
        links::set(host, arg == "connect")?;
    } else if arg == "disconnect" {
        connection::disconnect()?;
    } else {
        let config = config::load()?;
        let cli = connection::find_cli(config.claude.cli_path.as_deref()).ok_or_else(|| {
            io::Error::other("Claude Code was not found. Set the path to claude.exe in Settings.")
        })?;
        if arg == "version" {
            return writeln!(io::stdout(), "{}", connection::version(&cli)?);
        }
        connection::connect(&cli, config.claude.statusline_fallback)?;
    }
    // SAFETY: Only static names and a pointer-free notification cross processes.
    unsafe {
        let message = RegisterWindowMessageW(w!("Zenlid.Config.Changed"));
        if message != 0
            && let Ok(hwnd) = FindWindowW(w!("Zenlid.Preview"), w!("Zenlid Preview"))
        {
            let _ = PostMessageW(Some(hwnd), message, WPARAM(0), LPARAM(0));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn passive(arg: &std::ffi::OsStr) {
    use std::io::{self, IsTerminal, Read, Write};
    use std::time::{SystemTime, UNIX_EPOCH};
    use windows::Win32::System::Performance::QueryPerformanceCounter;
    use zenlid_core::{DemoEvent, agents::Host};

    if arg == "statusline" {
        const MAX: u64 = 256 * 1024;
        let stdin = io::stdin();
        let mut input = Vec::new();
        if !stdin.is_terminal()
            && stdin.lock().take(MAX + 1).read_to_end(&mut input).is_ok()
            && input.len() as u64 <= MAX
        {
            let _ = zenlid_hook::pipe::send_statusline(&input);
        }
        return;
    }
    let host = if arg == "event" {
        Some(Host::Claude)
    } else {
        arg.to_str().and_then(Host::from_id)
    };
    if let Some(host) = host {
        if matches!(host, Host::Codex | Host::Antigravity) {
            // Both expect an answer. An empty one changes nothing, even if the notch is closed.
            let _ = writeln!(io::stdout(), "{{}}");
        }
        if host == Host::Cursor {
            let _ = writeln!(io::stdout(), r#"{{"continue":true}}"#);
        }
        let mut counter = 0_i64;
        // SAFETY: `counter` is writable for the duration of the Win32 call.
        if unsafe { QueryPerformanceCounter(&mut counter) }.is_err() {
            return;
        }
        let Ok(counter) = u64::try_from(counter) else {
            return;
        };
        let _ = zenlid_hook::pipe::send_hook(host, counter);
        return;
    }
    let Ok(elapsed) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return;
    };
    let unix_ms = elapsed.as_millis() as u64;
    let event = if arg == "--demo-notice" {
        DemoEvent::PermissionRequest
    } else if arg == "--demo-clear" {
        DemoEvent::SessionEnd
    } else {
        return;
    };
    let _ = zenlid_hook::pipe::send(event, unix_ms);
}
