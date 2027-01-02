//! The Control Center page, and the drawer with the tabs that have no room in the bar.

use super::*;
use crate::{
    control::{Power, Screen, Turn},
    render::panel_footer_top,
};
use zenlid_core::config::Tabs;

/// One tab in the drawer, and the space around all of them.
const CELL: [f32; 2] = [72.0, 50.0];
const PAD: f32 = 5.0;

const TOP: f32 = 49.0;
const GAP: f32 = 7.0;
const TILE: f32 = 50.0;
const SLIDER: f32 = 60.0;
const PLAYER: f32 = 52.0;
/// The buttons of the player with their horizontal centers.
pub const PLAYER_BUTTONS: [(Control, f32); 3] = [
    (Control::Previous, 424.0),
    (Control::Toggle, 461.0),
    (Control::Next, 498.0),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Wifi,
    Bluetooth,
    Dark,
    /// Opens the page with the screenshots.
    Shot,
    Lock,
}

impl Tile {
    pub fn action(self) -> Action {
        match self {
            Self::Shot => Action::Page(Page::Capture),
            tile => Action::Tile(tile),
        }
    }
}

/// One of several cards side by side, which share the width of the page.
fn cell(index: usize, count: usize, top: f32, height: f32) -> [f32; 4] {
    let width = (502.0 + GAP) / count as f32;
    let left = 19.0 + width * index as f32;
    [left, top, left + width - GAP, top + height]
}

/// The drawer with that many tabs. It stands above its button, the last one of the bar.
pub fn drawer(count: usize, footer: f32) -> [f32; 4] {
    let half = count as f32 * CELL[0] / 2.0 + PAD;
    let button =
        270.0 - 54.0 / 2.0 - 40.0 * (Tabs::BAR + 1) as f32 / 2.0 + 24.0 + 40.0 * Tabs::BAR as f32;
    let bottom = footer - 6.0;
    [
        button - half,
        bottom - CELL[1] - 2.0 * PAD,
        button + half,
        bottom,
    ]
}
pub fn drawer_cell([left, top, ..]: [f32; 4], index: usize) -> [f32; 4] {
    let x = left + PAD + CELL[0] * index as f32;
    [x, top + PAD, x + CELL[0], top + PAD + CELL[1]]
}

/// The thick bar of a slider inside of its card. The one of the volume leaves room for a button.
pub fn slider_bar(slider: Slider, [left, top, right, _]: [f32; 4]) -> [f32; 4] {
    let button = if slider == Slider::Volume { 29.0 } else { 0.0 };
    [left + 11.0, top + 28.0, right - 11.0 - button, top + 50.0]
}

/// Where the middle of the knob can go.
pub fn knob_track([left, top, right, bottom]: [f32; 4]) -> Range<f32> {
    let radius = (bottom - top) / 2.0;
    left + radius..right - radius
}

fn holds([left, top, right, bottom]: [f32; 4], x: f32, y: f32) -> bool {
    (left..right).contains(&x) && (top..bottom).contains(&y)
}

/// What a slider on the page changes.
#[derive(Clone, Copy, PartialEq)]
pub enum Slider {
    Light(Screen),
    Volume,
}

