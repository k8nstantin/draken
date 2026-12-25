//! The preview: pictures of terminals and splits, with the real cells in smaller letters.

use super::monsters::Shown;
use super::{Composer, View};
use crate::cells::{Cells, Colours, Grid, Painter};
use crate::fire::outline;
use crate::frame::{Paint, Quad};
use crate::layout::{Layout, Room};
use crate::look::Print;
use crate::monster::{Spot, draw};
use crate::prompt::{Apart, CELLS, live_mark};
use crate::roll::dark;
use crate::screen::{Cursor, Screen};
use crate::sheet::shortened;
use crate::sprites::{HIGH, WIDE};
use crate::stock::{Laid, Source};
use crate::store::{Cut, Full};
use crate::theme::Colour;
use crate::units::{floor, measure, whole};

/// How high the head of a picture is, in heights of a letter. constant: the look of the preview.
pub const HEAD: f32 = 1.6;
/// How dark the window is behind the pictures, of 255. constant: the look of the preview.
const VEIL: u8 = 150;
/// The room beside the letters of one split in its picture, in letters. constant: see `VEIL`.
const BESIDE: f32 = 0.6;

/// How many rows of a screen are left out at the top, and how many are drawn below them.
type Rows = (usize, usize);

/// How what a picture shows stands in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// As in the window it is in, below its strip.
    Window(Layout),
    /// One alone: its last rows, as many as there is room for.
    Alone,
}

/// What a picture shows.
pub struct Pictured<'a> {
    /// How that stands.
    pub shape: Shape,
    /// Each one in it, with its room in the window.
    pub views: Vec<View<'a>>,
    /// What stands in its head.
    pub name: String,
    /// Whose monster and colour the head has: the terminal itself also when a split of it fills the window.
    pub head: View<'a>,
    /// What is said of it at the end of the head.
    pub says: String,
    /// Whether an agent in it waits for the operator.
    pub calls: bool,
}

/// A picture and where it stands.
pub struct Shot<'a> {
    /// Left, top, width and height in pixels.
    pub place: [f32; 4],
    /// How far it is from the chosen one.
    pub away: usize,
    /// What it shows.
    pub shows: &'a Pictured<'a>,
    /// How many of its small screens are drawn with their text; the others are empty.
    pub texts: usize,
}

