//! The bar at the top of each terminal: the three buttons, the small monster, the name and the count.

use super::monsters::Shown;
use super::{Composer, View, called};
use crate::frame::{Paint, Quad};
use crate::lights;
use crate::monster::{Spot, draw};
use crate::mood::ASKS;
use crate::sheet::shortened;
use crate::sprites::{HIGH, WIDE};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{floor, measure};

/// How large a dot of a small monster is, in points.
const DOT: f32 = 1.35; // constant: the look of the bar
/// The room of a small monster, in points.
const FACE: f32 = 32.0; // constant: the look of the bar
/// How solid the small monsters are: that of the selected terminal, and those of the others.
const SOLID: [u8; 2] = [255, 170]; // constant: the look of the bar

impl Composer<'_> {
    /// How far the small monster stands from the left of the bar.
    fn before_face(&self, view: &View<'_>) -> f32 {
        let scale = self.scene.layout.scale;
        if view.site.has_lights {
            lights::width(scale)
        } else {
            self.scene.layout.margin() / 2.0
        }
    }

    /// The room between the small monster and the count: left, top, width and height.
    pub(super) fn words(&self, view: &View<'_>) -> [f32; 4] {
        let scene = self.scene;
        let [left, top, wide, high] = scene.layout.head(view.room.place);
        let from = left + self.before_face(view) + FACE * scene.layout.scale;
        let count = view.site.count.as_ref();
        let end = count.map_or(left + wide, |count| {
            let bar = [left, top, wide, high];
            scene
                .layout
                .at_end(bar, count.chars().count(), scene.own.cell[0])[0]
        });
        [from, top, (end - from).max(0.0), high]
    }

    /// The bars of all splits, or that of the terminal in front.
    pub(super) fn heads(&mut self) -> Result<(), Full> {
        let scene = self.scene;
        for view in &scene.views {
            let is_selected = scene.selected == Some(view.number);
            if is_selected || scene.split {
                self.head(view, is_selected)?;
            }
        }
        Ok(())
    }

    fn head(&mut self, view: &View<'_>, is_selected: bool) -> Result<(), Full> {
        let scene = self.scene;
        let scale = scene.layout.scale;
        let bar = scene.layout.head(view.room.place);
        if view.site.has_lights {
            lights::paint(bar, scale, scene.in_front, &mut self.quads);
        }
        // One that calls lights up in its colour: its own bar, or that of the selected one when it is not seen itself.
        let light = if is_selected {
            let calling = scene.calling.as_ref();
            calling.map(|one| (one.ink, one.says.clone()))
        } else {
            let says = || {
                format!(
                    "{}  {}: {ASKS}",
                    called(view.site.is_split, view.number),
                    view.title
                )
            };
            view.calls.then(|| (view.letters, says()))
        };
        if let Some((ink, says)) = light {
            let [_, _, _, high] = bar;
            let [left, top, wide, _] = self.words(view);
            let from = left - FACE * scale;
            let ground = [from, top, wide + FACE * scale, high];
            // Darker than the letters: a bar as bright as they are would glow over its own words.
            let ink = ink.toward(Colour::BLACK, 0.55);
            self.quads
                .push(Quad::plain(ground, ink, 255, Paint::Always).dull());
            let cell = scene.own.cell;
            let says = shortened(says, floor(wide / cell[0]));
            let at = [left, top + (high - cell[1]) / 2.0];
            self.line(&says, at, (Colour::WHITE, 1.0, Paint::Notice))?;
        }
        let [seen, other] = SOLID;
        let pixel = DOT * scale;
        let room = FACE * scale;
        let at = [
            bar[0] + self.before_face(view) + (room - pixel * measure(WIDE)) / 2.0,
            bar[1] + (bar[3] - pixel * measure(HIGH)) / 2.0 + pixel,
        ];
        let spot = Spot {
            at,
            pixel,
            alpha: if is_selected { seen } else { other },
            paint: Paint::Always,
        };
        draw(&self.pose(view, Shown::Alive), spot, &mut self.quads);
        let Some(count) = &view.site.count else {
            return Ok(());
        };
        let cell = scene.own.cell;
        let [left, top, _, high] = scene.layout.at_end(bar, count.chars().count(), cell[0]);
        let at = [left + cell[0] / 2.0, top + (high - cell[1]) / 2.0];
        self.line(count, at, (view.letters, 0.9, Paint::Notice))
    }
}
