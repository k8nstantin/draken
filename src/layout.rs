//! Where everything is in the window, in pixels, and what is under the mouse.

use crate::bar::Bar;
use crate::cells::Grid;
use crate::cluster::{At, Cluster, Toward};
use crate::curve::seen_at;
use crate::grab::{End, Near, Pull, edge_at};
use crate::outside::Spot;
use crate::units::{floor, measure};

/// The height of the strip at the top in points: window buttons, title and small monsters.
const STRIP: f32 = 28.0; // constant: the height of a Mac title bar
/// The room left and right of the letters and below them, in points. constant: the look of the window.
const ROOM: f32 = 12.0;
/// The most of the shorter side of a window that its edge takes. constant: a small window keeps room for text.
const EDGE_SHARE: f32 = 0.125;

/// The width of the bar of a terminal that is scrolled back, in points. constant: thin enough to disturb nobody.
const BAR: f32 = 3.0;
/// Its least height in points. constant: easy to hit, however much is held.
const BAR_LEAST: f32 = 28.0;

/// The measures of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    /// Its size in pixels.
    pub window: [f32; 2],
    /// How many pixels a point has.
    pub scale: f32,
    /// How wide the edge is that takes the window, in pixels; 0 is none.
    pub edge: f32,
}

/// The room of one terminal, at its place in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// Left, top, width and height in pixels, without the edge that lies around it.
    pub place: [f32; 4],
    /// Where its cells are.
    pub grid: Grid,
    /// How many columns fit, at least 2.
    pub columns: usize,
    /// How many rows fit, at least 1.
    pub rows: usize,
}

/// Where a cluster stands on the screen, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stand {
    /// The left top of the place of the root, without the edge. It may lie beyond the window.
    pub root: [f32; 2],
    /// The window: left, top, width and height.
    pub window: [f32; 4],
}

/// The screen a cluster stands on, and how large its places are, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// The part of the screen that windows may take: left, top, width and height.
    pub screen: [f32; 4],
    /// The width and the height of every place.
    pub place: [f32; 2],
    /// How wide the edge around the places is.
    pub edge: f32,
}

/// One direction of a stand: across or down.
struct Along {
    /// Where the screen begins, and how long it is.
    screen: [f32; 2],
    place: f32,
    edge: f32,
    /// The first place, the last one and the selected one, counted from the root.
    first: f32,
    last: f32,
    selected: f32,
}

impl Along {
    /// Where the root goes, where the window begins and how long it is, when the root stands there now.
    fn stand(&self, root: f32) -> [f32; 3] {
        let [from, long] = self.screen;
        let whole = (self.last - self.first + 1.0) * self.place + 2.0 * self.edge;
        // The least and the most the root may have, so that these places and their edge lie on the screen.
        let least = |first: f32| from + self.edge - first * self.place;
        let most = |last: f32| from + long - self.edge - (last + 1.0) * self.place;
        if whole <= long {
            let root = root.min(most(self.last)).max(least(self.first));
            return [root, root + self.first * self.place - self.edge, whole];
        }
        // More than the screen holds: it is full from end to end, and the selected one is wholly in view.
        let full = root.min(least(self.first)).max(most(self.last));
        let seen = full.min(most(self.selected)).max(least(self.selected));
        [seen, from, long]
    }
}

impl Ground {
    /// Where the window of a cluster goes, whose root stands there now. What is there moves only when the screen has no
    /// room for it, and then as little as is needed.
    #[must_use]
    pub fn stand(&self, cluster: &Cluster, root: [f32; 2]) -> Stand {
        let (reach, selected) = (cluster.reach(), cluster.selected_at());
        let [left, top, width, height] = self.screen;
        let across = Along {
            screen: [left, width],
            place: self.place[0],
            edge: self.edge,
            first: places(reach.first.across),
            last: places(reach.last.across),
            selected: places(selected.across),
        };
        let down = Along {
            screen: [top, height],
            place: self.place[1],
            edge: self.edge,
            first: places(reach.first.down),
            last: places(reach.last.down),
            selected: places(selected.down),
        };
        let ([x, left, wide], [y, top, high]) = (across.stand(root[0]), down.stand(root[1]));
        Stand {
            root: [x, y],
            window: [left, top, wide, high],
        }
    }

