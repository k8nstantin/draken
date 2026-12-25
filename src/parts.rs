//! One terminal and its splits: which stand on its left, on its right, above and below it, which of them are virtual, and
//! how the window is shared out among those in sight.

use crate::grab::{Line, Run};
use crate::layout::{Divide, Layout, holds};
use crate::stack::Number;
use crate::units::measure;

/// One in sight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Its number.
    pub number: Number,
    /// Its share of the row or the column it stands in.
    pub share: f32,
}

/// Which side of a terminal is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Above.
    Up,
    /// Below.
    Down,
}

impl Side {
    /// All four, as the menu lists them.
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];

    /// How what is on this side stands: beside the terminal, or above and below it.
    const fn run(self) -> Run {
        match self {
            Self::Left | Self::Right => Run::Across,
            Self::Up | Self::Down => Run::Down,
        }
    }

    /// What it is called where Draken says which side is meant.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Up => "top",
            Self::Down => "bottom",
        }
    }
}

/// What lies at a place of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lies {
    /// This line between two places.
    Line(Line),
    /// The terminal or the split with this number.
    Split(Number),
}

/// What comes next in a direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// This one, which is in sight.
    One(Number),
    /// A side whose splits are all virtual.
    Virtual(Side),
}

/// The splits of one side.
#[derive(Debug, Clone, Default, PartialEq)]
struct Flank {
    /// Those in sight, from the terminal outward.
    seen: Vec<Part>,
    /// Those that are virtual, in the order in which they became so.
    virtuals: Vec<Number>,
}

/// Where everything lies.
struct Laid {
    places: Vec<(Number, [f32; 4])>,
    divides: Vec<Divide>,
}

/// One terminal and its splits.
#[derive(Debug, Clone, PartialEq)]
pub struct Parts {
    terminal: Number,
    /// The share of the row that the terminal has together with what is above and below it.
    wide: f32,
    /// The share of that column that the terminal has.
    high: f32,
    left: Flank,
    right: Flank,
    up: Flank,
    down: Flank,
    /// The one the keys go to, which is in sight.
    selected: Number,
    /// Whether the selected one fills the window for now.
    pub filled: bool,
}

impl Parts {
    /// A terminal without splits.
    #[must_use]
    pub fn new(terminal: Number) -> Self {
        Self {
            terminal,
            wide: 1.0,
            high: 1.0,
            left: Flank::default(),
            right: Flank::default(),
            up: Flank::default(),
            down: Flank::default(),
            selected: terminal,
            filled: false,
        }
    }

    const fn flank(&self, side: Side) -> &Flank {
        match side {
            Side::Left => &self.left,
            Side::Right => &self.right,
            Side::Up => &self.up,
            Side::Down => &self.down,
        }
    }

    const fn flank_mut(&mut self, side: Side) -> &mut Flank {
        match side {
            Side::Left => &mut self.left,
            Side::Right => &mut self.right,
            Side::Up => &mut self.up,
            Side::Down => &mut self.down,
        }
    }

    /// The terminal itself.
    #[must_use]
    pub const fn terminal(&self) -> Number {
        self.terminal
    }

    /// The one the keys go to.
    #[must_use]
    pub const fn selected(&self) -> Number {
        self.selected
    }

    /// Selects one that is in sight. The window is shared out again when it was filled by another one.
    pub fn select(&mut self, number: Number) {
        if self.selected != number && self.shows(number) {
            self.selected = number;
            self.filled = false;
        }
    }

    /// The terminal and all its splits, virtual ones too.
    #[must_use]
    pub fn numbers(&self) -> Vec<Number> {
        let splits = self.splits().into_iter().map(|(number, _)| number);
        std::iter::once(self.terminal).chain(splits).collect()
    }

