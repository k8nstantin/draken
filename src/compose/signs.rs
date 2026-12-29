//! The small signs of a sheet, each cut into strips a pixel across: an arrow head, a check mark and a dot, and a ground
//! with round corners.

use crate::cluster::Toward;
use crate::units::{floor, measure};

/// The corner of a check mark, and its two ends, in parts of its place: it goes down to the corner, and up from it.
const CORNER: [f32; 2] = [0.38, 0.85]; // constant: the shape of the mark
/// Where a check mark begins, in parts of its place.
const BEGINS: [f32; 2] = [0.06, 0.52]; // constant: see `CORNER`
/// Where a check mark ends, in parts of its place.
const ENDS: [f32; 2] = [0.94, 0.14]; // constant: see `CORNER`
/// How thick the line of a check mark is, in parts of its place.
const THICK: f32 = 0.2; // constant: see `CORNER`

/// How many strips of a pixel a length has: one at least.
fn strips(long: f32) -> usize {
    floor(long.round()).max(1)
}

/// The middle of each of so many strips, from -1 at one end to 1 at the other.
fn across(count: usize) -> impl Fn(usize) -> f32 {
    move |at| (2.0 * measure(at) + 1.0) / measure(count) - 1.0
}

/// An arrow head that fills a place and points one way: its strips, the longest in the middle.
pub(super) fn head([left, top, wide, high]: [f32; 4], toward: Toward) -> Vec<[f32; 4]> {
    let lies = matches!(toward, Toward::Left | Toward::Right);
    let (count, long) = if lies {
        (strips(high), wide)
    } else {
        (strips(wide), high)
    };
    let (thick, all) = (if lies { high } else { wide }, 0..count);
    let each = thick / measure(count);
    let strip = |at: usize| {
        let length = long * (1.0 - across(count)(at).abs());
        let from = measure(at) * each;
        match toward {
            Toward::Right => [left, top + from, length, each],
            Toward::Left => [left + wide - length, top + from, length, each],
            Toward::Down => [left + from, top, each, length],
            Toward::Up => [left + from, top + high - length, each, length],
        }
    };
    all.map(strip).collect()
}

/// A round dot that fills a place: its strips from the top down.
pub(super) fn dot([left, top, wide, high]: [f32; 4]) -> Vec<[f32; 4]> {
    let count = strips(high);
    let each = high / measure(count);
    let strip = |at: usize| {
        let away = across(count)(at);
        let length = wide * (1.0 - away * away).max(0.0).sqrt();
        let y = top + measure(at) * each;
        [left + (wide - length) / 2.0, y, length, each]
    };
    (0..count).map(strip).collect()
}

/// The round corners of a ground, in pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Corner {
    /// How far from the edges a corner begins.
    pub(super) round: f32,
    /// How high the strips are that it is made of.
    pub(super) strip: f32,
}

impl Corner {
    /// One as smooth as it can be.
    pub(super) const fn fine(round: f32) -> Self {
        Self { round, strip: 1.0 }
    }
}

/// A ground with round corners: one piece for its middle, and strips above and below that. A corner is never larger than
/// half of the place.
pub(super) fn rounded(place: [f32; 4], corner: Corner) -> Vec<[f32; 4]> {
    let [left, top, wide, high] = place;
    let round = corner.round.min(wide / 2.0).min(high / 2.0).max(0.0);
    let count = floor((round / corner.strip.max(1.0)).round());
    let each = round / measure(count.max(1));
    let mut all = vec![[left, top + round, wide, high - 2.0 * round]];
    for at in 0..count {
        let from = measure(at) * each;
        let away = round - from - each / 2.0;
        let aside = round - (round * round - away * away).max(0.0).sqrt();
        for y in [top + from, top + high - from - each] {
            all.push([left + aside, y, wide - 2.0 * aside, each]);
        }
    }
    all
}

