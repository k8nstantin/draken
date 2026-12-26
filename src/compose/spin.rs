//! The arrows beside the called drum: arrow up, "spin me" and arrow down on each side, flat on the screen.

use super::Composer;
use crate::frame::{Paint, Quad};
use crate::spin::{Arrows, Spin, WORDS, lines};
use crate::store::Full;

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
            self.line(WORDS, one.words, (ink, 1.0, Paint::Notice))?;
        }
        Ok(())
    }
}
