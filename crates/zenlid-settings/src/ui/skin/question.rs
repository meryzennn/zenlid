//! A question above the Settings window, in its colors.
//!
//! With high contrast or a screen reader, the box of Windows takes its place, since that one
//! tells such programs what it contains.

use super::*;
use windows::{
    Win32::{
        Storage::Xps::{PW_CLIENTONLY, PrintWindow},
        UI::Input::KeyboardAndMouse::{
            EnableWindow, VIRTUAL_KEY, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB,
        },
    },
    core::HSTRING,
};
use zenlid_core::agents::Host;

const CLASS: PCWSTR = w!("Zenlid.Question");
const WIDTH: i32 = 432;
const PAD: i32 = 26;
const IN: Duration = Duration::from_millis(200);
const OUT: Duration = Duration::from_millis(110);

pub struct Question<'a> {
    pub title: &'a str,
    /// A paragraph below the title. It may be empty.
    pub text: &'a str,
    /// Shown with their marks.
    pub agents: Vec<Host>,
    /// What happens after a yes.
    pub points: &'a [&'a str],
    pub yes: &'a str,
    pub no: &'a str,
    /// Removes or loses something, so the safe answer comes first for the keyboard.
    pub danger: bool,
}

/// The Settings window behind the question, darkened.
struct Backdrop {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}

impl Backdrop {
    fn take(owner: HWND, [w, h]: [i32; 2]) -> Self {
        // SAFETY: The objects match each other and are released on drop. A failed drawing only
        // leaves the backdrop black.
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bitmap = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bitmap.into());
            let _ = PrintWindow(owner, dc, PW_CLIENTONLY);
            let night = CreateCompatibleDC(Some(screen));
            let pixel = CreateCompatibleBitmap(screen, 1, 1);
            let before = SelectObject(night, pixel.into());
            SetPixel(night, 0, 0, COLORREF(0));
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 150,
                ..Default::default()
            };
            let _ = AlphaBlend(dc, 0, 0, w, h, night, 0, 0, 1, 1, blend);
            SelectObject(night, before);
            let _ = DeleteObject(pixel.into());
            let _ = DeleteDC(night);
            ReleaseDC(None, screen);
            Self { dc, bitmap, old }
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        // SAFETY: This value owns both objects, and the bitmap is deselected first.
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Everything that the window procedure needs while the question is open.
struct Asked<'a> {
    question: &'a Question<'a>,
    /// For the title, the text and the names of the agents.
    fonts: [HFONT; 3],
    backdrop: Backdrop,
    size: [i32; 2],
    card: RECT,
    /// Yes and no.
    buttons: [RECT; 2],
    hot: Cell<Option<usize>>,
    focus: Cell<usize>,
    /// The frame around the focus appears with the first key, as elsewhere in Settings.
    keys: Cell<bool>,
    /// How far the card still has to rise, in pixels.
    lift: Cell<i32>,
    answer: Cell<Option<bool>>,
}

/// Size of a text in pixels. A width of zero keeps it on one line.
fn measure(dc: HDC, font: HFONT, text: &str, width: i32) -> [i32; 2] {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    if text.is_empty() {
        return [0, 0];
    }
    let mut bounds = RECT {
        right: width,
        ..Default::default()
    };
    let wrap = if width > 0 {
        DT_WORDBREAK
    } else {
        DT_SINGLELINE
    };
    // SAFETY: The font and the buffers outlive the call, which only measures.
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        DrawTextW(dc, &mut text, &mut bounds, DT_CALCRECT | DT_NOPREFIX | wrap);
        SelectObject(dc, old);
    }
    [bounds.right, bounds.bottom]
}

/// Left and top of each agent inside the card, and the height of all rows.
fn chips(dc: HDC, font: HFONT, agents: &[Host]) -> (Vec<RECT>, i32) {
    let (gap, height) = (px(6), px(30));
    let (mut x, mut y) = (0, 0);
    let mut places = Vec::with_capacity(agents.len());
    for host in agents {
        let width = measure(dc, font, host.name(), 0)[0] + px(42);
        if x > 0 && x + width > px(WIDTH - 2 * PAD) {
            (x, y) = (0, y + height + gap);
        }
        places.push(RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        });
        x += width + gap;
    }
    let all = places.last().map_or(0, |last| last.bottom);
    (places, all)
}

