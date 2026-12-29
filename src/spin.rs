//! What stands beside the drum: the round buttons of the one that the operator calls for, arrow up, "spin me" and arrow
//! down on its left and on its right, and the bar of help of every drum. Where they stand, what the bar says, and what a
//! point hits. It knows no drum and no window.
//!
//! An arrow turns the drum one picture. The words are a label: a click on them does nothing, and closes nothing.

use crate::front::{BETWEEN, broken, width};
use crate::units::{floor, measure};

/// The words between the two arrows.
pub const WORDS: &str = "spin me";
/// How wide the round button of an arrow is, in points. constant: the look of the clickable sample 5, as all that
/// follows.
const ARROW: f32 = 44.0;
/// How far the arrows stay from the picture, as a share of its height.
const BESIDE: f32 = 0.09; // constant: see `ARROW`
/// How far an arrow stays from the words, in heights of a letter.
const FROM_WORDS: f32 = 0.6; // constant: see `ARROW`
/// What the bar says of a drum that nothing holds.
pub const HELP: &str = "Spin: wheel, ↑ ↓ or the arrows · Return or a click: take · Right click: the menu · ⌘ + ⌘ −: size · ⌘ [ ⌘ ] ⌘ G: see-through · Esc: leave";
/// What it says with an outline in the middle.
pub const EMPTY: &str = "An empty place. Return or a click makes a new terminal here.";
/// What it says with the card of the phone in the middle.
pub const PHONE: &str =
    "The phone. Spin: wheel, ↑ ↓ or the arrows · Right click: the menu · Esc: leave";
/// What it says while Cmd holds the drum.
pub const HELD: &str = "Let go of ⌘ to take the middle one. Esc: change nothing.";
/// How far the ground of the bar stays from the foot of the screen, in heights of a letter.
const FOOT: f32 = 2.5; // constant: clear of the picture in the middle at every size of the drum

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

/// The screen that this stands on, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct On {
    /// Its width and height.
    pub size: [f32; 2],
    /// The width and height of a letter.
    pub cell: [f32; 2],
    /// How many pixels a point has.
    pub scale: f32,
}

/// The arrows on the left and on the right of a picture. Where the screen has no room beside the picture they stand at
/// its edge.
#[must_use]
pub fn arrows(picture: Picture, on: On) -> [Arrows; 2] {
    let (middle, [wide, high]) = (picture.middle, picture.size);
    let (cell, across) = (on.cell, on.size[0]);
    let side = (ARROW * on.scale).round();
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

/// The bar of help, or what Draken says in its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar<'a> {
    /// What it says.
    pub says: &'a str,
    /// The picture in the middle, which it leaves free.
    pub beside: Picture,
}

impl Bar<'_> {
    /// Its lines, and the left, top, width and height of its ground: at the foot of the screen, or at its head when the
    /// picture in the middle is down there.
    #[must_use]
    pub fn stands(&self, on: On) -> (Vec<String>, [f32; 4]) {
        let [cell_wide, cell_high] = on.cell;
        let [across, down] = on.size;
        // A cell is free on either side of the letters, and as much beside the ground.
        let most = floor(across / cell_wide.max(1.0)).saturating_sub(4);
        let rows = parted(self.says, most);
        let long = rows.iter().map(|row| width(row)).max().unwrap_or(0);
        let wide = measure(long + 2) * cell_wide;
        let high = measure(rows.len() + 1) * cell_high;
        let foot = down - FOOT * cell_high - high;
        let (middle, tall) = (self.beside.middle[1], self.beside.size[1] / 2.0);
        let is_free = |top: f32| top >= middle + tall || top + high <= middle - tall;
        let head = FOOT * cell_high;
        let top = if !is_free(foot) && is_free(head) {
            head
        } else {
            foot
        };
        let left = ((across - wide) / 2.0).round();
        (rows, [left, top.round(), wide, high])
    }
}

/// A text in lines of at most so many letters, broken between its parts, and a part that is longer than a line between
/// its words.
fn parted(text: &str, most: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    for part in text.split(BETWEEN) {
        match rows.last_mut() {
            Some(row) if width(row) + width(BETWEEN) + width(part) <= most => {
                row.push_str(BETWEEN);
                row.push_str(part);
            }
            Some(_) | None => rows.extend(broken(part, most)),
        }
    }
    rows
}

