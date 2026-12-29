//! The menu, the question and the settings panel, piece by piece, and the soft shadow below them.

use std::time::Duration;

use super::Composer;
use super::signs::{dot, head, mark, rounded};
use crate::frame::{Paint, Quad};
use crate::layout::grown;
use crate::monster::{Pose, Spot, draw};
use crate::mood::Mood;
use crate::sheet::{Piece, Plate, Shows};
use crate::sprites::{HIGH, WIDE};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{measure, whole};

/// The moment the monsters in a sheet stand still at: with open eyes.
const STILL: Duration = Duration::from_secs(5); // constant: as for the monsters that may not move

/// How round the corners of a sheet are, in points. constant: the look of the clickable sample 5, as all that follows.
pub(super) const CORNER: f32 = 8.0;
/// How far the shadow lies below its sheet, in points.
const BELOW: f32 = 12.0; // constant: see `CORNER`
/// How far around that the shadow is gone, in points.
const GONE: f32 = 34.0; // constant: see `CORNER`
/// How dark it is where it is darkest, of 1.
const DARK: f32 = 0.69; // constant: see `CORNER`
/// How many layers the shadow has, each two points smaller than the one below it.
const LAYERS: u8 = 23; // constant: the last one ends where the sheet covers it, `BELOW` its edge

/// How solid each layer of the shadow is, from the largest one: together they are as dark as the shadow is there.
fn layers() -> impl Iterator<Item = (f32, u8)> {
    let mut dark = 0.0_f32;
    (1..=LAYERS).map(move |layer| {
        let out = GONE - 2.0 * f32::from(layer);
        // From nothing at its end to all of it as far inside, soft at both ends.
        let share = (GONE - out) / (2.0 * GONE);
        let wanted = DARK * share * share * (3.0 - 2.0 * share);
        let solid = u8::try_from(whole(255.0 * (wanted - dark) / (1.0 - dark))).unwrap_or(0);
        dark += (1.0 - dark) * f32::from(solid) / 255.0;
        (out, solid)
    })
}

impl Composer<'_> {
    /// What lies over the terminals, in its order. The shadows are below all of them, so that none lies on a sheet.
    pub(super) fn sheets(&mut self) -> Result<(), Full> {
        for sheet in self.scene.sheets {
            for ground in [Some(sheet.place), sheet.also].into_iter().flatten() {
                self.shadow(ground);
            }
        }
        for sheet in self.scene.sheets {
            for piece in &sheet.pieces {
                self.piece(piece)?;
            }
        }
        Ok(())
    }

    /// A sign out of its strips.
    pub(super) fn strips(&mut self, all: Vec<[f32; 4]>, colour: Colour) {
        let quads = all.into_iter();
        self.quads
            .extend(quads.map(|place| Quad::plain(place, colour, 255, Paint::Always)));
    }

    /// A ground, or a colour to look at: neither shines.
    pub(super) fn ground(&mut self, place: [f32; 4], colour: Colour, solid: u8) {
        self.quads
            .push(Quad::plain(place, colour, solid, Paint::Always).dull());
    }

    /// The soft shadow of a sheet that stands there.
    fn shadow(&mut self, [left, top, wide, high]: [f32; 4]) {
        let scale = self.scene.layout.scale;
        let place = [left, top + BELOW * scale, wide, high];
        for (out, solid) in layers() {
            let corner = (CORNER + out) * scale;
            for strip in rounded(grown(place, out * scale), corner, 2.0 * scale) {
                self.ground(strip, Colour::BLACK, solid);
            }
        }
    }

    /// A ground with round corners, and a line around it.
    pub(super) fn plate(&mut self, place: [f32; 4], plate: Plate) {
        let (thin, corner) = (self.scene.layout.scale, CORNER * self.scene.layout.scale);
        self.strips(rounded(place, corner, 1.0), plate.line);
        for strip in rounded(grown(place, -thin), corner - thin, 1.0) {
            self.ground(strip, plate.ground, 255);
        }
    }

    fn piece(&mut self, piece: &Piece) -> Result<(), Full> {
        let [left, top, wide, high] = piece.place;
        match &piece.shows {
            Shows::Plate(plate) => self.plate(piece.place, *plate),
            Shows::Fill(_, 0) => {}
            Shows::Fill(colour, solid) => self.ground(piece.place, *colour, *solid),
            Shows::Patch(colour) => self.ground(piece.place, *colour, 255),
            Shows::Head(toward, colour) => self.strips(head(piece.place, *toward), *colour),
            Shows::Mark(colour) => self.strips(mark(piece.place), *colour),
            Shows::Dot(colour) => {
                for strip in dot(piece.place) {
                    self.ground(strip, *colour, 255);
                }
            }
            Shows::Frame(colour) => {
                let thin = self.scene.layout.scale;
                for place in [
                    [left, top, wide, thin],
                    [left, top + high - thin, wide, thin],
                    [left, top, thin, high],
                    [left + wide - thin, top, thin, high],
                ] {
                    self.quads
                        .push(Quad::plain(place, *colour, 255, Paint::Always));
                }
            }
            Shows::Text(text, colour) => {
                self.line(text, [left, top], (*colour, 1.0, Paint::Notice))?;
            }
            Shows::Face(_, ink) => {
                let pose = Pose {
                    mood: Mood::Ready,
                    ink: *ink,
                    time: STILL,
                };
                let pixel = (wide / measure(WIDE)).min(high / measure(HIGH)) * 0.9;
                let at = [
                    left + (wide - pixel * measure(WIDE)) / 2.0,
                    top + (high - pixel * measure(HIGH)) / 2.0,
                ];
                let spot = Spot {
                    at,
                    pixel,
                    alpha: 255,
                    paint: Paint::Always,
                };
                draw(&pose, spot, &mut self.quads);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shadow_grows_softly_from_nothing_to_its_darkness_and_ends_after_34_points() {
        let all: Vec<(f32, u8)> = layers().collect();
        assert_eq!(all.len(), 23);
        assert_eq!((all[0].0, all[22].0), (32.0, -12.0));
        assert!(
            all[0].1 <= 1,
            "it begins with next to nothing: {}",
            all[0].1
        );
        let mut light = 1.0_f32;
        let mut steps = Vec::new();
        for (_, solid) in &all {
            let next = light * (1.0 - f32::from(*solid) / 255.0);
            steps.push(light - next);
            light = next;
        }
        // Right below the sheet, 12 points inside of the shadow, it is 0.69 of three quarters.
        assert!((1.0 - light - 0.51).abs() < 0.03, "{light}");
        assert!(
            steps.iter().all(|step| *step < 0.045),
            "no hard edge: {steps:?}"
        );
    }
}
