//! Frosted glass: the blurred desktop behind the notch.
//!
//! The compositor blurs whatever lies behind the window, below everything that Direct2D draws.
//! It needs no frame from this process, and it goes on while the window is inactive, which the
//! notch always is.

use super::*;
use std::{cell::Cell, ffi::c_void, ptr::null_mut};
use windows::{
    Graphics::{IGeometrySource2D, IGeometrySource2D_Vtbl},
    System::{DispatcherQueue, DispatcherQueueController},
    UI::{
        Composition::{
            CompositionGeometricClip, CompositionPath, Compositor, Desktop::DesktopWindowTarget,
            RectangleClip, SpriteVisual,
        },
        ViewManagement::UISettings,
    },
    Win32::{
        Foundation::{E_NOINTERFACE, E_POINTER, S_OK},
        Graphics::Dwm::{DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute},
        System::WinRT::{
            Composition::ICompositorDesktopInterop,
            CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions,
            Graphics::Direct2D::{IGeometrySource2DInterop, IGeometrySource2DInterop_Vtbl},
        },
    },
    core::{BOOL, GUID, HRESULT, IInspectable, IInspectable_Vtbl, IUnknown, IUnknown_Vtbl},
};

/// Light on the glass: position from top to bottom, and the strength of the white.
const SHEEN: [(f32, f32); 3] = [(0.0, 0.10), (0.55, 0.02), (1.0, 0.05)];
/// The edge catches the light where the notch ends.
const EDGE: [(f32, f32); 3] = [(0.0, 0.04), (0.6, 0.14), (1.0, 0.55)];

/// Whether "Transparency effects" is on in Windows.
pub(super) fn effects_enabled() -> bool {
    UISettings::new().is_ok_and(|settings| settings.AdvancedEffectsEnabled().unwrap_or(false))
}

pub(super) struct Glass {
    hwnd: HWND,
    compositor: Compositor,
    target: DesktopWindowTarget,
    body: RectangleClip,
    /// The left and the right shoulder.
    shoulders: [CompositionGeometricClip; 2],
    placed: Cell<Option<(NotchShape, u32)>>,
    pub(super) sheen: ID2D1LinearGradientBrush,
    pub(super) edge: ID2D1LinearGradientBrush,
    /// Last, because the compositor needs it until it is closed.
    _queue: Option<DispatcherQueueController>,
}

impl Glass {
    /// Puts the blur behind the window. It stays invisible until `place`.
    ///
    /// # Errors
    ///
    /// Fails while transparency effects are off, so that the caller draws an opaque notch.
    pub(super) fn new(hwnd: HWND, brushes: &ID2D1DeviceContext) -> Result<Self> {
        if !effects_enabled() {
            return Err(Error::new(E_FAIL, "Transparency effects are off"));
        }
        let point = |x, y| {
            let mut point = D2D1_ELLIPSE::default().point;
            point.X = x;
            point.Y = y;
            point
        };
        let sheen = gradient(brushes, SHEEN)?;
        let edge = gradient(brushes, EDGE)?;
        let queue = dispatcher_queue()?;
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        // SAFETY: This thread owns the live HWND and has a dispatcher queue. The other target
        // of this window is the topmost one, so both can exist.
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let body = compositor.CreateRectangleClip()?;
        let source = CURVE.as_source();
        // SAFETY: The source is static and answers every call without state.
        let curve = unsafe { IGeometrySource2D::from_raw_borrowed(&source) }
            .map(CompositionPath::Create)
            .ok_or_else(|| Error::new(E_FAIL, "No shoulder geometry"))??;
        let curve = compositor.CreatePathGeometryWithPath(&curve)?;
        let shoulders = [
            compositor.CreateGeometricClipWithGeometry(&curve)?,
            compositor.CreateGeometricClipWithGeometry(&curve)?,
        ];
        let root = compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(point(1.0, 1.0))?;
        let blur = compositor.CreateHostBackdropBrush()?;
        let layer = || -> Result<SpriteVisual> {
            let visual = compositor.CreateSpriteVisual()?;
            visual.SetRelativeSizeAdjustment(point(1.0, 1.0))?;
            visual.SetBrush(&blur)?;
            root.Children()?.InsertAtTop(&visual)?;
            Ok(visual)
        };
        layer()?.SetClip(&body)?;
        for clip in &shoulders {
            layer()?.SetClip(clip)?;
        }
        target.SetRoot(&root)?;
        let glass = Self {
            hwnd,
            compositor,
            target,
            body,
            shoulders,
            placed: Cell::new(None),
            sheen,
            edge,
            _queue: queue,
        };
        glass.sample_desktop(true)?;
        Ok(glass)
    }