    /// Its splits side by side as the strip shows them, each with its side: those of a side from the terminal outward,
    /// and after them the virtual ones.
    #[must_use]
    pub fn splits(&self) -> Vec<(Number, Side)> {
        let sides = [Side::Left, Side::Up, Side::Down, Side::Right];
        let of = |side| {
            let flank = self.flank(side);
            let seen = flank.seen.iter().map(|part| part.number);
            let all = seen.chain(flank.virtuals.iter().copied());
            all.map(move |number| (number, side))
        };
        sides.into_iter().flat_map(of).collect()
    }

    /// Those in sight as they are read: from left to right and from the top down.
    #[must_use]
    pub fn in_sight(&self) -> Vec<Number> {
        let mut all = Vec::new();
        for part in self.lined_up(Run::Across) {
            if part.number == self.terminal {
                all.extend(self.lined_up(Run::Down).iter().map(|part| part.number));
            } else {
                all.push(part.number);
            }
        }
        all
    }

    /// Whether any split is in sight.
    #[must_use]
    pub fn split(&self) -> bool {
        Side::ALL
            .iter()
            .any(|side| !self.flank(*side).seen.is_empty())
    }

    /// Whether the terminal has a split, in sight or virtual.
    #[must_use]
    pub fn has_splits(&self) -> bool {
        !self.splits().is_empty()
    }

    /// Whether this is the terminal or one of its splits.
    #[must_use]
    pub fn holds(&self, number: Number) -> bool {
        number == self.terminal || self.side_of(number).is_some()
    }

    /// Whether this one is in sight.
    #[must_use]
    pub fn shows(&self, number: Number) -> bool {
        let is_virtual = |side: &Side| self.flank(*side).virtuals.contains(&number);
        self.holds(number) && !Side::ALL.iter().any(is_virtual)
    }

    /// The side a split stands on, or stood on before it became virtual.
    #[must_use]
    pub fn side_of(&self, number: Number) -> Option<Side> {
        let mut all = self.splits().into_iter();
        all.find(|(one, _)| *one == number).map(|(_, side)| side)
    }

    /// The virtual splits of a side.
    #[must_use]
    pub fn virtuals(&self, side: Side) -> &[Number] {
        &self.flank(side).virtuals
    }

    /// The split in sight that stands furthest out on a side.
    #[must_use]
    pub fn outermost(&self, side: Side) -> Option<Number> {
        self.flank(side).seen.last().map(|part| part.number)
    }

    /// What shares out the row or the column. In the row the terminal stands for all of its column.
    fn lined_up(&self, run: Run) -> Vec<Part> {
        let (first, share, last) = match run {
            Run::Across => (&self.left, self.wide, &self.right),
            Run::Down => (&self.up, self.high, &self.down),
        };
        let own = Part {
            number: self.terminal,
            share,
        };
        let before = first.seen.iter().rev().copied();
        let after = last.seen.iter().copied();
        before.chain([own]).chain(after).collect()
    }

    /// The shares of what is lined up.
    fn shares(&mut self, run: Run) -> Vec<&mut f32> {
        let (first, own, last) = match run {
            Run::Across => (&mut self.left, &mut self.wide, &mut self.right),
            Run::Down => (&mut self.up, &mut self.high, &mut self.down),
        };
        let before = first.seen.iter_mut().rev().map(|part| &mut part.share);
        let after = last.seen.iter_mut().map(|part| &mut part.share);
        before.chain([own]).chain(after).collect()
    }

    /// Brings the shares to one whole.
    fn make_whole(&mut self, run: Run) {
        let mut shares = self.shares(run);
        let sum: f32 = shares.iter().map(|share| **share).sum();
        for share in &mut shares {
            **share /= sum;
        }
    }

    /// Puts a new split, or a virtual one, furthest out on a side, and selects it. It gets an equal share, and the
    /// others give up theirs alike.
    pub fn put(&mut self, side: Side, number: Number) {
        let count = self.lined_up(side.run()).len();
        let share = 1.0 / measure(count);
        let flank = self.flank_mut(side);
        flank.virtuals.retain(|other| *other != number);
        // The others have one whole together, so a share of so much is as large as each of them on average.
        flank.seen.push(Part { number, share });
        self.make_whole(side.run());
        self.selected = number;
        self.filled = false;
    }

