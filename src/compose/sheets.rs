//! The menu, the question and the settings panel, piece by piece.

use std::time::Duration;

use super::{Composer, finish};
use crate::frame::{Paint, Quad};
use crate::monster::{Pose, Spot, draw};
use crate::mood::Mood;
use crate::sheet::{Piece, Shows};
use crate::sprites::{HIGH, WIDE};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::measure;

/// The moment the monsters in a sheet stand still at: with open eyes.
const STILL: Duration = Duration::from_secs(5); // constant: as for the monsters that may not move

impl Composer<'_> {
    /// What lies over the terminals, in its order.
    pub(super) fn sheets(&mut self) -> Result<(), Full> {
        for sheet in self.scene.sheets {
            for piece in &sheet.pieces {
                self.piece(piece)?;
            }
        }
        Ok(())
    }

    fn piece(&mut self, piece: &Piece) -> Result<(), Full> {
        let [left, top, wide, high] = piece.place;
        match &piece.shows {
            Shows::Fill(_, 0) => {}
            Shows::Fill(colour, solid) => {
                self.quads
                    .push(Quad::plain(piece.place, *colour, *solid, Paint::Always));
            }
            Shows::Patch(colour) => {
                // In the middle of a large patch the glow adds its share of the patch itself.
                let glow = finish(self.scene).glow;
                let own = colour.toward(Colour::BLACK, glow / (1.0 + glow));
                self.quads
                    .push(Quad::plain(piece.place, own, 255, Paint::Always));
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
            Shows::Face(kind, ink) => {
                let pose = Pose {
                    kind: *kind,
                    mood: Mood::Ready,
                    ink: *ink,
                    time: STILL,
                    since_key: STILL,
                    before: None,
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