    /// Lets the brush see what is behind the window. Without this it stays black.
    fn sample_desktop(&self, on: bool) -> Result<()> {
        let on = BOOL::from(on);
        // SAFETY: The attribute takes a BOOL, which outlives the call, for this live window.
        unsafe {
            DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_USE_HOSTBACKDROPBRUSH,
                std::ptr::from_ref(&on).cast(),
                size_of::<BOOL>() as u32,
            )
        }
    }

    /// Follows the outline of the notch. A still notch changes nothing.
    pub(super) fn place(&self, shape: NotchShape, dpi: u32) -> Result<()> {
        if self.placed.replace(Some((shape, dpi))) == Some((shape, dpi)) {
            return Ok(());
        }
        let point = |x, y| {
            let mut point = D2D1_ELLIPSE::default().point;
            point.X = x;
            point.Y = y;
            point
        };
        let scale = dpi as f32 / 96.0;
        let NotchShape {
            left,
            right,
            height,
            radius,
            shoulder,
        } = shape;
        self.body.SetLeft(left * scale)?;
        self.body.SetRight(right * scale)?;
        self.body.SetBottom(height * scale)?;
        let round = point(radius * scale, radius * scale);
        self.body.SetBottomLeftRadius(round)?;
        self.body.SetBottomRightRadius(round)?;
        // Without shoulders the notch is a pill, which floats below the edge of the screen.
        let top = if shoulder > 0.0 {
            point(0.0, 0.0)
        } else {
            round
        };
        self.body.SetTopLeftRadius(top)?;
        self.body.SetTopRightRadius(top)?;
        let shoulder = shoulder * scale;
        let [first, second] = &self.shoulders;
        first.SetOffset(point(left * scale - shoulder, 0.0))?;
        first.SetScale(point(shoulder, shoulder))?;
        second.SetOffset(point(right * scale + shoulder, 0.0))?;
        second.SetScale(point(-shoulder, shoulder))?;
        for brush in [&self.sheen, &self.edge] {
            // SAFETY: The brush is live and the renderer uses it on this thread only.
            unsafe { brush.SetEndPoint(point(0.0, height)) };
        }
        Ok(())
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        // The window can get a new target only after this one is closed.
        let _ = self.target.Close();
        let _ = self.compositor.Close();
        let _ = self.sample_desktop(false);
    }
}

/// The compositor publishes its changes through the queue of its thread, which our message
/// loop already runs.
///
/// A thread has one queue. The menu above a notch of glass uses the one of the notch, which
/// outlives it.
fn dispatcher_queue() -> Result<Option<DispatcherQueueController>> {
    if DispatcherQueue::GetForCurrentThread().is_ok() {
        return Ok(None);
    }
    let options = DispatcherQueueOptions {
        dwSize: size_of::<DispatcherQueueOptions>() as u32,
        threadType: DQTYPE_THREAD_CURRENT,
        apartmentType: DQTAT_COM_NONE,
    };
    // SAFETY: The options are complete, and this thread has no queue yet.
    unsafe { CreateDispatcherQueueController(options) }.map(Some)
}

