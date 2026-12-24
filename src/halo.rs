//! The dark halo behind a letter: its picture spread softly. It is worked out once, when the letter is drawn; doing it
//! on the graphics chip for every pixel of every frame took 40 ms at 5120 x 2880.

use crate::units::{measure, whole};

/// How far a halo reaches past its letter, as a part of the height of a cell. constant: the look of the halo.
const REACH: f32 = 0.17;
/// How soon it gets dark towards the letter. constant: the look of the halo.
const DEPTH: f32 = 8.0;

/// How many pixels a halo reaches past its letter in cells of this height.
#[must_use]
pub fn reach(cell_height: u32) -> u32 {
    whole(measure(cell_height as usize) * REACH).max(2)
}

/// The halo of a letter, of which `cover` holds one byte for each pixel. It is `reach` pixels larger on every side.
#[must_use]
pub fn halo(cover: &[u8], width: u32, reach: u32) -> Vec<u8> {
    let (width, reach) = (width.max(1) as usize, reach as usize);
    let bell = bell(reach);
    let wide = width + 2 * reach;
    let rows = cover.len().div_ceil(width);
    let mut across = vec![0.0_f32; wide * rows];
    for (row, line) in cover.chunks(width).zip(across.chunks_mut(wide)) {
        for (column, value) in row.iter().enumerate().filter(|(_, value)| **value > 0) {
            for (sum, part) in line.iter_mut().skip(column).zip(&bell) {
                *sum += f32::from(*value) / 255.0 * part;
            }
        }
    }
    let mut spread = vec![0.0_f32; wide * (rows + 2 * reach)];
    for (row, line) in across.chunks(wide).enumerate() {
        for (target, part) in spread.chunks_mut(wide).skip(row).zip(&bell) {
            for (sum, value) in target.iter_mut().zip(line) {
                *sum += value * part;
            }
        }
    }
    let dark = |sum: f32| whole((1.0 - (-DEPTH * sum).exp()) * 255.0);
    spread
        .into_iter()
        .map(|sum| u8::try_from(dark(sum)).unwrap_or(u8::MAX))
        .collect()
}

/// The parts of a pixel that go to its neighbours, from `reach` before it to `reach` after it; together they are 1.
fn bell(reach: usize) -> Vec<f32> {
    let middle = measure(reach);
    let soft = (middle * 0.374).max(0.5); // constant: next to nothing is left where the halo ends
    let part = |place: usize| (-((measure(place) - middle) / soft).powi(2) / 2.0).exp();
    let sum: f32 = (0..=2 * reach).map(part).sum();
    (0..=2 * reach).map(|place| part(place) / sum).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reaches_further_in_larger_cells_and_never_less_than_two() {
        assert_eq!([4, 20, 34, 100].map(reach), [2, 3, 6, 17]);
    }

    #[test]
    fn it_is_dark_at_the_letter_and_nothing_where_it_ends() {
        // A stroke of 3 x 9 pixels.
        let halo = halo(&[255; 27], 3, 6);
        assert_eq!(halo.len(), 15 * 21);
        let row: Vec<u8> = halo[10 * 15..11 * 15].to_vec();
        assert!(row[7] > 240, "{row:?}");
        assert!(
            row[4] > 100 && row[4] < row[5] && row[5] < row[6],
            "{row:?}"
        );
        assert!(row[0] < 12, "{row:?}");
        let mirrored: Vec<u8> = row.iter().rev().copied().collect();
        assert!(
            row.iter()
                .zip(&mirrored)
                .all(|(one, other)| one.abs_diff(*other) <= 1)
        );
    }

    #[test]
    fn an_empty_picture_has_an_empty_halo() {
        assert!(halo(&[0; 20], 4, 2).iter().all(|value| *value == 0));
    }
}
