//! Lines and blocks that must meet from cell to cell. A font leaves gaps between rows, so Draken draws these itself.

use crate::units::{floor, measure, whole};

/// The arms of U+2500 to U+257F: left, right, up, down; 1 light, 2 heavy, 3 double, 0 none.
/// A dash count follows where the line is broken; arcs and diagonals are drawn apart.
#[rustfmt::skip]
const ARMS: [&str; 128] = [
    "1100", "2200", "0011", "0022", "11003", "22003", "00113", "00223", "11004", "22004", "00114", "00224",
    "0101", "0201", "0102", "0202", "1001", "2001", "1002", "2002", "0110", "0210", "0120", "0220",
    "1010", "2010", "1020", "2020", "0111", "0211", "0121", "0112", "0122", "0221", "0212", "0222",
    "1011", "2011", "1021", "1012", "1022", "2021", "2012", "2022", "1101", "2101", "1201", "2201",
    "1102", "2102", "1202", "2202", "1110", "2110", "1210", "2210", "1120", "2120", "1220", "2220",
    "1111", "2111", "1211", "2211", "1121", "1112", "1122", "2121", "1221", "2112", "1212", "2221",
    "2212", "2122", "1222", "2222", "11002", "22002", "00112", "00222", "3300", "0033", "0301", "0103",
    "0303", "3001", "1003", "3003", "0310", "0130", "0330", "3010", "1030", "3030", "0311", "0133",
    "0333", "3011", "1033", "3033", "3301", "1103", "3303", "3310", "1130", "3330", "3311", "1133",
    "3333", "arc", "arc", "arc", "arc", "/", "\\", "x", "1000", "0010", "0100", "0001",
    "2000", "0020", "0200", "0002", "1200", "0012", "2100", "0021",
];

/// A picture of one letter: how much of each pixel is covered, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    /// Its width in pixels.
    pub width: usize,
    /// Its height in pixels.
    pub height: usize,
    /// How much of each pixel is covered, 255 for all of it.
    pub cover: Vec<u8>,
}

impl Mask {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            cover: vec![0; width * height],
        }
    }

    fn fill(&mut self, across: std::ops::Range<usize>, down: std::ops::Range<usize>, value: u8) {
        for row in self
            .cover
            .chunks_mut(self.width.max(1))
            .take(down.end)
            .skip(down.start)
        {
            for pixel in row.iter_mut().take(across.end).skip(across.start) {
                *pixel = (*pixel).max(value);
            }
        }
    }

    /// Covers each pixel by what `cover` says of its middle, from 0 to 1.
    fn shade(&mut self, cover: impl Fn(f32, f32) -> f32) {
        for (y, row) in self.cover.chunks_mut(self.width.max(1)).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let share = cover(measure(x) + 0.5, measure(y) + 0.5).clamp(0.0, 1.0);
                *pixel = (*pixel).max(u8::try_from(whole(share * 255.0)).unwrap_or(u8::MAX));
            }
        }
    }
}

/// The picture of a line or block letter that fills its cell, or `None` for a letter the font draws.
#[must_use]
pub fn draw(char: char, width: usize, height: usize) -> Option<Mask> {
    let code = u32::from(char);
    let mut mask = Mask::new(width, height);
    match code {
        0x2500..=0x257f => line(&mut mask, usize::try_from(code - 0x2500).ok()?),
        0x2580..=0x259f => block(&mut mask, code - 0x2580),
        _ => return None,
    }
    Some(mask)
}

/// The thickness of a light line in a cell this high.
fn light(height: usize) -> usize {
    (height / 16).max(1)
}

