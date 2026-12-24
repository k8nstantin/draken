//! The fire around the selected split: small squares along its four sides, from the time and the place alone.

use std::time::Duration;

use crate::frame::{Paint, Quad};
use crate::theme::Colour;
use crate::units::{beat, cycle, floor, measure, scatter, wave, whole};

/// The side of a square of fire in points. constant: the look of the fire.
const SQUARE: f32 = 2.0;
/// The shortest and the longest flame, over the width of the fire. constant: the look of the fire.
const FLAMES: [f32; 2] = [0.45, 1.67];
/// The share of a flame before the line it burns on, on the left and right and on the top and bottom.
const OUTWARD: [f32; 2] = [0.4, 0.3]; // constant: the look of the fire, which goes up
/// The points of height for each spark, and how high it flies. constant: the look of the fire.
const SPARKS: [f32; 2] = [18.0, 46.0];
/// How much the light of the fire covers beside it, of 255. constant: the look of the fire.
const SHINE: u8 = 26;

/// Where fire burns, and how.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hearth {
    /// The split it encloses: left, top, width and height in pixels.
    pub place: [f32; 4],
    /// The room it has inside of each side, in pixels: no flame is longer.
    pub room: f32,
    /// How wide it is in pixels.
    pub width: f32,
    /// How many pixels a point has.
    pub scale: f32,
    /// Its colour.
    pub ink: Colour,
}

/// The three waves a flame is made of: how long one radian of each takes in milliseconds, how much of it a square is
/// further, and where it starts. constant: the look of the fire.
const WAVES: [(f64, f32, f32); 3] = [(192.0, 0.33, 0.0), (-323.0, 0.127, 1.7), (108.0, 0.71, 0.0)];

/// What the flames of one moment have in common.
struct Moment {
    /// The sine and cosine of each wave.
    waves: [[f32; 2]; 3],
    /// Which of the short stretches it is, in which every square is taller or lower by chance.
    beat: u32,
}

impl Moment {
    fn at(time: Duration) -> Self {
        let waves = WAVES.map(|(turns_ms, _, _)| {
            // A quarter of a turn ahead of a sine is its cosine.
            let quarter = std::f64::consts::FRAC_PI_2 * turns_ms.abs() / 1_000.0;
            let ahead = time + Duration::from_secs_f64(quarter);
            [wave(time, turns_ms), wave(ahead, turns_ms.abs())]
        });
        Self {
            waves,
            beat: beat(time, 60.0),
        }
    }

    /// How high the flames are at a place, from 0 to 1.
    fn flicker(&self, place: f32) -> f32 {
        let along = self.waves.iter().zip(WAVES);
        let slow: f32 = along
            .map(|([sine, cosine], (_, length, start))| {
                let (s, c) = (place * length + start).sin_cos();
                sine * c + cosine * s
            })
            .sum();
        let quick = scatter(whole(place), self.beat) - 0.5;
        ((0.5 + slow * 0.2 + quick * 0.45) / 1.33).clamp(0.0, 1.0)
    }
}

/// The colours of the fire from its tip to its heart.
fn colours(ink: Colour) -> [Colour; 5] {
    [
        ink.toward(Colour::BLACK, 0.62),
        ink.toward(Colour::BLACK, 0.3),
        ink,
        ink.toward(Colour::WHITE, 0.55),
        Colour::WHITE,
    ]
}

/// One of the four sides.
struct SideOf {
    /// Where it begins, in pixels.
    from: [f32; 2],
    /// How long it is, in pixels.
    long: f32,
    /// Whether it goes down, and not to the right.
    down: bool,
    /// Which way is into the split: 1 or -1.
    inward: f32,
    /// What makes its flames differ from those of the others.
    seed: f32,
}

/// The fire at a moment. The same moment gives the same fire.
pub fn fire(hearth: Hearth, time: Duration, quads: &mut Vec<Quad>) {
    let [left, top, width, height] = hearth.place;
    let side = |from, long, down, inward, seed| SideOf {
        from,
        long,
        down,
        inward,
        seed,
    };
    let sides = [
        side([left, top], height, true, 1.0, 0.0),
        side([left + width, top], height, true, -1.0, 300.0),
        side([left, top], width, false, 1.0, 600.0),
        side([left, top + height], width, false, -1.0, 900.0),
    ];
    for one in &sides {
        shine(hearth, one, quads);
    }
    let moment = Moment::at(time);
    for one in &sides {
        flames(hearth, one, &moment, quads);
    }
    sparks(hearth, time, quads);
}

