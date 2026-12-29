//! Buttons, checkboxes and radio buttons keep their native behavior and accessibility.
//! Only their painting is replaced. System contrast takes precedence.

use super::{
    canvas::Canvas,
    form::{self, Form, Kind},
};
use crate::actions::ClaudeIcon;
use std::cell::{Cell, RefCell};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            Gdi::*,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::{
                DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED,
                WM_MOUSELEAVE,
            },
            HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, SystemParametersInfoForDpi},
            Input::KeyboardAndMouse::{
                GetFocus, IsWindowEnabled, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, Error, Result},
};
use zenlid_core::icons::{Icon, mark};

pub fn style() -> WINDOW_STYLE {
    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN
}

// COLORREF uses BGR byte order.
const BASE: u32 = 0x1d1b1b;
const SIDE: u32 = 0x171515;
const CARD: u32 = 0x282626;
const RAISED: u32 = 0x333131;
const FIELD: u32 = 0x1c1a1a;
const LINE: u32 = 0x3a3838;
const BUTTON: u32 = 0x454343;
const TEXT: u32 = 0xffffff;
const MUTED: u32 = 0xaaa8a8;
const ACCENT: u32 = 0x459fff;
const ON: u32 = 0x56aa24;
const OFF: u32 = 0x4c4a4a;
const OUTLINE: u32 = 0x7d7777;

/// Subclass and timer ID for the painted controls.
const PAINT: usize = 1;

thread_local! {
    static SYSTEM: Cell<bool> = const { Cell::new(false) };
    static UNITS: Cell<i32> = const { Cell::new(96) };
    static PAGE: Cell<i32> = const { Cell::new(form::GENERAL) };
    static PAGE_OFFSET: Cell<i32> = const { Cell::new(0) };
    static HOT: Cell<isize> = const { Cell::new(0) };
    static SMALL: Cell<HFONT> = const { Cell::new(HFONT(std::ptr::null_mut())) };
    static CLAUDE_ICON: RefCell<Option<ClaudeIcon>> = const { RefCell::new(None) };
}

fn px(dip: i32) -> i32 {
    (dip * UNITS.get() + 48) / 96
}

