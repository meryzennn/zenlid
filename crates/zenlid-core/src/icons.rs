//! Original line icons and the Zenlid mark, as data for any renderer.

use Step::{Arc, Close, Line, Move};

#[derive(Clone, Copy)]
pub enum Icon {
    Agents,
    Music,
    Settings,
    Previous,
    Next,
    Play,
    Pause,
    Shuffle,
    Repeat,
    RepeatOne,
    Speaker,
    Muted,
    Pin,
    Pinned,
    Switch,
    Left,
    Right,
    Display,
    About,
    Timer,
    Shelf,
    Down,
    Close,
    System,
    Sun,
    Moon,
    Cloud,
    CloudSun,
    Rain,
    Snow,
    Storm,
    Fog,
    Lyrics,
    Claude,
    Codex,
    Antigravity,
    Omp,
}

/// Every icon, in the order of its discriminant.
pub const ALL: [Icon; 37] = [
    Icon::Agents,
    Icon::Music,
    Icon::Settings,
    Icon::Previous,
    Icon::Next,
    Icon::Play,
    Icon::Pause,
    Icon::Shuffle,
    Icon::Repeat,
    Icon::RepeatOne,
    Icon::Speaker,
    Icon::Muted,
    Icon::Pin,
    Icon::Pinned,
    Icon::Switch,
    Icon::Left,
    Icon::Right,
    Icon::Display,
    Icon::About,
    Icon::Timer,
    Icon::Shelf,
    Icon::Down,
    Icon::Close,
    Icon::System,
    Icon::Sun,
    Icon::Moon,
    Icon::Cloud,
    Icon::CloudSun,
    Icon::Rain,
    Icon::Snow,
    Icon::Storm,
    Icon::Fog,
    Icon::Lyrics,
    Icon::Claude,
    Icon::Codex,
    Icon::Antigravity,
    Icon::Omp,
];

#[derive(Clone, Copy)]
pub enum Step {
    Move(f32, f32),
    Line(f32, f32),
    /// End point, radii and whether this is the longer way around. Always clockwise.
    Arc(f32, f32, f32, f32, bool),
    Close,
}

impl Icon {
    #[must_use]
    pub fn filled(self) -> bool {
        matches!(
            self,
            Self::Previous | Self::Next | Self::Play | Self::Pause | Self::Pinned
        )
    }

