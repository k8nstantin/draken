//! What the engine holds, in Draken's own shape: the screen for a frame, and the whole text for a file.

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::Point;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{RenderableContent, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};

use crate::keys::KeyModes;
use crate::mouse::{Asked, Writing};
use crate::outside::Size;
use crate::screen::{Cell, Cursor, CursorForm, Modes, Screen, Style};
use crate::theme::{Colour, Ink};

/// Lets a function look at the ordinary screen and what scrolled away from it, also while a program like vim has the
/// other screen. That one is put back as it was.
pub fn on_ordinary_screen<T: EventListener, R>(
    term: &mut Term<T>,
    look: impl FnOnce(&mut Term<T>) -> R,
) -> R {
    if !term.mode().contains(TermMode::ALT_SCREEN) {
        return look(term);
    }
    let selection = term.selection.take();
    // The engine clears the other screen each time it is turned to, so an empty one stands in for it.
    let empty = Grid::new(term.screen_lines(), term.columns(), 0);
    let other = std::mem::replace(term.grid_mut(), empty);
    term.swap_alt();
    let seen = look(term);
    term.swap_alt();
    *term.grid_mut() = other;
    term.selection = selection;
    seen
}

/// Everything the engine holds as plain text: what scrolled away, the screen, and the one of a program like vim.
/// Rows that belong together are one line.
pub fn whole_text<T: EventListener>(term: &mut Term<T>) -> String {
    let all = |term: &mut Term<T>| {
        let start = Point::new(term.topmost_line(), alacritty_terminal::index::Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        term.bounds_to_string(start, end).trim_end().to_owned()
    };
    let mut text = on_ordinary_screen(term, all);
    if term.mode().contains(TermMode::ALT_SCREEN) {
        text.push('\n');
        text.push_str(&all(term));
    }
    text.push('\n');
    text
}

/// A size as the engine wants it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dims {
    /// In columns.
    pub columns: usize,
    /// In rows.
    pub rows: usize,
}

impl From<Size> for Dims {
    fn from(size: Size) -> Self {
        Self {
            columns: size.columns,
            rows: size.rows,
        }
    }
}

impl Dimensions for Dims {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.columns
    }
}

/// Copies what is on the screen. The colours are those a program changed what an index stands for to.
pub fn copy<T: EventListener>(term: &Term<T>, colors: &Colors, into: &mut Screen) {
    let content = term.renderable_content();
    let (columns, rows) = (term.columns(), term.screen_lines());
    into.columns = columns;
    into.rows = rows;
    into.scrolled_back = content.display_offset;
    into.held = term.history_size();
    into.modes = modes(content.mode);
    into.cursor = cursor(&content, columns, rows);
    into.cells.clear();
    into.marked.clear();
    let RenderableContent {
        display_iter,
        selection,
        ..
    } = content;
    let ink = |color| ink(color, |index| colors[index]);
    for (place, cell) in display_iter.enumerate() {
        let mut style = style(cell.flags);
        if let Some(marks) = cell.zerowidth().filter(|marks| !marks.is_empty()) {
            style = style.with(Style::MARKED);
            into.marked.push((
                place,
                std::iter::once(cell.c)
                    .chain(marks.iter().copied())
                    .collect(),
            ));
        }
        if selection.is_some_and(|range| range.contains(cell.point)) {
            style = style.with(Style::SELECTED);
        }
        let char = if cell.c.is_control() { ' ' } else { cell.c };
        into.cells.push(Cell {
            char,
            ink: ink(cell.fg),
            paper: ink(cell.bg),
            style,
        });
    }
    into.cells.resize(columns * rows, Cell::EMPTY);
}

/// What a program switched on in this screen.
pub fn modes_of<T>(term: &Term<T>) -> Modes {
    modes(*term.mode())
}

fn cursor(content: &RenderableContent<'_>, columns: usize, rows: usize) -> Option<Cursor> {
    let form = match content.cursor.shape {
        CursorShape::Block => CursorForm::Block,
        CursorShape::Underline => CursorForm::Underline,
        CursorShape::Beam => CursorForm::Beam,
        CursorShape::HollowBlock => CursorForm::Outline,
        CursorShape::Hidden => return None,
    };
    let back = i32::try_from(content.display_offset).unwrap_or(i32::MAX);
    let row = usize::try_from(content.cursor.point.line.0.saturating_add(back)).ok()?; // safe-because: above the screen
    let column = content.cursor.point.column.0;
    (row < rows && column < columns).then_some(Cursor { column, row, form })
}

