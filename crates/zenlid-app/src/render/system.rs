//! The System page.

use super::{
    icons::Icon,
    r#type::Anchor::{Middle, Start},
    *,
};
use crate::dashboard::{Action, Dashboard, gauge};
use zenlid_core::system::{Level, SPAN};

pub(super) const SYSTEM: u32 = 0x4fd1c5;
const CRITICAL: u32 = 0xff5a4f;
const SOFT: u32 = 0xcbcbd1;

impl Renderer {
    pub(super) fn system(&self, v: &View<'_>, d: &Dashboard) {
        let mut empty = true;
        for (index, part) in d.system.parts().enumerate() {
            let Some(card) = d.system.card(part) else {
                continue;
            };
            empty = false;
            let bounds = gauge(index);
            let [l, t, r, _] = bounds;
            self.card(bounds, 13.0, CARD);
            self.glow(bounds, d.fx.hover(Action::Gauge(part), v.now));
            let x = l + 14.0;
            self.write([x, t + 22.0], 100.0, &card.title, (12.0, 500, SOFT), Start);
            if d.system.switchable(part) {
                let x = x + self.fonts.measure(&card.title, 12.0, 500).ceil() + 11.0;
                self.icon(Icon::Switch, [x, t + 18.0], 11.0, self.ink(MUTED), 1.0);
            }
            let ink = match card.level {
                Level::Normal => WHITE,
                Level::High => ACCENT,
                Level::Critical => CRITICAL,
            };
            let value = format!("{}%", card.percent);
            self.write([x, t + 46.0], 100.0, &value, (19.0, 650, ink), Start);
            self.write(
                [x, t + 65.0],
                118.0,
                &card.detail,
                (12.0, 500, MUTED),
                Start,
            );
            self.graph([r - 112.0, t + 20.0, r - 14.0, t + 62.0], &card.line);
        }
        if empty {
            let text = "Reading your PC…";
            self.write([270.0, 137.0], 460.0, text, (13.0, 500, MUTED), Middle);
        }
    }

    /// The newest reading sits at the right edge.
    fn graph(&self, [l, t, r, b]: [f32; 4], line: &[f32]) {
        let step = (r - l) / (SPAN - 1) as f32;
        let start = r - step * line.len().saturating_sub(1) as f32;
        let at = |index: usize, value: f32| {
            let mut point = D2D1_ELLIPSE::default().point;
            point.X = start + step * index as f32;
            point.Y = b - (b - t) * value;
            point
        };
        // SAFETY: The current batch, brush and stroke style belong to this context's factory.
        unsafe {
            self.brush.SetColor(&color(self.ink(SYSTEM)));
            for (index, pair) in line.windows(2).enumerate() {
                let (from, to) = (at(index, pair[0]), at(index + 1, pair[1]));
                self.target
                    .DrawLine(from, to, &self.brush, 1.7, self.icons.round());
            }
        }
    }
}
