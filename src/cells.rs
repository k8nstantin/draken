//! Turns the cells of a screen into quads: backgrounds, halos, the cursor, letters and the lines on them.

use std::ops::Range;
use std::time::{Duration, Instant};

use crate::decode::Decode;
use crate::frame::{Paint, Quad};
use crate::prompt::{ARROWS, Apart, CELLS, MARK};
use crate::screen::{Cell, Cursor, CursorForm, Screen, Style};
use crate::store::{Cut, Face, Full, Kept, LetterKey, Pen, Store, Text};
use crate::theme::{Colour, Ink, Palette};
use crate::units::measure;

/// How strong the halo behind a letter is at most. constant: the look of the halo.
const HALO: u8 = 215;

/// Where the cells are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// The left top of the first cell in pixels.
    pub origin: [f32; 2],
    /// The size of a cell in whole pixels.
    pub cell: [f32; 2],
}

impl Grid {
    /// The left top of a cell.
    #[must_use]
    pub fn at(&self, column: usize, row: usize) -> [f32; 2] {
        [
            self.origin[0] + measure(column) * self.cell[0],
            self.origin[1] + measure(row) * self.cell[1],
        ]
    }
}

/// The colours of one terminal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colours {
    /// The 256 colours.
    pub palette: Palette,
    /// Its letters.
    pub letters: Colour,
    /// Its background.
    pub background: Colour,
}

impl Colours {
    /// The colours of a cell: its letter, and its background when it is not the terminal's own.
    #[must_use]
    pub fn inks(&self, cell: &Cell) -> (Colour, Option<Colour>) {
        let Self {
            palette,
            letters,
            background,
        } = *self;
        let mut ink = palette.colour(cell.ink, letters, background);
        let mut paper =
            (cell.paper != Ink::Paper).then(|| palette.colour(cell.paper, letters, background));
        if cell.style.has(Style::INVERSE) {
            (ink, paper) = (paper.unwrap_or(background), Some(ink));
        }
        if cell.style.has(Style::DIM) {
            ink = ink.toward(paper.unwrap_or(background), 0.4);
        }
        if cell.style.has(Style::SELECTED) {
            paper = Some(letters.toward(background, 0.68));
        }
        (ink, paper)
    }
}

/// The letters that have not settled, at a moment.
#[derive(Debug, Clone, Copy)]
pub struct Flicker<'a> {
    /// Since when each letter is there.
    pub decode: &'a Decode,
    /// The moment.
    pub now: Instant,
    /// How long a letter flickers.
    pub lasts: Duration,
}

/// The cells of a screen as quads.
#[derive(Debug, Clone, Default)]
pub struct Cells {
    /// Backgrounds, the place of the halos, the cursor and the letters, in the order they are drawn.
    pub quads: Vec<Quad>,
    /// The halo of each letter.
    pub halos: Vec<Quad>,
    /// The cells where a monster sits.
    pub marks: Vec<(usize, usize)>,
    /// The first cell of the arrows that were left out.
    pub arrows: Vec<(usize, usize)>,
}

/// What lies on top, sorted by kind, so that the graphics chip does not change its tools with every letter.
#[derive(Default)]
struct Upper {
    letters: Vec<Quad>,
    lines: Vec<Quad>,
    pictures: Vec<Quad>,
}

/// What one screen is painted with.
pub struct Painter<'a> {
    /// The letters drawn so far.
    pub store: &'a mut Store,
    /// Draws the ones that are missing.
    pub pen: &'a mut dyn Pen,
    /// Where the cells are.
    pub grid: Grid,
    /// The size of the letters.
    pub cut: Cut,
    /// The colours of the terminal.
    pub colours: Colours,
    /// The letters that have not settled.
    pub flicker: Option<Flicker<'a>>,
    /// Whether this is the terminal the keys go to: its cursor is solid, that of others an outline.
    pub has_keys: bool,
    /// The arrows that are drawn apart.
    pub left_out: Apart,
}

