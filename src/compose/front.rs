//! The front of the called drum on its picture: the octopus of Draken and its lines, each in letters of its own size.

use std::time::Duration;

use super::Composer;
use crate::frame::Paint;
use crate::front::{Ink, Line, Says, Sized, cells, lay};
use crate::monster::{Pose, Spot, draw};
use crate::mood::Mood;
use crate::store::{Cut, Full};
use crate::theme::Colour;
use crate::units::measure;

/// The least size of the letters of a line, in points. constant: smaller ones cannot be read.
const LEAST: f32 = 9.0;
/// How solid a fainter line is, of 1. constant: the look of the front in the clickable sample 4.
const FAINT: f32 = 0.7;

impl Composer<'_> {
    /// The front in a place: left, top, width and height in pixels. Its octopus works while the drum flies, and is
    /// ready after.
    pub(super) fn front(
        &mut self,
        says: &Says,
        [left, top, wide, high]: [f32; 4],
    ) -> Result<(), Full> {
        let (own, config) = (self.scene.own, self.scene.config);
        let tall = own.cell[1].max(1.0);
        let laid = lay(
            says,
            Sized {
                size: [wide, high],
                aspect: own.cell[0] / tall,
                least: LEAST * self.scene.layout.scale * tall / own.cut.pixels().max(1.0),
            },
        );
        let (at, pixel) = laid.octopus;
        let pose = Pose {
            mood: if says.flies {
                Mood::Working
            } else {
                Mood::Ready
            },
            ink: config.letters,
            time: if config.monster_moves {
                self.scene.time
            } else {
                Duration::ZERO
            },
        };
        let spot = Spot {
            at: [left + at[0], top + at[1]],
            pixel,
            alpha: 255,
            paint: Paint::Always,
        };
        draw(&pose, spot, &mut self.quads);
        for line in &laid.lines {
            self.sized(line, [left, top], config.letters)?;
        }
        Ok(())
    }

    /// A line in letters of its own size, counted from the left top of its picture. A Chinese letter takes two cells.
    pub(super) fn sized(
        &mut self,
        line: &Line,
        [left, top]: [f32; 2],
        own: Colour,
    ) -> Result<(), Full> {
        let print = self.scene.own;
        let scale = line.high / print.cell[1].max(1.0);
        let cut = Cut::of(print.cut.pixels() * scale);
        let brush = match line.ink {
            Ink::Bright => (Colour::WHITE, 1.0, Paint::Notice),
            Ink::Own => (own, 1.0, Paint::Notice),
            Ink::Faint => (own, FAINT, Paint::Notice),
        };
        let mut column = 0;
        for letter in line.text.chars() {
            let count = cells(letter);
            let at = [
                left + line.at[0] + measure(column) * print.cell[0] * scale,
                top + line.at[1],
            ];
            self.letter_of((letter, u8::try_from(count).unwrap_or(1)), at, cut, brush)?;
            column += count;
        }
        Ok(())
    }
}
