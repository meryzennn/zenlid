//! Shell work for shelf items. Slow or offline drives only ever block these short-lived threads.

use crate::media::{self, Artwork};
use std::{fs, io::ErrorKind, os::windows::process::CommandExt, path::Path, sync::Arc, thread};
use windows::{
    Win32::{
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{
            Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{HSTRING, PCWSTR},
};

/// What a location currently holds.
#[derive(Default)]
pub struct Look {
    pub missing: bool,
    pub folder: bool,
    pub art: Option<Arc<Artwork>>,
}

/// An item to look at, and whether it still needs a picture.
pub struct Inspect {
    pub id: u64,
    pub path: String,
    pub picture: bool,
}

/// Shell extensions expect a single-threaded apartment.
fn with_shell(work: impl FnOnce() + Send + 'static) {
    let _ = thread::Builder::new()
        .name("zenlid-files".into())
        .spawn(move || {
            // SAFETY: This new thread initializes COM once and balances it below.
            unsafe {
                if CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok() {
                    work();
                    CoUninitialize();
                }
            }
        });
}

pub fn inspect(items: Vec<Inspect>, edge: u32, report: impl Fn(u64, Look) + Send + 'static) {
    with_shell(move || {
        let mut pictures = Vec::new();
        for item in items {
            let found = fs::metadata(&item.path);
            let missing = found
                .as_ref()
                .is_err_and(|e| e.kind() != ErrorKind::PermissionDenied);
            let folder = found.is_ok_and(|m| m.is_dir());
            let look = Look {
                missing,
                folder,
                art: None,
            };
            report(item.id, look);
            if item.picture && !missing {
                pictures.push((item, folder));
            }
        }
        // The first picture can take seconds while Windows loads its preview handlers.
        for (item, folder) in pictures {
            if let Some(art) = media::thumbnail(Path::new(&item.path), edge) {
                let look = Look {
                    missing: false,
                    folder,
                    art: Some(Arc::new(art)),
                };
                report(item.id, look);
            }
        }
    });
}

/// Opens a file the way a double-click in Explorer does, including its warnings.
pub fn open(path: String) {
    with_shell(move || {
        let file = HSTRING::from(path);
        let mut request = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // The launch has to finish before this thread ends.
            fMask: SEE_MASK_NOASYNC,
            lpFile: PCWSTR(file.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // SAFETY: The request and its terminated path outlive the synchronous call.
        unsafe {
            let _ = ShellExecuteExW(&mut request);
        }
    });
}

pub fn reveal(path: &str) {
    // A Windows path cannot contain quotes. Explorer needs them around the path alone.
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn();
}
