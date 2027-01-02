//! The volume, Caps Lock, the battery and screenshots, for a moment after they changed.

use super::{
    icons::Icon,
    r#type::Anchor::{End, Start},
    *,
};
use crate::{dashboard::Dashboard, hud::Level};
use std::f32::consts::PI;
use zenlid_core::battery::Battery;

const ON: u32 = 0x5fd38a;
const EMPTY: u32 = 0xff5a4f;
const SOFT: u32 = 0xcbcbd1;
const MIDDLE: f32 = 26.0;
const BAR: [f32; 2] = [60.0, 212.0];
const SWITCH: [f32; 4] = [226.0, MIDDLE - 10.0, 262.0, MIDDLE + 10.0];
/// The waves of the speaker on the grid of the icons: center, radius, half their angle, and
/// from which level to which they grow.
const WAVES: [[f32; 5]; 2] = [[12.65, 4.5, 0.73, 0.0, 0.3], [12.98, 8.5, 0.78, 0.35, 0.8]];

impl Renderer {
    pub(super) fn hud(&self, v: &View<'_>, d: &Dashboard) {
        let Some(hud) = &d.hud else { return };
        let t = d.fx.hud(v.now);
        let [level, mute] = hud.loudness(t);
        match hud.level {
            Level::Volume(..) => self.volume(d, level, mute),
            Level::Battery(battery) => self.battery(battery, level, t),
            Level::Shot { saved, copied } => self.shot_hud(saved, copied, t),
            Level::CapsLock(on) => self.caps_lock(on, level, t),
        }
    }

    /// The camera flashes once.
    fn shot_hud(&self, saved: bool, copied: bool, t: f32) {
        let flash = (PI * t.min(1.0)).sin();
        let (ink, text) = if saved {
            (
                ON,
                if copied {
                    "Screenshot copied"
                } else {
                    "Screenshot saved"
                },
            )
        } else {
            (WARN, "Screenshot not saved")
        };
        let size = 21.0 * (1.0 + 0.16 * flash);
        self.icon(Icon::Camera, [34.0, MIDDLE], size, self.ink(ink), 1.0);
        let style = (14.0, 650, WHITE);
        self.write([58.0, MIDDLE + 4.9], 216.0, text, style, Start);
    }

    /// It fills up to its charge. A low one blinks twice first.
    fn battery(&self, battery: Battery, level: f32, t: f32) {
        let (tone, text) = if battery.plugged {
            (ON, "Plugged in")
        } else if battery.almost_empty() {
            (EMPTY, "Almost empty")
        } else if battery.low() {
            (WARN, "Battery low")
        } else {
            (WHITE, "On battery")
        };
        let ink = self.ink(tone);
        let [left, right] = [20.0, 46.0];
        let (top, bottom) = (MIDDLE - 7.5, MIDDLE + 7.5);
        let shell = D2D1_ROUNDED_RECT {
            rect: rect([left, top, right, bottom]),
            radiusX: 4.0,
            radiusY: 4.0,
        };
        // SAFETY: The batch and brush belong to this context.
        unsafe {
            self.brush.SetColor(&color(ink));
            self.target
                .DrawRoundedRectangle(&shell, &self.brush, 1.7, None);
        }
        let tip = [right + 1.8, MIDDLE - 2.6, right + 3.8, MIDDLE + 2.6];
        self.fill_card(tip, 1.0, ink, 1.0);
        let end = left + 2.8 + (right - left - 5.6) * level.max(0.08);
        let blink = if battery.low() {
            1.0 - 0.7 * (PI * 2.0 * t.min(1.0)).sin().abs()
        } else {
            1.0
        };
        let fill = [left + 2.8, top + 2.8, end, bottom - 2.8];
        self.fill_card(fill, 1.8, ink, blink);
        let base = MIDDLE + 4.9;
        self.write([60.0, base], 130.0, text, (14.0, 650, WHITE), Start);
        let mut edge = 266.0;
        if battery.plugged {
            self.icon(Icon::Bolt, [258.0, MIDDLE], 17.0, ink, 1.0);
            edge = 244.0;
        }
        let number = format!("{}%", battery.percent);
        let number_ink = if battery.low() { tone } else { WHITE };
        self.write([edge, base], 50.0, &number, (13.0, 650, number_ink), End);
    }

    fn volume(&self, d: &Dashboard, level: f32, mute: f32) {
        let size = 22.0;
        let ink = self.ink(WHITE);
        let at = |x: f32, y: f32| {
            [
                32.0 + (x - 12.0) * size / 24.0,
                MIDDLE + (y - 12.0) * size / 24.0,
            ]
        };
        let line = 1.9 * size / 24.0;
        self.icon(Icon::Horn, [32.0, MIDDLE], size, ink, 1.0);
        for [x, radius, half, from, to] in WAVES {
            let half = half * ((level - from) / (to - from)).clamp(0.0, 1.0) * (1.0 - mute);
            if half > 0.05 {
                let size = [radius * size / 24.0; 2];
                self.bend(at(x, 12.0), size, [-half, half], line, ink);
            }
        }
        if mute > 0.05 {
            // The cross is drawn from the top down.
            for [from, to] in [[16.0, 22.0], [22.0, 16.0]] {
                let end = at(from + (to - from) * mute, 9.0 + 6.0 * mute);
                self.streak(at(from, 9.0), end, line, ink, 1.0);
            }
        }
        let [left, right] = BAR;
        self.card([left, MIDDLE - 3.0, right, MIDDLE + 3.0], 3.0, SURFACE);
        let end = left + (right - left) * level;
        if level > 0.0 {
            let bounds = [left, MIDDLE - 3.0, end.max(left + 6.0), MIDDLE + 3.0];
            self.fill_card(bounds, 3.0, ink, 1.0 - 0.6 * mute);
        }
        let (text, ink) = if mute > 0.5 {
            ("Muted".into(), MUTED)
        } else {
            (d.config.sound.number(level), WHITE)
        };
        self.write([266.0, MIDDLE + 4.7], 50.0, &text, (13.0, 650, ink), End);
    }

    /// The key jumps while its switch slides over.
    fn caps_lock(&self, on: bool, slide: f32, t: f32) {
        let jump = (PI * (t / 0.8).min(1.0)).sin();
        let ink = self.ink(if on { ON } else { SOFT });
        let at = [32.0, MIDDLE - 2.0 * jump];
        self.icon(Icon::CapsLock, at, 20.0 * (1.0 + 0.18 * jump), ink, 1.0);
        let base = MIDDLE + 4.9;
        self.write([54.0, base], 110.0, "Caps Lock", (14.0, 650, WHITE), Start);
        let state = if on { "On" } else { "Off" };
        self.write([216.0, base], 40.0, state, (13.0, 600, SOFT), End);
        let [left, top, right, bottom] = SWITCH;
        self.card(SWITCH, 10.0, SURFACE);
        let (fill, knob) = self.contrast.map_or((self.ink(ON), WHITE | SOLID), |c| {
            (c.selection, if on { c.selected_text } else { c.text })
        });
        self.fill_card(SWITCH, 10.0, fill, slide);
        let x = left + 10.0 + (right - left - 20.0) * slide;
        // It stretches on its way.
        let wide = 7.5 + 2.5 * (PI * slide).sin();
        self.fill_card(
            [x - wide, top + 2.5, x + wide, bottom - 2.5],
            7.5,
            knob,
            1.0,
        );
    }
}
