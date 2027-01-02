use std::rc::Rc;
use windows::Win32::{
    Foundation::{E_FAIL, HMODULE, HWND, POINT},
    Graphics::{
        Direct2D::{Common::*, *},
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
        Direct3D11::{
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, D3D11_SDK_VERSION,
            D3D11CreateDevice,
        },
        DirectComposition::{
            DCOMPOSITION_BITMAP_INTERPOLATION_MODE_LINEAR, DCompositionCreateDevice,
            IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
        },
        DirectWrite::*,
        Dxgi::{Common::*, *},
        Gdi::{COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor},
    },
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};
use windows::core::{Error, Interface, Result, w};
use zenlid_core::{
    CARD_TRANSITION_MS, ClaudeSnapshot, ClaudeStatus, ClaudeTool, DEMO_SESSIONS, DemoSession,
    DemoSessions, MAX_CLOSED_WIDTH, MAX_PANEL_HEIGHT, NotchMode, SHOULDER, card_frame,
    notch_dimensions,
    theme::{Edge, Theme},
};

use crate::clock::Clock;
pub(crate) use mascot::Mood;
pub(crate) use tour::{STOPS, label as tour_label};
mod capture;
mod clips;
mod control;
mod face;
mod glass;
mod hud;
mod icons;
mod live;
mod mascot;
pub(crate) mod menu;
mod mixer;
mod prayer;
mod shelf;
mod spin;
mod system;
mod timer;
mod todo;
mod tour;
mod r#type;
mod weather;

const WHITE: u32 = 0xffffff;
const MUTED: u32 = 0xa3a3a3;
const NOTCH_OUTLINE: u32 = 0x77777d;
const NOTCH_STROKE: f32 = 1.0;
/// Greys below this are surfaces and lines. Brighter ones are text.
const DARKEST_TEXT: u32 = 0x60;
/// Marks a color that no theme may change anymore, since a color can pass several helpers.
const FINAL: u32 = 0x0100_0000;
/// Marks a color of a picture, which also stays as it is on glass. A dark grey of a card
/// becomes a wash there, but the eyes of the mascot must not.
const SOLID: u32 = FINAL | 0x0200_0000;
const CARD: u32 = 0x171719;
const SURFACE: u32 = 0x2b2b2b;
/// Corners of cards in themes with an edge, and the size from which a card has one.
const EDGE_RADIUS: f32 = 2.0;
const LEAST_EDGE: f32 = 16.0;
const ACCENT: u32 = 0xff9f45;
/// Warnings keep this color. One step beside the default accent, so `tone` leaves it alone.
const WARN: u32 = 0xff9f46;
const MUSIC: u32 = 0xff6b8a;
const CODEX: u32 = 0x89c7ff;
const ANTIGRAVITY: u32 = 0xc29dff;
const OMP: u32 = 0xf0d060;
const OPENCODE: u32 = 0xdcdce2;
const CURSOR: u32 = 0xedecec;
const PI: u32 = 0xb9c4ff;
const AUDIO_BUTTON: [f32; 4] = [490.0, 12.0, 522.0, 44.0];
const NOTICE_BANNER: [f32; 4] = [18.0, 52.0, 522.0, 88.0];
const SESSION_TOP: f32 = 96.0;
const SESSION_STEP: f32 = 52.0;
const SESSION_HEIGHT: f32 = 44.0;
const PIN_LEFT: f32 = 344.0;
const PIN_RIGHT: f32 = 410.0;
const REQUEST_LEFT: f32 = 422.0;
const REQUEST_RIGHT: f32 = 506.0;
const DEMO_FRONT_BOUNDS: [f32; 4] = [18.0, 51.0, 522.0, 133.0];
const DEMO_REAR_BOUNDS: [[f32; 4]; 2] = [[26.0, 58.0, 514.0, 140.0], [34.0, 65.0, 506.0, 147.0]];
const DEMO_SECONDARY_TOPS: [f32; 2] = [154.0, 198.0];
const DEMO_CONTROL_HEIGHT: f32 = 30.0;
pub(crate) const TEST_LIMITS_X: std::ops::Range<f32> = 18.0..90.0;
pub(crate) const TEST_NOTICE_X: std::ops::Range<f32> = 94.0..176.0;
pub(crate) const EXIT_PREVIEW_X: std::ops::Range<f32> = 430.0..522.0;

/// Synthetic snapshots only. Never infer account availability from hook traffic.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DemoLimits {
    Full,
    FiveHourOnly,
    WeeklyOnly,
    Offline,
    TimedOut,
    MissingCli,
}

impl DemoLimits {
    pub fn next(self) -> Self {
        match self {
            Self::Full => Self::FiveHourOnly,
            Self::FiveHourOnly => Self::WeeklyOnly,
            Self::WeeklyOnly => Self::Offline,
            Self::Offline => Self::TimedOut,
            Self::TimedOut => Self::MissingCli,
            Self::MissingCli => Self::Full,
        }
    }

