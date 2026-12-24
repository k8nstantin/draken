//! Which part of a window a place takes hold of, and what becomes of the window when that part is pulled.

use crate::layout::Layout;

/// The smallest a window gets, in points. constant: below this nothing can be read.
pub const LEAST: [f64; 2] = [240.0, 120.0];

/// The most of a side that one of its ends takes. constant: the middle of a small window can be held too.
const SHARE: f32 = 0.25;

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

/// What the mouse holds of a window: an edge, a corner, or with neither end of both sides all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pull {
    /// The left or the right edge.
    pub across: End,
    /// The top or the bottom edge.
    pub down: End,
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

/// What a place of the window in pixels takes hold of, when an edge is taken from so many points on. The top edge is
/// taken below the strip, which has its own way to move the window.
#[must_use]
pub fn pull_at(layout: &Layout, [x, y]: [f32; 2], edge_points: f32) -> Pull {
    let [width, height] = layout.window;
    let (strip, edge) = (layout.strip(), edge_points * layout.scale);
    Pull {
        across: end_at(x, width, edge),
        down: end_at(y - strip, height - strip, edge),
    }
}

fn end_at(at: f32, long: f32, edge: f32) -> End {
    let edge = edge.min(long * SHARE);
    if at < edge {
        End::First
    } else if at >= long - edge {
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
    fn a_place_near_an_edge_takes_that_edge() {
        let layout = Layout {
            window: [800.0, 528.0],
            scale: 1.0,
        };
        let at = |x, y| {
            let Pull { across, down } = pull_at(&layout, [x, y], 40.0);
            (across, down)
        };
        // The strip is 28 points high, so 500 are left below it.
        assert_eq!(at(39.0, 67.0), (First, First));
        assert_eq!(at(40.0, 68.0), (Neither, Neither));
        assert_eq!(at(400.0, 67.0), (Neither, First));
        assert_eq!(at(39.0, 300.0), (First, Neither));
        assert_eq!(at(759.0, 487.0), (Neither, Neither));
        assert_eq!(at(760.0, 488.0), (Last, Last));
        assert_eq!(at(760.0, 67.0), (Last, First));
        assert_eq!(at(39.0, 488.0), (First, Last));
        let fine = Layout {
            window: [1_600.0, 1_056.0],
            scale: 2.0,
        };
        assert_eq!(pull_at(&fine, [79.0, 300.0], 40.0).across, First);
        assert_eq!(pull_at(&fine, [80.0, 300.0], 40.0).across, Neither);
    }

    #[test]
    fn the_middle_of_the_smallest_window_can_be_held() {
        let layout = Layout {
            window: [240.0, 120.0],
            scale: 1.0,
        };
        let at = |x, y| pull_at(&layout, [x, y], 200.0);
        assert_eq!(at(120.0, 74.0), Pull::WHOLE);
        // A quarter of 240 and of the 92 below the strip.
        assert_eq!(
            (at(59.0, 74.0).across, at(60.0, 74.0).across),
            (First, Neither)
        );
        assert_eq!(
            (at(120.0, 50.0).down, at(120.0, 51.0).down),
            (First, Neither)
        );
        let none = |x| pull_at(&layout, [x, 74.0], 0.0);
        assert_eq!((none(0.0), none(239.0)), (Pull::WHOLE, Pull::WHOLE));
    }
}
