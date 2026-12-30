//! What one terminal shows: a copy of its visible cells, free of the engine they come from.

use crate::theme::Ink;

/// What a cell is besides its letter and colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Style(u16);

impl Style {
    /// Nothing special.
    pub const PLAIN: Self = Self(0);
    /// Bold.
    pub const BOLD: Self = Self(1);
    /// Slanted.
    pub const ITALIC: Self = Self(1 << 1);
    /// One line under it.
    pub const UNDERLINE: Self = Self(1 << 2);
    /// Two lines under it.
    pub const DOUBLE_UNDERLINE: Self = Self(1 << 3);
    /// A wavy, dotted or dashed line under it.
    pub const BROKEN_UNDERLINE: Self = Self(1 << 4);
    /// A line through it.
    pub const STRIKE: Self = Self(1 << 5);
    /// Letter and background colours swapped.
    pub const INVERSE: Self = Self(1 << 6);
    /// Not to be shown.
    pub const HIDDEN: Self = Self(1 << 7);
    /// Fainter.
    pub const DIM: Self = Self(1 << 8);
    /// A letter two cells wide.
    pub const WIDE: Self = Self(1 << 9);
    /// The second cell of a wide letter.
    pub const SPACER: Self = Self(1 << 10);
    /// Selected by the operator.
    pub const SELECTED: Self = Self(1 << 11);
    /// The letter has marks on it, held in `Screen::marked`.
    pub const MARKED: Self = Self(1 << 12);

    /// Both together.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether all of the other is in it.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// One cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Its letter.
    pub char: char,
    /// The colour of the letter.
    pub ink: Ink,
    /// The colour behind it.
    pub paper: Ink,
    /// What it is besides.
    pub style: Style,
}

impl Cell {
    /// Nothing on the terminal's own background.
    pub const EMPTY: Self = Self {
        char: ' ',
        ink: Ink::Letters,
        paper: Ink::Paper,
        style: Style::PLAIN,
    };
}

/// The form of the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorForm {
    /// The whole cell.
    Block,
    /// A line under the letter.
    Underline,
    /// A line before the letter.
    Beam,
    /// The outline of the cell.
    Outline,
}

/// Where the cursor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    /// Its column.
    pub column: usize,
    /// Its row on the screen.
    pub row: usize,
    /// Its form.
    pub form: CursorForm,
}

/// What the program in the terminal switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modes {
    /// What it asked of the keyboard.
    pub keys: crate::keys::KeyModes,
    /// Which mouse events it asked for.
    pub mouse: crate::mouse::Asked,
    /// How it wants them written.
    pub mouse_writing: crate::mouse::Writing,
    /// It takes the whole screen, like vim and less.
    pub full_screen: bool,
    /// It wants a paste wrapped in marks.
    pub wrapped_paste: bool,
    /// It wants to know when the window comes to the front or leaves it.
    pub wants_focus: bool,
}

/// Tells a screen from every other: the program that fills it, and how often it has changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edition {
    /// The program, by the number its start had.
    pub program: u64,
    /// How often the screen has changed since.
    pub changes: u64,
}

/// A copy of what is visible.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Screen {
    /// How many columns.
    pub columns: usize,
    /// How many rows.
    pub rows: usize,
    /// The cells, row by row.
    pub cells: Vec<Cell>,
    /// The letters that carry marks, with their place among the cells.
    pub marked: Vec<(usize, String)>,
    /// The cursor, when it is on the screen and not hidden.
    pub cursor: Option<Cursor>,
    /// What the program switched on.
    pub modes: Modes,
    /// How many rows the operator scrolled back. Of the lines on the disk each counts as one.
    pub scrolled_back: usize,
    /// How far back there is anything, counted the same way.
    pub held: usize,
}

impl Screen {
    /// The cells of each row.
    pub fn lines(&self) -> impl Iterator<Item = &[Cell]> {
        self.cells.chunks(self.columns.max(1))
    }

    /// The part of it that so many columns and rows from the left top show.
    #[must_use]
    pub fn left_top(&self, columns: usize, rows: usize) -> Self {
        let columns = columns.min(self.columns);
        let lines = self.lines().take(rows);
        let cells: Vec<Cell> = lines
            .flat_map(|line| line.iter().take(columns).copied())
            .collect();
        let marked = self.marked.iter().filter_map(|(at, text)| {
            let (row, column) = (at / self.columns.max(1), at % self.columns.max(1));
            (row < rows && column < columns).then(|| (row * columns + column, text.clone()))
        });
        Self {
            columns,
            rows: rows.min(self.rows),
            cells,
            marked: marked.collect(),
            cursor: self
                .cursor
                .filter(|cursor| cursor.column < columns && cursor.row < rows),
            ..*self
        }
    }

    /// The letter at a place with the marks on it.
    #[must_use]
    pub fn marked_at(&self, place: usize) -> Option<&str> {
        self.marked
            .iter()
            .find(|(at, _)| *at == place)
            .map(|(_, text)| text.as_str())
    }

    /// A fingerprint of each row's letters; 0 for a row with none.
    pub fn fingerprints(&self, into: &mut Vec<u64>) {
        into.clear();
        into.extend(self.lines().map(|line| {
            let mut print = 0_u64;
            for (column, cell) in line.iter().enumerate().filter(|(_, cell)| cell.char != ' ') {
                let letter = u64::from(u32::from(cell.char)) << 16 | (column as u64 & 0xffff);
                print = (print ^ letter)
                    .wrapping_mul(0x0100_0000_01b3)
                    .rotate_left(23)
                    | 1;
            }
            print
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(lines: &[&str]) -> Screen {
        let columns = lines[0].chars().count();
        let cells = lines
            .concat()
            .chars()
            .map(|char| Cell {
                char,
                ..Cell::EMPTY
            })
            .collect();
        Screen {
            columns,
            rows: lines.len(),
            cells,
            ..Screen::default()
        }
    }

    #[test]
    fn a_row_is_known_by_its_letters_and_their_places() {
        let mut prints = Vec::new();
        screen(&["ab ", " ab", "   ", "ab ", "ba "]).fingerprints(&mut prints);
        assert_eq!(prints[0], prints[3]);
        assert_eq!(prints[2], 0);
        assert!(prints[0] != prints[1] && prints[0] != prints[4] && prints[0] != 0);
    }
}
