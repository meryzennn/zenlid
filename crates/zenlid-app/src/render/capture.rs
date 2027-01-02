//! The Screenshots page.

use super::{
    icons::Icon,
    r#type::Anchor::{Middle, Start},
    *,
};
use crate::{
    capture::What,
    dashboard::{Action, Dashboard, SHOTS, SHOW_SHOT},
};
use std::path::Path;

pub(super) const CAPTURE: u32 = 0xe8c98f;
const SOFT: u32 = 0xcbcbd1;

impl Renderer {
    pub(super) fn shots(&self, v: &View<'_>, d: &Dashboard) {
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
        let (text, ink) = match &d.shot {
            _ if d.capturing => ("Taking a screenshot…".into(), MUTED),
            Some(Ok(path)) => {
                let name = Path::new(path).file_name().unwrap_or_default();
                (name.to_string_lossy(), SOFT)
            }
            Some(Err(reason)) => (format!("Not saved. {reason}").into(), WARN),
            None => ("The notch is not in the picture.".into(), MUTED),
        };
        let shown = matches!(d.shot, Some(Ok(_)));
        let room = if shown { 380.0 } else { 496.0 };
        self.write_in([22.0, 172.5], room, &text, (12.5, 500, ink), Start, false);
        if shown {
            let [l, t, r, b] = SHOW_SHOT;
            self.card(SHOW_SHOT, 14.0, SURFACE);
            self.glow(SHOW_SHOT, d.fx.hover(Action::ShowShot, v.now));
            let at = [(l + r) / 2.0, (t + b) / 2.0 + 4.3];
            self.write(
                at,
                r - l - 8.0,
                "Show in folder",
                (12.0, 600, WHITE),
                Middle,
            );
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
