//! The arrows beside the drum that the operator calls for: arrow up, "spin me" and arrow down, on its left and on its
//! right. Where they stand, and what a point hits. It knows no drum and no window.
//!
//! An arrow turns the drum one picture. The words are a label: a click on them does nothing, and closes nothing.

use crate::front::width;
use crate::units::measure;

/// The words between the two arrows.
pub const WORDS: &str = "spin me";
/// How large an arrow is, as a share of the height of a picture. constant: the look of the clickable sample 4, as all
/// that follows.
const ARROW: f32 = 0.11;
/// How far the arrows stay from the picture, as a share of its height.
const BESIDE: f32 = 0.09; // constant: see `ARROW`
/// How far an arrow stays from the words, in heights of a letter.
const FROM_WORDS: f32 = 0.6; // constant: see `ARROW`
/// How many lines an arrow is drawn with.
pub const LINES: u8 = 12; // constant: see `ARROW`

/// Which way an arrow turns the drum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spin {
    /// To the picture above.
    Up,
    /// To the picture below.
    Down,
}

impl Spin {
    /// So many pictures further down.
    #[must_use]
    pub const fn by(self) -> i32 {
        match self {
            Self::Up => -1,
            Self::Down => 1,
        }
    }
}

/// What a point beside the drum hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// An arrow.
    Arrow(Spin),
    /// The words between the arrows.
    Words,
}

/// The arrows on one side of the drum, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrows {
    /// The left, top, width and height of the arrow up.
    pub up: [f32; 4],
    /// The left, top, width and height of the words.
    pub words: [f32; 4],
    /// The left, top, width and height of the arrow down.
    pub down: [f32; 4],
}

/// The picture the arrows stand beside, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    /// Its middle on the screen.
    pub middle: [f32; 2],
    /// Its width and height.
    pub size: [f32; 2],
}

/// The arrows on the left and on the right of a picture, on a screen of this width, with words in letters of this cell.
/// All in pixels. Where the screen has no room beside the picture they stand at its edge.
#[must_use]
pub fn arrows(picture: Picture, cell: [f32; 2], across: f32) -> [Arrows; 2] {
    let (middle, [wide, high]) = (picture.middle, picture.size);
    let side = (ARROW * high).round();
    let words = measure(width(WORDS)) * cell[0];
    let column = side.max(words);
    let far = wide / 2.0 + BESIDE * high + column / 2.0;
    let least = column / 2.0;
    let most = (across - column / 2.0).max(least);
    let at = |x: f32| {
        let x = x.clamp(least, most);
        let top = (middle[1] - cell[1] / 2.0).round();
        let apart = (FROM_WORDS * cell[1]).round();
        let left = (x - side / 2.0).round();
        Arrows {
            up: [left, top - apart - side, side, side],
            words: [(x - words / 2.0).round(), top, words, cell[1]],
            down: [left, top + cell[1] + apart, side, side],
        }
    };
    [at(middle[0] - far), at(middle[0] + far)]
}

/// The lines an arrow is drawn with in its place, from the top: each a left, top, width and height.
pub fn lines([left, top, wide, high]: [f32; 4], spin: Spin) -> impl Iterator<Item = [f32; 4]> {
    let count = f32::from(LINES);
    (0..LINES).map(move |line| {
        let row = f32::from(line);
        let part = match spin {
            Spin::Up => (row + 1.0) / count,
            Spin::Down => (count - row) / count,
        };
        let long = wide * part;
        [
            left + (wide - long) / 2.0,
            top + high * row / count,
            long,
            high / count,
        ]
    })
}

