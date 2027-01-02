//! The Control Center: switches, volume, brightness and the song.
//! And the drawer of the bar.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Middle, Start},
    *,
};
use crate::{
    control::Power,
    dashboard::{
        Action, Control, Dashboard, MixAction, PLAYER_BUTTONS, Slider, Tile, drawer, drawer_cell,
        knob_track, slider_bar,
    },
    mixer::Channel,
};

pub(super) const CONTROL: u32 = 0x3f8cff;
/// The part of a slider that is still free.
const TRACK: u32 = 0x3a3a3f;
const SOFT: u32 = 0xcbcbd1;

impl Renderer {
    /// The tabs that have no room in the bar, over the page.
    pub(super) fn drawer(&self, v: &View<'_>, d: &Dashboard, footer: f32) {
        let open = d.fx.drawer(v.now);
        let count = d.more().count();
        if open == 0.0 || count == 0 {
            return;
        }
        let drop = 6.0 * (1.0 - open);
        let bounds = drawer(count, footer);
        self.nudge(0.0, drop);
        self.faded(open, |s| {
            let round = if s.theme.edge() == Edge::Soft {
                16.0
            } else {
                EDGE_RADIUS
            };
            // Cards are a wash on glass, so the page would show through without this.
            s.fill_card(bounds, round, s.tone(0) | SOLID, 1.0);
            s.card(bounds, 16.0, CARD);
            for (i, page) in d.more().enumerate() {
                let cell = drawer_cell(bounds, i);
                let x = (cell[0] + cell[2]) / 2.0;
                if page == v.page {
                    s.card(
                        [cell[0] + 1.0, cell[1], cell[2] - 1.0, cell[3]],
                        12.0,
                        SURFACE,
                    );
                }
                s.glow(cell, d.fx.hover(Action::Page(page), v.now));
                let (icon, accent) = live::look(page);
                s.icon(icon, [x, cell[1] + 18.0], 18.0, s.ink(accent), 1.0);
                let style = (10.5, 550, SOFT);
                s.write([x, cell[1] + 41.0], 70.0, page.name(), style, Middle);
            }
        });
        self.nudge(0.0, -drop);
    }

    pub(super) fn control(&mut self, v: &View<'_>, d: &Dashboard) {
        if d.controls.is_none() {
            let style = (16.0, 600, WHITE);
            self.icon(Icon::Sliders, [270.0, 83.0], 28.0, self.ink(MUTED), 1.0);
            self.write([270.0, 127.0], 480.0, "Asking Windows…", style, Middle);
            return;
        }
        for (tile, bounds) in d.tiles() {
            self.tile(v, d, tile, bounds);
        }
        for (slider, card) in d.sliders() {
            self.thick_slider(v, d, slider, card);
        }
        if let Some(card) = d.player_card() {
            self.player(v, d, card);
        }
    }

    fn tile(&self, v: &View<'_>, d: &Dashboard, tile: Tile, bounds: [f32; 4]) {
        let [left, top, right, bottom] = bounds;
        let y = (top + bottom) / 2.0;
        self.card(bounds, 14.0, CARD);
        self.glow(bounds, d.fx.hover(tile.action(), v.now));
        let (icon, name) = match tile {
            Tile::Wifi => (Icon::Wifi, "Wi-Fi"),
            Tile::Bluetooth => (Icon::Bluetooth, "Bluetooth"),
            Tile::Dark => (Icon::Moon, "Dark mode"),
            Tile::Shot => (Icon::Camera, "Screenshot"),
            Tile::Lock => (Icon::Lock, "Lock"),
        };
        let power = d.power(tile);
        let detail = match (tile, power) {
            (_, Some(Power::On)) => "On",
            (_, Some(Power::Off)) => "Off",
            (_, Some(Power::Blocked)) => "Unavailable",
            (Tile::Shot, None) => "Screen or area",
            (_, None) => "Win+L",
        };
        let x = left + 27.0;
        let on = power == Some(Power::On);
        let mark = [x - 16.0, y - 16.0, x + 16.0, y + 16.0];
        self.card(mark, 16.0, if on { CONTROL } else { SURFACE });
        let ink = match self.contrast {
            // The mark is filled there with the color of the text.
            Some(contrast) if on => contrast.background,
            _ if on => WHITE,
            _ => self.ink(SOFT),
        };
        let alpha = if power == Some(Power::Blocked) {
            0.45
        } else {
            1.0
        };
        self.icon(icon, [x, y], 17.0, ink, alpha);
        let (x, room) = (left + 52.0, right - left - 60.0);
        self.write([x, y - 2.0], room, name, (13.0, 600, WHITE), Start);
        self.write([x, y + 14.0], room, detail, (11.5, 500, MUTED), Start);
    }

