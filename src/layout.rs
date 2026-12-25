//! Where everything is in the window, in pixels, and what is under the mouse.

use crate::bar::Bar;
use crate::cells::Grid;
use crate::curve::seen_at;
use crate::grab::{End, Line, Pull, Run, edge_at};
use crate::outside::Spot;
use crate::stack::Number;
use crate::units::{floor, measure};

/// The height of the strip at the top in points: window buttons, title and small monsters.
const STRIP: f32 = 28.0; // constant: the height of a Mac title bar
/// The room left and right of the letters and below them, in points. constant: the look of the window.
const ROOM: f32 = 12.0;
/// The room of one small monster in points. constant: the look of the strip.
const SMALL: f32 = 36.0;
/// The room of the window buttons in points. constant: where a Mac window has them.
const BUTTONS: f32 = 82.0;
/// The room between the small monsters of two sides, and before the words beside them, in points. constant: see `SMALL`.
const GAP: f32 = 10.0;
/// The share of the strip that stays free for words, however many small monsters there are. constant: a name fits.
const WORDS: f32 = 0.3;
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

/// A line between two splits, and where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Divide {
    /// Which one it is.
    pub line: Line,
    /// How far it is from the left or from the top of the window, in pixels.
    pub at: f32,
    /// The place of the row or the column it stands in: left, top, width and height in pixels.
    pub of: [f32; 4],
    /// The first terminal before it.
    pub before: Number,
}

/// How many small monsters stand in the strip.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Crowd {
    /// Those of the terminals, at the left.
    pub terminals: usize,
    /// Those of the splits of the terminal that shows, at the right: a group for each side.
    pub splits: [usize; 4],
}

/// A small monster in the strip, by its place in its row, counted from the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Small {
    /// That of a terminal.
    Terminal(usize),
    /// That of a split of the terminal that shows.
    Split(usize),
}

impl Crowd {
    /// Every one of them.
    pub fn all(&self) -> impl Iterator<Item = Small> + use<> {
        let splits: usize = self.splits.iter().sum();
        let terminals = (0..self.terminals).map(Small::Terminal);
        terminals.chain((0..splits).map(Small::Split))
    }
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
    /// The edge of the window: what a press there pulls.
    Edge(Pull),
    /// This small monster.
    Small(Small),
    /// The rest of the strip at the top.
    Strip,
    /// Below it: this place in pixels, seen through the glass.
    Below([f32; 2]),
}