/// What a point hits: an arrow or the words of either side, or nothing. An arrow is as round as its button.
#[must_use]
pub fn hit(both: &[Arrows; 2], [x, y]: [f32; 2]) -> Option<Hit> {
    let is_in = |[left, top, wide, high]: [f32; 4]| {
        x >= left && x < left + wide && y >= top && y < top + high
    };
    let is_on = |[left, top, wide, high]: [f32; 4]| {
        let away = [x - left - wide / 2.0, y - top - high / 2.0];
        away[0].hypot(away[1]) < wide / 2.0
    };
    both.iter().find_map(|one| {
        if is_on(one.up) {
            Some(Hit::Arrow(Spin::Up))
        } else if is_on(one.down) {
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

    /// A screen of 2000 by 1000 points with two pixels each.
    const ON: On = On {
        size: [4_000.0, 2_000.0],
        cell: [18.0, 36.0],
        scale: 2.0,
    };

    /// A picture of this width and height, with its middle in the middle of that screen.
    const fn picture(size: [f32; 2]) -> Picture {
        Picture {
            middle: [2_000.0, 1_000.0],
            size,
        }
    }

    #[test]
    fn they_stand_on_both_sides_of_the_picture_with_the_words_between_the_arrows() {
        let [left, right] = arrows(picture([1_400.0, 800.0]), ON);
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
    fn they_are_44_points_at_every_size_and_stand_at_the_edges_where_there_is_no_room() {
        for high in [270.0, 720.0, 1_404.0, 2_286.0] {
            let [left, right] = arrows(picture([high * 1.75, high]), ON);
            for [x, _, wide, tall] in [left.up, left.down, right.up, right.down] {
                assert_eq!((wide, tall), (88.0, 88.0), "{high}");
                assert!(x >= 0.0 && x + wide <= 4_000.0, "{high}");
            }
        }
        let [left, right] = arrows(picture([4_000.0, 2_286.0]), ON);
        assert_eq!((left.words[0], right.words[0]), (0.0, 3_874.0));
    }

    #[test]
    fn an_arrow_turns_one_picture_its_way_on_either_side_and_nothing_else_is_hit() {
        let both = arrows(picture([1_400.0, 800.0]), ON);
        for (point, wanted) in [
            ([1_165.0, 916.0], Some(Hit::Arrow(Spin::Up))),
            ([1_165.0, 1_084.0], Some(Hit::Arrow(Spin::Down))),
            ([2_835.0, 916.0], Some(Hit::Arrow(Spin::Up))),
            ([2_835.0, 1_084.0], Some(Hit::Arrow(Spin::Down))),
            ([1_122.0, 916.0], Some(Hit::Arrow(Spin::Up))), // the left end of the round
            ([1_165.0, 1_000.0], Some(Hit::Words)),
            ([2_835.0, 1_000.0], Some(Hit::Words)),
            ([1_123.0, 874.0], None),   // the corner of the square around it
            ([1_207.0, 1_126.0], None), // and another one
            ([1_101.0, 1_000.0], None), // one pixel left of the words
            ([1_165.0, 1_018.0], None), // one pixel below them
            ([1_165.0, 960.0], None),   // one pixel below the arrow up
            ([1_120.0, 916.0], None),   // one pixel left of it
            ([2_000.0, 1_000.0], None), // the picture
        ] {
            assert_eq!(hit(&both, point), wanted, "{point:?}");
        }
        assert_eq!((Spin::Up.by(), Spin::Down.by()), (-1, 1));
    }

    #[test]
    fn the_bar_has_one_line_on_a_wide_screen_and_two_on_a_narrow_one_with_no_part_broken() {
        let bar = Bar {
            says: HELP,
            beside: picture([1_260.0, 720.0]),
        };
        let (rows, place) = bar.stands(ON);
        assert_eq!(rows, [HELP]);
        // 136 letters and one free on either side, and half a line above and below.
        assert_eq!(width(HELP), 136);
        assert_eq!(place, [758.0, 1_838.0, 2_484.0, 72.0]);
        let narrow = On {
            size: [2_000.0, 2_000.0],
            ..ON
        };
        let (rows, [left, top, wide, high]) = bar.stands(narrow);
        assert_eq!(
            rows,
            [
                "Spin: wheel, ↑ ↓ or the arrows · Return or a click: take · Right click: the menu · ⌘ + ⌘ −: size",
                "⌘ [ ⌘ ] ⌘ G: see-through · Esc: leave",
            ]
        );
        assert!(left >= 0.0 && left + wide <= 2_000.0);
        assert_eq!((top, high), (1_802.0, 108.0), "it grows upwards");
        // A part that is longer than a line is broken between its words, and nothing is lost.
        for most in 20..140 {
            for text in [HELP, EMPTY, HELD] {
                let rows = parted(text, most);
                assert!(
                    rows.iter().all(|row| width(row) <= most),
                    "{most}: {rows:?}"
                );
                let letters = |text: &str| text.replace([' ', '·'], "");
                assert_eq!(letters(&rows.concat()), letters(text), "{most}");
            }
        }
    }

    #[test]
    fn the_bar_leaves_the_picture_in_the_middle_free_at_every_size_and_wherever_that_is() {
        // The sizes of the drum, from 0.135 of the screen to 0.702, and the middle from the head to the foot.
        for part in [0.135, 0.36, 0.5, 0.702] {
            for middle in [0.2, 0.35, 0.5, 0.65, 0.8, 0.9] {
                let high = part * 2_000.0;
                let beside = Picture {
                    middle: [2_000.0, middle * 2_000.0],
                    size: [high * 1.75, high],
                };
                let (_, [_, top, _, tall]) = Bar { says: HELP, beside }.stands(ON);
                let [from, to] = [-0.5, 0.5].map(|half| middle * 2_000.0 + half * high);
                assert!(top >= to || top + tall <= from, "{part} {middle}: {top}");
                assert!(top >= 0.0 && top + tall <= 2_000.0);
            }
        }
        // In the middle of the screen it is at the foot at every size.
        let (_, place) = Bar {
            says: HELD,
            beside: picture([2_457.0, 1_404.0]),
        }
        .stands(ON);
        assert_eq!(place[1], 1_838.0);
    }
}
