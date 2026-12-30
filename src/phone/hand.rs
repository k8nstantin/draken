//! The hand of the phone in the terminals: which one it has open and at what size, for how long that is held once the
//! phone was lost, and what it wants next.

use std::time::{Duration, Instant};

use crate::phone::does::Does;
use crate::phone::turns::{Input, Reply, Turns};
use crate::stack::Number;

/// The smallest and the largest size a phone may hold a terminal at, in columns and rows. constant: a program draws
/// nothing useful in less, and no phone shows more.
const SIZES: [(usize, usize); 2] = [(20, 400), (5, 200)];

/// The terminal that is open on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opened {
    /// Its number.
    pub id: Number,
    /// How many columns and rows the phone shows of it.
    pub size: [usize; 2],
}

/// Something that is no input of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// A terminal scrolls by so many rows; above zero is back.
    Scroll(Number, i32),
    /// A new terminal, of which the phone shows so much.
    New([usize; 2]),
}

/// What the phone has open and wants.
#[derive(Debug, Default)]
pub struct Hand {
    open: Option<Opened>,
    /// Since when the phone is gone that had it open.
    lost: Option<Instant>,
    wants: Vec<Want>,
    /// What waits to be typed for it.
    pub turns: Turns,
}

/// A size within the bounds.
fn bounded([columns, rows]: [usize; 2]) -> [usize; 2] {
    let [wide, high] = SIZES;
    [columns.clamp(wide.0, wide.1), rows.clamp(high.0, high.1)]
}

impl Hand {
    /// Hears what the phone wants. Answers whether there was room for it.
    pub fn hear(&mut self, does: Does, now: Instant) -> bool {
        match does {
            Does::Open { id, size } => self.opens(id, size),
            Does::Leave => self.leaves(),
            Does::Size(size) => {
                if let Some(open) = &mut self.open {
                    open.size = bounded(size);
                }
            }
            Does::Type { id, text } => return self.turns.add(id, Input::Line(text), now),
            Does::Key { id, key } => return self.turns.add(id, Input::Key(key), now),
            Does::Answer { id, asked, with } => {
                let reply = Reply { asked, with };
                return self.turns.add(id, Input::Answer(reply), now);
            }
            Does::Scroll { id, rows } => match self.wants.last_mut() {
                // A finger that moves on is one scrolling.
                Some(Want::Scroll(other, sum)) if *other == id => *sum = sum.saturating_add(rows),
                _ => self.wants.push(Want::Scroll(id, rows)),
            },
            // One at a time: a second one in the same turn is a finger that touched twice.
            Does::New(size) => {
                if !self.wants.iter().any(|want| matches!(want, Want::New(_))) {
                    self.wants.push(Want::New(size));
                }
            }
        }
        true
    }

    /// It has this terminal open now.
    pub fn opens(&mut self, id: Number, size: [usize; 2]) {
        let size = bounded(size);
        (self.open, self.lost) = (Some(Opened { id, size }), None);
    }

    /// It has none open any more.
    pub const fn leaves(&mut self) {
        (self.open, self.lost) = (None, None);
    }

    /// The connection was lost. A phone that comes back opens its terminal again.
    pub const fn is_lost(&mut self, now: Instant) {
        self.lost = Some(now);
    }

    /// The terminal that is open, and so the one with a held size: no more once the phone was lost for so long.
    pub fn opened(&mut self, hold: Duration, now: Instant) -> Option<Opened> {
        if self.lost.is_some_and(|lost| now >= lost + hold) {
            self.leaves();
        }
        self.open
    }

    /// Takes what it wants beside input.
    pub fn take_wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    /// When something is due, if nothing happens before.
    #[must_use]
    pub fn next(&self, hold: Duration) -> Option<Instant> {
        let held = self.open.and(self.lost).map(|lost| lost + hold);
        held.into_iter().chain(self.turns.next()).min()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Hand, Opened, Want};
    use crate::phone::does::Does;

    const HOLD: Duration = Duration::from_secs(30); // constant: as in the settings

    fn size(hand: &mut Hand, now: Instant) -> Option<[usize; 2]> {
        hand.opened(HOLD, now).map(|open| open.size)
    }

    #[test]
    fn a_terminal_is_held_while_it_is_open_and_for_a_while_after_the_phone_was_lost() {
        let now = Instant::now();
        let mut hand = Hand::default();
        assert!(hand.hear(
            Does::Open {
                id: 3,
                size: [42, 30]
            },
            now
        ));
        let open = Opened {
            id: 3,
            size: [42, 30],
        };
        assert_eq!(hand.opened(HOLD, now), Some(open));
        assert_eq!(hand.next(HOLD), None);
        hand.hear(Does::Size([70, 12]), now);
        assert_eq!(size(&mut hand, now), Some([70, 12]));
        hand.is_lost(now);
        assert_eq!(hand.next(HOLD), Some(now + HOLD));
        let almost = now + Duration::from_secs(29);
        assert_eq!(size(&mut hand, almost), Some([70, 12]));
        assert_eq!(size(&mut hand, now + HOLD), None);
        assert_eq!(hand.next(HOLD), None);
    }

    #[test]
    fn one_that_comes_back_in_time_goes_on_and_one_that_leaves_gives_the_size_back_at_once() {
        let now = Instant::now();
        let mut hand = Hand::default();
        hand.opens(3, [42, 30]);
        hand.is_lost(now);
        hand.opens(3, [42, 30]);
        assert_eq!(size(&mut hand, now + 2 * HOLD), Some([42, 30]));
        hand.hear(Does::Leave, now);
        assert_eq!(size(&mut hand, now), None);
        hand.hear(Does::Size([42, 30]), now);
        assert_eq!(size(&mut hand, now), None);
    }

    #[test]
    fn a_size_out_of_bounds_is_the_nearest_within() {
        let now = Instant::now();
        let mut hand = Hand::default();
        hand.opens(1, [0, 0]);
        assert_eq!(size(&mut hand, now), Some([20, 5]));
        hand.opens(1, [usize::MAX, usize::MAX]);
        assert_eq!(size(&mut hand, now), Some([400, 200]));
    }

    #[test]
    fn a_moving_finger_is_one_scrolling_and_a_double_touch_makes_one_terminal() {
        let now = Instant::now();
        let mut hand = Hand::default();
        for (id, rows) in [(1, 2), (1, 3), (2, -1)] {
            hand.hear(Does::Scroll { id, rows }, now);
        }
        hand.hear(Does::New([42, 30]), now);
        hand.hear(Does::New([42, 30]), now);
        let wants = [Want::Scroll(1, 5), Want::Scroll(2, -1), Want::New([42, 30])];
        assert_eq!(hand.take_wants(), wants);
        assert_eq!(hand.take_wants(), []);
    }
}
