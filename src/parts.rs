//! The splits of a window: which terminals stand side by side, and how the width is shared out among them.

use crate::stack::Number;
use crate::units::measure;

/// One split.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// The terminal in it.
    pub number: Number,
    /// Its share of the width of the window.
    pub share: f32,
}

/// Which neighbour is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The one to the left.
    Left,
    /// The one to the right.
    Right,
}

/// The splits from left to right; none while one terminal has the whole window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Parts {
    row: Vec<Part>,
    /// Whether the selected one fills the window for now.
    pub filled: bool,
}

impl Parts {
    /// The splits from left to right.
    #[must_use]
    pub fn row(&self) -> &[Part] {
        &self.row
    }

    /// Whether the window is split.
    #[must_use]
    pub fn split(&self) -> bool {
        !self.row.is_empty()
    }

    /// Whether this terminal stands in a split.
    #[must_use]
    pub fn holds(&self, number: Number) -> bool {
        self.row.iter().any(|part| part.number == number)
    }

    /// The same splits and a new one to the right of a terminal. It gets an equal share, and the others give up theirs
    /// alike.
    #[must_use]
    pub fn with(&self, beside: Number, new: Number) -> Self {
        let mut row = self.row.clone();
        if row.is_empty() {
            row.push(Part {
                number: beside,
                share: 1.0,
            });
        }
        let left = measure(row.len()) / measure(row.len() + 1);
        for part in &mut row {
            part.share *= left;
        }
        let place = row
            .iter()
            .position(|part| part.number == beside)
            .map_or(row.len(), |place| place + 1);
        let share = 1.0 - left;
        row.insert(place, Part { number: new, share });
        Self::of(row)
    }

    /// Splits whose shares are brought to one whole.
    fn of(mut row: Vec<Part>) -> Self {
        if row.len() < 2 {
            row.clear();
        }
        let sum: f32 = row.iter().map(|part| part.share).sum();
        for part in &mut row {
            part.share /= sum;
        }
        Self { row, filled: false }
    }

    /// Takes a terminal out; the others share its room in proportion to theirs. One that is left alone has the window.
    pub fn remove(&mut self, number: Number) {
        if self.holds(number) {
            let mut row = std::mem::take(&mut self.row);
            row.retain(|part| part.number != number);
            *self = Self::of(row);
        }
    }

    /// Puts another terminal into the split of one.
    pub fn swap(&mut self, old: Number, new: Number) {
        for part in self.row.iter_mut().filter(|part| part.number == old) {
            part.number = new;
        }
    }

    /// The terminal next to one, if there is any on that side.
    #[must_use]
    pub fn beside(&self, number: Number, side: Side) -> Option<Number> {
        let at = self.row.iter().position(|part| part.number == number)?;
        let at = match side {
            Side::Left => at.checked_sub(1)?,
            Side::Right => at + 1,
        };
        self.row.get(at).map(|part| part.number)
    }

    /// Where each split begins and ends in a window of this width, in whole pixels, without a gap between them.
    #[must_use]
    pub fn spans(&self, width: f32) -> Vec<(Number, [f32; 2])> {
        let mut along = 0.0;
        let mut from = 0.0;
        let last = self.row.len().saturating_sub(1);
        let span = |(place, part): (usize, &Part)| {
            along += part.share;
            let to = if place == last {
                width
            } else {
                (along * width).round()
            };
            (part.number, [std::mem::replace(&mut from, to), to])
        };
        self.row.iter().enumerate().map(span).collect()
    }

