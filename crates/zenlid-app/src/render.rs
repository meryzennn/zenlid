use windows::Win32::{
    Foundation::{E_FAIL, HMODULE, HWND},
    Graphics::{
        Direct2D::{Common::*, *},
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
        Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice},
        DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget},
        DirectWrite::*,
        Dxgi::{Common::*, *},
    },
};
use windows::core::{Error, Interface, Result, w};
use zenlid_core::{
    CARD_TRANSITION_MS, DEMO_SESSIONS, DemoSession, DemoSessions, NotchMode, card_frame,
    notch_dimensions,
};

use crate::clock::Clock;

const WHITE: u32 = 0xffffff;
const MUTED: u32 = 0xa3a3a3;
const CARD: u32 = 0x171719;
const SURFACE: u32 = 0x2b2b2b;
const ACCENT: u32 = 0xff9f45;
const MUSIC: u32 = 0xff6b8a;
const CODEX: u32 = 0x89c7ff;
const ANTIGRAVITY: u32 = 0xc29dff;
const SESSION_TOP: f32 = 96.0;
const SESSION_STEP: f32 = 52.0;
const SESSION_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Agents,
    Music,
}

pub struct Renderer {
    target: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    _composition_target: IDCompositionTarget,
    _composition: IDCompositionDevice,
    brush: ID2D1SolidColorBrush,
    body: IDWriteTextFormat,
    heading: IDWriteTextFormat,
    capacity: D2D_SIZE_U,
    dpi: u32,
}

pub struct View<'a> {
    pub size: D2D_SIZE_U,
    pub dpi: u32,
    pub radius: i32,
    pub mode: NotchMode,
    pub page: Page,
    pub sessions: DemoSessions,
    pub demo_active: bool,
    pub rotation: Option<(DemoSession, u64)>,
    pub clock: &'a Clock,
    pub demo_pipe_online: bool,
}

