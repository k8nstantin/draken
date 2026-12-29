//! What stands flat on the screen with the drum: the round buttons with "spin me" between them on each side, and the bar
//! of help, where Draken also says what it has to say meanwhile.

use super::Composer;
use super::signs::{Corner, dot, head, rounded};
use crate::cluster::Toward;
use crate::frame::Paint;
use crate::front::width;
use crate::layout::grown;
use crate::menu::{self, PLATE};
use crate::sheet::CORNER;
use crate::spin::{Arrows, Bar, On, Spin, WORDS};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::measure;

/// The ground of a round button. constant: the look of the clickable sample 5, as all that follows.
const BUTTON: Colour = Colour::hex(0x22_30_4a);
/// The line around it.
const LINE: Colour = PLATE.line; // constant: see `BUTTON`
/// The arrow head on it, and the ground of the bar.
const LIGHT: Colour = menu::LETTERS; // constant: see `BUTTON`
/// The letters of the bar.
const LETTERS: Colour = Colour::hex(0x14_1a_26); // constant: see `BUTTON`
/// How wide and how high the arrow head is, in points.
const HEAD: [f32; 2] = [14.0, 11.0]; // constant: see `BUTTON`

impl Composer<'_> {
    /// Both sides: the buttons in their own colours, and the words in the colour of Draken.
    pub(super) fn arrows(&mut self, both: &[Arrows; 2]) -> Result<(), Full> {
        let ink = self.scene.config.letters;
        for one in both {
            for (place, spin) in [(one.up, Spin::Up), (one.down, Spin::Down)] {
                self.round_button(place, spin);
            }
            let [left, top, ..] = one.words;
            self.line(WORDS, [left, top], (ink, 1.0, Paint::Notice))?;
        }
        Ok(())
    }

    /// A round button with an arrow head.
    fn round_button(&mut self, place: [f32; 4], spin: Spin) {
        let scale = self.scene.layout.scale;
        for (within, colour) in [(place, LINE), (grown(place, -scale), BUTTON)] {
            for strip in dot(within) {
                self.ground(strip, colour, 255);
            }
        }
        let [left, top, wide, high] = place;
        let [long, tall] = HEAD.map(|side| side * scale);
        let middle = [
            left + (wide - long) / 2.0,
            top + (high - tall) / 2.0,
            long,
            tall,
        ];
        let toward = match spin {
            Spin::Up => Toward::Up,
            Spin::Down => Toward::Down,
        };
        self.strips(head(middle, toward), LIGHT);
    }

    /// The bar with its lines, each in the middle of it.
    pub(super) fn bar(&mut self, bar: &Bar<'_>) -> Result<(), Full> {
        let (layout, cell) = (self.scene.layout, self.scene.own.cell);
        let (rows, place) = bar.stands(On {
            size: layout.window,
            cell,
            scale: layout.scale,
        });
        for strip in rounded(place, Corner::fine(CORNER * layout.scale)) {
            self.ground(strip, LIGHT, 255);
        }
        let [left, top, wide, _] = place;
        for (row, text) in rows.iter().enumerate() {
            let long = measure(width(text)) * cell[0];
            let at = [
                (left + (wide - long) / 2.0).round(),
                (top + (measure(row) + 0.5) * cell[1]).round(),
            ];
            self.line(text, at, (LETTERS, 1.0, Paint::Notice))?;
        }
        Ok(())
    }
}
