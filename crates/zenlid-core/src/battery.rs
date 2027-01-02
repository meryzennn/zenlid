//! When the charge of the battery is worth a word.

/// What Windows tells about the battery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// From 0 to 100.
    pub percent: u8,
    pub plugged: bool,
}

/// Charges at which a battery that runs down is mentioned.
const LOW: [u8; 3] = [20, 10, 5];

impl Battery {
    /// Reads the numbers of Windows, which has codes for no battery and for not known.
    #[must_use]
    pub fn read(line: u8, flag: u8, percent: u8) -> Option<Self> {
        let missing = flag & 128 != 0;
        (!missing && line <= 1 && percent <= 100).then_some(Self {
            percent,
            plugged: line == 1,
        })
    }

    #[must_use]
    pub fn low(self) -> bool {
        !self.plugged && self.percent <= LOW[0]
    }

    /// Whether the PC may soon turn off.
    #[must_use]
    pub fn almost_empty(self) -> bool {
        !self.plugged && self.percent <= LOW[1]
    }

    /// Whether the way here from `old` deserves attention: the charger came or went, or the
    /// charge fell to one of the low marks.
    #[must_use]
    pub fn news(self, old: Self) -> bool {
        let fell = |mark: u8| old.percent > mark && self.percent <= mark;
        self.plugged != old.plugged || (!self.plugged && LOW.into_iter().any(fell))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_charger_and_the_low_marks_are_news() {
        let on = |percent| Battery {
            percent,
            plugged: false,
        };
        let charging = |percent| Battery {
            percent,
            plugged: true,
        };
        assert!(charging(50).news(on(50)) && on(50).news(charging(50)));
        assert!(!on(49).news(on(50)) && !on(20).news(on(20)) && !on(15).news(on(19)));
        assert!(on(20).news(on(21)) && on(10).news(on(11)) && on(5).news(on(6)));
        // It only gets better here.
        assert!(!on(25).news(on(15)) && !charging(20).news(charging(21)));
        assert!(on(20).low() && !on(21).low() && !charging(5).low());
        assert!(on(10).almost_empty() && !on(11).almost_empty() && !charging(5).almost_empty());
    }

    #[test]
    fn a_pc_without_a_battery_has_nothing_to_tell() {
        assert_eq!(Battery::read(1, 128, 255), None);
        assert_eq!(Battery::read(255, 255, 255), None);
        assert_eq!(Battery::read(1, 8, 255), None);
        assert!(Battery::read(0, 2, 35).is_some_and(|b| b.low() == (b.percent <= 20)));
    }
}