impl Dashboard {
    /// The tabs in the bar.
    pub fn bar(&self) -> impl Iterator<Item = Page> + '_ {
        self.tabs().take(Tabs::in_bar(self.tabs().count()))
    }
    /// The tabs in the drawer. Without any, the bar has no button for it.
    pub fn more(&self) -> impl Iterator<Item = Page> + '_ {
        self.tabs().skip(Tabs::in_bar(self.tabs().count()))
    }
    /// Whether the pointer keeps the drawer open. On the way from its button to the outer tabs it
    /// crosses the bar.
    pub fn at_drawer(&self, mode: NotchMode, x: f32, y: f32) -> bool {
        let footer = panel_footer_top(mode);
        let [left, top, right, _] = drawer(self.more().count(), footer);
        self.fx.drawer.out
            && mode.is_panel()
            && self.tour.is_none()
            && holds([left, top, right, footer + 36.0], x, y)
    }
    pub(super) fn drawer_target(&self, footer: f32, x: f32, y: f32) -> Option<Action> {
        let bounds = drawer(self.more().count(), footer);
        let mut pages = self.more().enumerate();
        pages
            .find_map(|(i, page)| holds(drawer_cell(bounds, i), x, y).then_some(Action::Page(page)))
    }

    /// The buttons of the page. What the PC does not have leaves no gap.
    pub fn tiles(&self) -> impl Iterator<Item = (Tile, [f32; 4])> {
        let has = self.controls.as_ref();
        let all = [
            has.and_then(|c| c.wifi).map(|_| Tile::Wifi),
            has.and_then(|c| c.bluetooth).map(|_| Tile::Bluetooth),
            Some(Tile::Dark),
            Some(Tile::Shot),
            Some(Tile::Lock),
        ];
        let count = all.iter().flatten().count();
        let first = if count > 3 { count.div_ceil(2) } else { count };
        all.into_iter().flatten().enumerate().map(move |(i, tile)| {
            let bounds = if i < first {
                cell(i, first, TOP, TILE)
            } else {
                cell(i - first, count - first, TOP + TILE + GAP, TILE)
            };
            (tile, bounds)
        })
    }
    /// The displays that take a brightness, in the order of the desk, and the volume.
    pub fn sliders(&self) -> impl Iterator<Item = (Slider, [f32; 4])> {
        let screens = self.controls.as_ref();
        let screens = screens.and_then(|c| c.screens.as_deref()).unwrap_or(&[]);
        let top = self.tiles().last().map_or(TOP, |(_, at)| at[3] + GAP);
        screens
            .iter()
            .map(|screen| Slider::Light(*screen))
            .chain([Slider::Volume])
            .enumerate()
            .map(move |(i, slider)| (slider, cell(i, screens.len() + 1, top, SLIDER)))
    }
    fn sliders_bottom(&self) -> f32 {
        self.sliders().last().map_or(TOP, |(_, card)| card[3])
    }
    /// The card of the song, while an app plays one.
    pub fn player_card(&self) -> Option<[f32; 4]> {
        let on = self.page_enabled(Page::Music) && !self.audio.app.is_empty();
        on.then(|| cell(0, 1, self.sliders_bottom() + GAP, PLAYER))
    }
    pub(super) fn control_height(&self) -> f32 {
        if self.controls.is_none() {
            return 234.0;
        }
        let bottom = self.player_card().map(|card| card[3]);
        bottom.unwrap_or_else(|| self.sliders_bottom()) + 59.0
    }

    fn slider_at(&self, x: f32, y: f32) -> Option<(Slider, [f32; 4])> {
        self.sliders().find(|(_, card)| holds(*card, x, y))
    }
    pub(super) fn control_target(&self, x: f32, y: f32) -> Option<Action> {
        self.controls.as_ref()?;
        if let Some((tile, _)) = self.tiles().find(|(_, at)| holds(*at, x, y)) {
            let busy = match tile {
                Tile::Wifi | Tile::Bluetooth => self.power(tile) == Some(Power::Blocked),
                Tile::Dark | Tile::Shot | Tile::Lock => false,
            };
            return (!busy).then(|| tile.action());
        }
        if let Some((slider, card)) = self.slider_at(x, y) {
            let [_, top, right, bottom] = slider_bar(slider, card);
            if y < top - 5.0 && slider == Slider::Volume {
                return Some(Action::Page(Page::Sound));
            }
            if !(top - 5.0..bottom + 5.0).contains(&y) {
                return None;
            }
            let over = x < right + 3.0;
            return match slider {
                Slider::Light(screen) => over.then_some(Action::Light(screen.key)),
                Slider::Volume => {
                    let channel = Channel::Device(self.device()?.key);
                    Some(Action::Mix(if over {
                        MixAction::Level(channel)
                    } else {
                        MixAction::Mute(channel)
                    }))
                }
            };
        }
        self.player_card().filter(|card| holds(*card, x, y))?;
        let button = PLAYER_BUTTONS
            .into_iter()
            .find(|(_, center)| (x - center).abs() < 18.0);
        match button {
            Some((control, _)) => self
                .control(control)
                .then_some(Action::Player(self.audio.generation, control)),
            None => Some(Action::Page(Page::Music)),
        }
    }

    /// The page keeps its displays until the ones of now are known.
    pub(super) fn set_controls(&mut self, mut now: Controls) {
        let old = self.controls.take();
        now.screens = now.screens.or_else(|| old?.screens);
        self.controls = Some(now);
    }
    /// What the person can turn on and off here.
    pub fn power(&self, tile: Tile) -> Option<Power> {
        let controls = self.controls.as_ref()?;
        match tile {
            Tile::Wifi => controls.wifi,
            Tile::Bluetooth => controls.bluetooth,
            Tile::Dark => Some(if controls.dark { Power::On } else { Power::Off }),
            Tile::Shot | Tile::Lock => None,
        }
    }
    /// The page shows it at once. The next reading tells what Windows made of it.
    pub fn flip(&mut self, tile: Tile) {
        let on = match self.power(tile) {
            Some(Power::On) => false,
            Some(Power::Off) => true,
            Some(Power::Blocked) | None => return,
        };
        let Some(controls) = &mut self.controls else {
            return;
        };
        let power = Some(if on { Power::On } else { Power::Off });
        let turn = match tile {
            Tile::Wifi => {
                controls.wifi = power;
                Turn::Wifi(on)
            }
            Tile::Bluetooth => {
                controls.bluetooth = power;
                Turn::Bluetooth(on)
            }
            Tile::Dark => {
                controls.dark = on;
                Turn::Dark(on)
            }
            Tile::Shot | Tile::Lock => return,
        };
        self.send(Command::Turn(turn));
    }
    /// A slider that is held does not wait for the display.
    pub fn light(&self, screen: Screen) -> f32 {
        let held = self.light_drag.filter(|(key, _)| *key == screen.key);
        held.map_or(screen.level, |(_, level)| level)
    }
    fn set_light(&mut self, key: u64, level: f32) {
        let screens = self
            .controls
            .iter_mut()
            .flat_map(|c| &mut c.screens)
            .flatten();
        for screen in screens.filter(|screen| screen.key == key) {
            screen.level = level;
        }
        self.send(Command::Turn(Turn::Light(key, level)));
    }
    /// Moves the slider that is held to the pointer.
    pub fn light_to(&mut self, key: u64, x: f32) {
        let held = self.sliders().find_map(|(slider, card)| match slider {
            Slider::Light(screen) if screen.key == key => Some((screen, slider_bar(slider, card))),
            _ => None,
        });
        let Some((screen, bar)) = held else {
            return;
        };
        let (before, level) = (self.light(screen), along(&knob_track(bar), x));
        self.light_drag = Some((key, level));
        if level != before {
            self.set_light(key, level);
        }
    }
    pub(super) fn control_wheels(&self, x: f32, y: f32) -> bool {
        self.slider_at(x, y).is_some()
    }
    pub(super) fn control_wheel(&mut self, x: f32, y: f32, steps: i32) {
        match self.slider_at(x, y) {
            Some((Slider::Volume, _)) => {
                if let Some(key) = self.device().map(|device| device.key) {
                    self.nudge_loudness(Channel::Device(key), steps);
                }
            }
            Some((Slider::Light(screen), _)) => {
                let level = self.light(screen) - LIGHT_STEP * steps as f32;
                self.set_light(screen.key, level.clamp(0.0, 1.0));
            }
            None => {}
        }
    }
    /// The line of a volume on the page that shows it.
    pub(super) fn track_of(&self, page: Page, channel: Channel) -> Range<f32> {
        match channel {
            Channel::App(_) => APP_TRACK,
            Channel::Device(_) if page != Page::Control => MIX_TRACK,
            Channel::Device(_) => {
                let volume = self.sliders().last();
                volume.map_or(MIX_TRACK, |(slider, card)| {
                    knob_track(slider_bar(slider, card))
                })
            }
        }
    }
}

