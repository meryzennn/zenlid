use windows::Win32::{
    Foundation::{E_FAIL, HMODULE, HWND, POINT, RECT},
    Graphics::{
        Direct2D::{Common::*, *},
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
        Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice},
        DirectComposition::{
            DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR, DCompositionCreateDevice,
            IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
        },
        DirectWrite::*,
        Dxgi::{Common::*, *},
    },
};
use windows::core::{Error, Interface, Result, w};
use zenlid_core::{
    CARD_TRANSITION_MS, ClaudeSnapshot, ClaudeStatus, ClaudeTool, DEMO_SESSIONS, DemoSession,
    DemoSessions, NotchMode, card_frame, notch_dimensions,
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
const PIN_LEFT: f32 = 344.0;
const PIN_RIGHT: f32 = 410.0;
const REQUEST_LEFT: f32 = 422.0;
const REQUEST_RIGHT: f32 = 506.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DemoAction {
    Select,
    TogglePin,
    ToggleRequest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Agents,
    Music,
}

const RING_SIZE: f32 = 16.0;
const RING_FPS: u32 = 30;
const RING_STEPS: u32 = 48;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RingPosition {
    DemoCard,
    ClaudeCard,
    Header,
}

impl RingPosition {
    fn center(self) -> (f32, f32) {
        match self {
            Self::DemoCard => (261.0, 15.0),
            Self::ClaudeCard => (154.0, 16.0),
            Self::Header => (199.0, 28.0),
        }
    }
}

struct ActivityRing {
    visual: IDCompositionVisual,
    position: RingPosition,
    left: i32,
    dpi: u32,
}

pub struct Renderer {
    target: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    _composition_target: IDCompositionTarget,
    composition: IDCompositionDevice,
    root: IDCompositionVisual,
    ring: Option<ActivityRing>,
    brush: ID2D1SolidColorBrush,
    body: IDWriteTextFormat,
    heading: IDWriteTextFormat,
    dpi: u32,
}

pub struct View<'a> {
    /// Current shape in window pixels. It is always attached to the top edge.
    pub shape: RECT,
    /// Left edge of the content in window pixels. It stays fixed during a motion.
    pub content_left: i32,
    pub dpi: u32,
    pub radius: i32,
    pub mode: NotchMode,
    pub page: Page,
    pub sessions: DemoSessions,
    pub list_only: bool,
    pub demo_active: bool,
    pub animate: bool,
    pub claude: Option<ClaudeSnapshot>,
    pub rotation: Option<(DemoSession, u64)>,
    pub clock: &'a Clock,
    pub demo_pipe_online: bool,
}

impl View<'_> {
    fn activity(&self) -> Option<RingPosition> {
        if self.sessions.priority().is_some() {
            return None;
        }
        let compact = if self.demo_active {
            RingPosition::DemoCard
        } else if self.claude?.compact?.status == ClaudeStatus::Working {
            RingPosition::ClaudeCard
        } else {
            return None;
        };
        match self.mode {
            NotchMode::Compact => Some(compact),
            NotchMode::Expanded => Some(RingPosition::Header),
            NotchMode::Notice => None,
        }
    }
}

impl Renderer {
    pub fn new(hwnd: HWND, dpi: u32) -> Result<Self> {
        let (width, height) = canvas_size(dpi);
        let description = DXGI_SWAP_CHAIN_DESC1 {
            Width: width as u32,
            Height: height as u32,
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
                composition,
                root: visual,
                ring: None,
                brush,
                body: text_format(13.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                heading: text_format(20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                dpi,
            })
        }
    }

    pub fn hide_ring(&mut self) -> Result<()> {
        if let Some(ring) = self.ring.take() {
            // SAFETY: The ring is a child of this root on the same composition device.
            unsafe {
                self.root.RemoveVisual(&ring.visual)?;
                self.composition.Commit()?;
            }
        }
        Ok(())
    }

