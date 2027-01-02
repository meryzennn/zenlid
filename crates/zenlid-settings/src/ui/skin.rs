//! Buttons, checkboxes and radio buttons keep their native behavior and accessibility.
//! Only their painting is replaced. System contrast takes precedence.

use super::{
    canvas::Canvas,
    form::{self, Form, Kind},
};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DwmFlush, DwmSetWindowAttribute,
            },
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::{
                DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED,
                TB_ENDTRACK, TBM_SETPOS, WM_MOUSELEAVE,
            },
            HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi},
            Input::KeyboardAndMouse::{
                GetCapture, GetFocus, IsWindowEnabled, ReleaseCapture, SetCapture, SetFocus,
                TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_F4, VK_UP,
            },
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, Error, PCWSTR, Result, w},
};
use zenlid_core::{
    config::{ACCENTS, CLOCKS, THEMES},
    digits::{BARS, DOTS, LINES, hands},
    icons::{Icon, Step},
    theme::{Edge, Theme},
};

mod question;
pub use question::{Question, ask};

/// The marks of the agents, in the order of `Host::ALL`.
const AGENT_ICONS: [Icon; 7] = [
    Icon::Claude,
    Icon::Codex,
    Icon::Antigravity,
    Icon::Omp,
    Icon::OpenCode,
    Icon::Cursor,
    Icon::Pi,
];

pub fn style() -> WINDOW_STYLE {
    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN
}

// COLORREF uses BGR byte order.
const BASE: u32 = 0x1e1b1b;
const SIDE: u32 = 0x131111;
const CARD: u32 = 0x2a2727;
const RAISED: u32 = 0x333131;
const FIELD: u32 = 0x1c1a1a;
const LINE: u32 = 0x373333;
const BUTTON: u32 = 0x454343;
const TEXT: u32 = 0xffffff;
const MUTED: u32 = 0xa3a3a3;
const ACCENT: u32 = 0x459fff;
const ON: u32 = 0x8ad35f;
const OFF: u32 = 0x4c4a4a;
const OUTLINE: u32 = 0x7d7777;
const CLOSE: u32 = 0x575fff;

/// Subclass and timer ID for the painted controls.
const PAINT: usize = 1;

/// A tab row in the hand: where it was grabbed, and whether it has moved yet.
#[derive(Clone, Copy)]
struct Grab {
    y: i32,
    moved: bool,
}

thread_local! {
    static SYSTEM: Cell<bool> = const { Cell::new(false) };
    static UNITS: Cell<i32> = const { Cell::new(96) };
    static PAGE: Cell<i32> = const { Cell::new(form::GENERAL) };
    /// Switches on their way: the control, where it started and when.
    static SLIDING: RefCell<Vec<(HWND, isize, Instant)>> = const { RefCell::new(Vec::new()) };
    static GRAB: Cell<Option<Grab>> = const { Cell::new(None) };
    static THEME: Cell<Theme> = const { Cell::new(Theme::Black) };
    static TINT: Cell<u32> = const { Cell::new(ACCENT) };
    static HOT: Cell<isize> = const { Cell::new(0) };
    static SMALL: Cell<HFONT> = const { Cell::new(HFONT(std::ptr::null_mut())) };
}

pub fn px(dip: i32) -> i32 {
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
            let dark = i32::from(!SYSTEM.get() && !THEME.get().is_light());
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const dark).cast(),
                size_of::<i32>() as u32,
            );
            // Without a title bar, Windows needs to be told about the corners and the shadow.
            let corners = DWMWCP_ROUND.0;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const corners).cast(),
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
            let width = area.right - area.left;
            let height = area.bottom - area.top;
            // Allow larger system text when the display has room, keeping Save inside the work area.
            let mut log = metrics.lfMessageFont;
            let units = (dpi as i32)
                .max(log.lfHeight.abs() * 96 / 14)
                .min(width * 96 / form::SIZE.0)
                .min(height * 96 / form::SIZE.1)
                .max(1);
            UNITS.set(units);
            let mut next = Self::default();
            for (i, size) in [14, 12, 20].into_iter().enumerate() {
                log.lfHeight = -px(size);
                if i == 2 {
                    log.lfWeight = FW_SEMIBOLD.0 as i32;
                }
                if !SYSTEM.get() {
                    let face = if i == 2 { "Geist SemiBold" } else { "Geist" };
                    log.lfFaceName = [0; 32];
                    for (to, from) in log.lfFaceName.iter_mut().zip(face.encode_utf16()) {
                        *to = from;
                    }
                }
                next.0[i] = CreateFontIndirectW(&log);
                if next.0[i].is_invalid() {
                    return Err(Error::from_thread());
                }
            }
            let w = px(form::SIZE.0);
            let h = px(form::SIZE.1);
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
            SetWindowPos(
                hwnd,
                None,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED,
            )?;
            for (child, _, _, kind, [x, y, w, h]) in form.widgets() {
                // Edit controls sit inside the rounded field that the background draws.
                let [x, y, w, h] = match kind {
                    Kind::Edit | Kind::Keys => [x + 10, y + (h - 19) / 2, w - 20, 19],
                    Kind::List => [x + 10, y + 8, w - 14, h - 16],
                    _ => [x, y, w, h],
                };
                MoveWindow(child, px(x), px(y), px(w), px(h), false)?;
            }
            form.settle_tabs(None, 1.0);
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