impl<'a> Asked<'a> {
    fn new(owner: HWND, question: &'a Question<'a>, fonts: [HFONT; 3]) -> Self {
        let size = [px(form::SIZE.0), px(form::SIZE.1)];
        let backdrop = Backdrop::take(owner, size);
        let [_, body, small] = fonts;
        let inner = px(WIDTH - 2 * PAD);
        let text = measure(backdrop.dc, body, question.text, inner)[1];
        let rows = chips(backdrop.dc, small, &question.agents).1;
        let height = px(PAD + 44 + 16 + 38)
            + [text, rows]
                .map(|h| if h > 0 { h + px(12) } else { 0 })
                .iter()
                .sum::<i32>()
            + px(26) * question.points.len() as i32
            + px(20 + 38 + PAD);
        let left = (size[0] - px(WIDTH)) / 2;
        let top = (size[1] - height) / 2;
        let card = RECT {
            left,
            top,
            right: left + px(WIDTH),
            bottom: top + height,
        };
        let mut right = card.right - px(PAD);
        let buttons = [question.yes, question.no].map(|caption| {
            let width = (measure(backdrop.dc, body, caption, 0)[0] + px(36)).max(px(92));
            let bounds = RECT {
                left: right - width,
                top: card.bottom - px(PAD + 38),
                right,
                bottom: card.bottom - px(PAD),
            };
            right -= width + px(8);
            bounds
        });
        Self {
            question,
            fonts,
            backdrop,
            size,
            card,
            buttons,
            hot: Cell::new(None),
            focus: Cell::new(usize::from(question.danger)),
            keys: Cell::new(false),
            lift: Cell::new(0),
            answer: Cell::new(None),
        }
    }

    fn button_at(&self, l: LPARAM) -> Option<usize> {
        let (x, y) = mouse(l);
        self.buttons
            .iter()
            .position(|b| (b.left..b.right).contains(&x) && (b.top..b.bottom).contains(&y))
    }

    fn key(&self, key: VIRTUAL_KEY) {
        match key {
            VK_ESCAPE => self.answer.set(Some(false)),
            VK_RETURN | VK_SPACE => self.answer.set(Some(self.focus.get() == 0)),
            VK_TAB | VK_LEFT | VK_RIGHT => {
                // The first key only shows where the focus is.
                if self.keys.replace(true) {
                    self.focus.set(1 - self.focus.get());
                }
            }
            _ => {}
        }
    }

    fn paint(&self, target: HDC) {
        let [width, height] = self.size;
        let all = RECT {
            right: width,
            bottom: height,
            ..Default::default()
        };
        buffered(target, &all, |dc| {
            // SAFETY: Both contexts are live and the backdrop has this size.
            unsafe {
                let _ = BitBlt(
                    dc,
                    0,
                    0,
                    width,
                    height,
                    Some(self.backdrop.dc),
                    0,
                    0,
                    SRCCOPY,
                );
            }
            self.paint_card(dc);
        });
    }

