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

pub(super) struct Type {
    factory: IDWriteFactory6,
    formats: std::cell::RefCell<Vec<(Key, IDWriteTextFormat)>>,
    /// Pixels per DIP. Small text needs the sturdier letters drawn for its real size.
    scale: std::cell::Cell<f32>,
}

impl Type {
    pub(super) fn new() -> Result<Self> {
        Ok(Self {
            // SAFETY: Creates a shared factory without borrowed input.
            factory: unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? },
            formats: Default::default(),
            scale: std::cell::Cell::new(1.0),
        })
    }

    pub(super) fn fit(&self, dpi: u32) {
        let scale = (dpi as f32 / 96.0).min(1.0);
        if self.scale.replace(scale) != scale {
            self.formats.borrow_mut().clear();
        }
    }

    pub(super) fn format(&self, key: Key) -> Result<IDWriteTextFormat> {
        if let Some((_, format)) = self.formats.borrow().iter().find(|(k, _)| *k == key) {
            return Ok(format.clone());
        }
        let (size, weight, anchor) = key;
        let axis = |axis_tag, value| DWRITE_FONT_AXIS_VALUE {
            axisTag: axis_tag,
            value,
        };
        // SAFETY: The strings and axis values are live for each call. The format retains the
        // trimming sign.
        let format = unsafe {
            let format: IDWriteTextFormat = self
                .factory
                .CreateTextFormat(
                    w!("Segoe UI Variable"),
                    None,
                    &[
                        axis(DWRITE_FONT_AXIS_TAG_WEIGHT, f32::from(weight)),
                        axis(DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, size * self.scale.get()),
                    ],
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
        self.formats.borrow_mut().push((key, format.clone()));
        Ok(format)
    }

    /// Natural width of one line in DIP.
    pub(super) fn measure(&self, text: &str, size: f32, weight: u16) -> f32 {
        let wide: Vec<_> = text.encode_utf16().collect();
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: The layout copies the text, and the metrics buffer is writable.
        let measured = self
            .format((size, weight, Anchor::Start))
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
    pub(super) fn write(
        &self,
        [x, baseline]: [f32; 2],
        width: f32,
        text: &str,
        (size, weight, color): Style,
        anchor: Anchor,
    ) {
        let Ok(format) = self.fonts.format((size, weight, anchor)) else {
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
