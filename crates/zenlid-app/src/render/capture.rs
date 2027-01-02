//! The Screenshots page.

use super::{
    icons::Icon,
    r#type::Anchor::{Middle, Start},
    *,
};
use crate::{
    capture::{Saved, What},
    dashboard::{Action, Dashboard, LAST_SHOT, SHOTS, SHOW_SHOT},
};
use std::{path::Path, sync::Arc};

pub(super) const CAPTURE: u32 = 0xe8c98f;

impl Renderer {
    pub(super) fn shots(&mut self, v: &View<'_>, d: &Dashboard) {
        for (what, bounds) in SHOTS {
            let [l, t, r, b] = bounds;
            let action = Action::Shot(what);
            let inset = if v.down == Some(action) { 1.0 } else { 0.0 };
            let alpha = if d.capturing { 0.45 } else { 1.0 };
            self.faded(alpha, |s| {
                let button = [l + inset, t + inset, r - inset, b - inset];
                s.card(button, 14.0, CARD);
                s.glow(button, d.fx.hover(action, v.now));
                let x = (l + r) / 2.0;
                let label = match what {
                    What::Screen => "Screen",
                    What::Area => "Area",
                    What::All => "All screens",
                };
                s.sign(what, [x, t + 38.0]);
                s.write(
                    [x, b - 15.0],
                    r - l - 12.0,
                    label,
                    (13.5, 600, WHITE),
                    Middle,
                );
            });
        }
        let Some(saved) = d.saved_shot() else {
            let (text, ink) = match &d.shot {
                _ if d.capturing => ("Taking a screenshot…".into(), MUTED),
                Some(Err(reason)) => (format!("Not saved. {reason}"), WARN),
                _ => ("The notch is not in the picture.".into(), MUTED),
            };
            return self.write_in([22.0, 172.5], 496.0, &text, (12.5, 500, ink), Start, false);
        };
        let [l, t, _, b] = LAST_SHOT;
        self.card(LAST_SHOT, 14.0, CARD);
        let drag = d.fx.hover(Action::ShotFile, v.now);
        self.glow([l, t, SHOW_SHOT[0] - 8.0, b], drag);
        self.thumbnail(saved, [l + 6.0, t + 6.0, l + 106.0, b - 6.0]);
        let name = Path::new(&saved.path).file_name().unwrap_or_default();
        let (title, hint) = if d.capturing {
            ("Taking a screenshot…".into(), "")
        } else if saved.copied {
            (
                name.to_string_lossy(),
                "Copied. Paste it, or drag it into an app",
            )
        } else {
            (
                name.to_string_lossy(),
                "Drag it into an app, or click to open",
            )
        };
        let room = SHOW_SHOT[0] - l - 130.0;
        let style = (12.5, 600, WHITE);
        self.write_in([l + 118.0, t + 30.0], room, &title, style, Start, false);
        let style = (11.5, 500, MUTED);
        self.write([l + 118.0, t + 48.0], room, hint, style, Start);
        let [l, t, r, b] = SHOW_SHOT;
        self.card(SHOW_SHOT, 14.0, SURFACE);
        self.glow(SHOW_SHOT, d.fx.hover(Action::ShowShot, v.now));
        let at = [(l + r) / 2.0, (t + b) / 2.0 + 4.3];
        let style = (12.0, 600, WHITE);
        self.write(at, r - l - 8.0, "Show in folder", style, Middle);
    }

    /// The whole picture, as large as it fits.
    fn thumbnail(&mut self, saved: &Saved, [l, t, r, b]: [f32; 4]) {
        let center = [(l + r) / 2.0, (t + b) / 2.0];
        let Some(art) = &saved.art else {
            return self.icon(Icon::Display, center, 30.0, self.ink(CAPTURE), 1.0);
        };
        if !self.pictures.iter().any(|(old, _)| Arc::ptr_eq(art, old)) {
            // Only the last one is shown.
            self.pictures.clear();
            let brush = self.upload(art);
            self.pictures
                .extend(brush.map(|brush| (Arc::clone(art), brush)));
        }
        if let Some((art, brush)) = self.pictures.iter().find(|(old, _)| Arc::ptr_eq(art, old)) {
            let (width, height) = (art.width as f32, art.height as f32);
            let edge = width.max(height) * ((r - l) / width).min((b - t) / height);
            let at = [center[0] - edge / 2.0, center[1] - edge / 2.0];
            self.picture(art, brush, at, edge, 6.0, 1.0);
        }
    }

    /// What the picture will hold: a display, a part that is marked, or two displays.
    fn sign(&self, what: What, [x, y]: [f32; 2]) {
        let ink = self.ink(CAPTURE);
        match what {
            What::Screen => self.icon(Icon::Display, [x, y], 30.0, ink, 1.0),
            What::All => {
                self.icon(Icon::Display, [x - 17.0, y], 26.0, ink, 1.0);
                self.icon(Icon::Display, [x + 17.0, y], 26.0, ink, 1.0);
            }
            What::Area => {
                let bounds = D2D1_ROUNDED_RECT {
                    rect: rect([x - 17.0, y - 12.0, x + 17.0, y + 12.0]),
                    radiusX: 3.0,
                    radiusY: 3.0,
                };
                // SAFETY: The batch, brush and dashed style belong to this context's factory.
                unsafe {
                    self.brush.SetColor(&color(ink));
                    let style = self.icons.dashed();
                    self.target
                        .DrawRoundedRectangle(&bounds, &self.brush, 1.8, style);
                }
            }
        }
    }
}
