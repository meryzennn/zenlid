//! The Sound page: the volume of the PC, and a row for each app that can be heard.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::{
    dashboard::{
        APP_TRACK, Action, Dashboard, MIX_CARD, MIX_LINE, MIX_ROWS, MIX_TRACK, MixAction, mix_row,
    },
    mixer::{App, Channel},
};
use std::{ops::Range, sync::Arc};

pub(super) const SOUND: u32 = 0xf06fd0;
const LINE: u32 = 0x38383c;
const SOFT: u32 = 0xcbcbd1;
const PICTURE: f32 = 22.0;

impl Renderer {
    pub(super) fn mixer(&mut self, v: &View<'_>, d: &Dashboard) {
        let apps = d.apps();
        if d.device().is_none() && apps.is_empty() {
            let (title, hint) = if d.mix.is_some() {
                ("No sound device", "Connect speakers or headphones.")
            } else {
                ("Reading the volume…", "")
            };
            self.icon(Icon::Speaker, [270.0, 83.0], 28.0, self.ink(MUTED), 1.0);
            self.write([270.0, 127.0], 480.0, title, (16.0, 600, WHITE), Middle);
            self.write([270.0, 150.0], 480.0, hint, (12.0, 500, MUTED), Middle);
            return;
        }
        // Icons of apps that are gone go away with the next frame of this page.
        let used = |art: &Arc<crate::media::Artwork>| {
            let mut icons = apps.iter().filter_map(|app| app.icon.as_ref());
            icons.any(|icon| Arc::ptr_eq(icon, art))
        };
        self.pictures.retain(|(old, _)| used(old));
        for art in apps.iter().filter_map(|app| app.icon.as_ref()) {
            if !self.pictures.iter().any(|(old, _)| Arc::ptr_eq(art, old))
                && let Some(brush) = self.upload(art)
            {
                self.pictures.push((art.clone(), brush));
            }
        }
        self.card(MIX_CARD, 14.0, CARD);
        let name = d.device().map_or("No sound device", |device| &device.name);
        self.write([72.0, 71.5], 340.0, name, (13.0, 600, WHITE), Start);
        if let Some(device) = d.device() {
            let channel = Channel::Device(device.key);
            self.mute(v, d, channel, [43.0, 79.0], 21.0);
            self.level(v, d, channel, (MIX_TRACK, MIX_LINE), ([506.0, 72.5], 18.0));
        }
        if apps.is_empty() {
            let hint = "Apps appear here while they have sound.";
            self.write([270.0, 138.0], 480.0, hint, (12.5, 500, MUTED), Middle);
        }
        for (index, app) in apps.iter().skip(d.mix_offset).take(MIX_ROWS).enumerate() {
            self.app_row(v, d, app, mix_row(index));
        }
        if apps.len() > MIX_ROWS {
            let (top, bottom) = (mix_row(0)[1], mix_row(MIX_ROWS - 1)[3]);
            let part = |n: usize| (bottom - top) * n as f32 / apps.len() as f32;
            let start = top + part(d.mix_offset);
            self.card([525.0, start, 528.0, start + part(MIX_ROWS)], 1.5, MUTED);
        }
    }

    fn app_row(&self, v: &View<'_>, d: &Dashboard, app: &App, bounds: [f32; 4]) {
        let [left, top, _, bottom] = bounds;
        let y = (top + bottom) / 2.0;
        self.card(bounds, 11.0, CARD);
        let picture = app
            .icon
            .as_ref()
            .and_then(|art| self.pictures.iter().find(|(old, _)| Arc::ptr_eq(art, old)));
        let muted = d.loudness(Channel::App(app.key)).is_some_and(|l| l.1);
        let alpha = if muted { 0.45 } else { 1.0 };
        if let Some((art, brush)) = picture {
            let at = [left + 9.0, y - PICTURE / 2.0];
            self.picture(art, brush, at, PICTURE, 4.0, alpha);
        } else {
            let ink = self.ink(SOFT);
            self.icon(Icon::Display, [left + 20.0, y], 17.0, ink, alpha);
        }
        let ink = if muted { MUTED } else { WHITE };
        let style = (13.0, 600, ink);
        self.write_in([58.0, y + 4.6], 106.0, &app.name, style, Start, false);
        let channel = Channel::App(app.key);
        self.level(v, d, channel, (APP_TRACK, y), ([466.0, y + 4.6], 13.0));
        self.mute(v, d, channel, [495.0, y], 17.0);
    }

    pub(super) fn mute(
        &self,
        v: &View<'_>,
        d: &Dashboard,
        channel: Channel,
        at: [f32; 2],
        size: f32,
    ) {
        let [x, y] = at;
        let muted = d.loudness(channel).is_some_and(|loudness| loudness.1);
        let hot = d.fx.hover(Action::Mix(MixAction::Mute(channel)), v.now);
        self.glow([x - 15.0, y - 15.0, x + 15.0, y + 15.0], hot);
        let (icon, ink) = if muted {
            (Icon::Muted, SOUND)
        } else {
            (Icon::Speaker, if hot > 0.5 { WHITE } else { SOFT })
        };
        self.icon(icon, at, size, self.ink(ink), 1.0);
    }

    /// A slider along a line, and its number at a place.
    fn level(
        &self,
        v: &View<'_>,
        d: &Dashboard,
        channel: Channel,
        (track, y): (Range<f32>, f32),
        (at, size): ([f32; 2], f32),
    ) {
        let Some((level, muted)) = d.loudness(channel) else {
            return;
        };
        let action = Action::Mix(MixAction::Level(channel));
        let held = d.mix_drag.is_some_and(|(held, _)| held == channel);
        let grown = if held { 1.0 } else { d.fx.hover(action, v.now) };
        let fill = if muted { MUTED } else { SOUND };
        self.slider((&track, y), level, fill, grown);
        let (text, ink) = if muted {
            ("Muted".into(), MUTED)
        } else {
            (d.config.sound.number(level), WHITE)
        };
        let size = if muted { size.min(13.0) } else { size };
        self.write(at, 60.0, &text, (size, 700, ink), End);
    }

    /// A level along a line. The knob grows while the pointer is there.
    pub(super) fn slider(&self, (track, y): (&Range<f32>, f32), level: f32, fill: u32, grown: f32) {
        let x = track.start + (track.end - track.start) * level;
        // High contrast needs an outlined track to set it apart from the fill.
        let base = if self.contrast.is_some() {
            SURFACE
        } else {
            LINE
        };
        self.card([track.start, y - 2.5, track.end, y + 2.5], 2.5, base);
        if x - track.start >= 1.0 {
            self.card([track.start, y - 2.5, x, y + 2.5], 2.5, fill);
        }
        let r = 5.0 + 1.5 * grown;
        self.card([x - r, y - r, x + r, y + r], r, WHITE);
    }
}
