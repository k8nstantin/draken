//! The flight of the drum that the operator calls for: from far, small, to where it rests. It knows no drum and no window.

use std::time::{Duration, Instant};

use crate::units::share;

/// How long a flight takes.
pub const FLIES: Duration = Duration::from_millis(1_250); // constant: tried by the operator in the clickable sample 4
/// How small the drum is when it begins, of its whole size.
const SMALL: f32 = 0.03; // constant: see `FLIES`
/// The fewest pictures the drum spins through on its way.
pub const SPINS: i32 = 6; // constant: see `FLIES`

/// Where a flight begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Begins {
    /// At the left top corner of the screen.
    LeftTop,
    /// At the right top corner.
    RightTop,
    /// At the left bottom corner.
    LeftBottom,
    /// At the right bottom corner.
    RightBottom,
    /// In the middle, far behind where it rests.
    Middle,
}

impl Begins {
    /// One of the five, picked by a number of chance.
    #[must_use]
    pub const fn by(chance: u64) -> Self {
        match chance % 5 {
            0 => Self::LeftTop,
            1 => Self::RightTop,
            2 => Self::LeftBottom,
            3 => Self::RightBottom,
            _ => Self::Middle,
        }
    }

    /// Where it lies, for a drum that rests there.
    const fn on(self, rests: Rests) -> [f32; 2] {
        let [wide, high] = rests.screen;
        match self {
            Self::LeftTop => [0.0, 0.0],
            Self::RightTop => [wide, 0.0],
            Self::LeftBottom => [0.0, high],
            Self::RightBottom => [wide, high],
            Self::Middle => rests.middle,
        }
    }
}

/// Where a drum rests. All in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rests {
    /// The middle of the drum at rest.
    pub middle: [f32; 2],
    /// The width and the height of the screen it rests on.
    pub screen: [f32; 2],
}

/// How a picture is seen as a whole at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flown {
    /// Its size over the size it has at rest.
    pub scale: f32,
    /// Where the middle of the drum is, in pixels.
    pub middle: [f32; 2],
}

/// A flight: where it began, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flight {
    begins: Begins,
    since: Instant,
}

impl Flight {
    /// One that begins there, now.
    #[must_use]
    pub const fn new(begins: Begins, since: Instant) -> Self {
        Self { begins, since }
    }

    /// How far it has come, from 0 to 1: fast at first, then slower and slower.
    #[must_use]
    pub fn come(&self, now: Instant) -> f32 {
        let left = 1.0 - share(now.saturating_duration_since(self.since), FLIES);
        1.0 - left * left * left
    }

    /// Whether it is still on its way.
    #[must_use]
    pub fn flies(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) < FLIES
    }

    /// How a drum that rests there is seen now.
    #[must_use]
    pub fn flown(&self, rests: Rests, now: Instant) -> Flown {
        let come = self.come(now);
        let begins = self.begins.on(rests);
        let [ends_x, ends_y] = rests.middle;
        Flown {
            scale: SMALL + (1.0 - SMALL) * come,
            middle: [
                begins[0] + (ends_x - begins[0]) * come,
                begins[1] + (ends_y - begins[1]) * come,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESTS: Rests = Rests {
        middle: [1_000.0, 500.0],
        screen: [2_000.0, 1_000.0],
    };

    fn after(begins: Begins, ms: u64) -> Flown {
        let since = Instant::now();
        let flight = Flight::new(begins, since);
        flight.flown(RESTS, since + Duration::from_millis(ms))
    }

    #[test]
    fn chance_picks_one_of_the_four_corners_or_the_middle() {
        let picked = [0, 1, 2, 3, 4, 5, 9, u64::MAX].map(Begins::by);
        assert_eq!(
            picked,
            [
                Begins::LeftTop,
                Begins::RightTop,
                Begins::LeftBottom,
                Begins::RightBottom,
                Begins::Middle,
                Begins::LeftTop,
                Begins::Middle,
                Begins::LeftTop,
            ]
        );
    }

    #[test]
    fn it_begins_small_at_its_corner_or_far_behind_the_middle() {
        for (begins, middle) in [
            (Begins::LeftTop, [0.0, 0.0]),
            (Begins::RightTop, [2_000.0, 0.0]),
            (Begins::LeftBottom, [0.0, 1_000.0]),
            (Begins::RightBottom, [2_000.0, 1_000.0]),
            (Begins::Middle, [1_000.0, 500.0]),
        ] {
            let flown = after(begins, 0);
            assert_eq!((flown.scale, flown.middle), (0.03, middle), "{begins:?}");
        }
    }

    #[test]
    fn halfway_through_its_time_it_has_come_seven_eighths_of_the_way() {
        let flown = after(Begins::LeftTop, 625);
        assert_eq!(flown.middle, [875.0, 437.5]);
        assert!((flown.scale - 0.878_75).abs() < 0.000_1, "{}", flown.scale);
    }

    #[test]
    fn after_1250_ms_it_rests_whole_where_it_belongs() {
        let since = Instant::now();
        let flight = Flight::new(Begins::RightBottom, since);
        for (ms, flies) in [(0, true), (1_249, true), (1_250, false), (9_000, false)] {
            let now = since + Duration::from_millis(ms);
            assert_eq!(flight.flies(now), flies, "{ms}");
        }
        for ms in [1_250, 9_000] {
            let flown = after(Begins::RightBottom, ms);
            assert_eq!((flown.scale, flown.middle), (1.0, RESTS.middle), "{ms}");
        }
        assert!(flight.come(since).abs() < f32::EPSILON);
    }
}