    /// Brings a virtual split to the front: it stands furthest out on its side, and is selected.
    pub fn bring(&mut self, number: Number) {
        if let Some(side) = self.side_of(number).filter(|_| !self.shows(number)) {
            self.put(side, number);
        }
    }

    /// Makes a split virtual. The others share its room in proportion to theirs.
    pub fn hide(&mut self, number: Number) {
        if let Some(side) = self.side_of(number).filter(|_| self.shows(number)) {
            self.remove(number);
            self.flank_mut(side).virtuals.push(number);
        }
    }

    /// Puts a virtual split in the place of one that is in sight on the same side, which is virtual then. The new one is
    /// selected, and nothing else moves.
    pub fn change(&mut self, old: Number, new: Number) {
        let Some(side) = self.side_of(old) else {
            return;
        };
        let flank = self.flank_mut(side);
        let seen = flank.seen.iter_mut().find(|part| part.number == old);
        let hidden = flank.virtuals.iter_mut().find(|other| **other == new);
        if let (Some(seen), Some(hidden)) = (seen, hidden) {
            (seen.number, *hidden) = (new, old);
            // One that fills the window leaves that to the one that comes for it.
            self.filled &= self.selected == old;
            self.selected = new;
        }
    }

    /// Takes a split out. The others share its room in proportion to theirs, and no virtual one comes for it. When it was
    /// selected, the terminal is.
    pub fn remove(&mut self, number: Number) {
        let Some(side) = self.side_of(number) else {
            return;
        };
        let was_seen = self.shows(number);
        let flank = self.flank_mut(side);
        flank.seen.retain(|part| part.number != number);
        flank.virtuals.retain(|other| *other != number);
        if was_seen {
            self.make_whole(side.run());
            self.filled = false;
        }
        if self.selected == number {
            self.selected = self.terminal;
        }
    }

    fn laid(&self, layout: &Layout) -> Laid {
        let [width, height] = layout.window;
        let whole = [0.0, 0.0, width, height];
        let row = spread(&self.lined_up(Run::Across), Run::Across, whole, layout);
        let mut column = Laid {
            places: Vec::new(),
            divides: Vec::new(),
        };
        let mut places = Vec::new();
        for (number, place) in row.places {
            if number == self.terminal {
                column = spread(&self.lined_up(Run::Down), Run::Down, place, layout);
                places.append(&mut column.places);
            } else {
                places.push((number, place));
            }
        }
        // A line has the colour of the first one before it: of a column that is the top one.
        let top = self.outermost(Side::Up).unwrap_or(self.terminal);
        let mut divides = row.divides;
        for divide in &mut divides {
            if divide.before == self.terminal {
                divide.before = top;
            }
        }
        // The lines that stand come first, so that they are found first where two meet.
        divides.extend(column.divides);
        Laid { places, divides }
    }

    /// The place of each one in sight as if none filled the window: left, top, width and height in whole pixels.
    /// Together they cover the window.
    #[must_use]
    pub fn places(&self, layout: &Layout) -> Vec<(Number, [f32; 4])> {
        self.laid(layout).places
    }

    /// The place of each one that is drawn: of all in sight, or of the one that fills the window.
    #[must_use]
    pub fn drawn(&self, layout: &Layout) -> Vec<(Number, [f32; 4])> {
        if self.filled {
            let [width, height] = layout.window;
            vec![(self.selected, [0.0, 0.0, width, height])]
        } else {
            self.places(layout)
        }
    }

    /// The lines between the places; none where one fills the window.
    #[must_use]
    pub fn lines(&self, layout: &Layout) -> Vec<Divide> {
        if self.filled {
            return Vec::new();
        }
        self.laid(layout).divides
    }