impl Painter<'_> {
    /// Paints a screen; what `cells` held before is gone.
    ///
    /// # Errors
    /// When the letter store is full: empty it and paint every screen of the frame again.
    pub fn paint(&mut self, screen: &Screen, cells: &mut Cells) -> Result<(), Full> {
        cells.quads.clear();
        cells.halos.clear();
        cells.marks.clear();
        cells.arrows.clear();
        for (row, line) in screen.lines().enumerate() {
            self.papers(row, line, &mut cells.quads);
        }
        let mut upper = Upper::default();
        upper.letters.reserve(screen.cells.len());
        for (row, line) in screen.lines().enumerate() {
            self.letters(screen, (row, line), cells, &mut upper)?;
        }
        if !cells.halos.is_empty() {
            cells.quads.push(self.shade(screen));
        }
        if let Some(cursor) = screen.cursor {
            self.cursor(screen, cursor, &mut cells.quads);
        }
        for part in [&mut upper.letters, &mut upper.lines, &mut upper.pictures] {
            cells.quads.append(part);
        }
        Ok(())
    }

    /// Where halos can be: the cells, and one around them.
    fn shade(&self, screen: &Screen) -> Quad {
        let ([x, y], [width, height]) = (self.grid.origin, self.grid.cell);
        let place = [
            x - width,
            y - height,
            measure(screen.columns + 2) * width,
            measure(screen.rows + 2) * height,
        ];
        Quad::plain(place, Colour::BLACK, 255, Paint::Shade)
    }

    /// The backgrounds of a row: one quad for neighbours of the same colour.
    fn papers(&self, row: usize, line: &[Cell], quads: &mut Vec<Quad>) {
        let [width, height] = self.grid.cell;
        let mut open: Option<(Colour, Quad)> = None;
        for (column, cell) in line.iter().enumerate() {
            let paper = self.colours.inks(cell).1;
            if let (Some((colour, quad)), Some(paper)) = (&mut open, paper)
                && *colour == paper
            {
                quad.place[2] += width;
                continue;
            }
            quads.extend(open.take().map(|(_, quad)| quad));
            open = paper.map(|paper| {
                let [x, y] = self.grid.at(column, row);
                (
                    paper,
                    Quad::plain([x, y, width, height], paper, 255, Paint::Paper),
                )
            });
        }
        quads.extend(open.map(|(_, quad)| quad));
    }

    /// The letters of a row with their halos and lines.
    fn letters(
        &mut self,
        screen: &Screen,
        (row, line): (usize, &[Cell]),
        cells: &mut Cells,
        upper: &mut Upper,
    ) -> Result<(), Full> {
        let mut apart = 0..0;
        for (column, cell) in line.iter().enumerate() {
            if cell.char == MARK {
                cells.marks.push((column, row));
                if self.left_out.takes((column, row))
                    && let Some(arrows) = arrows_after(line, column)
                {
                    cells.arrows.push((arrows.start, row));
                    apart = arrows;
                }
                continue;
            }
            if apart.contains(&column)
                || cell.style.has(Style::HIDDEN)
                || cell.style.has(Style::SPACER)
            {
                continue;
            }
            let (mut ink, paper) = self.colours.inks(cell);
            if self.has_keys
                && screen.cursor
                    == Some(Cursor {
                        column,
                        row,
                        form: CursorForm::Block,
                    })
            {
                ink = self.colours.background;
            }
            let at = self.grid.at(column, row);
            if let Some(kept) = self.find(screen, row * screen.columns + column, cell)? {
                let quad = letter_quad(kept, at, ink, Paint::Letter);
                if let Some(piece) = kept.halo.filter(|_| paper.is_none()) {
                    cells.halos.push(Quad {
                        piece,
                        ink: [0, 0, 0, HALO],
                        paint: Paint::Halo as u32,
                        ..quad
                    });
                }
                if kept.coloured {
                    upper.pictures.push(quad);
                } else {
                    upper.letters.push(quad);
                }
            }
            self.lines(cell, at, ink, &mut upper.lines);
        }
        Ok(())
    }

    fn find(&mut self, screen: &Screen, place: usize, cell: &Cell) -> Result<Option<Kept>, Full> {
        if cell.char == ' ' && !cell.style.has(Style::MARKED) {
            return Ok(None);
        }
        let flickering = self
            .flicker
            .and_then(|flicker| flicker.decode.shown(place, flicker.now, flicker.lasts));
        let text = match (
            flickering,
            screen
                .marked_at(place)
                .filter(|_| cell.style.has(Style::MARKED)),
        ) {
            (Some(char), _) => Text::One(char),
            (None, Some(marked)) => Text::Marked(marked.to_owned()),
            (None, None) => Text::One(cell.char),
        };
        let face = match (cell.style.has(Style::BOLD), cell.style.has(Style::ITALIC)) {
            (false, false) => Face::Regular,
            (true, false) => Face::Bold,
            (false, true) => Face::Italic,
            (true, true) => Face::BoldItalic,
        };
        let cells = if cell.style.has(Style::WIDE) { 2 } else { 1 };
        let cut = self.cut;
        let key = LetterKey {
            text,
            face,
            cells,
            cut,
        };
        self.store.find(&key, self.pen)
    }

    /// The lines under and through a letter.
    fn lines(&self, cell: &Cell, [x, y]: [f32; 2], ink: Colour, quads: &mut Vec<Quad>) {
        let [width, height] = self.grid.cell;
        let thin = (height / 16.0).floor().max(1.0);
        let mut line = |x: f32, y: f32, width: f32| {
            quads.push(Quad::plain([x, y, width, thin], ink, 255, Paint::Solid));
        };
        let wide = if cell.style.has(Style::WIDE) {
            width * 2.0
        } else {
            width
        };
        let low = y + height - thin * 2.0;
        if cell.style.has(Style::UNDERLINE) || cell.style.has(Style::DOUBLE_UNDERLINE) {
            line(x, low, wide);
        }
        if cell.style.has(Style::DOUBLE_UNDERLINE) {
            line(x, low - thin * 2.0, wide);
        }
        if cell.style.has(Style::BROKEN_UNDERLINE) {
            line(x, low, wide * 0.3);
            line(x + wide * 0.5, low, wide * 0.3);
        }
        if cell.style.has(Style::STRIKE) {
            line(x, y + (height * 0.52).round(), wide);
        }
    }

    fn cursor(&self, screen: &Screen, cursor: Cursor, quads: &mut Vec<Quad>) {
        let [x, y] = self.grid.at(cursor.column, cursor.row);
        let [cell_width, height] = self.grid.cell;
        let under = screen
            .cells
            .get(cursor.row * screen.columns + cursor.column);
        let wide = under.is_some_and(|cell| cell.style.has(Style::WIDE));
        let width = if wide { cell_width * 2.0 } else { cell_width };
        let thin = (height / 14.0).floor().max(1.0);
        let colour = self.colours.letters;
        let mut part = |place| quads.push(Quad::plain(place, colour, 255, Paint::Cursor));
        match if self.has_keys {
            cursor.form
        } else {
            CursorForm::Outline
        } {
            CursorForm::Block => part([x, y, width, height]),
            CursorForm::Underline => part([x, y + height - thin * 1.5, width, thin * 1.5]),
            CursorForm::Beam => part([x, y, thin, height]),
            CursorForm::Outline => {
                part([x, y, width, thin]);
                part([x, y + height - thin, width, thin]);
                part([x, y + thin, thin, height - thin * 2.0]);
                part([x + width - thin, y + thin, thin, height - thin * 2.0]);
            }
        }
    }
}