impl Composer<'_> {
    /// The pictures over the window, the chosen one last.
    pub(super) fn roll(&mut self) -> Result<(), Full> {
        let Some(shots) = self.scene.roll else {
            return Ok(());
        };
        let layout = self.scene.layout;
        let [left, _, wide, _] = layout.inside();
        let top = layout.strip();
        let veil = [left, top, wide, layout.window[1] - layout.edge - top];
        self.quads
            .push(Quad::plain(veil, Colour::BLACK, VEIL, Paint::Always));
        for (index, shot) in shots.iter().enumerate() {
            let nearer = shots.iter().skip(index + 1).map(|shot| shot.place);
            self.shot(shot, open_rows(shot.place, nearer))?;
        }
        Ok(())
    }

    fn shot(&mut self, shot: &Shot<'_>, open: [f32; 2]) -> Result<(), Full> {
        let Shot {
            place, away, shows, ..
        } = *shot;
        let head = &shows.head;
        let [left, top, wide, high] = place;
        let (scale, cell) = (self.scene.layout.scale, self.scene.own.cell);
        let ground = Quad::plain(place, head.letters.hollow(), 255, Paint::Always);
        self.quads.push(ground);
        let above = (cell[1] * HEAD).round();
        let inner = [
            left + scale,
            top + above,
            (wide - 2.0 * scale).max(0.0),
            (high - above - scale).max(0.0),
        ];
        for (index, view) in shows.views.iter().enumerate() {
            let (small, rows) = match shows.shape {
                Shape::Window(layout) => (smaller(view, &layout, inner), (0, view.screen.rows)),
                Shape::Alone => last_rows(view, inner),
            };
            let rows = rows_between(&small.room.grid, open, rows);
            self.small_screen(&small, (index < shot.texts).then_some(rows))?;
        }
        self.head(shows, head, [left, top, wide, above])?;
        let shade = u8::try_from(whole(255.0 * dark(away))).unwrap_or(u8::MAX);
        if shade > 0 {
            self.quads
                .push(Quad::plain(place, Colour::BLACK, shade, Paint::Always));
        }
        let ink = if shows.calls {
            Colour::ALARM
        } else {
            head.letters
        };
        let thick = if away == 0 { 2.0 * scale } else { scale };
        outline(place, thick, ink, 255, &mut self.quads);
        Ok(())
    }

    /// The monster, the name, and what is said of it.
    fn head(
        &mut self,
        shows: &Pictured<'_>,
        view: &View<'_>,
        [left, top, wide, high]: [f32; 4],
    ) -> Result<(), Full> {
        let cell = self.scene.own.cell;
        let pixel = high * 0.8 / measure(HIGH);
        let face = [
            left + cell[0] * 0.6,
            top + (high - pixel * measure(HIGH)) / 2.0,
        ];
        let spot = Spot {
            at: face,
            pixel,
            alpha: 255,
            paint: Paint::Always,
        };
        draw(&self.pose(view, Shown::Alive), spot, &mut self.quads);
        let from = face[0] + pixel * measure(WIDE) + cell[0];
        let to = left + wide - cell[0];
        let row = top + ((high - cell[1]) / 2.0).round();
        let (says, ink) = if shows.calls {
            ("needs you", Colour::ALARM)
        } else {
            (shows.says.as_str(), view.letters.toward(Colour::BLACK, 0.3))
        };
        let most = floor((to - from).max(0.0) / cell[0]);
        // The name goes on where what is said ends; in a narrow picture that gives way first.
        let count = says.chars().count();
        let is_wide = most > count + 4;
        let name = shortened(
            shows.name.clone(),
            if is_wide { most - count - 2 } else { most },
        );
        self.line(&name, [from, row], (view.letters, 1.0, Paint::Notice))?;
        if is_wide {
            let at = to - measure(count) * cell[0];
            self.line(says, [at, row], (ink, 1.0, Paint::Notice))?;
        }
        Ok(())
    }

    /// One small screen: its background, its cells and its monsters. Of its rows only these are drawn, and none when it
    /// is one too many.
    fn small_screen(&mut self, view: &View<'_>, rows: Option<Rows>) -> Result<(), Full> {
        let ground = Quad::plain(view.room.place, view.background, 255, Paint::Always);
        self.quads.push(ground);
        if let Some(rows) = rows {
            self.small_cells(view, rows)?;
        }
        let line = if view.calls {
            Colour::ALARM
        } else {
            view.letters.toward(Colour::BLACK, 0.55)
        };
        let thin = self.scene.layout.scale;
        outline(view.room.place, thin, line, 255, &mut self.quads);
        Ok(())
    }

    fn colours(&self, view: &View<'_>) -> Colours {
        Colours {
            palette: self.scene.config.palette,
            letters: view.letters,
            background: view.background,
        }
    }

    /// Lays out these rows of a small screen.
    fn lay(
        &mut self,
        view: &View<'_>,
        (rows, left_out): (Rows, Apart),
        cells: &mut Cells,
    ) -> Result<(), Full> {
        let colours = self.colours(view);
        let mut painter = Painter {
            store: &mut *self.store,
            pen: &mut *self.pen,
            grid: view.room.grid,
            cut: view.print.cut,
            colours,
            flicker: None,
            has_keys: false,
            left_out,
        };
        painter.paint(&rows_of(view.screen, rows), cells)?;
        // The background is solid here: a halo would show nothing, and its place would lie over the letters.
        cells.quads.retain(|quad| quad.paint != Paint::Shade as u32);
        for quad in &mut cells.quads {
            // On whole pixels small letters stay sharp.
            let [x, y, wide, high] = quad.place;
            quad.place = [x.round(), y.round(), wide, high];
        }
        Ok(())
    }

    /// Puts the monsters of prompts gone by among the cells: they never move. Only the one of the prompt in use is left.
    fn lay_asleep(
        &mut self,
        view: &View<'_>,
        cells: &mut Cells,
        live: Option<(usize, usize)>,
    ) -> Result<(), Full> {
        let sign = live.map(|(column, row)| (column + CELLS, row));
        let part = |all: &mut Vec<_>, live| -> (Vec<_>, Vec<_>) {
            let all = std::mem::take(all).into_iter();
            all.partition(|one| Some(*one) == live)
        };
        let (mark, marks) = part(&mut cells.marks, live);
        let (arrow, arrows) = part(&mut cells.arrows, sign);
        let asleep = Cells {
            marks,
            arrows,
            ..Cells::default()
        };
        let before = self.quads.len();
        self.prompts(view, &asleep, live)?;
        cells.quads.extend(self.quads.drain(before..));
        (cells.marks, cells.arrows) = (mark, arrow);
        Ok(())
    }

    /// The cells of a small screen, and the monsters among them. What did not change since the last frame is not laid
    /// out again: on the largest screen that took 5 ms of each frame.
    fn small_cells(&mut self, view: &View<'_>, rows: Rows) -> Result<(), Full> {
        let (skipped, count) = rows;
        let live = live_mark(view.screen).and_then(|(column, row)| {
            let row = row.checked_sub(skipped).filter(|row| *row < count)?;
            Some((column, row))
        });
        let grid = Grid {
            origin: view.room.grid.at(0, skipped),
            ..view.room.grid
        };
        let view = &View {
            room: Room { grid, ..view.room },
            letters_level: 1.0,
            ..*view
        };
        let (cut, left_out) = (view.print.cut, self.apart(view, live));
        let source = view.edition.map(|edition| Source {
            edition,
            rows,
            grid,
            cut,
            colours: self.colours(view),
            has_keys: false,
            left_out,
            asleep: Some(view.kind),
        });
        let old = view.edition.and_then(|one| self.old_small.remove(&one));
        let old = old.filter(|laid| laid.source == source);
        let laid = if let Some(laid) = old {
            laid
        } else {
            let mut cells = Cells::default();
            self.lay(view, (rows, left_out), &mut cells)?;
            self.lay_asleep(view, &mut cells, live)?;
            Laid { source, cells }
        };
        self.quads.extend_from_slice(&laid.cells.quads);
        self.prompts(view, &laid.cells, live)?;
        if let Some(edition) = view.edition {
            self.small.insert(edition, laid);
        }
        Ok(())
    }
}