    /// Where a place lies in the window: left, top, width and height without the edge.
    #[must_use]
    pub fn place_in(&self, stand: &Stand, at: At) -> [f32; 4] {
        let [wide, high] = self.place;
        [
            stand.root[0] - stand.window[0] + places(at.across) * wide,
            stand.root[1] - stand.window[1] + places(at.down) * high,
            wide,
            high,
        ]
    }

    /// Whether a place lies wholly in the window.
    #[must_use]
    pub fn is_in_view(&self, stand: &Stand, at: At) -> bool {
        let [left, top, wide, high] = self.place_in(stand, at);
        let [_, _, width, height] = stand.window;
        left >= 0.0 && top >= 0.0 && left + wide <= width && top + high <= height
    }
}

/// So many places as a number to measure with. A window holds at most 255 terminals, so none is lost.
#[must_use]
pub fn places(count: i32) -> f32 {
    f32::from(i16::try_from(count).unwrap_or(i16::MAX))
}

impl Room {
    /// The cell at a place in pixels, or the nearest one when it is beside them.
    #[must_use]
    pub fn spot(&self, [x, y]: [f32; 2]) -> Spot {
        let Grid { origin, cell } = self.grid;
        let across = ((x - origin[0]) / cell[0]).clamp(0.0, measure(self.columns) - 0.01);
        let down = ((y - origin[1]) / cell[1]).clamp(0.0, measure(self.rows) - 0.01);
        Spot {
            column: floor(across),
            row: floor(down),
            right_half: across.fract() >= 0.5,
        }
    }

    /// Whether a place in pixels is on one of its cells.
    #[must_use]
    pub fn holds(&self, [x, y]: [f32; 2]) -> bool {
        let [left, top] = self.grid.origin;
        let [right, end] = self.grid.at(self.columns, self.rows);
        (left..right).contains(&x) && (top..end).contains(&y)
    }

    /// Where its last row ends, in pixels from the top.
    #[must_use]
    pub fn end(&self) -> f32 {
        self.grid.at(0, self.rows)[1]
    }
}

impl Layout {
    /// The size in points a window needs for so many columns and rows and an edge of so many points.
    #[must_use]
    pub fn window_for(
        columns: usize,
        rows: usize,
        cell_in_points: [f32; 2],
        edge_points: f32,
    ) -> [f32; 2] {
        [
            measure(columns) * cell_in_points[0] + 2.0 * (ROOM + edge_points),
            measure(rows) * cell_in_points[1] + STRIP + 2.0 * (ROOM + edge_points),
        ]
    }

    /// How wide an edge of so many points is around a place of this size in pixels, in whole pixels.
    #[must_use]
    pub fn edge_of(&self, points: f32, [width, height]: [f32; 2]) -> f32 {
        (points * self.scale)
            .min(width.min(height) * EDGE_SHARE)
            .round()
    }

    /// The window without its edge: left, top, width and height in pixels.
    #[must_use]
    pub fn inside(&self) -> [f32; 4] {
        let [width, height] = self.window;
        let both = 2.0 * self.edge;
        [self.edge, self.edge, width - both, height - both]
    }

    /// The room of a terminal at a place, for cells of this size in pixels. It is the same at every place, with and
    /// without neighbours, so that a new one takes no column and no row.
    #[must_use]
    pub fn room(&self, place: [f32; 4], cell: [f32; 2]) -> Room {
        let [left, top, width, height] = place;
        let room = self.margin();
        let above = self.strip() + room;
        Room {
            place,
            grid: Grid {
                origin: [left + room, top + above],
                cell,
            },
            columns: floor((width - 2.0 * room) / cell[0]).max(2),
            rows: floor((height - above - room) / cell[1]).max(1),
        }
    }

    /// The least size of a place for so many columns and rows of these cells, in pixels.
    #[must_use]
    pub fn least(&self, columns: usize, rows: usize, cell: [f32; 2]) -> [f32; 2] {
        let room = 2.0 * self.margin();
        [
            measure(columns) * cell[0] + room,
            measure(rows) * cell[1] + self.strip() + room,
        ]
    }

