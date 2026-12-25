//! One terminal of a frame: its background, rain, cells and streak.

use super::{Composer, Shower, Streak, View};
use crate::cells::{Colours, Flicker, Painter};
use crate::frame::{Paint, Quad};
use crate::prompt::live_mark;
use crate::stack::Place;
use crate::stock::Source;
use crate::store::Full;
use crate::theme::Colour;
use crate::units::whole;

impl Composer<'_> {
    pub(super) fn terminal(&mut self, view: &View<'_>, place: Place) -> Result<(), Full> {
        let scene = self.scene;
        let selected = scene.selected == Some(view.number);
        self.quads.push(Quad::plain(
            view.room.place,
            view.background,
            255,
            Paint::Background,
        ));
        if place.depth <= 0.0 {
            // A dissolving terminal turns into rain.
            let boost = (place.melt * std::f32::consts::PI).sin().max(0.0);
            self.rain(&Shower {
                place: view.room.place,
                print: view.print,
                colour: view.letters,
                strength: scene.config.rain * 0.42 + boost * 0.35,
                amount: scene.config.rain.max(boost),
                seed: u32::from(view.number),
            })?;
        } else {
            self.edge(view.room.place, view.letters);
        }
        self.cells(view, selected)?;
        if let Some(streak) = scene.streak.filter(|_| selected) {
            self.streak(view, streak);
        }
        Ok(())
    }

    /// The cells, and the monsters and their signs among them. A screen that did not change is not laid out again.
    fn cells(&mut self, view: &View<'_>, selected: bool) -> Result<(), Full> {
        let scene = self.scene;
        let live = live_mark(view.screen);
        let lasts = scene.config.decode_ms;
        let flicker = view
            .decode
            .filter(|decode| decode.moves(scene.now, lasts))
            .map(|decode| Flicker {
                decode,
                now: scene.now,
                lasts,
            });
        let (grid, cut) = (view.room.grid, view.print.cut);
        let colours = Colours {
            palette: scene.config.palette,
            letters: view.letters,
            background: view.background,
        };
        let has_keys = selected && scene.in_front;
        let left_out = self.apart(view, live);
        let source = view
            .edition
            .filter(|_| flicker.is_none())
            .map(|edition| Source {
                edition,
                rows: (0, view.screen.rows),
                grid,
                cut,
                colours,
                has_keys,
                left_out,
                asleep: None,
            });
        // safe-because: it is an Option, no error; a terminal without a kept screen gets an empty one, filled below
        let mut laid = self.laid.remove(&view.number).unwrap_or_default();
        if source.is_none() || laid.source != source {
            let mut painter = Painter {
                store: &mut *self.store,
                pen: &mut *self.pen,
                grid,
                cut,
                colours,
                flicker,
                has_keys,
                left_out,
            };
            painter.paint(view.screen, &mut laid.cells)?;
            laid.source = source;
        }
        self.quads.extend_from_slice(&laid.cells.quads);
        self.halos.extend_from_slice(&laid.cells.halos);
        self.prompts(view, &laid.cells, live)?;
        self.laid.insert(view.number, laid);
        Ok(())
    }

    /// The outline of a terminal behind the front.
    fn edge(&mut self, [left, top, width, height]: [f32; 4], colour: Colour) {
        let thin = self.scene.layout.scale;
        for place in [
            [left, top, width, thin],
            [left, top + height - thin, width, thin],
            [left, top, thin, height],
            [left + width - thin, top, thin, height],
        ] {
            self.quads
                .push(Quad::plain(place, colour, 110, Paint::Solid));
        }
    }

    fn streak(&mut self, view: &View<'_>, streak: Streak) {
        let Some(cursor) = view.screen.cursor else {
            return;
        };
        let grid = view.room.grid;
        let [cell_width, cell_height] = grid.cell;
        let (from, to) = (
            grid.at(streak.from.0, streak.from.1),
            grid.at(cursor.column, cursor.row),
        );
        let steps = 10_u8; // constant: the look of the streak
        for step in 0..steps {
            let part = f32::from(step) / f32::from(steps);
            let next = f32::from(step + 1) / f32::from(steps);
            let along = |from: f32, to: f32, part: f32| from + (to - from) * part;
            let (left, right) = (along(from[0], to[0], part), along(from[0], to[0], next));
            let place = [
                left.min(right),
                along(from[1], to[1], part),
                (right - left).abs().max(cell_width * 0.5),
                cell_height,
            ];
            let alpha = whole(110.0 * next * (1.0 - streak.faded));
            let alpha = u8::try_from(alpha).unwrap_or(u8::MAX);
            self.quads
                .push(Quad::plain(place, view.letters, alpha, Paint::Solid));
        }
    }
}