    /// What comes on a side of one, across from this place in it. At the border of the window that may be a side of the
    /// terminal whose splits are all virtual.
    #[must_use]
    pub fn next(
        &self,
        number: Number,
        side: Side,
        [x, y]: [f32; 2],
        layout: &Layout,
    ) -> Option<Next> {
        let places = self.places(layout);
        let (_, [left, top, wide, high]) = places.iter().find(|(one, _)| *one == number)?;
        let x = x.clamp(*left, left + (wide - 1.0).max(0.0));
        let y = y.clamp(*top, top + (high - 1.0).max(0.0));
        let beyond = match side {
            Side::Left => [left - 1.0, y],
            Side::Right => [left + wide, y],
            Side::Up => [x, top - 1.0],
            Side::Down => [x, top + high],
        };
        let mut all = places.iter();
        if let Some((next, _)) = all.find(|(_, place)| holds(*place, beyond)) {
            return Some(Next::One(*next));
        }
        let flank = self.flank(side);
        let is_hidden = flank.seen.is_empty() && !flank.virtuals.is_empty();
        is_hidden.then_some(Next::Virtual(side))
    }

    /// What lies at a place of the window, in pixels; none where one fills it. The lines lie over the places.
    #[must_use]
    pub fn at(&self, at: [f32; 2], layout: &Layout) -> Option<Lies> {
        if self.filled {
            return None;
        }
        let Laid { places, divides } = self.laid(layout);
        if let Some(near) = divides.iter().find(|one| layout.is_near(one, at)) {
            return Some(Lies::Line(near.line));
        }
        let mut all = places.into_iter();
        all.find(|(_, place)| holds(*place, at))
            .map(|(number, _)| Lies::Split(number))
    }

    /// Pulls a line to a place, in pixels from the left or from the top of the window. What stands on both sides of it
    /// keeps at least the width and the height that `least` says for each one, and the others all of theirs.
    pub fn pull(
        &mut self,
        line: Line,
        to: f32,
        layout: &Layout,
        least: &impl Fn(Number) -> [f32; 2],
    ) {
        let lines = self.lines(layout);
        let Some(of) = lines.iter().find(|one| one.line == line).map(|one| one.of) else {
            return;
        };
        let [start, long] = layout.along(of, line.run);
        let parts = self.lined_up(line.run);
        let Some([first, second]) = parts.get(line.place..line.place + 2) else {
            return;
        };
        let before: f32 = parts.iter().take(line.place).map(|part| part.share).sum();
        let [low, after] =
            [first, second].map(|one| self.needs(one.number, line.run, least) / long);
        let both = first.share + second.share;
        let most = both - after;
        if most < low {
            return;
        }
        let share = ((to - start) / long - before).clamp(low, most);
        let mut shares = self.shares(line.run).into_iter().skip(line.place);
        if let (Some(first), Some(second)) = (shares.next(), shares.next()) {
            (*first, *second) = (share, both - share);
        }
    }

    /// How long one is at least along a run, in pixels. Across, the terminal needs what the widest of its column does.
    fn needs(&self, number: Number, run: Run, least: &impl Fn(Number) -> [f32; 2]) -> f32 {
        match run {
            Run::Across if number == self.terminal => {
                let column = self.lined_up(Run::Down);
                let wide = column.iter().map(|part| least(part.number)[0]);
                wide.fold(0.0, f32::max)
            }
            Run::Across => least(number)[0],
            Run::Down => least(number)[1],
        }
    }
}