    /// Where a terminal is drawn that is so far behind the front, in terminals: its left top, and how large it is.
    #[must_use]
    pub fn behind(&self, depth: f32) -> ([f32; 2], f32) {
        let [width, height] = self.window;
        let scale = 1.0 - 0.043 * depth;
        let at = [width * (1.0 - scale) / 2.0, height * (1.0 - scale) * 0.19];
        (at, scale)
    }

    /// The part of a place that the fire encloses: all of it but its bar at the top.
    #[must_use]
    pub fn hearth(&self, room: &Room) -> [f32; 4] {
        let [left, top, width, height] = room.place;
        let strip = self.strip();
        [left, top + strip, width, (height - strip).max(0.0)]
    }

    /// How high the bar at the top of a place is, in pixels.
    #[must_use]
    pub fn strip(&self) -> f32 {
        (STRIP * self.scale).round()
    }

    /// The room between the border of a place and its letters, in pixels.
    #[must_use]
    pub fn margin(&self) -> f32 {
        (ROOM * self.scale).round()
    }

    /// The bar at the right of a terminal that shows so many rows and holds so many more. It stands between the
    /// letters and the fire.
    #[must_use]
    pub fn bar(&self, room: &Room, held: usize) -> Bar {
        let [left, top, width, height] = self.hearth(room);
        let from = room.grid.origin[1];
        let track = [
            left + width - self.margin() + self.scale,
            from,
            BAR * self.scale,
            (top + height - self.margin() - from).max(self.scale),
        ];
        Bar::new(track, room.rows, held, BAR_LEAST * self.scale)
    }

    /// Whether a place is beside the letters of a terminal, where its bar moves.
    #[must_use]
    pub fn on_bar(&self, room: &Room, x: f32) -> bool {
        let [left, _, width, _] = self.hearth(room);
        (left + width - self.margin()..left + width).contains(&x)
    }

    /// What the edge around a place takes there, when a point lies on it. A side where another place stands is no edge.
    #[must_use]
    pub fn near(
        &self,
        place: [f32; 4],
        [x, y]: [f32; 2],
        stands: impl Fn(At) -> bool,
    ) -> Option<Near> {
        let [left, top, width, height] = grown(place, self.edge);
        let at = [x - left, y - top];
        let is_on = holds([0.0, 0.0, width, height], at);
        let Pull { across, down } = edge_at([width, height], self.edge, at).filter(|_| is_on)?;
        let free = |end: End, side: [bool; 2]| match end {
            End::First if side[0] => End::Neither,
            End::Last if side[1] => End::Neither,
            End::First | End::Neither | End::Last => end,
        };
        let is_beside = |toward| stands(At::ROOT.next(toward));
        let pull = Pull {
            across: free(across, [Toward::Left, Toward::Right].map(is_beside)),
            down: free(down, [Toward::Up, Toward::Down].map(is_beside)),
        };
        (pull != Pull::WHOLE).then_some(Near { pull, of: place })
    }

    /// The bar at the top of a place: left, top, width and height in pixels.
    #[must_use]
    pub fn head(&self, [left, top, width, _]: [f32; 4]) -> [f32; 4] {
        [left, top, width, self.strip()]
    }

    /// Where so many letters with this cell stand at the right end of a bar, with half a letter on each side.
    #[must_use]
    pub fn at_end(&self, [left, top, wide, high]: [f32; 4], letters: usize, cell: f32) -> [f32; 4] {
        let long = (measure(letters) + 1.0) * cell;
        [left + (wide - long).max(0.0), top, long.min(wide), high]
    }

    /// The part of the edge that a side takes, or the two of a corner.
    #[must_use]
    pub fn sides(&self, Near { pull, of }: Near) -> [Option<[f32; 4]>; 2] {
        let [left, top, width, height] = grown(of, self.edge);
        let start = |end: End, from: f32, long: f32| match end {
            End::First => Some(from),
            End::Neither => None,
            End::Last => Some(from + long - self.edge),
        };
        [
            start(pull.across, left, width).map(|left| [left, top, self.edge, height]),
            start(pull.down, top, height).map(|top| [left, top, width, self.edge]),
        ]
    }