/// Whether a place, which has a left, a top, a width and a height, holds a point.
#[must_use]
pub fn holds([left, top, wide, high]: [f32; 4], [x, y]: [f32; 2]) -> bool {
    (left..left + wide).contains(&x) && (top..top + high).contains(&y)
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

    /// What is taken of a split at its left, top, right and bottom: all of the edge at the border of the window, at the
    /// top the strip too, and half of the edge at a line between two splits.
    fn taken(&self, [left, top, wide, high]: [f32; 4]) -> [f32; 4] {
        let half = (self.edge / 2.0).round();
        let [width, height] = self.window;
        let side = |is_border: bool, all: f32| if is_border { all } else { half };
        [
            side(left <= 0.0, self.edge),
            side(top <= 0.0, self.strip()),
            side(left + wide >= width, self.edge),
            side(top + high >= height, self.edge),
        ]
    }

    /// Where a row or a column in this place begins to share itself out, and how long that is, in pixels. The strip and
    /// the edge at the bottom are not shared: so splits of the same height have the same number of rows.
    #[must_use]
    pub fn along(&self, [left, top, wide, high]: [f32; 4], run: Run) -> [f32; 2] {
        match run {
            Run::Across => [left, wide],
            Run::Down => {
                let from = if top <= 0.0 { self.strip() } else { top };
                let end = (top + high).min(self.window[1] - self.edge);
                [from, (end - from).max(0.0)]
            }
        }
    }

    /// The room of a terminal that has the whole window, for cells of this size in pixels.
    #[must_use]
    pub fn whole(&self, cell: [f32; 2]) -> Room {
        let [width, height] = self.window;
        self.room([0.0, 0.0, width, height], 0.0, cell)
    }

    /// The room of a split that has this place. There is the same room around the letters of each, so that nothing moves
    /// when the fire goes to another one.
    #[must_use]
    pub fn split(&self, place: [f32; 4], cell: [f32; 2]) -> Room {
        self.room(place, self.margin(), cell)
    }

    /// The room in a place with so much free above the letters.
    fn room(&self, place: [f32; 4], above: f32, cell: [f32; 2]) -> Room {
        let [left, top, wide, high] = place;
        let [at_left, at_top, at_right, at_bottom] = self.taken(place);
        let room = ROOM * self.scale;
        Room {
            place,
            grid: Grid {
                origin: [left + at_left + room.round(), top + at_top + above],
                cell,
            },
            columns: floor((wide - at_left - at_right - 2.0 * room) / cell[0]).max(2),
            rows: floor((high - at_top - above - room - at_bottom) / cell[1]).max(1),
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
        self.inner(room.place)
    }

    /// A place without what the edge and the strip take of it.
    fn inner(&self, place: [f32; 4]) -> [f32; 4] {
        let [left, top, wide, high] = place;
        let [at_left, at_top, at_right, at_bottom] = self.taken(place);
        [
            left + at_left,
            top + at_top,
            (wide - at_left - at_right).max(0.0),
            (high - at_top - at_bottom).max(0.0),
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

    /// The width and the height that a split in this place needs for so many columns and rows, in whole pixels. The height
    /// is what it needs of what is shared out: without the strip and the edge at the bottom.
    #[must_use]
    pub fn least(&self, columns: usize, rows: usize, cell: [f32; 2], place: [f32; 4]) -> [f32; 2] {
        let [_, top, _, high] = place;
        let [left, _, right, _] = self.taken(place);
        let lines = u8::from(top > 0.0) + u8::from(top + high < self.window[1]);
        let both = 2.0 * ROOM * self.scale;
        [
            (measure(columns) * cell[0] + both + left + right).ceil(),
            (measure(rows) * cell[1] + both + f32::from(lines) * (self.edge / 2.0).round()).ceil(),
        ]
    }

    /// Where the strip has room beside the buttons of the Mac: from there to there, in pixels.
    fn free_strip(&self) -> [f32; 2] {
        let end = self.window[0] - self.edge - ROOM * 0.5 * self.scale;
        [BUTTONS * self.scale, end]
    }

    /// How wide the room of a small monster is. Many of them stand closer together, so that some room is left for words.
    fn small_width(&self, crowd: &Crowd) -> f32 {
        let [from, to] = self.free_strip();
        let gaps = crowd.splits.iter().filter(|count| **count > 0).count();
        let there = (to - from) * (1.0 - WORDS) - measure(gaps) * GAP * self.scale;
        let each = there / measure(crowd.all().count().max(1));
        (SMALL * self.scale).min(each.max(self.scale))
    }

    /// The room of a small monster: left, top, width and height.
    #[must_use]
    pub fn small_monster(&self, small: Small, crowd: &Crowd) -> [f32; 4] {
        let [from, to] = self.free_strip();
        let wide = self.small_width(crowd);
        let left = match small {
            Small::Terminal(index) => from + measure(index) * wide,
            Small::Split(index) => {
                // How many come from it on, and between how many groups there is a gap then.
                let (mut before, mut after, mut gaps) = (index, 0, 0_u8);
                for count in crowd.splits {
                    let here = count.saturating_sub(before);
                    gaps += u8::from(after > 0 && here > 0);
                    after += here;
                    before = before.saturating_sub(count);
                }
                to - measure(after) * wide - f32::from(gaps) * GAP * self.scale
            }
        };
        [left, self.edge, wide, STRIP * self.scale]
    }

    /// Where the words in the strip have room, between the small monsters of the terminals and those of the splits: from
    /// there to there, in pixels.
    #[must_use]
    pub fn words(&self, crowd: &Crowd) -> [f32; 2] {
        let [from, to] = self.free_strip();
        let gap = GAP * self.scale;
        let has_splits = crowd.splits.iter().any(|count| *count > 0);
        let end = if has_splits {
            self.small_monster(Small::Split(0), crowd)[0]
        } else {
            to
        };
        let start = from + measure(crowd.terminals) * self.small_width(crowd) + gap;
        [start, (end - gap).max(start)]
    }

    /// The middle of the height of the strip.
    #[must_use]
    pub fn strip_middle(&self) -> f32 {
        self.edge + STRIP * 0.5 * self.scale
    }

    /// Where the number of a place stands that has so many letters of this size: at its right top, beside its bar.
    #[must_use]
    pub fn badge(&self, room: &Room, letters: usize, cell: [f32; 2]) -> [f32; 4] {
        let [left, top, wide, _] = self.hearth(room);
        let size = [measure(letters + 1) * cell[0], cell[1] * 1.2];
        let at = left + wide - self.margin() - size[0];
        let above = top + (self.margin() * 0.5).round();
        [at.round(), above, size[0], size[1]]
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

    /// The part of the edge that lies between the splits on both sides of a line.
    #[must_use]
    pub fn between(&self, divide: &Divide) -> [f32; 4] {
        let [left, top, wide, high] = self.inner(divide.of);
        let from = divide.at - self.edge / 2.0;
        match divide.line.run {
            Run::Across => [from, top, self.edge, high],
            Run::Down => [left, from, wide, self.edge],
        }
    }

    /// Whether a place in the window is on a line between two splits, or so near that the mouse takes it.
    #[must_use]
    pub fn is_near(&self, divide: &Divide, at: [f32; 2]) -> bool {
        let grip = (GRIP * self.scale).max(self.edge / 2.0);
        let away = match divide.line.run {
            Run::Across => at[0] - divide.at,
            Run::Down => at[1] - divide.at,
        };
        away.abs() <= grip && holds(divide.of, at)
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
    pub fn under(&self, mouse: [f32; 2], bulge: f32, crowd: &Crowd) -> Under {
        let [x, y] = self.seen(mouse, bulge);
        if self.on_lights(mouse) {
            return Under::Strip;
        }
        if let Some(pull) = edge_at(self.window, self.edge, [x, y]) {
            return Under::Edge(pull);
        }
        let mut all = crowd.all();
        if let Some(small) = all.find(|small| holds(self.small_monster(*small, crowd), [x, y])) {
            return Under::Small(small);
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
    /// The line between two splits that stand side by side.
    const MIDDLE: Divide = Divide {
        line: Line {
            place: 0,
            run: Run::Across,
        },
        at: 500.0,
        of: [0.0, 0.0, 1_000.0, 600.0],
        before: 1,
    };

    /// Three terminals, and of the one that shows two splits on the left and one below.
    const CROWD: Crowd = Crowd {
        terminals: 3,
        splits: [2, 0, 1, 0],
    };
    const THREE: Crowd = Crowd {
        terminals: 3,
        splits: [0; 4],
    };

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
        let first = EDGED.split([0.0, 0.0, 500.0, 600.0], CELL);
        let last = EDGED.split([500.0, 0.0, 500.0, 600.0], CELL);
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
        for small in CROWD.all() {
            let [x, y, width, height] = EDGED.small_monster(small, &CROWD);
            assert!(x >= left && x + width <= left + wide && y >= top);
            assert_eq!(y + height, EDGED.strip());
        }
        assert_eq!(EDGED.between(&MIDDLE), [484.0, 88.0, 32.0, 480.0]);
        assert_eq!(EDGED.strip_middle(), 60.0);
        let near = |x| EDGED.is_near(&MIDDLE, [x, 300.0]);
        assert_eq!([near(484.0), near(516.0)], [true, true]);
        assert_eq!([near(483.0), near(517.0)], [false, false]);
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
        let at = |x, y| EDGED.under([x, y], 0.0, &THREE);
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
        let at = |x, y| LAYOUT.under([x, y], 0.0, &CROWD);
        assert_eq!(at(500.0, 300.0), Under::Below([500.0, 300.0]));
        assert_eq!(at(500.0, 10.0), Under::Strip);
        assert_eq!(at(990.0, 10.0), Under::Strip);
        assert_eq!(at(170.0, 10.0), Under::Small(Small::Terminal(0)));
        assert_eq!(at(379.0, 40.0), Under::Small(Small::Terminal(2)));
        assert_eq!(at(760.0, 10.0), Under::Small(Small::Split(0)));
        assert_eq!(at(980.0, 40.0), Under::Small(Small::Split(2)));
        assert_eq!(at(905.0, 10.0), Under::Strip, "between two sides");
        assert!(matches!(at(500.0, 89.0), Under::Below(_)));
    }

    #[test]
    fn a_split_counts_its_columns_from_its_own_edge() {
        let room = LAYOUT.split([500.0, 0.0, 500.0, 600.0], CELL);
        assert_eq!((room.columns, room.rows), (25, 13));
        assert_eq!(room.spot([524.0, 80.0]).column, 0);
        assert_eq!(room.spot([100.0, 80.0]).column, 0, "left of it: its first");
        assert_eq!(LAYOUT.hearth(&room), [500.0, 56.0, 500.0, 544.0]);
        let wide = |layout: Layout, [from, to]: [f32; 2]| {
            layout.least(25, 3, CELL, [from, 0.0, to - from, 600.0])[0]
        };
        assert_eq!(wide(LAYOUT, [0.0, 500.0]), 498.0);
        // All of the edge at the border of the window, and half of it at a line.
        assert_eq!(wide(EDGED, [0.0, 500.0]), 546.0);
        assert_eq!(wide(EDGED, [300.0, 800.0]), 530.0);
        let near = |x| LAYOUT.is_near(&MIDDLE, [x, 300.0]);
        assert_eq!([near(508.0), near(480.0)], [true, false]);
    }

    #[test]
    fn splits_above_each_other_have_the_strip_and_the_edge_beside_their_rows() {
        // What is shared out goes from the end of the strip to the edge at the bottom.
        assert_eq!(
            EDGED.along([0.0, 0.0, 500.0, 600.0], Run::Down),
            [88.0, 480.0]
        );
        assert_eq!(
            EDGED.along([0.0, 328.0, 500.0, 272.0], Run::Down),
            [328.0, 240.0]
        );
        assert_eq!(
            EDGED.along([500.0, 0.0, 500.0, 600.0], Run::Across),
            [500.0, 500.0]
        );
        let upper = EDGED.split([0.0, 0.0, 1_000.0, 328.0], CELL);
        let lower = EDGED.split([0.0, 328.0, 1_000.0, 272.0], CELL);
        assert_eq!(EDGED.hearth(&upper), [32.0, 88.0, 936.0, 224.0]);
        assert_eq!(EDGED.hearth(&lower), [32.0, 344.0, 936.0, 224.0]);
        assert_eq!([upper.rows, lower.rows], [4, 4]);
        assert_eq!([upper.grid.origin[1], lower.grid.origin[1]], [112.0, 368.0]);
        // Four rows of 36, 24 above and below them, and half of the edge at the one line each of them has.
        for place in [upper.place, lower.place] {
            assert_eq!(EDGED.least(10, 4, CELL, place)[1], 208.0);
        }
        let line = Divide {
            line: Line {
                place: 0,
                run: Run::Down,
            },
            at: 328.0,
            of: [500.0, 0.0, 500.0, 600.0],
            before: 1,
        };
        assert_eq!(EDGED.between(&line), [516.0, 312.0, 452.0, 32.0]);
        let near = |at| EDGED.is_near(&line, at);
        assert!(near([700.0, 312.0]) && near([700.0, 344.0]));
        assert!(!near([700.0, 311.0]) && !near([700.0, 345.0]));
        assert!(!near([499.0, 328.0]), "it ends where its column does");
    }

    #[test]
    fn the_terminals_stand_at_the_left_the_splits_at_the_right_and_the_words_between() {
        // The buttons of the Mac end at 164, and 12 are free at the right; each is 72 wide, and 20 are between two sides.
        let left = |small| LAYOUT.small_monster(small, &CROWD)[0];
        assert_eq!(
            [0, 1, 2].map(|at| left(Small::Terminal(at))),
            [164.0, 236.0, 308.0]
        );
        assert_eq!(
            [0, 1, 2].map(|at| left(Small::Split(at))),
            [752.0, 824.0, 916.0]
        );
        assert_eq!(LAYOUT.words(&CROWD), [400.0, 732.0]);
        assert_eq!(LAYOUT.words(&THREE), [400.0, 968.0]);
    }

    #[test]
    fn many_small_monsters_stand_closer_and_leave_room_for_words() {
        for (terminals, splits) in [(1, [0; 4]), (3, [1; 4]), (12, [9, 0, 0, 9]), (200, [14; 4])] {
            let crowd = Crowd { terminals, splits };
            let first = LAYOUT.small_monster(Small::Terminal(0), &crowd);
            assert_eq!(first[0], 164.0, "the buttons of the window are free");
            let [from, to] = LAYOUT.words(&crowd);
            assert!(to - from >= 200.0, "{crowd:?}: {from} to {to}");
            let mut end = 0.0;
            for small in crowd.all() {
                let [x, _, wide, _] = LAYOUT.small_monster(small, &crowd);
                assert!(x >= end - 0.01 && x + wide <= 988.01, "{crowd:?} {small:?}");
                end = x + wide;
            }
        }
    }

    #[test]
    fn the_number_of_a_place_stands_at_its_right_top_beside_the_bar() {
        let room = LAYOUT.split([500.0, 0.0, 500.0, 600.0], CELL);
        // Four letters of 18 and half of one on both sides; 24 are free at the right, 12 above.
        let place = LAYOUT.badge(&room, 4, CELL);
        assert_eq!(place[..3], [886.0, 68.0, 90.0]);
        assert!(!LAYOUT.on_bar(&room, place[0] + place[2] - 1.0));
    }
}