/// Shares a place out among some that stand in a row or in a column, in whole pixels and without a gap between them.
fn spread(parts: &[Part], run: Run, place: [f32; 4], layout: &Layout) -> Laid {
    let [left, top, wide, high] = place;
    let [start, long] = layout.along(place, run);
    let (mut from, end) = match run {
        Run::Across => (left, left + wide),
        Run::Down => (top, top + high),
    };
    let mut along = 0.0;
    let mut laid = Laid {
        places: Vec::with_capacity(parts.len()),
        divides: Vec::with_capacity(parts.len()),
    };
    for (index, part) in parts.iter().enumerate() {
        along += part.share;
        let is_last = index + 1 == parts.len();
        // In a window that is lower than its strip nothing lies below its end.
        let to = if is_last {
            end
        } else {
            (start + (along * long).round()).min(end)
        };
        let own = match run {
            Run::Across => [from, top, to - from, high],
            Run::Down => [left, from, wide, to - from],
        };
        laid.places.push((part.number, own));
        if !is_last {
            laid.divides.push(Divide {
                line: Line { place: index, run },
                at: to,
                of: place,
                before: part.number,
            });
        }
        from = to;
    }
    laid
}

#[cfg(test)]
mod tests {
    use super::*;
    use Side::{Down, Left, Right, Up};

    const ROW: Run = Run::Across;
    const COLUMN: Run = Run::Down;

    fn layout(width: f32, height: f32, edge: f32) -> Layout {
        Layout {
            window: [width, height],
            scale: 1.0,
            edge,
        }
    }

    /// The strip has 28 of the 528 points of the height.
    fn usual() -> Layout {
        layout(800.0, 528.0, 0.0)
    }

    /// Terminal 1 with splits on these sides: the first one is 2, the next one 3.
    fn made(sides: &[Side]) -> Parts {
        let mut parts = Parts::new(1);
        for (number, side) in (2..).zip(sides) {
            parts.put(*side, number);
        }
        parts
    }

    /// 2 and 3 on the left, 4 above, 5 and 6 below, and 7 on the right.
    fn around() -> Parts {
        made(&[Left, Left, Up, Down, Down, Right])
    }

    fn wide(parts: &Parts, layout: &Layout) -> Vec<f32> {
        let places = parts.places(layout).into_iter();
        places.map(|(_, [_, _, wide, _])| wide).collect()
    }

    fn high(parts: &Parts, layout: &Layout) -> Vec<f32> {
        let places = parts.places(layout).into_iter();
        places.map(|(_, [_, _, _, high])| high).collect()
    }

    /// The places cover the window: none reaches out, no two overlap, and nothing is left.
    fn assert_whole(parts: &Parts, layout: &Layout) {
        let places = parts.places(layout);
        let [width, height] = layout.window;
        let mut covered = 0.0;
        for (index, (_, [left, top, wide, high])) in places.iter().enumerate() {
            assert!(*left >= 0.0 && *top >= 0.0 && *wide > 0.0 && *high > 0.0);
            assert!(left + wide <= width && top + high <= height, "{places:?}");
            covered += wide * high;
            for (_, [x, y, w, h]) in &places[index + 1..] {
                let apart =
                    left + wide <= *x || x + w <= *left || top + high <= *y || y + h <= *top;
                assert!(apart, "{places:?}");
            }
        }
        assert_eq!(covered, width * height, "{places:?}");
    }

    #[test]
    fn a_split_stands_on_its_side_and_shares_the_room_with_the_terminal() {
        let halves = [[0.0, 0.0, 400.0, 528.0], [400.0, 0.0, 400.0, 528.0]];
        let layers = [[0.0, 0.0, 800.0, 278.0], [0.0, 278.0, 800.0, 250.0]];
        for (side, row, wanted) in [
            (Left, [2, 1], halves),
            (Right, [1, 2], halves),
            (Up, [2, 1], layers),
            (Down, [1, 2], layers),
        ] {
            let parts = made(&[side]);
            assert_eq!(parts.in_sight(), row, "{side:?}");
            let places = parts.places(&usual()).into_iter();
            let places: Vec<_> = places.map(|(_, place)| place).collect();
            assert_eq!(places, wanted, "{side:?}");
            assert_eq!(parts.selected(), 2);
        }
        let alone = Parts::new(1);
        assert!(!alone.split() && !alone.has_splits());
        assert_eq!(alone.places(&usual()), [(1, [0.0, 0.0, 800.0, 528.0])]);
        assert!(alone.lines(&usual()).is_empty());
    }

