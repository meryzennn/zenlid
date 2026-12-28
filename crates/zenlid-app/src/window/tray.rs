use std::mem::size_of;

use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            HiDpi::GetSystemMetricsForDpi,
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{CreateIcon, DestroyIcon, HICON, SM_CXSMICON, WM_APP},
        },
    },
    core::{Result, w},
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

/// An accent ring and dot, matching the activity ring in the notch.
fn icon(dpi: u32) -> Result<HICON> {
    // SAFETY: This only reads a system metric.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16);
    let scale = size as f32 / 16.0;
    let center = (size - 1) as f32 / 2.0;
    let mut color = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let distance = (x as f32 - center).hypot(y as f32 - center);
            let ring = scale - (distance - 6.0 * scale).abs();
            let dot = 2.25 * scale - distance;
            let alpha = (ring.max(dot) + 0.5).clamp(0.0, 1.0) * 255.0;
            color.extend_from_slice(&[0x45, 0x9f, 0xff, alpha as u8]);
        }
    }
    // Mask rows are padded to 16 bits. The color alpha decides transparency.
    let mask = vec![0u8; ((size + 15) / 16 * 2 * size) as usize];
    // SAFETY: Both buffers match the requested size and depth and outlive the call.
    unsafe { CreateIcon(None, size, size, 1, 32, mask.as_ptr(), color.as_ptr()) }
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
