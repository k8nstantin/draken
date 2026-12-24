//! Screens made from plain text.

use draken::prompt::MARK;
use draken::screen::{Cell, Cursor, CursorForm, Screen, Style};
use draken::theme::Ink;

/// A screen that shows these lines. `^` in a line stands for the monster and the five cells beside it.
pub fn screen(columns: usize, rows: usize, lines: &[&str]) -> Screen {
    let mut cells = vec![Cell::EMPTY; columns * rows];
    let mut end = (0, 0);
    for (row, line) in lines.iter().enumerate() {
        let mut column = 0;
        for char in line.chars() {
            let (char, wide) = if char == '^' { (MARK, 6) } else { (char, 1) };
            cells[row * columns + column] = Cell {
                char,
                ink: Ink::Letters,
                paper: Ink::Paper,
                style: Style::PLAIN,
            };
            column += wide;
        }
        end = (column, row);
    }
    let cursor = Some(Cursor {
        column: end.0,
        row: end.1,
        form: CursorForm::Block,
    });
    Screen {
        columns,
        rows,
        cells,
        cursor,
        ..Screen::default()
    }
}