#[derive(Default)]
pub struct Fonts([HFONT; 3]);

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
                .min((width - border_x) * 96 / form::SIZE.0)
                .min((height - border_y) * 96 / form::SIZE.1)
                .max(1);
            UNITS.set(units);
            let mut next = Self::default();
            if !SYSTEM.get() {
                // The same family as the notch. Windows substitutes it when missing.
                log.lfFaceName = [0; 32];
                for (to, from) in log
                    .lfFaceName
                    .iter_mut()
                    .zip("Segoe UI Variable Text".encode_utf16())
                {
                    *to = from;
                }
            }
            for (i, size) in [14, 12, 20].into_iter().enumerate() {
                log.lfHeight = -px(size);
                if i == 2 {
                    log.lfWeight = FW_SEMIBOLD.0 as i32;
                }
                next.0[i] = CreateFontIndirectW(&log);
                if next.0[i].is_invalid() {
                    return Err(Error::from_thread());
                }
            }
            let w = px(form::SIZE.0) + border_x;
            let h = px(form::SIZE.1) + border_y;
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
            for (child, _, _, kind, [x, y, w, h]) in form.widgets() {
                // Edit controls sit inside the rounded field that the background draws.
                let [x, y, w, h] = match kind {
                    Kind::Edit => [x + 10, y + (h - 19) / 2, w - 20, 19],
                    Kind::List => [x + 10, y + 8, w - 14, h - 16],
                    _ => [x, y, w, h],
                };
                MoveWindow(child, px(x), px(y), px(w), px(h), false)?;
            }
            SMALL.set(next.0[1]);
            for (child, _, id, _, _) in form.widgets() {
                let font = next.0[match id {
                    form::HEADING => 2,
                    form::HINT | form::SECTION | form::RECENT | form::MESSAGE | form::PATH => 1,
                    _ => 0,
                }];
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

/// The page decides which cards the background draws.
pub fn show_page(child: HWND, page: i32, offset: i32, show: impl FnOnce()) {
    // SAFETY: The child belongs to a live settings window on this thread. Its painting is off
    // while controls appear and disappear, and one repaint then covers all of them.
    unsafe {
        let parent = GetParent(child).unwrap_or_default();
        let visible = IsWindowVisible(parent).as_bool();
        if visible {
            SendMessageW(parent, WM_SETREDRAW, Some(WPARAM(0)), None);
        }
        PAGE.set(page);
        PAGE_OFFSET.set(offset);
        show();
        if visible {
            SendMessageW(parent, WM_SETREDRAW, Some(WPARAM(1)), None);
            let all = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN;
            let _ = RedrawWindow(Some(parent), None, None, all);
        }
    }
}

/// Repaint the field around an edit control when its focus changes.
pub fn field_focus(parent: HWND) {
    // SAFETY: Only invalidates our own window, which excludes its children from painting.
    unsafe {
        let _ = InvalidateRect(Some(parent), None, true);
    }
}

/// Give the window the same mark as the tray icon.
pub fn window_icon(hwnd: HWND) {
    // SAFETY: The buffers match the requested sizes. The window keeps both icons until exit.
    unsafe {
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetrics(metric).max(16);
            let mask = vec![0u8; ((size + 15) / 16 * 2 * size) as usize];
            let color = mark(size as u32);
            if let Ok(icon) = CreateIcon(None, size, size, 1, 32, mask.as_ptr(), color.as_ptr()) {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
    }
}

fn scaled([x, y, w, h]: [i32; 4]) -> [f32; 4] {
    [px(x), px(y), px(w), px(h)].map(|v| v as f32)
}

fn scaled_page([x, y, w, h]: [i32; 4]) -> [f32; 4] {
    scaled([x + PAGE_OFFSET.get(), y, w, h])
}

pub fn animations_enabled() -> bool {
    let mut enabled = BOOL(0);
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL into this stack buffer.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && enabled.as_bool()
    }
}

pub fn page_offset(form: &Form, page: i32, offset: i32) {
    PAGE_OFFSET.set(offset);
    for (child, control_page, _, kind, [x, y, w, h]) in form.widgets() {
        if control_page != page {
            continue;
        }
        let [x, y, w, h] = match kind {
            Kind::Edit => [x + 10, y + (h - 19) / 2, w - 20, 19],
            Kind::List => [x + 10, y + 8, w - 14, h - 16],
            _ => [x, y, w, h],
        };
        // SAFETY: Each child is owned by this Settings window on the current thread.
        unsafe {
            let _ = MoveWindow(child, px(x + offset), px(y), px(w), px(h), false);
        }
    }
    // SAFETY: The form's parent is the live Settings window on this thread.
    unsafe {
        let parent = GetParent(form.handle(form::GENERAL)).unwrap_or_default();
        let _ = InvalidateRect(Some(parent), None, false);
    }
}

/// A filled shape, which system contrast replaces with an outline.
fn plate(canvas: &Canvas, bounds: [f32; 4], radius: i32, fill: u32) {
    let radius = px(radius) as f32;
    canvas.plate(bounds, radius, color(fill, COLOR_WINDOW));
    if SYSTEM.get() {
        canvas.outline(bounds, radius, color(TEXT, COLOR_WINDOWTEXT), 1.0);
    }
}

pub fn background(dc: HDC, outline: bool) {
    let (width, height) = form::SIZE;
    for (x, w, rgb) in [
        (form::SIDEBAR, width - form::SIDEBAR, BASE),
        (0, form::SIDEBAR, SIDE),
    ] {
        let rect = RECT {
            left: px(x),
            top: 0,
            right: px(x + w),
            bottom: px(height),
        };
        // SAFETY: WM_ERASEBKGND supplies a valid DC for synchronous painting.
        unsafe {
            FillRect(dc, &rect, brush(dc, color(rgb, COLOR_WINDOW)));
        }
    }
    let canvas = Canvas::new(dc);
    let line = color(LINE, COLOR_WINDOWTEXT);
    let rule = |x, y, w| canvas.plate(scaled([x, y, w, 1]), 0.0, line);
    let page_rule = |x, y, w| canvas.plate(scaled_page([x, y, w, 1]), 0.0, line);
    let [left, span] = form::PANE;
    rule(16, form::FOOTER, form::SIDEBAR - 32);
    rule(left, form::FOOTER, span);

    let page = PAGE.get();
    for (card, rows) in form::groups(page) {
        plate(&canvas, scaled_page(card), 12, CARD);
        for &y in rows {
            page_rule(left + 14, y, span - 28);
        }
    }
    if page == form::DISPLAY {
        let preview = scaled_page([left + span - 146, 355, 134, 96]);
        plate(&canvas, preview, px(8), CARD);
        canvas.outline(preview, px(8) as f32, line, px(1) as f32);
        let [x, y, width, height] = preview;
        let gap = px(5) as f32;
        let between = px(4) as f32;
        let sample_width = (width - gap * 2.0 - between) / 2.0;
        let sample_height = height - gap * 2.0;
        let dark = [x + gap, y + gap, sample_width, sample_height];
        let light = [
            x + gap + sample_width + between,
            y + gap,
            sample_width,
            sample_height,
        ];
        for (sample, fill) in [(dark, 0x101010), (light, 0xdcd8d8)] {
            canvas.plate(sample, px(6) as f32, color(fill, COLOR_WINDOW));
            let notch = [
                sample[0] + px(7) as f32,
                sample[1] + px(14) as f32,
                sample[2] - px(14) as f32,
                px(10) as f32,
            ];
            canvas.plate(notch, px(4) as f32, color(0, COLOR_WINDOW));
            if outline || SYSTEM.get() {
                canvas.outline(
                    notch,
                    px(4) as f32,
                    color(OUTLINE, COLOR_WINDOWTEXT),
                    px(1) as f32,
                );
            }
        }
    }
    if page == form::MORE {
        for (icon, y) in [
            (Icon::Codex, 94),
            (Icon::Antigravity, 168),
            (Icon::Omp, 242),
        ] {
            let [x, y, size, _] = scaled_page([228, y, 16, 16]);
            if SYSTEM.get() {
                canvas.icon(icon, [x, y], size, color(ACCENT, COLOR_WINDOWTEXT));
            } else {
                canvas.brand_icon(icon, [x, y], size, color(ACCENT, COLOR_WINDOWTEXT));
            }
        }
    }
    // SAFETY: These queries only read focus state on this thread.
    let focus = unsafe { GetDlgCtrlID(GetFocus()) };
    for (id, field) in form::fields(page) {
        let bounds = scaled_page(field);
        plate(&canvas, bounds, 8, FIELD);
        let (line, system, width) = if id != 0 && id == focus {
            (ACCENT, COLOR_HIGHLIGHT, 2)
        } else {
            (LINE, COLOR_WINDOWTEXT, 1)
        };
        canvas.outline(bounds, px(8) as f32, color(line, system), px(width) as f32);
    }
}

pub fn control(dc: HDC, child: HWND, field: bool) -> HBRUSH {
    // SAFETY: WM_CTLCOLOR provides a live control handle and its drawing context.
    unsafe {
        let id = GetDlgCtrlID(child);
        let background = match id {
            form::HEADING | form::MESSAGE | form::SECTION => BASE,
            _ if field => FIELD,
            _ => CARD,
        };
        let text = match id {
            form::HINT | form::SECTION | form::MESSAGE | form::RECENT | form::PATH => MUTED,
            _ => TEXT,
        };
        let fill = color(background, COLOR_WINDOW);
        SetTextColor(dc, color(text, COLOR_WINDOWTEXT));
        SetBkColor(dc, fill);
        brush(dc, fill)
    }
}

/// Paint off screen first, so shapes and text appear together.
fn buffered(dc: HDC, bounds: &RECT, paint: impl FnOnce(HDC)) {
    let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
    // SAFETY: The bitmap and memory DC match the target and are released in reverse order.
    unsafe {
        let memory = CreateCompatibleDC(Some(dc));
        let bitmap = CreateCompatibleBitmap(dc, w, h);
        let old = SelectObject(memory, bitmap.into());
        paint(memory);
        let _ = BitBlt(
            dc,
            bounds.left,
            bounds.top,
            w,
            h,
            Some(memory),
            0,
            0,
            SRCCOPY,
        );
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }
}

fn label(dc: HDC, font: HFONT, text: &str, bounds: RECT, ink: COLORREF, align: DRAW_TEXT_FORMAT) {
    // Windows reads the buffer even when its length is zero.
    if text.is_empty() {
        return;
    }
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let mut bounds = bounds;
    // SAFETY: The font outlives this synchronous call and the previous one is restored.
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, ink);
        DrawTextW(
            dc,
            &mut text,
            &mut bounds,
            align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
    }
}

