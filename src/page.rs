//! A block of old lines laid out at today's width, to look at in place of what the engine holds.

use alacritty_terminal::Term;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::grid::{Dimensions, Scroll as GridScroll};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::Config;
use alacritty_terminal::vte::ansi::{Handler, Processor};

use crate::copying::Dims;
use crate::rows::CUT;

/// The most rows of a page. constant: more than a block has at the smallest width.
const ROWS: usize = 1_000_000;

/// Where the lines in the engine's memory begin in a block that reaches them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seam {
    /// The first of them.
    pub line: u64,
    /// How many rows were taken out of the engine's memory before it.
    pub taken: u64,
}

/// The lines of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lines {
    /// The number of the first one.
    pub first: u64,
    /// All of them, with their colours.
    pub text: Vec<u8>,
    /// Where they go on in memory, if they reach it.
    pub seam: Option<Seam>,
}

/// A row, by the number of its line and its place in that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// The line.
    pub line: u64,
    /// Which of its rows.
    pub row: usize,
}

/// The page. Its rows are counted from its first one.
pub struct Page {
    lines: Lines,
    term: Term<VoidListener>,
    /// The row in which each line begins.
    starts: Vec<usize>,
}

impl Page {
    /// Lays lines out. It shows the last of them.
    #[must_use]
    pub fn new(lines: Lines, dims: Dims) -> Self {
        let (term, starts) = lay_out(&lines.text, dims);
        Self {
            lines,
            term,
            starts,
        }
    }

    /// Lays the same lines out for another size; the top row stays, as far as its line allows.
    pub fn resize(&mut self, dims: Dims) {
        let top = self.spot(self.top());
        (self.term, self.starts) = lay_out(&self.lines.text, dims);
        self.show(self.row(top));
    }

    /// What it shows, as the engine holds it.
    #[must_use]
    pub const fn term(&self) -> &Term<VoidListener> {
        &self.term
    }

    /// The same, to select in.
    pub const fn term_mut(&mut self) -> &mut Term<VoidListener> {
        &mut self.term
    }

    /// The first row on the screen.
    #[must_use]
    pub fn top(&self) -> usize {
        let back = self.term.grid().display_offset();
        self.last().saturating_sub(back)
    }

    /// The first row on the screen when it shows the last of its lines.
    #[must_use]
    pub fn last(&self) -> usize {
        self.term.history_size()
    }

    /// Shows its rows from this one on.
    pub fn show(&mut self, top: usize) {
        let far = |rows: usize| i32::try_from(rows).unwrap_or(i32::MAX);
        let by = far(self.top()) - far(top.min(self.last()));
        self.term.scroll_display(GridScroll::Delta(by));
    }

    /// The line of a row.
    #[must_use]
    pub fn spot(&self, row: usize) -> Spot {
        let after = self.starts.partition_point(|start| *start <= row);
        let place = after.saturating_sub(1);
        let start = self.starts.get(place).copied().unwrap_or(0);
        Spot {
            line: self.lines.first + place as u64,
            row: row - start.min(row),
        }
    }

    /// The row of a line. One that is not here is taken for the nearest that is.
    #[must_use]
    pub fn row(&self, spot: Spot) -> usize {
        let Some(place) = spot.line.checked_sub(self.lines.first) else {
            return 0;
        };
        let mut starts = self
            .starts
            .iter()
            .skip(usize::try_from(place).unwrap_or(usize::MAX));
        let Some(start) = starts.next() else {
            return self.last();
        };
        let next = starts.next().map_or(usize::MAX, |next| next - 1);
        (start + spot.row).min(next)
    }

    /// Whether a line is here.
    #[must_use]
    pub fn holds(&self, line: u64) -> bool {
        let long = self.starts.len() as u64;
        (self.lines.first..self.lines.first + long).contains(&line)
    }

    /// The number of its first line.
    #[must_use]
    pub const fn first(&self) -> u64 {
        self.lines.first
    }

    /// The row at which the engine's memory began, and how many rows had been taken out of it then.
    #[must_use]
    pub fn seam(&self) -> Option<(usize, u64)> {
        let seam = self.lines.seam?;
        let row = self.row(Spot {
            line: seam.line,
            row: 0,
        });
        Some((row, seam.taken))
    }

    /// Takes over what was selected in the page that was shown before, if all of it is here too. Both show the same
    /// row on top.
    pub fn take_selection(&mut self, old: &mut Self) {
        let place = |page: &Self| {
            let grid = page.term.grid();
            -i64::try_from(grid.display_offset()).unwrap_or(i64::MAX)
        };
        let down = i32::try_from(place(self) - place(old)).unwrap_or(i32::MAX);
        let all = Line(-i32::MAX)..Line(i32::MAX);
        let here = self.term.topmost_line()..self.term.bottommost_line() + 1;
        let selection = old.term.selection.take();
        self.term.selection = selection
            .and_then(|selection| selection.rotate(&self.term, &all, -down))
            .filter(|selection| {
                !selection.intersects_range(..here.start) && !selection.intersects_range(here.end..)
            });
    }
}