    /// An icon and a name, and below them a bar that fills up. Inside the bar, the knob would cross
    /// the icon at a low level.
    fn thick_slider(&self, v: &View<'_>, d: &Dashboard, slider: Slider, card: [f32; 4]) {
        let volume = d.device().map(|device| Channel::Device(device.key));
        let (name, icon, state) = match slider {
            Slider::Light(screen) => {
                let held = d.light_drag.is_some_and(|(key, _)| key == screen.key);
                let action = Action::Light(screen.key);
                (
                    "Display",
                    Icon::Sun,
                    Some((d.light(screen), false, held, action)),
                )
            }
            Slider::Volume => {
                let state = volume.and_then(|channel| {
                    let (level, muted) = d.loudness(channel)?;
                    let held = d.mix_drag.is_some_and(|(held, _)| held == channel);
                    Some((level, muted, held, Action::Mix(MixAction::Level(channel))))
                });
                ("Sound", Icon::Speaker, state)
            }
        };
        self.card(card, 14.0, CARD);
        let head = [card[0] + 20.0, card[1] + 15.5];
        self.icon(icon, head, 14.0, self.ink(SOFT), 1.0);
        let style = (12.5, 600, WHITE);
        self.write([card[0] + 32.0, card[1] + 19.5], 76.0, name, style, Start);
        if slider == Slider::Volume {
            // The name opens the volumes of the apps.
            let hot = d.fx.hover(Action::Page(Page::Sound), v.now);
            let x = card[0] + 39.0 + self.fonts.measure(name, 12.5, 600);
            let ink = self.ink(live::mix(MUTED, WHITE, hot));
            self.icon(Icon::Right, [x + 2.0 * hot, card[1] + 15.5], 11.0, ink, 1.0);
        }
        let bar = slider_bar(slider, card);
        let y = (bar[1] + bar[3]) / 2.0;
        // High contrast needs an outlined track to set it apart from the fill.
        let track = if self.contrast.is_some() {
            SURFACE
        } else {
            TRACK
        };
        self.card(bar, 11.0, track);
        let detail = match state {
            Some((_, true, ..)) => "Muted".into(),
            Some((level, ..)) => d.config.sound.number(level),
            None if d.mix.is_some() => "No device".into(),
            None => String::new(),
        };
        let at = [card[2] - 13.0, card[1] + 19.5];
        self.write(at, 64.0, &detail, (11.5, 550, MUTED), End);
        if let Some((level, muted, held, action)) = state {
            let way = knob_track(bar);
            let x = way.start + (way.end - way.start) * level;
            let fill = if muted { MUTED } else { WHITE };
            self.card([bar[0], bar[1], x + 11.0, bar[3]], 11.0, fill);
            // A faint edge keeps the knob apart from the fill of the same color.
            let hot = if held { 1.0 } else { d.fx.hover(action, v.now) };
            let edge = 11.0 + 0.5 + 0.8 * hot;
            self.card_alpha(
                [x - edge, y - 11.0, x + 11.0, y + 11.0],
                11.0,
                0,
                0.16 + 0.1 * hot,
            );
            self.card([x - 11.0, y - 11.0, x + 11.0, y + 11.0], 11.0, fill);
        }
        if slider == Slider::Volume
            && let Some(channel) = volume
        {
            let x = card[2] - 23.0;
            let muted = d.loudness(channel).is_some_and(|l| l.1);
            let mark = [x - 11.0, y - 11.0, x + 11.0, y + 11.0];
            self.card(mark, 11.0, if muted { CONTROL } else { track });
            self.glow(
                mark,
                d.fx.hover(Action::Mix(MixAction::Mute(channel)), v.now),
            );
            let ink = match self.contrast {
                Some(contrast) if muted => contrast.background,
                _ if muted => WHITE,
                _ => self.ink(SOFT),
            };
            self.icon(Icon::Muted, [x, y], 13.0, ink, 1.0);
        }
    }

    fn player(&mut self, v: &View<'_>, d: &Dashboard, card: [f32; 4]) {
        let [left, top, _, bottom] = card;
        let y = (top + bottom) / 2.0;
        let m = &d.audio;
        self.card(card, 14.0, CARD);
        self.glow(card, d.fx.hover(Action::Page(Page::Music), v.now));
        self.cover(d, v.now, left + 8.0, y - 18.0, 36.0);
        let title = if m.title.is_empty() { &m.app } else { &m.title };
        let artist = if m.artist.is_empty() {
            &m.app
        } else {
            &m.artist
        };
        self.write(
            [left + 55.0, y - 2.0],
            320.0,
            title,
            (13.0, 600, WHITE),
            Start,
        );
        self.write(
            [left + 55.0, y + 14.0],
            320.0,
            artist,
            (11.5, 500, MUTED),
            Start,
        );
        for (control, x) in PLAYER_BUTTONS {
            let action = Action::Player(m.generation, control);
            self.glow(
                [x - 17.0, y - 17.0, x + 17.0, y + 17.0],
                d.fx.hover(action, v.now),
            );
            let (icon, size) = match control {
                Control::Previous => (Icon::Previous, 17.0),
                Control::Next => (Icon::Next, 17.0),
                _ if m.playing => (Icon::Pause, 20.0),
                _ => (Icon::Play, 20.0),
            };
            // Filled icons overlap their own outline, so dim the color instead of the opacity.
            let (ink, alpha) = match (d.control(control), self.contrast) {
                (true, _) => (WHITE, 1.0),
                (false, None) => (0x55555a, 1.0),
                (false, Some(_)) => (WHITE, 0.35),
            };
            self.icon(icon, [x, y], size, self.ink(ink), alpha);
        }
    }
}