    fn paint_card(&self, dc: HDC) {
        let q = self.question;
        let [title, body, small] = self.fonts;
        let lift = self.lift.get();
        let boxed =
            |r: RECT| [r.left, r.top + lift, r.right - r.left, r.bottom - r.top].map(|v| v as f32);
        let shifted = |r: RECT| RECT {
            top: r.top + lift,
            bottom: r.bottom + lift,
            ..r
        };
        let canvas = Canvas::new(dc);
        let radius = px(16) as f32;
        canvas.plate(boxed(self.card), radius, themed(CARD));
        canvas.outline(boxed(self.card), radius, themed(OFF), 1.0);
        let left = self.card.left + px(PAD);
        let right = self.card.right - px(PAD);
        let mut y = self.card.top + lift + px(PAD);
        let mark = px(44) as f32;
        canvas.logo([left as f32, y as f32, mark, mark]);
        y += px(44 + 16);
        let line = |y: i32, left: i32, height: i32| RECT {
            left,
            top: y,
            right,
            bottom: y + height,
        };
        label(
            dc,
            title,
            q.title,
            line(y, left, px(24)),
            themed(TEXT),
            DT_LEFT,
        );
        y += px(38);
        if !q.text.is_empty() {
            let height = measure(dc, body, q.text, right - left)[1];
            paragraph(dc, body, q.text, line(y, left, height), themed(MUTED));
            y += height + px(12);
        }
        let (places, rows) = chips(dc, small, &q.agents);
        for (host, place) in q.agents.iter().zip(places) {
            let place = RECT {
                left: left + place.left,
                top: y + place.top,
                right: left + place.right,
                bottom: y + place.bottom,
            };
            let bounds = [
                place.left,
                place.top,
                place.right - place.left,
                place.bottom - place.top,
            ];
            canvas.plate(bounds.map(|v| v as f32), px(9) as f32, themed(BUTTON));
            let size = px(16);
            let at = [place.left + px(10), place.top + (bounds[3] - size) / 2];
            let icon = AGENT_ICONS[*host as usize];
            canvas.brand_icon(icon, at.map(|v| v as f32), size as f32, themed(TEXT));
            let name = RECT {
                left: place.left + px(32),
                ..place
            };
            label(dc, small, host.name(), name, themed(TEXT), DT_LEFT);
        }
        if rows > 0 {
            y += rows + px(12);
        }
        for point in q.points {
            let dot = px(5) as f32;
            let middle = (y + px(13)) as f32;
            let at = [left as f32 + px(3) as f32, middle - dot / 2.0, dot, dot];
            canvas.plate(at, dot / 2.0, themed(ACCENT));
            label(
                dc,
                body,
                point,
                line(y, left + px(20), px(26)),
                themed(TEXT),
                DT_LEFT,
            );
            y += px(26);
        }
        for (index, bounds) in self.buttons.into_iter().enumerate() {
            let hot = self.hot.get() == Some(index);
            let (fill, ink) = match (index, q.danger) {
                (0, true) => (COLORREF(CLOSE), COLORREF(0x0b0b4d)),
                (0, false) => (themed(ACCENT), COLORREF(0x05101a)),
                _ => (themed(if hot { 0x575151 } else { BUTTON }), themed(TEXT)),
            };
            let fill = if index == 0 && hot {
                COLORREF(mix(fill.0, 0xffffff, 18))
            } else {
                fill
            };
            let radius = px(9) as f32;
            canvas.plate(boxed(bounds), radius, fill);
            if self.keys.get() && self.focus.get() == index {
                let [x, y, w, h] = boxed(bounds);
                let gap = px(3) as f32;
                let around = [x - gap, y - gap, w + 2.0 * gap, h + 2.0 * gap];
                canvas.outline(around, radius + gap, themed(TEXT), px(2) as f32);
            }
            let caption = [q.yes, q.no][index];
            label(dc, body, caption, shifted(bounds), ink, DT_CENTER);
        }
    }

    /// Fades in while the card rises, or out while it sinks.
    fn play(&self, hwnd: HWND, opens: bool) {
        let length = if opens { IN } else { OUT };
        let start = Instant::now();
        loop {
            let t = (start.elapsed().as_secs_f32() / length.as_secs_f32()).min(1.0);
            let shown = if opens {
                1.0 - (1.0 - t).powi(3)
            } else {
                1.0 - t * t
            };
            self.lift
                .set((px(14) as f32 * (1.0 - shown)).round() as i32);
            // SAFETY: The layered window is live and belongs to this thread.
            unsafe {
                let alpha = (255.0 * shown) as u8;
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
                let _ = RedrawWindow(Some(hwnd), None, None, RDW_INVALIDATE | RDW_UPDATENOW);
                if t >= 1.0 {
                    return;
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                }
            }
        }
    }
}