    /// What a terminal at a place has as its ground: the place, and the edge on each side where no other one stands.
    /// Nothing of it lies on the ground of another one, as a clear ground would be darker there. `stands` answers
    /// whether one stands as far from it as a place is from the root.
    #[must_use]
    pub fn grounds(&self, place: [f32; 4], stands: impl Fn(At) -> bool) -> Vec<[f32; 4]> {
        let ([left, top, width, height], edge) = (place, self.edge);
        let around = [-1, 0, 1].map(|across| [-1, 0, 1].map(|down| At { across, down }));
        let mut around = around.into_iter().flatten().filter(|by| *by != At::ROOT);
        if !around.any(&stands) {
            return vec![grown(place, edge)];
        }
        let mut all = vec![place];
        if edge <= 0.0 {
            return all;
        }
        let (right, bottom) = (left + width, top + height);
        for (side, from) in [(Toward::Left, left - edge), (Toward::Right, right)] {
            if !stands(At::ROOT.next(side)) {
                all.push([from, top, edge, height]);
            }
        }
        for (side, from) in [(Toward::Up, top - edge), (Toward::Down, bottom)] {
            if stands(At::ROOT.next(side)) {
                continue;
            }
            // Where one stands across the corner its own side lies there; where none does the corner belongs to this one.
            let end = |aside: Toward| match (
                stands(At::ROOT.next(aside).next(side)),
                stands(At::ROOT.next(aside)),
            ) {
                (true, _) => -edge,
                (false, true) => 0.0,
                (false, false) => edge,
            };
            let (first, last) = (end(Toward::Left), end(Toward::Right));
            all.push([left - first, from, width + first + last, edge]);
        }
        all
    }

    /// The thin lines between a place and the next one on its right and below, where one stands.
    #[must_use]
    pub fn lines(&self, place: [f32; 4], stands: impl Fn(At) -> bool) -> Vec<[f32; 4]> {
        let ([left, top, width, height], thin) = (place, self.scale);
        let on_right = [left + width - thin / 2.0, top, thin, height];
        let below = [left, top + height - thin / 2.0, width, thin];
        let mut all = Vec::with_capacity(2);
        all.extend(stands(At::ROOT.next(Toward::Right)).then_some(on_right));
        all.extend(stands(At::ROOT.next(Toward::Down)).then_some(below));
        all
    }

    /// The place in the flat picture that is seen under the mouse, through glass that bulges.
    #[must_use]
    pub fn seen(&self, mouse: [f32; 2], bulge: f32) -> [f32; 2] {
        let [width, height] = self.window;
        let part = [mouse[0] / width.max(1.0), mouse[1] / height.max(1.0)];
        let [x, y] = seen_at(part, bulge);
        [x * width, y * height]
    }
}

/// Whether a place, which has a left, a top, a width and a height, holds a point.
#[must_use]
pub fn holds([left, top, wide, high]: [f32; 4], [x, y]: [f32; 2]) -> bool {
    (left..left + wide).contains(&x) && (top..top + high).contains(&y)
}

