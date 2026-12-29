//! Where the menu and its side lists stand, how high their lines are and which of them show, as plain numbers. It is
//! worked out once, when the menu opens: from then on neither moves.

use crate::units::{floor, measure};

/// The height of a line in points. constant: the look of the menu, as of all measures below.
const LINE: f32 = 30.0;
/// The least height of a line in points: Draken's own letters are clear of those of the next line. constant: see `LINE`.
const LEAST: f32 = 16.0;
/// The room of the thin line between two groups, in points.
const SEAM: f32 = 12.0; // constant: see `LINE`
/// The room between the lines and the edge, in points.
pub const EDGE: f32 = 5.0; // constant: see `LINE`

/// What a sheet is drawn with, and what it stands in.
#[derive(Debug, Clone, Copy)]
pub struct Ground {
    /// The window without its edge: left, top, width and height in pixels.
    pub inside: [f32; 4],
    /// Where the strip at the top ends, which stays free where there is room.
    pub strip: f32,
    /// How many pixels a point has.
    pub scale: f32,
    /// A cell of Draken's own letters in pixels.
    pub cell: [f32; 2],
    /// The colour of its lines and letters.
    pub ink: crate::theme::Colour,
}

/// A sheet of this size at a place, moved so that all of it is inside the edge of the window, and below the strip if it
/// can be.
#[must_use]
pub fn held([x, y]: [f32; 2], [wide, high]: [f32; 2], ground: Ground) -> [f32; 4] {
    let [left, top, most_wide, most_high] = ground.inside;
    let hold =
        |at: f32, long: f32, [from, room]: [f32; 2]| at.min(from + room - long).max(from).round();
    [
        hold(x, wide, [left, most_wide]),
        hold(y.max(ground.strip), high, [top, most_high]),
        wide,
        high,
    ]
}

/// The lines of the menu or of a side list, by their count alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rows {
    /// How many there are.
    pub count: usize,
    /// How many of them, at the top, stay in their place while the others are turned.
    pub fixed: usize,
    /// After so many lines a thin line ends a group.
    pub seams: Vec<usize>,
}

/// The lines of a list that show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The first of the lines that are turned, after those that stay in their place.
    pub first: usize,
    /// How many of them show.
    pub count: usize,
    /// Whether more are above them.
    pub above: bool,
    /// Whether more are below them.
    pub below: bool,
}

/// A list in the room it has, turned so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnedList {
    /// How many lines the list has.
    pub count: usize,
    /// How many of them, at its top, stay in their place while it is turned.
    pub fixed: usize,
    /// For how many lines there is room.
    pub room: usize,
    /// By how many lines it is turned.
    pub turned: usize,
}

impl TurnedList {
    /// How far the list can be turned.
    #[must_use]
    pub const fn most(self) -> usize {
        let window = if self.room > self.fixed {
            self.room - self.fixed
        } else {
            1
        };
        (self.count.saturating_sub(self.fixed)).saturating_sub(window)
    }

    /// Which lines show. The first `fixed` always show, and are not counted here. A list that has room shows all, and
    /// one that is turned too far stops at its last line.
    #[must_use]
    pub fn shown(self) -> Shown {
        let most = self.most();
        let turned = self.turned.min(most);
        let window = self.room.saturating_sub(self.fixed).max(1);
        Shown {
            first: self.fixed + turned,
            count: window.min(self.count.saturating_sub(self.fixed)),
            above: turned > 0,
            below: turned < most,
        }
    }

    /// How far it is turned after so many lines more; above zero is on to its end. It stops at its first and at its
    /// last line.
    #[must_use]
    pub fn further(self, by: isize) -> usize {
        let most = self.most();
        self.turned.min(most).saturating_add_signed(by).min(most)
    }

    /// How far it is turned when it is turned as little as it takes for one of its lines to show.
    #[must_use]
    pub fn to_show(self, line: usize) -> usize {
        let now = self.shown();
        if line < self.fixed {
            now.first - self.fixed
        } else if line < now.first {
            line - self.fixed
        } else if line >= now.first + now.count {
            line + 1 - now.count - self.fixed
        } else {
            now.first - self.fixed
        }
    }
}