fn caption(hwnd: HWND) -> (String, HFONT) {
    let mut text = [0u16; 160];
    // SAFETY: The control is live on this thread. It lends its font until the next layout.
    unsafe {
        let len = GetWindowTextW(hwnd, &mut text) as usize;
        let font = SendMessageW(hwnd, WM_GETFONT, None, None);
        (String::from_utf16_lossy(&text[..len]), HFONT(font.0 as _))
    }
}

pub fn set_claude_icon(button: HWND, icon: Option<ClaudeIcon>) {
    CLAUDE_ICON.set(icon);
    // SAFETY: The button is live on the Settings thread.
    unsafe {
        let _ = InvalidateRect(Some(button), None, false);
    }
}

fn nav_icon(id: i32) -> (Option<Icon>, u32) {
    match id {
        form::MORE => (Some(Icon::Codex), 0x8f6a2e),
        form::TABS => (Some(Icon::Switch), 0x4a7d3f),
        form::GENERAL => (Some(Icon::Settings), 0x777477),
        form::DISPLAY => (Some(Icon::Display), 0xa75158),
        form::AGENTS => (Some(Icon::Agents), 0xa26628),
        form::CLAUDE => (None, 0x3b5586),
        form::ALERTS => (Some(Icon::Speaker), 0x5b3f9e),
        form::MUSIC => (Some(Icon::Music), 0x693db1),
        form::TIMER => (Some(Icon::Timer), 0xc45a75),
        form::SHELF => (Some(Icon::Shelf), 0x2f7fa8),
        form::SYSTEM => (Some(Icon::System), 0x8a8a2f),
        form::WEATHER => (Some(Icon::CloudSun), 0xb87a3a),
        _ => (Some(Icon::About), 0x625e62),
    }
}

