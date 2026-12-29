use std::path::Path;
use std::ptr;
use std::sync::mpsc::Sender;

use windows::ApplicationModel::AppInfo;
use windows::Foundation::Size;
use windows::Storage::Streams::{
    Buffer, DataReader, IRandomAccessStreamReference, IRandomAccessStreamWithContentType,
    InputStreamOptions,
};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{DeleteObject, HPALETTE};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapSource, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant, WICBitmapPaletteTypeCustom,
    WICBitmapUsePremultipliedAlpha, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
use windows::core::{AgileReference, HSTRING, Interface};

use super::{Artwork, Event, Pending, ticket};

const MAX_BYTES: u32 = 4 * 1024 * 1024;
pub(super) type Opened = AgileReference<IRandomAccessStreamWithContentType>;

pub(super) struct Request {
    pub id: u64,
    operation: Pending,
}

impl Request {
    pub fn expired(&self) -> bool {
        self.operation.expired()
    }

    pub fn open(reference: &IRandomAccessStreamReference, tx: Sender<Event>) -> Option<Self> {
        let id = ticket();
        let op = reference.OpenReadAsync().ok()?;
        op.when(move |result| {
            let stream = result.and_then(|s| AgileReference::new(&s)).ok();
            let _ = tx.send(Event::Opened(id, stream));
        })
        .ok()?;
        Some(Self {
            id,
            operation: Pending::new(move || op.Cancel()),
        })
    }

    pub fn read(id: u64, stream: Opened, tx: Sender<Event>) -> Option<Self> {
        let stream = stream.resolve().ok()?;
        let size = u32::try_from(stream.Size().ok()?).ok()?;
        if !(1..=MAX_BYTES).contains(&size) {
            return None;
        }
        let buffer = Buffer::Create(size).ok()?;
        let op = stream
            .ReadAsync(&buffer, size, InputStreamOptions::None)
            .ok()?;
        op.when(move |result| {
            let data = result.ok().and_then(|buffer| {
                if buffer.Length().ok()? != size {
                    return None;
                }
                let reader = DataReader::FromBuffer(&buffer).ok()?;
                let mut bytes = vec![0; size as usize];
                reader.ReadBytes(&mut bytes).ok()?;
                Some(bytes)
            });
            let _ = tx.send(Event::Image(id, data));
        })
        .ok()?;
        Some(Self {
            id,
            operation: Pending::new(move || op.Cancel()),
        })
    }
}

pub(super) fn app(id: &str, edge: u32, tx: Sender<Event>) -> Option<(String, Option<Request>)> {
    let info = AppInfo::GetFromAppUserModelId(&HSTRING::from(id))
        .ok()?
        .DisplayInfo()
        .ok()?;
    let name = info.DisplayName().ok()?.to_string_lossy();
    let size = Size {
        Width: edge as f32,
        Height: edge as f32,
    };
    let icon = info
        .GetLogo(size)
        .and_then(|logo| logo.cast())
        .ok()
        .and_then(|reference| Request::open(&reference, tx));
    Some((name, icon))
}

fn factory() -> Option<IWICImagingFactory> {
    // SAFETY: The media worker owns an initialized MTA and uses only the in-process WIC factory.
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok() }
}

pub(super) fn executable(path: &Path, edge: u32) -> Option<Artwork> {
    // Never ask the shell to resolve a metadata string or a network path.
    if !matches!(path.components().next()?, std::path::Component::Prefix(p) if matches!(p.kind(), std::path::Prefix::Disk(_)))
    {
        return None;
    }
    let factory = factory()?;
    let mut icon = HICON::default();
    // SAFETY: The path comes from the process handle. Extract one owned icon, copy it
    // into WIC and destroy the handle on both success and conversion failure.
    let bitmap = unsafe {
        if ExtractIconExW(
            &HSTRING::from(path.as_os_str()),
            0,
            Some(&mut icon),
            None,
            1,
        ) != 1
        {
            return None;
        }
        let result = factory.CreateBitmapFromHICON(icon);
        let _ = DestroyIcon(icon);
        result.ok()?
    };
    pixels(&factory, &bitmap, edge)
}

/// The picture that Explorer shows for a file or folder: a preview, or else its icon.
pub fn thumbnail(path: &Path, edge: u32) -> Option<Artwork> {
    let factory = factory()?;
    let size = SIZE {
        cx: edge as i32,
        cy: edge as i32,
    };
    // SAFETY: The calling thread initialized COM. The shell hands over one bitmap, which
    // WIC copies before it is deleted.
    let bitmap = unsafe {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        let handle = item.GetImage(size, SIIGBF_RESIZETOFIT).ok()?;
        let copied = factory.CreateBitmapFromHBITMAP(
            handle,
            HPALETTE::default(),
            WICBitmapUsePremultipliedAlpha,
        );
        let _ = DeleteObject(handle.into());
        copied.ok()?
    };
    let mut art = pixels(&factory, &bitmap, edge)?;
    // Some preview handlers leave the alpha channel empty instead of opaque.
    let (pixels, _) = art.bgra.as_chunks_mut::<4>();
    if pixels.iter().all(|p| p[3] == 0) {
        for p in pixels {
            p[3] = 255;
        }
    }
    Some(art)
}

pub(super) fn decode(bytes: &[u8], edge: u32) -> Option<Artwork> {
    let factory = factory()?;
    // SAFETY: The bounded byte slice outlives the stream, decoder and frame. No WIC
    // object escapes this function; the decoder only reads the supplied memory.
    unsafe {
        let stream = factory.CreateStream().ok()?;
        stream.InitializeFromMemory(bytes).ok()?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, ptr::null(), WICDecodeMetadataCacheOnDemand)
            .ok()?;
        let frame = decoder.GetFrame(0).ok()?;
        pixels(&factory, &frame, edge)
    }
}

fn dimensions(width: u32, height: u32, edge: u32) -> Option<(u32, u32)> {
    if width == 0 || height == 0 || width.max(height) > 4096 || width * height > 8_388_608 {
        return None;
    }
    let longest = width.max(height);
    let scale = |n: u32| ((n * edge.min(longest) + longest / 2) / longest).max(1);
    Some((scale(width), scale(height)))
}

fn pixels(factory: &IWICImagingFactory, source: &IWICBitmapSource, edge: u32) -> Option<Artwork> {
    let (mut w, mut h) = (0, 0);
    // SAFETY: Source dimensions are checked before decoding. Four bytes per scaled
    // pixel fit both the u32 stride/length and the owned destination buffer.
    unsafe {
        source.GetSize(&mut w, &mut h).ok()?;
        let (width, height) = dimensions(w, h, edge)?;
        let scaler;
        let source = if (w, h) == (width, height) {
            source
        } else {
            scaler = factory.CreateBitmapScaler().ok()?;
            scaler
                .Initialize(source, width, height, WICBitmapInterpolationModeFant)
                .ok()?;
            &*scaler
        };
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let stride = width * 4;
        let mut bgra = vec![0; (stride * height) as usize];
        converter.CopyPixels(ptr::null(), stride, &mut bgra).ok()?;
        Some(Artwork {
            width,
            height,
            bgra,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_dpi_edge_without_cropping_or_decoding_oversize_frames() {
        assert_eq!(dimensions(1200, 800, 108), Some((108, 72)));
        assert_eq!(dimensions(1, 3000, 22), Some((1, 22)));
        assert_eq!(dimensions(32, 24, 108), Some((32, 24)));
        for (w, h) in [(0, 10), (4096, 4096), (u32::MAX, 2)] {
            assert_eq!(dimensions(w, h, 72), None);
        }
    }
}
