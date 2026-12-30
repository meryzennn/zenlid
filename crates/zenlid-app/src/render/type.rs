//! Text placed by baseline, with the exact weights of the design.

use super::*;

/// Size in DIP, weight from 100 to 900, and color.
pub(super) type Style = (f32, u16, u32);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Anchor {
    Start,
    Middle,
    End,
}

type Key = (f32, u16, Anchor);

/// Geist sets words. JetBrains Mono sets numbers, which then keep their width as they change.
static GEIST: &[u8] = include_bytes!("../../../../assets/fonts/Geist.ttf");
static MONO: &[u8] = include_bytes!("../../../../assets/fonts/JetBrainsMono.ttf");

/// The clock, a percentage, a duration or a count, instead of words.
fn numeric(text: &str) -> bool {
    text.len() <= 12
        && text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '−' | '-'))
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || " :.,%/°−-+APMdhms".contains(c))
}

pub(super) struct Type {
    factory: IDWriteFactory6,
    /// Reads the fonts from memory. It stays registered while the collection is in use.
    loader: IDWriteInMemoryFontFileLoader,
    pub(super) fonts: IDWriteFontCollection2,
    formats: std::cell::RefCell<Vec<(Key, bool, IDWriteTextFormat)>>,
}

impl Drop for Type {
    fn drop(&mut self) {
        // SAFETY: This value registered the loader, and nothing reads its fonts any more.
        unsafe {
            let _ = self.factory.UnregisterFontFileLoader(&self.loader);
        }
    }
}

impl Type {
    pub(super) fn new() -> Result<Self> {
        // SAFETY: DirectWrite copies the font data, because no owner is named for it. The
        // loader is registered before its files are read.
        unsafe {
            let factory: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = factory.CreateInMemoryFontFileLoader()?;
            factory.RegisterFontFileLoader(&loader)?;
            let builder: IDWriteFontSetBuilder1 = factory.CreateFontSetBuilder()?.cast()?;
            for font in [GEIST, MONO] {
                let file = loader.CreateInMemoryFontFileReference(
                    &factory,
                    font.as_ptr().cast(),
                    font.len() as u32,
                    None,
                )?;
                builder.AddFontFile(&file)?;
            }
            let fonts = factory.CreateFontCollectionFromFontSet(
                &builder.CreateFontSet()?,
                DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC,
            )?;
            Ok(Self {
                factory,
                loader,
                fonts,
                formats: Default::default(),
            })
        }
    }

    pub(super) fn format(&self, key: Key, mono: bool) -> Result<IDWriteTextFormat> {
        let known = |(k, m, _): &&(Key, bool, _)| *k == key && *m == mono;
        if let Some((_, _, format)) = self.formats.borrow().iter().find(known) {
            return Ok(format.clone());
        }
        let (size, weight, anchor) = key;
        // SAFETY: The strings and axis values are live for each call. The format retains the
        // trimming sign.
        let format = unsafe {
            let format: IDWriteTextFormat = self
                .factory
                .CreateTextFormat(
                    if mono {
                        w!("JetBrains Mono")
                    } else {
                        w!("Geist")
                    },
                    &self.fonts,
                    &[DWRITE_FONT_AXIS_VALUE {
                        axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT,
                        value: f32::from(weight),
                    }],
                    size,
                    w!("en-US"),
                )?
                .cast()?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, size * 1.5, size * 1.1)?;
            format.SetTextAlignment(match anchor {
                Anchor::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
                Anchor::Middle => DWRITE_TEXT_ALIGNMENT_CENTER,
                Anchor::End => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            let sign = self.factory.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &sign,
            )?;
            format
        };
        self.formats.borrow_mut().push((key, mono, format.clone()));
        Ok(format)
    }

    /// Natural width of one line in DIP.
    pub(super) fn measure(&self, text: &str, size: f32, weight: u16) -> f32 {
        self.measure_part(text, text.len(), size, weight)
    }

    /// Width of the first bytes of a line, in the font of the whole line.
    pub(super) fn measure_part(&self, text: &str, end: usize, size: f32, weight: u16) -> f32 {
        self.measure_in(&text[..end], size, weight, numeric(text))
    }

    pub(super) fn measure_in(&self, text: &str, size: f32, weight: u16, mono: bool) -> f32 {
        let wide: Vec<_> = text.encode_utf16().collect();
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: The layout copies the text, and the metrics buffer is writable.
        let measured = self
            .format((size, weight, Anchor::Start), mono)
            .and_then(|f| unsafe {
                self.factory
                    .CreateTextLayout(&wide, &f, 10_000.0, 100.0)?
                    .GetMetrics(&mut metrics)
            });
        measured.map_or(0.0, |()| metrics.widthIncludingTrailingWhitespace)
    }
}

impl Renderer {
    /// Writes one line that is trimmed to `width`, growing away from the anchor.
    pub(super) fn write(&self, at: [f32; 2], width: f32, text: &str, style: Style, anchor: Anchor) {
        self.write_in(at, width, text, style, anchor, numeric(text));
    }

    pub(super) fn write_in(
        &self,
        [x, baseline]: [f32; 2],
        width: f32,
        text: &str,
        (size, weight, color): Style,
        anchor: Anchor,
        mono: bool,
    ) {
        let Ok(format) = self.fonts.format((size, weight, anchor), mono) else {
            return;
        };
        let left = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - width / 2.0,
            Anchor::End => x - width,
        };
        let top = baseline - size * 1.1;
        self.draw_text_with_format(
            [left, top, left + width, top + size * 1.5],
            text,
            self.ink(color),
            &format,
            1.0,
        );
    }

    /// Scales the opacity of everything drawn by `paint`.
    pub(super) fn faded(&self, alpha: f32, paint: impl FnOnce(&Self)) {
        // SAFETY: The brush belongs to this renderer, and its opacity is restored.
        unsafe {
            let before = self.brush.GetOpacity();
            self.brush.SetOpacity(before * alpha);
            paint(self);
            self.brush.SetOpacity(before);
        }
    }

    /// Moves what follows. Undo it with the opposite offset.
    pub(super) fn nudge(&self, x: f32, y: f32) {
        let mut transform = Default::default();
        // SAFETY: The context fills the matrix before it is read back.
        unsafe {
            self.target.GetTransform(&mut transform);
            transform.M31 += x;
            transform.M32 += y;
            self.target.SetTransform(&transform);
        }
    }
}

#[cfg(test)]
#[test]
fn only_numbers_use_the_monospaced_font() {
    for text in [
        "2:00 AM", "12%", "5h", "−3:21", "1h 20m", "24°", "1/3", "0%",
    ] {
        assert!(numeric(text), "{text}");
    }
    for text in [
        "Week",
        "5-hour",
        "Resets in 6d 21h",
        "99 Problems",
        "Idle",
        "",
        "AM",
    ] {
        assert!(!numeric(text), "{text}");
    }
}
