//! The preview: what it goes through, which picture is the chosen one, and where each of them stands. It knows no window
//! and no desk.

use crate::layout::holds;
use crate::parts::Side;
use crate::stack::Number;
use crate::units::measure;

/// So many points of the wheel go one picture further. constant: one push of a finger goes one or two.
const STEP: f32 = 45.0;
/// How high the chosen picture is, as a share of the room there is. constant: the look of the preview, as of all below.
const HIGH: f32 = 0.62;
/// How wide a picture is at most, as a share of the room.
const WIDE: f32 = 0.92; // constant: see `HIGH`
/// How large the pictures are at the chosen one, beside it and beyond, and how far their middles are from its middle, in
/// heights of the chosen one.
const AWAY: [(f32, f32); 3] = [(1.0, 0.0), (0.8, 0.29), (0.6, 0.506)]; // constant: see `HIGH`

/// One picture, by what it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    /// The number of the window it is in; none for the one with the preview.
    pub window: Option<usize>,
    /// The terminal, or the split.
    pub number: Number,
}

impl Card {
    /// One of the window with the preview.
    #[must_use]
    pub const fn here(number: Number) -> Self {
        Self {
            window: None,
            number,
        }
    }
}

/// What a preview goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    /// All terminals, each with its splits.
    Terminals,
    /// The virtual splits of a side.
    Side {
        /// Which side.
        side: Side,
        /// The split in sight that it was opened on, if there is one.
        from: Option<Number>,
    },
}

/// Whether the chosen picture is taken when Cmd is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// It is: Cmd was held when the preview opened, or while it was turned.
    Held,
    /// Cmd is not held.
    Free,
}

/// Where a picture stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Which one it is, counted from the top.
    pub index: usize,
    /// How far it is from the chosen one.
    pub away: usize,
    /// Left, top, width and height in pixels.
    pub place: [f32; 4],
}

/// The room of the preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// Left, top, width and height in pixels.
    pub area: [f32; 4],
    /// Where the middle of the pictures is wanted, in pixels from the left of the window.
    pub middle: f32,
    /// How high the head of a picture is, above what it shows.
    pub head: f32,
    /// How wide what it shows is, for each pixel of its height.
    pub shape: f32,
}

/// The preview while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Roll {
    through: Through,
    cards: Vec<Card>,
    chosen: usize,
    /// The part of a step the wheel has turned so far, in points.
    turned: f32,
    hold: Hold,
    /// Whether a click has brought one to the front: then letting go only closes the preview.
    clicked: bool,
}

impl Roll {
    /// Opens it on one of these; `None` when there is no other one to show.
    #[must_use]
    pub fn open(through: Through, cards: Vec<Card>, chosen: Card, hold: Hold) -> Option<Self> {
        let chosen = cards.iter().position(|card| *card == chosen).unwrap_or(0);
        let roll = Self {
            through,
            cards,
            chosen,
            turned: 0.0,
            hold,
            clicked: false,
        };
        roll.has_more().then_some(roll)
    }

    /// Whether there is anything to go to.
    fn has_more(&self) -> bool {
        match self.through {
            Through::Terminals => self.cards.len() > 1,
            Through::Side { from, .. } => {
                let is_other = |card: &Card| Some(card.number) != from;
                self.cards.iter().any(is_other)
            }
        }
    }

    /// What it goes through.
    #[must_use]
    pub const fn through(&self) -> Through {
        self.through
    }

    /// All pictures from the top down.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// The one that is taken when the operator lets go.
    #[must_use]
    pub fn chosen(&self) -> Option<Card> {
        self.cards.get(self.chosen).copied()
    }