/// The lines that show, each with its top, counted from the top of their sheet in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// Which line stands where.
    pub lines: Vec<(usize, f32)>,
    /// Where the room of each thin line begins.
    pub seams: Vec<f32>,
    /// The strip in which an arrow head says that more lines are above: its top and its height.
    pub above: Option<[f32; 2]>,
    /// The same for more lines below.
    pub below: Option<[f32; 2]>,
    /// How high the sheet is.
    pub high: f32,
}

/// Where a side list stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lists {
    /// Right of the menu.
    Beside,
    /// In the place of the menu: the window is too narrow for both.
    InPlace,
}

/// Where the menu stands.
#[derive(Debug, Clone, Copy)]
pub struct Stand {
    /// What it stands in.
    pub ground: Ground,
    /// Left, top, width and height of the menu.
    pub place: [f32; 4],
    /// Where its side lists stand.
    pub lists: Lists,
    /// How wide it is with the room it keeps for a list beside it.
    taken: f32,
    /// How high its lines are, of what they are where there is room: 1 at most.
    share: f32,
}

impl Stand {
    /// The menu opens at the mouse: right of it, and as much further left as the widest side list takes; below it, or
    /// above it where there is no room. In a low window its lines come closer together.
    #[must_use]
    pub fn new(at: [f32; 2], ground: Ground, rows: &Rows, [wide, list]: [f32; 2]) -> Self {
        let [left, top, most_wide, most_high] = ground.inside;
        let lines = LINE * measure(rows.count) + SEAM * measure(rows.seams.len());
        let share = (most_high / ground.scale - 2.0 * EDGE) / lines;
        let (lists, taken) = if wide + list <= most_wide {
            (Lists::Beside, wide + list)
        } else {
            (Lists::InPlace, wide)
        };
        let mut stand = Self {
            ground,
            place: [left, top, wide.min(most_wide), most_high],
            lists,
            taken,
            share: share.clamp(LEAST / LINE, 1.0),
        };
        let high = stand.laid(rows, 0).high;
        let y = if at[1] + high > top + most_high {
            at[1] - high
        } else {
            at[1]
        };
        let x = at[0].min(left + most_wide - taken);
        stand.place = held([x, y], [stand.place[2], high], ground);
        stand
    }

    /// Whether it and its lists still have their place in a window that has another size.
    #[must_use]
    pub fn holds_in(&self, [left, top, wide, high]: [f32; 4]) -> bool {
        let [own_left, own_top, _, own_high] = self.ground.inside;
        [own_left, own_top] == [left, top]
            && self.place[0] + self.taken <= left + wide
            && own_high <= high
    }

    /// The height of a line in pixels.
    #[must_use]
    pub fn line(&self) -> f32 {
        LINE * self.share * self.ground.scale
    }

    /// The height of the room of a thin line in pixels.
    #[must_use]
    pub fn seam(&self) -> f32 {
        SEAM * self.share * self.ground.scale
    }

    fn edge(&self) -> f32 {
        EDGE * self.ground.scale
    }

    /// How high they are together.
    fn high_of(&self, all: Counted) -> f32 {
        self.line() * measure(all.lines) + self.seam() * measure(all.seams)
    }

    /// A list in the room it has here, turned so far. Where the window has no room for the lines that stay in their
    /// place and one more, all of them are turned.
    #[must_use]
    pub fn turned(&self, rows: &Rows, turned: usize) -> TurnedList {
        // No rounding may take the last line of a list that has room for it exactly.
        let free = self.ground.inside[3] - 2.0 * self.edge() + 0.01;
        let count = rows.count;
        let whole = Counted {
            lines: count,
            seams: rows.seams.iter().filter(|seam| **seam < count).count(),
        };
        let list = |fixed, room| TurnedList {
            count,
            fixed,
            room,
            turned,
        };
        if self.high_of(whole) <= free {
            return list(rows.fixed.min(count), count);
        }
        let above = rows.seams.iter().filter(|seam| **seam <= rows.fixed);
        let kept = self.high_of(Counted {
            lines: rows.fixed,
            seams: above.count(),
        });
        let (fixed, free) = if kept + self.line() <= free {
            (rows.fixed, free - kept)
        } else {
            (0, free)
        };
        // As many as have room wherever the list is turned to, so that their count stays while it is.
        let mut room = floor(free / self.line()).max(1);
        while room > 1 && self.high_of(turned_part(rows, list(fixed, fixed + room))) > free {
            room -= 1;
        }
        list(fixed, fixed + room)
    }