/// What a point hits: an arrow or the words of either side, or nothing.
#[must_use]
pub fn hit(both: &[Arrows; 2], [x, y]: [f32; 2]) -> Option<Hit> {
    let is_in = |[left, top, wide, high]: [f32; 4]| {
        x >= left && x < left + wide && y >= top && y < top + high
    };
    both.iter().find_map(|one| {
        if is_in(one.up) {
            Some(Hit::Arrow(Spin::Up))
        } else if is_in(one.down) {
            Some(Hit::Arrow(Spin::Down))
        } else if is_in(one.words) {
            Some(Hit::Words)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: [f32; 2] = [18.0, 36.0];

    /// A picture of this width and height, with its middle in the middle of a screen of 4000 by 2000.
    const fn picture(size: [f32; 2]) -> Picture {
        Picture {
            middle: [2_000.0, 1_000.0],
            size,
        }
    }

    #[test]
    fn they_stand_on_both_sides_of_the_picture_with_the_words_between_the_arrows() {
        let [left, right] = arrows(picture([1_400.0, 800.0]), CELL, 4_000.0);
        assert_eq!(
            left,
            Arrows {
                up: [1_121.0, 872.0, 88.0, 88.0],
                words: [1_102.0, 982.0, 126.0, 36.0],
                down: [1_121.0, 1_040.0, 88.0, 88.0],
            }
        );
        assert_eq!(
            right,
            Arrows {
                up: [2_791.0, 872.0, 88.0, 88.0],
                words: [2_772.0, 982.0, 126.0, 36.0],
                down: [2_791.0, 1_040.0, 88.0, 88.0],
            }
        );
    }

    #[test]
    fn a_picture_as_wide_as_the_screen_has_them_at_its_edges() {
        let [left, right] = arrows(picture([4_000.0, 2_286.0]), CELL, 4_000.0);
        assert_eq!((left.up[0], left.up[2]), (0.0, 251.0));
        assert_eq!((right.up[0], right.up[2]), (3_749.0, 251.0));
        for one in [left, right] {
            for [x, _, wide, _] in [one.up, one.down] {
                assert!(x >= 0.0 && x + wide <= 4_000.0);
            }
        }
    }

    #[test]
    fn an_arrow_turns_one_picture_its_way_on_either_side_and_nothing_else_is_hit() {
        let both = arrows(picture([1_400.0, 800.0]), CELL, 4_000.0);
        for (point, wanted) in [
            ([1_165.0, 900.0], Some(Hit::Arrow(Spin::Up))),
            ([1_165.0, 1_100.0], Some(Hit::Arrow(Spin::Down))),
            ([2_835.0, 900.0], Some(Hit::Arrow(Spin::Up))),
            ([2_835.0, 1_100.0], Some(Hit::Arrow(Spin::Down))),
            ([1_165.0, 1_000.0], Some(Hit::Words)),
            ([2_835.0, 1_000.0], Some(Hit::Words)),
            ([1_101.0, 1_000.0], None), // one pixel left of the words
            ([1_165.0, 1_018.0], None), // one pixel below them
            ([1_165.0, 960.0], None),   // one pixel below the arrow up
            ([1_120.0, 900.0], None),   // one pixel left of it
            ([2_000.0, 1_000.0], None), // the picture
        ] {
            assert_eq!(hit(&both, point), wanted, "{point:?}");
        }
        assert_eq!((Spin::Up.by(), Spin::Down.by()), (-1, 1));
    }

    #[test]
    fn an_arrow_up_is_narrow_at_its_top_and_an_arrow_down_at_its_bottom() {
        let place = [100.0, 200.0, 120.0, 120.0];
        let up: Vec<[f32; 4]> = lines(place, Spin::Up).collect();
        let down: Vec<[f32; 4]> = lines(place, Spin::Down).collect();
        assert_eq!((up.len(), down.len()), (12, 12));
        assert_eq!(up[0], [155.0, 200.0, 10.0, 10.0]);
        assert_eq!(up[11], [100.0, 310.0, 120.0, 10.0]);
        assert_eq!(down[0], [100.0, 200.0, 120.0, 10.0]);
        assert_eq!(down[11], [155.0, 310.0, 10.0, 10.0]);
    }
}