/// A place grown on all sides.
#[must_use]
pub fn grown([left, top, wide, high]: [f32; 4], by: f32) -> [f32; 4] {
    [left - by, top - by, wide + 2.0 * by, high + 2.0 * by]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cluster::Toward::{self, Down, Left, Right, Up};

    const LAYOUT: Layout = Layout {
        window: [1_000.0, 600.0],
        scale: 2.0,
        edge: 0.0,
    };
    /// The same with an edge of 16 points.
    const EDGED: Layout = Layout {
        edge: 32.0,
        ..LAYOUT
    };
    const CELL: [f32; 2] = [18.0, 36.0];

    /// The room of a terminal that has all of a window.
    fn whole(layout: Layout) -> Room {
        layout.room(layout.inside(), CELL)
    }

    /// No other one stands beside it.
    const ALONE: fn(At) -> bool = |_| false;

    #[test]
    fn a_window_made_for_so_many_letters_holds_them() {
        let [width, height] = Layout::window_for(110, 32, [9.0, 18.0], 0.0);
        let layout = Layout {
            window: [width * 2.0, height * 2.0],
            ..LAYOUT
        };
        let room = whole(layout);
        assert_eq!((room.columns, room.rows), (110, 32));
        let [wider, higher] = Layout::window_for(110, 32, [9.0, 18.0], 16.0);
        assert_eq!([wider - width, higher - height], [32.0, 32.0]);
        let layout = Layout {
            window: [wider * 2.0, higher * 2.0],
            ..EDGED
        };
        let room = whole(layout);
        assert_eq!((room.columns, room.rows), (110, 32), "with an edge");
    }

    #[test]
    fn everything_of_a_terminal_lies_in_its_place() {
        assert_eq!(EDGED.inside(), [32.0, 32.0, 936.0, 536.0]);
        for place in [EDGED.inside(), [200.0, -100.0, 400.0, 300.0]] {
            let room = EDGED.room(place, CELL);
            let [x, y, width, height] = EDGED.hearth(&room);
            assert_eq!([x, y], [place[0], place[1] + 56.0]);
            assert_eq!([width, height], [place[2], place[3] - 56.0]);
            let bar = EDGED.bar(&room, 1_000).place(0);
            let end = room.grid.at(room.columns, room.rows);
            assert_eq!(room.grid.origin, [x + 24.0, y + 24.0]);
            assert!(end[0] <= x + width && end[1] <= y + height, "{room:?}");
            assert!(bar[0] >= end[0] && bar[0] + bar[2] <= x + width, "{bar:?}");
            assert!(bar[1] + bar[3] <= y + height, "{bar:?}");
        }
    }

    #[test]
    fn every_place_has_the_same_columns_and_rows_wherever_it_lies() {
        let room = |left, top| EDGED.room([left, top, 500.0, 300.0], CELL);
        // 500 without twice 24 is 452, and 25 letters are 450; 300 without 56 and twice 24 is 196, and 5 rows are 180.
        for (left, top) in [(32.0, 32.0), (532.0, 32.0), (-468.0, 332.0)] {
            let room = room(left, top);
            assert_eq!((room.columns, room.rows), (25, 5));
            assert_eq!(room.grid.origin, [left + 24.0, top + 80.0]);
        }
        assert_eq!(EDGED.least(25, 5, CELL), [498.0, 284.0]);
    }

    #[test]
    fn a_side_lights_its_own_part_of_the_edge_and_a_corner_both() {
        use End::{First, Last, Neither};
        let of = EDGED.inside();
        let lit = |across, down| {
            let pull = Pull { across, down };
            EDGED.sides(Near { pull, of })
        };
        let (left, right) = ([0.0, 0.0, 32.0, 600.0], [968.0, 0.0, 32.0, 600.0]);
        let (top, bottom) = ([0.0, 0.0, 1_000.0, 32.0], [0.0, 568.0, 1_000.0, 32.0]);
        assert_eq!(lit(First, Neither), [Some(left), None]);
        assert_eq!(lit(Neither, Last), [None, Some(bottom)]);
        assert_eq!(lit(Last, First), [Some(right), Some(top)]);
        assert_eq!(lit(Neither, Neither), [None, None]);
    }

    #[test]
    fn only_an_outer_side_is_an_edge() {
        use End::{First, Last, Neither};
        let of = [200.0, 100.0, 400.0, 300.0];
        let near = |at, stands: fn(At) -> bool| EDGED.near(of, at, stands).map(|one| one.pull);
        let pull = |across, down| Some(Pull { across, down });
        // Just beside it on the left, below it, and at the corner on the right at the bottom.
        let (left, below, corner) = ([170.0, 250.0], [400.0, 420.0], [610.0, 410.0]);
        assert_eq!(near(left, ALONE), pull(First, Neither));
        assert_eq!(near(below, ALONE), pull(Neither, Last));
        assert_eq!(near(corner, ALONE), pull(Last, Last));
        assert_eq!(near([300.0, 200.0], ALONE), None, "in the place");
        assert_eq!(near([100.0, 200.0], ALONE), None, "far from it");
        // One stands on the right of it.
        let with_right = |by| by == At::ROOT.next(Toward::Right);
        assert_eq!(near([610.0, 250.0], with_right), None);
        assert_eq!(near(corner, with_right), pull(Neither, Last));
        assert_eq!(near(left, with_right), pull(First, Neither));
    }

    /// Whether each point of a coarse net lies on as many grounds of these places as it should: on one where a place or
    /// the edge around one is, and on none elsewhere.
    fn assert_covered_once(ats: &[(i32, i32)]) {
        let place = |(across, down): (i32, i32)| {
            [
                100.0 + 200.0 * places(across),
                100.0 + 100.0 * places(down),
                200.0,
                100.0,
            ]
        };
        let grounds: Vec<_> = ats
            .iter()
            .flat_map(|(across, down)| {
                let stands = |by: At| ats.contains(&(across + by.across, down + by.down));
                EDGED.grounds(place((*across, *down)), stands)
            })
            .collect();
        for x in (0..900_i16).step_by(7) {
            for y in (0..500_i16).step_by(7) {
                let at = [f32::from(x) + 0.5, f32::from(y) + 0.5];
                let on = grounds.iter().filter(|ground| holds(**ground, at)).count();
                let mut all = ats.iter();
                let wanted = all.any(|one| holds(grown(place(*one), 32.0), at));
                assert_eq!(on, usize::from(wanted), "{ats:?} at {at:?}");
            }
        }
    }

    #[test]
    fn the_grounds_leave_nothing_out_and_nothing_twice() {
        assert_covered_once(&[(0, 0)]);
        assert_covered_once(&[(0, 0), (1, 0)]);
        assert_covered_once(&[(0, 0), (0, 1)]);
        assert_covered_once(&[(0, 0), (1, 0), (1, 1)]);
        assert_covered_once(&[(0, 0), (1, 0), (0, 1)]);
        assert_covered_once(&[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)]);
        assert_covered_once(&[
            (0, 0),
            (1, 0),
            (2, 0),
            (0, 1),
            (2, 1),
            (0, 2),
            (1, 2),
            (2, 2),
        ]);
        assert_eq!(
            EDGED.grounds(EDGED.inside(), ALONE),
            [[0.0, 0.0, 1_000.0, 600.0]]
        );
    }

    #[test]
    fn a_line_lies_where_two_meet() {
        let place = [100.0, 100.0, 200.0, 100.0];
        let on_right = |by| by == At::ROOT.next(Toward::Right);
        assert_eq!(EDGED.lines(place, on_right), [[299.0, 100.0, 2.0, 100.0]]);
        let below = |by| by == At::ROOT.next(Toward::Down);
        assert_eq!(EDGED.lines(place, below), [[100.0, 199.0, 200.0, 2.0]]);
        assert!(EDGED.lines(place, ALONE).is_empty());
    }

    #[test]
    fn the_count_stands_at_the_end_of_the_bar() {
        let bar = EDGED.head([100.0, 50.0, 400.0, 300.0]);
        assert_eq!(bar, [100.0, 50.0, 400.0, 56.0]);
        assert_eq!(EDGED.at_end(bar, 6, 20.0), [360.0, 50.0, 140.0, 56.0]);
        assert_eq!(EDGED.at_end(bar, 60, 20.0), bar, "never wider than that");
    }

    #[test]
    fn a_small_place_has_a_narrower_edge() {
        assert_eq!(LAYOUT.edge_of(16.0, LAYOUT.window), 32.0);
        assert_eq!(LAYOUT.edge_of(0.0, LAYOUT.window), 0.0);
        assert_eq!(LAYOUT.edge_of(60.0, [240.0, 120.0]), 15.0);
    }

    #[test]
    fn a_tiny_window_still_has_cells() {
        let layout = Layout {
            window: [10.0, 10.0],
            ..LAYOUT
        };
        let room = whole(layout);
        assert_eq!((room.columns, room.rows), (2, 1));
    }

    #[test]
    fn the_mouse_finds_the_cell_it_is_on() {
        let room = whole(LAYOUT);
        let spot = |column, row, right_half| Spot {
            column,
            row,
            right_half,
        };
        assert_eq!(room.spot([24.0, 80.0]), spot(0, 0, false));
        let inside = [24.0 + 18.0 * 3.0 + 10.0, 80.0 + 36.0 * 2.0 + 1.0];
        assert_eq!(room.spot(inside), spot(3, 2, true));
        assert_eq!(
            room.spot([0.0, 599.0]),
            spot(0, 12, false),
            "beside them: the nearest"
        );
    }

    /// A screen that begins beside the Dock and below the menu bar.
    const GROUND: Ground = Ground {
        screen: [50.0, 25.0, 1_000.0, 800.0],
        place: [300.0, 200.0],
        edge: 10.0,
    };

    fn split(cluster: &mut Cluster, toward: Toward) {
        let new = u8::try_from(cluster.count() + 1).unwrap();
        assert!(cluster.split(toward, new));
    }

    #[test]
    fn a_window_grows_on_the_side_of_the_new_split_and_the_root_stays() {
        let root = [400.0, 300.0];
        let window = |toward| {
            let mut cluster = Cluster::new(1);
            split(&mut cluster, toward);
            let stand = GROUND.stand(&cluster, root);
            assert_eq!(stand.root, root, "{toward:?}");
            stand.window
        };
        let alone = GROUND.stand(&Cluster::new(1), root);
        assert_eq!(alone.window, [390.0, 290.0, 320.0, 220.0]);
        assert_eq!(window(Right), [390.0, 290.0, 620.0, 220.0]);
        assert_eq!(window(Left), [90.0, 290.0, 620.0, 220.0]);
        assert_eq!(window(Down), [390.0, 290.0, 320.0, 420.0]);
        assert_eq!(window(Up), [390.0, 90.0, 320.0, 420.0]);
    }

    #[test]
    fn without_room_on_that_side_it_moves_as_little_as_is_needed() {
        let mut cluster = Cluster::new(1);
        split(&mut cluster, Right);
        let stand = GROUND.stand(&cluster, [700.0, 300.0]);
        assert_eq!(stand.root, [440.0, 300.0]);
        assert_eq!(stand.window, [430.0, 290.0, 620.0, 220.0]);
        let mut cluster = Cluster::new(1);
        split(&mut cluster, Up);
        let stand = GROUND.stand(&cluster, [400.0, 100.0]);
        assert_eq!(stand.root, [400.0, 235.0]);
        assert_eq!(stand.window, [390.0, 25.0, 320.0, 420.0]);
    }

    #[test]
    fn a_full_screen_shows_a_view_that_slides_to_the_selected_one() {
        let mut cluster = Cluster::new(1);
        for _ in 0..4 {
            split(&mut cluster, Right);
        }
        let last = GROUND.stand(&cluster, [400.0, 300.0]);
        assert_eq!(
            last.window,
            [50.0, 290.0, 1_000.0, 220.0],
            "from end to end"
        );
        assert_eq!(last.root, [-460.0, 300.0]);
        let at = |across| At { across, down: 0 };
        assert_eq!(GROUND.place_in(&last, at(4)), [690.0, 10.0, 300.0, 200.0]);
        let seen =
            |stand: &Stand| [0, 1, 2, 3, 4].map(|across| GROUND.is_in_view(stand, at(across)));
        assert_eq!(seen(&last), [false, false, true, true, true]);
        // One that is in view already moves nothing.
        cluster.select(3);
        assert_eq!(GROUND.stand(&cluster, last.root), last);
        cluster.select(2);
        let second = GROUND.stand(&cluster, last.root);
        assert_eq!(second.root, [-240.0, 300.0]);
        assert_eq!(GROUND.place_in(&second, at(1)), [10.0, 10.0, 300.0, 200.0]);
        cluster.select(1);
        let first = GROUND.stand(&cluster, second.root);
        assert_eq!(first.root, [60.0, 300.0]);
        assert_eq!(seen(&first), [true, true, true, false, false]);
    }

    #[test]
    fn a_place_as_large_as_the_screen_is_seen_from_its_beginning() {
        let ground = Ground {
            place: [1_200.0, 900.0],
            ..GROUND
        };
        let mut cluster = Cluster::new(1);
        split(&mut cluster, Right);
        let stand = ground.stand(&cluster, [60.0, 35.0]);
        assert_eq!(stand.window, GROUND.screen);
        assert_eq!(
            ground.place_in(&stand, cluster.selected_at())[..2],
            [10.0, 10.0]
        );
    }
}
