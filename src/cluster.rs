//! A cluster of work: a terminal as the root, its splits as the branches, and which of them are seen.

use std::cmp::Reverse;

use crate::stack::Number;

/// A direction in which a terminal is split or the next one is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    /// To the one above.
    Up,
    /// To the one below.
    Down,
    /// To the one on the left.
    Left,
    /// To the one on the right.
    Right,
}

impl Toward {
    /// Every direction, in the order of the menu.
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];
}

/// Where a place lies, counted from the root: above zero is to the right and further down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    /// So many places across.
    pub across: i32,
    /// So many places down.
    pub down: i32,
}

impl At {
    /// Where the root stands.
    pub const ROOT: Self = Self { across: 0, down: 0 };

    /// As much further as another place is from the root.
    #[must_use]
    pub const fn moved(self, Self { across, down }: Self) -> Self {
        Self {
            across: self.across + across,
            down: self.down + down,
        }
    }

    /// The place next to it.
    #[must_use]
    pub const fn next(self, toward: Toward) -> Self {
        let (across, down) = match toward {
            Toward::Up => (0, -1),
            Toward::Down => (0, 1),
            Toward::Left => (-1, 0),
            Toward::Right => (1, 0),
        };
        self.moved(Self { across, down })
    }

    /// How far another place lies in a direction, when it lies straight that way.
    fn steps(self, toward: Toward, other: Self) -> Option<i32> {
        let (across, down) = (other.across - self.across, other.down - self.down);
        let (steps, aside) = match toward {
            Toward::Up => (-down, across),
            Toward::Down => (down, across),
            Toward::Left => (-across, down),
            Toward::Right => (across, down),
        };
        (steps > 0 && aside == 0).then_some(steps)
    }
}

/// From where a place was split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Branch {
    from: At,
    toward: Toward,
    /// The place that was made first has the least.
    made: u32,
}

/// One place: a terminal that is seen, and the virtual ones behind it. A place can stand empty: then none is seen, and
/// all that run there are virtual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Where it lies.
    pub at: At,
    /// All that run here: the one that is seen, then the one that was seen before it, and so on.
    ring: Vec<Number>,
    /// The same in the order in which they came here.
    made: Vec<Number>,
    /// None for the root.
    branch: Option<Branch>,
    /// Whether none of them is seen.
    empty: bool,
}

impl Place {
    /// The terminal that is seen here.
    #[must_use]
    pub fn number(&self) -> Option<Number> {
        self.ring.first().copied().filter(|_| !self.empty)
    }

    /// Whether the place stands empty: all that run here are virtual, and none is seen.
    #[must_use]
    pub const fn stands_empty(&self) -> bool {
        self.empty
    }

    /// All that run here, in the order in which they are turned through: the one that is seen, then the one that was
    /// seen last before it, and so on.
    #[must_use]
    pub fn ring(&self) -> &[Number] {
        &self.ring
    }

    /// Which one that is of all that run here, counted from 0 in the order in which they came. It stays the same, however
    /// they are turned.
    #[must_use]
    pub fn count_of(&self, number: Number) -> Option<usize> {
        self.made.iter().position(|other| *other == number)
    }

    /// Puts one of them in front of the others, a new one too.
    fn show(&mut self, number: Number) {
        if !self.made.contains(&number) {
            self.made.push(number);
        }
        self.ring.retain(|other| *other != number);
        self.ring.insert(0, number);
        self.empty = false;
    }
}

/// How far the places of a cluster reach on each side of the root, in places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// The outermost place at the left top.
    pub first: At,
    /// The outermost place at the right bottom.
    pub last: At,
}

/// A terminal with all its splits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    /// The root first; the others as they were made.
    places: Vec<Place>,
    selected: At,
    /// How many places were made so far.
    made: u32,
}

impl Cluster {
    /// A terminal without splits.
    #[must_use]
    pub fn new(root: Number) -> Self {
        Self {
            places: vec![Place {
                at: At::ROOT,
                ring: vec![root],
                made: vec![root],
                branch: None,
                empty: false,
            }],
            selected: At::ROOT,
            made: 0,
        }
    }