/// One step of the wheel. Most displays only know whole percents and answer slowly.
const LIGHT_STEP: f32 = 0.05;

/// How far a place is along a line, in whole percents as Windows shows them.
pub(super) fn along(track: &Range<f32>, x: f32) -> f32 {
    let level = ((x - track.start) / (track.end - track.start)).clamp(0.0, 1.0);
    (level * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_on() -> Dashboard {
        let mut d = Dashboard::default();
        d.config.tabs.hidden.clear();
        d.config.shelf.enabled = true;
        d.config.weather.enabled = true;
        d.config.prayer.enabled = true;
        d.config.tasks.enabled = true;
        d
    }
    fn laptop() -> Controls {
        Controls {
            wifi: Some(Power::On),
            bluetooth: Some(Power::Off),
            dark: true,
            screens: Some(vec![
                Screen { key: 0, level: 0.5 },
                Screen { key: 1, level: 0.2 },
            ]),
        }
    }
    fn center([left, top, right, bottom]: [f32; 4]) -> [f32; 2] {
        [(left + right) / 2.0, (top + bottom) / 2.0]
    }

    #[test]
    fn many_tabs_wait_in_a_drawer_that_opens_under_the_pointer() {
        let mut d = all_on();
        let now = Instant::now();
        assert!(d.bar().chain(d.more()).eq(d.tabs()));
        assert_eq!((d.bar().count(), d.more().count()), (5, 4));

        let (mode, page) = (d.panel(Page::Timer), Page::Timer);
        let footer = panel_footer_top(mode);
        let bounds = drawer(4, footer);
        let button = [(bounds[0] + bounds[2]) / 2.0, footer + 18.0];
        assert!(d.target(mode, page, button[0], button[1]) == Some(Action::More));
        let cells = (0..4).map(|i| center(drawer_cell(bounds, i)));
        let cells: Vec<_> = cells.collect();
        // While it is closed, the page below takes the clicks.
        assert!(cells.iter().all(|&[x, y]| {
            !d.at_drawer(mode, x, y)
                && !d
                    .more()
                    .any(|p| d.target(mode, page, x, y) == Some(Action::Page(p)))
        }));

        d.fx.pull(true, now);
        let found = cells.iter().map(|&[x, y]| d.target(mode, page, x, y));
        assert!(found.eq(d.more().map(|p| Some(Action::Page(p)))));
        // The straight way from the button to each tab never leaves it.
        for cell in &cells {
            for step in 0..=20 {
                let part = step as f32 / 20.0;
                let [x, y] = [0, 1].map(|i| button[i] + (cell[i] - button[i]) * part);
                assert!(d.at_drawer(mode, x, y));
            }
        }
        // The gap between the drawer and the bar belongs to neither of them.
        assert!(d.target(mode, page, button[0], footer - 3.0).is_none());
        assert!(!d.at_drawer(mode, button[0], bounds[1] - 1.0));
        assert!(!d.at_drawer(NotchMode::Compact, button[0], button[1]));

        // The wheel goes through every tab.
        let last = d.tabs().last().unwrap();
        assert_eq!(d.neighbor(last, 1), d.tabs().next());

        // Six tabs fit, so there is no drawer.
        for id in ["system", "control", "prayer"] {
            d.config.tabs.hidden.push(id.into());
        }
        assert!(d.bar().eq(d.tabs()) && d.tabs().count() == 6);
        assert!(d.target(mode, page, 350.0, footer + 18.0) != Some(Action::More));
    }

    #[test]
    fn the_control_page_only_offers_what_the_pc_has() {
        let mut d = all_on();
        let at =
            |d: &Dashboard, [x, y]: [f32; 2]| d.target(d.panel(Page::Control), Page::Control, x, y);
        assert!(at(&d, [60.0, 70.0]).is_none(), "nothing before a reading");
        d.controls = Some(Controls::default());
        assert!(
            d.tiles()
                .map(|(tile, _)| tile)
                .eq([Tile::Dark, Tile::Shot, Tile::Lock])
        );
        assert_eq!(d.sliders().count(), 1);

        d.controls = Some(laptop());
        d.mix = Some(Mix {
            device: Some(crate::mixer::Device {
                key: 9,
                name: "Speakers".into(),
                level: 0.5,
                muted: false,
            }),
            apps: Vec::new(),
        });
        d.audio.app = "Player".into();
        d.audio.can_next = true;
        for (tile, bounds) in d.tiles() {
            assert!(at(&d, center(bounds)) == Some(tile.action()), "{tile:?}");
        }
        let (slider, card) = d.sliders().last().unwrap();
        let bar = slider_bar(slider, card);
        let [x, y] = center(bar);
        let pc = Channel::Device(9);
        assert!(at(&d, [x, y]) == Some(Action::Mix(MixAction::Level(pc))));
        assert!(at(&d, [card[2] - 24.0, y]) == Some(Action::Mix(MixAction::Mute(pc))));
        // The name leads to the volume of each app, and the title of that page leads back.
        assert!(at(&d, [x, card[1] + 10.0]) == Some(Action::Page(Page::Sound)));
        let sound = d.panel(Page::Sound);
        let back = d.target(sound, Page::Sound, 40.0, 26.0);
        assert!(back == Some(Action::Page(Page::Control)));
        assert!(
            d.target(d.panel(Page::Control), Page::Control, 40.0, 26.0)
                .is_none()
        );
        assert_eq!(d.neighbor(Page::Sound, 1), d.neighbor(Page::Control, 1));
        let (slider, card) = d.sliders().next().unwrap();
        let light = at(&d, center(slider_bar(slider, card)));
        assert!(light == Some(Action::Light(0)));
        let player = d.player_card().unwrap();
        let y = center(player)[1];
        assert!(at(&d, [498.0, y]) == Some(Action::Player(d.audio.generation, Control::Next)));
        assert!(at(&d, [424.0, y]).is_none(), "the app cannot go back");
        assert!(at(&d, [100.0, y]) == Some(Action::Page(Page::Music)));
        let NotchMode::Panel(height) = d.panel(Page::Control) else {
            panic!("the page has a height of its own");
        };
        assert!(height + 32 <= zenlid_core::MAX_PANEL_HEIGHT);
        assert!(f32::from(height) - 50.0 >= player[3]);

        d.controls.as_mut().unwrap().wifi = Some(Power::Blocked);
        let wifi = d.tiles().next().unwrap().1;
        assert!(at(&d, center(wifi)).is_none());
    }

    #[test]
    fn switches_and_lights_follow_the_hand_before_windows_answers() {
        let mut d = all_on();
        d.controls = Some(laptop());
        d.flip(Tile::Wifi);
        d.flip(Tile::Dark);
        assert_eq!(d.power(Tile::Wifi), Some(Power::Off));
        assert_eq!(d.power(Tile::Dark), Some(Power::Off));
        d.flip(Tile::Lock);

        let (slider, card) = d.sliders().nth(1).unwrap();
        let Slider::Light(screen) = slider else {
            panic!("the displays come first");
        };
        d.light_to(screen.key, card[2]);
        assert_eq!(d.light(screen), 1.0);
        // A late reading does not pull the slider back while it is held.
        d.controls = Some(laptop());
        assert_eq!(d.light(screen), 1.0);
        d.light_drag = None;
        let [x, y] = center(card);
        d.mix_wheel(Page::Control, x, y, 1);
        let screens = d.controls.as_ref().unwrap().screens.as_ref().unwrap();
        let levels: Vec<_> = screens.iter().map(|s| d.light(*s)).collect();
        assert!(levels[0] == 0.5 && (levels[1] - 0.15).abs() < 1e-4);
        // The display was unplugged while its slider was held.
        d.set_controls(Controls::default());
        assert_eq!(
            d.sliders().count(),
            3,
            "the first report has no displays yet"
        );
        d.set_controls(Controls {
            screens: Some(Vec::new()),
            ..Controls::default()
        });
        d.light_drag = None;
        d.light_to(screen.key, 300.0);
        assert!(d.light_drag.is_none());
    }
}
