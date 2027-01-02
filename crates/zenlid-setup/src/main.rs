//! Installs Zenlid for one user, without an administrator, and removes it again.
//!
//! The same program is the installer, with the files at its end, and the uninstaller, without
//! them. `--pack` puts the files there.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod dialog;
#[cfg(windows)]
mod payload;
#[cfg(windows)]
mod steps;

#[cfg(windows)]
fn run() -> std::io::Result<()> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let first = arguments.first().and_then(|first| first.to_str());
    if first == Some("--pack") {
        return steps::pack(&arguments[1..]);
    }
    let own = std::fs::read(std::env::current_exe()?)?;
    let payload = payload::read(&own)?;
    if payload.files.is_empty() {
        let options = if first == Some("--quiet") {
            Some(false)
        } else {
            dialog::remove(steps::other().as_deref())?
        };
        let Some(data) = options else { return Ok(()) };
        let left = steps::uninstall(data)?;
        if first != Some("--quiet") {
            dialog::removed(left.as_deref())?;
        }
        return Ok(());
    }
    if first == Some("--update") {
        let result = steps::folder().and_then(|folder| steps::install(&payload, &folder, None));
        // Even after a failure the old version comes back.
        steps::open()?;
        return result;
    }
    let quiet = first == Some("--quiet");
    let folder = steps::folder()?;
    let answer = if quiet {
        Some((folder, true))
    } else {
        dialog::welcome(folder, steps::installed().is_some())?
    };
    let Some((folder, startup)) = answer else {
        return Ok(());
    };
    steps::install(&payload, &folder, Some(startup))?;
    if !quiet && dialog::done()? {
        steps::open()?;
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    if let Err(error) = run() {
        dialog::error(&error.to_string());
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
