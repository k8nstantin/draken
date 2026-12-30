//! One terminal of a frame: its background, rain, cells, streak and title.

use super::{Composer, Shower, Streak, View, called};
use crate::cells::{Colours, Flicker, Painter};
use crate::frame::{Paint, Quad};
use crate::prompt::live_mark;
use crate::sheet::shortened;
use crate::stack::Place;
use crate::stock::Source;
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{floor, whole};

impl Composer<'_> {
    pub(super) fn terminal(&mut self, view: &View<'_>, place: Place) -> Result<(), Full> {
        let scene = self.scene;
        let selected = scene.selected == Some(view.number);
        for ground in &view.site.grounds {
            let ground = Quad::plain(*ground, view.background, 255, Paint::Background);
            self.quads.push(ground);
        }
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
            self.edge(view.letters);
        }
        self.cells(view, selected)?;
        if let Some(streak) = scene.streak.filter(|_| selected) {
            self.streak(view, streak);
        }
        self.title(view, place.depth)
    }

    /// The cells, and the monsters and their signs among them. What a screen has beyond its room is left out: one that
    /// is open on the phone may be larger than its place here.
    fn cells(&mut self, view: &View<'_>, selected: bool) -> Result<(), Full> {
        let (columns, rows) = (view.room.columns, view.room.rows);
        if view.screen.columns <= columns && view.screen.rows <= rows {
            return self.all_cells(view, selected);
        }
        let screen = &view.screen.left_top(columns, rows);
        let edition = None;
        let view = View {
            screen,
            edition,
            ..view.clone()
        };
        self.all_cells(&view, selected)
    }

    /// All cells of a view. A screen that did not change is not laid out again.
    fn all_cells(&mut self, view: &View<'_>, selected: bool) -> Result<(), Full> {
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
            palette: view.palette,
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
            });
        // safe-because: it is an Option, no error; a terminal without a kept screen gets an empty one, filled below
        let mut laid = self.laid.remove(&view.number).unwrap_or_default();
        if !laid.follows(source.as_ref()) {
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
    fn edge(&mut self, colour: Colour) {
        let [width, height] = self.scene.layout.window;
        let thin = self.scene.layout.scale;
        for place in [
            [0.0, 0.0, width, thin],
            [0.0, height - thin, width, thin],
            [0.0, 0.0, thin, height],
            [width - thin, 0.0, thin, height],
        ] {
            self.quads
                .push(Quad::plain(place, colour, 110, Paint::Solid));
        }
    }

    /// The name and the size in the bar: of each split, and else of the terminal in front only.
    fn title(&mut self, view: &View<'_>, depth: f32) -> Result<(), Full> {
        let strength = 0.75 * (1.0 - depth);
        if strength <= 0.0 {
            return Ok(());
        }
        let [cell_width, cell_height] = self.scene.own.cell;
        let [left, top, wide, high] = self.words(view);
        let size = format!("  {} x {}", view.room.columns, view.room.rows);
        let most = floor(wide / cell_width);
        // The name gives way to the size, which is short, and the size to the word that says what it is.
        let word = called(view.site.is_split, view.number);
        let for_name = most.saturating_sub(size.len()).max(word.len());
        let name = shortened(format!("{word}  {}", view.title), for_name);
        let text = shortened(name + &size, most);
        self.line(
            &text,
            [left, top + (high - cell_height) / 2.0],
            (view.letters, strength, Paint::Letter),
        )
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
