//! What is emptied before a terminal gets another width while its shell waits at the prompt.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Cell;

use crate::rows::goes_on;

/// Empties the rows of the line with the cursor, from its first to its last, and puts the cursor into the first column.
///
/// The shell draws them again when it hears of the new width. It goes up by as many rows as they had, and wipes all
/// from there: had they become fewer, that would be output. Empty rows do not wrap, so their number stays.
pub fn empty_prompt<T: EventListener>(term: &mut Term<T>) {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return;
    }
    let (Line(top), Line(bottom)) = (term.topmost_line(), term.bottommost_line());
    let grid = term.grid_mut();
    let Line(at) = grid.cursor.point.line;
    let (mut first, mut last) = (at, at);
    while first > top && goes_on(&grid[Line(first - 1)]) {
        first -= 1;
    }
    while last < bottom && goes_on(&grid[Line(last)]) {
        last += 1;
    }
    let empty = Cell::default();
    for line in first..=last {
        grid[Line(line)].reset(&empty);
    }
    grid.cursor.point.column = Column(0);
    grid.cursor.input_needs_wrap = false;
}
