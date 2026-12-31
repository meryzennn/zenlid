use std::{f64::consts::TAU, time::Duration};

use crate::{NotchMode, shape_pixels};

/// Response in seconds and damping. Growing overshoots; shrinking settles gently.
const GROW: [f64; 2] = [0.42, 0.74];
const SHRINK: [f64; 2] = [0.42, 0.88];
/// How much the closed notch grows under the pointer, before it opens.
const SWELL: [f64; 3] = [14.0, 5.0, 2.0];
/// Height left when the notch has slid into the screen edge. Zero would leave no outline.
const TUCKED_HEIGHT: f64 = 1.0;
const TUCKED_WIDTH: f64 = 0.7;
const REST_DISTANCE: f64 = 0.1;
const REST_SPEED: f64 = 0.5;

/// Shape motion in DIP. The caller supplies elapsed monotonic time.
#[derive(Clone, Copy)]
pub struct NotchMotion {
    /// Width, height, radius, and the distance from the middle of the screen.
    position: [f64; 4],
    velocity: [f64; 4],
    target: [f64; 4],
    spring: [f64; 2],
}

fn whole(mode: NotchMode) -> [f64; 4] {
    let [width, height, radius] = mode.shape();
    [width, height, radius, f64::from(mode.lean())]
}

impl NotchMotion {
    pub fn new(mode: NotchMode) -> Self {
        let position = whole(mode);
        Self {
            position,
            velocity: [0.0; 4],
            target: position,
            spring: GROW,
        }
    }

    /// Starts at the edge of the screen, where `tuck` ends, and grows into the mode.
    pub fn emerge(mode: NotchMode) -> Self {
        let mut motion = Self::new(mode);
        let [width, _, radius, lean] = motion.position;
        motion.position = [width * TUCKED_WIDTH, TUCKED_HEIGHT, radius, lean];
        motion
    }

    pub fn retarget(&mut self, mode: NotchMode) {
        self.aim(whole(mode));
    }

    pub fn swell(&mut self, mode: NotchMode) {
        let mut shape = whole(mode);
        for (size, more) in shape.iter_mut().zip(SWELL) {
            *size += more;
        }
        self.aim(shape);
    }

    /// Slide into the screen edge, as the last step before the notch hides.
    pub fn tuck(&mut self) {
        let [width, _, radius, lean] = self.position;
        self.aim([width * TUCKED_WIDTH, TUCKED_HEIGHT, radius, lean]);
    }

    pub fn tucking(&self) -> bool {
        self.target[1] == TUCKED_HEIGHT
    }

    /// Whether what is left is too thin to see, so nobody has to wait for the spring to rest.
    pub fn tucked(&self) -> bool {
        self.tucking() && self.position[1] < TUCKED_HEIGHT + 1.0
    }

    fn aim(&mut self, target: [f64; 4]) {
        let grows = target[0] * target[1] >= self.position[0] * self.position[1];
        self.spring = if grows { GROW } else { SHRINK };
        self.target = target;
    }

    pub fn moving(&self) -> bool {
        self.position != self.target || self.velocity != [0.0; 4]
    }

    pub fn dimensions(&self, dpi: u32) -> (i32, i32, i32) {
        let [width, height, radius, _] = self.position;
        shape_pixels([width, height, radius], dpi)
    }

    /// Returns the current width, height, corner radius and distance from the middle of the
    /// screen, before pixel rounding.
    pub fn dimensions_dip(&self) -> [f64; 4] {
        self.position
    }