fn line(mask: &mut Mask, index: usize) {
    let Some(arms) = ARMS.get(index) else { return };
    match *arms {
        "arc" => arc(mask, index),
        "/" => diagonal(mask, &[true]),
        "\\" => diagonal(mask, &[false]),
        "x" => diagonal(mask, &[true, false]),
        straight => {
            let mut digits = straight.bytes().map(|digit| usize::from(digit - b'0'));
            let mut next = || digits.next().unwrap_or(0);
            let (left, right, up, down) = (next(), next(), next(), next());
            let dashes = next();
            for (weight, side) in [
                (left, Side::Left),
                (right, Side::Right),
                (up, Side::Up),
                (down, Side::Down),
            ] {
                arm(mask, side, weight, (up.max(down), left.max(right)));
            }
            if dashes > 0 {
                cut(mask, dashes, up + down > 0);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Up,
    Down,
}

/// Draws one arm from its side to just past the middle, so that corners close. `across` is how heavy the arms that
/// cross it are: those of the columns, then those of the rows.
fn arm(mask: &mut Mask, side: Side, weight: usize, across: (usize, usize)) {
    if weight == 0 {
        return;
    }
    let thin = light(mask.height);
    let upright = matches!(side, Side::Up | Side::Down);
    let (long, wide) = if upright {
        (mask.height, mask.width)
    } else {
        (mask.width, mask.height)
    };
    let crossing = if upright { across.1 } else { across.0 };
    let reach = match crossing {
        3 => thin * 3 / 2 + thin % 2,
        2 => thin,
        _ => thin.div_ceil(2),
    };
    let (middle, center) = (long / 2, wide / 2);
    let along = match side {
        Side::Left | Side::Up => 0..(middle + reach).min(long),
        Side::Right | Side::Down => middle.saturating_sub(reach)..long,
    };
    let mut strip = |from: usize, thick: usize| {
        let across = from..(from + thick).min(wide);
        if upright {
            mask.fill(across, along.clone(), 255)
        } else {
            mask.fill(along.clone(), across, 255)
        }
    };
    match weight {
        3 => {
            strip(center.saturating_sub(thin + thin.div_ceil(2)), thin);
            strip(center + thin / 2 + thin % 2, thin);
        }
        2 => strip(center.saturating_sub(thin), thin * 2),
        _ => strip(center.saturating_sub(thin / 2), thin),
    }
}

/// Cuts gaps into a line so that it has so many dashes.
fn cut(mask: &mut Mask, dashes: usize, upright: bool) {
    let (width, long) = (
        mask.width.max(1),
        if upright { mask.height } else { mask.width },
    );
    let part = measure(long) / measure(dashes);
    for (place, pixel) in mask.cover.iter_mut().enumerate() {
        let along = measure(if upright {
            place / width
        } else {
            place % width
        }) + 0.5;
        if (along / part).fract() > 0.68 {
            *pixel = 0;
        }
    }
}

/// The rounded corners U+256D to U+2570.
fn arc(mask: &mut Mask, index: usize) {
    let thin = measure(light(mask.height));
    let (width, height) = (measure(mask.width), measure(mask.height));
    // The straight arms are drawn on whole pixels from the middle; the arc runs through the same middles.
    let middle = |long: usize| measure(long / 2 - light(mask.height) / 2) + thin / 2.0;
    let (x, y) = (middle(mask.width), middle(mask.height));
    let (right, down) = (matches!(index, 109 | 112), matches!(index, 109 | 110));
    let radius = (if right { width - x } else { x }).min(if down { height - y } else { y });
    let (toward_x, toward_y) = (
        if right { 1.0 } else { -1.0 },
        if down { 1.0 } else { -1.0 },
    );
    let (round_x, round_y) = (x + toward_x * radius, y + toward_y * radius);
    mask.shade(|px, py| {
        let (past_x, past_y) = ((px - round_x) * toward_x, (py - round_y) * toward_y);
        let away = match (past_x > 0.0, past_y > 0.0) {
            (true, true) => return 0.0,
            (true, false) => (py - y).abs(),
            (false, true) => (px - x).abs(),
            (false, false) => ((px - round_x).hypot(py - round_y) - radius).abs(),
        };
        thin / 2.0 + 0.5 - away
    });
}

fn diagonal(mask: &mut Mask, rising: &[bool]) {
    let thin = measure(light(mask.height));
    let (width, height) = (measure(mask.width), measure(mask.height));
    let long = width.hypot(height);
    for up in rising {
        mask.shade(|x, y| {
            let y = if *up { height - y } else { y };
            thin / 2.0 + 0.5 - (x * height - y * width).abs() / long
        });
    }
}

/// U+2580 to U+259F: halves, eighths, shades and quarters.
fn block(mask: &mut Mask, index: u32) {
    let (width, height) = (mask.width, mask.height);
    let eighth = |long: usize, count: u32| floor(measure(long) * count as f32 / 8.0 + 0.5);
    match index {
        0 => mask.fill(0..width, 0..eighth(height, 4), 255),
        1..=8 => mask.fill(0..width, eighth(height, 8 - index)..height, 255),
        9..=15 => mask.fill(0..eighth(width, 16 - index), 0..height, 255),
        16 => mask.fill(eighth(width, 4)..width, 0..height, 255),
        17..=19 => mask.fill(
            0..width,
            0..height,
            [64, 128, 191]
                .get(floor(index as f32) - 17)
                .copied()
                .unwrap_or(0),
        ),
        20 => mask.fill(0..width, 0..eighth(height, 1), 255),
        21 => mask.fill(eighth(width, 7)..width, 0..height, 255),
        _ => {
            // Which quarters are full: upper left 1, upper right 2, lower left 4, lower right 8.
            const QUARTERS: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];
            let full = QUARTERS.get(floor(index as f32) - 22).copied().unwrap_or(0);
            let (x, y) = (eighth(width, 4), eighth(height, 4));
            for (bit, across, down) in [
                (1, 0..x, 0..y),
                (2, x..width, 0..y),
                (4, 0..x, y..height),
                (8, x..width, y..height),
            ] {
                if full & bit != 0 {
                    mask.fill(across, down, 255);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 18;
    const H: usize = 36;

    fn mask(char: char) -> Mask {
        draw(char, W, H).unwrap()
    }

    fn covered(mask: &Mask, x: usize, y: usize) -> bool {
        mask.cover[y * mask.width + x] > 127
    }

    /// Which sides of the cell the letter reaches: left, right, up, down.
    fn sides(char: char) -> [bool; 4] {
        let mask = mask(char);
        [
            (0..H).any(|y| covered(&mask, 0, y)),
            (0..H).any(|y| covered(&mask, W - 1, y)),
            (0..W).any(|x| covered(&mask, x, 0)),
            (0..W).any(|x| covered(&mask, x, H - 1)),
        ]
    }

    #[test]
    fn lines_reach_the_sides_they_should_and_no_other() {
        for (char, wanted) in [
            ('─', [true, true, false, false]),
            ('│', [false, false, true, true]),
            ('┌', [false, true, false, true]),
            ('┘', [true, false, true, false]),
            ('├', [false, true, true, true]),
            ('┼', [true, true, true, true]),
            ('╔', [false, true, false, true]),
            ('╬', [true, true, true, true]),
            ('╭', [false, true, false, true]),
            ('╮', [true, false, false, true]),
            ('╯', [true, false, true, false]),
            ('╰', [false, true, true, false]),
            ('╴', [true, false, false, false]),
            ('╷', [false, false, false, true]),
        ] {
            assert_eq!(sides(char), wanted, "{char}");
        }
    }

    #[test]
    fn a_corner_meets_the_line_next_to_it() {
        let rows =
            |mask: &Mask, x: usize| (0..H).filter(|y| covered(mask, x, *y)).collect::<Vec<_>>();
        let columns =
            |mask: &Mask, y: usize| (0..W).filter(|x| covered(mask, *x, y)).collect::<Vec<_>>();
        for corner in ['┌', '╭', '└', '╰'] {
            assert_eq!(rows(&mask(corner), W - 1), rows(&mask('─'), 0), "{corner}");
        }
        for corner in ['┌', '╭', '┐', '╮'] {
            assert_eq!(
                columns(&mask(corner), H - 1),
                columns(&mask('│'), 0),
                "{corner}"
            );
        }
        assert_eq!(rows(&mask('╔'), W - 1), rows(&mask('═'), 0));
        assert_eq!(rows(&mask('┏'), W - 1), rows(&mask('━'), 0));
    }

    #[test]
    fn blocks_fill_what_they_should() {
        let count = |char| {
            mask(char)
                .cover
                .iter()
                .filter(|cover| **cover == 255)
                .count()
        };
        assert_eq!(count('█'), W * H);
        assert_eq!(count('▀'), W * H / 2);
        assert_eq!(count('▄'), W * H / 2);
        assert_eq!(count('▌'), W * H / 2);
        assert_eq!(count('▖'), W * H / 4);
        assert_eq!(count('▟'), W * H * 3 / 4);
        assert!(covered(&mask('▎'), 0, 0) && !covered(&mask('▎'), W / 2, 0));
        assert!(mask('▒').cover.iter().all(|cover| *cover == 128));
        assert!(covered(&mask('▝'), W - 1, 0) && !covered(&mask('▝'), 0, 0));
    }

    #[test]
    fn a_dashed_line_has_gaps() {
        let dashed = mask('┄');
        let row = (0..H).find(|y| covered(&dashed, 0, *y)).unwrap();
        let gaps = (1..W)
            .filter(|x| covered(&dashed, x - 1, row) && !covered(&dashed, *x, row))
            .count();
        assert_eq!(gaps, 3);
    }

    #[test]
    fn every_line_and_block_is_drawn_at_any_size() {
        for code in 0x2500..=0x259f {
            let char = char::from_u32(code).unwrap();
            for (width, height) in [(1, 1), (5, 9), (18, 36), (87, 173)] {
                let mask = draw(char, width, height).unwrap();
                assert_eq!(mask.cover.len(), width * height);
                assert!(
                    width < 5 || mask.cover.iter().any(|cover| *cover > 0),
                    "{char} {width}"
                );
            }
        }
        assert_eq!(draw('a', W, H), None);
    }
}