fn modes(mode: TermMode) -> Modes {
    let mouse = [
        (TermMode::MOUSE_MOTION, Asked::Moves),
        (TermMode::MOUSE_DRAG, Asked::Drags),
        (TermMode::MOUSE_REPORT_CLICK, Asked::Clicks),
    ];
    Modes {
        keys: KeyModes {
            application_cursor: mode.contains(TermMode::APP_CURSOR),
            newline: mode.contains(TermMode::LINE_FEED_NEW_LINE),
        },
        mouse: mouse
            .into_iter()
            .find(|(flag, _)| mode.contains(*flag))
            .map_or(Asked::Nothing, |(_, asked)| asked),
        mouse_writing: if mode.contains(TermMode::SGR_MOUSE) {
            Writing::Sgr
        } else {
            Writing::Old
        },
        full_screen: mode.contains(TermMode::ALT_SCREEN),
        wrapped_paste: mode.contains(TermMode::BRACKETED_PASTE),
        wants_focus: mode.contains(TermMode::FOCUS_IN_OUT),
    }
}

fn style(flags: Flags) -> Style {
    [
        (Flags::BOLD, Style::BOLD),
        (Flags::ITALIC, Style::ITALIC),
        (Flags::UNDERLINE, Style::UNDERLINE),
        (Flags::DOUBLE_UNDERLINE, Style::DOUBLE_UNDERLINE),
        (Flags::UNDERCURL, Style::BROKEN_UNDERLINE),
        (Flags::DOTTED_UNDERLINE, Style::BROKEN_UNDERLINE),
        (Flags::DASHED_UNDERLINE, Style::BROKEN_UNDERLINE),
        (Flags::STRIKEOUT, Style::STRIKE),
        (Flags::INVERSE, Style::INVERSE),
        (Flags::HIDDEN, Style::HIDDEN),
        (Flags::DIM, Style::DIM),
        (Flags::WIDE_CHAR, Style::WIDE),
        (Flags::WIDE_CHAR_SPACER, Style::SPACER),
        (Flags::LEADING_WIDE_CHAR_SPACER, Style::SPACER),
    ]
    .into_iter()
    .filter(|(flag, _)| flags.contains(*flag))
    .fold(Style::PLAIN, |style, (_, own)| style.with(own))
}

/// The colour of a cell. A program may have changed what an index stands for.
fn ink(color: Color, changed: impl Fn(usize) -> Option<Rgb>) -> Ink {
    let exact = |rgb: Rgb| {
        Ink::Exact(Colour {
            red: rgb.r,
            green: rgb.g,
            blue: rgb.b,
        })
    };
    match color {
        Color::Spec(rgb) => exact(rgb),
        Color::Indexed(index) => changed(usize::from(index)).map_or(Ink::Listed(index), exact),
        Color::Named(name) => changed(name as usize).map_or_else(|| named(name), exact),
    }
}