impl Renderer {
    pub fn new(hwnd: HWND, size: D2D_SIZE_U, dpi: u32) -> Result<Self> {
        let capacity = render_capacity(size, dpi);
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: capacity.width,
            Height: capacity.height,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            ..Default::default()
        };
        // SAFETY: This thread owns the live HWND and all device objects. The
        // descriptor and device output slot are valid for their respective calls.
        unsafe {
            let mut d3d = None;
            let mut create_d3d = |driver| {
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    None,
                )
            };
            create_d3d(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create_d3d(D3D_DRIVER_TYPE_WARP))?;
            let d3d = d3d.ok_or_else(|| Error::new(E_FAIL, "No Direct3D device was returned"))?;
            let dxgi: IDXGIDevice = d3d.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let swap_chain = factory.CreateSwapChainForComposition(&d3d, &description, None)?;
            let target = D2D1CreateDevice(&dxgi, None)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            bind_back_buffer(&target, &swap_chain)?;
            let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let composition_target = composition.CreateTargetForHwnd(hwnd, true)?;
            let visual = composition.CreateVisual()?;
            visual.SetContent(&swap_chain)?;
            composition_target.SetRoot(&visual)?;
            composition.Commit()?;
            let brush = target.CreateSolidColorBrush(&color(WHITE), None)?;
            let text: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text_format = |size, weight| {
                text.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-US"),
                )
            };
            Ok(Self {
                target,
                swap_chain,
                _composition_target: composition_target,
                _composition: composition,
                brush,
                body: text_format(13.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                heading: text_format(20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                capacity,
                dpi,
            })
        }
    }

    pub fn draw(&mut self, view: View<'_>) -> Result<()> {
        let scale = 96.0 / view.dpi as f32;
        let width = view.size.width as f32 * scale;
        let height = view.size.height as f32 * scale;
        let radius = view.radius as f32 * scale;
        // SAFETY: The target uses this swap chain's back buffer on the owner
        // thread. Release its bitmap before resizing, outside any draw batch.
        unsafe {
            if self.dpi != view.dpi
                || self.capacity.width < view.size.width
                || self.capacity.height < view.size.height
            {
                let capacity = render_capacity(view.size, view.dpi);
                self.target.SetTarget(None::<&ID2D1Image>);
                self.swap_chain.ResizeBuffers(
                    2,
                    capacity.width,
                    capacity.height,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
                bind_back_buffer(&self.target, &self.swap_chain)?;
                self.capacity = capacity;
                self.dpi = view.dpi;
            }
            self.target.SetDpi(view.dpi as f32, view.dpi as f32);
            self.target.BeginDraw();
            self.target.Clear(None);
            self.target.PushAxisAlignedClip(
                &rect([0.0, 0.0, width, height]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        self.card([0.0, 0.0, width, height], radius, 0);
        // SAFETY: Drawing is active and the brush is owned by the same target.
        unsafe {
            self.target
                .FillRectangle(&rect([0.0, 0.0, width, radius]), &self.brush);
        }
        match view.mode {
            NotchMode::Compact => {
                if view.demo_active {
                    self.card([10.0, 5.0, 32.0, 27.0], 5.0, MUSIC);
                    self.text([42.0, 7.0, 169.0, 28.0], "Midnight Signal", WHITE, false);
                    self.text([176.0, 7.0, 244.0, 28.0], &view.clock.time, MUTED, false);
                    self.compact_cards(view.sessions.front(), view.rotation);
                } else {
                    self.text([16.0, 7.0, 236.0, 28.0], &view.clock.time, WHITE, false);
                    self.text(
                        [257.0, 7.0, 421.0, 28.0],
                        "No active sessions",
                        MUTED,
                        false,
                    );
                }
            }
            NotchMode::Notice => {
                let session = view.sessions.priority().unwrap_or(DemoSession::Claude);
                self.text(
                    [18.0, 8.0, 375.0, 36.0],
                    &format!("{} · Needs you", name(session)),
                    ACCENT,
                    true,
                );
                self.text([390.0, 12.0, 467.0, 36.0], &view.clock.time, MUTED, false);
                self.text(
                    [18.0, 40.0, 460.0, 63.0],
                    "Demo permission request · Review in host",
                    MUTED,
                    false,
                );
            }
            NotchMode::Expanded => self.panel(&view),
        }
        // SAFETY: Finish this thread's draw batch before presenting its buffer.
        unsafe {
            self.target.PopAxisAlignedClip();
            self.target.EndDraw(None, None)?;
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }

    fn compact_cards(&self, front: DemoSession, rotation: Option<(DemoSession, u64)>) {
        self.card_alpha([254.0, 9.0, 422.0, 30.0], 7.0, SURFACE, 0.52);
        self.card_alpha([250.0, 6.0, 426.0, 28.0], 7.0, SURFACE, 0.78);
        let frame = card_frame(rotation.map_or(CARD_TRANSITION_MS, |(_, ms)| ms));
        let session = rotation
            .filter(|_| !frame.incoming)
            .map_or(front, |(from, _)| from);
        let inset = 92.0 * (1.0 - frame.scale);
        let y = frame.shift;
        self.card_alpha(
            [
                246.0 + inset,
                4.0 + y,
                430.0 - inset,
                4.0 + y + 22.0 * frame.scale,
            ],
            7.0,
            CARD,
            frame.face_alpha,
        );
        let label = match session {
            DemoSession::Codex => "Codex · Working",
            DemoSession::Claude => "Claude · 5h 62%",
            DemoSession::Antigravity => "Antigravity · BG",
        };
        let index = ["1/3", "2/3", "3/3"][session.position() - 1];
        self.text_alpha(
            [256.0, 6.0 + y, 399.0, 26.0 + y],
            label,
            agent_color(session),
            false,
            frame.text_alpha,
        );
        self.text_alpha(
            [401.0, 6.0 + y, 427.0, 26.0 + y],
            index,
            MUTED,
            false,
            frame.text_alpha,
        );
    }

    fn panel(&self, view: &View<'_>) {
        let page = view.page;
        let clock = view.clock;
        let priority = view.sessions.priority();
        let heading = match page {
            Page::Agents => "Agents",
            Page::Music => "Music",
        };
        self.text([18.0, 14.0, 192.0, 44.0], heading, WHITE, true);
        self.card([193.0, 22.0, 205.0, 34.0], 6.0, ACCENT);
        self.card([196.0, 25.0, 202.0, 31.0], 3.0, 0);
        self.text([213.0, 20.0, 318.0, 42.0], &clock.date, MUTED, false);
        self.text([320.0, 20.0, 396.0, 42.0], &clock.time, WHITE, false);
        self.text(
            [406.0, 20.0, 526.0, 42.0],
            if view.demo_pipe_online {
                "Demo data"
            } else {
                "Demo pipe offline"
            },
            MUTED,
            false,
        );

        if let Some(session) = priority {
            self.card([18.0, 52.0, 522.0, 88.0], 9.0, CARD);
            let count = view.sessions.waiting_count();
            self.text(
                [30.0, 60.0, 510.0, 82.0],
                &format!("{} · Needs you · Review in host", name(session)),
                ACCENT,
                false,
            );
            if count > 1 {
                self.text(
                    [438.0, 60.0, 510.0, 82.0],
                    &format!("{count} waiting"),
                    MUTED,
                    false,
                );
            }
        }
        match page {
            Page::Agents if view.demo_active => {
                for session in DEMO_SESSIONS {
                    let y = row_top(session);
                    let waiting = view.sessions.is_waiting(session);
                    self.card(
                        [18.0, y, 522.0, y + SESSION_HEIGHT],
                        10.0,
                        if priority == Some(session) {
                            SURFACE
                        } else {
                            CARD
                        },
                    );
                    self.text(
                        [32.0, y + 12.0, 153.0, y + 34.0],
                        name(session),
                        agent_color(session),
                        false,
                    );
                    let status = if waiting {
                        "Needs you"
                    } else if session == DemoSession::Antigravity {
                        "Background"
                    } else {
                        "Working"
                    };
                    self.text(
                        [160.0, y + 12.0, 251.0, y + 34.0],
                        status,
                        if waiting { ACCENT } else { MUTED },
                        false,
                    );
                    if session == DemoSession::Claude {
                        self.text(
                            [254.0, y + 12.0, 416.0, y + 34.0],
                            "5h 62% · Weekly 38%",
                            MUTED,
                            false,
                        );
                    }
                    self.card([422.0, y + 7.0, 506.0, y + 37.0], 6.0, SURFACE);
                    self.text(
                        [437.0, y + 12.0, 500.0, y + 34.0],
                        if waiting { "Clear" } else { "Request" },
                        WHITE,
                        false,
                    );
                }
            }
            Page::Agents => {
                self.card([18.0, 100.0, 522.0, 244.0], 12.0, CARD);
                self.text(
                    [32.0, 113.0, 506.0, 143.0],
                    "No active sessions",
                    MUTED,
                    false,
                );
            }
            Page::Music if view.demo_active => {
                self.card([18.0, 100.0, 522.0, 244.0], 12.0, CARD);
                self.card([32.0, 117.0, 104.0, 189.0], 12.0, MUSIC);
                self.card([48.0, 133.0, 88.0, 173.0], 20.0, 0x762544);
                self.card([63.0, 148.0, 73.0, 158.0], 5.0, MUSIC);
                self.text([120.0, 119.0, 506.0, 149.0], "Midnight Signal", WHITE, true);
                self.text([120.0, 151.0, 506.0, 175.0], "Demo track", MUTED, false);
                self.card([120.0, 190.0, 508.0, 195.0], 2.0, SURFACE);
                self.card([120.0, 190.0, 265.0, 195.0], 2.0, MUSIC);
                self.text([120.0, 204.0, 506.0, 229.0], "1:24 / 3:42", MUTED, false);
            }
            Page::Music => {
                self.card([18.0, 100.0, 522.0, 244.0], 12.0, CARD);
                self.text([32.0, 113.0, 506.0, 143.0], "Nothing playing", MUTED, false);
            }
        }
        if page == Page::Agents {
            self.card([18.0, 257.0, 89.0, 289.0], 8.0, SURFACE);
        } else {
            self.card([91.0, 257.0, 155.0, 289.0], 8.0, SURFACE);
        }
        self.text([29.0, 264.0, 89.0, 286.0], "Agents", WHITE, false);
        self.text([102.0, 264.0, 155.0, 286.0], "Music", WHITE, false);
        self.text(
            [303.0, 264.0, 420.0, 286.0],
            if priority.is_some() {
                "Clear oldest notice"
            } else {
                "Test demo notice"
            },
            ACCENT,
            false,
        );
        self.text([441.0, 264.0, 522.0, 286.0], "Exit preview", MUTED, false);
    }

    fn card(&self, bounds: [f32; 4], radius: f32, fill: u32) {
        self.card_alpha(bounds, radius, fill, 1.0);
    }

    fn card_alpha(&self, bounds: [f32; 4], radius: f32, fill: u32, alpha: f32) {
        let rounded = D2D1_ROUNDED_RECT {
            rect: rect(bounds),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: All data and the target-owned brush remain valid during this draw call.
        unsafe {
            self.brush.SetColor(&with_alpha(fill, alpha));
            self.target.FillRoundedRectangle(&rounded, &self.brush);
        }
    }

    fn text(&self, bounds: [f32; 4], text: &str, fill: u32, heading: bool) {
        self.text_alpha(bounds, text, fill, heading, 1.0);
    }

    fn text_alpha(&self, bounds: [f32; 4], text: &str, fill: u32, heading: bool, alpha: f32) {
        if alpha == 0.0 {
            return;
        }
        let text: Vec<_> = text.encode_utf16().collect();
        let format = if heading { &self.heading } else { &self.body };
        // SAFETY: The UTF-16 slice, format and target-owned brush live through DrawText.
        unsafe {
            self.brush.SetColor(&with_alpha(fill, alpha));
            self.target.DrawText(
                &text,
                format,
                &rect(bounds),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
}

fn row_top(session: DemoSession) -> f32 {
    SESSION_TOP + (session.position() - 1) as f32 * SESSION_STEP
}

pub fn demo_action_at(x: f32, y: f32) -> Option<DemoSession> {
    if !(422.0..506.0).contains(&x) {
        return None;
    }
    DEMO_SESSIONS.into_iter().find(|session| {
        let top = row_top(*session);
        (top + 7.0..top + 37.0).contains(&y)
    })
}

fn name(session: DemoSession) -> &'static str {
    match session {
        DemoSession::Codex => "Codex",
        DemoSession::Claude => "Claude",
        DemoSession::Antigravity => "Antigravity",
    }
}

fn agent_color(session: DemoSession) -> u32 {
    match session {
        DemoSession::Codex => CODEX,
        DemoSession::Claude => ACCENT,
        DemoSession::Antigravity => ANTIGRAVITY,
    }
}

fn render_capacity(size: D2D_SIZE_U, dpi: u32) -> D2D_SIZE_U {
    let (width, height, margin) = notch_dimensions(NotchMode::Expanded, dpi);
    D2D_SIZE_U {
        width: size.width.max((width + margin) as u32),
        height: size.height.max((height + margin) as u32),
    }
}

fn bind_back_buffer(target: &ID2D1DeviceContext, swap_chain: &IDXGISwapChain1) -> Result<()> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    // SAFETY: The surface comes from the swap chain created on the context's
    // device. The context retains the bitmap after setting it as its target.
    unsafe {
        let surface: IDXGISurface = swap_chain.GetBuffer(0)?;
        let bitmap = target.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
        target.SetTarget(&bitmap);
    }
    Ok(())
}

fn rect([left, top, right, bottom]: [f32; 4]) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn color(rgb: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.0,
        g: ((rgb >> 8) & 255) as f32 / 255.0,
        b: (rgb & 255) as f32 / 255.0,
        a: 1.0,
    }
}

fn with_alpha(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        a: alpha,
        ..color(rgb)
    }
}