    #[test]
    fn each_new_split_stands_furthest_out_on_its_side() {
        let layout = layout(1_000.0, 528.0, 0.0);
        let parts = around();
        // Left and right they are as high as the window, above and below as wide as the terminal.
        assert_eq!(
            parts.places(&layout),
            [
                (3, [0.0, 0.0, 250.0, 528.0]),
                (2, [250.0, 0.0, 250.0, 528.0]),
                (4, [500.0, 0.0, 250.0, 153.0]),
                (1, [500.0, 153.0, 250.0, 125.0]),
                (5, [500.0, 278.0, 250.0, 125.0]),
                (6, [500.0, 403.0, 250.0, 125.0]),
                (7, [750.0, 0.0, 250.0, 528.0]),
            ]
        );
        assert_eq!(parts.numbers(), [1, 2, 3, 4, 5, 6, 7]);
        let outer = Side::ALL.map(|side| parts.outermost(side));
        assert_eq!(outer, [Some(3), Some(7), Some(4), Some(6)]);
    }

    #[test]
    fn the_places_cover_every_window_and_have_a_line_less_than_there_are_places() {
        for parts in [
            around(),
            made(&[Down, Down, Down, Up, Up, Left]),
            made(&[Right, Left, Right, Left, Right, Up]),
        ] {
            for window in [[824.0, 520.0], [1_001.0, 777.0], [5_120.0, 2_880.0]] {
                for edge in [0.0, 16.0] {
                    let layout = layout(window[0], window[1], edge);
                    assert_whole(&parts, &layout);
                    assert_eq!(parts.lines(&layout).len(), 6);
                    let widths = wide(&made(&[Right, Left, Right]), &layout);
                    let most = widths.iter().copied().fold(0.0, f32::max);
                    let least = widths.iter().copied().fold(window[0], f32::min);
                    assert!(most - least <= 1.0, "{widths:?}");
                }
            }
        }
    }

    #[test]
    fn a_virtual_split_takes_no_room_and_comes_back_furthest_out() {
        let mut parts = made(&[Left, Left, Down]);
        parts.select(2);
        parts.hide(2);
        assert_eq!(parts.in_sight(), [3, 1, 4]);
        assert_eq!(parts.selected(), 1, "the terminal is selected");
        assert!(parts.holds(2) && !parts.shows(2));
        assert_eq!(parts.virtuals(Left), [2]);
        assert_eq!(parts.side_of(2), Some(Left));
        assert_eq!(parts.splits(), [(3, Left), (2, Left), (4, Down)]);
        assert_whole(&parts, &usual());
        parts.hide(3);
        parts.hide(4);
        assert!(!parts.split() && parts.has_splits());
        assert_eq!(parts.places(&usual()), [(1, [0.0, 0.0, 800.0, 528.0])]);
        parts.bring(3);
        parts.bring(2);
        assert_eq!(parts.in_sight(), [2, 3, 1]);
        assert_eq!(parts.selected(), 2);
        assert_eq!(wide(&parts, &layout(900.0, 528.0, 0.0)), [300.0; 3]);
        let before = parts.clone();
        parts.bring(3);
        parts.hide(1);
        parts.hide(9);
        assert_eq!(parts, before, "in sight, the terminal itself, and none");
    }