    /// The wheel turned by so many points; above zero is away from the operator, to the pictures above.
    pub fn turn(&mut self, points: f32) {
        self.turned -= points;
        let steps = (self.turned / STEP).trunc();
        self.turned -= steps * STEP;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a wheel turns by a few pictures, and a cast stops at the end"
        )]
        let steps = steps as isize;
        self.step(steps);
        // At an end nothing is kept: the first turn back is a whole one again.
        if steps != 0 && (self.chosen == 0 || self.chosen + 1 == self.cards.len()) {
            self.turned = 0.0;
        }
    }

    /// Goes so many pictures down, or up when it is below zero, and stops at both ends.
    pub fn step(&mut self, by: isize) {
        let last = self.cards.len().saturating_sub(1);
        self.chosen = self.chosen.saturating_add_signed(by).min(last);
    }

    /// Cmd is held while the preview is turned.
    pub const fn hold(&mut self) {
        self.hold = Hold::Held;
    }

    /// Goes on with what is still open. The next one is chosen when the chosen one is gone. Answers whether there is
    /// still anything to go to.
    pub fn go_on_with(&mut self, open: &[Card]) -> bool {
        let chosen = self.chosen();
        if let Through::Side { from, .. } = &mut self.through {
            *from = from.filter(|number| open.contains(&Card::here(*number)));
            self.cards.retain(|card| open.contains(card));
        } else if self.cards != open {
            self.cards = open.to_vec();
        }
        let still = self.cards.iter().position(|card| Some(*card) == chosen);
        self.chosen = still.unwrap_or(self.chosen);
        self.step(0);
        self.has_more()
    }

    /// The picture at a place, the nearest one where several lie there.
    #[must_use]
    pub fn at(&self, at: [f32; 2], stage: &Stage) -> Option<Card> {
        let spots = self.spots(stage);
        let spot = spots.iter().rev().find(|spot| holds(spot.place, at))?;
        self.cards.get(spot.index).copied()
    }

    /// Notes that a click has brought one to the front.
    pub const fn note_click(&mut self) {
        self.clicked = true;
    }

    /// Whether letting go of Cmd ends it.
    #[must_use]
    pub const fn is_held(&self) -> bool {
        matches!(self.hold, Hold::Held)
    }

    /// What is taken when it ends now; none when that is where it was opened, or when a click has decided already.
    #[must_use]
    pub fn takes(&self) -> Option<Card> {
        let is_from = |card: &Card| match self.through {
            Through::Terminals => false,
            Through::Side { from, .. } => from == Some(card.number),
        };
        self.chosen().filter(|card| !self.clicked && !is_from(card))
    }

    /// Where the pictures stand, the chosen one last: it lies over the others.
    #[must_use]
    pub fn spots(&self, stage: &Stage) -> Vec<Spot> {
        let [left, top, wide, high] = stage.area;
        let tall = high * HIGH;
        let broad = ((tall - stage.head).max(0.0) * stage.shape).min(wide * WIDE);
        let half = broad / 2.0;
        let middle = stage.middle.clamp(left + half, left + wide - half);
        let mut spots = Vec::with_capacity(2 * AWAY.len());
        for (away, (scale, shift)) in AWAY.into_iter().enumerate().rev() {
            let above = self.chosen.checked_sub(away).map(|index| (index, -shift));
            let below = (away > 0).then_some((self.chosen + away, shift));
            for (index, shift) in above.into_iter().chain(below) {
                if index >= self.cards.len() {
                    continue;
                }
                let size = [broad * scale, tall * scale];
                let at = top + high / 2.0 + shift * tall - size[1] / 2.0;
                let place = [middle - size[0] / 2.0, at, size[0], size[1]];
                spots.push(Spot {
                    index,
                    away,
                    place: place.map(f32::round),
                });
            }
        }
        spots
    }
}

