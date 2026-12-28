//! Only the navigation and action buttons use owner drawing. System contrast takes precedence.

use super::form::{self, Form};
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::*,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, SystemParametersInfoForDpi},
            WindowsAndMessaging::*,
        },
    },
    core::{Error, Result},
};

pub fn style() -> WINDOW_STYLE {
    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN
}

// COLORREF uses BGR byte order.
const BASE: u32 = 0x1e1b1b;
const SIDE: u32 = 0x131111;
const CARD: u32 = 0x2a2727;
const FIELD: u32 = 0x191717;
const TEXT: u32 = 0xffffff;
const MUTED: u32 = 0xd1cbcb;
const ACCENT: u32 = 0x459fff;

thread_local! {
    static SYSTEM: Cell<bool> = const { Cell::new(false) };
    static UNITS: Cell<i32> = const { Cell::new(96) };
}

fn px(dip: i32) -> i32 {
    (dip * UNITS.get() + 48) / 96
}

#[derive(Default)]
pub struct Fonts([HFONT; 2]);

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in &self.0 {
            if !font.is_invalid() {
                // SAFETY: All children have been destroyed or switched to the new fonts.
                unsafe {
                    let _ = DeleteObject((*font).into());
                }
            }
        }
    }
}

impl Fonts {
    pub fn layout(&mut self, hwnd: HWND, form: &Form, center: bool) -> Result<()> {
        // SAFETY: The window and children belong to this thread. Win32 fills sized stack buffers
        // synchronously and borrows each HFONT until the next WM_SETFONT or window destruction.
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            let mut hc = HIGHCONTRASTW {
                cbSize: size_of::<HIGHCONTRASTW>() as u32,
                ..Default::default()
            };
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                hc.cbSize,
                Some((&raw mut hc).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
            )?;
            SYSTEM.set(hc.dwFlags.contains(HCF_HIGHCONTRASTON));
            let dark = i32::from(!SYSTEM.get());
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast(),
                size_of::<i32>() as u32,
            );
            let mut metrics = NONCLIENTMETRICSW {
                cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
                ..Default::default()
            };
            SystemParametersInfoForDpi(
                SPI_GETNONCLIENTMETRICS.0,
                metrics.cbSize,
                Some((&raw mut metrics).cast()),
                0,
                dpi,
            )?;
            let mut monitor = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .ok()?;
            let area = monitor.rcWork;
            let mut frame = RECT::default();
            AdjustWindowRectExForDpi(&mut frame, style(), false, WINDOW_EX_STYLE::default(), dpi)?;
            let border_x = frame.right - frame.left;
            let border_y = frame.bottom - frame.top;
            let width = area.right - area.left;
            let height = area.bottom - area.top;
            // Allow larger system text when the display has room, keeping Save inside the work area.
            let mut log = metrics.lfMessageFont;
            let units = (dpi as i32)
                .max(log.lfHeight.abs() * 96 / 14)
                .min((width - border_x) * 96 / 680)
                .min((height - border_y) * 96 / 520)
                .max(1);
            UNITS.set(units);
            let mut next = Self::default();
            for (i, size) in [14, 22].into_iter().enumerate() {
                log.lfHeight = -px(size);
                if i == 1 {
                    log.lfWeight = FW_SEMIBOLD.0 as i32;
                }
                next.0[i] = CreateFontIndirectW(&log);
                if next.0[i].is_invalid() {
                    return Err(Error::from_thread());
                }
            }
            let w = px(680) + border_x;
            let h = px(520) + border_y;
            let mut old = RECT::default();
            GetWindowRect(hwnd, &mut old)?;
            let (x, y) = if center {
                (area.left + (width - w) / 2, area.top + (height - h) / 2)
            } else {
                (
                    old.left.max(area.left).min(area.right - w),
                    old.top.max(area.top).min(area.bottom - h),
                )
            };
            SetWindowPos(hwnd, None, x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER)?;
            for (child, _, _, _, [x, y, w, h]) in form.widgets() {
                MoveWindow(child, px(x), px(y), px(w), px(h), false)?;
            }
            for (child, _, id, _, _) in form.widgets() {
                let font = next.0[usize::from(matches!(id, form::BRAND | form::HEADING))];
                SendMessageW(
                    child,
                    WM_SETFONT,
                    Some(WPARAM(font.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
            *self = next;
            let _ = InvalidateRect(Some(hwnd), None, true);
        }
        Ok(())
    }
}

fn color(rgb: u32, system: SYS_COLOR_INDEX) -> COLORREF {
    if SYSTEM.get() {
        // SAFETY: Only predefined system color indices are supplied.
        COLORREF(unsafe { GetSysColor(system) })
    } else {
        COLORREF(rgb)
    }
}

fn brush(dc: HDC, fill: COLORREF) -> HBRUSH {
    // SAFETY: The stock brush belongs to Windows; its color is local to the supplied DC.
    unsafe {
        SetDCBrushColor(dc, fill);
        HBRUSH(GetStockObject(DC_BRUSH).0)
    }
}

pub fn background(dc: HDC) {
    for (x, y, w, h, rgb) in [
        (0, 0, 680, 520, BASE),
        (0, 0, 164, 520, SIDE),
        (188, 60, 466, 342, CARD),
    ] {
        let rect = RECT {
            left: px(x),
            top: px(y),
            right: px(x + w),
            bottom: px(y + h),
        };
        // SAFETY: WM_ERASEBKGND supplies a valid DC for synchronous painting.
        unsafe {
            FillRect(dc, &rect, brush(dc, color(rgb, COLOR_WINDOW)));
        }
    }
}

pub fn control(dc: HDC, child: HWND, field: bool) -> HBRUSH {
    // SAFETY: WM_CTLCOLOR provides a live control handle and its drawing context.
    unsafe {
        let id = GetDlgCtrlID(child);
        let background = match id {
            form::BRAND => SIDE,
            form::HEADING | form::MESSAGE => BASE,
            _ if field => FIELD,
            _ => CARD,
        };
        let text = match id {
            form::BRAND => ACCENT,
            0 | form::MESSAGE => MUTED,
            _ => TEXT,
        };
        let fill = color(background, COLOR_WINDOW);
        SetTextColor(dc, color(text, COLOR_WINDOWTEXT));
        SetBkColor(dc, fill);
        brush(dc, fill)
    }
}

pub fn button(item: &DRAWITEMSTRUCT) {
    let id = item.CtlID as i32;
    let nav = (form::GENERAL..=form::ABOUT).contains(&id);
    let dc = item.hDC;
    let mut rect = item.rcItem;
    // SAFETY: WM_DRAWITEM owns this DC. Only the stock brush and the button's existing font
    // are borrowed, and the original font is restored before returning to Windows.
    unsafe {
        let active = nav && GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) != 0;
        let disabled = item.itemState.0 & ODS_DISABLED.0 != 0;
        let (bg, fg) = if disabled {
            (
                color(0x373333, COLOR_BTNFACE),
                color(0xb0aaaa, COLOR_GRAYTEXT),
            )
        } else if item.itemState.0 & ODS_SELECTED.0 != 0 {
            (
                color(0x555050, COLOR_HIGHLIGHT),
                color(TEXT, COLOR_HIGHLIGHTTEXT),
            )
        } else if id == form::SAVE {
            (
                color(ACCENT, COLOR_HIGHLIGHT),
                color(SIDE, COLOR_HIGHLIGHTTEXT),
            )
        } else if active {
            (
                color(CARD, COLOR_HIGHLIGHT),
                color(TEXT, COLOR_HIGHLIGHTTEXT),
            )
        } else if nav {
            (color(SIDE, COLOR_WINDOW), color(MUTED, COLOR_WINDOWTEXT))
        } else {
            (color(0x484343, COLOR_BTNFACE), color(TEXT, COLOR_BTNTEXT))
        };
        FillRect(dc, &rect, brush(dc, bg));
        if active {
            let stripe = RECT {
                right: px(3),
                ..rect
            };
            FillRect(dc, &stripe, brush(dc, color(ACCENT, COLOR_HIGHLIGHTTEXT)));
        }
        if item.itemState.0 & ODS_FOCUS.0 != 0 {
            let _ = DrawFocusRect(dc, &rect);
        }
        let mut text = [0u16; 64];
        let len = GetWindowTextW(item.hwndItem, &mut text) as usize;
        let font = SendMessageW(item.hwndItem, WM_GETFONT, None, None);
        let old = SelectObject(dc, HGDIOBJ(font.0 as _));
        SetTextColor(dc, fg);
        SetBkColor(dc, bg);
        let align = if nav {
            rect.left += px(12);
            DT_LEFT
        } else {
            DT_CENTER
        };
        DrawTextW(
            dc,
            &mut text[..len],
            &mut rect,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
    }
}
