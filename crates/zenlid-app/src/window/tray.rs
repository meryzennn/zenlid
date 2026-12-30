use std::mem::size_of;

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetSystemMetricsForDpi,
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                DestroyIcon, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXSMICON, WM_APP,
            },
        },
    },
    core::{PCWSTR, Result, w},
};

/// `lParam` carries the mouse message, as in the original notification icon protocol.
pub const MESSAGE: u32 = WM_APP + 2;

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

/// The Zenlid mark from the resources of this program.
fn icon(dpi: u32) -> Result<HICON> {
    // SAFETY: The module is this running program, and 1 is the ID of its only icon.
    unsafe {
        let size = GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(16);
        let module = GetModuleHandleW(None)?;
        let handle = LoadImageW(
            Some(module.into()),
            PCWSTR(1 as _),
            IMAGE_ICON,
            size,
            size,
            LR_DEFAULTCOLOR,
        )?;
        Ok(HICON(handle.0))
    }
}

/// Add the icon, or refresh it when Explorer still has it after a DPI change.
/// The notch works without it, and `TaskbarCreated` calls this again, so failures are ignored.
pub fn show(hwnd: HWND, dpi: u32) {
    let Ok(icon) = icon(dpi) else {
        return;
    };
    let mut data = data(hwnd);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = MESSAGE;
    data.hIcon = icon;
    // SAFETY: The static tip is shorter than szTip, which stays NUL-terminated. The shell
    // copies the data and the icon before returning, so the icon can be destroyed here.
    unsafe {
        let tip = w!("Zenlid");
        let tip = tip.as_wide();
        data.szTip[..tip.len()].copy_from_slice(tip);
        if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
        let _ = DestroyIcon(icon);
    }
}

pub fn remove(hwnd: HWND) {
    // SAFETY: Only the window handle and icon ID are read. A missing icon is ignored.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
    }
}