    #[test]
    fn two_that_change_places_move_nothing_else() {
        let mut parts = made(&[Left, Left, Left]);
        parts.hide(4);
        parts.pull(line(1, ROW), 400.0, &usual(), &|_| [0.0, 0.0]);
        let before = parts.places(&usual());
        parts.change(2, 4);
        assert_eq!(parts.in_sight(), [3, 4, 1]);
        assert_eq!((parts.virtuals(Left), parts.selected()), (&[2][..], 4));
        let places = |all: Vec<(Number, [f32; 4])>| -> Vec<[f32; 4]> {
            all.into_iter().map(|(_, place)| place).collect()
        };
        assert_eq!(places(parts.places(&usual())), places(before));
        // One that fills the window gives that to the one that comes for it.
        parts.filled = true;
        parts.change(4, 2);
        assert_eq!(parts.drawn(&usual()), [(2, [0.0, 0.0, 800.0, 528.0])]);
        let before = parts.clone();
        parts.change(2, 9);
        parts.change(1, 4);
        assert_eq!(parts, before, "no such one, and the terminal itself");
    }

    #[test]
    fn one_that_goes_leaves_its_room_to_the_others_and_no_virtual_one_comes() {
        let layout = layout(1_000.0, 528.0, 0.0);
        let mut parts = made(&[Right, Right, Right, Right]);
        parts.pull(line(0, ROW), 300.0, &layout, &|_| [0.0, 0.0]);
        assert_eq!(wide(&parts, &layout), [300.0, 100.0, 200.0, 200.0, 200.0]);
        parts.remove(3);
        // 300, 100, 200 and 200 of 800.
        assert_eq!(wide(&parts, &layout), [375.0, 125.0, 250.0, 250.0]);
        parts.hide(4);
        parts.remove(2);
        parts.remove(5);
        assert!(!parts.split());
        assert_eq!(parts.virtuals(Right), [4]);
        parts.remove(4);
        assert!(!parts.has_splits());
        parts.remove(1);
        assert_eq!(parts.numbers(), [1], "the terminal stays");
    }

    fn line(place: usize, run: Run) -> Line {
        Line { place, run }
    }

    #[test]
    fn a_pulled_line_moves_the_two_beside_it_and_stops_at_their_least() {
        let layout = layout(1_000.0, 528.0, 0.0);
        let least = |number| [if number == 3 { 100.0 } else { 50.0 }, 60.0];
        let mut parts = made(&[Right, Right, Right, Right]);
        for (to, wanted) in [
            (450.0, [200.0, 250.0, 150.0, 200.0, 200.0]),
            (0.0, [200.0, 50.0, 350.0, 200.0, 200.0]),
            (1_000.0, [200.0, 300.0, 100.0, 200.0, 200.0]),
        ] {
            parts.pull(line(1, ROW), to, &layout, &least);
            assert_eq!(wide(&parts, &layout), wanted, "{to}");
        }
        let before = parts.clone();
        parts.pull(line(1, ROW), 300.0, &layout, &|_| [300.0, 0.0]);
        parts.pull(line(4, ROW), 300.0, &layout, &|_| [0.0, 0.0]);
        parts.pull(line(0, COLUMN), 300.0, &layout, &|_| [0.0, 0.0]);
        assert_eq!(parts, before, "no room to move, and no such line");
    }

    #[test]
    fn beside_the_column_of_the_terminal_a_line_stops_at_the_widest_in_it() {
        let layout = usual();
        // 3 left, 2 above, 1, and 4 below; 2 needs more than the terminal.
        let mut parts = made(&[Up, Left, Down]);
        let least = |number| [if number == 2 { 300.0 } else { 100.0 }, 60.0];
        parts.pull(line(0, ROW), 800.0, &layout, &least);
        assert_eq!(wide(&parts, &layout), [500.0, 300.0, 300.0, 300.0]);
        // Of the 500 points below the strip each has 60 at least, and the upper one has the strip on top of them.
        parts.pull(line(0, COLUMN), 0.0, &layout, &least);
        parts.pull(line(1, COLUMN), 900.0, &layout, &least);
        assert_eq!(high(&parts, &layout), [528.0, 88.0, 380.0, 60.0]);
    }

