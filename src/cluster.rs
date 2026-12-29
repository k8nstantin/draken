//! A cluster of work: a terminal as the root, its splits as the branches, and which of them are seen. A split that is
//! virtual runs behind another one of its place, or has no place at all.

use std::cmp::Reverse;

pub use crate::at::{At, Toward};
use crate::away::{Away, Gone, Stepped};
use crate::stack::Number;

/// From where a place was split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Branch {
    from: At,
    toward: Toward,
    /// The place that was made first has the least.
    made: u32,
}

/// One place: a terminal that is seen, and the virtual ones behind it.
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
}

impl Place {
    /// The terminal that is seen here.
    #[must_use]
    pub fn number(&self) -> Option<Number> {
        self.ring.first().copied()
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
    /// The virtual ones that have no place.
    away: Away,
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
            }],
            away: Away::default(),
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

    /// The place where a terminal runs, seen or behind the one that is seen. None for a virtual one without a place.
    #[must_use]
    pub fn place_of(&self, number: Number) -> Option<&Place> {
        self.places
            .iter()
            .find(|place| place.ring.contains(&number))
    }

    /// Whether a terminal belongs to it, seen or virtual.
    #[must_use]
    pub fn holds(&self, number: Number) -> bool {
        self.place_of(number).is_some() || self.away.holds(number)
    }

    /// Every terminal in it, the virtual ones too.
    pub fn numbers(&self) -> impl Iterator<Item = Number> + '_ {
        self.places
            .iter()
            .flat_map(|place| place.ring.iter().copied())
            .chain(self.away.numbers())
    }

    /// The splits that are virtual, behind another one or without a place, the lowest number first.
    #[must_use]
    pub fn virtuals(&self) -> Vec<Number> {
        let behind = self
            .places
            .iter()
            .flat_map(|place| place.ring.iter().skip(1));
        let mut all: Vec<Number> = behind.copied().chain(self.away.numbers()).collect();
        all.sort_unstable();
        all
    }

    /// How many run in it.
    #[must_use]
    pub fn count(&self) -> usize {
        self.numbers().count()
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

    /// Selects a terminal; a virtual one is seen from now on, at its place, or where it comes back to when it has none.
    /// False when it is not in here.
    pub fn select(&mut self, number: Number) -> bool {
        if let Some(gone) = self.away.take(number) {
            self.come_back(&gone);
        }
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

    /// Makes a split virtual. One with others at its place goes behind them, and the one that was seen before it steps
    /// forward. One that is alone there goes from its place, which is closed up as `remove` does it. False for the
    /// root, for one that is not seen and for one that is not in here.
    pub fn put_behind(&mut self, number: Number) -> bool {
        let mut splits = self.places.iter_mut().filter(|one| one.branch.is_some());
        let Some(place) = splits.find(|one| one.number() == Some(number)) else {
            return false;
        };
        if place.ring.len() > 1 {
            place.ring.rotate_left(1);
            return true;
        }
        let (at, branch) = (place.at, place.branch);
        let from = branch.and_then(|branch| self.place(branch.from)?.number());
        let stepped = self.close_up(at);
        if let (Some(from), Some(branch)) = (from, branch) {
            self.away.put(Gone {
                number,
                at,
                toward: branch.toward,
                from,
                stepped,
            });
        }
        true
    }

    /// Gives a virtual split without a place one again. What had stepped in for it steps out, when that is still as it
    /// was; else it stands where it stood, or at the next free place.
    fn come_back(&mut self, gone: &Gone) {
        let steps_out = self.is_as_left(gone);
        let at = if steps_out {
            gone.stepped.last().map_or(gone.at, |last| last.from)
        } else {
            self.free_for(gone)
        };
        let toward = match gone.stepped.last() {
            Some(last) if steps_out => last.toward,
            Some(_) | None => gone.toward,
        };
        self.made += 1;
        self.places.push(Place {
            at,
            ring: vec![gone.number],
            made: vec![gone.number],
            branch: Some(Branch {
                from: at.next(toward.back()),
                toward,
                made: self.made,
            }),
        });
        if !steps_out {
            return;
        }
        // From the new place back to where it stood, each one hands what it holds on to the place it had come from.
        let mut free = at;
        let nearer = gone.stepped.iter().rev().skip(1).map(|step| step.from);
        for place in nearer.chain([gone.at]) {
            self.swap(place, free);
            free = place;
        }
    }

    /// Lets two places change what runs there.
    fn swap(&mut self, one: At, other: At) {
        let (held, others) = (self.take_from(one), self.take_from(other));
        for (at, (ring, made)) in [(one, others), (other, held)] {
            if let Some(place) = self.places.iter_mut().find(|place| place.at == at) {
                (place.ring, place.made) = (ring, made);
            }
        }
    }

    /// Takes all that runs at a place out of it: the one that is seen first, and the same as they came.
    fn take_from(&mut self, at: At) -> (Vec<Number>, Vec<Number>) {
        let mut all = self.places.iter_mut();
        let place = all.find(|place| place.at == at);
        place.map_or_else(Default::default, |place| {
            (
                std::mem::take(&mut place.ring),
                std::mem::take(&mut place.made),
            )
        })
    }

    /// Whether those that stepped in for a split still stand where that took them, and the place the last of them came
    /// from can be made again.
    fn is_as_left(&self, gone: &Gone) -> bool {
        let Some(last) = gone.stepped.last() else {
            return false;
        };
        let mut now = gone.at;
        for step in &gone.stepped {
            if self
                .place_of(step.number)
                .is_none_or(|place| place.at != now)
            {
                return false;
            }
            now = step.from;
        }
        self.place(last.from).is_none() && self.place(last.from.next(last.toward.back())).is_some()
    }

    /// Where a split that has no place comes to stand: where it stood, when that is free and the place it was split
    /// from is there; else the next free place in its direction from the terminal it was split from, or from the root.
    fn free_for(&self, gone: &Gone) -> At {
        let has_neighbour = self.place(gone.at.next(gone.toward.back())).is_some();
        if has_neighbour && self.place(gone.at).is_none() {
            return gone.at;
        }
        let from = self.place_of(gone.from).map_or(At::ROOT, |place| place.at);
        let mut at = from.next(gone.toward);
        // bounded-by: each turn passes one place of the cluster, and it has no two at one point
        while self.place(at).is_some() {
            at = at.next(gone.toward);
        }
        at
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
        if self.away.take(number).is_some() {
            return true;
        }
        let mut splits = self.places.iter_mut().filter(|one| one.branch.is_some());
        let Some(place) = splits.find(|one| one.ring.contains(&number)) else {
            return false;
        };
        if place.ring.len() == 1 {
            let at = place.at;
            self.close_up(at);
            return true;
        }
        place.ring.retain(|other| *other != number);
        place.made.retain(|other| *other != number);
        true
    }

    /// Takes all that runs at a place out of it, and what is next in line steps in. The one that was selected stays it,
    /// also where it stepped in further on; when it went itself, the one that stepped in is selected, or the one the
    /// place was split from. Answers who stepped in.
    fn close_up(&mut self, at: At) -> Vec<Stepped> {
        let was_here = self.selected == at;
        let selected = self.selected().filter(|_| !was_here);
        let from = self.place(at).and_then(|place| place.branch);
        let stepped = self.step_in(at);
        self.selected = match selected.and_then(|selected| self.place_of(selected)) {
            Some(place) => place.at,
            None => self
                .place(at)
                .map_or(from.map_or(At::ROOT, |branch| branch.from), |place| {
                    place.at
                }),
        };
        stepped
    }

    /// Fills a place whose terminals go with the first in line of those split from it: straight on, then the oldest. The
    /// place that one left is filled in the same way, up to the end of the branch, which goes.
    fn step_in(&mut self, empty: At) -> Vec<Stepped> {
        let mut hole = empty;
        let mut stepped = Vec::new();
        while let Some((next, toward)) = self.first_in_line(hole) {
            let (ring, made) = self.take_from(next);
            if let Some(number) = ring.first().copied() {
                stepped.push(Stepped {
                    number,
                    from: next,
                    toward,
                });
            }
            if let Some(place) = self.places.iter_mut().find(|place| place.at == hole) {
                (place.ring, place.made) = (ring, made);
            }
            hole = next;
        }
        self.places.retain(|place| place.at != hole);
        stepped
    }

    /// The place that steps in for one, and the direction in which it was split from it.
    fn first_in_line(&self, from: At) -> Option<(At, Toward)> {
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
        first.and_then(|place| Some((place.at, place.branch?.toward)))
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
        assert_eq!((cluster.count(), cluster.virtuals()), (3, vec![3]));
        let place = cluster.place(at(1, 0)).unwrap();
        assert_eq!(place.ring(), [2, 3]);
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
    fn a_split_alone_at_its_place_goes_from_the_cluster_and_runs_on_in_it() {
        for (toward, spot) in [
            (Up, (0, -1)),
            (Down, (0, 1)),
            (Left, (-1, 0)),
            (Right, (1, 0)),
        ] {
            let mut cluster = made(&[(1, toward, 2)]);
            assert!(cluster.put_behind(2));
            assert_eq!(seen(&cluster), [(0, 0, 1)], "no place is left of it");
            assert_eq!(cluster.selected(), Some(1), "the one it was split from");
            assert_eq!((cluster.count(), cluster.virtuals()), (2, vec![2]));
            assert!(cluster.holds(2) && cluster.place_of(2).is_none());
            assert_eq!(cluster.numbers().collect::<Vec<_>>(), [1, 2]);
            assert!(!cluster.is_taken(toward), "a new split has room there");
            assert!(!cluster.put_behind(2), "it is virtual already");
            assert!(cluster.select(2));
            assert!(
                seen(&cluster).contains(&(spot.0, spot.1, 2)),
                "where it stood"
            );
            assert_eq!((cluster.selected(), cluster.virtuals()), (Some(2), vec![]));
        }
    }

    #[test]
    fn what_stepped_in_for_a_virtual_one_steps_out_again() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3), (3, Down, 4)]);
        let before = seen(&cluster);
        cluster.select(4);
        assert!(cluster.put_behind(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3), (2, 0, 4)]);
        assert_eq!(cluster.selected(), Some(4), "the selected one stays it");
        assert!(cluster.select(2));
        assert_eq!(seen(&cluster), before);
        assert_eq!(cluster.selected(), Some(2));
        // It is split from as before: closing the one in the middle lets the next ones step in.
        assert!(cluster.remove(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3), (2, 0, 4)]);
    }

    #[test]
    fn two_that_went_come_back_in_either_order() {
        for (first, second) in [(2, 3), (3, 2)] {
            let mut cluster = made(&[(1, Right, 2), (2, Right, 3)]);
            assert!(cluster.put_behind(2));
            assert!(cluster.put_behind(3));
            assert_eq!(
                (seen(&cluster), cluster.virtuals()),
                (vec![(0, 0, 1)], vec![2, 3])
            );
            assert!(cluster.select(first));
            assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, first)]);
            assert!(cluster.select(second));
            assert_eq!(
                seen(&cluster),
                [(0, 0, 1), (1, 0, 2), (2, 0, 3)],
                "{first} first"
            );
        }
    }

    #[test]
    fn one_whose_place_was_taken_meanwhile_stands_at_the_next_free_one() {
        let mut cluster = made(&[(1, Right, 2)]);
        assert!(cluster.put_behind(2));
        assert!(cluster.split(Right, 3));
        assert!(cluster.select(3) && cluster.split(Right, 4));
        assert!(cluster.select(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3), (2, 0, 4), (3, 0, 2)]);
    }

    #[test]
    fn one_whose_neighbour_went_meanwhile_stands_beside_the_one_it_was_split_from_or_the_root() {
        // 1 2 3 in a row and 4 below 3. 4 goes, then 3 closes: nothing stands beside the place of 4 any more.
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3), (3, Down, 4)]);
        assert!(cluster.put_behind(4));
        assert!(cluster.remove(3));
        assert!(cluster.select(4));
        assert_eq!(seen(&cluster), [(0, 0, 1), (0, 1, 4), (1, 0, 2)]);
        // The one it was split from is there, and has moved up.
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3), (3, Down, 4)]);
        assert!(cluster.put_behind(4));
        assert!(cluster.remove(2));
        assert!(cluster.select(4));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3), (1, 1, 4)]);
    }

    #[test]
    fn a_virtual_one_without_a_place_ends_and_nothing_moves() {
        let mut cluster = made(&[(1, Right, 2), (2, Right, 3)]);
        assert!(cluster.put_behind(2));
        cluster.select(3);
        assert!(cluster.remove(2));
        assert_eq!(seen(&cluster), [(0, 0, 1), (1, 0, 3)]);
        assert_eq!((cluster.selected(), cluster.count()), (Some(3), 2));
        assert!(!cluster.select(2), "it is gone");
    }

    #[test]
    fn the_virtual_ones_are_told_by_their_numbers_wherever_they_are() {
        let mut cluster = made(&[(1, Right, 2), (1, Left, 3)]);
        cluster.cover(4);
        assert!(cluster.put_behind(2));
        assert_eq!(cluster.virtuals(), [2, 3]);
    }

    #[test]
    fn an_arrow_goes_straight_on_over_a_place_where_none_stands() {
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

    /// Every place was split from one that is there, no two lie at one point, and each runs at one place.
    fn is_sound(cluster: &Cluster) -> bool {
        let places: BTreeSet<At> = cluster.places().iter().map(|place| place.at).collect();
        let runs: BTreeSet<Number> = cluster.numbers().collect();
        let mut splits = cluster.places().iter().skip(1);
        let held = |place: &Place| {
            let branch = place.branch.unwrap();
            cluster.place(branch.from).is_some()
                && branch.from.next(branch.toward) == place.at
                && !place.ring.is_empty()
        };
        splits.all(held)
            && places.len() == cluster.places().len()
            && runs.len() == cluster.count()
            && cluster.selected().is_some()
            && cluster.places()[0].at == At::ROOT
    }

    #[test]
    fn three_hundred_clusters_whose_splits_go_and_come_at_random_stay_sound_and_lose_nothing() {
        let mut dice = Dice(11);
        for round in 0..300 {
            let mut cluster = random(&mut dice);
            let mut all: Vec<Number> = cluster.numbers().collect();
            all.sort_unstable();
            for step in 0..60 {
                let one = all[dice.under(all.len())];
                if dice.under(2) == 0 {
                    cluster.put_behind(one);
                } else {
                    assert!(cluster.select(one));
                    assert_eq!(cluster.selected(), Some(one));
                    assert!(!cluster.virtuals().contains(&one));
                }
                let mut now: Vec<Number> = cluster.numbers().collect();
                now.sort_unstable();
                assert_eq!(now, all, "round {round}, step {step}");
                assert!(
                    is_joined(&cluster),
                    "round {round}, step {step}: {cluster:?}"
                );
                assert!(
                    is_sound(&cluster),
                    "round {round}, step {step}: {cluster:?}"
                );
            }
        }
    }

    #[test]
    fn a_split_that_goes_and_comes_back_at_once_changes_nothing() {
        let mut dice = Dice(5);
        for round in 0..300 {
            let mut cluster = random(&mut dice);
            let before = seen(&cluster);
            let all: Vec<Number> = cluster
                .places()
                .iter()
                .skip(1)
                .filter_map(Place::number)
                .collect();
            for one in all {
                let is_alone = cluster.place_of(one).unwrap().ring().len() == 1;
                if is_alone && cluster.put_behind(one) {
                    assert!(cluster.select(one));
                    assert_eq!(seen(&cluster), before, "round {round}, {one}");
                }
            }
        }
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