/// The same letters so much smaller.
fn print_of(print: Print, scale: f32) -> Print {
    Print {
        points: print.points * scale,
        cut: Cut::of(print.cut.pixels() * scale),
        cell: print.cell.map(|side| side * scale),
    }
}

/// One of a window as it stands in the picture of that window.
fn smaller<'a>(view: &View<'a>, layout: &Layout, into: [f32; 4]) -> View<'a> {
    let [left, top, wide, high] = into;
    let strip = layout.strip();
    let below = (layout.window[1] - strip).max(1.0);
    let scale = (wide / layout.window[0].max(1.0)).min(high / below);
    let from = [
        left + (wide - layout.window[0] * scale) / 2.0,
        top + (high - below * scale) / 2.0,
    ];
    let at = |x: f32, y: f32| [from[0] + x * scale, from[1] + (y - strip).max(0.0) * scale];
    let Room {
        place: [x, y, w, h],
        grid,
        ..
    } = view.room;
    let (first, last) = (at(x, y), at(x + w, y + h));
    let print = print_of(view.print, scale);
    View {
        room: Room {
            place: [first[0], first[1], last[0] - first[0], last[1] - first[1]],
            grid: Grid {
                origin: at(grid.origin[0], grid.origin[1]),
                cell: print.cell,
            },
            ..view.room
        },
        print,
        ..*view
    }
}

/// From where to where a picture is seen, up and down: nearer ones, which are wider, cover the rest.
fn open_rows(
    [left, top, wide, high]: [f32; 4],
    nearer: impl Iterator<Item = [f32; 4]>,
) -> [f32; 2] {
    let [mut from, mut to] = [top, top + high];
    for [x, y, w, h] in nearer {
        if x > left || x + w < left + wide {
            continue;
        }
        if y <= from {
            from = from.max(y + h);
        } else if y + h >= to {
            to = to.min(y);
        }
    }
    [from, to]
}

/// Which of these rows are in what is seen. A monster is two rows high, so one more is taken on
/// both sides.
fn rows_between(grid: &Grid, [from, to]: [f32; 2], (skipped, count): Rows) -> Rows {
    let row = |y: f32| floor(((y - grid.origin[1]) / grid.cell[1].max(1.0)).max(0.0));
    let first = row(from).saturating_sub(1).clamp(skipped, skipped + count);
    let end = (row(to.max(from)) + 2).clamp(first, skipped + count);
    (first, end - first)
}

