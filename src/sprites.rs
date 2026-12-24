//! The bodies of the six monsters. Each is the left half of 18 x 14 pixels; the right half mirrors it.

use crate::config::Kind;

/// The width of a monster in its own pixels. constant: the size the bodies are drawn in.
pub const WIDE: usize = 18;
/// The height of a monster in its own pixels. constant: the size the bodies are drawn in.
pub const HIGH: usize = 14;

/// What the eyes look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eyes {
    /// Yellow with a slit.
    Slit,
    /// A light in a dark hole.
    Hollow,
    /// Behind dark glasses.
    Glasses,
    /// Red lamps.
    Lamps,
    /// White with a pupil.
    Ball,
}

/// One monster. Rectangles are column, row, width and height in its own pixels.
#[derive(Debug)]
pub struct Body {
    /// The left half: `#` the colour, `+` lighter, `-` darker, `x` a hole.
    pub half: [&'static str; HIGH],
    /// What the eyes look like.
    pub eyes: Eyes,
    /// Where they are.
    pub eye_places: &'static [[f32; 4]],
    /// Where the mouth is: column, row and width.
    pub mouth: Option<[f32; 3]>,
}

const DRAGON: Body = Body {
    half: [
        "#........",
        "##.....#.",
        ".##...###",
        "..#######",
        "..#######",
        ".########",
        "#########",
        ".########",
        "..#######",
        "...####x#",
        "...######",
        "....#####",
        ".....####",
        "......###",
    ],
    eyes: Eyes::Slit,
    eye_places: &[[3.0, 5.0, 4.0, 2.0], [11.0, 5.0, 4.0, 2.0]],
    mouth: Some([5.0, 10.0, 8.0]),
};

const SKULL: Body = Body {
    half: [
        "...######",
        "..#######",
        ".########",
        "#########",
        "#########",
        "#########",
        "#########",
        "#########",
        ".#######x",
        "..######x",
        "...######",
        "...#x#x#x",
        "...#x#x#x",
        "....#x#x#",
    ],
    eyes: Eyes::Hollow,
    eye_places: &[[2.0, 4.0, 5.0, 4.0], [11.0, 4.0, 5.0, 4.0]],
    mouth: None,
};

const SHADES: Body = Body {
    half: [
        "....-----",
        "...------",
        "..-------",
        "..--+++++",
        "..-++++++",
        "..xxxxxxx",
        "..+xxxxxx",
        "..+++++++",
        "...++++++",
        "...++++++",
        "....+++++",
        "..###--xx",
        ".####--#x",
        "#####--#x",
    ],
    eyes: Eyes::Glasses,
    eye_places: &[[3.0, 5.0, 5.0, 2.0], [10.0, 5.0, 5.0, 2.0]],
    mouth: Some([7.0, 9.0, 4.0]),
};

const SQUID: Body = Body {
    half: [
        ".....####",
        "...######",
        "..#######",
        ".########",
        ".########",
        ".########",
        "..#######",
        "...######",
        ".#.#.##.#",
        "#..#.#..#",
        "#.#..#.#.",
        ".#.#..#.#",
        ".#..#.#..",
        "..#..#..#",
    ],
    eyes: Eyes::Lamps,
    eye_places: &[
        [3.0, 4.0, 2.0, 2.0],
        [6.0, 2.0, 2.0, 2.0],
        [6.0, 5.0, 2.0, 2.0],
        [10.0, 2.0, 2.0, 2.0],
        [10.0, 5.0, 2.0, 2.0],
        [13.0, 4.0, 2.0, 2.0],
    ],
    mouth: None,
};

const FANG: Body = Body {
    half: [
        ".........",
        "#.....#..",
        "##....##.",
        "###...###",
        "####.####",
        "#########",
        "#########",
        "#########",
        ".########",
        "..#.#####",
        ".....####",
        "......###",
        ".......##",
        ".........",
    ],
    eyes: Eyes::Ball,
    eye_places: &[[6.0, 5.0, 2.0, 2.0], [10.0, 5.0, 2.0, 2.0]],
    mouth: Some([6.0, 8.0, 6.0]),
};

const SLIME: Body = Body {
    half: [
        ".........",
        ".....####",
        "...######",
        "..#######",
        ".########",
        ".########",
        "#########",
        "#########",
        "#########",
        "#########",
        "#########",
        "#########",
        "##.###.##",
        "#...#...#",
    ],
    eyes: Eyes::Ball,
    eye_places: &[[4.0, 4.0, 4.0, 4.0], [11.0, 5.0, 3.0, 3.0]],
    mouth: Some([5.0, 9.0, 8.0]),
};

/// The body of a monster.
#[must_use]
pub const fn body(kind: Kind) -> &'static Body {
    match kind {
        Kind::Dragon => &DRAGON,
        Kind::Skull => &SKULL,
        Kind::Shades => &SHADES,
        Kind::Squid => &SQUID,
        Kind::Fang => &FANG,
        Kind::Slime => &SLIME,
    }
}

impl Body {
    /// What is at a place of the whole body; `.` is nothing.
    #[must_use]
    pub fn at(&self, column: usize, row: usize) -> char {
        let column = if column < WIDE / 2 {
            column
        } else {
            (WIDE - 1).saturating_sub(column)
        };
        let line = self.half.get(row).map(|line| line.as_bytes());
        line.and_then(|line| line.get(column))
            .map_or('.', |byte| char::from(*byte))
    }

    /// Every pixel of the body: column, row and what is there.
    pub fn pixels(&self) -> impl Iterator<Item = (usize, usize, char)> + '_ {
        (0..HIGH)
            .flat_map(move |row| (0..WIDE).map(move |column| (column, row, self.at(column, row))))
            .filter(|(_, _, what)| *what != '.')
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::OneOf;

    #[test]
    fn every_body_is_whole_and_mirrored() {
        for (name, kind) in Kind::ALL {
            let body = body(*kind);
            for (column, row, what) in body.pixels() {
                assert!("#+-x".contains(what), "{name}");
                assert_eq!(body.at(WIDE - 1 - column, row), what, "{name}");
            }
            assert!(body.pixels().count() > 100, "{name}");
            assert!(
                body.half.iter().all(|line| line.len() == WIDE / 2),
                "{name}"
            );
        }
    }
}
