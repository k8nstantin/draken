//! The thin bar at the right of a terminal that is scrolled back: where it stands, and where it is pulled to.

use crate::units::measure;

/// The bar of one terminal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// The room it moves in: left, top, width and height in pixels.
    track: [f32; 4],
    /// Its height in pixels.
    high: f32,
    /// How many rows back it goes.
    held: usize,
}

impl Bar {
    /// The bar of a terminal that shows so many rows and holds so many more, at least so high in pixels.
    #[must_use]
    pub fn new(track: [f32; 4], rows: usize, held: usize, least: f32) -> Self {
        let share = measure(rows) / measure(held.saturating_add(rows).max(1));
        let high = (track[3] * share).max(least).min(track[3]);
        Self { track, high, held }
    }

    /// How far it can go down in pixels.
    fn way(&self) -> f32 {
        self.track[3] - self.high
    }

    /// Where it stands when the terminal is scrolled back by so many rows.
    #[must_use]
    pub fn place(&self, back: usize) -> [f32; 4] {
        let [left, top, wide, _] = self.track;
        let share = measure(back.min(self.held)) / measure(self.held.max(1));
        [left, top + self.way() * (1.0 - share), wide, self.high]
    }

    /// How many rows back it is when its top is pulled to a height.
    #[must_use]
    pub fn back(&self, top: f32) -> usize {
        let share = (top - self.track[1]) / self.way().max(1.0);
        let back = self.held as f64 * (1.0 - f64::from(share.clamp(0.0, 1.0)));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "it lies between none and all of them"
        )]
        let back = back.round() as usize;
        back
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: [f32; 4] = [90.0, 50.0, 3.0, 400.0];

    #[test]
    fn it_shows_the_share_that_is_seen_and_where() {
        let bar = Bar::new(TRACK, 50, 150, 24.0);
        assert_eq!(bar.place(150), [90.0, 50.0, 3.0, 100.0]);
        assert_eq!(bar.place(0), [90.0, 350.0, 3.0, 100.0]);
        let many = Bar::new(TRACK, 50, 25_000_000, 24.0);
        assert_eq!(many.place(usize::MAX), [90.0, 50.0, 3.0, 24.0]);
        let low = Bar::new([0.0, 0.0, 3.0, 10.0], 5, 1_000, 24.0);
        assert_eq!(low.place(3), [0.0, 0.0, 3.0, 10.0]);
    }

    #[test]
    fn pulled_to_its_ends_it_is_at_the_first_and_the_last_row() {
        for held in [1, 150, 25_000_000] {
            let bar = Bar::new(TRACK, 50, held, 24.0);
            assert_eq!((bar.back(-10.0), bar.back(9_999.0)), (held, 0));
            let [_, top, ..] = bar.place(held / 2);
            assert!(bar.back(top).abs_diff(held / 2) <= held / 100);
        }
    }
}
