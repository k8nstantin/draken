//! What lies above every terminal: the idle rain, the strip, the numbers at the places and a line of Draken itself.

use super::{Composer, Shower};
use crate::frame::{Paint, Quad};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{floor, measure, whole};

impl Composer<'_> {
    /// What lies above every terminal: the idle rain, the strip, the numbers and a line of Draken itself.
    pub(super) fn above(&mut self) -> Result<(), Full> {
        let scene = self.scene;
        let [width, height] = scene.layout.window;
        let front = scene.selected;
        let front = front.and_then(|number| scene.views.iter().find(|view| view.number == number));
        if let Some(front) = front.filter(|_| scene.idle > 0.0) {
            let dark = u8::try_from(whole(200.0 * scene.idle)).unwrap_or(u8::MAX);
            self.quads.push(Quad::plain(
                [0.0, 0.0, width, height],
                Colour::BLACK,
                dark,
                Paint::Always,
            ));
            self.rain(&Shower {
                place: [0.0, 0.0, width, height],
                print: front.print,
                colour: front.letters,
                strength: scene.idle,
                amount: 1.0,
                seed: 0,
            })?;
        }
        self.strip()?;
        self.badges()?;
        match (scene.notice, front) {
            (Some(text), Some(front)) => self.notice(text, front.letters),
            (_, _) => Ok(()),
        }
    }

    fn notice(&mut self, text: &str, colour: Colour) -> Result<(), Full> {
        let [left, top, width, height] = self.scene.layout.inside();
        let cell = self.scene.own.cell;
        let most = floor(width / cell[0]).saturating_sub(4);
        let text: String = text.chars().take(most).collect();
        let long = measure(text.chars().count()) * cell[0];
        let at = [
            (left + (width - long) / 2.0).round(),
            (top + height - cell[1] * 2.2).round(),
        ];
        let plate = [
            at[0] - cell[0],
            at[1] - cell[1] * 0.3,
            long + cell[0] * 2.0,
            cell[1] * 1.6,
        ];
        self.quads
            .push(Quad::plain(plate, colour.hollow(), 235, Paint::Always));
        self.quads.push(Quad::plain(
            [plate[0], plate[1], plate[2], self.scene.layout.scale],
            colour,
            255,
            Paint::Always,
        ));
        self.line(&text, at, (colour, 1.0, Paint::Notice))
    }
}
