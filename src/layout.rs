//! Where everything is in the window, in pixels, and what is under the mouse.

use crate::bar::Bar;
use crate::cells::Grid;
use crate::cluster::{At, Cluster};
use crate::curve::seen_at;
use crate::grab::{End, Pull, edge_at};
use crate::outside::Spot;
use crate::units::{floor, measure};

/// The height of the strip at the top in points: window buttons, title and small monsters.
const STRIP: f32 = 28.0; // constant: the height of a Mac title bar
/// The room left and right of the letters and below them, in points. constant: the look of the window.
const ROOM: f32 = 12.0;
/// The room of one small monster in points. constant: the look of the strip.
const SMALL: f32 = 36.0;
/// The room of the window buttons in points. constant: where a Mac window has them.
const BUTTONS: f32 = 82.0;
/// How far from a line between two splits the mouse still takes it, in points. constant: easy to hit.
const GRIP: f32 = 5.0;

/// Where the three buttons of the Mac lie: left, top, right and bottom, in points. constant: the Mac puts them there.
const LIGHTS: [f32; 4] = [6.0, 5.0, 62.0, 23.0];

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

/// The room of one terminal: the whole window, or a split of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// Left, top, width and height in pixels, with the edge that lies on it.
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
fn places(count: i32) -> f32 {
    f32::from(i16::try_from(count).unwrap_or(i16::MAX))
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
    /// The edge of the window: what a press there pulls.
    Edge(Pull),
    /// The small monster with this place in the row, counted from the left.
    SmallMonster(usize),
    /// The rest of the strip at the top.
    Strip,
    /// Below it: this place in pixels, seen through the glass.
    Below([f32; 2]),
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
            measure(rows) * cell_in_points[1] + STRIP + ROOM + 2.0 * edge_points,
        ]
    }

    /// How wide an edge of so many points is in this window, in whole pixels.
    #[must_use]
    pub fn edge_of(&self, points: f32) -> f32 {
        let [width, height] = self.window;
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

    /// What the edge takes of a split from one pixel to another, at its left and at its right: all of it at the border
    /// of the window, and half of it at a line between two splits.
    fn taken(&self, [from, to]: [f32; 2]) -> [f32; 2] {
        let half = (self.edge / 2.0).round();
        [
            if from <= 0.0 { self.edge } else { half },
            if to >= self.window[0] {
                self.edge
            } else {
                half
            },
        ]
    }

    /// The room of a terminal that has the whole window, for cells of this size in pixels.
    #[must_use]
    pub fn whole(&self, cell: [f32; 2]) -> Room {
        self.room([0.0, self.window[0]], STRIP, cell)
    }

    /// The room of a split from one pixel to another. There is the same room around the letters of each, so that
    /// nothing moves when the fire goes to another one.
    #[must_use]
    pub fn split(&self, span: [f32; 2], cell: [f32; 2]) -> Room {
        self.room(span, STRIP + ROOM, cell)
    }

    fn room(&self, [from, to]: [f32; 2], above: f32, cell: [f32; 2]) -> Room {
        let [_, height] = self.window;
        let room = ROOM * self.scale;
        let above = self.edge + (above * self.scale).round();
        let [left, right] = self.taken([from, to]);
        Room {
            place: [from, 0.0, to - from, height],
            grid: Grid {
                origin: [from + left + room.round(), above],
                cell,
            },
            columns: floor((to - from - left - right - 2.0 * room) / cell[0]).max(2),
            rows: floor((height - self.edge - above - room) / cell[1]).max(1),
        }
    }

    /// Where a terminal is drawn that is so far behind the front, in terminals: its left top, and how large it is.
    #[must_use]
    pub fn behind(&self, depth: f32) -> ([f32; 2], f32) {
        let [width, height] = self.window;
        let scale = 1.0 - 0.043 * depth;
        let at = [width * (1.0 - scale) / 2.0, height * (1.0 - scale) * 0.19];
        (at, scale)
    }

    /// The part of a split that the fire encloses: all of it but the edge and the strip at the top.
    #[must_use]
    pub fn hearth(&self, room: &Room) -> [f32; 4] {
        let [from, _, width, height] = room.place;
        let [left, right] = self.taken([from, from + width]);
        let top = self.strip();
        [
            from + left,
            top,
            (width - left - right).max(0.0),
            (height - self.edge - top).max(0.0),
        ]
    }

    /// Where the strip at the top ends, in pixels from the top of the window.
    #[must_use]
    pub fn strip(&self) -> f32 {
        self.edge + (STRIP * self.scale).round()
    }

    /// The room between the edge of a split and its letters, in pixels.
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

    /// The width a split needs for so many columns, in pixels, where it stands from one pixel to another.
    #[must_use]
    pub fn width_for(&self, columns: usize, cell: [f32; 2], span: [f32; 2]) -> f32 {
        let [left, right] = self.taken(span);
        measure(columns) * cell[0] + 2.0 * ROOM * self.scale + left + right
    }

    /// The room of a small monster: left, top, width and height. Many of them stand closer together.
    #[must_use]
    pub fn small_monster(&self, index: usize, count: usize) -> [f32; 4] {
        let edge = self.edge + ROOM * 0.5 * self.scale;
        let there = (self.window[0] - BUTTONS * self.scale - edge) / measure(count.max(1));
        let wide = (SMALL * self.scale).min(there.max(self.scale));
        let from_right = measure(count.saturating_sub(index)) * wide;
        [
            self.window[0] - from_right - edge,
            self.edge,
            wide,
            STRIP * self.scale,
        ]
    }

    /// Where the title starts, right of the window buttons, and the middle of its height.
    #[must_use]
    pub fn title(&self) -> [f32; 2] {
        [BUTTONS * self.scale, self.edge + STRIP * 0.5 * self.scale]
    }

    /// Whether the mouse is on the buttons of the Mac, which no glass bends.
    fn on_lights(&self, mouse: [f32; 2]) -> bool {
        let [left, top, right, bottom] = LIGHTS.map(|side| side * self.scale);
        (left..right).contains(&mouse[0]) && (top..bottom).contains(&mouse[1])
    }

    /// The part of the edge that a side takes, or the two of a corner.
    #[must_use]
    pub fn sides(&self, Pull { across, down }: Pull) -> [Option<[f32; 4]>; 2] {
        let [width, height] = self.window;
        let start = |end: End, long: f32| match end {
            End::First => Some(0.0),
            End::Neither => None,
            End::Last => Some(long - self.edge),
        };
        [
            start(across, width).map(|left| [left, 0.0, self.edge, height]),
            start(down, height).map(|top| [0.0, top, width, self.edge]),
        ]
    }

    /// The part of the edge that lies between a split and the next one on its right.
    #[must_use]
    pub fn between(&self, room: &Room) -> [f32; 4] {
        let [left, _, width, _] = room.place;
        let [_, top, _, high] = self.hearth(room);
        [left + width - self.edge / 2.0, top, self.edge, high]
    }

    /// Which of the lines between splits is at a place, when the splits lie so.
    pub fn line_at(&self, x: f32, spans: impl IntoIterator<Item = [f32; 2]>) -> Option<usize> {
        let grip = (GRIP * self.scale).max(self.edge / 2.0);
        let near = |[_, to]: [f32; 2]| (to - x).abs() <= grip && to < self.window[0];
        spans.into_iter().position(near)
    }

    /// The place in the flat picture that is seen under the mouse, through glass that bulges.
    #[must_use]
    pub fn seen(&self, mouse: [f32; 2], bulge: f32) -> [f32; 2] {
        let [width, height] = self.window;
        let part = [mouse[0] / width.max(1.0), mouse[1] / height.max(1.0)];
        let [x, y] = seen_at(part, bulge);
        [x * width, y * height]
    }

    /// What is under the mouse, seen through glass that bulges.
    #[must_use]
    pub fn under(&self, mouse: [f32; 2], bulge: f32, monsters: usize) -> Under {
        let [x, y] = self.seen(mouse, bulge);
        if self.on_lights(mouse) {
            return Under::Strip;
        }
        if let Some(pull) = edge_at(self.window, self.edge, [x, y]) {
            return Under::Edge(pull);
        }
        for index in 0..monsters {
            let [left, top, wide, high] = self.small_monster(index, monsters);
            if (left..left + wide).contains(&x) && (top..top + high).contains(&y) {
                return Under::SmallMonster(index);
            }
        }
        if y < self.strip() {
            Under::Strip
        } else {
            Under::Below([x, y])
        }
    }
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

    #[test]
    fn a_window_made_for_so_many_letters_holds_them() {
        let [width, height] = Layout::window_for(110, 32, [9.0, 18.0], 0.0);
        let layout = Layout {
            window: [width * 2.0, height * 2.0],
            ..LAYOUT
        };
        let room = layout.whole(CELL);
        assert_eq!((room.columns, room.rows), (110, 32));
        let [wider, higher] = Layout::window_for(110, 32, [9.0, 18.0], 16.0);
        assert_eq!([wider - width, higher - height], [32.0, 32.0]);
        let layout = Layout {
            window: [wider * 2.0, higher * 2.0],
            ..EDGED
        };
        let room = layout.whole(CELL);
        assert_eq!((room.columns, room.rows), (110, 32), "with an edge");
    }

    #[test]
    fn everything_lies_inside_of_the_edge() {
        assert_eq!(EDGED.inside(), [32.0, 32.0, 936.0, 536.0]);
        let first = EDGED.split([0.0, 500.0], CELL);
        let last = EDGED.split([500.0, 1_000.0], CELL);
        // All of the edge at the border of the window, half of it at the line between them.
        assert_eq!(EDGED.hearth(&first), [32.0, 88.0, 452.0, 480.0]);
        assert_eq!(EDGED.hearth(&last), [516.0, 88.0, 452.0, 480.0]);
        for room in [first, last, EDGED.whole(CELL)] {
            let [x, y, width, height] = EDGED.hearth(&room);
            let bar = EDGED.bar(&room, 1_000).place(0);
            let end = room.grid.at(room.columns, room.rows);
            assert!(room.grid.origin[0] >= x && room.grid.origin[1] >= y);
            assert!(end[0] <= x + width && end[1] <= y + height, "{room:?}");
            assert!(bar[0] >= end[0] && bar[0] + bar[2] <= x + width, "{bar:?}");
            assert!(bar[1] + bar[3] <= y + height, "{bar:?}");
        }
    }

    #[test]
    fn the_small_monsters_the_title_and_the_line_keep_to_the_edge() {
        let [left, top, wide, _] = EDGED.inside();
        let first = EDGED.split([0.0, 500.0], CELL);
        for index in 0..3 {
            let [x, y, width, height] = EDGED.small_monster(index, 3);
            assert!(x >= left && x + width <= left + wide && y >= top);
            assert_eq!(y + height, EDGED.strip());
        }
        let spans = [[0.0, 500.0], [500.0, 1_000.0]];
        assert_eq!(EDGED.between(&first), [484.0, 88.0, 32.0, 480.0]);
        assert_eq!(EDGED.title(), [164.0, 60.0], "in the strip");
        let at = |x| EDGED.line_at(x, spans);
        assert_eq!([at(484.0), at(516.0)], [Some(0), Some(0)]);
        assert_eq!([at(483.0), at(517.0)], [None, None]);
    }

    #[test]
    fn a_side_lights_its_own_part_of_the_edge_and_a_corner_both() {
        use End::{First, Last, Neither};
        let lit = |across, down| EDGED.sides(Pull { across, down });
        let (left, right) = ([0.0, 0.0, 32.0, 600.0], [968.0, 0.0, 32.0, 600.0]);
        let (top, bottom) = ([0.0, 0.0, 1_000.0, 32.0], [0.0, 568.0, 1_000.0, 32.0]);
        assert_eq!(lit(First, Neither), [Some(left), None]);
        assert_eq!(lit(Neither, Last), [None, Some(bottom)]);
        assert_eq!(lit(Last, First), [Some(right), Some(top)]);
        assert_eq!(lit(Neither, Neither), [None, None]);
    }

    #[test]
    fn a_small_window_has_a_narrower_edge() {
        assert_eq!(LAYOUT.edge_of(16.0), 32.0);
        assert_eq!(LAYOUT.edge_of(0.0), 0.0);
        let small = Layout {
            window: [240.0, 120.0],
            scale: 1.0,
            edge: 0.0,
        };
        assert_eq!(small.edge_of(60.0), 15.0);
    }

    #[test]
    fn a_tiny_window_still_has_cells() {
        let layout = Layout {
            window: [10.0, 10.0],
            ..LAYOUT
        };
        let room = layout.whole(CELL);
        assert_eq!((room.columns, room.rows), (2, 1));
    }

    #[test]
    fn the_mouse_finds_the_edge_but_not_under_the_buttons_of_the_mac() {
        let at = |x, y| EDGED.under([x, y], 0.0, 3);
        assert!(matches!(at(500.0, 31.0), Under::Edge(_)));
        assert_eq!(at(500.0, 32.0), Under::Strip);
        // The red button and the green one of the Mac, and just above, beside and right of them.
        assert_eq!([at(28.0, 26.0), at(108.0, 26.0)], [Under::Strip; 2]);
        for on_edge in [at(28.0, 8.0), at(8.0, 26.0), at(130.0, 26.0)] {
            assert!(matches!(on_edge, Under::Edge(_)), "{on_edge:?}");
        }
        assert!(matches!(at(500.0, 568.0), Under::Edge(_)));
    }

    #[test]
    fn the_mouse_finds_the_cell_it_is_on() {
        let room = LAYOUT.whole(CELL);
        let spot = |column, row, right_half| Spot {
            column,
            row,
            right_half,
        };
        assert_eq!(room.spot([24.0, 56.0]), spot(0, 0, false));
        let inside = [24.0 + 18.0 * 3.0 + 10.0, 56.0 + 36.0 * 2.0 + 1.0];
        assert_eq!(room.spot(inside), spot(3, 2, true));
        assert_eq!(
            room.spot([0.0, 599.0]),
            spot(0, 13, false),
            "beside them: the nearest"
        );
        let at = |x, y| LAYOUT.under([x, y], 0.0, 3);
        assert_eq!(at(500.0, 300.0), Under::Below([500.0, 300.0]));
        assert_eq!(at(300.0, 10.0), Under::Strip);
        assert_eq!(at(990.0, 10.0), Under::Strip);
        assert_eq!(at(980.0, 10.0), Under::SmallMonster(2));
        assert_eq!(at(780.0, 40.0), Under::SmallMonster(0));
        assert!(matches!(at(500.0, 89.0), Under::Below(_)));
    }

    #[test]
    fn a_split_counts_its_columns_from_its_own_edge() {
        let room = LAYOUT.split([500.0, 1_000.0], CELL);
        assert_eq!((room.columns, room.rows), (25, 13));
        assert_eq!(room.spot([524.0, 80.0]).column, 0);
        assert_eq!(room.spot([100.0, 80.0]).column, 0, "left of it: its first");
        assert_eq!(LAYOUT.hearth(&room), [500.0, 56.0, 500.0, 544.0]);
        assert_eq!(LAYOUT.width_for(25, CELL, [0.0, 500.0]), 498.0);
        // All of the edge at the border of the window, and half of it at a line.
        assert_eq!(EDGED.width_for(25, CELL, [0.0, 500.0]), 546.0);
        assert_eq!(EDGED.width_for(25, CELL, [300.0, 800.0]), 530.0);
        let spans = [[0.0, 500.0], [500.0, 1_000.0]];
        assert_eq!(LAYOUT.line_at(508.0, spans), Some(0));
        assert_eq!(LAYOUT.line_at(480.0, spans), None);
        assert_eq!(
            LAYOUT.line_at(999.0, spans),
            None,
            "the edge of the window is no line"
        );
    }

    #[test]
    fn many_small_monsters_stand_closer_and_leave_the_window_buttons_free() {
        for count in [1, 3, 12, 64] {
            let first = LAYOUT.small_monster(0, count);
            assert!(first[0] >= 164.0 - 0.01, "{count}: {first:?}");
        }
        assert_eq!(LAYOUT.small_monster(2, 3)[2], 72.0);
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