    /// The lines that show of a list that is turned so far. One with more lines than there is room for is as high as
    /// the window.
    #[must_use]
    pub fn laid(&self, rows: &Rows, turned: usize) -> Laid {
        let list = self.turned(rows, turned);
        let now = list.shown();
        let mut laid = Laid {
            lines: Vec::new(),
            seams: Vec::new(),
            above: now.above.then(|| [0.0, self.edge()]),
            below: None,
            high: self.ground.inside[3],
        };
        let mut y = self.edge();
        for at in (0..list.fixed).chain(now.first..now.first + now.count) {
            // The first one that is turned stands under the thin line of those that stay, wherever it is from.
            let after = if at == now.first { list.fixed } else { at };
            if after > 0 && rows.seams.contains(&after) {
                if at == now.first && now.above {
                    laid.above = Some([y, self.seam()]);
                } else {
                    laid.seams.push(y);
                }
                y += self.seam();
            }
            laid.lines.push((at, y));
            y += self.line();
        }
        if now.below {
            laid.below = Some([laid.high - self.edge(), self.edge()]);
        }
        if list.most() == 0 {
            // Said so, that no rounding makes it higher than the window.
            laid.high = laid.high.min(y + self.edge());
        }
        laid
    }

    /// Where a side list of this size stands whose line begins at this height: right of the menu, or in its place.
    #[must_use]
    pub fn list(&self, line: f32, size: [f32; 2]) -> [f32; 4] {
        let [left, top, wide, _] = self.place;
        let at = match self.lists {
            Lists::Beside => [left + wide, line - self.edge()],
            Lists::InPlace => [left, top],
        };
        held(at, size, self.ground)
    }
}

/// Lines, and the thin lines between them.
#[derive(Debug, Clone, Copy)]
struct Counted {
    lines: usize,
    seams: usize,
}

