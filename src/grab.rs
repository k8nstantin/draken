//! Which part of a window a place takes hold of, and what becomes of the window when that part is pulled.

/// The smallest a window gets, in points. constant: below this nothing can be read.
pub const LEAST: [f64; 2] = [240.0, 120.0];

/// How far a corner reaches along both sides, in widths of the edge. constant: easy to hit, and most of each side is left.
const CORNER: f32 = 2.0;

/// Which end of a side is pulled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The left one, or the top.
    First,
    /// None of them.
    Neither,
    /// The right one, or the bottom.
    Last,
}

/// What the mouse holds of a window: a side, a corner, or with neither end of both sides all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pull {
    /// The left or the right side.
    pub across: End,
    /// The top or the bottom side.
    pub down: End,
}

/// How splits stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Side by side, from left to right.
    Across,
    /// One above the other, from the top down.
    Down,
}

/// A line between two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    /// Its place among those that run as it does, counted from the left or from the top.
    pub place: usize,
    /// How the splits stand that it lies between.
    pub run: Run,
}

/// What the mouse can pull where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Near {
    /// A side or a corner of the window.
    Side(Pull),
    /// A line between two splits.
    Line(Line),
}

/// Where a window is and how large, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    /// Its left top on the screens of the Mac.
    pub place: [f64; 2],
    /// Its width and height.
    pub size: [f64; 2],
}

impl Pull {
    /// All of the window: it moves.
    pub const WHOLE: Self = Self {
        across: End::Neither,
        down: End::Neither,
    };

    /// What becomes of the window when the mouse has gone so far. The end that is not pulled stays where it is, also
    /// when the window would get smaller than `least` and does not.
    #[must_use]
    pub fn moves(self, from: Outline, by: [f64; 2], least: [f64; 2]) -> Outline {
        let Outline {
            place: [left, top],
            size: [width, height],
        } = from;
        if self == Self::WHOLE {
            return Outline {
                place: [left + by[0], top + by[1]],
                size: from.size,
            };
        }
        let (left, width) = self.across.moves([left, width], by[0], least[0]);
        let (top, height) = self.down.moves([top, height], by[1], least[1]);
        Outline {
            place: [left, top],
            size: [width, height],
        }
    }
}

impl End {
    /// Where a side begins and how long it is when this end of it has gone so far.
    const fn moves(self, [start, long]: [f64; 2], by: f64, least: f64) -> (f64, f64) {
        match self {
            Self::First => {
                let new = (long - by).max(least);
                (start + long - new, new)
            }
            Self::Neither => (start, long),
            Self::Last => (start, (long + by).max(least)),
        }
    }
}

/// Which side or corner a place on the edge of a window takes, all in pixels; `None` inside of the edge. Near a corner
/// both sides are taken.
#[must_use]
pub fn edge_at([width, height]: [f32; 2], edge: f32, [x, y]: [f32; 2]) -> Option<Pull> {
    let sides = |reach: f32| (end_at(x, width, reach), end_at(y, height, reach));
    if sides(edge) == (End::Neither, End::Neither) {
        return None;
    }
    // What is on one side takes the other one from further away.
    let (across, down) = sides(edge * CORNER);
    let (on_across, on_down) = sides(edge);
    Some(Pull {
        across: if on_down == End::Neither {
            on_across
        } else {
            across
        },
        down: if on_across == End::Neither {
            on_down
        } else {
            down
        },
    })
}

fn end_at(at: f32, long: f32, reach: f32) -> End {
    if at < reach {
        End::First
    } else if at >= long - reach {
        End::Last
    } else {
        End::Neither
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use End::{First, Last, Neither};

    const FROM: Outline = Outline {
        place: [300.0, 200.0],
        size: [800.0, 500.0],
    };

    fn moves(across: End, down: End, by: [f64; 2]) -> ([f64; 2], [f64; 2]) {
        let Outline { place, size } = Pull { across, down }.moves(FROM, by, LEAST);
        (place, size)
    }

    #[test]
    fn a_window_held_in_the_middle_moves_and_keeps_its_size() {
        assert_eq!(
            moves(Neither, Neither, [50.0, 30.0]),
            ([350.0, 230.0], [800.0, 500.0])
        );
        assert_eq!(
            moves(Neither, Neither, [-900.0, -700.0]),
            ([-600.0, -500.0], [800.0, 500.0]),
            "onto a screen left of the first one"
        );
    }

    #[test]
    fn the_edge_that_is_held_follows_and_the_other_one_stays() {
        let by = [50.0, 30.0];
        let rows = [
            (First, First, [350.0, 230.0], [750.0, 470.0]),
            (Neither, First, [300.0, 230.0], [800.0, 470.0]),
            (Last, First, [300.0, 230.0], [850.0, 470.0]),
            (First, Neither, [350.0, 200.0], [750.0, 500.0]),
            (Last, Neither, [300.0, 200.0], [850.0, 500.0]),
            (First, Last, [350.0, 200.0], [750.0, 530.0]),
            (Neither, Last, [300.0, 200.0], [800.0, 530.0]),
            (Last, Last, [300.0, 200.0], [850.0, 530.0]),
        ];
        for (across, down, place, size) in rows {
            assert_eq!(
                moves(across, down, by),
                (place, size),
                "{across:?} {down:?}"
            );
        }
        assert_eq!(
            moves(First, First, [-50.0, -30.0]),
            ([250.0, 170.0], [850.0, 530.0])
        );
    }

    #[test]
    fn a_window_stays_as_large_as_the_smallest_and_its_other_edge_where_it_is() {
        assert_eq!(
            moves(First, First, [2_000.0, 2_000.0]),
            ([860.0, 580.0], [240.0, 120.0])
        );
        assert_eq!(
            moves(Last, Last, [-2_000.0, -2_000.0]),
            ([300.0, 200.0], [240.0, 120.0])
        );
    }

    #[test]
    fn a_place_on_the_edge_takes_that_side_and_near_a_corner_both() {
        let at = |x, y| edge_at([800.0, 500.0], 16.0, [x, y]).map(|pull| (pull.across, pull.down));
        for (x, y, wanted) in [
            (400.0, 0.0, (Neither, First)),
            (400.0, 15.0, (Neither, First)),
            (400.0, 484.0, (Neither, Last)),
            (0.0, 250.0, (First, Neither)),
            (15.0, 250.0, (First, Neither)),
            (784.0, 250.0, (Last, Neither)),
            // A corner reaches 32 along both sides.
            (31.0, 0.0, (First, First)),
            (32.0, 0.0, (Neither, First)),
            (0.0, 31.0, (First, First)),
            (0.0, 32.0, (First, Neither)),
            (768.0, 3.0, (Last, First)),
            (767.0, 3.0, (Neither, First)),
            (3.0, 468.0, (First, Last)),
            (799.0, 499.0, (Last, Last)),
            // Glass that bulges shows places beyond the border.
            (-9.0, -9.0, (First, First)),
            (809.0, 250.0, (Last, Neither)),
        ] {
            assert_eq!(at(x, y), Some(wanted), "{x} {y}");
        }
        for (x, y) in [(16.0, 16.0), (783.0, 483.0), (400.0, 250.0)] {
            assert_eq!(at(x, y), None, "{x} {y}");
        }
    }

    #[test]
    fn a_window_without_an_edge_is_taken_nowhere() {
        for at in [[0.0, 0.0], [799.0, 499.0], [400.0, 0.0]] {
            assert_eq!(edge_at([800.0, 500.0], 0.0, at), None, "{at:?}");
        }
    }
}