    #[test]
    fn a_place_is_on_a_line_or_in_a_split_and_in_neither_where_one_fills_the_window() {
        let layout = usual();
        // 2 left of 1, and 3 below that.
        let mut parts = made(&[Left, Down]);
        let at = |parts: &Parts, x, y| parts.at([x, y], &layout);
        assert_eq!(at(&parts, 100.0, 400.0), Some(Lies::Split(2)));
        assert_eq!(at(&parts, 600.0, 100.0), Some(Lies::Split(1)));
        assert_eq!(at(&parts, 600.0, 400.0), Some(Lies::Split(3)));
        let stands = Some(Lies::Line(line(0, ROW)));
        let lies = Some(Lies::Line(line(0, COLUMN)));
        assert_eq!(at(&parts, 400.0, 500.0), stands);
        assert_eq!(at(&parts, 600.0, 278.0), lies);
        assert_eq!(at(&parts, 402.0, 278.0), stands, "where two meet");
        assert_eq!(at(&parts, 200.0, 278.0), Some(Lies::Split(2)), "it ends");
        assert_eq!(at(&parts, 800.0, 100.0), None, "right of the window");
        parts.filled = true;
        assert_eq!(at(&parts, 600.0, 278.0), None);
        assert!(parts.lines(&layout).is_empty());
        parts.select(1);
        assert!(!parts.filled, "another one is selected");
    }

    #[test]
    fn a_line_has_the_colour_of_the_first_one_before_it() {
        let parts = made(&[Up, Left, Right]);
        let lines = parts.lines(&usual());
        let lines: Vec<_> = lines.iter().map(|one| (one.line, one.before)).collect();
        // 3 is left; then comes the column with 2 above 1; then 4.
        let wanted = [(line(0, ROW), 3), (line(1, ROW), 2), (line(0, COLUMN), 2)];
        assert_eq!(lines, wanted);
    }

    #[test]
    fn what_comes_next_lies_across_and_ends_at_the_border() {
        let layout = usual();
        let parts = around();
        let next = |parts: &Parts, number, side, at| parts.next(number, side, at, &layout);
        let one = |number| Some(Next::One(number));
        // The columns are 200 wide: 3, 2, then 4 over 1 over 5 over 6, then 7.
        assert_eq!(next(&parts, 1, Left, [500.0, 200.0]), one(2));
        assert_eq!(next(&parts, 2, Left, [300.0, 200.0]), one(3));
        assert_eq!(next(&parts, 3, Left, [100.0, 200.0]), None);
        assert_eq!(next(&parts, 1, Up, [500.0, 200.0]), one(4));
        assert_eq!(next(&parts, 1, Down, [500.0, 200.0]), one(5));
        assert_eq!(next(&parts, 5, Down, [500.0, 300.0]), one(6));
        assert_eq!(next(&parts, 6, Down, [500.0, 500.0]), None);
        for (y, wanted) in [(100.0, 4), (200.0, 1), (300.0, 5), (500.0, 6)] {
            assert_eq!(next(&parts, 7, Left, [700.0, y]), one(wanted), "{y}");
            assert_eq!(next(&parts, 2, Right, [300.0, y]), one(wanted), "{y}");
        }
        assert_eq!(next(&parts, 2, Up, [300.0, 100.0]), None);
        assert_eq!(next(&parts, 9, Left, [0.0, 0.0]), None);
        // While 1 fills the window its cursor may be further down than its place goes.
        assert_eq!(next(&parts, 1, Right, [500.0, 520.0]), one(7));
    }

    #[test]
    fn a_side_whose_splits_are_all_virtual_comes_next_as_that() {
        let layout = usual();
        let mut parts = made(&[Left, Left, Up]);
        let next = |parts: &Parts, side| parts.next(1, side, [700.0, 400.0], &layout);
        parts.hide(3);
        assert_eq!(next(&parts, Left), Some(Next::One(2)));
        parts.hide(2);
        assert_eq!(next(&parts, Left), Some(Next::Virtual(Left)));
        assert_eq!(next(&parts, Right), None, "there is none");
        assert_eq!(next(&parts, Up), Some(Next::One(4)));
    }
}