pub fn button(item: &DRAWITEMSTRUCT) {
    buffered(item.hDC, &item.rcItem, |dc| paint_button(dc, item));
}

fn paint_button(dc: HDC, item: &DRAWITEMSTRUCT) {
    let id = item.CtlID as i32;
    let nav = (form::MORE..=form::ABOUT).contains(&id);
    let has = |state: windows::Win32::UI::Controls::ODS_FLAGS| item.itemState.0 & state.0 != 0;
    // SAFETY: The selection flag belongs to this live button.
    let active = nav && unsafe { GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) } != 0;
    let hot = HOT.get() == item.hwndItem.0 as isize;
    let behind = match id {
        _ if nav => SIDE,
        form::SAVE | form::RELOAD | form::RESULT..=form::LAST_RESULT => BASE,
        _ => CARD,
    };
    let (fill, ink) = if has(ODS_DISABLED) {
        (
            Some(color(0x373333, COLOR_BTNFACE)),
            color(0x857d7d, COLOR_GRAYTEXT),
        )
    } else if id == form::SAVE {
        let accent = if has(ODS_SELECTED) {
            0x3b8ae0
        } else if hot {
            0x66b1ff
        } else {
            ACCENT
        };
        (
            Some(color(accent, COLOR_HIGHLIGHT)),
            color(SIDE, COLOR_HIGHLIGHTTEXT),
        )
    } else if nav {
        let fill = if active {
            Some(color(0x2e2b2b, COLOR_HIGHLIGHT))
        } else {
            hot.then(|| color(0x201d1d, COLOR_WINDOW))
        };
        let ink = if active {
            color(TEXT, COLOR_HIGHLIGHTTEXT)
        } else {
            color(0xd1cbcb, COLOR_WINDOWTEXT)
        };
        (fill, ink)
    } else {
        let fill = if has(ODS_SELECTED) {
            0x3a3636
        } else if hot {
            0x575151
        } else {
            BUTTON
        };
        (Some(color(fill, COLOR_BTNFACE)), color(TEXT, COLOR_BTNTEXT))
    };
    let rect = RECT {
        left: 0,
        top: 0,
        right: item.rcItem.right - item.rcItem.left,
        bottom: item.rcItem.bottom - item.rcItem.top,
    };
    // SAFETY: The buffer DC is valid for this synchronous fill.
    unsafe {
        FillRect(dc, &rect, brush(dc, color(behind, COLOR_WINDOW)));
    }
    let bounds = [0.0, 0.0, rect.right as f32, rect.bottom as f32];
    let radius = px(7) as f32;
    let canvas = Canvas::new(dc);
    if let Some(fill) = fill {
        canvas.plate(bounds, radius, fill);
        if SYSTEM.get() && !nav {
            canvas.outline(bounds, radius, color(TEXT, COLOR_BTNTEXT), 1.0);
        }
    }
    let mut text = rect;
    let align = if nav {
        text.left = px(40);
        DT_LEFT
    } else {
        DT_CENTER
    };
    let official = id == form::CLAUDE && !SYSTEM.get() && CLAUDE_ICON.with_borrow(Option::is_some);
    if nav && !official {
        let (icon, tint) = nav_icon(id);
        let edge = px(22) as f32;
        let left = px(8) as f32;
        let top = (bounds[3] - edge) / 2.0;
        let tile = [left, top, edge, edge];
        let front = color(TEXT, COLOR_WINDOWTEXT);
        canvas.plate(tile, px(5) as f32, color(tint, COLOR_WINDOW));
        if SYSTEM.get() {
            canvas.outline(tile, px(5) as f32, front, px(1) as f32);
        }
        if let Some(icon) = icon {
            let size = px(15) as f32;
            let pad = (edge - size) / 2.0;
            canvas.icon(icon, [left + pad, top + pad], size, front);
        } else {
            canvas.ring(
                [left + edge / 2.0, top + edge / 2.0],
                px(6) as f32,
                color(0xa2a0a0, COLOR_WINDOWTEXT),
                front,
            );
        }
    }
    if has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT) {
        let line = if id == form::SAVE { TEXT } else { ACCENT };
        canvas.outline(bounds, radius, color(line, COLOR_HIGHLIGHT), px(2) as f32);
    }
    drop(canvas);
    if official {
        CLAUDE_ICON.with_borrow(|icon| {
            if let Some(icon) = icon {
                let edge = px(24);
                // SAFETY: The buffer DC and icon stay live for this synchronous draw.
                unsafe {
                    let _ = DrawIconEx(
                        dc,
                        px(7),
                        (rect.bottom - edge) / 2,
                        icon.handle(),
                        edge,
                        edge,
                        0,
                        None,
                        DI_NORMAL,
                    );
                }
            }
        });
    }
    let (caption, font) = caption(item.hwndItem);
    label(dc, font, &caption, text, ink, align);
}