    fn show_ring(&mut self, position: RingPosition, left: i32, dpi: u32) -> Result<()> {
        let scale = dpi as f32 / 96.0;
        let size = (RING_SIZE * scale).round() as u32;
        let half = size as f32 / 2.0;
        // SAFETY: The root, child and transform share this thread's device. No
        // Direct2D batch is active while the ring texture is being initialized.
        unsafe {
            if let Some(old) = self.ring.take_if(|ring| ring.dpi != dpi) {
                self.root.RemoveVisual(&old.visual)?;
            }
            let visual = if let Some(ring) = &mut self.ring {
                if ring.position == position && ring.left == left {
                    return Ok(());
                }
                ring.position = position;
                ring.left = left;
                &ring.visual
            } else {
                let visual = self.composition.CreateVisual()?;
                let surface = self.composition.CreateSurface(
                    size,
                    size,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )?;
                let mut offset = POINT::default();
                let buffer: IDXGISurface = surface.BeginDraw(None, &mut offset)?;
                let painted = self.paint_ring_texture(&buffer, offset, size);
                drop(buffer);
                let finished = surface.EndDraw();
                painted?;
                finished?;
                visual.SetContent(&surface)?;
                visual.SetBitmapInterpolationMode(DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR)?;

                // Constant segments keep the compositor at 48 distinct angles per
                // 1.6 s turn. The UI thread never presents a frame just for the ring.
                let animation = self.composition.CreateAnimation()?;
                for step in 0..RING_STEPS {
                    animation.AddCubic(
                        f64::from(step) / f64::from(RING_FPS),
                        360.0 * step as f32 / RING_STEPS as f32,
                        0.0,
                        0.0,
                        0.0,
                    )?;
                }
                let period = f64::from(RING_STEPS) / f64::from(RING_FPS);
                animation.AddRepeat(period, period)?;
                let transform = self.composition.CreateRotateTransform()?;
                transform.SetCenterX2(half)?;
                transform.SetCenterY2(half)?;
                transform.SetAngle(&animation)?;
                visual.SetTransform(&transform)?;
                self.root.AddVisual(&visual, true, None)?;
                &self
                    .ring
                    .insert(ActivityRing {
                        visual,
                        position,
                        left,
                        dpi,
                    })
                    .visual
            };
            let (x, y) = position.center();
            visual.SetOffsetX2((x * scale - half).round() + left as f32)?;
            visual.SetOffsetY2((y * scale - half).round())?;
            self.composition.Commit()
        }
    }