/// A check mark in a place: its strips from the left, each a pixel wide.
pub(super) fn mark([left, top, wide, high]: [f32; 4]) -> Vec<[f32; 4]> {
    let count = strips(wide);
    let each = wide / measure(count);
    let thick = (high * THICK).max(1.0);
    let strip = |at: usize| {
        let x = (measure(at) + 0.5) / measure(count);
        let (from, to) = if x < CORNER[0] {
            (BEGINS, CORNER)
        } else {
            (CORNER, ENDS)
        };
        if !(BEGINS[0]..=ENDS[0]).contains(&x) {
            return None;
        }
        let part = (x - from[0]) / (to[0] - from[0]);
        let y = from[1] + (to[1] - from[1]) * part;
        let above = (top + y * high - thick / 2.0).max(top);
        let below = (above + thick).min(top + high);
        Some([left + measure(at) * each, above, each, below - above])
    };
    (0..count).filter_map(strip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: [f32; 4] = [100.0, 40.0, 8.0, 16.0];

    fn assert_inside(all: &[[f32; 4]], [left, top, wide, high]: [f32; 4]) {
        for [x, y, long, thick] in all {
            assert!(*x >= left - 0.01 && *y >= top - 0.01, "{all:?}");
            assert!(x + long <= left + wide + 0.01, "{all:?}");
            assert!(y + thick <= top + high + 0.01, "{all:?}");
            assert!(*long >= 0.0 && *thick > 0.0, "{all:?}");
        }
    }

    fn area(all: &[[f32; 4]]) -> f32 {
        all.iter().map(|[.., wide, high]| wide * high).sum()
    }

    #[test]
    fn an_arrow_head_is_a_triangle_that_points_where_it_is_told() {
        let right = head(PLACE, Toward::Right);
        assert_eq!(right.len(), 16, "a strip for every pixel");
        assert_inside(&right, PLACE);
        // Half of its place, with its longest strips in the middle and its point at the right.
        assert!((area(&right) - 64.0).abs() < 0.01, "{}", area(&right));
        let lengths: Vec<f32> = right.iter().map(|strip| strip[2]).collect();
        assert_eq!(lengths[..4], [0.5, 1.5, 2.5, 3.5]);
        assert_eq!(lengths[7..9], [7.5, 7.5]);
        assert!(
            right.iter().all(|strip| strip[0] == 100.0),
            "flat at the left"
        );
        let left = head(PLACE, Toward::Left);
        assert!(left.iter().all(|strip| strip[0] + strip[2] == 108.0));
        // One that lies has its strips side by side.
        let lying = [100.0, 40.0, 16.0, 8.0];
        let down = head(lying, Toward::Down);
        assert_eq!(down.len(), 16);
        assert_inside(&down, lying);
        assert!(down.iter().all(|strip| strip[1] == 40.0), "flat at the top");
        assert_eq!(down[7][3], 7.5);
        let up = head(lying, Toward::Up);
        assert!(up.iter().all(|strip| strip[1] + strip[3] == 48.0));
        assert!((area(&up) - 64.0).abs() < 0.01);
    }

    #[test]
    fn a_dot_is_round_and_a_place_without_room_has_one_strip() {
        let place = [10.0, 20.0, 16.0, 16.0];
        let all = dot(place);
        assert_eq!(all.len(), 16);
        assert_inside(&all, place);
        let round = std::f32::consts::FRAC_PI_4 * 256.0;
        assert!((area(&all) - round).abs() < 6.0, "{}", area(&all));
        assert!(all[0][2] < all[7][2] && all[15][2] < all[8][2]);
        for strip in &all {
            let middle = strip[0] + strip[2] / 2.0;
            assert!((middle - 18.0).abs() < 0.01, "{strip:?}");
        }
        assert_eq!(dot([0.0, 0.0, 0.2, 0.2]).len(), 1);
        assert_eq!(head([0.0, 0.0, 0.0, 0.0], Toward::Up).len(), 1);
    }

    #[test]
    fn a_ground_with_round_corners_is_a_quarter_of_a_circle_short_in_each() {
        let place = [10.0, 20.0, 100.0, 60.0];
        let all = rounded(place, Corner::fine(16.0));
        assert_eq!(all.len(), 33, "its middle, and 16 strips above and below");
        assert_inside(&all, place);
        assert_eq!(all[0], [10.0, 36.0, 100.0, 28.0]);
        let gone = 6_000.0 - area(&all);
        let corners = (4.0 - std::f32::consts::PI) * 256.0;
        assert!((gone - corners).abs() < 8.0, "{gone} and not {corners}");
        // The strip at the top is the shortest, and each strip below it is longer.
        let above: Vec<f32> = all[1..].iter().step_by(2).map(|strip| strip[2]).collect();
        assert!(above.is_sorted() && above[0] < 80.0, "{above:?}");
        // Without a corner it is the place itself, and a corner that has no room is as large as there is room for.
        assert_eq!(rounded(place, Corner::fine(0.0)), [place]);
        assert_eq!(rounded(place, Corner::fine(-3.0)), [place]);
        assert_eq!(
            area(&rounded(place, Corner::fine(500.0))),
            area(&rounded(place, Corner::fine(30.0)))
        );
    }

    #[test]
    fn a_check_mark_goes_down_to_its_corner_and_up_to_its_end() {
        let place = [10.0, 20.0, 16.0, 16.0];
        let all = mark(place);
        assert_inside(&all, place);
        assert_eq!(all.len(), 14, "a strip for every pixel between its ends");
        let lowest = all
            .iter()
            .map(|strip| strip[1] + strip[3])
            .fold(0.0, f32::max);
        let at = all.iter().position(|strip| strip[1] + strip[3] == lowest);
        assert!(
            matches!(at, Some(4 | 5)),
            "{at:?}: the corner is left of the middle"
        );
        let first = all.first().map(|strip| strip[1]);
        let last = all.last().map(|strip| strip[1]);
        assert!(last < first, "it ends higher than it begins");
        assert!(mark([0.0, 0.0, 0.0, 0.0]).len() <= 1);
    }
}