/// Replace the painting of a native button, checkbox or radio button.
pub fn adopt(hwnd: HWND) -> Result<()> {
    // SAFETY: The control is live on this thread and removes the subclass when destroyed.
    unsafe { SetWindowSubclass(hwnd, Some(painted), PAINT, 0) }.ok()
}

fn style_of(hwnd: HWND) -> i32 {
    // SAFETY: Only reads the style of a live control.
    unsafe { GetWindowLongW(hwnd, GWL_STYLE) }
}

fn is_checked(hwnd: HWND) -> bool {
    // SAFETY: A native query with no pointers.
    unsafe { SendMessageW(hwnd, BM_GETCHECK, None, None).0 == 1 }
}

fn animations() -> bool {
    let mut enabled = BOOL(0);
    // SAFETY: Windows writes one BOOL into this live buffer.
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
        .is_ok()
            && enabled.as_bool()
    }
}

unsafe extern "system" fn painted(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Windows calls this on the owning thread with a live control and valid message
    // data. USERDATA of a checkbox holds only its switch position from 0 to 100.
    unsafe {
        let kind = style_of(hwnd) & 0xf;
        let toggle = kind == BS_AUTOCHECKBOX;
        let owner_drawn = kind == BS_OWNERDRAW;
        match msg {
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(hwnd, Some(painted), PAINT);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEMOVE if HOT.get() != hwnd.0 as isize => {
                HOT.set(hwnd.0 as isize);
                let mut event = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut event);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            WM_MOUSELEAVE => {
                if HOT.get() == hwnd.0 as isize {
                    HOT.set(0);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            WM_PAINT if !owner_drawn => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                buffered(dc, &rect, |dc| {
                    if toggle {
                        paint_toggle(dc, hwnd, rect);
                    } else {
                        paint_segment(dc, hwnd, rect);
                    }
                });
                let _ = EndPaint(hwnd, &paint);
                return LRESULT(0);
            }
            WM_TIMER if toggle && w.0 == PAINT => {
                let goal = if is_checked(hwnd) { 100 } else { 0 };
                let at = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
                let next = at + (goal - at).clamp(-14, 14);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, next);
                if next == goal {
                    let _ = KillTimer(Some(hwnd), PAINT);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                return LRESULT(0);
            }
            // The native control paints itself directly in response to these. Keep it from
            // drawing over ours, then repaint once.
            BM_SETCHECK | BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_SETTEXT
            | WM_UPDATEUISTATE
                if !owner_drawn && style_of(hwnd) & WS_VISIBLE.0 as i32 != 0 =>
            {
                DefWindowProcW(hwnd, WM_SETREDRAW, WPARAM(0), LPARAM(0));
                let result = DefSubclassProc(hwnd, msg, w, l);
                DefWindowProcW(hwnd, WM_SETREDRAW, WPARAM(1), LPARAM(0));
                if toggle && msg == BM_SETCHECK {
                    settle(hwnd, animations());
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                return result;
            }
            BM_SETCHECK if toggle => {
                let result = DefSubclassProc(hwnd, msg, w, l);
                settle(hwnd, false);
                return result;
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

/// Slide the switch to its state, or place it there at once.
fn settle(hwnd: HWND, animate: bool) {
    // SAFETY: The timer and stored position belong to this live checkbox.
    unsafe {
        if animate && SetTimer(Some(hwnd), PAINT, 15, None) != 0 {
            return;
        }
        let goal = if is_checked(hwnd) { 100 } else { 0 };
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, goal);
    }
}

/// Whether keyboard focus should be visible on this control.
fn focused(hwnd: HWND) -> bool {
    // SAFETY: Read-only queries on this thread.
    unsafe {
        GetFocus() == hwnd
            && SendMessageW(hwnd, WM_QUERYUISTATE, None, None).0 as u32 & UISF_HIDEFOCUS == 0
    }
}

fn mix(from: u32, to: u32, t: i32) -> u32 {
    let channel = |shift: u32| {
        let (a, b) = ((from >> shift & 255) as i32, (to >> shift & 255) as i32);
        ((a + (b - a) * t / 100) as u32) << shift
    };
    channel(0) | channel(8) | channel(16)
}

fn paint_toggle(dc: HDC, hwnd: HWND, rect: RECT) {
    // SAFETY: The buffer DC and the control are live for these synchronous calls.
    let (enabled, at) = unsafe {
        FillRect(dc, &rect, brush(dc, color(CARD, COLOR_WINDOW)));
        (
            IsWindowEnabled(hwnd).as_bool(),
            GetWindowLongPtrW(hwnd, GWLP_USERDATA) as i32,
        )
    };
    let canvas = Canvas::new(dc);
    let bounds = [0.0, 0.0, rect.right as f32, rect.bottom as f32];
    let hot = enabled && HOT.get() == hwnd.0 as isize;
    if hot && !SYSTEM.get() {
        canvas.plate(bounds, px(7) as f32, COLORREF(RAISED));
    }
    let (w, h) = (px(38), px(22));
    let (x, y) = (rect.right - px(8) - w, (rect.bottom - h) / 2);
    let track = [x as f32, y as f32, w as f32, h as f32];
    let round = h as f32 / 2.0;
    let (fill, knob) = if SYSTEM.get() {
        let on = at >= 50;
        canvas.plate(
            track,
            round,
            color(0, if on { COLOR_HIGHLIGHT } else { COLOR_WINDOW }),
        );
        canvas.outline(track, round, color(0, COLOR_WINDOWTEXT), 1.0);
        let system = if on {
            COLOR_HIGHLIGHTTEXT
        } else {
            COLOR_WINDOWTEXT
        };
        (None, color(0, system))
    } else {
        let fade = |c| if enabled { c } else { mix(CARD, c, 40) };
        (Some(COLORREF(fade(mix(OFF, ON, at)))), COLORREF(fade(TEXT)))
    };
    if let Some(fill) = fill {
        canvas.plate(track, round, fill);
    }
    let inset = px(5) as f32 / 2.0;
    let d = h as f32 - 2.0 * inset;
    let left = track[0] + inset + (track[2] - 2.0 * inset - d) * at as f32 / 100.0;
    canvas.plate([left, track[1] + inset, d, d], d / 2.0, knob);
    if focused(hwnd) {
        let line = color(ACCENT, COLOR_HIGHLIGHT);
        canvas.outline(bounds, px(7) as f32, line, px(2) as f32);
    }
    drop(canvas);
    let (text, font) = caption(hwnd);
    let ink = if enabled {
        color(TEXT, COLOR_WINDOWTEXT)
    } else {
        color(0x857d7d, COLOR_GRAYTEXT)
    };
    let row = |top, bottom| RECT {
        left: px(8),
        top,
        right: x - px(12),
        bottom,
    };
    match text.split_once('\n') {
        Some((title, hint)) => {
            let middle = rect.bottom / 2;
            label(dc, font, title, row(middle - px(16), middle), ink, DT_LEFT);
            label(
                dc,
                SMALL.get(),
                hint,
                row(middle, middle + px(16)),
                if enabled {
                    color(MUTED, COLOR_WINDOWTEXT)
                } else {
                    ink
                },
                DT_LEFT,
            );
        }
        None => label(dc, font, &text, row(0, rect.bottom), ink, DT_LEFT),
    }
}

fn paint_segment(dc: HDC, hwnd: HWND, rect: RECT) {
    let checked = is_checked(hwnd);
    // SAFETY: The buffer DC and the control are live for these synchronous calls.
    let enabled = unsafe {
        FillRect(dc, &rect, brush(dc, color(FIELD, COLOR_WINDOW)));
        IsWindowEnabled(hwnd).as_bool()
    };
    let canvas = Canvas::new(dc);
    let bounds = [0.0, 0.0, rect.right as f32, rect.bottom as f32];
    let radius = px(6) as f32;
    let hot = enabled && HOT.get() == hwnd.0 as isize;
    if checked {
        canvas.plate(bounds, radius, color(BUTTON, COLOR_HIGHLIGHT));
    } else if hot {
        canvas.plate(bounds, radius, color(CARD, COLOR_WINDOW));
    }
    if focused(hwnd) {
        canvas.outline(
            bounds,
            radius,
            color(ACCENT, COLOR_WINDOWTEXT),
            px(2) as f32,
        );
    }
    drop(canvas);
    let ink = if !enabled {
        color(0x857d7d, COLOR_GRAYTEXT)
    } else if checked {
        color(TEXT, COLOR_HIGHLIGHTTEXT)
    } else {
        color(0xd1cbcb, COLOR_WINDOWTEXT)
    };
    let (text, font) = caption(hwnd);
    label(dc, font, &text, rect, ink, DT_CENTER);
}