    fn compact(self) -> &'static str {
        match self {
            Self::Full | Self::Offline => "Claude · 5h 62%",
            Self::FiveHourOnly => "Claude · 5h 0%",
            Self::WeeklyOnly | Self::TimedOut | Self::MissingCli => "Claude · 5h --",
        }
    }

    fn details(self) -> (&'static str, Option<&'static str>) {
        match self {
            Self::Full => ("5h 62% · Weekly 38%", None),
            Self::FiveHourOnly => ("5h 0% · Weekly --", None),
            Self::WeeklyOnly => ("5h -- · Weekly 38%", None),
            Self::Offline => (
                "5h 62% · Weekly 38%",
                Some("Offline · Last updated 20m ago"),
            ),
            Self::TimedOut => (
                "5h -- · Weekly --",
                Some("Limits unavailable · Request timed out"),
            ),
            Self::MissingCli => (
                "5h -- · Weekly --",
                Some("Install Claude Code CLI to see limits"),
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DemoAction {
    Select,
    TogglePin,
    ToggleRequest,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub enum Page {
    Agents,
    Music,
    Timer,
    Shelf,
    System,
    Weather,
    Prayer,
    Tasks,
    Sound,
    Capture,
    Control,
    /// Every page that is on. It opens from the bar and is no tab itself.
    All,
}

impl Page {
    /// The tab that a page belongs to. The Control Center has two pages behind it.
    pub fn home(self) -> Self {
        match self {
            Self::Sound | Self::Capture => Self::Control,
            page => page,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Agents => "Agents",
            Self::Music => "Music",
            Self::Timer => "Timer",
            Self::Shelf => "Shelf",
            Self::System => "System",
            Self::Weather => "Weather",
            Self::Prayer => "Prayer times",
            Self::Tasks => "To-do",
            Self::Sound => "Sound",
            Self::Capture => "Screenshots",
            Self::Control => "Control Center",
            Self::All => "All pages",
        }
    }
    /// Its name in the saved tab order.
    pub fn id(self) -> &'static str {
        match self {
            Self::Agents => "agents",
            Self::Music => "music",
            Self::Timer => "timer",
            Self::Shelf => "shelf",
            Self::System => "system",
            Self::Weather => "weather",
            Self::Prayer => "prayer",
            Self::Tasks => "tasks",
            Self::Sound => "sound",
            Self::Capture => "capture",
            Self::Control => "control",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RingPosition {
    DemoCard,
    ClaudeCard,
    Header,
}

impl RingPosition {
    /// Center and radius.
    fn place(self) -> ([f32; 2], f32) {
        match self {
            Self::DemoCard => ([261.0, 15.0], 6.0),
            Self::ClaudeCard => ([154.0, 16.0], 6.0),
            Self::Header => ([202.0, 25.0], 7.0),
        }
    }
}

#[cfg(test)]
#[test]
fn only_greys_turn_into_washes_and_brighter_text() {
    for surface in [CARD, SURFACE, 0x24252a, 0x414145, 0x58585b] {
        assert!(grey(surface).is_some_and(|g| (1..DARKEST_TEXT).contains(&g)));
    }
    assert!(grey(MUTED).is_some_and(|g| g >= DARKEST_TEXT));
    for hue in [ACCENT, MUSIC, CODEX, 0x3a1a06, 0x762544] {
        assert_eq!(grey(hue), None, "{hue:06x}");
    }
}

#[cfg(test)]
#[test]
fn colorref_preserves_the_channels_of_system_colors() {
    assert_eq!(rgb_from_colorref(0x00563412), 0x123456);
    assert_eq!(rgb_from_colorref(0), 0);
}

/// Whether Windows shows its high-contrast colors.
pub(crate) fn high_contrast() -> bool {
    Contrast::read().is_some()
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Contrast {
    background: u32,
    text: u32,
    selection: u32,
    selected_text: u32,
}

impl Contrast {
    fn read() -> Option<Self> {
        let mut settings = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        // SAFETY: The query writes one correctly sized HIGHCONTRASTW. The scheme
        // name is not used. GetSysColor only reads the process's system colors.
        unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                settings.cbSize,
                Some(std::ptr::from_mut(&mut settings).cast()),
                Default::default(),
            )
            .ok()?;
            if !settings.dwFlags.contains(HCF_HIGHCONTRASTON) {
                return None;
            }
            Some(Self {
                background: rgb_from_colorref(GetSysColor(COLOR_WINDOW)),
                text: rgb_from_colorref(GetSysColor(COLOR_WINDOWTEXT)),
                selection: rgb_from_colorref(GetSysColor(COLOR_HIGHLIGHT)),
                selected_text: rgb_from_colorref(GetSysColor(COLOR_HIGHLIGHTTEXT)),
            })
        }
    }
}

fn rgb_from_colorref(value: u32) -> u32 {
    // Win32 COLORREF stores red in the least significant byte.
    value.swap_bytes() >> 8
}

/// The continuous contour in window-relative DIP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NotchShape {
    pub left: f32,
    pub right: f32,
    pub height: f32,
    pub radius: f32,
    pub shoulder: f32,
}

impl NotchShape {
    pub(crate) fn new(dimensions: [f64; 3], dpi: u32, pill: bool) -> Self {
        let [width, height, radius] = dimensions.map(|dip| dip as f32);
        let center = canvas_size(dpi).0 as f32 * 48.0 / dpi as f32;
        let radius = radius.min(height / 2.0);
        Self {
            left: center - width / 2.0,
            right: center + width / 2.0,
            height,
            radius,
            shoulder: if pill {
                0.0
            } else {
                (SHOULDER as f32).min(height - radius)
            },
        }
    }

    pub(crate) fn clip_padding(dpi: u32) -> i32 {
        // Half the stroke, one AA pixel and one pixel of GDI rasterization slack.
        (NOTCH_STROKE * dpi as f32 / 192.0).ceil() as i32 + 2
    }
}

struct NotchOutline {
    shape: NotchShape,
    geometry: ID2D1PathGeometry,
}

/// What every window of the program can share. Making it takes a tenth of a second and most of
/// the memory, so the menu borrows it from the notch.
#[derive(Clone)]
struct Shared {
    dxgi: IDXGIDevice1,
    gpu: ID2D1Device,
    fonts: Rc<r#type::Type>,
    icons: Rc<icons::Icons>,
}

impl Shared {
    fn new() -> Result<Self> {
        // SAFETY: The output slot is valid for the call, and this thread uses the devices alone.
        unsafe {
            // The driver keeps threads and buffers for heavy scenes. Without them a drawing takes
            // as long and the program needs a few megabytes less.
            let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT
                | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
            let mut d3d = None;
            let mut create_d3d = |driver| {
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    flags,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    None,
                )
            };
            create_d3d(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create_d3d(D3D_DRIVER_TYPE_WARP))?;
            let d3d = d3d.ok_or_else(|| Error::new(E_FAIL, "No Direct3D device was returned"))?;
            let dxgi: IDXGIDevice1 = d3d.cast()?;
            // Three waiting frames would make everything trail behind the pointer.
            dxgi.SetMaximumFrameLatency(1)?;
            let gpu = D2D1CreateDevice(&dxgi, None)?;
            let target = gpu.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            Ok(Self {
                dxgi,
                gpu,
                fonts: Rc::new(r#type::Type::new()?),
                icons: Rc::new(icons::Icons::new(&target)?),
            })
        }
    }
}

pub struct Renderer {
    shared: Shared,
    target: ID2D1DeviceContext,
    swap_chain: IDXGISwapChain1,
    _composition_target: IDCompositionTarget,
    composition: IDCompositionDevice,
    root: IDCompositionVisual,
    spinner: spin::Spinner,
    fonts: Rc<r#type::Type>,
    artwork: Option<(std::sync::Arc<crate::media::Artwork>, ID2D1BitmapBrush1)>,
    pictures: Vec<(std::sync::Arc<crate::media::Artwork>, ID2D1BitmapBrush1)>,
    icons: Rc<icons::Icons>,
    notch_outline: Option<NotchOutline>,
    contrast: Option<Contrast>,
    hwnd: HWND,
    /// Whether the user chose glass. Without `glass`, Windows cannot show it now.
    wants_glass: bool,
    theme: Theme,
    /// The theme before it, and how much of the new one shows, while the colors change.
    old_theme: (Theme, f32),
    glass: Option<glass::Glass>,
    /// The accent color of the user.
    tint: u32,
    brush: ID2D1SolidColorBrush,
    body: IDWriteTextFormat,
    heading: IDWriteTextFormat,
    centered_body: IDWriteTextFormat,
    centered_heading: IDWriteTextFormat,
    notice_heading: IDWriteTextFormat,
    notice_subtitle: IDWriteTextFormat,
    notice_action: IDWriteTextFormat,
    dpi: u32,
}

pub struct View<'a> {
    pub(crate) shape: NotchShape,
    /// Left edge of the content in window pixels. It stays fixed during a motion.
    pub content_left: i32,
    pub dpi: u32,
    pub mode: NotchMode,
    pub page: Page,
    pub sessions: DemoSessions,
    pub list_only: bool,
    pub demo_active: bool,
    pub demo_limits: DemoLimits,
    pub animate: bool,
    pub claude: Option<ClaudeSnapshot>,
    pub rotation: Option<(DemoSession, u64)>,
    pub clock: &'a Clock,
    pub demo_pipe_online: bool,
    pub empty_preview: bool,
    pub dashboard: Option<&'a crate::dashboard::Dashboard>,
    pub down: Option<crate::dashboard::Action>,
    /// Whether the outline is still changing.
    pub moving: bool,
    /// When the notch started to say goodbye.
    pub farewell: Option<std::time::Instant>,
    pub now: std::time::Instant,
}

fn notch_outline_geometry(
    target: &ID2D1DeviceContext,
    NotchShape {
        left,
        right,
        height,
        radius,
        shoulder,
    }: NotchShape,
) -> Result<ID2D1PathGeometry> {
    let point = |x, y| {
        let mut point = D2D1_ELLIPSE::default().point;
        point.X = x;
        point.Y = y;
        point
    };
    // SAFETY: The path sink uses this renderer's factory and closes before the geometry returns.
    unsafe {
        let path = target.GetFactory()?.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(point(left - shoulder, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: point(left, shoulder),
            size: D2D_SIZE_F {
                width: shoulder,
                height: shoulder,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.AddLine(point(left, height - radius));
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: point(left + radius, height),
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.AddLine(point(right - radius, height));
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: point(right, height - radius),
            size: D2D_SIZE_F {
                width: radius,
                height: radius,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.AddLine(point(right, shoulder));
        sink.AddArc(&D2D1_ARC_SEGMENT {
            point: point(right + shoulder, 0.0),
            size: D2D_SIZE_F {
                width: shoulder,
                height: shoulder,
            },
            rotationAngle: 0.0,
            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
            arcSize: D2D1_ARC_SIZE_SMALL,
        });
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        Ok(path)
    }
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
            NotchMode::Expanded | NotchMode::ExpandedEmpty | NotchMode::Panel(_) => {
                Some(RingPosition::Header)
            }
            NotchMode::Notice
            | NotchMode::Hud
            | NotchMode::Mascot
            | NotchMode::Fitted(_)
            | NotchMode::CompactIdle
            | NotchMode::CompactMinimal => None,
        }
    }
}

impl Renderer {
    pub fn new(hwnd: HWND, dpi: u32) -> Result<Self> {
        Self::with(Shared::new()?, hwnd, dpi, canvas_size(dpi))
    }

    /// Draws another window of this thread, `size` pixels large.
    pub(crate) fn beside(&self, hwnd: HWND, dpi: u32, [width, height]: [i32; 2]) -> Result<Self> {
        Self::with(self.shared.clone(), hwnd, dpi, (width, height))
    }

    fn with(shared: Shared, hwnd: HWND, dpi: u32, (width, height): (i32, i32)) -> Result<Self> {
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
        // SAFETY: This thread owns the live HWND and all device objects. The descriptor is
        // valid for its call.
        unsafe {
            let Shared {
                dxgi,
                gpu,
                fonts: own,
                icons,
            } = shared.clone();
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let swap_chain = factory.CreateSwapChainForComposition(&dxgi, &description, None)?;
            let target = gpu.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            bind_back_buffer(&target, &swap_chain)?;
            let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let composition_target = composition.CreateTargetForHwnd(hwnd, true)?;
            let visual = composition.CreateVisual()?;
            visual.SetContent(&swap_chain)?;
            composition_target.SetRoot(&visual)?;
            composition.Commit()?;
            let brush = target.CreateSolidColorBrush(&color(WHITE), None)?;
            let text: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self {
                shared,
                icons,
                notch_outline: None,
                spinner: spin::Spinner::new(&target)?,
                target,
                swap_chain,
                _composition_target: composition_target,
                composition,
                root: visual,
                artwork: None,
                pictures: Vec::new(),
                contrast: Contrast::read(),
                hwnd,
                wants_glass: false,
                theme: Theme::Black,
                old_theme: (Theme::Black, 1.0),
                glass: None,
                tint: ACCENT,
                brush,
                body: label_format(&text, &own.fonts, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                heading: label_format(&text, &own.fonts, 20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
                centered_body: centered_label_format(
                    &text,
                    &own.fonts,
                    12.0,
                    DWRITE_FONT_WEIGHT_NORMAL,
                )?,
                centered_heading: centered_label_format(
                    &text,
                    &own.fonts,
                    16.0,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                )?,
                notice_heading: label_format(
                    &text,
                    &own.fonts,
                    16.0,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                )?,
                notice_subtitle: label_format(&text, &own.fonts, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                notice_action: right_centered_label_format(
                    &text,
                    &own.fonts,
                    13.0,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                )?,
                fonts: own,
                dpi,
            })
        }
    }

    pub fn refresh_colors(&mut self) -> Result<bool> {
        let colors = Contrast::read();
        // The next frame tries again when transparency effects were turned on or off.
        let glass = self.wants_glass && self.glass.is_some() != glass::effects_enabled();
        if glass {
            self.wants_glass = false;
            self.glass = None;
        }
        if self.contrast == colors {
            return Ok(glass);
        }
        // The rotating texture is painted once, so discard it with the old palette.
        self.hide_ring()?;
        self.contrast = colors;
        Ok(true)
    }

    fn ink(&self, default: u32) -> u32 {
        self.contrast
            .map_or(self.lift(self.tone(default)) | FINAL, |c| c.text)
    }

    /// Grey text gets brighter on glass, which is never as dark as the opaque notch.
    fn lift(&self, rgb: u32) -> u32 {
        match grey(rgb) {
            Some(DARKEST_TEXT..) if self.glass.is_some() => live::mix(rgb, WHITE, 0.5),
            _ => rgb,
        }
    }

    /// A color as the brush takes it. On glass a dark grey becomes a white wash that is as
    /// bright as the grey on black, so cards keep their order and let the desktop through.
    fn paint(&self, rgb: u32, alpha: f32) -> D2D1_COLOR_F {
        let solid = rgb & SOLID == SOLID;
        let rgb = self.tone(rgb);
        match grey(rgb) {
            Some(level @ 1..DARKEST_TEXT) if self.glass.is_some() && !solid => {
                with_alpha(WHITE, level as f32 / 255.0 * alpha)
            }
            _ => with_alpha(rgb, alpha),
        }
    }

    /// A color in the chosen theme. The default accent becomes the one that the user chose.
    fn tone(&self, color: u32) -> u32 {
        if color & FINAL != 0 || self.contrast.is_some() {
            return color;
        }
        let color = if color == ACCENT { self.tint } else { color };
        let shade = self.theme.shade(color);
        match self.old_theme {
            (old, part) if part < 1.0 => live::mix(old.shade(color), shade, part) | FINAL,
            _ => shade | FINAL,
        }
    }

    fn draw_ring_with_style(
        &self,
        x: f32,
        y: f32,
        scale: f32,
        accent: u32,
        track: u32,
        stroke_width: f32,
    ) {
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
            self.brush.SetColor(&color(self.ink(track)));
            self.target
                .DrawEllipse(&circle, &self.brush, stroke_width, None);
            self.target.PushAxisAlignedClip(
                &rect([x, y - 8.0 * scale, x + 8.0 * scale, y]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
            self.brush
                .SetColor(&color(self.contrast.map_or(accent, |c| c.selection)));
            self.target
                .DrawEllipse(&circle, &self.brush, stroke_width, None);
            self.target.PopAxisAlignedClip();
            circle.radiusX = 1.5 * scale;
            circle.radiusY = circle.radiusX;
            if self.contrast.is_some() {
                self.brush.SetColor(&color(self.ink(accent)));
            }
            self.target.FillEllipse(&circle, &self.brush);
        }
    }

    /// Creates, moves or releases the blur behind the notch. The compositor publishes a new
    /// shape from the message loop, so in a fast motion it can be one frame late.
    fn follow_glass(&mut self, view: &View<'_>) {
        let chosen = view
            .dashboard
            .is_some_and(|d| d.config.display.theme == "glass" && !d.saving);
        // Glass stays until the color of the next theme has closed it.
        let leaves = matches!(self.old_theme, (Theme::Glass, part) if part < 1.0);
        let wanted = (chosen || leaves) && self.contrast.is_none();
        if self.wants_glass != wanted {
            self.wants_glass = wanted;
            // One attempt for each choice. A notch without blur is opaque instead.
            self.glass = if wanted {
                glass::Glass::new(self.hwnd, &self.target).ok()
            } else {
                None
            };
        }
        if self
            .glass
            .as_ref()
            .is_some_and(|glass| glass.place(view.shape, view.dpi).is_err())
        {
            self.glass = None;
        }
    }

    /// Fills the whole silhouette once, since translucent parts must not overlap.
    fn fill_notch(&self, shape: NotchShape, brush: &ID2D1Brush) {
        // SAFETY: The cached geometry, brush and target share this renderer and draw batch.
        unsafe {
            if shape.shoulder == 0.0 {
                let rounded = D2D1_ROUNDED_RECT {
                    rect: rect([shape.left, 0.0, shape.right, shape.height]),
                    radiusX: shape.radius,
                    radiusY: shape.radius,
                };
                self.target.FillRoundedRectangle(&rounded, brush);
            } else if let Some(outline) = &self.notch_outline {
                self.target.FillGeometry(&outline.geometry, brush, None);
            }
        }
    }

    /// Keeps the path of the silhouette while the shape is still.
    fn trace_notch(&mut self, shape: NotchShape) {
        if shape.shoulder > 0.0
            && self
                .notch_outline
                .as_ref()
                .is_none_or(|outline| outline.shape != shape)
        {
            self.notch_outline = notch_outline_geometry(&self.target, shape)
                .ok()
                .map(|geometry| NotchOutline { shape, geometry });
        }
    }

    fn outline_notch(&self, shape: NotchShape, brush: &ID2D1Brush) {
        if shape.shoulder == 0.0 {
            // Keep the pill's top stroke inside the surface instead of clipping it at y = 0.
            let inset = NOTCH_STROKE / 2.0;
            let rounded = D2D1_ROUNDED_RECT {
                rect: rect([
                    shape.left + inset,
                    inset,
                    shape.right - inset,
                    shape.height - inset,
                ]),
                radiusX: shape.radius - inset,
                radiusY: shape.radius - inset,
            };
            // SAFETY: The rounded rectangle and brush are valid for the active draw batch.
            unsafe {
                self.target
                    .DrawRoundedRectangle(&rounded, brush, NOTCH_STROKE, None);
            }
            return;
        }
        let Some(outline) = &self.notch_outline else {
            return;
        };
        // SAFETY: The cached geometry, brush and target share this renderer and draw batch.
        unsafe {
            self.target.DrawGeometry(
                &outline.geometry,
                brush,
                NOTCH_STROKE,
                Some(self.icons.notch()),
            );
        }
    }

    /// Fills the silhouette with the color or the glass of the theme.
    fn body_of(&self, shape: NotchShape, dashboard: Option<&crate::dashboard::Dashboard>) {
        let NotchShape {
            left,
            right,
            height,
            radius,
            shoulder,
        } = shape;
        if let Some(glass) = &self.glass {
            let darkness = dashboard.map_or(100, |d| d.config.display.glass.clamp(20, 90));
            // SAFETY: Drawing is active and the brush is owned by the same target.
            unsafe {
                let glass = |theme| {
                    if theme == Theme::Glass {
                        darkness as f32 / 100.0
                    } else {
                        1.0
                    }
                };
                let (old, part) = self.old_theme;
                let alpha = glass(old) + (glass(self.theme) - glass(old)) * part;
                self.brush.SetColor(&with_alpha(self.tone(0), alpha));
            }
            self.fill_notch(shape, &self.brush);
            self.fill_notch(shape, &glass.sheen);
        } else {
            self.fill_card(
                [left, 0.0, right, height],
                radius,
                self.contrast.map_or(0, |c| c.background),
                1.0,
            );
            if shoulder > 0.0 {
                // SAFETY: Drawing is active and the brush is owned by the same target.
                unsafe {
                    self.target
                        .FillRectangle(&rect([left, 0.0, right, radius]), &self.brush);
                }
                self.shoulder(left - shoulder, shoulder, shoulder);
                self.shoulder(right + shoulder, -shoulder, shoulder);
            }
        }
    }

    fn edge_of(&self, shape: NotchShape, dashboard: Option<&crate::dashboard::Dashboard>) {
        if self.contrast.is_some()
            || dashboard.is_none_or(|dashboard| dashboard.config.display.outline)
        {
            let ink = match (self.contrast, &self.glass) {
                (Some(c), _) => color(c.text),
                (None, Some(_)) => with_alpha(WHITE, 0.16),
                (None, None) => color(self.tone(NOTCH_OUTLINE)),
            };
            // SAFETY: Drawing is active and the brush is owned by the same target.
            unsafe { self.brush.SetColor(&ink) };
            self.outline_notch(shape, &self.brush);
            if let Some(glass) = &self.glass {
                self.outline_notch(shape, &glass.edge);
            }
        }
    }

    pub fn draw(&mut self, view: View<'_>) -> Result<()> {
        let scale = 96.0 / view.dpi as f32;
        let NotchShape {
            left,
            right,
            height,
            shoulder,
            ..
        } = view.shape;
        let settled = !view.moving
            && view
                .dashboard
                .map_or(view.rotation.is_none(), |d| !d.transitioning());
        self.spinner.begin(view.now, view.animate, settled);
        let theme = view
            .dashboard
            .map_or(Theme::Black, |d| Theme::from_name(&d.config.display.theme));
        if self.theme != theme {
            // Its bars were painted in the old colors.
            self.hide_ring()?;
            self.theme = theme;
        }
        self.old_theme = (theme, 1.0);
        self.tint = view
            .dashboard
            .map_or(ACCENT, |d| d.config.display.accent_color());
        if let Some(d) = view.dashboard {
            let part = d.fx.colors(view.now);
            if part < 1.0 {
                self.old_theme = (d.worn.0, part);
                self.tint = live::mix(d.worn.1, self.tint, part);
            }
        }
        self.follow_glass(&view);
        self.trace_notch(view.shape);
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
            self.target.SetDpi(view.dpi as f32, view.dpi as f32);
            self.target.BeginDraw();
            self.target.Clear(None);
        }
        self.body_of(view.shape, view.dashboard);
        // SAFETY: Clip only the content; the anti-aliased contour extends past these bounds.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([left - shoulder, 0.0, right + shoulder, height]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        // The shape grows from its center, so the content must not follow its left edge.
        self.shift_content(view.content_left as f32 * scale);
        if let Some(d) = view.dashboard {
            self.live(&view, d);
        } else {
            match (view.mode, view.claude) {
                (NotchMode::Compact, _) => {
                    let center = (right - left) / 2.0;
                    let width = right - left;
                    if let Some(snapshot) = view.claude {
                        self.text([12.0, 7.0, 104.0, 28.0], &view.clock.date, MUTED, false);
                        self.centered_text(
                            [center - 40.0, 7.0, center + 40.0, 28.0],
                            &view.clock.time,
                            WHITE,
                            true,
                        );
                        let bounds = [center + 50.0, 7.0, width - 12.0, 28.0];
                        if let Some(row) = snapshot.compact {
                            let (label, color) = claude_status(row);
                            self.text(
                                bounds,
                                &format!("Claude #{} · {label}", row.number),
                                color,
                                false,
                            );
                        } else {
                            self.text(bounds, "Waiting for Claude events", MUTED, false);
                        }
                    } else if view.demo_active {
                        self.card([10.0, 5.0, 32.0, 27.0], 5.0, MUSIC);
                        self.text([42.0, 7.0, 169.0, 28.0], "Midnight Signal", WHITE, false);
                        self.text([176.0, 7.0, 244.0, 28.0], &view.clock.time, MUTED, false);
                        self.compact_cards(&view);
                    } else {
                        self.text([12.0, 7.0, 104.0, 28.0], &view.clock.date, MUTED, false);
                        self.centered_text(
                            [center - 40.0, 7.0, center + 40.0, 28.0],
                            &view.clock.time,
                            WHITE,
                            true,
                        );
                        self.text(
                            [center + 50.0, 7.0, width - 12.0, 28.0],
                            "No active sessions",
                            MUTED,
                            false,
                        );
                    }
                }
                (NotchMode::CompactIdle, _) => {
                    self.text([8.0, 7.0, 84.0, 28.0], &view.clock.date, MUTED, false);
                    let center = (right - left) / 2.0;
                    self.centered_text(
                        [center - 40.0, 7.0, center + 40.0, 28.0],
                        &view.clock.time,
                        WHITE,
                        true,
                    );
                }
                (NotchMode::CompactMinimal, _) => {
                    let center = (right - left) / 2.0;
                    self.centered_text(
                        [center - 40.0, 7.0, center + 40.0, 28.0],
                        &view.clock.time,
                        WHITE,
                        true,
                    );
                }
                (NotchMode::Notice, snapshot) => self.draw_notice(&view, snapshot),
                (_, _) => self.panel(&view),
            }
        }
        if view.dashboard.is_none() {
            if let Some(position) = view.activity() {
                let (center, radius) = position.place();
                self.ring(center, radius, ACCENT, true);
            } else if view.mode.is_panel() {
                self.ring([202.0, 25.0], 7.0, ACCENT, false);
            }
        }
        self.shift_content(0.0);
        // SAFETY: Match the content clip in this draw batch before stroking the contour.
        unsafe { self.target.PopAxisAlignedClip() };
        self.edge_of(view.shape, view.dashboard);
        // SAFETY: Finish this thread's draw batch before presenting its buffer.
        unsafe { self.target.EndDraw(None, None)? };
        // Sprites and painted copies share one phase. Overlap them for a moment rather than
        // leave a gap when the view settles or starts to move.
        if settled {
            self.sync_sprites()?;
        }
        // SAFETY: Presents this thread's finished back buffer.
        unsafe { self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()? };
        if settled { Ok(()) } else { self.hide_ring() }
    }

    fn draw_notice(&self, view: &View<'_>, snapshot: Option<ClaudeSnapshot>) {
        use std::{borrow::Cow, fmt::Write as _};

        self.draw_ring_with_style(34.0, 36.0, 12.0 / 5.5, ACCENT, 0x414145, 2.76);
        let (headline, subtitle, action) = if let Some(snapshot) = snapshot {
            if let Some(row) = snapshot.compact {
                let headline = if row.tool == Some(ClaudeTool::AskUserQuestion) {
                    "Claude needs an answer"
                } else {
                    "Claude needs permission"
                };
                let mut subtitle = format!("Claude #{}", row.number);
                if let Some(tool) = row.tool {
                    let _ = write!(subtitle, " · {}", request_label(Some(tool)));
                }
                if snapshot.waiting > 1 && subtitle.chars().count() <= 27 {
                    let _ = write!(subtitle, " · {} waiting", snapshot.waiting);
                }
                (
                    Cow::Borrowed(headline),
                    Cow::Owned(subtitle),
                    "Review in Claude",
                )
            } else {
                (
                    Cow::Borrowed("Claude needs you"),
                    Cow::Borrowed("Session details unavailable"),
                    "Review in Claude",
                )
            }
        } else if let Some(session) = view.sessions.priority() {
            (
                Cow::Owned(format!("Demo · {} needs you", name(session))),
                Cow::Borrowed("Synthetic demo request"),
                "View demo",
            )
        } else {
            (
                Cow::Borrowed("Demo notice"),
                Cow::Borrowed("No pending demo request"),
                "View demo",
            )
        };

        self.draw_text_with_format(
            [60.0, 12.0, 315.0, 34.0],
            &headline,
            self.ink(WHITE),
            &self.notice_heading,
            1.0,
        );
        self.draw_text_with_format(
            [60.0, 34.0, 315.0, 56.0],
            &subtitle,
            self.ink(MUTED),
            &self.notice_subtitle,
            1.0,
        );
        self.draw_text_with_format(
            [325.0, 21.0, 460.0, 51.0],
            action,
            self.ink(ACCENT),
            &self.notice_action,
            1.0,
        );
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

    fn compact_cards(&self, view: &View<'_>) {
        let rotation = view.rotation;
        if self.contrast.is_none() {
            self.fill_card([254.0, 9.0, 422.0, 30.0], 7.0, SURFACE, 0.52);
            self.fill_card([250.0, 6.0, 426.0, 28.0], 7.0, SURFACE, 0.78);
        }
        let frame = card_frame(rotation.map_or(CARD_TRANSITION_MS, |(_, ms)| ms));
        let session = rotation
            .filter(|_| !frame.incoming)
            .map_or(view.sessions.front(), |(from, _)| from);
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
            DemoSession::Claude => view.demo_limits.compact(),
            DemoSession::Antigravity => "Antigravity · BG",
        };
        let index = ["1/3", "2/3", "3/3"][session.position() - 1];
        self.text_alpha(
            [273.0, 6.0 + y, 399.0, 26.0 + y],
            label,
            if session == DemoSession::Claude && view.demo_limits == DemoLimits::Offline {
                MUTED
            } else {
                agent_color(session)
            },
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
        let footer_top = panel_footer_top(view.mode);
        let priority = view.sessions.priority();
        let total = view.claude.map_or_else(
            || {
                if view.demo_active {
                    DEMO_SESSIONS.len()
                } else {
                    0
                }
            },
            |snapshot| snapshot.total,
        );
        let overflow = view.claude.is_some_and(|snapshot| snapshot.overflow);
        let heading = match page {
            Page::Agents => format!("Agents · {total}{}", if overflow { "+" } else { "" }).into(),
            _ => std::borrow::Cow::Borrowed("Music"),
        };
        self.text([18.0, 14.0, 192.0, 44.0], &heading, WHITE, true);
        self.text([217.0, 17.0, 299.0, 39.0], &clock.date, MUTED, false);
        self.text([301.0, 17.0, 402.0, 39.0], &clock.time, WHITE, false);
        if !view.empty_preview {
            self.text(
                [402.0, 17.0, 522.0, 39.0],
                if overflow {
                    "Check host"
                } else if view.claude.is_some() {
                    "Claude test"
                } else if view.demo_pipe_online {
                    "Demo data"
                } else {
                    "Demo offline"
                },
                MUTED,
                false,
            );
        }

        if view.demo_active {
            // A static glyph indicates the demo track, not a live level meter.
            self.card(
                AUDIO_BUTTON,
                9.0,
                if page == Page::Music { SURFACE } else { CARD },
            );
            let [left, top, _, _] = AUDIO_BUTTON;
            for (index, half) in [3.5, 7.0, 5.0, 8.5, 3.5].into_iter().enumerate() {
                let x = left + 7.0 + index as f32 * 4.0;
                let y = top + 16.0;
                self.card([x, y - half, x + 2.0, y + half], 1.0, MUSIC);
            }
        }

        if let Some(snapshot) = view.claude.filter(|s| s.waiting > 0) {
            self.card(NOTICE_BANNER, 9.0, CARD);
            self.text(
                [30.0, 60.0, 510.0, 82.0],
                &format!("{} · {}", attention(&snapshot), review_label(&snapshot)),
                ACCENT,
                false,
            );
        } else if let Some(session) = priority {
            self.card(NOTICE_BANNER, 9.0, CARD);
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
                    if priority.is_some() {
                        self.card([18.0, 100.0, 522.0, 244.0], 12.0, CARD);
                        self.text(
                            [32.0, 113.0, 506.0, 143.0],
                            "No active sessions",
                            MUTED,
                            false,
                        );
                    } else {
                        self.empty_state(Page::Agents, 0.0);
                    }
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
                let list_only = view.list_only && priority.is_none();
                let stacked = priority.is_none() && !list_only;
                if list_only {
                    self.text([30.0, 60.0, 510.0, 82.0], "Choose a session", MUTED, false);
                }
                if stacked {
                    for (bounds, fill) in
                        DEMO_REAR_BOUNDS.into_iter().zip([0x454549, 0x313134]).rev()
                    {
                        if self.contrast.is_some() {
                            self.card(bounds, 15.0, SURFACE);
                        } else {
                            self.fill_card(bounds, 15.0, fill, 1.0);
                        }
                    }
                }
                for session in DEMO_SESSIONS {
                    let bounds = demo_row_bounds(view.sessions, list_only, session);
                    let selected = !list_only && front == session;
                    if stacked && selected {
                        self.demo_front(view, session, bounds);
                    } else {
                        self.demo_row(view, session, bounds, selected);
                    }
                    self.demo_controls(view, session, bounds, selected);
                }
            }
            (Page::Agents, None) if priority.is_some() => {
                self.card([18.0, 100.0, 522.0, 244.0], 12.0, CARD);
                self.text(
                    [32.0, 113.0, 506.0, 143.0],
                    "No active sessions",
                    MUTED,
                    false,
                );
            }
            (Page::Agents, None) => self.empty_state(Page::Agents, 0.0),
            // The demo only has Agents and Music.
            (_, _) if !view.demo_active => {
                let offset = if view.mode == NotchMode::Expanded
                    && (priority.is_some()
                        || view.claude.is_some_and(|snapshot| snapshot.waiting > 0))
                {
                    40.0
                } else {
                    0.0
                };
                self.empty_state(Page::Music, offset);
            }
            (_, _) => {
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
        }
        let [(_, _, left, _), (_, _, _, right)] = PANEL_TABS;
        self.card([left, footer_top, right, footer_top + 36.0], 18.0, CARD);
        for (tab, label, left, right) in PANEL_TABS {
            let accent = if tab == Page::Agents { ACCENT } else { MUSIC };
            let ink = if page == tab {
                self.contrast.map_or(accent, |c| c.selected_text)
            } else {
                self.ink(MUTED)
            };
            let label_bounds = [left + 36.0, footer_top + 7.0, right, footer_top + 29.0];
            if page == tab {
                self.selected_button(
                    [left + 3.0, footer_top + 3.0, right - 3.0, footer_top + 33.0],
                    15.0,
                    label,
                    label_bounds,
                    (SURFACE, accent),
                );
            } else {
                self.text(label_bounds, label, MUTED, false);
            }
            self.page_icon(tab, left + 14.0, footer_top + 11.0, ink);
        }
        if let Some(snapshot) = view.claude {
            if page == Page::Agents && snapshot.last_page() > 0 {
                for (left, text, enabled) in [
                    (PREV_LEFT, "Prev", snapshot.page > 0),
                    (NEXT_LEFT, "Next", snapshot.page < snapshot.last_page()),
                ] {
                    if enabled {
                        self.card(
                            [left, footer_top, left + PAGE_BUTTON, footer_top + 32.0],
                            8.0,
                            SURFACE,
                        );
                    }
                    self.text(
                        [
                            left + 10.0,
                            footer_top + 7.0,
                            left + PAGE_BUTTON,
                            footer_top + 29.0,
                        ],
                        text,
                        if enabled { WHITE } else { MUTED },
                        false,
                    );
                }
                let first = snapshot.first_index();
                let last = (first + snapshot.rows.len()).min(snapshot.total);
                self.text(
                    [366.0, footer_top + 7.0, 435.0, footer_top + 29.0],
                    &format!("{}–{last} of {}", first + 1, snapshot.total),
                    MUTED,
                    false,
                );
            } else if page == Page::Agents && snapshot.overflow {
                self.text(
                    [
                        TEST_LIMITS_X.start,
                        footer_top + 7.0,
                        TEST_NOTICE_X.end,
                        footer_top + 29.0,
                    ],
                    "Session limit · Check host",
                    ACCENT,
                    false,
                );
            }
        } else if view.empty_preview {
            self.text(
                [
                    TEST_LIMITS_X.start,
                    footer_top + 7.0,
                    TEST_NOTICE_X.end,
                    footer_top + 29.0,
                ],
                "Demo offline",
                MUTED,
                false,
            );
        } else {
            if page == Page::Agents && view.demo_active {
                self.text(
                    [
                        TEST_LIMITS_X.start,
                        footer_top + 7.0,
                        TEST_LIMITS_X.end,
                        footer_top + 29.0,
                    ],
                    "Test limits",
                    ACCENT,
                    false,
                );
            }
            self.text(
                [
                    TEST_NOTICE_X.start,
                    footer_top + 7.0,
                    TEST_NOTICE_X.end,
                    footer_top + 29.0,
                ],
                if priority.is_some() {
                    "Clear notice"
                } else {
                    "Test notice"
                },
                ACCENT,
                false,
            );
        }
        self.text(
            [
                EXIT_PREVIEW_X.start,
                footer_top + 7.0,
                EXIT_PREVIEW_X.end,
                footer_top + 29.0,
            ],
            "Exit preview",
            MUTED,
            false,
        );
    }

    fn demo_front(&self, view: &View<'_>, session: DemoSession, bounds: [f32; 4]) {
        self.card(bounds, 15.0, CARD);
        self.card([31.0, 71.0, 73.0, 113.0], 21.0, SURFACE);
        self.page_icon(Page::Agents, 44.0, 85.0, self.ink(agent_color(session)));
        self.text([86.0, 64.0, 330.0, 89.0], name(session), WHITE, true);
        if session == DemoSession::Claude {
            let (meters, hint) = view.demo_limits.details();
            self.text(
                [86.0, 90.0, 330.0, 108.0],
                &format!("Demo · Working · {meters}"),
                MUTED,
                false,
            );
            if let Some(hint) = hint {
                self.text([86.0, 110.0, 330.0, 130.0], hint, MUTED, false);
            }
        } else {
            let status = if session == DemoSession::Antigravity {
                "Background"
            } else {
                "Working"
            };
            self.text(
                [86.0, 94.0, 330.0, 117.0],
                &format!("Demo · Session {:02} · {status}", session.position()),
                MUTED,
                false,
            );
        }
    }

    fn demo_row(&self, view: &View<'_>, session: DemoSession, bounds: [f32; 4], selected: bool) {
        let [_, y, _, bottom] = bounds;
        self.card(bounds, 10.0, if selected { SURFACE } else { CARD });
        if selected {
            self.card(
                [18.0, y + 10.0, 21.0, bottom - 10.0],
                1.5,
                agent_color(session),
            );
        }
        let waiting = view.sessions.is_waiting(session);
        let limits = (session == DemoSession::Claude).then(|| view.demo_limits.details());
        let hint = limits.and_then(|(_, hint)| hint);
        let top = y + if hint.is_some() { 2.0 } else { 11.0 };
        self.draw_ring_with_style(
            35.0,
            (y + bottom) / 2.0,
            7.0 / 5.5,
            if waiting {
                ACCENT
            } else {
                agent_color(session)
            },
            0x414145,
            2.0,
        );
        self.text([55.0, top, 130.0, top + 20.0], name(session), WHITE, false);
        let status = if waiting {
            "Needs you"
        } else if session == DemoSession::Antigravity {
            "Background"
        } else {
            "Working"
        };
        if limits.is_some() {
            self.text(
                [130.0, top, 214.0, top + 20.0],
                status,
                if waiting { ACCENT } else { MUTED },
                false,
            );
        } else {
            self.text(
                [130.0, top, 214.0, top + 20.0],
                &format!("Session {:02}", session.position()),
                MUTED,
                false,
            );
            self.text(
                [215.0, top, 342.0, top + 20.0],
                status,
                if waiting { ACCENT } else { MUTED },
                false,
            );
        }
        if let Some((meters, _)) = limits {
            self.text([215.0, top, 342.0, top + 20.0], meters, MUTED, false);
        }
        if let Some(hint) = hint {
            self.text([55.0, y + 21.0, 342.0, y + 41.0], hint, MUTED, false);
        }
    }

    fn demo_controls(
        &self,
        view: &View<'_>,
        session: DemoSession,
        bounds: [f32; 4],
        selected: bool,
    ) {
        let waiting = view.sessions.is_waiting(session);
        let pinned = view.sessions.pinned() == Some(session);
        let fill = if selected && view.sessions.priority().is_some() {
            CARD
        } else {
            SURFACE
        };
        let pin = demo_control_bounds(bounds, PIN_LEFT, PIN_RIGHT);
        let request = demo_control_bounds(bounds, REQUEST_LEFT, REQUEST_RIGHT);
        if pinned {
            self.selected_button(
                pin,
                6.0,
                "Unpin",
                [PIN_LEFT + 16.0, pin[1] + 5.0, PIN_RIGHT, pin[3] - 5.0],
                (agent_color(session), 0),
            );
        } else {
            self.card(pin, 6.0, fill);
            self.text(
                [PIN_LEFT + 24.0, pin[1] + 5.0, PIN_RIGHT, pin[3] - 5.0],
                "Pin",
                WHITE,
                false,
            );
        }
        self.card(request, 6.0, fill);
        self.text(
            [
                REQUEST_LEFT + 15.0,
                request[1] + 5.0,
                REQUEST_RIGHT,
                request[3] - 5.0,
            ],
            if waiting { "Clear" } else { "Request" },
            WHITE,
            false,
        );
    }

    fn page_icon(&self, page: Page, x: f32, y: f32, ink: u32) {
        let point = |dx, dy| {
            let mut p = D2D1_ELLIPSE::default().point;
            p.X = x + dx;
            p.Y = y + dy;
            p
        };
        let stroke = 1.4;
        // SAFETY: The icon geometry and target-owned brush stay live for this draw batch.
        unsafe {
            self.brush.SetColor(&color(ink));
            let line = |a, b| self.target.DrawLine(a, b, &self.brush, stroke, None);
            match page {
                Page::Agents => {
                    let outline = D2D1_ROUNDED_RECT {
                        rect: rect([x, y + 1.5, x + 16.0, y + 12.5]),
                        radiusX: 2.0,
                        radiusY: 2.0,
                    };
                    self.target
                        .DrawRoundedRectangle(&outline, &self.brush, stroke, None);
                    line(point(4.0, 5.0), point(6.5, 7.0));
                    line(point(6.5, 7.0), point(4.0, 9.0));
                    line(point(9.0, 9.0), point(12.0, 9.0));
                }
                _ => {
                    let head = D2D1_ELLIPSE {
                        point: point(5.5, 11.0),
                        radiusX: 3.0,
                        radiusY: 2.1,
                    };
                    self.target.DrawEllipse(&head, &self.brush, stroke, None);
                    line(point(8.5, 11.0), point(8.5, 1.0));
                    line(point(8.5, 1.0), point(13.5, 4.5));
                }
            }
        }
    }

    fn empty_state(&self, page: Page, offset: f32) {
        let (title, hint) = match page {
            Page::Agents => {
                self.draw_ring_with_style(270.0, 83.0, 2.7, MUTED, 0x414145, 3.45);
                (
                    "No active sessions",
                    "Activity appears when a connected agent starts work.",
                )
            }
            _ => {
                self.card([252.0, 65.0 + offset, 288.0, 101.0 + offset], 18.0, CARD);
                self.page_icon(Page::Music, 262.0, 76.0 + offset, self.ink(MUTED));
                (
                    "Nothing playing",
                    "Media playback is not connected in this preview.",
                )
            }
        };
        self.centered_text(
            [18.0, 111.0 + offset, 522.0, 136.0 + offset],
            title,
            WHITE,
            true,
        );
        self.centered_text(
            [18.0, 137.0 + offset, 522.0, 162.0 + offset],
            hint,
            MUTED,
            false,
        );
    }

    fn selected_button(
        &self,
        bounds: [f32; 4],
        radius: f32,
        label: &str,
        label_bounds: [f32; 4],
        colors: (u32, u32),
    ) {
        let (fill, text) = self
            .contrast
            .map_or(colors, |c| (c.selection, c.selected_text));
        self.fill_card(bounds, radius, fill, 1.0);
        self.draw_text(label_bounds, label, text, false, 1.0);
    }

    fn card(&self, bounds: [f32; 4], radius: f32, fill: u32) {
        self.card_alpha(bounds, radius, fill, 1.0);
    }

    fn card_alpha(&self, bounds: [f32; 4], radius: f32, fill: u32, alpha: f32) {
        let card = matches!(
            fill & 0xff_ffff,
            CARD | SURFACE | 0x1c1c1e | 0x3e3e41 | 0x58585b | 0x454549 | 0x313134 | 0x24252a
        );
        let Some(c) = self.contrast else {
            self.edged_card(bounds, radius, fill, alpha, card);
            return;
        };
        match fill & 0xff_ffff {
            _ if card => {
                self.fill_card(bounds, radius, c.background, alpha);
                let outline = D2D1_ROUNDED_RECT {
                    rect: rect(bounds),
                    radiusX: radius,
                    radiusY: radius,
                };
                // SAFETY: This draw batch owns the context, brush and stack geometry.
                unsafe {
                    self.brush.SetColor(&with_alpha(c.text, alpha));
                    self.target
                        .DrawRoundedRectangle(&outline, &self.brush, 1.0, None);
                }
            }
            0x762544 => self.fill_card(bounds, radius, c.background, alpha),
            _ => self.fill_card(bounds, radius, c.text, alpha),
        }
    }

    /// A card with the corners and the edge of the theme. Small parts such as sliders and
    /// dividers stay as they are, and so do pictures.
    fn edged_card(&self, bounds: [f32; 4], radius: f32, fill: u32, alpha: f32, card: bool) {
        let [l, t, r, b] = bounds;
        let edge = self.theme.edge();
        if edge == Edge::Soft || r - l < LEAST_EDGE || b - t < LEAST_EDGE {
            return self.fill_card(bounds, radius, fill, alpha);
        }
        if !card {
            return self.fill_card(bounds, radius.min(EDGE_RADIUS), fill, alpha);
        }
        // While the colors change, the edge comes in with the new ones.
        let shown = alpha * self.old_theme.1;
        match edge {
            Edge::Soft => {}
            Edge::Block => {
                // The shadow lies within the bounds, so it never covers the next card.
                let drop = if b - t < 40.0 { 2.0 } else { 3.0 };
                let shadow = [l + drop, t + drop, r, b];
                self.fill_card(shadow, EDGE_RADIUS, WHITE, shown);
                let face = [l, t, r - drop, b - drop];
                self.fill_card(face, EDGE_RADIUS, WHITE, shown);
                let inside = [l + 1.5, t + 1.5, r - drop - 1.5, b - drop - 1.5];
                self.fill_card(inside, EDGE_RADIUS - 1.0, fill, alpha);
                // Loud colors instead of greys: paper for cards, yellow for what stands out.
                let loud = if fill & 0xff_ffff == SURFACE {
                    0xffd84d
                } else {
                    0xffffff
                };
                self.fill_card(inside, EDGE_RADIUS - 1.0, loud | SOLID, shown);
            }
            Edge::Line => {
                self.fill_card(bounds, 0.0, fill, alpha);
                self.frame(bounds, 1.0, [WHITE, WHITE], 0.45 * shown);
            }
            Edge::Bevel => {
                self.fill_card(bounds, 0.0, fill, alpha);
                self.frame(bounds, 1.5, [0xffffff | SOLID, 0x6f6b64 | SOLID], shown);
            }
        }
    }

    /// Four straight lines inside of the bounds: top and left, then bottom and right.
    fn frame(&self, [l, t, r, b]: [f32; 4], width: f32, inks: [u32; 2], alpha: f32) {
        for (bounds, ink) in [
            ([l, t, r, t + width], inks[0]),
            ([l, t + width, l + width, b - width], inks[0]),
            ([l, b - width, r, b], inks[1]),
            ([r - width, t + width, r, b - width], inks[1]),
        ] {
            self.fill_card(bounds, 0.0, ink, alpha);
        }
    }

    fn fill_card(&self, bounds: [f32; 4], radius: f32, fill: u32, alpha: f32) {
        let rounded = D2D1_ROUNDED_RECT {
            rect: rect(bounds),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: All data and the target-owned brush remain valid during this draw call.
        unsafe {
            self.brush.SetColor(&self.paint(fill, alpha));
            self.target.FillRoundedRectangle(&rounded, &self.brush);
        }
    }

    fn text(&self, bounds: [f32; 4], text: &str, fill: u32, heading: bool) {
        self.text_alpha(bounds, text, fill, heading, 1.0);
    }
    fn centered_text(&self, bounds: [f32; 4], text: &str, fill: u32, heading: bool) {
        let format = if heading {
            &self.centered_heading
        } else {
            &self.centered_body
        };
        self.draw_text_with_format(bounds, text, self.ink(fill), format, 1.0);
    }

    fn text_alpha(&self, bounds: [f32; 4], text: &str, fill: u32, heading: bool, alpha: f32) {
        self.draw_text(bounds, text, self.ink(fill), heading, alpha);
    }

    fn draw_text(&self, bounds: [f32; 4], text: &str, fill: u32, heading: bool, alpha: f32) {
        if alpha == 0.0 {
            return;
        }
        let format = if heading { &self.heading } else { &self.body };
        self.draw_text_with_format(bounds, text, fill, format, alpha);
    }

    fn draw_text_with_format(
        &self,
        bounds: [f32; 4],
        text: &str,
        fill: u32,
        format: &IDWriteTextFormat,
        alpha: f32,
    ) {
        if alpha == 0.0 {
            return;
        }
        let text: Vec<_> = text.encode_utf16().collect();
        // SAFETY: The UTF-16 slice, format and target-owned brush live through DrawText.
        unsafe {
            self.brush.SetColor(&with_alpha(self.tone(fill), alpha));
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

fn right_centered_label_format(
    factory: &IDWriteFactory,
    fonts: &IDWriteFontCollection2,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<IDWriteTextFormat> {
    let format = label_format(factory, fonts, size, weight)?;
    // SAFETY: The format is a live object created by this DirectWrite factory.
    unsafe {
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    }
    Ok(format)
}

fn centered_label_format(
    factory: &IDWriteFactory,
    fonts: &IDWriteFontCollection2,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<IDWriteTextFormat> {
    let format = label_format(factory, fonts, size, weight)?;
    // SAFETY: The format is a live object created by this DirectWrite factory.
    unsafe {
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    }
    Ok(format)
}

fn label_format(
    factory: &IDWriteFactory,
    fonts: &IDWriteFontCollection2,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
) -> Result<IDWriteTextFormat> {
    // SAFETY: Factory and format remain live, and all strings and trimming
    // options are valid for the calls. The format retains the trimming sign.
    unsafe {
        let format = factory.CreateTextFormat(
            w!("Geist"),
            fonts,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-US"),
        )?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let sign = factory.CreateEllipsisTrimmingSign(&format)?;
        format.SetTrimming(
            &DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                ..Default::default()
            },
            &sign,
        )?;
        Ok(format)
    }
}

#[cfg(test)]
#[test]
fn long_labels_trim_without_wrapping_and_short_labels_fit() -> Result<()> {
    // SAFETY: The factory creates both the formats and layouts. Each UTF-16
    // input and writable metrics buffer remain live for their respective calls.
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let own = r#type::Type::new()?;
        for (size, weight, width, height) in [
            (13.0, DWRITE_FONT_WEIGHT_NORMAL, 127.0, 21.0),
            (20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, 386.0, 30.0),
        ] {
            let format = label_format(&factory, &own.fonts, size, weight)?;
            for (label, trimmed) in [
                ("Midnight Signal", false),
                (
                    "Midnight Signal from the far side of the city — café, dawn, and the long way home",
                    true,
                ),
            ] {
                let wide: Vec<_> = label.encode_utf16().collect();
                let layout = factory.CreateTextLayout(&wide, &format, width, height)?;
                let mut line = [DWRITE_LINE_METRICS::default()];
                let mut count = 0;
                layout.GetLineMetrics(Some(&mut line), &mut count)?;
                assert_eq!(count, 1, "{label} at {size} DIP");
                assert_eq!(
                    line[0].isTrimmed.as_bool(),
                    trimmed,
                    "{label} at {size} DIP"
                );
            }
        }
    }
    Ok(())
}

fn claude_status(row: zenlid_core::ClaudeRow) -> (std::borrow::Cow<'static, str>, u32) {
    let (label, color) = claude_state(row);
    let text = match elapsed(row) {
        Some(time) => format!("{label} · {time}").into(),
        None => label.into(),
    };
    (text, color)
}

fn elapsed(row: zenlid_core::ClaudeRow) -> Option<String> {
    row.elapsed_seconds
        .map(|seconds| format!("{}m {:02}s", seconds / 60, seconds % 60))
}

fn claude_state(row: zenlid_core::ClaudeRow) -> (&'static str, u32) {
    match row.status {
        ClaudeStatus::Working => ("Working", WHITE),
        ClaudeStatus::Waiting => (request_label(row.tool), ACCENT),
        ClaudeStatus::Done => ("Done", 0x5fd38a),
        ClaudeStatus::Failed => ("Failed", 0xff5a4f),
        ClaudeStatus::Idle => ("Idle", MUTED),
    }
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

const PREV_LEFT: f32 = 18.0;
const NEXT_LEFT: f32 = 72.0;
const PAGE_BUTTON: f32 = 48.0;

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

fn demo_row_bounds(sessions: DemoSessions, list_only: bool, session: DemoSession) -> [f32; 4] {
    if !list_only && sessions.priority().is_none() {
        let front = sessions.front();
        if session == front {
            return DEMO_FRONT_BOUNDS;
        }
        let index = DEMO_SESSIONS
            .into_iter()
            .filter(|candidate| *candidate != front)
            .position(|candidate| candidate == session)
            .unwrap_or(1);
        let top = DEMO_SECONDARY_TOPS[index];
        return [18.0, top, 522.0, top + 42.0];
    }
    let top = row_top(session);
    [18.0, top, 522.0, top + SESSION_HEIGHT]
}

fn demo_control_bounds(row: [f32; 4], left: f32, right: f32) -> [f32; 4] {
    let center = (row[1] + row[3]) / 2.0;
    [
        left,
        center - DEMO_CONTROL_HEIGHT / 2.0,
        right,
        center + DEMO_CONTROL_HEIGHT / 2.0,
    ]
}

pub fn over_audio_button(x: f32, y: f32) -> bool {
    contains(AUDIO_BUTTON, x, y)
}

pub fn over_notice_banner(x: f32, y: f32) -> bool {
    contains(NOTICE_BANNER, x, y)
}

fn contains([left, top, right, bottom]: [f32; 4], x: f32, y: f32) -> bool {
    (left..right).contains(&x) && (top..bottom).contains(&y)
}

pub fn over_demo_rows(x: f32, y: f32) -> bool {
    (18.0..522.0).contains(&x)
        && (SESSION_TOP..SESSION_TOP + 2.0 * SESSION_STEP + SESSION_HEIGHT).contains(&y)
}

pub(crate) fn over_demo_panel_rows(
    sessions: DemoSessions,
    list_only: bool,
    x: f32,
    y: f32,
) -> bool {
    DEMO_SESSIONS
        .into_iter()
        .any(|session| contains(demo_row_bounds(sessions, list_only, session), x, y))
}

pub(crate) fn demo_action_at(
    sessions: DemoSessions,
    list_only: bool,
    x: f32,
    y: f32,
) -> Option<(DemoSession, DemoAction)> {
    let session = DEMO_SESSIONS
        .into_iter()
        .find(|session| contains(demo_row_bounds(sessions, list_only, *session), x, y))?;
    let row = demo_row_bounds(sessions, list_only, session);
    let action = if contains(demo_control_bounds(row, PIN_LEFT, PIN_RIGHT), x, y) {
        DemoAction::TogglePin
    } else if contains(demo_control_bounds(row, REQUEST_LEFT, REQUEST_RIGHT), x, y) {
        DemoAction::ToggleRequest
    } else if (18.0..PIN_LEFT).contains(&x) {
        DemoAction::Select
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

pub(crate) const PANEL_TABS: [(Page, &str, f32, f32); 2] = [
    (Page::Agents, "Agents", 182.0, 270.0),
    (Page::Music, "Music", 270.0, 358.0),
];

pub(crate) fn panel_footer_top(mode: NotchMode) -> f32 {
    match mode {
        NotchMode::ExpandedEmpty => 184.0,
        NotchMode::Panel(height) => f32::from(height) - 50.0,
        _ => 257.0,
    }
}

/// Fixed window and buffer size, with room for the spring to overshoot.
pub fn canvas_size(dpi: u32) -> (i32, i32) {
    // The closed notch can be wider than the panel, and the panel is taller.
    let (width, ..) = notch_dimensions(NotchMode::Fitted(MAX_CLOSED_WIDTH), dpi);
    let (_, height, margin) = notch_dimensions(NotchMode::Panel(MAX_PANEL_HEIGHT), dpi);
    let shoulder = (SHOULDER * f64::from(dpi) / 96.0).round() as i32;
    (width + margin + 2 * shoulder, height + margin)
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

/// How bright a color without a hue is, from 0 to 255. Greys may be slightly blue.
fn grey(rgb: u32) -> Option<u32> {
    let [_, r, g, b] = rgb.to_be_bytes().map(u32::from);
    (r.max(g).max(b) - r.min(g).min(b) <= 12).then_some(g)
}

fn with_alpha(rgb: u32, alpha: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        a: alpha,
        ..color(rgb)
    }
}
