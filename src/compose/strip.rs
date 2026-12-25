//! The strip at the top: the small monsters of the terminals and of the splits, the name between them, and who calls. And
//! the numbers at the places.

use super::monsters::Shown;
use super::{Composer, View};
use crate::frame::{Paint, Quad};
use crate::layout::Small;
use crate::monster::{Pose, Spot, draw};
use crate::mood::Mood;
use crate::sheet::shortened;
use crate::sprites::{HIGH, WIDE};
use crate::stack::Number;
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{floor, measure};

/// How solid a small monster is: that of one that is seen, of one behind it, and of a virtual one. constant: the look of
/// the strip, as of all below.
const SOLID: [u8; 3] = [255, 190, 80];
/// How dark the lit strip is beside its words.
const DARK: f32 = 0.7; // constant: see `SOLID`

impl Composer<'_> {
    fn view_of(&self, number: Number) -> Option<&View<'_>> {
        let scene = self.scene;
        scene.views.iter().find(|view| view.number == number)
    }

    /// The strip with everything in it.
    pub(super) fn strip(&mut self) -> Result<(), Full> {
        let scene = self.scene;
        let caller = scene.strip.call.as_ref().and_then(|(number, words)| {
            let ink = self.view_of(*number)?.letters;
            Some((ink, words))
        });
        if let Some((ink, _)) = caller {
            let [left, top, wide, _] = scene.layout.inside();
            let lit = [left, top, wide, scene.layout.strip() - top];
            let ground = ink.toward(Colour::BLACK, DARK);
            self.quads
                .push(Quad::plain(lit, ground, 255, Paint::Always));
        }
        let [seen, behind, hidden] = SOLID;
        for (index, number) in scene.strip.terminals.iter().enumerate() {
            let is_shown = scene.strip.shown == Some(*number);
            let solid = if is_shown { seen } else { behind };
            let mood = scene
                .strip
                .calling
                .contains(number)
                .then_some(Mood::NeedsYou);
            self.small(*number, Small::Terminal(index), (solid, mood));
        }
        for (index, (number, is_seen)) in scene.strip.splits.iter().enumerate() {
            let solid = if *is_seen { seen } else { hidden };
            // One that calls is seen, wherever it is.
            let calls = self.view_of(*number).is_some_and(|view| view.calls);
            let solid = if calls { seen } else { solid };
            self.small(*number, Small::Split(index), (solid, None));
        }
        self.words(caller)
    }

    /// One small monster, with a line under the selected one. Where many stand they are smaller, so that none covers the
    /// next.
    fn small(&mut self, number: Number, small: Small, (solid, mood): (u8, Option<Mood>)) {
        let scene = self.scene;
        let Some(view) = scene.views.iter().find(|view| view.number == number) else {
            return;
        };
        let scale = scene.layout.scale;
        let [left, top, wide, high] = scene.layout.small_monster(small, &scene.strip.crowd);
        let pixel = (1.35 * scale).min(wide * 0.9 / measure(WIDE)); // constant: see `SOLID`
        let at = [
            left + (wide - pixel * measure(WIDE)) / 2.0,
            top + (high - pixel * measure(HIGH)) / 2.0 + pixel,
        ];
        let own = self.pose(view, Shown::Alive);
        let pose = Pose {
            mood: mood.unwrap_or(own.mood),
            ..own
        };
        let spot = Spot {
            at,
            pixel,
            alpha: solid,
            paint: Paint::Always,
        };
        draw(&pose, spot, &mut self.quads);
        if scene.selected == Some(number) && scene.views.len() > 1 {
            let thick = scale * 1.5;
            let line = [at[0], top + high - thick, pixel * measure(WIDE), thick];
            self.quads
                .push(Quad::plain(line, view.letters, 255, Paint::Always));
        }
    }

    /// The name of the terminal that shows, or who calls.
    fn words(&mut self, caller: Option<(Colour, &String)>) -> Result<(), Full> {
        let scene = self.scene;
        let layout = scene.layout;
        let cell = scene.own.cell;
        let [from, to] = layout.words(&scene.strip.crowd);
        let row = layout.strip_middle() - cell[1] / 2.0;
        if let Some((ink, words)) = caller {
            let top = layout.edge;
            let plate = [from, top, to - from, layout.strip() - top];
            self.quads.push(Quad::plain(plate, ink, 255, Paint::Always));
            let text = ink.hollow();
            return self.line(
                words,
                [from + cell[0] / 2.0, row],
                (text, 1.0, Paint::Notice),
            );
        }
        let Some(view) = scene.strip.shown.and_then(|number| self.view_of(number)) else {
            return Ok(());
        };
        let ink = view.letters;
        let most = floor((to - from) / cell[0]);
        let name = shortened(scene.strip.name.clone(), most);
        self.line(&name, [from, row], (ink, 0.75, Paint::Letter))
    }

    /// The numbers at the places: which terminal of how many, and how many virtual ones a side has.
    pub(super) fn badges(&mut self) -> Result<(), Full> {
        let scene = self.scene;
        let cell = scene.own.cell;
        for (number, text) in &scene.badges {
            let Some(view) = scene.views.iter().find(|view| view.number == *number) else {
                continue;
            };
            let letters = text.chars().count();
            let place = scene.layout.badge(&view.room, letters, cell);
            let plate = Quad::plain(place, view.letters.hollow(), 215, Paint::Always);
            self.quads.push(plate);
            let at = [
                (place[0] + cell[0] / 2.0).round(),
                (place[1] + (place[3] - cell[1]) / 2.0).round(),
            ];
            self.line(text, at, (view.letters, 0.8, Paint::Notice))?;
        }
        Ok(())
    }
}