/// The longest flame there can be, in pixels.
fn longest(hearth: Hearth) -> f32 {
    (hearth.width * FLAMES[1]).min(hearth.room)
}

/// The light the fire throws on what is right beside it.
fn shine(hearth: Hearth, side: &SideOf, quads: &mut Vec<Quad>) {
    for part in [0.5, 1.0] {
        let deep = longest(hearth) * part;
        let back = if side.inward < 0.0 { deep } else { 0.0 };
        let [x, y] = side.from;
        let place = if side.down {
            [x - back, y, deep, side.long]
        } else {
            [x, y - back, side.long, deep]
        };
        quads.push(Quad::plain(place, hearth.ink, SHINE, Paint::Always));
    }
}

fn flames(hearth: Hearth, side: &SideOf, moment: &Moment, quads: &mut Vec<Quad>) {
    let square = SQUARE * hearth.scale;
    let (shortest, longest) = (hearth.width * FLAMES[0], longest(hearth));
    let [beside, above] = OUTWARD;
    // The flames of the bottom go up, into the split; those of the top go up too, toward the edge.
    let before = match (side.down, side.inward > 0.0) {
        (true, _) => beside,
        (false, true) => 1.0 - above,
        (false, false) => above,
    };
    let base = longest * before;
    let colours = colours(hearth.ink);
    for step in 0..floor(side.long / square).saturating_add(1) {
        let along = measure(step) * square;
        let wide = square.min(side.long - along);
        let long = shortest.min(longest)
            + (longest - shortest.min(longest)) * moment.flicker(measure(step) + side.seed);
        let (out, inside) = (base - long * before, base + long * (1.0 - before));
        for (ring, colour) in (0_u8..).zip(colours) {
            // Each colour lies on the one before it, and is shorter.
            let less = f32::from(ring) / 5.0;
            let (from, to) = (out + (base - out) * less, inside - (inside - base) * less);
            if to - from >= 1.0 && wide > 0.0 {
                quads.push(ember(side, [along, wide], [from, to], colour));
            }
        }
    }
}

/// A piece of a flame: how far along its side, and how deep in the split it begins and ends.
fn ember(side: &SideOf, [along, wide]: [f32; 2], [from, to]: [f32; 2], colour: Colour) -> Quad {
    let [x, y] = side.from;
    let near = if side.inward > 0.0 { from } else { -to };
    let place = if side.down {
        [x + near, y + along, to - from, wide]
    } else {
        [x + along, y + near, wide, to - from]
    };
    Quad::plain(place, colour, 255, Paint::Always)
}

/// Sparks that rise along the left and the right side.
fn sparks(hearth: Hearth, time: Duration, quads: &mut Vec<Quad>) {
    let [left, top, width, height] = hearth.place;
    let square = SQUARE * hearth.scale * 0.75;
    let across = longest(hearth) - square;
    let [every, high] = SPARKS.map(|points| points * hearth.scale);
    for number in 0..whole(height / every) {
        let lasts = 900.0 + 900.0 * f64::from(scatter(number, 1));
        let ahead = Duration::from_secs_f64(lasts / 1_000.0 * f64::from(scatter(number, 2)));
        let life = cycle(time + ahead, lasts);
        let turn = beat(time + ahead, lasts);
        let sway = 0.5 + 0.4 * wave(time, 160.0 + f64::from(number % 7));
        let inside = across * sway;
        let x = if number % 2 == 0 {
            left + inside
        } else {
            left + width - inside - square
        };
        let start = top + high + scatter(number, turn) * (height - high - square).max(0.0);
        let y = (start - life * high).clamp(top, (top + height - square).max(top));
        let alpha = u8::try_from(whole(255.0 * (1.0 - life))).unwrap_or(u8::MAX);
        let colour = hearth.ink.toward(Colour::WHITE, 0.55);
        quads.push(Quad::plain(
            [x, y, square, square],
            colour,
            alpha,
            Paint::Always,
        ));
    }
}