/// How much a picture is darkened that is so far from the chosen one, from 0 to 1.
#[must_use]
pub fn dark(away: usize) -> f32 {
    (0.32 * measure(away)).min(1.0) // constant: see `HIGH`
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGE: Stage = Stage {
        area: [0.0, 100.0, 1_000.0, 1_000.0],
        middle: 500.0,
        head: 20.0,
        shape: 1.0,
    };

    fn cards(count: u8) -> Vec<Card> {
        (1..=count).map(Card::here).collect()
    }

    fn all(count: u8, chosen: Number) -> Roll {
        let chosen = Card::here(chosen);
        Roll::open(Through::Terminals, cards(count), chosen, Hold::Held).unwrap()
    }

    fn side(from: Option<Number>, numbers: &[Number]) -> Option<Roll> {
        let through = Through::Side {
            side: Side::Left,
            from,
        };
        let cards: Vec<Card> = numbers.iter().copied().map(Card::here).collect();
        let first = cards.first().copied().unwrap_or(Card::here(0));
        Roll::open(through, cards, first, Hold::Held)
    }

    fn number(card: Option<Card>) -> Number {
        card.unwrap().number
    }

    #[test]
    fn it_opens_only_where_there_is_another_one() {
        let one = Roll::open(Through::Terminals, cards(1), Card::here(1), Hold::Free);
        assert_eq!(one, None);
        assert_eq!(side(Some(4), &[4]), None);
        assert_eq!(side(None, &[]), None);
        assert!(side(Some(4), &[4, 5]).is_some());
        assert!(side(None, &[5]).is_some());
        assert_eq!(number(all(3, 2).chosen()), 2);
    }

    #[test]
    fn the_wheel_goes_one_picture_for_45_points_and_stops_at_both_ends() {
        let mut roll = all(4, 2);
        roll.turn(-44.0);
        assert_eq!(number(roll.chosen()), 2);
        roll.turn(-1.0);
        assert_eq!(number(roll.chosen()), 3);
        roll.turn(-1_000.0);
        assert_eq!(number(roll.chosen()), 4);
        roll.turn(90.0);
        assert_eq!(number(roll.chosen()), 2);
        roll.turn(9_999.0);
        assert_eq!(number(roll.chosen()), 1);
        roll.step(1);
        assert_eq!(number(roll.chosen()), 2);
    }

    #[test]
    fn one_that_closes_leaves_it_and_the_next_one_is_chosen() {
        let mut roll = all(4, 3);
        let open =
            |numbers: &[Number]| -> Vec<Card> { numbers.iter().copied().map(Card::here).collect() };
        assert!(roll.go_on_with(&open(&[2, 3, 4])));
        assert_eq!(number(roll.chosen()), 3, "the chosen one stays");
        assert!(roll.go_on_with(&open(&[2, 4])));
        assert_eq!(number(roll.chosen()), 4, "the next one");
        assert!(roll.go_on_with(&open(&[2, 9])));
        assert_eq!(number(roll.chosen()), 9);
        assert!(!roll.go_on_with(&open(&[2])), "one alone is no preview");
        // Of a side only those are left that are open: no other one joins.
        let mut roll = side(Some(4), &[4, 5, 6]).unwrap();
        roll.step(1);
        assert!(roll.go_on_with(&open(&[1, 5, 6, 7])));
        assert_eq!(roll.cards(), open(&[5, 6]));
        assert_eq!(roll.takes(), Some(Card::here(5)));
        let mut roll = side(Some(4), &[4, 5]).unwrap();
        assert!(!roll.go_on_with(&open(&[1, 4])), "only where it was opened");
    }

    #[test]
    fn letting_go_takes_the_chosen_one_but_where_it_was_opened_and_after_a_click() {
        assert_eq!(all(3, 2).takes(), Some(Card::here(2)));
        let mut roll = side(Some(4), &[4, 5]).unwrap();
        assert_eq!(roll.takes(), None);
        roll.step(1);
        assert_eq!(roll.takes(), Some(Card::here(5)));
        roll.note_click();
        assert_eq!(roll.takes(), None);
    }

    #[test]
    fn five_pictures_stand_one_above_the_other_and_the_chosen_one_lies_over_them() {
        let roll = all(9, 5);
        let spots = roll.spots(&STAGE);
        let order: Vec<_> = spots.iter().map(|spot| (spot.index, spot.away)).collect();
        assert_eq!(order, [(2, 2), (6, 2), (3, 1), (5, 1), (4, 0)]);
        // 620 high, 600 of it below the head, and as wide as that.
        assert_eq!(spots[4].place, [200.0, 290.0, 600.0, 620.0]);
        for spot in &spots {
            let [left, top, wide, high] = spot.place;
            assert!(left >= 0.0 && left + wide <= 1_000.0);
            assert!(top >= 100.0 && top + high <= 1_100.0, "{spot:?}");
        }
        // Of each one behind another the head is seen.
        assert!(spots[0].place[1] + 20.0 <= spots[2].place[1]);
        assert!(spots[2].place[1] + 20.0 <= spots[4].place[1]);
        assert_eq!(roll.at([500.0, 600.0], &STAGE), Some(Card::here(5)));
        assert_eq!(
            roll.at([500.0, spots[2].place[1] + 5.0], &STAGE),
            Some(Card::here(4))
        );
        assert_eq!(
            roll.at([500.0, spots[0].place[1] + 5.0], &STAGE),
            Some(Card::here(3))
        );
        assert_eq!(roll.at([10.0, 600.0], &STAGE), None);
        assert_eq!(all(2, 1).spots(&STAGE).len(), 2, "nothing above the first");
    }

    #[test]
    fn the_pictures_stay_inside_of_their_room() {
        for middle in [0.0, 1_000.0] {
            let stage = Stage { middle, ..STAGE };
            let chosen = all(2, 1).spots(&stage)[1].place;
            assert!(chosen[0] >= 0.0 && chosen[0] + chosen[2] <= 1_000.0);
        }
        let wide = Stage {
            shape: 9.0,
            ..STAGE
        };
        assert_eq!(all(2, 1).spots(&wide)[1].place[2], 920.0);
    }
}