    /// The terminal all others were split from.
    #[must_use]
    pub fn root(&self) -> Option<Number> {
        self.place(At::ROOT).and_then(Place::number)
    }

    /// Every place, the root first.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The place at a point, if a terminal stands there.
    #[must_use]
    pub fn place(&self, at: At) -> Option<&Place> {
        self.places.iter().find(|place| place.at == at)
    }

    /// The place where a terminal runs, seen or virtual.
    #[must_use]
    pub fn place_of(&self, number: Number) -> Option<&Place> {
        self.places
            .iter()
            .find(|place| place.ring.contains(&number))
    }

    /// Whether a terminal belongs to it, seen or virtual.
    #[must_use]
    pub fn holds(&self, number: Number) -> bool {
        self.place_of(number).is_some()
    }

    /// Every terminal in it, the virtual ones too.
    pub fn numbers(&self) -> impl Iterator<Item = Number> + '_ {
        self.places
            .iter()
            .flat_map(|place| place.ring.iter().copied())
    }

    /// How many run in it.
    #[must_use]
    pub fn count(&self) -> usize {
        self.places.iter().map(|place| place.ring.len()).sum()
    }

    /// How many of them are seen: one at each place that does not stand empty.
    #[must_use]
    pub fn seen(&self) -> usize {
        self.places.iter().filter(|place| !place.empty).count()
    }

    /// The place that is selected.
    #[must_use]
    pub const fn selected_at(&self) -> At {
        self.selected
    }

    /// The terminal that is selected.
    #[must_use]
    pub fn selected(&self) -> Option<Number> {
        self.place(self.selected).and_then(Place::number)
    }

    /// How far its places reach.
    #[must_use]
    pub fn reach(&self) -> Reach {
        let start = Reach {
            first: At::ROOT,
            last: At::ROOT,
        };
        self.places
            .iter()
            .fold(start, |Reach { first, last }, place| Reach {
                first: At {
                    across: first.across.min(place.at.across),
                    down: first.down.min(place.at.down),
                },
                last: At {
                    across: last.across.max(place.at.across),
                    down: last.down.max(place.at.down),
                },
            })
    }

    /// Selects a terminal; a virtual one is seen from now on. False when it is not in here.
    pub fn select(&mut self, number: Number) -> bool {
        let mut all = self.places.iter_mut();
        let Some(place) = all.find(|place| place.ring.contains(&number)) else {
            return false;
        };
        place.show(number);
        self.selected = place.at;
        true
    }

    /// Whether a terminal stands as far from a place as `by` is from the root.
    #[must_use]
    pub fn stands_from(&self, at: At, by: At) -> bool {
        self.place(at.moved(by)).is_some()
    }

    /// Whether a terminal stands next to the selected one in this direction.
    #[must_use]
    pub fn is_taken(&self, toward: Toward) -> bool {
        self.place(self.selected.next(toward)).is_some()
    }

    /// Splits the selected terminal: the new one stands next to it and is selected. False when the place is taken.
    pub fn split(&mut self, toward: Toward, new: Number) -> bool {
        if self.is_taken(toward) {
            return false;
        }
        let from = self.selected;
        self.made += 1;
        self.selected = from.next(toward);
        self.places.push(Place {
            at: self.selected,
            ring: vec![new],
            made: vec![new],
            branch: Some(Branch {
                from,
                toward,
                made: self.made,
            }),
            empty: false,
        });
        true
    }

    /// Puts a new terminal at the place of the selected split; the one seen there is the next one behind it. False at the
    /// root, which has none behind it.
    pub fn cover(&mut self, new: Number) -> bool {
        let at = self.selected;
        let mut splits = self.places.iter_mut().filter(|one| one.branch.is_some());
        let Some(place) = splits.find(|one| one.at == at) else {
            return false;
        };
        place.show(new);
        true
    }

    /// Makes a split virtual: it goes behind the others of its place, and the one that was seen before it steps
    /// forward. Alone at its place it leaves the place empty, and when that place was the selected one, the nearest
    /// place it was split from that is seen is selected. False for the root, for one that is not seen and for one
    /// that is not in here.
    pub fn put_behind(&mut self, number: Number) -> bool {
        let mut splits = self.places.iter_mut().filter(|one| one.branch.is_some());
        let Some(place) = splits.find(|one| one.number() == Some(number)) else {
            return false;
        };
        if place.ring.len() > 1 {
            place.ring.rotate_left(1);
            return true;
        }
        place.empty = true;
        let at = place.at;
        if self.selected == at {
            self.selected = self.seen_before(at);
        }
        true
    }

    /// The nearest place on the way from a place back to the root where a terminal is seen; the place itself first.
    fn seen_before(&self, from: At) -> At {
        let mut at = from;
        // bounded-by: the way back to the root has as many places as the cluster at most
        for _ in 0..self.places.len() {
            let Some(place) = self.place(at) else {
                break;
            };
            let Some(branch) = place.branch.filter(|_| place.empty) else {
                return at;
            };
            at = branch.from;
        }
        At::ROOT
    }

    /// The nearest terminal straight on in a direction, over places where none stands or none is seen.
    #[must_use]
    pub fn beside(&self, toward: Toward) -> Option<Number> {
        let far = |place: &Place| Some((self.selected.steps(toward, place.at)?, place.number()?));
        let nearest = self.places.iter().filter_map(far).min();
        nearest.map(|(_, number)| number)
    }

    /// Takes a split out, and what is next in line steps in: the next virtual one behind it, or else as `step_in` says.
    /// False at the root, with which the whole cluster goes, and for one that is not in here.
    pub fn remove(&mut self, number: Number) -> bool {
        let selected = self.selected();
        let mut splits = self.places.iter_mut().filter(|one| one.branch.is_some());
        let Some(place) = splits.find(|one| one.ring.contains(&number)) else {
            return false;
        };
        place.ring.retain(|other| *other != number);
        place.made.retain(|other| *other != number);
        if !place.ring.is_empty() {
            return true;
        }
        let (at, from) = (place.at, place.branch.map(|branch| branch.from));
        self.step_in(at);
        // One that stepped in further on stays the selected one at its new place.
        let stays = selected.is_some_and(|selected| self.select(selected));
        if !stays {
            let left = self
                .place(at)
                .map_or(from.unwrap_or(At::ROOT), |place| place.at);
            self.selected = self.seen_before(left);
        }
        true
    }

    /// Fills an empty place with the first in line of those split from it: straight on, then the oldest. The place that
    /// one left is filled in the same way, up to the end of the branch, which goes.
    fn step_in(&mut self, empty: At) {
        let mut hole = empty;
        while let Some(next) = self.first_in_line(hole) {
            let Some(from) = self.places.iter_mut().find(|place| place.at == next) else {
                break;
            };
            let (ring, made, empty) = (
                std::mem::take(&mut from.ring),
                std::mem::take(&mut from.made),
                from.empty,
            );
            if let Some(place) = self.places.iter_mut().find(|place| place.at == hole) {
                (place.ring, place.made, place.empty) = (ring, made, empty);
            }
            hole = next;
        }
        self.places.retain(|place| place.at != hole);
    }

    fn first_in_line(&self, from: At) -> Option<At> {
        let straight = self.place(from)?.branch?.toward;
        let split_from_it = |place: &&Place| place.branch.is_some_and(|branch| branch.from == from);
        let first = self
            .places
            .iter()
            .filter(split_from_it)
            .max_by_key(|place| {
                place
                    .branch
                    .map(|branch| (branch.toward == straight, Reverse(branch.made)))
            });
        first.map(|place| place.at)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::Toward::{Down, Left, Right, Up};
    use super::*;

    const fn at(across: i32, down: i32) -> At {
        At { across, down }
    }

    /// Splits this terminal that way.
    fn split(cluster: &mut Cluster, from: Number, toward: Toward, new: Number) {
        assert!(cluster.select(from));
        assert!(cluster.split(toward, new));
    }

    fn made(splits: &[(Number, Toward, Number)]) -> Cluster {
        let mut cluster = Cluster::new(1);
        for (from, toward, new) in splits {
            split(&mut cluster, *from, *toward, *new);
        }
        cluster
    }

    fn seen(cluster: &Cluster) -> Vec<(i32, i32, Number)> {
        let mut all: Vec<_> = cluster
            .places()
            .iter()
            .map(|one| (one.at.across, one.at.down, one.number().unwrap()))
            .collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn it_splits_in_every_direction_also_from_a_split_and_selects_the_new_one() {
        let cluster = made(&[
            (1, Up, 2),
            (1, Down, 3),
            (1, Left, 4),
            (1, Right, 5),
            (5, Right, 6),
        ]);
        assert_eq!(cluster.selected(), Some(6));
        assert_eq!(
            seen(&cluster),
            [
                (-1, 0, 4),
                (0, -1, 2),
                (0, 0, 1),
                (0, 1, 3),
                (1, 0, 5),
                (2, 0, 6)
            ]
        );
        let Reach { first, last } = cluster.reach();
        assert_eq!((first, last), (at(-1, -1), at(2, 1)));
        assert_eq!((cluster.root(), cluster.count()), (Some(1), 6));
    }

    #[test]
    fn above_the_right_one_and_right_of_the_upper_one_are_one_place() {
        let mut cluster = made(&[(1, Up, 2), (1, Right, 3), (3, Up, 4)]);
        cluster.select(2);
        assert!(cluster.is_taken(Right));
        assert!(!cluster.split(Right, 9), "it is taken");
        assert!(!cluster.holds(9));
        assert_eq!(cluster.selected(), Some(2));
        assert_eq!(cluster.beside(Right), Some(4));
    }

    #[test]
    fn a_virtual_one_takes_the_place_and_the_old_one_is_next_behind_it() {
        let mut cluster = made(&[(1, Right, 2)]);
        assert!(cluster.cover(3));
        assert!(cluster.cover(4));
        let place = cluster.place(at(1, 0)).unwrap();
        assert_eq!(place.ring(), [4, 3, 2]);
        let counts = [2, 3, 4, 9].map(|number| place.count_of(number));
        assert_eq!(counts, [Some(0), Some(1), Some(2), None], "as they came");
        assert_eq!(cluster.selected(), Some(4));
        assert!(cluster.select(2), "a virtual one that is selected is seen");
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 2)]);
        cluster.select(1);
        assert!(!cluster.cover(9), "the root has none behind it");
        assert!(!cluster.select(9));
        assert_eq!(cluster.numbers().collect::<Vec<_>>(), [1, 2, 4, 3]);
    }

    #[test]
    fn a_split_that_is_made_virtual_goes_behind_and_the_one_seen_before_it_steps_forward() {
        let mut cluster = made(&[(1, Right, 2)]);
        assert!(cluster.cover(3));
        assert!(cluster.put_behind(3));
        assert_eq!((cluster.count(), cluster.seen()), (3, 2));
        let place = cluster.place(at(1, 0)).unwrap();
        assert_eq!(place.ring(), [2, 3]);
        assert!(!place.stands_empty());
        assert_eq!([place.count_of(2), place.count_of(3)], [Some(0), Some(1)]);
        assert_eq!(
            cluster.selected(),
            Some(2),
            "the place stays the selected one"
        );
        assert!(!cluster.put_behind(3), "it is virtual already");
        assert!(
            !cluster.put_behind(1),
            "the root goes with all its splits only"
        );
        assert!(!cluster.put_behind(9));
        assert_eq!(cluster.place(at(1, 0)).unwrap().ring(), [2, 3]);
    }

    #[test]
    fn a_split_alone_at_its_place_leaves_it_empty_and_comes_back_when_it_is_selected() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3)]);
        assert!(cluster.select(2));
        assert!(cluster.put_behind(2));
        let place = cluster.place(at(1, 0)).unwrap();
        assert!(place.stands_empty());
        assert_eq!((place.number(), place.ring()), (None, &[2][..]));
        assert_eq!(cluster.selected(), Some(1), "the one it was split from");
        assert_eq!((cluster.count(), cluster.places().len()), (3, 3));
        assert_eq!(cluster.seen(), 2, "one of the three is virtual");
        assert!(cluster.is_taken(Right));
        assert!(!cluster.split(Right, 9), "no split into the empty place");
        assert_eq!(cluster.beside(Right), Some(3), "an arrow passes over it");
    }

    #[test]
    fn where_the_one_it_was_split_from_is_virtual_too_the_next_seen_one_is_selected() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3)]);
        assert!(cluster.select(2));
        assert!(cluster.put_behind(2));
        assert!(cluster.select(3));
        assert!(cluster.put_behind(3));
        assert_eq!(cluster.selected(), Some(1), "the next one that is seen");
        assert_eq!(cluster.beside(Right), None);
        assert!(cluster.select(2));
        let place = cluster.place(at(1, 0)).unwrap();
        assert_eq!((place.number(), place.stands_empty()), (Some(2), false));
        assert_eq!(cluster.selected(), Some(2));
    }

    #[test]
    fn a_virtual_one_that_ends_gives_its_empty_place_to_the_next_in_line() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3)]);
        assert!(cluster.select(2));
        assert!(cluster.put_behind(2));
        assert!(cluster.remove(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3)]);
        assert_eq!(cluster.selected(), Some(1));
        // The other way round: the one that steps in is virtual, and its place is empty where it comes to.
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3)]);
        assert!(cluster.put_behind(3));
        assert_eq!(cluster.selected(), Some(2));
        assert!(cluster.remove(2));
        let place = cluster.place(at(1, 0)).unwrap();
        assert_eq!((place.ring(), place.stands_empty()), (&[3][..], true));
        assert_eq!(cluster.places().len(), 2);
        assert_eq!(cluster.selected(), Some(1), "never an empty place");
    }

    #[test]
    fn an_arrow_goes_straight_on_over_an_empty_place() {
        let mut cluster = made(&[(1, Up, 2), (2, Right, 3), (3, Right, 4), (4, Down, 5)]);
        cluster.select(1);
        assert_eq!(
            cluster.beside(Right),
            Some(5),
            "nothing stands between them"
        );
        assert_eq!(cluster.beside(Up), Some(2));
        assert_eq!((cluster.beside(Left), cluster.beside(Down)), (None, None));
        cluster.select(5);
        assert_eq!(cluster.beside(Left), Some(1));
    }

    #[test]
    fn the_next_virtual_one_steps_in_first() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 5)]);
        cluster.select(2);
        cluster.cover(3);
        cluster.cover(4);
        assert!(cluster.remove(4));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3), (2, 0, 5)]);
        cluster.select(2);
        assert!(cluster.remove(3), "one that is not seen");
        assert_eq!(cluster.selected(), Some(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 2), (2, 0, 5)]);
    }

    #[test]
    fn the_one_that_was_seen_before_is_next_and_steps_in() {
        let mut cluster = made(&[(1, Right, 2)]);
        cluster.cover(3);
        cluster.cover(4);
        let ring = |cluster: &Cluster| cluster.place(at(1, 0)).unwrap().ring().to_vec();
        cluster.select(2);
        assert_eq!(ring(&cluster), [2, 4, 3]);
        cluster.select(4);
        assert_eq!(ring(&cluster), [4, 2, 3], "one step there and one back");
        assert_eq!(cluster.place(at(1, 0)).unwrap().count_of(2), Some(0));
        assert!(cluster.remove(4));
        assert_eq!(cluster.selected(), Some(2));
        assert_eq!(cluster.place(at(1, 0)).unwrap().count_of(3), Some(1));
    }

    #[test]
    fn a_row_moves_up_and_brings_its_virtual_ones() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3), (3, Right, 4)]);
        cluster.select(3);
        cluster.cover(5);
        cluster.select(2);
        assert!(cluster.remove(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 5), (2, 0, 4)]);
        assert_eq!(cluster.place(at(1, 0)).unwrap().ring(), [5, 3]);
        assert_eq!(cluster.selected(), Some(5));
    }

    #[test]
    fn the_selected_one_stays_selected_when_it_moves_up() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3), (3, Right, 4)]);
        cluster.select(3);
        assert!(cluster.remove(2));
        assert_eq!(cluster.selected(), Some(3));
        assert_eq!(cluster.selected_at(), at(1, 0));
    }

    #[test]
    fn the_one_straight_on_steps_in_before_older_ones() {
        let mut cluster = made(&[(1, Right, 2), (2, Up, 3), (2, Down, 4), (2, Right, 5)]);
        cluster.select(2);
        cluster.remove(2);
        assert_eq!(
            seen(&cluster),
            [(0, 0, 1), (1, -1, 3), (1, 0, 5), (1, 1, 4)]
        );
    }

    #[test]
    fn where_none_goes_straight_on_the_oldest_steps_in() {
        let mut cluster = made(&[(1, Right, 2), (2, Down, 3), (2, Up, 4)]);
        cluster.select(2);
        cluster.remove(2);
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, -1, 4), (1, 0, 3)]);
    }

    #[test]
    fn the_end_of_a_branch_goes_and_the_one_it_came_from_is_selected() {
        let mut cluster = made(&[(1, Right, 2), (2, Down, 3)]);
        assert!(cluster.remove(3));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 2)]);
        assert_eq!(cluster.selected(), Some(2));
        cluster.select(1);
        assert!(cluster.remove(2), "one that is not selected");
        assert_eq!(cluster.selected(), Some(1));
        assert!(!cluster.remove(1), "with the root the whole cluster goes");
        assert!(!cluster.remove(9));
    }

    /// Numbers that look like chance and are the same in every run.
    struct Dice(u32);

    impl Dice {
        fn under(&mut self, most: usize) -> usize {
            self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (self.0 >> 16) as usize % most
        }
    }

    fn random(dice: &mut Dice) -> Cluster {
        let mut cluster = Cluster::new(1);
        for new in 2..=20 {
            let all: Vec<Number> = cluster.numbers().collect();
            cluster.select(all[dice.under(all.len())]);
            if dice.under(4) == 0 {
                cluster.cover(new);
            } else {
                cluster.split([Up, Down, Left, Right][dice.under(4)], new);
            }
        }
        cluster
    }

    /// Every place can be reached from the root over places beside each other.
    fn is_joined(cluster: &Cluster) -> bool {
        let mut reached = BTreeSet::from([At::ROOT]);
        let mut open = vec![At::ROOT];
        while let Some(here) = open.pop() {
            for next in [Up, Down, Left, Right].map(|toward| here.next(toward)) {
                if cluster.place(next).is_some() && reached.insert(next) {
                    open.push(next);
                }
            }
        }
        reached.len() == cluster.places().len()
    }

    #[test]
    fn three_hundred_clusters_closed_at_random_never_have_a_hole_and_lose_nothing() {
        let mut dice = Dice(7);
        for round in 0..300 {
            let mut cluster = random(&mut dice);
            assert!(cluster.count() > 5, "round {round}");
            while cluster.count() > 1 {
                let mut left: Vec<Number> = cluster.numbers().collect();
                let gone = left.remove(1 + dice.under(left.len() - 1));
                let selected = cluster.selected().filter(|one| *one != gone);
                assert!(cluster.remove(gone));
                let mut now: Vec<Number> = cluster.numbers().collect();
                now.sort_unstable();
                left.sort_unstable();
                assert_eq!(now, left, "only {gone} is gone, round {round}");
                assert!(is_joined(&cluster), "round {round}: {cluster:?}");
                assert!(cluster.selected().is_some());
                assert!(selected.is_none() || cluster.selected() == selected);
                for place in cluster.places().iter().skip(1) {
                    let branch = place.branch.unwrap();
                    assert!(cluster.place(branch.from).is_some());
                    assert_eq!(branch.from.next(branch.toward), place.at);
                }
            }
        }
    }
}