    /// Drawing steps on a 24 by 24 grid.
    #[must_use]
    pub fn steps(self) -> &'static [&'static [Step]] {
        const SPEAKER: &[Step] = &[
            Move(2.0, 10.0),
            Line(6.0, 10.0),
            Line(12.0, 5.0),
            Line(12.0, 19.0),
            Line(6.0, 14.0),
            Line(2.0, 14.0),
            Close,
        ];
        const REPEAT: &[Step] = &[
            Move(4.0, 11.0),
            Line(4.0, 9.0),
            Arc(7.0, 6.0, 3.0, 3.0, false),
            Line(20.0, 6.0),
            Move(17.0, 3.0),
            Line(20.0, 6.0),
            Line(17.0, 9.0),
            Move(20.0, 13.0),
            Line(20.0, 15.0),
            Arc(17.0, 18.0, 3.0, 3.0, false),
            Line(4.0, 18.0),
            Move(7.0, 15.0),
            Line(4.0, 18.0),
            Line(7.0, 21.0),
        ];
        /// A cloud with room for rain, snow or lightning below.
        const HIGH_CLOUD: &[Step] = &[
            Move(7.0, 15.0),
            Arc(7.0, 7.5, 3.75, 3.75, false),
            Arc(16.5, 6.0, 5.2, 5.2, false),
            Arc(17.5, 15.0, 4.55, 4.55, false),
            Close,
        ];
        match self {
            Self::Sun => &[&[
                Move(12.0, 7.5),
                Arc(12.0, 16.5, 4.5, 4.5, false),
                Arc(12.0, 7.5, 4.5, 4.5, false),
                Close,
                Move(12.0, 2.0),
                Line(12.0, 4.0),
                Move(12.0, 20.0),
                Line(12.0, 22.0),
                Move(2.0, 12.0),
                Line(4.0, 12.0),
                Move(20.0, 12.0),
                Line(22.0, 12.0),
                Move(4.9, 4.9),
                Line(6.3, 6.3),
                Move(17.7, 17.7),
                Line(19.1, 19.1),
                Move(19.1, 4.9),
                Line(17.7, 6.3),
                Move(6.3, 17.7),
                Line(4.9, 19.1),
            ]],
            Self::Moon => &[&[
                Move(20.0, 14.5),
                Arc(9.5, 4.0, 8.5, 8.5, true),
                Move(20.0, 14.5),
                Arc(9.5, 4.0, 9.0, 9.0, false),
            ]],
            Self::Cloud => &[&[
                Move(7.0, 19.0),
                Arc(7.0, 11.0, 4.0, 4.0, false),
                Arc(16.5, 9.5, 5.2, 5.2, false),
                Arc(17.5, 19.0, 4.8, 4.8, false),
                Close,
            ]],
            Self::CloudSun => &[&[
                Move(6.0, 21.0),
                Arc(6.0, 14.0, 3.5, 3.5, false),
                Arc(14.0, 13.0, 4.4, 4.4, false),
                Arc(15.0, 21.0, 4.05, 4.05, false),
                Close,
                Move(11.7, 7.4),
                Arc(18.7, 11.4, 4.1, 4.1, false),
                Move(15.5, 1.5),
                Line(15.5, 2.6),
                Move(21.0, 3.5),
                Line(20.2, 4.3),
                Move(23.0, 9.0),
                Line(22.0, 9.0),
                Move(9.6, 3.6),
                Line(10.4, 4.4),
            ]],
            Self::Rain => &[
                HIGH_CLOUD,
                &[
                    Move(8.0, 18.5),
                    Line(7.0, 21.5),
                    Move(12.5, 18.5),
                    Line(11.5, 21.5),
                    Move(17.0, 18.5),
                    Line(16.0, 21.5),
                ],
            ],
            Self::Snow => &[
                HIGH_CLOUD,
                &[
                    Move(7.5, 18.6),
                    Line(7.5, 18.7),
                    Move(12.0, 21.4),
                    Line(12.0, 21.5),
                    Move(16.5, 18.6),
                    Line(16.5, 18.7),
                ],
            ],
            Self::Storm => &[
                HIGH_CLOUD,
                &[
                    Move(12.8, 16.8),
                    Line(10.8, 19.4),
                    Line(13.4, 19.4),
                    Line(11.4, 22.2),
                ],
            ],
            Self::Fog => &[&[
                Move(7.0, 6.0),
                Line(17.0, 6.0),
                Move(3.0, 10.0),
                Line(18.0, 10.0),
                Move(6.0, 14.0),
                Line(21.0, 14.0),
                Move(7.0, 18.0),
                Line(16.0, 18.0),
            ]],
            Self::Agents => &[&[
                Move(3.0, 6.0),
                Line(21.0, 6.0),
                Line(21.0, 18.0),
                Line(3.0, 18.0),
                Close,
                Move(7.0, 10.0),
                Line(9.0, 12.0),
                Line(7.0, 14.0),
                Move(12.0, 14.0),
                Line(16.0, 14.0),
            ]],
            Self::Music => &[&[
                Move(9.0, 17.0),
                Line(9.0, 5.0),
                Line(21.0, 3.0),
                Line(21.0, 15.0),
                Move(9.0, 9.0),
                Line(21.0, 7.0),
                Move(9.0, 17.0),
                Arc(2.0, 17.0, 3.5, 3.0, false),
                Arc(9.0, 17.0, 3.5, 3.0, false),
                Close,
                Move(21.0, 15.0),
                Arc(14.0, 15.0, 3.5, 3.0, false),
                Arc(21.0, 15.0, 3.5, 3.0, false),
                Close,
            ]],
            Self::Settings => &[&[
                Move(10.0, 2.0),
                Line(14.0, 2.0),
                Line(14.7, 5.0),
                Line(17.0, 6.3),
                Line(19.8, 5.4),
                Line(21.8, 8.9),
                Line(19.5, 10.9),
                Line(19.5, 13.2),
                Line(21.8, 15.2),
                Line(19.8, 18.6),
                Line(17.0, 17.6),
                Line(14.7, 19.0),
                Line(14.0, 22.0),
                Line(10.0, 22.0),
                Line(9.3, 19.0),
                Line(7.0, 17.6),
                Line(4.2, 18.6),
                Line(2.2, 15.2),
                Line(4.5, 13.2),
                Line(4.5, 10.9),
                Line(2.2, 8.9),
                Line(4.2, 5.4),
                Line(7.0, 6.3),
                Line(9.3, 5.0),
                Close,
                Move(15.5, 12.0),
                Arc(8.5, 12.0, 3.5, 3.5, false),
                Arc(15.5, 12.0, 3.5, 3.5, false),
                Close,
            ]],
            Self::Previous => &[&[
                Move(20.0, 5.0),
                Line(9.0, 12.0),
                Line(20.0, 19.0),
                Close,
                Move(7.0, 5.0),
                Line(5.0, 5.0),
                Line(5.0, 19.0),
                Line(7.0, 19.0),
                Close,
            ]],
            Self::Next => &[&[
                Move(4.0, 5.0),
                Line(15.0, 12.0),
                Line(4.0, 19.0),
                Close,
                Move(17.0, 5.0),
                Line(19.0, 5.0),
                Line(19.0, 19.0),
                Line(17.0, 19.0),
                Close,
            ]],
            Self::Play => &[&[Move(8.0, 4.5), Line(20.0, 12.0), Line(8.0, 19.5), Close]],
            Self::Pause => &[&[
                Move(6.0, 4.0),
                Line(10.0, 4.0),
                Line(10.0, 20.0),
                Line(6.0, 20.0),
                Close,
                Move(14.0, 4.0),
                Line(18.0, 4.0),
                Line(18.0, 20.0),
                Line(14.0, 20.0),
                Close,
            ]],
            Self::Shuffle => &[&[
                Move(3.0, 7.0),
                Line(7.0, 7.0),
                Line(17.0, 17.0),
                Line(21.0, 17.0),
                Move(18.0, 14.0),
                Line(21.0, 17.0),
                Line(18.0, 20.0),
                Move(3.0, 17.0),
                Line(7.0, 17.0),
                Line(10.0, 14.0),
                Move(14.0, 10.0),
                Line(17.0, 7.0),
                Line(21.0, 7.0),
                Move(18.0, 4.0),
                Line(21.0, 7.0),
                Line(18.0, 10.0),
            ]],
            Self::Repeat => &[REPEAT],
            Self::RepeatOne => &[
                REPEAT,
                &[Move(10.8, 10.8), Line(12.3, 9.8), Line(12.3, 14.4)],
            ],
            Self::Speaker => &[
                SPEAKER,
                &[
                    Move(16.0, 9.0),
                    Arc(16.0, 15.0, 4.5, 4.5, false),
                    Move(19.0, 6.0),
                    Arc(19.0, 18.0, 8.5, 8.5, false),
                ],
            ],
            Self::Muted => &[
                SPEAKER,
                &[
                    Move(16.0, 9.0),
                    Line(22.0, 15.0),
                    Move(22.0, 9.0),
                    Line(16.0, 15.0),
                ],
            ],
            Self::Pin | Self::Pinned => &[&[
                Move(8.0, 4.0),
                Line(16.0, 4.0),
                Line(15.0, 11.0),
                Line(19.0, 15.0),
                Line(5.0, 15.0),
                Line(9.0, 11.0),
                Close,
                Move(12.0, 15.0),
                Line(12.0, 21.0),
            ]],
            Self::Switch => &[&[
                Move(4.0, 8.0),
                Line(20.0, 8.0),
                Move(16.0, 4.0),
                Line(20.0, 8.0),
                Line(16.0, 12.0),
                Move(20.0, 16.0),
                Line(4.0, 16.0),
                Move(8.0, 12.0),
                Line(4.0, 16.0),
                Line(8.0, 20.0),
            ]],
            Self::Left => &[&[Move(15.0, 5.0), Line(8.0, 12.0), Line(15.0, 19.0)]],
            Self::Right => &[&[Move(9.0, 5.0), Line(16.0, 12.0), Line(9.0, 19.0)]],
            Self::Display => &[&[
                Move(3.0, 4.0),
                Line(21.0, 4.0),
                Line(21.0, 16.0),
                Line(3.0, 16.0),
                Close,
                Move(12.0, 16.0),
                Line(12.0, 20.0),
                Move(8.0, 20.0),
                Line(16.0, 20.0),
            ]],
            Self::About => &[&[
                Move(21.0, 12.0),
                Arc(3.0, 12.0, 9.0, 9.0, false),
                Arc(21.0, 12.0, 9.0, 9.0, false),
                Close,
                Move(12.0, 11.0),
                Line(12.0, 16.5),
                Move(12.0, 7.6),
                Line(12.0, 7.7),
            ]],
            Self::Lyrics => &[
                // A speech bubble with an opening quotation mark.
                &[
                    Move(6.0, 3.5),
                    Line(18.0, 3.5),
                    Arc(21.5, 7.0, 3.5, 3.5, false),
                    Line(21.5, 14.0),
                    Arc(18.0, 17.5, 3.5, 3.5, false),
                    Line(11.5, 17.5),
                    Line(7.0, 21.5),
                    Line(7.0, 17.5),
                    Line(6.0, 17.5),
                    Arc(2.5, 14.0, 3.5, 3.5, false),
                    Line(2.5, 7.0),
                    Arc(6.0, 3.5, 3.5, 3.5, false),
                    Close,
                ],
                &[
                    Move(10.4, 7.6),
                    Line(8.4, 10.8),
                    Line(8.4, 12.8),
                    Line(10.0, 12.8),
                    Line(10.0, 10.8),
                    Line(8.4, 10.8),
                    Move(16.0, 7.6),
                    Line(14.0, 10.8),
                    Line(14.0, 12.8),
                    Line(15.6, 12.8),
                    Line(15.6, 10.8),
                    Line(14.0, 10.8),
                ],
            ],
            // Plain signs of our own that tell the agents apart, not their logos.
            Self::Claude => &[&[
                Move(12.0, 3.0),
                Line(12.0, 21.0),
                Move(4.2, 7.5),
                Line(19.8, 16.5),
                Move(4.2, 16.5),
                Line(19.8, 7.5),
            ]],
            Self::Codex => &[&[
                Move(5.0, 6.0),
                Line(11.0, 12.0),
                Line(5.0, 18.0),
                Move(13.0, 18.0),
                Line(20.0, 18.0),
            ]],
            Self::Antigravity => &[&[
                Move(4.0, 17.0),
                Line(12.0, 3.5),
                Line(20.0, 17.0),
                Move(9.0, 20.5),
                Line(15.0, 20.5),
            ]],
            Self::Omp => &[&[
                Move(4.0, 7.0),
                Line(20.0, 7.0),
                Move(8.5, 7.0),
                Line(8.5, 19.0),
                Move(15.5, 7.0),
                Line(15.5, 16.5),
                Line(18.0, 19.0),
            ]],
            Self::Timer => &[&[
                Move(12.0, 7.0),
                Arc(12.0, 22.0, 7.5, 7.5, false),
                Arc(12.0, 7.0, 7.5, 7.5, false),
                Close,
                Move(9.0, 2.0),
                Line(15.0, 2.0),
                Move(12.0, 2.0),
                Line(12.0, 6.0),
                Move(18.0, 8.0),
                Line(20.0, 6.0),
                Move(12.0, 10.0),
                Line(12.0, 15.0),
                Line(15.0, 16.0),
            ]],
            Self::Shelf => &[&[
                Move(2.0, 9.0),
                Line(2.0, 5.0),
                Arc(3.0, 4.0, 1.0, 1.0, false),
                Line(9.0, 4.0),
                Line(12.0, 7.0),
                Line(21.0, 7.0),
                Line(22.0, 9.0),
                Line(22.0, 19.0),
                Line(21.0, 20.0),
                Line(3.0, 20.0),
                Line(2.0, 19.0),
                Close,
                Move(2.0, 12.0),
                Line(8.0, 12.0),
                Line(10.0, 15.0),
                Line(14.0, 15.0),
                Line(16.0, 12.0),
                Line(22.0, 12.0),
            ]],
            Self::Down => &[&[
                Move(12.0, 3.0),
                Line(12.0, 14.0),
                Move(7.0, 9.0),
                Line(12.0, 14.0),
                Line(17.0, 9.0),
                Move(4.0, 16.0),
                Line(4.0, 20.0),
                Line(20.0, 20.0),
                Line(20.0, 16.0),
            ]],
            Self::Close => &[&[
                Move(5.0, 5.0),
                Line(19.0, 19.0),
                Move(19.0, 5.0),
                Line(5.0, 19.0),
            ]],
            Self::System => &[&[
                Move(3.0, 18.0),
                Line(3.0, 13.0),
                Move(9.0, 18.0),
                Line(9.0, 6.0),
                Move(15.0, 18.0),
                Line(15.0, 9.0),
                Move(21.0, 18.0),
                Line(21.0, 3.0),
            ]],
        }
    }
}

/// The accent ring and dot as straight-alpha BGRA rows for a square icon.
#[must_use]
pub fn mark(size: u32) -> Vec<u8> {
    let scale = size as f32 / 16.0;
    let center = (size as f32 - 1.0) / 2.0;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let distance = (x as f32 - center).hypot(y as f32 - center);
            let ring = scale - (distance - 6.0 * scale).abs();
            let dot = 2.25 * scale - distance;
            let alpha = (ring.max(dot) + 0.5).clamp(0.0, 1.0) * 255.0;
            pixels.extend_from_slice(&[0x45, 0x9f, 0xff, alpha as u8]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_indexed_by_discriminant_and_stay_on_the_grid() {
        for (index, icon) in ALL.into_iter().enumerate() {
            assert_eq!(icon as usize, index);
            for step in icon.steps().iter().copied().flatten() {
                if let Move(x, y) | Line(x, y) | Arc(x, y, ..) = *step {
                    assert!((0.0..=24.0).contains(&x) && (0.0..=24.0).contains(&y));
                }
            }
        }
    }
}