    fn paint_ring_texture(&self, buffer: &IDXGISurface, offset: POINT, size: u32) -> Result<()> {
        let (x, y, edge) = (offset.x as f32, offset.y as f32, size as f32);
        // SAFETY: The composition update owns only the returned tile, which may
        // share an atlas. Clip the clear and restore the swap-chain target before EndDraw.
        unsafe {
            let previous = self.target.GetTarget()?;
            bind_surface(&self.target, buffer)?;
            self.target.SetDpi(96.0, 96.0);
            self.target.BeginDraw();
            self.target.PushAxisAlignedClip(
                &rect([x, y, x + edge, y + edge]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            self.target.Clear(None);
            self.draw_ring(x + edge / 2.0, y + edge / 2.0, edge / RING_SIZE);
            self.target.PopAxisAlignedClip();
            let result = self.target.EndDraw(None, None);
            self.target.SetTarget(&previous);
            self.target.SetDpi(self.dpi as f32, self.dpi as f32);
            result
        }
    }

    fn draw_ring(&self, x: f32, y: f32, scale: f32) {
        let mut circle = D2D1_ELLIPSE {
            radiusX: 5.5 * scale,
            radiusY: 5.5 * scale,
            ..Default::default()
        };
        circle.point.X = x;
        circle.point.Y = y;
        // SAFETY: The current batch and brush belong to this context. The quadrant
        // clip is popped before drawing the center dot.
        unsafe {
            self.brush.SetColor(&color(0x777777));
            self.target
                .DrawEllipse(&circle, &self.brush, 2.0 * scale, None);
            self.target.PushAxisAlignedClip(
                &rect([x, y - 8.0 * scale, x + 8.0 * scale, y]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            self.brush.SetColor(&color(ACCENT));
            self.target
                .DrawEllipse(&circle, &self.brush, 2.0 * scale, None);
            self.target.PopAxisAlignedClip();
            circle.radiusX = 1.5 * scale;
            circle.radiusY = circle.radiusX;
            self.target.FillEllipse(&circle, &self.brush);
        }
    }

    pub fn draw(&mut self, view: View<'_>) -> Result<()> {
        let scale = 96.0 / view.dpi as f32;
        let left = view.shape.left as f32 * scale;
        let right = view.shape.right as f32 * scale;
        let height = view.shape.bottom as f32 * scale;
        let radius = view.radius as f32 * scale;
        let activity = view.activity();
        // SAFETY: The target uses this swap chain's back buffer on the owner
        // thread. Release its bitmap before resizing, outside any draw batch.
        unsafe {
            if self.dpi != view.dpi {
                let (width, height) = canvas_size(view.dpi);
                self.target.SetTarget(None::<&ID2D1Image>);
                self.swap_chain.ResizeBuffers(
                    2,
                    width as u32,
                    height as u32,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
                bind_back_buffer(&self.target, &self.swap_chain)?;
                self.dpi = view.dpi;
            }
            if let Some(position) = activity.filter(|_| view.animate) {
                self.show_ring(position, view.content_left, view.dpi)?;
            } else {
                self.hide_ring()?;
            }
            self.target.SetDpi(view.dpi as f32, view.dpi as f32);
            self.target.BeginDraw();
            self.target.Clear(None);
            self.target.PushAxisAlignedClip(
                &rect([left, 0.0, right, height]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        self.card([left, 0.0, right, height], radius, 0);
        // SAFETY: Drawing is active and the brush is owned by the same target.
        unsafe {
            self.target
                .FillRectangle(&rect([left, 0.0, right, radius]), &self.brush);
        }
        // The shape grows from its center, so the content must not follow its left edge.
        self.shift_content(view.content_left as f32 * scale);
        match (view.mode, view.claude) {
            (NotchMode::Compact, _) => {
                if let Some(snapshot) = view.claude {
                    self.text([16.0, 7.0, 140.0, 28.0], &view.clock.time, WHITE, false);
                    if let Some(row) = snapshot.compact {
                        let (label, color) = claude_status(row);
                        self.text(
                            [170.0, 7.0, 428.0, 28.0],
                            &format!("Claude #{} · {label}", row.number),
                            color,
                            false,
                        );
                    } else {
                        self.text(
                            [225.0, 7.0, 428.0, 28.0],
                            "Waiting for Claude events",
                            MUTED,
                            false,
                        );
                    }
                } else if view.demo_active {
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
            (NotchMode::Notice, Some(snapshot)) => {
                self.text(
                    [18.0, 8.0, 375.0, 36.0],
                    &attention(&snapshot),
                    ACCENT,
                    true,
                );
                self.text([390.0, 12.0, 467.0, 36.0], &view.clock.time, MUTED, false);
                let review = review_label(&snapshot);
                self.text([18.0, 40.0, 460.0, 63.0], &review, WHITE, false);
            }
            (NotchMode::Notice, None) => {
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
            (NotchMode::Expanded, _) => self.panel(&view),
        }
        if let Some(position) = activity.filter(|_| !view.animate) {
            let (x, y) = position.center();
            self.draw_ring(x, y, 1.0);
        } else if view.mode == NotchMode::Expanded && activity.is_none() {
            let (x, y) = RingPosition::Header.center();
            self.draw_ring(x, y, 1.0);
        }
        self.shift_content(0.0);
        // SAFETY: Finish this thread's draw batch before presenting its buffer.
        unsafe {
            self.target.PopAxisAlignedClip();
            self.target.EndDraw(None, None)?;
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }

    fn shift_content(&self, x: f32) {
        let mut transform = Default::default();
        // SAFETY: The context fills the matrix before it is read back. Only the
        // horizontal translation is ever changed from identity.
        unsafe {
            self.target.GetTransform(&mut transform);
            transform.M31 = x;
            self.target.SetTransform(&transform);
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
            [273.0, 6.0 + y, 399.0, 26.0 + y],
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
        self.text([213.0, 20.0, 318.0, 42.0], &clock.date, MUTED, false);
        self.text([320.0, 20.0, 396.0, 42.0], &clock.time, WHITE, false);
        self.text(
            [406.0, 20.0, 526.0, 42.0],
            if view.claude.is_some_and(|s| s.overflow) {
                "Check host"
            } else if view.claude.is_some() {
                "Claude test"
            } else if view.demo_pipe_online {
                "Demo data"
            } else {
                "Demo pipe offline"
            },
            MUTED,
            false,
        );

        if let Some(snapshot) = view.claude.filter(|s| s.waiting > 0) {
            self.card([18.0, 52.0, 522.0, 88.0], 9.0, CARD);
            self.text(
                [30.0, 60.0, 510.0, 82.0],
                &format!("{} · {}", attention(&snapshot), review_label(&snapshot)),
                ACCENT,
                false,
            );
        } else if let Some(session) = priority {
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
        match (page, view.claude) {
            (Page::Agents, Some(snapshot)) => {
                if snapshot.total == 0 {
                    self.text(
                        [32.0, 113.0, 506.0, 143.0],
                        "Waiting for Claude events",
                        MUTED,
                        false,
                    );
                }
                for (index, row) in snapshot.rows.iter().flatten().enumerate() {
                    let y = SESSION_TOP + SESSION_STEP * index as f32;
                    let (label, color) = claude_status(*row);
                    self.card([18.0, y, 522.0, y + SESSION_HEIGHT], 10.0, CARD);
                    self.text(
                        [32.0, y + 12.0, 230.0, y + 34.0],
                        &format!("Claude #{}", row.number),
                        WHITE,
                        false,
                    );
                    if row.status == ClaudeStatus::Waiting {
                        let rank = snapshot.first_index() + index + 1;
                        self.text(
                            [173.0, y + 12.0, 292.0, y + 34.0],
                            &format!("{rank} of {} waiting", snapshot.waiting),
                            MUTED,
                            false,
                        );
                    }
                    self.text([300.0, y + 12.0, 506.0, y + 34.0], &label, color, false);
                }
            }
            (Page::Agents, None) if view.demo_active => {
                let front = view.sessions.front();
                let pinned = view.sessions.pinned();
                let list_only = view.list_only && priority.is_none();
                if list_only {
                    self.text([30.0, 60.0, 510.0, 82.0], "Choose a session", MUTED, false);
                } else if priority.is_none() {
                    self.text(
                        [30.0, 60.0, 290.0, 82.0],
                        name(front),
                        agent_color(front),
                        true,
                    );
                    self.text(
                        [300.0, 60.0, 510.0, 82.0],
                        if pinned.is_some() {
                            "Pinned to notch"
                        } else {
                            "Selected for notch"
                        },
                        MUTED,
                        false,
                    );
                }
                for session in DEMO_SESSIONS {
                    let y = row_top(session);
                    let waiting = view.sessions.is_waiting(session);
                    let selected = !list_only && front == session;
                    self.card(
                        [18.0, y, 522.0, y + SESSION_HEIGHT],
                        10.0,
                        if selected { SURFACE } else { CARD },
                    );
                    if selected {
                        self.card([18.0, y + 10.0, 21.0, y + 34.0], 1.5, agent_color(session));
                    }
                    self.text(
                        [32.0, y + 12.0, 127.0, y + 34.0],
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
                        [130.0, y + 12.0, 214.0, y + 34.0],
                        status,
                        if waiting { ACCENT } else { MUTED },
                        false,
                    );
                    if session == DemoSession::Claude {
                        self.text(
                            [215.0, y + 12.0, 342.0, y + 34.0],
                            "5h 62% · Weekly 38%",
                            MUTED,
                            false,
                        );
                    }
                    let is_pinned = pinned == Some(session);
                    let button = if selected { CARD } else { SURFACE };
                    self.card(
                        [PIN_LEFT, y + 7.0, PIN_RIGHT, y + 37.0],
                        6.0,
                        if is_pinned {
                            agent_color(session)
                        } else {
                            button
                        },
                    );
                    self.text(
                        [
                            PIN_LEFT + if is_pinned { 16.0 } else { 24.0 },
                            y + 12.0,
                            PIN_RIGHT,
                            y + 34.0,
                        ],
                        if is_pinned { "Unpin" } else { "Pin" },
                        if is_pinned { 0 } else { WHITE },
                        false,
                    );
                    self.card(
                        [REQUEST_LEFT, y + 7.0, REQUEST_RIGHT, y + 37.0],
                        6.0,
                        button,
                    );
                    self.text(
                        [REQUEST_LEFT + 15.0, y + 12.0, REQUEST_RIGHT, y + 34.0],
                        if waiting { "Clear" } else { "Request" },
                        WHITE,
                        false,
                    );
                }
            }
            (Page::Agents, None) => {
                self.card([18.0, 100.0, 522.0, 244.0], 12.0, CARD);
                self.text(
                    [32.0, 113.0, 506.0, 143.0],
                    "No active sessions",
                    MUTED,
                    false,
                );
            }
            (Page::Music, _) if view.demo_active => {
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
            (Page::Music, _) => {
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
        if let Some(snapshot) = view.claude {
            if page == Page::Agents && snapshot.last_page() > 0 {
                for (left, text, enabled) in [
                    (PREV_LEFT, "Prev", snapshot.page > 0),
                    (NEXT_LEFT, "Next", snapshot.page < snapshot.last_page()),
                ] {
                    if enabled {
                        self.card([left, 257.0, left + PAGE_BUTTON, 289.0], 8.0, SURFACE);
                    }
                    self.text(
                        [left + 14.0, 264.0, left + PAGE_BUTTON, 286.0],
                        text,
                        if enabled { WHITE } else { MUTED },
                        false,
                    );
                }
                let first = snapshot.first_index();
                let last = (first + snapshot.rows.len()).min(snapshot.total);
                self.text(
                    [258.0, 264.0, 352.0, 286.0],
                    &format!("{}–{last} of {}", first + 1, snapshot.total),
                    MUTED,
                    false,
                );
            } else if snapshot.overflow {
                self.text(
                    [182.0, 264.0, 420.0, 286.0],
                    "Session limit · Check host",
                    ACCENT,
                    false,
                );
            }
        } else {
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
        }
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

fn claude_status(row: zenlid_core::ClaudeRow) -> (std::borrow::Cow<'static, str>, u32) {
    let (label, color) = match row.status {
        ClaudeStatus::Working => ("Working", WHITE),
        ClaudeStatus::Waiting => (request_label(row.tool), ACCENT),
        ClaudeStatus::Done => ("Done", 0x5fd38a),
        ClaudeStatus::Failed => ("Failed", 0xff5a4f),
        ClaudeStatus::Idle => ("Idle", MUTED),
    };
    let text = match row.elapsed_seconds {
        Some(seconds) => format!("{label} · {}m {:02}s", seconds / 60, seconds % 60).into(),
        None => label.into(),
    };
    (text, color)
}

fn request_label(tool: Option<ClaudeTool>) -> &'static str {
    match tool {
        Some(ClaudeTool::AskUserQuestion) => "Question",
        Some(ClaudeTool::Bash) => "Bash permission",
        Some(ClaudeTool::Edit) => "Edit permission",
        Some(ClaudeTool::Read) => "Read permission",
        Some(ClaudeTool::Write) => "Write permission",
        None => "Needs you",
    }
}

fn review_label(snapshot: &ClaudeSnapshot) -> std::borrow::Cow<'static, str> {
    match snapshot.compact.and_then(|row| row.tool) {
        Some(tool) => format!("{} · Review in Claude", request_label(Some(tool))).into(),
        None => "Review in Claude".into(),
    }
}

fn attention(snapshot: &ClaudeSnapshot) -> String {
    let Some(first) = snapshot.compact else {
        return "Check host".into();
    };
    if snapshot.waiting > 1 {
        format!(
            "Claude #{} · Needs you · 1 of {}",
            first.number, snapshot.waiting
        )
    } else {
        format!("Claude #{} · Needs you", first.number)
    }
}

const PREV_LEFT: f32 = 180.0;
const NEXT_LEFT: f32 = 352.0;
const PAGE_BUTTON: f32 = 60.0;

pub fn claude_page_at(snapshot: &ClaudeSnapshot, x: f32) -> Option<u8> {
    if (PREV_LEFT..PREV_LEFT + PAGE_BUTTON).contains(&x) && snapshot.page > 0 {
        Some(snapshot.page - 1)
    } else if (NEXT_LEFT..NEXT_LEFT + PAGE_BUTTON).contains(&x)
        && snapshot.page < snapshot.last_page()
    {
        Some(snapshot.page + 1)
    } else {
        None
    }
}

fn row_top(session: DemoSession) -> f32 {
    SESSION_TOP + (session.position() - 1) as f32 * SESSION_STEP
}

pub fn over_demo_rows(x: f32, y: f32) -> bool {
    (18.0..522.0).contains(&x)
        && (SESSION_TOP..SESSION_TOP + 2.0 * SESSION_STEP + SESSION_HEIGHT).contains(&y)
}

pub fn demo_action_at(x: f32, y: f32) -> Option<(DemoSession, DemoAction)> {
    let session = DEMO_SESSIONS.into_iter().find(|session| {
        let top = row_top(*session);
        (top..top + SESSION_HEIGHT).contains(&y)
    })?;
    let offset = y - row_top(session);
    let action = if (18.0..PIN_LEFT).contains(&x) {
        DemoAction::Select
    } else if !(7.0..37.0).contains(&offset) {
        return None;
    } else if (PIN_LEFT..PIN_RIGHT).contains(&x) {
        DemoAction::TogglePin
    } else if (REQUEST_LEFT..REQUEST_RIGHT).contains(&x) {
        DemoAction::ToggleRequest
    } else {
        return None;
    };
    Some((session, action))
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

/// Fixed window and buffer size, with room for the spring to overshoot.
pub fn canvas_size(dpi: u32) -> (i32, i32) {
    let (width, height, margin) = notch_dimensions(NotchMode::Expanded, dpi);
    (width + margin, height + margin)
}

fn bind_back_buffer(target: &ID2D1DeviceContext, swap_chain: &IDXGISwapChain1) -> Result<()> {
    // SAFETY: The live swap chain was created on the context's DXGI device.
    let surface: IDXGISurface = unsafe { swap_chain.GetBuffer(0)? };
    bind_surface(target, &surface)
}

fn bind_surface(target: &ID2D1DeviceContext, surface: &IDXGISurface) -> Result<()> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    };
    // SAFETY: The surface shares the context's DXGI device. The context
    // retains the bitmap after setting it as its target.
    unsafe {
        let bitmap = target.CreateBitmapFromDxgiSurface(surface, Some(&props))?;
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