    /// Pulls the line behind the split with this place to a share of the width. The two beside it keep at least these
    /// shares, the others all of theirs.
    pub fn pull(&mut self, line: usize, to: f32, least: [f32; 2]) {
        let before: f32 = self.row.iter().take(line).map(|part| part.share).sum();
        let Some([left, right]) = self.row.get_mut(line..line + 2) else {
            return;
        };
        let both = left.share + right.share;
        let most = both - least[1];
        if most >= least[0] {
            left.share = (to - before).clamp(least[0], most);
            right.share = both - left.share;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(parts: &Parts) -> Vec<Number> {
        parts.row().iter().map(|part| part.number).collect()
    }

    fn widths(parts: &Parts, width: f32) -> Vec<f32> {
        let spans = parts.spans(width);
        spans.iter().map(|(_, [from, to])| to - from).collect()
    }

    /// Five splits, each made from the first, a middle or the last one.
    fn five(order: [Number; 4]) -> Parts {
        let mut parts = Parts::default();
        for (new, beside) in (2..).zip(order) {
            parts = parts.with(beside, new);
        }
        parts
    }

    #[test]
    fn a_new_one_stands_right_of_the_one_it_comes_from_and_all_are_equally_wide() {
        assert!(!Parts::default().split());
        assert_eq!(numbers(&five([1, 1, 1, 1])), [1, 5, 4, 3, 2]);
        assert_eq!(numbers(&five([1, 2, 3, 4])), [1, 2, 3, 4, 5]);
        let parts = five([1, 1, 2, 3]);
        assert_eq!(numbers(&parts), [1, 3, 5, 2, 4]);
        for width in [824.0, 1_001.0, 5_120.0] {
            let spans = parts.spans(width);
            assert_eq!(spans.first().unwrap().1[0], 0.0);
            assert_eq!(spans.last().unwrap().1[1], width);
            assert!(spans.windows(2).all(|two| two[0].1[1] == two[1].1[0]));
            let widths = widths(&parts, width);
            let (least, most) = widths.iter().fold((width, 0.0_f32), |(least, most), one| {
                (least.min(*one), most.max(*one))
            });
            assert!(most - least <= 1.0, "{widths:?}");
        }
    }

    #[test]
    fn a_pulled_line_moves_the_two_beside_it_and_stops_at_their_least() {
        let mut parts = five([1, 2, 3, 4]);
        parts.pull(1, 0.45, [0.05, 0.1]);
        assert_eq!(widths(&parts, 1_000.0), [200.0, 250.0, 150.0, 200.0, 200.0]);
        parts.pull(1, 0.0, [0.05, 0.1]);
        assert_eq!(widths(&parts, 1_000.0), [200.0, 50.0, 350.0, 200.0, 200.0]);
        parts.pull(1, 1.0, [0.05, 0.1]);
        assert_eq!(widths(&parts, 1_000.0), [200.0, 300.0, 100.0, 200.0, 200.0]);
        let before = parts.clone();
        parts.pull(1, 0.3, [0.3, 0.3]);
        parts.pull(4, 0.3, [0.0, 0.0]);
        assert_eq!(parts, before, "no room to move, and no such line");
    }

    #[test]
    fn a_split_that_goes_leaves_its_room_to_the_others_in_proportion() {
        let mut parts = five([1, 2, 3, 4]);
        parts.pull(0, 0.3, [0.0, 0.0]);
        parts.remove(3);
        assert_eq!(widths(&parts, 800.0), [300.0, 100.0, 200.0, 200.0]);
        parts.remove(9);
        for number in [1, 4] {
            parts.remove(number);
        }
        assert_eq!((numbers(&parts), parts.split()), (vec![2, 5], true));
        parts.remove(5);
        assert!(!parts.split(), "the last one has the window again");
    }

    #[test]
    fn neighbours_end_at_the_first_and_the_last() {
        let mut parts = five([1, 2, 3, 4]);
        assert_eq!(parts.beside(1, Side::Left), None);
        assert_eq!(parts.beside(1, Side::Right), Some(2));
        assert_eq!(parts.beside(5, Side::Right), None);
        assert_eq!(parts.beside(9, Side::Left), None);
        parts.swap(2, 8);
        assert_eq!(numbers(&parts), [1, 8, 3, 4, 5]);
    }
}
