//! Where everything is in the window, in pixels, and what is under the mouse.

use crate::bar::Bar;
use crate::cells::Grid;
use crate::curve::seen_at;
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
}

/// The room of one terminal: the whole window, or a split of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// Left, top, width and height in pixels.
    pub place: [f32; 4],
    /// Where its cells are.
    pub grid: Grid,
    /// How many columns fit, at least 2.
    pub columns: usize,
    /// How many rows fit, at least 1.
    pub rows: usize,
}

/// What is under the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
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
    /// The size in points a window needs for so many columns and rows.
    #[must_use]
    pub fn window_for(columns: usize, rows: usize, cell_in_points: [f32; 2]) -> [f32; 2] {
        [
            measure(columns) * cell_in_points[0] + 2.0 * ROOM,
            measure(rows) * cell_in_points[1] + STRIP + ROOM,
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
        let above = (above * self.scale).round();
        Room {
            place: [from, 0.0, to - from, height],
            grid: Grid {
                origin: [from + room.round(), above],
                cell,
            },
            columns: floor((to - from - 2.0 * room) / cell[0]).max(2),
            rows: floor((height - above - room) / cell[1]).max(1),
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

    /// The part of a split that the fire encloses: all of it but the strip at the top.
    #[must_use]
    pub fn hearth(&self, room: &Room) -> [f32; 4] {
        let [left, _, width, height] = room.place;
        let top = self.strip();
        [left, top, width, (height - top).max(0.0)]
    }

    /// The height of the strip at the top, in pixels.
    #[must_use]
    pub fn strip(&self) -> f32 {
        (STRIP * self.scale).round()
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
        let [left, top, width, height] = room.place;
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
        let [left, _, width, _] = room.place;
        (left + width - self.margin()..left + width).contains(&x)
    }

    /// The width a split needs for so many columns, in pixels.
    #[must_use]
    pub fn width_for(&self, columns: usize, cell: [f32; 2]) -> f32 {
        measure(columns) * cell[0] + 2.0 * ROOM * self.scale
    }

    /// The room of a small monster: left, top, width and height. Many of them stand closer together.
    #[must_use]
    pub fn small_monster(&self, index: usize, count: usize) -> [f32; 4] {
        let edge = ROOM * 0.5 * self.scale;
        let there = (self.window[0] - BUTTONS * self.scale - edge) / measure(count.max(1));
        let wide = (SMALL * self.scale).min(there.max(self.scale));
        let from_right = measure(count.saturating_sub(index)) * wide;
        [
            self.window[0] - from_right - edge,
            0.0,
            wide,
            STRIP * self.scale,
        ]
    }

    /// Where the title starts, right of the window buttons.
    #[must_use]
    pub fn title(&self) -> [f32; 2] {
        [BUTTONS * self.scale, STRIP * 0.5 * self.scale]
    }

    /// Which of the lines between splits is at a place, when the splits lie so.
    pub fn line_at(&self, x: f32, spans: impl IntoIterator<Item = [f32; 2]>) -> Option<usize> {
        let near = |[_, to]: [f32; 2]| (to - x).abs() <= GRIP * self.scale && to < self.window[0];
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
        for index in 0..monsters {
            let [left, top, wide, high] = self.small_monster(index, monsters);
            if (left..left + wide).contains(&x) && (top..top + high).contains(&y) {
                return Under::SmallMonster(index);
            }
        }
        if y < STRIP * self.scale {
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
    };
    const CELL: [f32; 2] = [18.0, 36.0];

    #[test]
    fn a_window_made_for_so_many_letters_holds_them() {
        let [width, height] = Layout::window_for(110, 32, [9.0, 18.0]);
        let layout = Layout {
            window: [width * 2.0, height * 2.0],
            ..LAYOUT
        };
        let room = layout.whole(CELL);
        assert_eq!((room.columns, room.rows), (110, 32));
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
    }

    #[test]
    fn a_split_counts_its_columns_from_its_own_edge() {
        let room = LAYOUT.split([500.0, 1_000.0], CELL);
        assert_eq!((room.columns, room.rows), (25, 13));
        assert_eq!(room.spot([524.0, 80.0]).column, 0);
        assert_eq!(room.spot([100.0, 80.0]).column, 0, "left of it: its first");
        assert_eq!(LAYOUT.hearth(&room), [500.0, 56.0, 500.0, 544.0]);
        assert_eq!(LAYOUT.width_for(25, CELL), 498.0);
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
}
