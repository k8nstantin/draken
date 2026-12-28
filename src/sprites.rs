//! The body of the monster, the octopus. It is the left half of 18 x 14 pixels; the right half mirrors it.

/// The width of the monster in its own pixels. constant: the size the body is drawn in.
pub const WIDE: usize = 18;
/// The height of the monster in its own pixels. constant: the size the body is drawn in.
pub const HIGH: usize = 14;

/// The monster. Rectangles are column, row, width and height in its own pixels.
#[derive(Debug)]
pub struct Body {
    /// The left half: `#` is a pixel of it.
    pub half: [&'static str; HIGH],
    /// Where its eyes are: red lamps.
    pub eye_places: &'static [[f32; 4]],
}

/// Many red eyes, many arms.
pub const BODY: Body = Body {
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
    eye_places: &[
        [3.0, 4.0, 2.0, 2.0],
        [6.0, 2.0, 2.0, 2.0],
        [6.0, 5.0, 2.0, 2.0],
        [10.0, 2.0, 2.0, 2.0],
        [10.0, 5.0, 2.0, 2.0],
        [13.0, 4.0, 2.0, 2.0],
    ],
};

impl Body {
    /// Whether a place of the whole body is a pixel of it.
    #[must_use]
    pub fn at(&self, column: usize, row: usize) -> bool {
        let column = if column < WIDE / 2 {
            column
        } else {
            (WIDE - 1).saturating_sub(column)
        };
        let line = self.half.get(row).map(|line| line.as_bytes());
        line.and_then(|line| line.get(column)) == Some(&b'#')
    }

    /// Every pixel of the body: column and row.
    pub fn pixels(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        (0..HIGH)
            .flat_map(|row| (0..WIDE).map(move |column| (column, row)))
            .filter(|(column, row)| self.at(*column, *row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_body_is_whole_and_mirrored() {
        for (column, row) in BODY.pixels() {
            assert!(BODY.at(WIDE - 1 - column, row));
        }
        assert!(BODY.pixels().count() > 100);
        assert!(BODY.half.iter().all(|line| line.len() == WIDE / 2));
        let known = |line: &&str| line.bytes().all(|byte| b"#.".contains(&byte));
        assert!(BODY.half.iter().all(known));
    }
}