fn named(name: NamedColor) -> Ink {
    let index = name as usize;
    let first_dim = NamedColor::DimBlack as usize;
    match u8::try_from(index) {
        Ok(index) => Ink::Listed(index),
        Err(_) if index == NamedColor::Background as usize => Ink::Paper,
        Err(_) => match index.checked_sub(first_dim).map(u8::try_from) {
            Some(Ok(dim)) if dim < 8 => Ink::Dimmed(dim),
            _ => Ink::Letters,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::term::test::TermSize;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    /// An engine of 20 x 4 cells that was sent this.
    fn term(text: &str) -> Term<VoidListener> {
        let mut term = Term::new(Config::default(), &TermSize::new(20, 4), VoidListener);
        Processor::<StdSyncHandler>::new().advance(&mut term, text.as_bytes());
        term
    }

    fn screen(text: &str) -> Screen {
        let term = term(text);
        let mut screen = Screen::default();
        copy(&term, term.colors(), &mut screen);
        screen
    }

    fn row(screen: &Screen, row: usize) -> String {
        screen
            .lines()
            .nth(row)
            .unwrap()
            .iter()
            .map(|cell| cell.char)
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    #[test]
    fn text_colours_and_styles_arrive() {
        let screen =
            screen("a\x1b[1;31mb\x1b[0;48;5;20mc\x1b[0;38;2;1;2;3md\x1b[0;7;4me\x1b[0m\r\nnext");
        assert_eq!(
            (screen.columns, screen.rows, screen.cells.len()),
            (20, 4, 80)
        );
        assert_eq!(
            (row(&screen, 0), row(&screen, 1)),
            ("abcde".to_owned(), "next".to_owned())
        );
        let [a, b, c, d, e] = screen.cells[..5].try_into().unwrap();
        assert_eq!(
            (a.ink, a.paper, a.style),
            (Ink::Letters, Ink::Paper, Style::PLAIN)
        );
        assert_eq!((b.ink, b.style), (Ink::Listed(1), Style::BOLD));
        assert_eq!(c.paper, Ink::Listed(20));
        assert_eq!(
            d.ink,
            Ink::Exact(Colour {
                red: 1,
                green: 2,
                blue: 3
            })
        );
        assert_eq!(e.style, Style::INVERSE.with(Style::UNDERLINE));
        assert_eq!(
            screen.cursor,
            Some(Cursor {
                column: 4,
                row: 1,
                form: CursorForm::Block
            })
        );
    }

    #[test]
    fn wide_letters_and_marks_arrive() {
        let screen = screen("漢e\u{301}");
        assert!(screen.cells[0].style.has(Style::WIDE) && screen.cells[1].style.has(Style::SPACER));
        assert!(screen.cells[2].style.has(Style::MARKED));
        assert_eq!(screen.marked_at(2), Some("e\u{301}"));
    }

    #[test]
    fn what_programs_ask_for_arrives() {
        let plain = screen("").modes;
        assert_eq!(
            (plain.mouse, plain.full_screen, plain.wrapped_paste),
            (Asked::Nothing, false, false)
        );
        let vim =
            screen("\x1b[?1049h\x1b[?1h\x1b[?2004h\x1b[?1002h\x1b[?1006h\x1b[?1004h\x1b[?25l");
        let modes = vim.modes;
        assert!(
            modes.full_screen
                && modes.wrapped_paste
                && modes.wants_focus
                && modes.keys.application_cursor
        );
        assert_eq!(
            (modes.mouse, modes.mouse_writing, vim.cursor),
            (Asked::Drags, Writing::Sgr, None)
        );
    }

    #[test]
    fn a_colour_a_program_changed_is_the_changed_one() {
        let screen = screen("\x1b]4;1;rgb:12/34/56\x07\x1b[31mx");
        assert_eq!(screen.cells[0].ink, Ink::Exact(Colour::hex(0x12_34_56)));
        assert_eq!(named(NamedColor::DimRed), Ink::Dimmed(1));
        assert_eq!(named(NamedColor::BrightForeground), Ink::Letters);
    }

    #[test]
    fn the_whole_text_has_every_line_and_joins_what_was_wrapped() {
        let long = "x".repeat(45);
        let mut term = term(&format!(
            "one\r\ntwo\r\n{long}\r\n\r\nfour  \r\nend\r\n\r\n"
        ));
        assert_eq!(
            whole_text(&mut term),
            format!("one\ntwo\n{long}\n\nfour\nend\n")
        );
    }

    #[test]
    fn a_full_screen_program_is_read_with_what_is_behind_it_and_left_as_it_is() {
        let mut term = term("one\r\ntwo\r\nthree\r\nfour\r\nfive\x1b[?1049h\x1b[2;3Hvim");
        let (mut before, mut after) = (Screen::default(), Screen::default());
        copy(&term, term.colors(), &mut before);
        let text = whole_text(&mut term);
        assert_eq!(text, "one\ntwo\nthree\nfour\nfive\n\n  vim\n");
        copy(&term, term.colors(), &mut after);
        assert!(before == after, "the program's screen is as it was");
        Processor::<StdSyncHandler>::new().advance(&mut term, b"\x1b[?1049l!");
        assert_eq!(whole_text(&mut term), "one\ntwo\nthree\nfour\nfive!\n");
    }
}