/// The columns of the arrows after the monster in a column, if they are all there: a narrow window breaks them apart.
fn arrows_after(line: &[Cell], mark: usize) -> Option<Range<usize>> {
    let start = mark + CELLS;
    let columns = start..start + ARROWS;
    line.get(columns.clone())?
        .iter()
        .all(|cell| cell.char == '>')
        .then_some(columns)
}

/// The quad of a kept letter in a cell.
#[must_use]
pub fn letter_quad(kept: Kept, [x, y]: [f32; 2], ink: Colour, paint: Paint) -> Quad {
    let [_, _, width, height] = kept.piece;
    let place = [
        x + kept.offset[0],
        y + kept.offset[1],
        f32::from(width),
        f32::from(height),
    ];
    let paint = if kept.coloured { Paint::Picture } else { paint };
    Quad {
        place,
        piece: kept.piece,
        ink: [ink.red, ink.green, ink.blue, 255],
        paint: paint as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{CellSize, Image};

    /// Draws every letter as a full cell; emoji in colour.
    struct Blocks;

    const CUT: Cut = Cut(150);

    impl Pen for Blocks {
        fn cell(&mut self, _: Cut) -> CellSize {
            CellSize {
                width: 10,
                height: 20,
            }
        }

        fn draw(&mut self, letter: &LetterKey) -> Option<Image> {
            let coloured = letter.text == Text::One('🐉');
            let width = 10 * u32::from(letter.cells);
            let bytes = if coloured { 4 } else { 1 };
            let pixels = vec![255; (width * 20 * bytes) as usize];
            Some(Image {
                left: 0,
                top: 0,
                width,
                height: 20,
                pixels,
                coloured,
            })
        }
    }

    const GREEN: Colour = Colour::hex(0x00_ff_41);

    fn screen(cells: &[Cell], columns: usize) -> Screen {
        Screen {
            columns,
            rows: cells.len() / columns,
            cells: cells.to_vec(),
            ..Screen::default()
        }
    }

    fn cell(char: char, style: Style) -> Cell {
        Cell {
            char,
            style,
            ..Cell::EMPTY
        }
    }

    fn painted(screen: &Screen, has_keys: bool) -> Cells {
        let mut cells = Cells::default();
        let mut painter = Painter {
            store: &mut Store::new(300),
            pen: &mut Blocks,
            grid: Grid {
                origin: [100.0, 50.0],
                cell: [10.0, 20.0],
            },
            cut: CUT,
            colours: Colours {
                palette: Palette::Draken,
                letters: GREEN,
                background: Colour::BLACK,
            },
            flicker: None,
            has_keys,
            left_out: Apart::None,
        };
        painter.paint(screen, &mut cells).unwrap();
        cells
    }

    fn of(quads: &[Quad], paint: Paint) -> Vec<[f32; 4]> {
        quads
            .iter()
            .filter(|quad| quad.paint == paint as u32)
            .map(|quad| quad.place)
            .collect()
    }

    #[test]
    fn letters_land_in_their_cells() {
        let wide = cell('漢', Style::WIDE);
        let cells = [
            cell('a', Style::PLAIN),
            wide,
            cell(' ', Style::SPACER),
            cell('─', Style::PLAIN),
            cell(' ', Style::PLAIN),
            cell('🐉', Style::WIDE),
        ];
        let Cells { quads, halos, .. } = painted(&screen(&cells, 3), true);
        let letters = of(&quads, Paint::Letter);
        assert_eq!(
            letters,
            [
                [100.0, 50.0, 10.0, 20.0],
                [110.0, 50.0, 20.0, 20.0],
                [100.0, 70.0, 10.0, 20.0]
            ]
        );
        assert_eq!(of(&quads, Paint::Picture), [[120.0, 70.0, 20.0, 20.0]]);
        assert_eq!(halos.len(), 3, "an emoji needs no halo");
    }

    #[test]
    fn a_letter_keeps_its_marks() {
        let mut one = screen(&[cell('e', Style::MARKED), cell('e', Style::PLAIN)], 2);
        one.marked.push((0, "e\u{301}".to_owned()));
        let mut asked = Vec::new();
        struct Asks<'a>(&'a mut Vec<Text>);
        impl Pen for Asks<'_> {
            fn cell(&mut self, cut: Cut) -> CellSize {
                Blocks.cell(cut)
            }

            fn draw(&mut self, letter: &LetterKey) -> Option<Image> {
                self.0.push(letter.text.clone());
                None
            }
        }
        let mut painter = Painter {
            store: &mut Store::new(300),
            pen: &mut Asks(&mut asked),
            grid: Grid {
                origin: [0.0, 0.0],
                cell: [10.0, 20.0],
            },
            cut: CUT,
            colours: Colours {
                palette: Palette::Draken,
                letters: GREEN,
                background: Colour::BLACK,
            },
            flicker: None,
            has_keys: true,
            left_out: Apart::None,
        };
        painter.paint(&one, &mut Cells::default()).unwrap();
        assert_eq!(asked, [Text::Marked("e\u{301}".to_owned()), Text::One('e')]);
    }

    #[test]
    fn the_terminals_own_background_is_not_painted_and_others_are_joined() {
        let red = Cell {
            paper: Ink::Listed(1),
            ..Cell::EMPTY
        };
        let black = Cell {
            paper: Ink::Listed(0),
            ..Cell::EMPTY
        };
        let Cells { quads, .. } = painted(&screen(&[red, red, Cell::EMPTY, black], 4), true);
        assert_eq!(
            of(&quads, Paint::Paper),
            [[100.0, 50.0, 20.0, 20.0], [130.0, 50.0, 10.0, 20.0]]
        );
    }

    #[test]
    fn inverse_and_selected_cells_are_solid() {
        let Cells { quads, .. } = painted(
            &screen(&[cell('a', Style::INVERSE), cell('b', Style::SELECTED)], 2),
            true,
        );
        let papers: Vec<_> = quads
            .iter()
            .filter(|quad| quad.paint == Paint::Paper as u32)
            .map(|quad| quad.ink)
            .collect();
        assert_eq!(papers, [[0, 255, 65, 255], [0, 82, 21, 255]]);
        let letters: Vec<_> = quads
            .iter()
            .filter(|quad| quad.paint == Paint::Letter as u32)
            .map(|quad| quad.ink)
            .collect();
        assert_eq!(letters, [[0, 0, 0, 255], [0, 255, 65, 255]]);
    }

    #[test]
    fn the_cursor_is_solid_only_where_the_keys_go() {
        let mut one = screen(&[cell('a', Style::PLAIN), cell('b', Style::PLAIN)], 2);
        one.cursor = Some(Cursor {
            column: 1,
            row: 0,
            form: CursorForm::Block,
        });
        let Cells { quads, .. } = painted(&one, true);
        assert_eq!(of(&quads, Paint::Cursor), [[110.0, 50.0, 10.0, 20.0]]);
        let under = quads
            .iter()
            .rfind(|quad| quad.paint == Paint::Letter as u32)
            .unwrap();
        assert_eq!(under.ink, [0, 0, 0, 255], "the letter under it is cut out");
        let Cells { quads, .. } = painted(&one, false);
        assert_eq!(of(&quads, Paint::Cursor).len(), 4);
    }

    #[test]
    fn the_monster_has_a_place_and_no_letter() {
        let Cells { quads, marks, .. } = painted(
            &screen(&[cell('~', Style::PLAIN), cell(MARK, Style::PLAIN)], 2),
            true,
        );
        assert_eq!(marks, [(1, 0)]);
        assert_eq!(of(&quads, Paint::Letter).len(), 1);
    }

    #[test]
    fn lines_go_under_and_through_and_hidden_letters_stay_hidden() {
        let count = |style| {
            of(
                &painted(&screen(&[cell('a', style)], 1), true).quads,
                Paint::Solid,
            )
            .len()
        };
        assert_eq!(count(Style::PLAIN), 0);
        assert_eq!(count(Style::UNDERLINE), 1);
        assert_eq!(count(Style::DOUBLE_UNDERLINE), 2);
        assert_eq!(count(Style::BROKEN_UNDERLINE), 2);
        assert_eq!(count(Style::STRIKE.with(Style::UNDERLINE)), 2);
        assert!(
            painted(&screen(&[cell('a', Style::HIDDEN)], 1), true)
                .quads
                .is_empty()
        );
    }
}