    pub fn advance(&mut self, elapsed: Duration) {
        if elapsed.is_zero() || !self.moving() {
            return;
        }
        let [response, damping] = self.spring;
        let dt = elapsed.as_secs_f64();
        let omega = TAU / response;
        let decay = damping * omega;
        let frequency = omega * (1.0 - damping * damping).sqrt();
        let envelope = (-decay * dt).exp();
        let (sin, cos) = (frequency * dt).sin_cos();
        for ((position, velocity), target) in self
            .position
            .iter_mut()
            .zip(&mut self.velocity)
            .zip(self.target)
        {
            let offset = *position - target;
            let amplitude = (*velocity + decay * offset) / frequency;
            let next_offset = envelope * (offset * cos + amplitude * sin);
            let next_velocity =
                envelope * (*velocity * cos - (decay * amplitude + frequency * offset) * sin);
            *position = target + next_offset;
            *velocity = next_velocity;
        }
        if self
            .position
            .iter()
            .zip(self.target)
            .all(|(position, target)| (position - target).abs() < REST_DISTANCE)
            && self
                .velocity
                .iter()
                .all(|velocity| velocity.abs() < REST_SPEED)
        {
            self.position = self.target;
            self.velocity = [0.0; 4];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simulate(hz: u32, duration: Duration) -> NotchMotion {
        let mut motion = NotchMotion::new(NotchMode::Compact);
        motion.retarget(NotchMode::Expanded);
        let frame = Duration::from_secs_f64(1.0 / f64::from(hz));
        let mut time = Duration::ZERO;
        while time < duration {
            let step = frame.min(duration - time);
            motion.advance(step);
            time += step;
        }
        motion
    }

    #[test]
    fn shape_at_identical_times_agrees_across_refresh_rates() {
        let time = Duration::from_millis(213);
        let reference = simulate(60, time);
        for hz in [30, 50, 55, 72, 75] {
            let other = simulate(hz, time);
            for (reference, other) in reference.position.into_iter().zip(other.position) {
                assert!((reference - other).abs() < 0.1);
            }
        }
    }

    #[test]
    fn hover_swell_moves_before_crossing_a_pixel_boundary() {
        let rest = NotchMotion::new(NotchMode::Compact);
        let mut motion = rest;
        motion.swell(NotchMode::Compact);
        motion.advance(Duration::from_millis(10));

        assert_eq!(motion.dimensions(96), rest.dimensions(96));
        for (animated, still) in motion
            .dimensions_dip()
            .into_iter()
            .zip(rest.dimensions_dip())
            .take(3)
        {
            assert!(
                animated > still,
                "the contour did not advance: {animated} <= {still}"
            );
        }
    }

    #[test]
    fn a_longer_side_leaves_the_other_edge_where_it_is() {
        // The left side grows by 80, so the middle moves by half of that to the left.
        let mut motion = NotchMotion::new(NotchMode::Fitted(300, 10));
        motion.retarget(NotchMode::Fitted(380, -30));
        for _ in 0..60 {
            motion.advance(Duration::from_millis(9));
            let [width, .., lean] = motion.dimensions_dip();
            assert!((lean + width / 2.0 - 160.0).abs() < 0.2, "{width} {lean}");
        }
    }

    #[test]
    fn closing_notch_has_a_longer_smoother_settle() {
        let mut motion = NotchMotion::new(NotchMode::Panel(crate::MAX_PANEL_HEIGHT));
        motion.retarget(NotchMode::CompactIdle);

        motion.advance(Duration::from_millis(600));
        assert!(motion.moving(), "closing continues beyond 600 ms");
        motion.advance(Duration::from_millis(200));
        assert!(!motion.moving(), "closing settles within 800 ms");
    }

    #[test]
    fn hiding_notch_slides_away_and_can_turn_back() {
        let mut motion = NotchMotion::new(NotchMode::Compact);
        motion.tuck();
        motion.advance(Duration::from_millis(80));
        assert!(!motion.tucked(), "the slide is visible");
        let mut back = motion;
        back.retarget(NotchMode::Compact);
        back.advance(Duration::from_secs(1));
        assert!(!back.tucking() && back.dimensions(96) == (600, 38, 16));

        for _ in 0..40 {
            motion.advance(Duration::from_millis(8));
            assert!(motion.dimensions_dip()[..3].iter().all(|size| *size > 0.0));
        }
        assert!(motion.tucked(), "gone within 400 ms");
    }

    #[test]
    fn returning_notch_grows_out_of_the_edge() {
        let mut motion = NotchMotion::emerge(NotchMode::Compact);
        assert!(motion.moving() && motion.dimensions(96).1 == 1);
        motion.advance(Duration::from_millis(100));
        assert!((2..38).contains(&motion.dimensions(96).1));
        motion.advance(Duration::from_secs(1));
        assert!(!motion.moving() && motion.dimensions(96) == (600, 38, 16));
    }

    #[test]
    fn ending_compact_music_shrinks_before_reaching_idle() {
        let mut motion = NotchMotion::new(NotchMode::Compact);
        motion.retarget(NotchMode::CompactIdle);
        motion.advance(Duration::from_millis(200));

        let (width, ..) = motion.dimensions(96);
        assert!(motion.moving(), "source-end close remains in motion");
        assert!(
            (276..600).contains(&width),
            "intermediate width was {width}"
        );

        motion.advance(Duration::from_millis(600));
        assert!(!motion.moving(), "source-end close settles within 800 ms");
        assert_eq!(motion.dimensions(96), (276, 38, 16));
    }

    #[test]
    fn retarget_keeps_position_and_velocity_then_settles() {
        let mut motion = simulate(55, Duration::from_millis(120));
        let before = (motion.position, motion.velocity);
        motion.retarget(NotchMode::Notice);
        assert_eq!((motion.position, motion.velocity), before);
        motion.advance(Duration::from_millis(1));
        for ((position, velocity), next) in before.0.into_iter().zip(before.1).zip(motion.position)
        {
            assert!((next - position - velocity / 1000.0).abs() < 0.1);
        }
        motion.advance(Duration::from_secs(1));
        assert!(!motion.moving());
        assert_eq!(motion.dimensions(144), (720, 108, 33));
        motion.advance(Duration::from_secs(30));
        assert!(!motion.moving());
    }
}