fn paragraph(dc: HDC, font: HFONT, text: &str, mut bounds: RECT, ink: COLORREF) {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: The font outlives this synchronous call and the previous one is restored.
    unsafe {
        let old = SelectObject(dc, HGDIOBJ(font.0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, ink);
        DrawTextW(dc, &mut text, &mut bounds, DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

unsafe extern "system" fn question_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: `open` keeps the state alive until it has destroyed this window, on this thread.
    let state = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Asked<'_>).as_ref() };
    let Some(state) = state else {
        // SAFETY: Forwards what Windows passed in.
        return unsafe { DefWindowProcW(hwnd, msg, w, l) };
    };
    let look = || (state.hot.get(), state.focus.get(), state.keys.get());
    let before = look();
    match msg {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: Begin and end enclose the painting of our own window.
            unsafe {
                state.paint(BeginPaint(hwnd, &mut paint));
                let _ = EndPaint(hwnd, &paint);
            }
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEMOVE => state.hot.set(state.button_at(l)),
        WM_LBUTTONUP => {
            if let Some(button) = state.button_at(l) {
                state.answer.set(Some(button == 0));
            }
        }
        WM_KEYDOWN => state.key(VIRTUAL_KEY(w.0 as u16)),
        WM_CLOSE => state.answer.set(Some(false)),
        // SAFETY: Forwards what Windows passed in.
        _ => return unsafe { DefWindowProcW(hwnd, msg, w, l) },
    }
    if look() != before {
        // SAFETY: Repaints our own live window.
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
    LRESULT(0)
}

fn screen_reader() -> bool {
    let mut on = BOOL(0);
    // SAFETY: SPI_GETSCREENREADER writes a BOOL into this stack buffer.
    unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some(std::ptr::from_mut(&mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
            && on.as_bool()
    }
}

/// The controls lend their fonts for the title, the text and small labels.
pub fn ask(owner: HWND, controls: [HWND; 3], question: &Question<'_>) -> bool {
    if SYSTEM.get() || screen_reader() {
        return plain(owner, question);
    }
    let fonts = controls.map(|control| caption(control).1);
    open(owner, &Asked::new(owner, question, fonts)).unwrap_or_else(|_| plain(owner, question))
}

fn open(owner: HWND, state: &Asked<'_>) -> Result<bool> {
    // SAFETY: This thread owns both windows. The state outlives the question window, which is
    // destroyed before this returns, and the owner works again before that, so that Windows
    // gives it the focus back.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(question_proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        RegisterClassW(&class);
        let mut home = RECT::default();
        GetWindowRect(owner, &mut home)?;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            CLASS,
            &HSTRING::from(state.question.title),
            WS_POPUP,
            home.left,
            home.top,
            state.size[0],
            state.size[1],
            Some(owner),
            None,
            Some(instance),
            None,
        )?;
        let corners = DWMWCP_ROUND.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            size_of::<i32>() as u32,
        );
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, std::ptr::from_ref(state) as isize);
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA);
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetFocus(Some(hwnd));
        let moves = animations_enabled();
        if moves {
            state.play(hwnd, true);
        } else {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        }
        let mut message = MSG::default();
        let answer = loop {
            if let Some(answer) = state.answer.get() {
                break answer;
            }
            // Only its own messages, so that a finished save waits for Settings to listen again.
            if GetMessageW(&mut message, Some(hwnd), 0, 0).0 <= 0 {
                PostQuitMessage(message.wParam.0 as i32);
                break false;
            }
            DispatchMessageW(&message);
        };
        if moves {
            state.play(hwnd, false);
        }
        let _ = EnableWindow(owner, true);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let _ = DestroyWindow(hwnd);
        Ok(answer)
    }
}

fn plain(owner: HWND, question: &Question<'_>) -> bool {
    let mut text = question.title.to_owned();
    for part in std::iter::once(&question.text).chain(question.points) {
        if !part.is_empty() {
            text.push_str("\n\n");
            text.push_str(part);
        }
    }
    let first = if question.danger {
        MB_DEFBUTTON2
    } else {
        MB_DEFBUTTON1
    };
    // SAFETY: The owner and both strings remain valid for the synchronous dialog.
    unsafe {
        let style = MB_YESNO | MB_ICONQUESTION | first;
        MessageBoxW(
            Some(owner),
            &HSTRING::from(text),
            w!("Zenlid Settings"),
            style,
        ) == IDYES
    }
}