/// The way from RGB, which the settings use, to the BGR of Windows.
fn bgr(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}

/// Takes the theme of the notch, and its accent for selections, sliders and focus.
pub fn recolor(hwnd: HWND, theme: Theme, accent: u32) {
    let same_accent = TINT.replace(bgr(accent)) == bgr(accent);
    if THEME.replace(theme) == theme && same_accent {
        return;
    }
    let dark = i32::from(!SYSTEM.get() && !theme.is_light());
    // SAFETY: Only changes and repaints our own window and its controls.
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark).cast(),
            size_of::<i32>() as u32,
        );
        let all = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN;
        let _ = RedrawWindow(Some(hwnd), None, None, all);
    }
}

/// One of the colors above in the chosen theme.
fn themed(rgb: u32) -> COLORREF {
    let rgb = if rgb == ACCENT { TINT.get() } else { rgb };
    COLORREF(bgr(THEME.get().shade(bgr(rgb))))
}

fn color(rgb: u32, system: SYS_COLOR_INDEX) -> COLORREF {
    if SYSTEM.get() {
        // SAFETY: Only predefined system color indices are supplied.
        COLORREF(unsafe { GetSysColor(system) })
    } else {
        themed(rgb)
    }
}

/// The page behind the cards as an opaque pixel of a picture.
pub fn page_color() -> u32 {
    0xff00_0000 | color(BASE, COLOR_WINDOW).0.swap_bytes() >> 8
}

fn brush(dc: HDC, fill: COLORREF) -> HBRUSH {
    // SAFETY: The stock brush belongs to Windows; its color is local to the supplied DC.
    unsafe {
        SetDCBrushColor(dc, fill);
        HBRUSH(GetStockObject(DC_BRUSH).0)
    }
}