/// The part of a list that is turned, with as many thin lines as lie between so many of its lines at most.
fn turned_part(rows: &Rows, list: TurnedList) -> Counted {
    let lines = list.room - list.fixed;
    let turned = rows.seams.iter().filter(|seam| **seam > list.fixed);
    let between = |first: &usize| {
        let all = rows.seams.iter();
        all.filter(|seam| **seam >= *first && **seam < *first + lines - 1)
            .count()
    };
    Counted {
        lines,
        seams: turned.map(between).max().unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Colour;

    /// A window of so many points, without its edge, with room for a menu of 200 points and lists of 320.
    fn stand(at: [f32; 2], [wide, high]: [f32; 2]) -> Stand {
        let ground = Ground {
            inside: [16.0, 16.0, wide, high],
            strip: 44.0,
            scale: 1.0,
            cell: [8.0, 16.0],
            ink: Colour::WHITE,
        };
        let rows = Rows {
            count: 15,
            fixed: 0,
            seams: vec![4, 7, 9, 10, 14],
        };
        Stand::new(at, ground, &rows, [200.0, 320.0])
    }

    #[test]
    fn lists_stand_beside_the_menu_from_the_width_on_that_both_need() {
        assert_eq!(stand([20.0, 50.0], [520.0, 900.0]).lists, Lists::Beside);
        assert_eq!(stand([20.0, 50.0], [519.0, 900.0]).lists, Lists::InPlace);
        // At the right edge the menu makes room for the list, and without one beside it for itself alone.
        let place = |wide| stand([wide, 100.0], [wide, 900.0]).place;
        assert_eq!(place(800.0), [16.0 + 280.0, 100.0, 200.0, 520.0]);
        assert_eq!(place(400.0), [16.0 + 200.0, 100.0, 200.0, 520.0]);
    }

    #[test]
    fn a_place_holds_in_a_larger_window_and_in_a_narrower_one_that_still_has_room() {
        let one = stand([100.0, 100.0], [1_000.0, 600.0]);
        for (inside, holds) in [
            ([16.0, 16.0, 1_000.0, 600.0], true),
            ([16.0, 16.0, 1_400.0, 900.0], true),
            ([16.0, 16.0, 604.0, 600.0], true),
            ([16.0, 16.0, 603.0, 600.0], false),
            ([16.0, 16.0, 1_000.0, 599.0], false),
            ([32.0, 32.0, 1_000.0, 600.0], false),
        ] {
            assert_eq!(one.holds_in(inside), holds, "{inside:?}");
        }
    }

    #[test]
    fn where_the_kept_lines_leave_no_room_for_another_all_of_them_are_turned() {
        // 88 points: 78 for lines of 16. The four directions and what leads back take 86 with a thin line.
        let low = stand([20.0, 20.0], [300.0, 88.0]);
        let split = Rows {
            count: 8,
            fixed: 5,
            seams: vec![1, 5, 6],
        };
        let mut seen = std::collections::BTreeSet::new();
        for turned in 0..8 {
            let laid = low.laid(&split, turned);
            seen.extend(laid.lines.iter().map(|(at, _)| *at));
            let (_, last) = laid.lines[laid.lines.len() - 1];
            assert!(last + 16.0 <= 83.1, "{turned}: {laid:?}");
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            [0, 1, 2, 3, 4, 5, 6, 7]
        );
    }

    #[test]
    fn a_list_that_has_room_shows_all_and_one_that_has_not_is_turned_between_its_ends() {
        // Twenty days under the folder, in a room for ten lines: the folder and the nine newest.
        let list = |turned| TurnedList {
            count: 21,
            fixed: 1,
            room: 10,
            turned,
        };
        let all = Shown {
            first: 1,
            count: 9,
            above: false,
            below: true,
        };
        assert_eq!(list(0).shown(), all);
        assert_eq!(list(0).further(1), 1, "a line at a time");
        let middle = Shown {
            first: 6,
            count: 9,
            above: true,
            below: true,
        };
        assert_eq!(list(5).shown(), middle);
        // It stops at its last line, and at its first.
        assert_eq!(list(5).further(100), 11);
        assert_eq!(list(11).further(1), 11);
        let end = Shown {
            first: 12,
            count: 9,
            above: true,
            below: false,
        };
        assert_eq!(list(11).shown(), end);
        assert_eq!(list(99).shown(), end, "turned too far");
        assert_eq!(list(11).further(-100), 0);
        assert_eq!(list(0).further(-1), 0);
    }

    #[test]
    fn thirty_colours_in_a_room_for_ten_are_turned_and_a_list_that_has_room_is_not() {
        // The first ten, and the last ten at its end.
        let of = |count, fixed, room| {
            move |turned| TurnedList {
                count,
                fixed,
                room,
                turned,
            }
        };
        let thirty = of(30, 0, 10);
        let shows = |turned| {
            let now = thirty(turned).shown();
            (now.first, now.count, now.above, now.below)
        };
        assert_eq!(shows(0), (0, 10, false, true));
        assert_eq!(shows(7), (7, 10, true, true));
        assert_eq!(shows(20), (20, 10, true, false));
        assert_eq!(thirty(18).further(5), 20);
        // A list that has room is not turned at all.
        let whole = Shown {
            first: 0,
            count: 6,
            above: false,
            below: false,
        };
        assert_eq!(of(6, 0, 10)(0).shown(), whole);
        assert_eq!(of(6, 0, 10)(3).shown(), whole);
        assert_eq!(of(6, 0, 10)(0).further(1), 0);
        // A list that was shortened while it was turned to its end stops at its new last line.
        assert_eq!(of(15, 1, 10)(11).shown().first, 6);
        // A room for one line still shows one.
        assert_eq!(of(5, 1, 1)(0).shown().count, 1);
        assert_eq!(of(0, 0, 10)(0).shown().count, 0);
    }
}