/// Some rows of a screen.
fn rows_of(screen: &Screen, (skipped, count): Rows) -> Screen {
    let lines = screen.lines().skip(skipped).take(count);
    let cells: Vec<_> = lines.flatten().copied().collect();
    let before = skipped * screen.columns;
    let marked = screen.marked.iter().filter_map(|(at, text)| {
        let at = at.checked_sub(before)?;
        (at < cells.len()).then(|| (at, text.clone()))
    });
    Screen {
        columns: screen.columns,
        rows: cells.len() / screen.columns.max(1),
        marked: marked.collect(),
        cursor: screen.cursor.and_then(|cursor| {
            let row = cursor.row.checked_sub(skipped).filter(|row| *row < count)?;
            Some(Cursor { row, ..cursor })
        }),
        modes: screen.modes,
        scrolled_back: screen.scrolled_back,
        held: screen.held,
        cells,
    }
}

/// The last rows of one alone, as many as there is room for, and as large as all its columns fit.
fn last_rows<'a>(view: &View<'a>, into: [f32; 4]) -> (View<'a>, Rows) {
    let [left, top, wide, high] = into;
    let screen = view.screen;
    let cell = view.print.cell;
    let needed = (measure(screen.columns) + 2.0 * BESIDE) * cell[0];
    let scale = (wide / needed.max(1.0)).min(1.0);
    let print = print_of(view.print, scale);
    let fit = floor(high / print.cell[1].max(1.0) - BESIDE);
    let is_used = |line: &[crate::screen::Cell]| line.iter().any(|cell| cell.char != ' ');
    let text = screen.lines().enumerate();
    let text = text.filter(|(_, line)| is_used(line)).last();
    let used = text.map_or(0, |(row, _)| row + 1);
    let used = used.max(screen.cursor.map_or(0, |cursor| cursor.row + 1));
    let skipped = used.saturating_sub(fit);
    let count = fit.min(screen.rows.saturating_sub(skipped));
    let small = View {
        room: Room {
            place: into,
            grid: Grid {
                origin: [
                    left + BESIDE * print.cell[0],
                    top + (BESIDE * 0.5 - measure(skipped)) * print.cell[1],
                ],
                cell: print.cell,
            },
            columns: screen.columns,
            rows: screen.rows,
        },
        print,
        ..*view
    };
    (small, (skipped, count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_a_picture_only_what_the_nearer_ones_leave_free_is_seen() {
        let (middle, chosen) = ([100.0, 200.0, 800.0, 400.0], [50.0, 300.0, 900.0, 400.0]);
        let above = [200.0, 100.0, 600.0, 300.0];
        let below = [200.0, 500.0, 600.0, 300.0];
        let all = || [middle, chosen].into_iter();
        assert_eq!(open_rows(above, all()), [100.0, 200.0]);
        assert_eq!(open_rows(below, all()), [700.0, 800.0]);
        assert_eq!(open_rows(chosen, std::iter::empty()), [300.0, 700.0]);
        // A narrower one covers nothing wholly, and one that is covered wholly has no rows left.
        assert_eq!(open_rows(middle, [above].into_iter()), [200.0, 600.0]);
        let [from, to] = open_rows([200.0, 350.0, 600.0, 100.0], all());
        assert!(from >= to, "{from} {to}");
    }

    #[test]
    fn a_row_more_is_drawn_on_both_sides_and_none_beyond_the_screen() {
        let grid = Grid {
            origin: [0.0, 50.0],
            cell: [5.0, 10.0],
        };
        // Row 5 begins at 100, and row 10 ends at 160.
        assert_eq!(rows_between(&grid, [100.0, 159.0], (0, 30)), (4, 8));
        assert_eq!(rows_between(&grid, [0.0, 70.0], (0, 30)), (0, 4));
        assert_eq!(rows_between(&grid, [300.0, 900.0], (0, 30)), (24, 6));
        assert_eq!(rows_between(&grid, [900.0, 300.0], (0, 30)), (30, 0));
        // Of one alone the rows above its last ones are not there at all.
        assert_eq!(rows_between(&grid, [100.0, 159.0], (5, 25)), (5, 7));
    }
}
