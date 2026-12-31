//! The menu of a right click, in the colors of the notch.

use super::{icons::Icon, mascot::Mood, r#type::Anchor::Start, *};
use crate::dashboard::Dashboard;
use std::f32::consts::{PI, TAU};

/// Leaves or removes something. It keeps this color in every theme.
const DANGER: u32 = 0xff6b66;
const PAD: f32 = 6.0;
pub(crate) const ROW: f32 = 36.0;
/// Room for the line above the last row.
const GAP: f32 = 11.0;
const RADIUS: f32 = 14.0;
/// Where a label starts, and the room after it.
const TEXT: f32 = 46.0;
const END: f32 = 26.0;

/// One row. The last one of a menu is the one that leaves or removes something.
#[derive(Clone, Copy)]
pub(crate) struct Entry {
    pub label: &'static str,
    pub icon: Icon,
    pub enabled: bool,
}

/// A moment of an open menu. All times are in seconds.
pub(crate) struct Frame<'a> {
    pub entries: &'a [Entry],
    /// Size in DIP, as `Renderer::menu_size` returned it.
    pub size: [f32; 2],
    /// Whether it grows upward, away from the taskbar.
    pub up: bool,
    /// Since it opened.
    pub t: f32,
    /// How much of its height shows.
    pub open: f32,
    /// The row under the pointer, and since when.
    pub hot: Option<(usize, f32)>,
    /// Top and opacity of the light that follows the pointer.
    pub light: [f32; 2],
    /// Since a row was chosen.
    pub picked: Option<f32>,
}

pub(crate) fn row_top(index: usize, count: usize) -> f32 {
    let last = if index + 1 == count { GAP } else { 0.0 };
    PAD + ROW * index as f32 + last
}

