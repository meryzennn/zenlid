//! The Shelf page.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::dashboard::{Action, Dashboard, ShelfAction, TILES, tile};
use std::sync::Arc;

pub(super) const SHELF: u32 = 0xc3e04d;
const CRITICAL: u32 = 0xff5a4f;
const PICTURE: f32 = 52.0;

impl Renderer {
    pub(super) fn shelf(&mut self, v: &View<'_>, d: &Dashboard) {
        let items = d.shelf.items();
        if items.is_empty() {
            self.tray([20.0, 55.0, 520.0, 185.0], d.dropping);
            let accent = self.ink(SHELF);
            self.icon(Icon::Down, [270.0, 90.0], 28.0, accent, 1.0);
            let (title, hint) = ("Drop files here", "Files stay in their original folders");
            self.write([270.0, 130.0], 460.0, title, (16.0, 600, WHITE), Middle);
            self.write([270.0, 153.0], 460.0, hint, (12.0, 500, MUTED), Middle);
            return;
        }
        // Pictures of removed items go away with the next frame of this page.
        self.pictures.retain(|(old, _)| {
            d.looks
                .values()
                .any(|l| l.art.as_ref().is_some_and(|a| Arc::ptr_eq(a, old)))
        });
        let shown = || items.iter().skip(d.shelf_offset).take(TILES).enumerate();
        for (_, item) in shown() {
            if let Some(art) = d.looks.get(&item.id).and_then(|look| look.art.as_ref())
                && !self.pictures.iter().any(|(old, _)| Arc::ptr_eq(art, old))
                && let Some(brush) = self.upload(art)
            {
                self.pictures.push((art.clone(), brush));
            }
        }
        if d.dropping {
            self.tray([20.0, 51.0, 520.0, 175.0], true);
        } else {
            self.card([20.0, 51.0, 520.0, 175.0], 16.0, CARD);
        }
        for (index, item) in shown() {
            let [l, t, r, b] = tile(index);
            let center = (l + r) / 2.0;
            let act = |action| Action::Shelf(action);
            let remove = d.fx.hover(act(ShelfAction::Remove(item.id)), v.now);
            let hot =
                d.fx.hover(act(ShelfAction::Item(item.id)), v.now)
                    .max(remove);
            self.glow([l, t, r, b], hot);
            let look = d.looks.get(&item.id);
            let missing = look.is_some_and(|look| look.missing);
            let alpha = if missing { 0.35 } else { 1.0 };
            let picture = look
                .and_then(|look| look.art.as_ref())
                .and_then(|art| self.pictures.iter().find(|(old, _)| Arc::ptr_eq(art, old)));
            if let Some((art, brush)) = picture {
                let at = [center - PICTURE / 2.0, t + 8.0];
                self.picture(art, brush, at, PICTURE, 6.0, alpha);
            } else {
                let accent = self.ink(SHELF);
                self.icon(Icon::Shelf, [center, t + 34.0], 30.0, accent, alpha);
            }
            let folder = look.is_some_and(|look| look.folder);
            let (name, extension) = zenlid_core::shelf::label(&item.path, folder);
            let kind = if missing {
                "Missing".into()
            } else if folder {
                "Folder".into()
            } else {
                extension.to_uppercase()
            };
            let ink = if missing { CRITICAL } else { MUTED };
            let width = r - l - 8.0;
            self.write([center, t + 78.0], width, name, (12.0, 600, WHITE), Middle);
            self.write([center, t + 95.0], width, &kind, (11.0, 500, ink), Middle);
            if hot > 0.0 {
                self.faded(hot, |s| {
                    let [x, y] = [r - 11.0, t + 11.0];
                    s.card([x - 9.0, y - 9.0, x + 9.0, y + 9.0], 9.0, SURFACE);
                    let ink = if remove > 0.5 { WHITE } else { MUTED };
                    s.icon(Icon::Close, [x, y], 11.0, s.ink(ink), 1.0);
                });
            }
        }
        if items.len() > TILES {
            let (left, span) = (190.0, 160.0);
            let part = |n: usize| span * n as f32 / items.len() as f32;
            let start = left + part(d.shelf_offset);
            self.card([left, 168.0, left + span, 171.0], 1.5, SURFACE);
            self.card([start, 168.0, start + part(TILES), 171.0], 1.5, MUTED);
        }
        let hint = "Drag out to copy   ·   Double-click to open";
        self.write([24.0, 197.0], 380.0, hint, (12.0, 500, MUTED), Start);
        let hot = d.fx.hover(Action::Shelf(ShelfAction::Clear), v.now);
        let ink = if hot > 0.5 { WHITE } else { SHELF };
        self.write([516.0, 197.0], 90.0, "Clear all", (12.0, 600, ink), End);
    }

    /// The outlined area that takes files.
    fn tray(&self, bounds: [f32; 4], active: bool) {
        let (fill, line) = self
            .contrast
            .map_or((0x0b0b0d, if active { SHELF } else { 0x515153 }), |c| {
                (c.background, if active { c.selection } else { c.text })
            });
        self.fill_card(bounds, 16.0, fill, 1.0);
        let outline = D2D1_ROUNDED_RECT {
            rect: rect(bounds),
            radiusX: 16.0,
            radiusY: 16.0,
        };
        let width = if active { 2.0 } else { 1.4 };
        // SAFETY: The batch, brush and dashed style belong to this context's factory.
        unsafe {
            self.brush.SetColor(&color(line));
            self.target
                .DrawRoundedRectangle(&outline, &self.brush, width, self.icons.dashed());
        }
    }
}
