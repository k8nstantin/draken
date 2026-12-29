//! An outline of the called drum: a frame of broken lines over a dark ground that lets through what is behind it, and
//! nothing in it.

use crate::frame::{Paint, Quad};
use crate::theme::Colour;
use crate::units::{floor, measure};

/// The grey of the broken lines. constant: the look of an outline in the clickable sample 5.
pub(super) const GREY: Colour = Colour::hex(0x93_a5_b8);
/// The ground under them, and how much of 255 it is solid. constant: see `GREY`.
pub(super) const GROUND: (Colour, u8) = (Colour::hex(0x06_0a_12), 89);
/// How long a stroke of a broken line is and how wide the gap after it, in widths of the line. constant: see `GREY`.
const BROKEN: [f32; 2] = [3.0, 2.0];
/// The shortest stroke and gap, in pixels. constant: a thin line of a far picture is still seen as broken.
const SHORTEST: [f32; 2] = [8.0, 6.0];

/// The strokes of one side: from `from` over `long` pixels, each so long with such a gap after it. The strokes are
/// spread so that the side begins and ends with a whole one.
fn strokes(long: f32, [stroke, gap]: [f32; 2]) -> Vec<[f32; 2]> {
    if long <= stroke {
        return vec![[0.0, long.max(0.0)]];
    }
    let count = floor((long + gap) / (stroke + gap)).max(2);
    let between = (long - measure(count) * stroke) / measure(count - 1);
    let starts = (0..count).map(|one| measure(one) * (stroke + between));
    starts.map(|at| [at.round(), stroke.round()]).collect()
}

/// A broken line along the four sides of a place, inside of them: left, top, width and height in pixels, and how
/// wide the line is.
pub(super) fn broken(place: [f32; 4], thin: f32) -> Vec<[f32; 4]> {
    let [x, y, wide, high] = place;
    let stroke = (BROKEN[0] * thin).max(SHORTEST[0]);
    let gap = (BROKEN[1] * thin).max(SHORTEST[1]);
    let mut sides = Vec::new();
    for [at, long] in strokes(wide, [stroke, gap]) {
        sides.push([x + at, y, long, thin]);
        sides.push([x + at, y + high - thin, long, thin]);
    }
    for [at, long] in strokes(high, [stroke, gap]) {
        sides.push([x, y + at, thin, long]);
        sides.push([x + wide - thin, y + at, thin, long]);
    }
    sides
}

/// The frame of an outline, as solid as every frame.
pub(super) fn frame(place: [f32; 4], thin: f32, quads: &mut Vec<Quad>) {
    let sides = broken(place, thin).into_iter();
    quads.extend(sides.map(|side| Quad::plain(side, GREY, 255, Paint::Always)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: [f32; 4] = [100.0, 50.0, 640.0, 360.0];

    #[test]
    fn the_frame_is_broken_and_each_side_begins_and_ends_with_a_stroke() {
        let sides = broken(PLACE, 3.0);
        let top = sides
            .iter()
            .filter(|side| side[1] == 50.0 && side[3] == 3.0);
        let top: Vec<[f32; 4]> = top.copied().collect();
        assert!(top.len() > 20, "{}", top.len());
        assert_eq!(top[0][0], 100.0, "it begins at the corner");
        let last = top[top.len() - 1];
        assert_eq!(last[0] + last[2], 740.0, "and ends at the other one");
        // Between two strokes there is a gap, and no stroke lies on another.
        for pair in top.windows(2) {
            let gap = pair[1][0] - (pair[0][0] + pair[0][2]);
            assert!((5.0..=8.0).contains(&gap), "{gap}");
        }
    }

    #[test]
    fn every_stroke_lies_inside_the_place() {
        for thin in [1.0, 2.0, 3.0, 6.0] {
            for side in broken(PLACE, thin) {
                let [x, y, wide, high] = side;
                assert!(x >= 100.0 && x + wide <= 740.0, "{side:?}");
                assert!(y >= 50.0 && y + high <= 410.0, "{side:?}");
            }
        }
    }

    #[test]
    fn a_place_too_small_for_two_strokes_has_a_whole_line() {
        assert_eq!(strokes(6.0, [8.0, 6.0]), [[0.0, 6.0]]);
        assert_eq!(strokes(-1.0, [8.0, 6.0]), [[0.0, 0.0]]);
        let sides = broken([0.0, 0.0, 6.0, 6.0], 1.0);
        assert_eq!(sides.len(), 4);
    }

    #[test]
    fn the_frame_is_drawn_in_the_grey_of_the_sample_and_solid() {
        let mut quads = Vec::new();
        frame(PLACE, 3.0, &mut quads);
        assert_eq!(quads.len(), broken(PLACE, 3.0).len());
        assert_eq!(quads[0].ink, [0x93, 0xa5, 0xb8, 255]);
        assert_eq!(quads[0].place, [100.0, 50.0, 9.0, 3.0]);
        assert_eq!(GROUND.1, 89, "35 of 100, as the sample has it");
    }
}
