//! Colors of the themes, shared by the notch and its Settings.
//!
//! Both are drawn in grays on black. A theme maps those grays to its own scale, so no other
//! place has to know about it. Everything with a hue keeps its meaning.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Black,
    Graphite,
    Midnight,
    Forest,
    Plum,
    Light,
    /// Drawn like black. What shines through is up to the window.
    Glass,
}

fn mix(from: u32, to: u32, part: f32) -> u32 {
    let channel = |shift: u32| {
        let [a, b] = [from, to].map(|rgb| (rgb >> shift & 255) as f32);
        ((a + (b - a) * part).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

impl Theme {
    /// A name from another version gives the default.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "graphite" => Self::Graphite,
            "midnight" => Self::Midnight,
            "forest" => Self::Forest,
            "plum" => Self::Plum,
            "light" => Self::Light,
            "glass" => Self::Glass,
            _ => Self::Black,
        }
    }

    /// Both ends of the scale: what black and white become.
    #[must_use]
    pub fn ends(self) -> (u32, u32) {
        match self {
            Self::Black | Self::Glass => (0x000000, 0xffffff),
            Self::Graphite => (0x1c1d21, 0xffffff),
            Self::Midnight => (0x0a1330, 0xffffff),
            Self::Forest => (0x0a2018, 0xffffff),
            Self::Plum => (0x230f2e, 0xffffff),
            Self::Light => (0xf6f6f9, 0x15151b),
        }
    }

    #[must_use]
    pub fn shade(self, rgb: u32) -> u32 {
        let parts = [16, 8, 0].map(|shift| rgb >> shift & 255);
        let (low, high) = (parts.iter().min(), parts.iter().max());
        let gray = high.unwrap_or(&0) - low.unwrap_or(&0) <= 16;
        match self {
            Self::Black | Self::Glass => rgb,
            _ if gray => {
                let (black, white) = self.ends();
                mix(black, white, parts.iter().sum::<u32>() as f32 / 765.0)
            }
            // Bright colors are made for a dark background.
            Self::Light => mix(rgb, 0, 0.24),
            _ => rgb,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::THEMES;

    #[test]
    fn grays_follow_the_theme_and_colors_keep_their_meaning() {
        for name in THEMES {
            let theme = Theme::from_name(name);
            let (black, white) = theme.ends();
            assert_eq!((theme.shade(0), theme.shade(0xffffff)), (black, white));
            assert_eq!(name == "black", theme == Theme::Black, "{name}");
        }
        assert_eq!(Theme::Black.shade(0x171719), 0x171719);
        assert_eq!(Theme::Midnight.shade(0xff9f45), 0xff9f45);
        // Supporting text stays readable on both ends of the scale.
        let light = |rgb: u32| (rgb >> 8 & 255) as i32;
        for theme in [Theme::Graphite, Theme::Midnight, Theme::Light] {
            let gap = light(theme.shade(0xa3a3a3)) - light(theme.shade(0x171719));
            assert!(gap.abs() > 110, "{theme:?}: {gap}");
        }
    }
}