/// The lines in an engine of their own, and the row in which each begins.
fn lay_out(text: &[u8], dims: Dims) -> (Term<VoidListener>, Vec<usize>) {
    let config = Config {
        scrolling_history: ROWS,
        ..Config::default()
    };
    let mut term = Term::new(config, &dims, VoidListener);
    let mut parser: Processor = Processor::new();
    let mut starts = Vec::new();
    let mut has_ended = false;
    for line in text.split_inclusive(|byte| matches!(*byte, b'\n' | CUT)) {
        if has_ended {
            term.carriage_return();
            term.linefeed();
        }
        let cursor = &term.grid().cursor;
        let row = usize::try_from(cursor.point.line.0).unwrap_or(0);
        // A line that was cut goes on behind its last letter, which may be in the last column.
        let below = usize::from(cursor.input_needs_wrap);
        starts.push(term.history_size() + row + below);
        let (letters, end) = match line.split_last() {
            Some((&end @ (b'\n' | CUT), letters)) => (letters, end),
            _ => (line, CUT),
        };
        parser.advance(&mut term, letters);
        has_ended = end == b'\n';
    }
    (term, starts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::index::{Column, Point, Side};
    use alacritty_terminal::selection::{Selection, SelectionType};

    fn dims(columns: usize) -> Dims {
        Dims { columns, rows: 10 }
    }

    /// Lines with these numbers; every seventh is longer than 20 columns.
    fn lines(from: u64, to: u64) -> Lines {
        let line = |number: u64| {
            let is_long = number.is_multiple_of(7);
            let more = if is_long { "and a long tail" } else { "" };
            format!("\x1b[0;32mline {number:06}{more}\x1b[0m\n")
        };
        Lines {
            first: from,
            text: (from..to).map(line).collect::<String>().into_bytes(),
            seam: None,
        }
    }

    fn top_line(page: &Page) -> String {
        let term = page.term();
        let line = Line(-i32::try_from(term.grid().display_offset()).unwrap());
        let end = Point::new(line, Column(term.columns() - 1));
        term.bounds_to_string(Point::new(line, Column(0)), end)
    }

    #[test]
    fn every_line_is_found_at_its_row() {
        let mut page = Page::new(lines(5_000, 6_000), dims(20));
        for line in [5_000, 5_005, 5_006, 5_500, 5_950] {
            let spot = Spot { line, row: 0 };
            page.show(page.row(spot));
            assert_eq!(page.spot(page.top()), spot);
            assert!(top_line(&page).starts_with(&format!("line {line:06}")));
        }
        let second = Spot {
            line: 5_005,
            row: 1,
        };
        assert_eq!(page.spot(page.row(second)), second);
        assert!(page.holds(5_999) && !page.holds(6_000) && !page.holds(4_999));
        let far = [4_000, 9_000].map(|line| page.row(Spot { line, row: 0 }));
        assert_eq!(far, [0, page.last()]);
    }

    #[test]
    fn at_another_width_the_same_line_is_on_top() {
        let mut page = Page::new(lines(0, 500), dims(20));
        page.show(page.row(Spot { line: 200, row: 0 }));
        for columns in [11, 40, 20] {
            page.resize(dims(columns));
            assert_eq!(page.spot(page.top()), Spot { line: 200, row: 0 });
            assert!(top_line(&page).starts_with("line 000200"));
        }
    }

    #[test]
    fn a_line_that_was_cut_goes_on_in_its_row_or_in_the_next() {
        let text = |long: usize| Lines {
            first: 0,
            text: [&vec![b'x'; long], &b"\x1fyy\nend\n"[..]].concat(),
            seam: None,
        };
        let page = Page::new(text(20), dims(20));
        assert_eq!(page.starts, [0, 1, 2]);
        let page = Page::new(text(15), dims(20));
        assert_eq!(page.starts, [0, 0, 1]);
    }

    #[test]
    fn a_selection_goes_along_into_the_next_page() {
        let mut old = Page::new(lines(0, 1_000), dims(20));
        old.show(old.row(Spot { line: 703, row: 0 }));
        let top = -i32::try_from(old.term.grid().display_offset()).unwrap();
        let mut selection = Selection::new(
            SelectionType::Lines,
            Point::new(Line(top), Column(0)),
            Side::Left,
        );
        selection.update(Point::new(Line(top + 1), Column(3)), Side::Right);
        old.term.selection = Some(selection);
        let mut new = Page::new(lines(500, 1_500), dims(20));
        new.show(new.row(Spot { line: 703, row: 0 }));
        new.take_selection(&mut old);
        let text = new.term.selection_to_string().unwrap();
        assert!(
            text.starts_with("line 000703") && text.ends_with("line 000704\n"),
            "{text}"
        );
        // One that is not in the next page is let go.
        let mut last = Page::new(lines(704, 1_500), dims(20));
        last.show(0);
        new.show(new.row(Spot { line: 704, row: 0 }));
        last.take_selection(&mut new);
        assert!(last.term.selection.is_none());
    }
}
