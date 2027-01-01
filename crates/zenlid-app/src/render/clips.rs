//! What was copied lately, on the Shelf page.

use super::{
    icons::Icon,
    shelf::SHELF,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::dashboard::{
    Action, CLIP_ROW, CLIP_ROWS, CLIP_TOP, ClipAction, Dashboard, KEEP_CLIPS, SHELF_SWITCH,
};
use zenlid_core::clips::{Clip, Kind};

const LINK: u32 = 0x5ab8ff;
const TAKEN: u32 = 0x5fd38a;
const SOFT: u32 = 0xcbcbd1;
const BOTTOM: f32 = CLIP_TOP + CLIP_ROW * CLIP_ROWS as f32;

impl Renderer {
    /// Files or copies. The marked half slides over.
    pub(super) fn shelf_switch(&self, v: &View<'_>, d: &Dashboard) {
        let [(_, files), (_, copies)] = SHELF_SWITCH;
        self.card([files[0], files[1], copies[2], copies[3]], 12.5, CARD);
        let (from, to) = if d.copies.shown {
            (files, copies)
        } else {
            (copies, files)
        };
        let t = d.fx.view(v.now);
        let mut thumb: [f32; 4] = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * t);
        (thumb[0], thumb[2]) = (thumb[0] + 2.0, thumb[2] - 2.0);
        (thumb[1], thumb[3]) = (thumb[1] + 2.0, thumb[3] - 2.0);
        self.card(thumb, 10.5, SURFACE);
        for (shown, bounds) in SHELF_SWITCH {
            let hot = d.fx.hover(Action::Clip(ClipAction::Show(shown)), v.now);
            let ink = if shown == d.copies.shown || hot > 0.5 {
                WHITE
            } else {
                MUTED
            };
            let center = (bounds[0] + bounds[2]) / 2.0;
            let label = if shown { "Clipboard" } else { "Files" };
            let width = bounds[2] - bounds[0];
            self.write([center, 28.8], width, label, (12.0, 600, ink), Middle);
        }
    }

    pub(super) fn clips(&self, v: &View<'_>, d: &Dashboard) {
        let clips = d.copies.list.items();
        let moved = d.fx.rows(v.now);
        if !d.config.keeps_clips() || clips.is_empty() {
            return self.faded(moved, |s| s.no_clips(v, d));
        }
        // SAFETY: The clip is nested in the active draw batch and popped below.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([19.0, CLIP_TOP - 2.0, 521.0, BOTTOM]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        if let Some((clip, y)) = d.copies.gone.as_ref().filter(|_| moved < 1.0) {
            self.nudge(70.0 * moved, 0.0);
            self.faded(1.0 - moved, |s| s.clip(v, d, clip, *y));
            self.nudge(-70.0 * moved, 0.0);
        }
        // What moves to the top passes in front of the others.
        for (index, clip) in clips.iter().enumerate().rev() {
            let y = d.clip_place(index, clip.id, v.now);
            if (CLIP_TOP - CLIP_ROW..BOTTOM).contains(&y) {
                self.clip(v, d, clip, y);
            }
        }
        // SAFETY: Balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };
        if clips.len() > CLIP_ROWS {
            let part = |n: usize| (BOTTOM - 3.0 - CLIP_TOP) * n as f32 / clips.len() as f32;
            let top = CLIP_TOP + part(d.copies.offset);
            self.card([525.0, top, 528.0, top + part(CLIP_ROWS)], 1.5, MUTED);
        }
        let hint = "Click to copy again";
        self.write([24.0, 261.0], 380.0, hint, (12.0, 500, MUTED), Start);
        let hot = d.fx.hover(Action::Clip(ClipAction::Clear), v.now);
        let ink = if hot > 0.5 { WHITE } else { SHELF };
        self.write([516.0, 261.0], 90.0, "Clear all", (12.0, 600, ink), End);
    }

    fn clip(&self, v: &View<'_>, d: &Dashboard, clip: &Clip, y: f32) {
        let row = [19.0, y, 521.0, y + CLIP_ROW - 3.0];
        let middle = y + (CLIP_ROW - 3.0) / 2.0;
        let hover = |action| d.fx.hover(Action::Clip(action), v.now);
        let (copy, remove) = (
            hover(ClipAction::Copy(clip.id)),
            hover(ClipAction::Remove(clip.id)),
        );
        let hot = copy.max(remove);
        self.card(row, 11.0, CARD);
        self.glow(row, hot);
        let taken = d.taken(v.now) == Some(clip.id);
        let down = v.down == Some(Action::Clip(ClipAction::Copy(clip.id)));
        let sign = [39.0, middle];
        let half = if down { 11.5 } else { 12.5 };
        let chip = |half: f32| [sign[0] - half, middle - half, sign[0] + half, middle + half];
        match clip.kind {
            Kind::Color(rgb) => self.fill_card(chip(half), 7.5, rgb | SOLID, 1.0),
            kind => {
                let (icon, ink) = match kind {
                    Kind::Link => (Icon::Link, LINK),
                    Kind::Files => (Icon::Folder, SHELF),
                    _ => (Icon::Text, SOFT),
                };
                self.card(chip(half), 7.5, SURFACE);
                self.icon(icon, sign, 15.0, self.ink(ink), 1.0);
            }
        }
        if taken {
            self.taken_mark(sign, d.fx.mark(v.now));
        }
        let style = (13.5, 500, WHITE);
        self.write_in([61.0, middle + 4.7], 376.0, &clip.line, style, Start, false);
        let end = [509.0, middle + 4.2];
        if taken {
            self.write(end, 66.0, "Copied", (12.0, 600, TAKEN), End);
            return;
        }
        if hot < 1.0 {
            self.faded(1.0 - hot, |s| {
                s.write(end, 66.0, &clip.detail, (12.0, 500, MUTED), End);
            });
        }
        if hot > 0.0 {
            for (icon, x, lit) in [(Icon::Copy, 474.0, copy), (Icon::Close, 504.0, remove)] {
                let ink = if lit > 0.5 { WHITE } else { MUTED };
                let size = if icon as usize == Icon::Copy as usize {
                    15.0
                } else {
                    12.0
                };
                self.icon(icon, [x, middle], size, self.ink(ink), hot);
            }
        }
    }

    /// A green disk pops up over the sign, and its check mark is drawn in one stroke.
    fn taken_mark(&self, [x, y]: [f32; 2], t: f32) {
        let grow = 1.0 - (1.0 - (t / 0.5).min(1.0)).powi(3);
        let pop = 1.0 + 0.16 * (std::f32::consts::PI * (t / 0.7).min(1.0)).sin();
        let r = 12.5 * grow * pop;
        self.fill_card(
            [x - r, y - r, x + r, y + r],
            7.5 * grow,
            self.ink(TAKEN),
            1.0,
        );
        let mark = ((t - 0.3) / 0.5).clamp(0.0, 1.0);
        let points = [[-5.0, 0.3], [-1.4, 3.9], [5.2, -3.7]];
        let part = |from: [f32; 2], to: [f32; 2], t: f32| {
            let t = t.clamp(0.0, 1.0);
            [
                x + from[0] + (to[0] - from[0]) * t,
                y + from[1] + (to[1] - from[1]) * t,
            ]
        };
        let ink = self.contrast.map_or(0x08150d | SOLID, |c| c.background);
        if mark > 0.0 {
            let bend = part(points[0], points[1], mark / 0.35);
            self.streak(part(points[0], points[0], 0.0), bend, 2.2, ink, 1.0);
        }
        if mark > 0.35 {
            let end = part(points[1], points[2], (mark - 0.35) / 0.65);
            self.streak(part(points[1], points[1], 0.0), end, 2.2, ink, 1.0);
        }
    }

    fn no_clips(&self, v: &View<'_>, d: &Dashboard) {
        let on = d.config.keeps_clips();
        let (title, hint) = if on {
            (
                "Nothing copied yet",
                "Text and files that you copy from now on show up here.",
            )
        } else {
            (
                "Keep what you copy",
                "The last 20 texts and files, encrypted and only on this PC.",
            )
        };
        self.icon(Icon::Copy, [270.0, 82.0], 28.0, self.ink(SHELF), 1.0);
        self.write([270.0, 122.0], 460.0, title, (16.0, 600, WHITE), Middle);
        self.write([270.0, 143.0], 480.0, hint, (12.0, 500, MUTED), Middle);
        if on {
            return;
        }
        let keep = Action::Clip(ClipAction::Keep);
        let [l, t, r, b] = KEEP_CLIPS;
        let inset = if v.down == Some(keep) { 1.0 } else { 0.0 };
        let button = [l + inset, t + inset, r - inset, b - inset];
        if self.contrast.is_some() {
            self.card(button, 15.0 - inset, SURFACE);
        } else {
            self.fill_card(button, 15.0 - inset, SHELF | SOLID, 1.0);
        }
        self.card_alpha(button, 15.0, WHITE, 0.2 * d.fx.hover(keep, v.now));
        self.write(
            [(l + r) / 2.0, (t + b) / 2.0 + 4.4],
            90.0,
            "Turn on",
            (12.5, 650, 0x1c1400 | SOLID),
            Middle,
        );
        let note = "Passwords from password managers that mark them as private are never kept.";
        self.write([270.0, 205.0], 500.0, note, (11.0, 500, MUTED), Middle);
    }
}
