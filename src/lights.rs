//! The three buttons of a window, as those of the Mac: red closes, yellow puts away, green fills the screen. The Mac's
//! own stand at the corner of the window, where a cluster may have nothing, so Draken paints its own in the bar of the
//! main terminal.

use crate::frame::{Paint, Quad};
use crate::theme::Colour;
use crate::units::{floor, measure};

/// How wide a button is, how far the middle of the first one is from the left, and how far the next one is, in points.
const SIZE: [f32; 3] = [12.0, 14.0, 20.0]; // constant: those of the Mac

/// What a button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// Closes the terminal with all its splits.
    Close,
    /// Puts the window into the Dock.
    PutAway,
    /// Fills the screen, or stops doing so.
    Fill,
}

/// The buttons from the left to the right, with their colours.
const ALL: [(Light, Colour); 3] = [
    (Light::Close, Colour::hex(0xff_5f_57)),
    (Light::PutAway, Colour::hex(0xfe_bc_2e)),
    (Light::Fill, Colour::hex(0x28_c8_40)),
];

/// How much of a bar they take from its left, in pixels.
#[must_use]
pub fn width(scale: f32) -> f32 {
    let [size, first, step] = SIZE;
    (first + 2.0 * step + size) * scale
}

/// The middles of the buttons in a bar with this left, top, width and height.
fn middles([left, top, _, high]: [f32; 4], scale: f32) -> impl Iterator<Item = [f32; 2]> {
    let [_, first, step] = SIZE;
    (0..ALL.len()).map(move |index| {
        let across = left + (first + step * measure(index)) * scale;
        [across, top + high / 2.0]
    })
}

/// The button at a place, a little more than what is painted, so that it is easy to hit.
#[must_use]
pub fn at(bar: [f32; 4], scale: f32, [x, y]: [f32; 2]) -> Option<Light> {
    let reach = SIZE[2] * scale / 2.0;
    let mut all = middles(bar, scale).zip(ALL);
    let is_there =
        |[across, down]: [f32; 2]| (x - across).abs() < reach && (y - down).abs() < reach;
    all.find(|(middle, _)| is_there(*middle))
        .map(|(_, (light, _))| light)
}

/// Paints them, row by row; in a window without the keys they are gray.
pub fn paint(bar: [f32; 4], scale: f32, in_front: bool, quads: &mut Vec<Quad>) {
    let round = SIZE[0] * scale / 2.0;
    let rows = floor(2.0 * round);
    for ([across, down], (_, colour)) in middles(bar, scale).zip(ALL) {
        let gray = Colour::hex(0x5a_5a_5a); // constant: as the Mac has them behind another window
        let ink = if in_front { colour } else { gray };
        for row in 0..rows {
            let y = measure(row) + 0.5 - round;
            let half = (round * round - y * y).max(0.0).sqrt();
            let place = [across - half, down - round + measure(row), 2.0 * half, 1.0];
            quads.push(Quad::plain(place, ink, 255, Paint::Always));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: [f32; 4] = [100.0, 50.0, 800.0, 56.0];

    #[test]
    fn each_button_is_hit_where_it_is_painted() {
        for (x, light) in [
            (128.0, Light::Close),
            (168.0, Light::PutAway),
            (208.0, Light::Fill),
        ] {
            assert_eq!(at(BAR, 2.0, [x, 78.0]), Some(light));
            assert_eq!(at(BAR, 2.0, [x + 11.0, 70.0]), Some(light));
        }
        assert_eq!(at(BAR, 2.0, [300.0, 78.0]), None);
        assert_eq!(at(BAR, 2.0, [128.0, 200.0]), None);
        assert!((width(2.0) - 132.0).abs() < 1e-3);
    }

    #[test]
    fn they_are_round_and_gray_behind() {
        let mut quads = Vec::new();
        paint(BAR, 2.0, true, &mut quads);
        assert_eq!(quads.len(), 72, "24 rows each");
        assert_eq!(quads[0].ink, [0xff, 0x5f, 0x57, 255]);
        assert!(quads[0].place[2] < 8.0 && quads[12].place[2] > 23.0);
        for quad in &quads {
            let [left, top, wide, high] = quad.place;
            assert!(left >= 116.0 && left + wide <= 220.0);
            assert!(top >= 66.0 && top + high <= 90.0);
        }
        quads.clear();
        paint(BAR, 2.0, false, &mut quads);
        assert!(quads.iter().all(|quad| quad.ink == [0x5a, 0x5a, 0x5a, 255]));
    }
}