/// A line along the four sides, inside of them.
pub fn outline(place: [f32; 4], thin: f32, ink: Colour, alpha: u8, quads: &mut Vec<Quad>) {
    let [x, y, width, height] = place;
    for side in [
        [x, y, width, thin],
        [x, y + height - thin, width, thin],
        [x, y + thin, thin, height - 2.0 * thin],
        [x + width - thin, y + thin, thin, height - 2.0 * thin],
    ] {
        quads.push(Quad::plain(side, ink, alpha, Paint::Always));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEARTH: Hearth = Hearth {
        place: [100.0, 56.0, 600.0, 400.0],
        room: 24.0,
        width: 12.0,
        scale: 2.0,
        ink: Colour::hex(0x4f_d8_ff),
    };

    fn at(hearth: Hearth, ms: u64) -> Vec<Quad> {
        let mut quads = Vec::new();
        fire(hearth, Duration::from_millis(ms), &mut quads);
        quads
    }

    /// How deep in the split the solid fire reaches at most.
    fn deepest(quads: &[Quad]) -> f32 {
        let [left, top, width, height] = HEARTH.place;
        let depth = |quad: &Quad| {
            let [x, y, wide, high] = quad.place;
            let beside = (x + wide - left).min(left + width - x);
            beside.min((y + high - top).min(top + height - y))
        };
        let solid = quads.iter().filter(|quad| quad.ink[3] == 255);
        solid.map(depth).fold(0.0, f32::max)
    }

    #[test]
    fn it_lies_along_all_four_sides_and_never_deeper_than_its_room() {
        let [left, top, width, height] = HEARTH.place;
        for ms in (0..20_000).step_by(370) {
            for wide in [2.0, 12.0, 24.0] {
                let quads = at(
                    Hearth {
                        width: wide,
                        ..HEARTH
                    },
                    ms,
                );
                for quad in &quads {
                    let [x, y, wide, high] = quad.place;
                    assert!(x >= left && y >= top, "{:?}", quad.place);
                    assert!(x + wide <= left + width + 0.01 && y + high <= top + height + 0.01);
                    let beside = (x + wide - left).min(left + width - x);
                    let above = (y + high - top).min(top + height - y);
                    assert!(beside.min(above) <= HEARTH.room + 0.01, "{:?}", quad.place);
                }
            }
        }
        let quads = at(HEARTH, 0);
        for [x, y] in [[0.0, 0.5], [1.0, 0.5], [0.5, 0.0], [0.5, 1.0]] {
            let spot = [left + width * x, top + height * y];
            let near = |quad: &&Quad| {
                let [x, y, wide, high] = quad.place;
                let inside =
                    |at: f32, from: f32, long: f32| (from - 24.0..from + long + 24.0).contains(&at);
                quad.ink[3] == 255 && inside(spot[0], x, wide) && inside(spot[1], y, high)
            };
            assert!(quads.iter().filter(near).count() > 3, "{spot:?}");
        }
    }

    #[test]
    fn it_moves_and_the_same_moment_gives_the_same_fire() {
        assert_eq!(at(HEARTH, 5_000), at(HEARTH, 5_000));
        assert_ne!(at(HEARTH, 5_000), at(HEARTH, 5_050));
    }

    #[test]
    fn it_has_the_colour_and_the_width_it_is_given() {
        let quads = at(HEARTH, 700);
        assert!(quads.iter().any(|quad| quad.ink[..3] == [0x4f, 0xd8, 0xff]));
        let green = Hearth {
            ink: Colour::hex(0x00_ff_41),
            ..HEARTH
        };
        let blue_only = |quad: &&Quad| quad.ink[2] > quad.ink[1];
        assert_eq!(at(green, 700).iter().filter(blue_only).count(), 0);
        let wide = |width| deepest(&at(Hearth { width, ..HEARTH }, 700));
        assert!(wide(4.0) < wide(12.0) && wide(4.0) >= 4.0 && wide(12.0) >= 12.0);
    }

    #[test]
    fn a_plain_line_lies_inside_and_covers_no_corner_twice() {
        let mut quads = Vec::new();
        outline([10.0, 20.0, 100.0, 50.0], 2.0, HEARTH.ink, 255, &mut quads);
        let area: f32 = quads.iter().map(|quad| quad.place[2] * quad.place[3]).sum();
        assert_eq!(area, 100.0 * 50.0 - 96.0 * 46.0);
    }
}
