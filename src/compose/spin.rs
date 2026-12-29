//! What stands flat on the screen with the called drum: arrow up, "spin me" and arrow down on each side, and what
//! Draken says meanwhile.

use super::Composer;
use super::drum::VEIL;
use crate::frame::{Paint, Quad};
use crate::front::width;
use crate::spin::{Arrows, Spin, WORDS, lines};
use crate::store::Full;
use crate::units::measure;

/// How many lines above the foot of the screen Draken says something. constant: clear of the Dock and of the picture
/// in the middle at every size of the drum.
const FOOT: f32 = 4.0;

impl Composer<'_> {
    /// Both sides, in the colour of Draken.
    pub(super) fn arrows(&mut self, both: &[Arrows; 2]) -> Result<(), Full> {
        let ink = self.scene.config.letters;
        for one in both {
            for (place, spin) in [(one.up, Spin::Up), (one.down, Spin::Down)] {
                let quads =
                    lines(place, spin).map(|line| Quad::plain(line, ink, 255, Paint::Always));
                self.quads.extend(quads);
            }
            let [left, top, ..] = one.words;
            self.line(WORDS, [left, top], (ink, 1.0, Paint::Notice))?;
        }
        Ok(())
    }

    /// One line in the middle at the foot of the screen, in the colour of Draken on a dark plate that is a cell wider
    /// on each side and half a line higher above and below.
    pub(super) fn said(&mut self, text: &str) -> Result<(), Full> {
        let [wide, high] = self.scene.layout.window;
        let [cell_wide, cell_high] = self.scene.own.cell;
        let across = measure(width(text)) * cell_wide;
        let left = ((wide - across) / 2.0).round();
        let top = (high - FOOT * cell_high).round();
        let plate = [
            left - cell_wide,
            top - cell_high / 2.0,
            across + 2.0 * cell_wide,
            2.0 * cell_high,
        ];
        self.quads
            .push(Quad::plain(plate, VEIL, 255, Paint::Always).dull());
        let ink = self.scene.config.letters;
        self.line(text, [left, top], (ink, 1.0, Paint::Notice))
    }
}