/// The row at a place in the menu.
pub(crate) fn row_at(y: f32, count: usize) -> Option<usize> {
    (0..count).find(|index| {
        let top = row_top(*index, count);
        (top..top + ROW).contains(&y)
    })
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Renderer {
    pub(crate) fn has_glass(&self) -> bool {
        self.glass.is_some()
    }

    pub(crate) fn menu_size(&self, entries: &[Entry]) -> [f32; 2] {
        let labels = entries.iter();
        let widest = labels.map(|entry| self.fonts.measure(entry.label, 13.5, 600));
        let width = TEXT + widest.fold(110.0, f32::max) + END;
        [
            width.ceil(),
            row_top(entries.len() - 1, entries.len()) + ROW + PAD,
        ]
    }

    /// Draws the menu into its own window. `blur` lets the desktop through, like the notch.
    pub(crate) fn menu(&mut self, menu: &Frame<'_>, d: &Dashboard, blur: bool) -> Result<()> {
        self.theme = Theme::from_name(&d.config.display.theme);
        self.old_theme = (self.theme, 1.0);
        self.tint = d.config.display.accent_color();
        let [width, full] = menu.size;
        let height = (full * menu.open).max(2.0);
        let shape = NotchShape {
            left: 0.0,
            right: width,
            height,
            radius: RADIUS.min(height / 2.0),
            shoulder: 0.0,
        };
        if blur && !self.wants_glass {
            self.wants_glass = true;
            self.glass = glass::Glass::new(self.hwnd, &self.target).ok();
        }
        if let Some(glass) = &self.glass {
            glass.place(shape, self.dpi)?;
        }
        // SAFETY: This thread owns the target, and the batch ends below.
        unsafe {
            self.target.SetDpi(self.dpi as f32, self.dpi as f32);
            self.target.BeginDraw();
            self.target.Clear(None);
        }
        let below = if menu.up { full - height } else { 0.0 };
        self.nudge(0.0, below);
        self.body_of(shape, Some(d));
        // SAFETY: The clip is nested in this draw batch and popped below.
        unsafe {
            self.target.PushAxisAlignedClip(
                &rect([0.0, 0.0, width, height]),
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        // A menu that grows upward uncovers its rows from below.
        self.nudge(0.0, -below);
        self.rows(menu);
        self.nudge(0.0, below);
        // SAFETY: Balances the clip above.
        unsafe { self.target.PopAxisAlignedClip() };
        self.edge_of(shape, Some(d));
        self.nudge(0.0, -below);
        // SAFETY: Finishes this thread's batch and presents its buffer.
        unsafe {
            self.target.EndDraw(None, None)?;
            self.swap_chain.Present(1, DXGI_PRESENT(0)).ok()
        }
    }

    fn rows(&self, menu: &Frame<'_>) {
        let count = menu.entries.len();
        let [width, _] = menu.size;
        let line = row_top(count - 1, count) - GAP / 2.0;
        self.card(
            [PAD + 8.0, line - 0.5, width - PAD - 8.0, line + 0.5],
            0.5,
            0x3e3e41,
        );

        let [top, alpha] = menu.light;
        let danger = |index: usize| index + 1 == count;
        let ink = match menu.hot {
            Some((index, _)) if danger(index) => DANGER,
            _ => WHITE,
        };
        let flash = menu
            .picked
            .map_or(0.0, |t| 0.16 * (PI * (t / 0.18).min(1.0)).sin());
        self.card_alpha(
            [PAD, top, width - PAD, top + ROW],
            9.0,
            ink,
            0.1 * alpha + flash,
        );

        for (index, entry) in menu.entries.iter().enumerate() {
            // They come in one after the other, from the side of the pointer.
            let turn = if menu.up { count - 1 - index } else { index };
            let shown = ease((menu.t - 0.05 - 0.035 * turn as f32) / 0.24);
            let hot = menu.hot.filter(|hot| hot.0 == index).map(|hot| hot.1);
            let drop = if menu.up { 9.0 } else { -9.0 } * (1.0 - shown);
            let alpha = shown * if entry.enabled { 1.0 } else { 0.38 };
            self.nudge(0.0, drop);
            self.faded(alpha, |s| {
                s.row(
                    entry,
                    row_top(index, count) + ROW / 2.0,
                    hot,
                    danger(index),
                    menu.t,
                );
            });
            self.nudge(0.0, -drop);
        }
    }

    fn row(&self, entry: &Entry, y: f32, hot: Option<f32>, danger: bool, t: f32) {
        let warm = hot.map_or(0.0, |hot| ease(hot / 0.18));
        let bright = if danger { DANGER } else { ACCENT };
        let at = [PAD + 20.0, y];
        let pop = hot.map_or(0.0, |hot| (PI * (hot / 0.32).min(1.0)).sin());
        let size = 17.0 * (1.0 + 0.16 * pop);
        let icon = |s: &Self| {
            s.icon(entry.icon, at, size, s.ink(MUTED), 1.0 - warm);
            s.icon(entry.icon, at, size, s.ink(bright), warm);
        };
        match (entry.icon, hot) {
            // The mascot shows the way itself.
            (Icon::Zenlid, hot) => {
                let mood = if hot.is_some() {
                    Mood::Waving
                } else {
                    Mood::Calm
                };
                self.buddy(at, 8.5, mood, hot.map_or(t, |hot| hot + 0.6));
            }
            (Icon::Settings, Some(hot)) => self.turned(at, TAU / 3.0 * ease(hot / 0.7), icon),
            (Icon::Power | Icon::Trash, Some(hot)) => {
                let shake = 0.26 * (hot * 24.0).sin() * (-5.0 * hot).exp();
                self.turned(at, shake, icon);
            }
            _ => icon(self),
        }
        let ink = if danger && warm > 0.0 { DANGER } else { WHITE };
        let place = [TEXT + 2.5 * warm, y + 4.8];
        self.write(place, 400.0, entry.label, (13.5, 600, ink), Start);
    }

    /// Paints something that is turned around a point, in radians.
    fn turned(&self, [x, y]: [f32; 2], angle: f32, paint: impl FnOnce(&Self)) {
        let mut before = Default::default();
        let (sin, cos) = angle.sin_cos();
        // SAFETY: The context fills the matrix before it is read, and gets it back below.
        unsafe {
            self.target.GetTransform(&mut before);
            let mut turned = before;
            (turned.M11, turned.M12) = (cos, sin);
            (turned.M21, turned.M22) = (-sin, cos);
            turned.M31 += x - x * cos + y * sin;
            turned.M32 += y - x * sin - y * cos;
            self.target.SetTransform(&turned);
        }
        paint(self);
        // SAFETY: Restores the matrix of this context.
        unsafe { self.target.SetTransform(&before) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_belongs_to_one_row_and_the_line_to_none() {
        for index in 0..4 {
            let top = row_top(index, 4);
            assert_eq!(row_at(top, 4), Some(index));
            assert_eq!(row_at(top + ROW - 0.1, 4), Some(index));
        }
        assert_eq!(row_at(PAD - 1.0, 4), None);
        assert_eq!(row_at(row_top(3, 4) - GAP / 2.0, 4), None);
        assert_eq!(row_at(row_top(3, 4) + ROW, 4), None);
    }
}