/// The page decides which cards the background draws.
pub fn show_page(child: HWND, page: i32, show: impl FnOnce()) {
    PAGE.set(page);
    show();
    // One repaint covers every control that came or went. `WM_SETREDRAW` is no help here: on a
    // window of its own it takes the whole window off the screen for a frame.
    // SAFETY: The child belongs to a live settings window on this thread.
    unsafe {
        let parent = GetParent(child).unwrap_or_default();
        let all = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN;
        let _ = RedrawWindow(Some(parent), None, None, all);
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
    // SAFETY: 1 is the only icon of this program. The window keeps both sizes until exit.
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let size = GetSystemMetrics(metric).max(16);
            let name = PCWSTR(1 as _);
            if let Ok(icon) = LoadImageW(
                Some(module.into()),
                name,
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            ) {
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

/// Gives GDI the fonts of the notch for as long as this process runs.
pub fn load_font() -> Result<()> {
    static GEIST: &[u8] = include_bytes!("../../../../assets/fonts/Geist.ttf");
    static MONO: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMono.ttf");
    for data in [GEIST, MONO] {
        let mut count = 0;
        // SAFETY: Windows copies the font data before returning.
        let font = unsafe {
            AddFontMemResourceEx(
                data.as_ptr().cast(),
                data.len() as u32,
                None,
                &raw mut count,
            )
        };
        if font.is_invalid() {
            return Err(Error::from_thread());
        }
    }
    Ok(())
}

fn scaled([x, y, w, h]: [i32; 4]) -> [f32; 4] {
    [px(x), px(y), px(w), px(h)].map(|v| v as f32)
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

/// How long the window takes to appear and to leave.
const OPEN: Duration = Duration::from_millis(260);
const LEAVE: Duration = Duration::from_millis(140);
const LIFT_DIP: i32 = 22;

/// Fades the window in while it rises, or out while it sinks. This blocks for a moment, in
/// which nobody could use the window anyway.
pub fn glide(hwnd: HWND, opens: bool) {
    // SAFETY: The window is live and owned by this thread. Every call copies its arguments.
    unsafe {
        let fade = |alpha: f32| {
            let alpha = (255.0 * alpha) as u8;
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
        };
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        let mut home = RECT::default();
        let _ = GetWindowRect(hwnd, &mut home);
        let place = |lift: f32| {
            let y = home.top + (px(LIFT_DIP) as f32 * lift).round() as i32;
            let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(hwnd, None, home.left, y, 0, 0, flags);
        };
        if opens {
            fade(0.0);
            place(1.0);
            let _ = ShowWindow(hwnd, SW_SHOW);
            // The first visible frame already shows every control.
            let all = RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW;
            let _ = RedrawWindow(Some(hwnd), None, None, all);
        }
        let length = if opens { OPEN } else { LEAVE };
        let start = Instant::now();
        loop {
            let t = (start.elapsed().as_secs_f32() / length.as_secs_f32()).min(1.0);
            let shown = if opens {
                1.0 - (1.0 - t).powi(3)
            } else {
                1.0 - t * t
            };
            fade(shown);
            place((1.0 - shown) * if opens { 1.0 } else { 0.5 });
            if t >= 1.0 {
                break;
            }
            // Without a compositor there is no frame to wait for.
            if DwmFlush().is_err() {
                std::thread::sleep(Duration::from_millis(8));
            }
        }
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

/// The card behind a group of controls, with the edge of the theme. Controls are painted on top
/// of it with its color, so the edge lies around the card instead of in it.
fn card_plate(canvas: &Canvas, [x, y, w, h]: [f32; 4]) {
    let edge = THEME.get().edge();
    if SYSTEM.get() || edge == Edge::Soft {
        return plate(canvas, [x, y, w, h], 12, CARD);
    }
    let line = px(2) as f32;
    let ink = color(TEXT, COLOR_WINDOWTEXT);
    let around = |left: f32, right: f32, ink| {
        let size = [w + left + right, h + left + right];
        canvas.plate([x - left, y - left, size[0], size[1]], 0.0, ink);
    };
    match edge {
        Edge::Soft => {}
        Edge::Block => {
            around(line, 2.5 * line, ink);
        }
        Edge::Line => around(1.0, 1.0, color(OUTLINE, COLOR_WINDOWTEXT)),
        Edge::Bevel => {
            around(line, 0.0, COLORREF(0xffffff));
            canvas.plate([x, y, w + line, h + line], 0.0, COLORREF(0x646b6f));
        }
    }
    canvas.plate([x, y, w, h], 0.0, color(CARD, COLOR_WINDOW));
}

pub fn background(dc: HDC) {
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
    let [left, span] = form::PANE;
    rule(16, form::FOOTER, form::SIDEBAR - 32);
    rule(left, form::FOOTER, span);
    let page = PAGE.get();
    for (card, rows) in form::groups(page) {
        card_plate(&canvas, scaled(card));
        for &y in rows {
            rule(left + 14, y, span - 28);
        }
    }
    if page == form::ABOUT {
        canvas.logo(scaled([228, 92, 48, 48]));
    }
    if page == form::MORE {
        for (icon, y) in AGENT_ICONS.into_iter().zip((90..).step_by(30)) {
            let [x, y, size, _] = scaled([228, y, 16, 16]);
            if SYSTEM.get() {
                canvas.icon(icon, [x, y], size, color(ACCENT, COLOR_WINDOWTEXT));
            } else {
                canvas.brand_icon(icon, [x, y], size, color(TEXT, COLOR_WINDOWTEXT));
            }
        }
    }
    // SAFETY: These queries only read focus state on this thread.
    let focus = unsafe { GetDlgCtrlID(GetFocus()) };
    for (id, field) in form::fields(page) {
        let bounds = scaled(field);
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
            _ if field || id == form::KEYS => FIELD,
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

fn nav_icon(id: i32) -> Icon {
    match id {
        form::TABS => Icon::Switch,
        form::GENERAL => Icon::Settings,
        form::LOOK => Icon::Zenlid,
        form::DISPLAY => Icon::Display,
        form::AGENTS => Icon::Agents,
        form::ALERTS => Icon::Speaker,
        _ => Icon::About,
    }
}

pub fn button(item: &DRAWITEMSTRUCT) {
    buffered(item.hDC, &item.rcItem, |dc| paint_button(dc, item));
}

fn paint_button(dc: HDC, item: &DRAWITEMSTRUCT) {
    let id = item.CtlID as i32;
    let nav = form::in_sidebar(id);
    // Opens a page inside of this one.
    let leads = form::parent(id).is_some();
    let has = |state: windows::Win32::UI::Controls::ODS_FLAGS| item.itemState.0 & state.0 != 0;
    // SAFETY: The selection flag belongs to this live button.
    let active = nav && unsafe { GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) } != 0;
    let hot = HOT.get() == item.hwndItem.0 as isize;
    let behind = match id {
        _ if nav || id == form::CLOSE => SIDE,
        form::BACK | form::RESULT..=form::LAST_RESULT => BASE,
        _ if leads => BASE,
        _ => CARD,
    };
    let (fill, ink) = if has(ODS_DISABLED) {
        (
            Some(color(0x373333, COLOR_BTNFACE)),
            color(0x857d7d, COLOR_GRAYTEXT),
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
    if id == form::CLOSE {
        return paint_close(dc, bounds, hot, has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT));
    }
    let radius = px(7) as f32;
    let canvas = Canvas::new(dc);
    if id == form::BACK {
        if hot {
            canvas.plate(bounds, radius, color(BUTTON, COLOR_BTNFACE));
        }
        let edge = px(18) as f32;
        let at = [(bounds[2] - edge) / 2.0, (bounds[3] - edge) / 2.0];
        canvas.icon(Icon::Left, at, edge, color(TEXT, COLOR_WINDOWTEXT));
        if has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT) {
            canvas.outline(bounds, radius, color(ACCENT, COLOR_HIGHLIGHT), px(2) as f32);
        }
        return;
    }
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
    if nav {
        let edge = px(18) as f32;
        let left = px(10) as f32;
        let top = (bounds[3] - edge) / 2.0;
        let front = if active {
            color(TEXT, COLOR_HIGHLIGHTTEXT)
        } else {
            color(MUTED, COLOR_WINDOWTEXT)
        };
        canvas.icon(nav_icon(id), [left, top], edge, front);
    } else if leads {
        let edge = px(12) as f32;
        let at = [bounds[2] - px(18) as f32, (bounds[3] - edge) / 2.0];
        canvas.icon(Icon::Right, at, edge, color(MUTED, COLOR_BTNTEXT));
        text.right -= px(14);
    }
    if has(ODS_FOCUS) && !has(ODS_NOFOCUSRECT) {
        canvas.outline(bounds, radius, color(ACCENT, COLOR_HIGHLIGHT), px(2) as f32);
    }
    drop(canvas);
    let (caption, font) = caption(item.hwndItem);
    label(dc, font, &caption, text, ink, align);
}

/// The red dot in the corner. Its cross appears under the pointer, and always with system
/// contrast, where the color says nothing.
fn paint_close(dc: HDC, bounds: [f32; 4], hot: bool, focus: bool) {
    let canvas = Canvas::new(dc);
    let (middle, size) = (bounds[2] / 2.0, px(13) as f32);
    let edge = middle - size / 2.0;
    let dot = [edge, edge, size, size];
    canvas.plate(dot, size / 2.0, color(CLOSE, COLOR_WINDOW));
    if SYSTEM.get() {
        canvas.outline(dot, size / 2.0, color(TEXT, COLOR_WINDOWTEXT), 1.0);
    }
    if hot || focus || SYSTEM.get() {
        let ink = color(0x0b0b4d, COLOR_WINDOWTEXT);
        let cross = px(12) as f32;
        let corner = middle - cross / 2.0;
        canvas.icon(Icon::Close, [corner, corner], cross, ink);
    }
    if focus {
        let line = color(ACCENT, COLOR_HIGHLIGHT);
        canvas.outline(bounds, middle, line, px(2) as f32);
    }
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

fn is_tab(id: i32) -> bool {
    (form::TAB..=form::LAST_TAB).contains(&id)
}

fn mouse(l: LPARAM) -> (i32, i32) {
    (i32::from(l.0 as i16), i32::from((l.0 >> 16) as i16))
}

/// Where the switch of a row begins. A tab row has an arrow behind it.
fn switch_left(width: i32, tab: bool) -> i32 {
    width - px(if tab { 30 } else { 8 }) - px(38)
}

/// Lets a tab row be dragged, or opened with a click on its name, without turning it on or off. Returns whether the native
/// checkbox should not see the message.
fn drag(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> bool {
    // SAFETY: The row and its parent are live windows of this thread, which copies the
    // scalar arguments of each message.
    unsafe {
        let id = GetDlgCtrlID(hwnd);
        let tell = |how, top: i32| {
            let parent = GetParent(hwnd).unwrap_or_default();
            let what = WPARAM(id as usize | how << 16);
            SendMessageW(
                parent,
                super::MOVE_TAB,
                Some(what),
                Some(LPARAM(top as isize)),
            );
        };
        match msg {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => GRAB.set(Some(Grab {
                y: mouse(l).1,
                moved: false,
            })),
            WM_MOUSEMOVE if GetCapture() == hwnd => {
                let Some(grab) = GRAB.get() else { return false };
                let by = mouse(l).1 - grab.y;
                if !grab.moved && by.abs() < px(4) {
                    return false;
                }
                GRAB.set(Some(Grab {
                    moved: true,
                    ..grab
                }));
                let mut at = [windows::Win32::Foundation::POINT { x: 0, y: by }];
                MapWindowPoints(Some(hwnd), GetParent(hwnd).ok(), &mut at);
                tell(super::TAB_DRAGGED, at[0].y);
                return true;
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                let Some(grab) = GRAB.take() else {
                    return false;
                };
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let (x, y) = mouse(l);
                let switch = switch_left(rect.right, true) - px(6);
                let name =
                    (0..switch).contains(&x) || (rect.right - px(30)..rect.right).contains(&x);
                let page = form::tab_page(id)
                    .filter(|_| msg == WM_LBUTTONUP && name && (0..rect.bottom).contains(&y));
                if msg == WM_LBUTTONUP && (grab.moved || page.is_some()) {
                    // A checkbox that is no longer pushed in does not change on release.
                    SendMessageW(hwnd, BM_SETSTATE, Some(WPARAM(0)), None);
                    DefSubclassProc(hwnd, msg, w, LPARAM(-1));
                }
                if grab.moved {
                    tell(super::TAB_DROPPED, 0);
                } else if let Some(page) = page {
                    let parent = GetParent(hwnd).ok();
                    let _ = PostMessageW(parent, WM_COMMAND, WPARAM(page as usize), LPARAM(0));
                }
                return msg == WM_LBUTTONUP && (grab.moved || page.is_some());
            }
            WM_SYSKEYDOWN if w.0 == VK_UP.0 as usize => {
                tell(super::TAB_UP, 0);
                return true;
            }
            WM_SYSKEYDOWN if w.0 == VK_DOWN.0 as usize => {
                tell(super::TAB_DOWN, 0);
                return true;
            }
            _ => {}
        }
        false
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
        if toggle && is_tab(GetDlgCtrlID(hwnd)) && drag(hwnd, msg, w, l) {
            return LRESULT(0);
        }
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
                    } else if let Some(look) = look(GetDlgCtrlID(hwnd)) {
                        paint_look(dc, hwnd, rect, look);
                    } else {
                        paint_segment(dc, hwnd, rect);
                    }
                });
                let _ = EndPaint(hwnd, &paint);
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
                    settle(hwnd, animations_enabled());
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
    // SAFETY: The stored position belongs to this live checkbox, and its parent is our window.
    unsafe {
        SLIDING.with_borrow_mut(|sliding| {
            sliding.retain(|(other, ..)| *other != hwnd);
            if animate {
                let at = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
                sliding.push((hwnd, at, Instant::now()));
            }
        });
        if animate {
            super::pace::start(GetParent(hwnd).unwrap_or_default(), super::FRAME);
        } else {
            let goal = if is_checked(hwnd) { 100 } else { 0 };
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, goal);
        }
    }
}

/// How long a switch slides.
const SLIDE: Duration = Duration::from_millis(170);

/// Moves every switch that is on its way. Returns whether one of them has farther to go.
pub fn slide() -> bool {
    SLIDING.with_borrow_mut(|sliding| {
        sliding.retain(|&(hwnd, from, start)| {
            let t = (start.elapsed().as_secs_f32() / SLIDE.as_secs_f32()).min(1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            let goal = if is_checked(hwnd) { 100.0 } else { 0.0 };
            let at = from as f32 + (goal - from as f32) * eased;
            // SAFETY: The control is live until its window closes, which ends this loop too.
            unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, at.round() as isize);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            t < 1.0
        });
        !sliding.is_empty()
    })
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
        canvas.plate(bounds, px(7) as f32, themed(RAISED));
    }
    let (w, h) = (px(38), px(22));
    // SAFETY: Only reads the ID of a live control.
    let id = unsafe { GetDlgCtrlID(hwnd) };
    let movable = is_tab(id);
    let (x, y) = (switch_left(rect.right, movable), (rect.bottom - h) / 2);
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
        let fade = |c| {
            if enabled {
                c
            } else {
                mix(themed(CARD).0, c, 40)
            }
        };
        let track = mix(themed(OFF).0, ON, at);
        (Some(COLORREF(fade(track))), COLORREF(fade(TEXT)))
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
    if movable {
        let canvas = Canvas::new(dc);
        let dot = px(3) as f32;
        let ink = color(if hot { TEXT } else { MUTED }, COLOR_WINDOWTEXT);
        for step in 0..6 {
            let x = px(9 + 6 * (step % 2)) as f32;
            let y = rect.bottom as f32 / 2.0 + px(6 * (step / 2 - 1)) as f32 - dot / 2.0;
            canvas.plate([x, y, dot, dot], dot / 2.0, ink);
        }
        if form::tab_page(id).is_some() {
            let edge = px(13) as f32;
            let at = [
                (rect.right - px(21)) as f32,
                (rect.bottom as f32 - edge) / 2.0,
            ];
            canvas.icon(Icon::Right, at, edge, ink);
        }
    }
    let row = |top, bottom| RECT {
        left: px(if movable { 30 } else { 8 }),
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

/// Turns an edit control into a field that takes a combination of keys.
pub fn adopt_keys(hwnd: HWND) -> Result<()> {
    // SAFETY: The control is live on this thread and removes the subclass when destroyed.
    unsafe { SetWindowSubclass(hwnd, Some(keys), PAINT, 0) }.ok()
}

unsafe extern "system" fn keys(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Windows calls this on the owning thread with a live control and plain numbers.
    unsafe {
        match msg {
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(hwnd, Some(keys), PAINT);
            }
            // Alt+F4 still closes the window.
            WM_SYSKEYDOWN if w.0 == VK_F4.0 as usize => {}
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let parent = GetParent(hwnd).ok();
                let _ = PostMessageW(parent, super::PRESSED, w, LPARAM(0));
                return LRESULT(0);
            }
            WM_CHAR | WM_SYSCHAR | WM_CONTEXTMENU => return LRESULT(0),
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

/// Paint a native slider, and move its thumb straight to the pointer.
pub fn adopt_slider(hwnd: HWND) -> Result<()> {
    // SAFETY: The control is live on this thread and removes the subclass when destroyed.
    unsafe { SetWindowSubclass(hwnd, Some(slider), PAINT, 0) }.ok()
}

unsafe extern "system" fn slider(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Windows calls this on the owning thread with a live control and valid data.
    unsafe {
        match msg {
            WM_NCDESTROY => {
                let _ = RemoveWindowSubclass(hwnd, Some(slider), PAINT);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                buffered(dc, &rect, |dc| paint_slider(dc, hwnd, rect));
                let _ = EndPaint(hwnd, &paint);
                return LRESULT(0);
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE => {
                if msg == WM_LBUTTONDOWN {
                    let _ = SetFocus(Some(hwnd));
                    SetCapture(hwnd);
                } else if GetCapture() != hwnd {
                    return LRESULT(0);
                }
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let edge = rect.bottom / 2;
                let span = (rect.right - 2 * edge).max(1);
                let (low, high) = slider_ends(hwnd);
                let at = low + ((mouse(l).0 - edge) * (high - low) + span / 2) / span;
                let at = LPARAM(at.clamp(low, high) as isize);
                SendMessageW(hwnd, TBM_SETPOS, Some(WPARAM(1)), Some(at));
                let parent = GetParent(hwnd).unwrap_or_default();
                SendMessageW(parent, WM_HSCROLL, None, Some(LPARAM(hwnd.0 as isize)));
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let parent = GetParent(hwnd).unwrap_or_default();
                let end = WPARAM(TB_ENDTRACK as usize);
                SendMessageW(parent, WM_HSCROLL, Some(end), Some(LPARAM(hwnd.0 as isize)));
                return LRESULT(0);
            }
            // The native control repaints only its own small thumb when it moves.
            TBM_SETPOS | WM_KEYDOWN | WM_MOUSEWHEEL => {
                let result = DefSubclassProc(hwnd, msg, w, l);
                let _ = InvalidateRect(Some(hwnd), None, false);
                return result;
            }
            WM_ENABLE | WM_SETFOCUS | WM_KILLFOCUS | WM_UPDATEUISTATE => {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

fn slider_ends(hwnd: HWND) -> (i32, i32) {
    // SAFETY: Native queries without pointers.
    unsafe {
        let ask = |message| SendMessageW(hwnd, message, None, None).0 as i32;
        (ask(form::TBM_GETRANGEMIN), ask(form::TBM_GETRANGEMAX))
    }
}

fn paint_slider(dc: HDC, hwnd: HWND, rect: RECT) {
    // SAFETY: The buffer DC and the control are live for these synchronous calls.
    let (enabled, at) = unsafe {
        FillRect(dc, &rect, brush(dc, color(CARD, COLOR_WINDOW)));
        (
            IsWindowEnabled(hwnd).as_bool(),
            SendMessageW(hwnd, form::TBM_GETPOS, None, None).0 as i32,
        )
    };
    let (low, high) = slider_ends(hwnd);
    let part = |value: i32| (value - low) as f32 / (high - low).max(1) as f32;
    let canvas = Canvas::new(dc);
    let (width, middle) = (rect.right as f32, rect.bottom as f32 / 2.0);
    // The thumb's center stays half a control away from both ends, as the mouse expects.
    let place = |value| middle + (width - 2.0 * middle) * part(value);
    let x = place(at);
    let thick = px(4) as f32;
    let track = |from: f32, to: f32| [from, middle - thick / 2.0, to - from, thick];
    let fade = |c| if enabled { c } else { mix(CARD, c, 40) };
    let ends = (middle - thick, width - middle + thick);
    canvas.plate(
        track(ends.0, ends.1),
        thick / 2.0,
        color(fade(OFF), COLOR_GRAYTEXT),
    );
    canvas.plate(
        track(ends.0, x),
        thick / 2.0,
        color(fade(TINT.get()), COLOR_HIGHLIGHT),
    );
    // SAFETY: Only reads the ID of a live control.
    if unsafe { GetDlgCtrlID(hwnd) } == form::SCALE {
        // A notch in the track marks the default size.
        let mark = [
            place(125) - thick / 4.0,
            middle - thick * 1.4,
            thick / 2.0,
            thick * 2.8,
        ];
        canvas.plate(mark, thick / 4.0, color(MUTED, COLOR_WINDOWTEXT));
    }
    let radius = px(8) as f32;
    let thumb = [x - radius, middle - radius, 2.0 * radius, 2.0 * radius];
    canvas.plate(thumb, radius, color(fade(TEXT), COLOR_WINDOWTEXT));
    if focused(hwnd) {
        let bounds = [0.0, 0.0, width, rect.bottom as f32];
        let line = color(ACCENT, COLOR_HIGHLIGHT);
        canvas.outline(bounds, px(7) as f32, line, px(2) as f32);
    }
}

/// What an option on the Appearance page shows of itself.
#[derive(Clone, Copy)]
enum Look {
    /// A place in `CLOCKS`.
    Clock(usize),
    /// A place in `ACCENTS`.
    Accent(usize),
    /// A place in `THEMES`.
    Theme(usize),
}

fn look(id: i32) -> Option<Look> {
    match id {
        form::FACE..=form::LAST_FACE => Some(Look::Clock((id - form::FACE) as usize)),
        form::THEME..=form::LAST_THEME => Some(Look::Theme((id - form::THEME) as usize)),
        form::TINT..=form::LAST_TINT => Some(Look::Accent((id - form::TINT) as usize)),
        _ => None,
    }
}

fn paint_look(dc: HDC, hwnd: HWND, rect: RECT, look: Look) {
    let checked = is_checked(hwnd);
    // SAFETY: The buffer DC and the control are live for these synchronous calls.
    let enabled = unsafe {
        FillRect(dc, &rect, brush(dc, color(CARD, COLOR_WINDOW)));
        IsWindowEnabled(hwnd).as_bool()
    };
    let hot = enabled && HOT.get() == hwnd.0 as isize;
    let canvas = Canvas::new(dc);
    let bounds = [0.0, 0.0, rect.right as f32, rect.bottom as f32];
    let accent = |index: usize| COLORREF(bgr(ACCENTS[index].1));
    let index = match look {
        Look::Accent(index) => {
            let middle = bounds[2] / 2.0;
            let dot = |radius: f32| [middle - radius, middle - radius, 2.0 * radius, 2.0 * radius];
            let radius = px(if hot { 10 } else { 9 }) as f32;
            canvas.plate(dot(radius), radius, accent(index));
            if checked || focused(hwnd) {
                let ring = color(TEXT, COLOR_WINDOWTEXT);
                let edge = px(13) as f32;
                canvas.outline(dot(edge), edge, ring, px(2) as f32);
            }
            return;
        }
        Look::Theme(index) => {
            let theme = Theme::from_name(THEMES[index]);
            paint_theme(&canvas, bounds, theme, checked, hot || focused(hwnd));
            drop(canvas);
            let (text, _) = caption(hwnd);
            let name = RECT {
                top: rect.bottom - px(17),
                ..rect
            };
            let ink = color(if checked { TEXT } else { MUTED }, COLOR_WINDOWTEXT);
            label(dc, SMALL.get(), &text, name, ink, DT_CENTER);
            return;
        }
        Look::Clock(index) => index,
    };
    let radius = px(9) as f32;
    let fill = if hot { RAISED } else { FIELD };
    canvas.plate(bounds, radius, color(fill, COLOR_WINDOW));
    if checked || focused(hwnd) || SYSTEM.get() {
        let (line, width) = if checked { (ACCENT, 2) } else { (OUTLINE, 1) };
        let line = color(
            line,
            if checked {
                COLOR_HIGHLIGHT
            } else {
                COLOR_WINDOWTEXT
            },
        );
        canvas.outline(bounds, radius, line, px(width) as f32);
    }
    let ink = if enabled { TEXT } else { 0x857d7d };
    let ink = color(ink, COLOR_WINDOWTEXT);
    let sample = [bounds[2] / 2.0, px(15) as f32];
    if index > 1 {
        paint_digits(&canvas, index, sample, ink, color(fill, COLOR_WINDOW));
    }
    drop(canvas);
    let (text, _) = caption(hwnd);
    let name = RECT {
        top: rect.bottom - px(18),
        bottom: rect.bottom - px(2),
        ..rect
    };
    let muted = color(if checked { TEXT } else { MUTED }, COLOR_WINDOWTEXT);
    label(dc, SMALL.get(), &text, name, muted, DT_CENTER);
    if index < 2 {
        let face = if index == 0 {
            w!("JetBrains Mono ExtraBold")
        } else {
            w!("Geist SemiBold")
        };
        // SAFETY: The font is deselected by `label` before it is deleted.
        unsafe {
            let font = CreateFontW(
                -px(18),
                0,
                0,
                0,
                FW_BOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                face,
            );
            let time = RECT {
                top: px(2),
                bottom: px(28),
                ..rect
            };
            label(dc, font, SAMPLE, time, ink, DT_CENTER);
            let _ = DeleteObject(font.into());
        }
    }
}

/// A small screen with a notch in the colors of a theme.
fn paint_theme(
    canvas: &Canvas,
    [_, _, width, _]: [f32; 4],
    theme: Theme,
    checked: bool,
    hot: bool,
) {
    let unit = |dip: i32| px(dip) as f32;
    let screen = [unit(3), unit(1), width - unit(6), unit(32)];
    let desktop = if theme.is_light() { 0x9db8e8 } else { 0x6a5acd };
    canvas.plate(screen, unit(8), color(bgr(desktop), COLOR_WINDOW));
    let notch = [unit(10), unit(1), width - unit(20), unit(14)];
    let (black, white) = theme.ends();
    // Glass lets half of the desktop through.
    let fill = if theme == Theme::Glass {
        mix(desktop, 0, 45)
    } else {
        black
    };
    let plain = |rgb: u32| COLORREF(bgr(rgb));
    let round = if theme.edge() == Edge::Soft { 5 } else { 1 };
    if theme.edge() == Edge::Block {
        let shadow = [notch[0] + unit(2), notch[1] + unit(2), notch[2], notch[3]];
        canvas.plate(shadow, 0.0, plain(white));
    }
    canvas.plate(notch, unit(round), plain(fill));
    if theme.edge() != Edge::Soft {
        canvas.outline(notch, 1.0, plain(white), unit(1));
    }
    if theme == Theme::Glass {
        canvas.outline(notch, unit(5), plain(mix(desktop, 0xffffff, 60)), 1.0);
    }
    let text = [notch[0] + unit(6), unit(6), notch[2] - unit(12), unit(3)];
    canvas.plate(text, unit(1), plain(white));
    if checked || hot || SYSTEM.get() {
        let line = if checked { ACCENT } else { OUTLINE };
        let system = if checked {
            COLOR_HIGHLIGHT
        } else {
            COLOR_WINDOWTEXT
        };
        let frame = [unit(1), 0.0, width - unit(2), unit(35)];
        canvas.outline(
            frame,
            unit(10),
            color(line, system),
            unit(if checked { 2 } else { 1 }),
        );
    }
}

/// The time in the previews. It has a narrow, a round and an angular digit.
const SAMPLE: &str = "9:41";

/// Draws the sample like the notch does, around a point.
fn paint_digits(canvas: &Canvas, style: usize, [x, y]: [f32; 2], ink: COLORREF, behind: COLORREF) {
    match CLOCKS[style] {
        "binary" => return paint_columns(canvas, [x, y], ink, behind),
        pen @ ("flip" | "nixie" | "bubble" | "analog") => {
            return paint_written(canvas, pen, [x, y], ink, behind);
        }
        _ => {}
    }
    let pitch = px(9) as f32 / 4.0;
    let segments = CLOCKS[style] == "segments";
    let (wide, narrow, gap, tall) = if segments {
        let tall = pitch * 7.0;
        (tall * 0.56, tall * 0.17, tall * 0.22, tall)
    } else {
        (pitch * 5.0, pitch, pitch, pitch * 7.0)
    };
    let width = |c| if c == ':' { narrow } else { wide };
    let whole = SAMPLE.chars().map(|c| width(c) + gap).sum::<f32>() - gap;
    let (mut left, top) = (x - whole / 2.0, y - tall / 2.0);
    for c in SAMPLE.chars() {
        let digit = c.to_digit(10).map(|digit| digit as usize);
        if segments {
            let thick = tall * 0.17;
            let bar = |[x, y, right, bottom]: [f32; 4]| {
                canvas.plate([x, y, right - x, bottom - y], thick * 0.4, ink);
            };
            let (right, bottom, middle) = (left + wide, top + tall, top + tall / 2.0);
            let cut = thick * 0.55;
            let across = |top: f32| [left + cut, top, right - cut, top + thick];
            let down = |x: f32, from: f32, to: f32| [x, from + cut, x + thick, to - cut];
            let bars = [
                across(top),
                down(right - thick, top, middle),
                down(right - thick, middle, bottom),
                across(bottom - thick),
                down(left, middle, bottom),
                down(left, top, middle),
                across(middle - thick / 2.0),
            ];
            match digit {
                Some(digit) => bars
                    .into_iter()
                    .enumerate()
                    .filter(|(index, _)| BARS[digit] >> index & 1 == 1)
                    .for_each(|(_, bounds)| bar(bounds)),
                None => [0.32, 0.68].into_iter().for_each(|at| {
                    let y = top + tall * at - thick / 2.0;
                    bar([left, y, left + thick, y + thick]);
                }),
            }
        } else {
            let dot = |column: usize, row: usize| {
                let at = [left + pitch * column as f32, top + pitch * row as f32];
                if CLOCKS[style] == "pixels" {
                    canvas.plate([at[0], at[1], pitch, pitch], 0.0, ink);
                } else {
                    let size = pitch * 0.94;
                    canvas.plate([at[0], at[1], size, size], size / 2.0, ink);
                }
            };
            match digit {
                Some(digit) => {
                    for (row, bits) in DOTS[digit].iter().enumerate() {
                        let lit = |column: &usize| bits >> (4 - column) & 1 == 1;
                        (0..5).filter(lit).for_each(|column| dot(column, row));
                    }
                }
                None => [2, 4].into_iter().for_each(|row| dot(0, row)),
            }
        }
        left += width(c) + gap;
    }
}

/// The looks that are written with a round pen.
fn paint_written(canvas: &Canvas, style: &str, [x, y]: [f32; 2], ink: COLORREF, behind: COLORREF) {
    let unit = |size: f32| size * px(4) as f32 / 4.0;
    let ink = if style == "nixie" && !SYSTEM.get() {
        COLORREF(bgr(THEME.get().shade(0xff8b3d)))
    } else {
        ink
    };
    // The height of the line, the pen, and the room for a digit and the colon.
    let [tall, pen, wide, narrow] = match style {
        "flip" => [10.0, 1.9, 12.4, 4.4],
        "nixie" => [14.5, 1.5, 13.0, 5.0],
        "bubble" => [12.0, 3.4, 11.6, 5.0],
        _ => [11.0, 2.0, 9.6, 3.6],
    }
    .map(unit);
    let round = if style == "analog" { unit(20.0) } else { 0.0 };
    let mut left = x - (3.0 * wide + narrow + round) / 2.0;
    let dot = |x: f32, y: f32, radius: f32| {
        canvas.plate(
            [x - radius, y - radius, 2.0 * radius, 2.0 * radius],
            radius,
            ink,
        );
    };
    if style == "analog" {
        let radius = unit(8.0);
        let bounds = [left, y - radius, 2.0 * radius, 2.0 * radius];
        canvas.outline(bounds, radius, color(MUTED, COLOR_WINDOWTEXT), unit(1.4));
        let accent = color(ACCENT, COLOR_HIGHLIGHT);
        let inks = [ink, accent];
        for ([dx, dy], ink) in hands(SAMPLE).into_iter().flatten().zip(inks) {
            let steps = [Step::Move(0.0, 0.0), Step::Line(dx, dy)];
            canvas.line(&steps, [left + radius, y], radius, ink, unit(1.5));
        }
        left += round;
    }
    for c in SAMPLE.chars() {
        let Some(digit) = c.to_digit(10) else {
            for part in [-0.24, 0.24] {
                dot(left + narrow / 2.0, y + tall * part, pen * 0.62);
            }
            left += narrow;
            continue;
        };
        let step = tall / 10.0;
        let at = [left + wide / 2.0 - 3.0 * step, y - tall / 2.0];
        let line = LINES[digit as usize];
        if style == "flip" {
            let card = [
                left + unit(0.6),
                y - unit(9.0),
                wide - unit(1.2),
                unit(18.0),
            ];
            canvas.plate(card, unit(2.6), color(BUTTON, COLOR_BTNFACE));
        }
        if style == "nixie" && !SYSTEM.get() {
            for (size, part) in [(4.6, 14), (2.7, 32)] {
                let glow = COLORREF(mix(behind.0, ink.0, part));
                canvas.line(line, at, step, glow, pen * size);
            }
        }
        canvas.line(line, at, step, ink, pen);
        if style == "flip" {
            let seam = [left + unit(0.6), y - unit(0.4), wide - unit(1.2), unit(0.8)];
            canvas.plate(seam, 0.0, behind);
        }
        left += wide;
    }
}

/// One column of lights for each digit: 8, 4, 2 and 1 from above.
fn paint_columns(canvas: &Canvas, [x, y]: [f32; 2], ink: COLORREF, behind: COLORREF) {
    let pitch = px(5) as f32;
    let digits = SAMPLE.chars().filter_map(|c| c.to_digit(10));
    for (column, digit) in digits.enumerate() {
        for row in 0..4 {
            let lit = digit >> (3 - row) & 1 == 1;
            let radius = pitch * if lit { 0.42 } else { 0.26 };
            let ink = if lit { ink.0 } else { mix(behind.0, ink.0, 40) };
            let at = [
                x + pitch * 1.3 * (column as f32 - 1.0),
                y + pitch * (row as f32 - 1.5),
            ];
            let bounds = [at[0] - radius, at[1] - radius, 2.0 * radius, 2.0 * radius];
            canvas.plate(bounds, radius, COLORREF(ink));
        }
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
