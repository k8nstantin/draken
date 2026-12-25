//! What lies above every terminal: the idle rain, the small monsters and a line of Draken itself.

use super::monsters::Shown;
use super::{Composer, Shower};
use crate::frame::{Paint, Quad};
use crate::monster::{Spot, draw};
use crate::sprites::{HIGH, WIDE};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{floor, measure, whole};

impl Composer<'_> {
    /// What lies above every terminal: the idle rain, the small monsters and a line of Draken itself.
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
        for (index, view) in scene.views.iter().enumerate() {
            let [left, top, wide, high] = scene.layout.small_monster(index, scene.views.len());
            // Where many stand they are smaller, so that none covers the next.
            let pixel = (1.35 * scene.layout.scale).min(wide * 0.9 / measure(WIDE));
            let at = [
                left + (wide - pixel * measure(WIDE)) / 2.0,
                top + (high - pixel * measure(HIGH)) / 2.0 + pixel,
            ];
            let is_front = front.is_some_and(|front| front.number == view.number);
            let pose = self.pose(view, Shown::Alive);
            draw(
                &pose,
                Spot {
                    at,
                    pixel,
                    alpha: if is_front { 255 } else { 190 },
                    paint: Paint::Always,
                },
                &mut self.quads,
            );
            if is_front && scene.views.len() > 1 {
                let line = [
                    at[0],
                    top + high - scene.layout.scale * 1.5,
                    pixel * measure(WIDE),
                    scene.layout.scale * 1.5,
                ];
                self.quads
                    .push(Quad::plain(line, view.letters, 255, Paint::Always));
            }
        }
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