/// White from top to bottom with the strengths of `stops`. `place` sets the lower end.
fn gradient(
    context: &ID2D1DeviceContext,
    stops: [(f32, f32); 3],
) -> Result<ID2D1LinearGradientBrush> {
    let stops = stops.map(|(position, alpha)| D2D1_GRADIENT_STOP {
        position,
        color: with_alpha(WHITE, alpha),
    });
    let target: &ID2D1RenderTarget = context;
    // SAFETY: The stops live through the call, and both objects belong to this context.
    unsafe {
        let stops =
            target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
        target.CreateLinearGradientBrush(&Default::default(), None, &stops)
    }
}

/// The curve of a shoulder in a unit square, as the compositor asks for it. It has no state, so
/// it can live forever and ignore its reference count.
#[repr(C)]
struct Curve {
    source: &'static IGeometrySource2D_Vtbl,
    interop: &'static IGeometrySource2DInterop_Vtbl,
}

const IDENTITY: IUnknown_Vtbl = IUnknown_Vtbl {
    QueryInterface: query,
    AddRef: count,
    Release: count,
};

static CURVE: Curve = Curve {
    source: &IGeometrySource2D_Vtbl {
        base__: IInspectable_Vtbl {
            base: IDENTITY,
            GetIids: no_iids,
            GetRuntimeClassName: no_name,
            GetTrustLevel: base_trust,
        },
    },
    interop: &IGeometrySource2DInterop_Vtbl {
        base__: IDENTITY,
        GetGeometry: geometry,
        TryGetGeometryUsingFactory: geometry_with,
    },
};

impl Curve {
    fn as_source(&'static self) -> *mut c_void {
        std::ptr::from_ref(&self.source).cast_mut().cast()
    }

    fn as_interop(&'static self) -> *mut c_void {
        std::ptr::from_ref(&self.interop).cast_mut().cast()
    }
}

unsafe extern "system" fn query(
    _: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: COM passes a valid IID and output slot. The static object never goes away.
    unsafe {
        let known = match *iid {
            IUnknown::IID | IInspectable::IID | IGeometrySource2D::IID => CURVE.as_source(),
            IGeometrySource2DInterop::IID => CURVE.as_interop(),
            _ => null_mut(),
        };
        *out = known;
        if known.is_null() { E_NOINTERFACE } else { S_OK }
    }
}

unsafe extern "system" fn count(_: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn no_iids(
    _: *mut c_void,
    count: *mut u32,
    iids: *mut *mut GUID,
) -> HRESULT {
    // SAFETY: The caller lends both output slots.
    unsafe {
        *count = 0;
        *iids = null_mut();
    }
    S_OK
}

unsafe extern "system" fn no_name(_: *mut c_void, name: *mut *mut c_void) -> HRESULT {
    // SAFETY: The caller lends the slot. A null HSTRING is the empty string.
    unsafe { *name = null_mut() };
    S_OK
}

unsafe extern "system" fn base_trust(_: *mut c_void, level: *mut i32) -> HRESULT {
    // SAFETY: The caller lends the slot. Zero is BaseTrust.
    unsafe { *level = 0 };
    S_OK
}

unsafe extern "system" fn geometry(_: *mut c_void, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: The new factory stays alive through the geometry that it creates.
    let factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None) };
    // SAFETY: The caller lends the output slot.
    unsafe { hand_over(factory.and_then(|factory| icons::shoulder(&factory)), out) }
}

unsafe extern "system" fn geometry_with(
    _: *mut c_void,
    factory: *mut c_void,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: The caller lends its factory and the output slot for this call.
    unsafe {
        let shape = ID2D1Factory::from_raw_borrowed(&factory)
            .ok_or_else(|| Error::from_hresult(E_POINTER))
            .and_then(icons::shoulder);
        hand_over(shape, out)
    }
}

/// # Safety
///
/// `out` must be a writable slot. The caller then owns the reference in it.
unsafe fn hand_over(shape: Result<ID2D1PathGeometry>, out: *mut *mut c_void) -> HRESULT {
    let (shape, code) = match shape {
        Ok(shape) => (shape.into_raw(), S_OK),
        Err(error) => (null_mut(), error.code()),
    };
    // SAFETY: The function's contract makes the slot writable.
    unsafe { *out = shape };
    code
}
