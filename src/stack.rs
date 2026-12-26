//! The order of the terminals and the dissolve from one to the next.

use std::time::{Duration, Instant};

use crate::units::{measure, share};

/// A terminal, by the number it keeps as long as it is open: 1 to 255 in all windows together.
pub type Number = u8;

/// How far the front one is dissolved.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Melt {
    /// Not at all.
    None,
    /// As far as the operator holds it.
    Held(f32),
    /// Let go: on its way from one share to 0 or to 1.
    Settling { from: f32, to: f32, since: Instant },
}

/// Where one terminal is drawn. Depth 0 is the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Which terminal.
    pub number: Number,
    /// How far behind the front, in terminals.
    pub depth: f32,
    /// How far it is dissolved.
    pub melt: f32,
    /// How much of it is there, as it comes into the part of the stack that is drawn or leaves it.
    pub presence: f32,
}

/// The terminals from the front to the back.
#[derive(Debug, Clone)]
pub struct Stack {
    order: Vec<Number>,
    melt: Melt,
}

impl Stack {
    /// No terminal yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            order: Vec::new(),
            melt: Melt::None,
        }
    }

    /// The one in front.
    #[must_use]
    pub fn front(&self) -> Option<Number> {
        self.order.first().copied()
    }

    /// The numbers from the front to the back.
    #[must_use]
    pub fn order(&self) -> &[Number] {
        &self.order
    }

    /// The lowest number that is free, up to `most`.
    #[must_use]
    pub fn free(&self, most: usize) -> Option<Number> {
        (1..=u8::try_from(most).unwrap_or(u8::MAX)).find(|number| !self.order.contains(number))
    }

    /// Puts a terminal in front: a new one, or one that is in the stack. Answers false when nothing moved.
    pub fn bring(&mut self, number: Number) -> bool {
        if self.front() == Some(number) {
            return false;
        }
        self.melt = Melt::None;
        self.order.retain(|other| *other != number);
        self.order.insert(0, number);
        true
    }

    /// Puts a terminal behind all others.
    pub fn put_last(&mut self, number: Number) {
        self.order.retain(|other| *other != number);
        self.order.push(number);
    }

    /// Takes a terminal out.
    pub fn remove(&mut self, number: Number) {
        self.melt = Melt::None;
        self.order.retain(|other| *other != number);
    }

    /// Dissolves the front one further, or back again.
    pub fn pull(&mut self, by: f32, now: Instant, settle: Duration) {
        if self.order.len() > 1 {
            self.melt = Melt::Held((self.melt(now, settle) + by).clamp(0.0, 1.0));
        }
    }

    /// The operator let go: past half it goes on, before half it comes back.
    pub fn let_go(&mut self, now: Instant) {
        if let Melt::Held(from) = self.melt {
            let to = if from > 0.5 { 1.0 } else { 0.0 };
            self.melt = Melt::Settling {
                from,
                to,
                since: now,
            };
        }
    }

    /// Dissolves the front one from start to end.
    pub fn dissolve(&mut self, now: Instant, settle: Duration) {
        if self.order.len() > 1 {
            self.melt = Melt::Settling {
                from: self.melt(now, settle),
                to: 1.0,
                since: now,
            };
        }
    }

    /// How far the front one is dissolved.
    #[must_use]
    pub fn melt(&self, now: Instant, settle: Duration) -> f32 {
        match self.melt {
            Melt::None => 0.0,
            Melt::Held(share) => share,
            Melt::Settling { from, to, since } => {
                from + (to - from)
                    * share(
                        now.saturating_duration_since(since),
                        settle_for(from, to, settle),
                    )
            }
        }
    }

    /// Whether a dissolve goes on by itself.
    #[must_use]
    pub const fn settling(&self) -> bool {
        matches!(self.melt, Melt::Settling { .. })
    }

    /// Whether the operator holds a dissolve.
    #[must_use]
    pub const fn held(&self) -> bool {
        matches!(self.melt, Melt::Held(_))
    }

    /// Ends a dissolve that has arrived; answers true when another terminal came to the front.
    pub fn arrive(&mut self, now: Instant, settle: Duration) -> bool {
        let Melt::Settling { from, to, since } = self.melt else {
            return false;
        };
        if now.saturating_duration_since(since) < settle_for(from, to, settle) {
            return false;
        }
        self.melt = Melt::None;
        if to < 1.0 || self.order.len() < 2 {
            return false;
        }
        self.order.rotate_left(1);
        true
    }

    /// Where every terminal that can be seen is drawn, from the back to the front.
    #[must_use]
    pub fn places(&self, melt: f32, visible: usize) -> Vec<Place> {
        let mut places = Vec::with_capacity(visible + 2);
        let there = |depth: f32| (measure(visible) - depth).clamp(0.0, 1.0);
        let Some((front, behind)) = self.order.split_first() else {
            return places;
        };
        if melt > 0.0 && !behind.is_empty() {
            // The front one is at the same time on its way to the back of the stack.
            let depth = measure(self.order.len()) - melt;
            places.push(Place {
                number: *front,
                depth,
                melt: 0.0,
                presence: there(depth).min(melt),
            });
        }
        for (index, number) in behind.iter().enumerate().rev() {
            let depth = measure(index + 1) - melt;
            places.push(Place {
                number: *number,
                depth,
                melt: 0.0,
                presence: there(depth),
            });
        }
        places.push(Place {
            number: *front,
            depth: 0.0,
            melt,
            presence: 1.0,
        });
        places.retain(|place| place.presence > 0.0 && place.melt < 1.0);
        places
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

/// A part of the way takes a part of the time.
fn settle_for(from: f32, to: f32, settle: Duration) -> Duration {
    settle.mul_f64(f64::from((to - from).abs().clamp(0.0, 1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLE: Duration = Duration::from_millis(300);

    fn stack(count: u8) -> Stack {
        let mut stack = Stack::new();
        for number in (1..=count).rev() {
            stack.bring(number);
        }
        stack
    }

    #[test]
    fn a_dissolve_let_go_before_half_comes_back_and_past_half_goes_on() {
        let now = Instant::now();
        let mut stack = stack(3);
        stack.pull(0.49, now, SETTLE);
        stack.let_go(now);
        assert!(!stack.arrive(now + SETTLE, SETTLE));
        assert_eq!(stack.order(), [1, 2, 3]);
        stack.pull(0.51, now, SETTLE);
        stack.let_go(now);
        assert!(!stack.arrive(now, SETTLE), "it is on its way");
        assert!(stack.arrive(now + SETTLE, SETTLE));
        assert_eq!(stack.order(), [2, 3, 1]);
        assert!(!stack.settling());
    }

    #[test]
    fn a_dissolve_by_key_runs_to_the_end() {
        let now = Instant::now();
        let mut stack = stack(2);
        stack.dissolve(now, SETTLE);
        assert!((stack.melt(now + SETTLE / 2, SETTLE) - 0.5).abs() < 1e-3);
        assert!(stack.arrive(now + SETTLE, SETTLE));
        assert_eq!(stack.front(), Some(2));
    }

    #[test]
    fn a_single_terminal_does_not_dissolve() {
        let now = Instant::now();
        let mut stack = stack(1);
        stack.dissolve(now, SETTLE);
        stack.pull(0.9, now, SETTLE);
        assert!(!stack.settling() && !stack.held());
        assert_eq!(stack.places(0.0, 3).len(), 1);
    }

    #[test]
    fn at_the_end_of_a_dissolve_the_picture_is_the_next_order() {
        for count in 2..=5 {
            let mut before = stack(count);
            let at_the_end = before.places(1.0, 3);
            before.order.rotate_left(1);
            let after = before.places(0.0, 3);
            assert_eq!(at_the_end.len(), after.len(), "{count}");
            for (one, other) in at_the_end.iter().zip(&after) {
                assert_eq!(one.number, other.number);
                assert!(
                    (one.depth - other.depth).abs() < 1e-5
                        && (one.presence - other.presence).abs() < 1e-5
                );
            }
        }
    }

    #[test]
    fn only_so_many_are_drawn_and_the_front_is_last() {
        let numbers: Vec<_> = stack(8)
            .places(0.0, 3)
            .iter()
            .map(|place| place.number)
            .collect();
        assert_eq!(numbers, [3, 2, 1]);
        let numbers: Vec<_> = stack(8)
            .places(0.4, 3)
            .iter()
            .map(|place| place.number)
            .collect();
        assert_eq!(numbers, [4, 3, 2, 1]);
    }

    #[test]
    fn numbers_are_kept_and_the_lowest_free_one_is_next() {
        let mut stack = stack(3);
        stack.remove(2);
        assert_eq!(stack.free(8), Some(2));
        assert_eq!(stack.order(), [1, 3]);
        assert!(stack.bring(3));
        assert!(!stack.bring(3));
        assert_eq!(stack.order(), [3, 1]);
        let full = super::tests::stack(8);
        assert_eq!(full.free(8), None);
    }
}
