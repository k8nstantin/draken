//! Rows of the engine as text with its colours, which is how old lines lie on the disk, and that text without them.

use alacritty_terminal::grid::Row;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

/// Stands where a line was cut in two, because it is far longer than a screen. constant: no terminal shows it.
pub const CUT: u8 = 0x1f;

/// Every how many columns a tab stops. constant: what programs count on.
const TAB: usize = 8;

/// What is kept of a cell besides its letter and colours, and how a program would ask for it.
static STYLES: [(Flags, &[u8]); 11] = [
    (Flags::BOLD, b";1"),
    (Flags::DIM, b";2"),
    (Flags::ITALIC, b";3"),
    (Flags::UNDERLINE, b";4"),
    (Flags::DOUBLE_UNDERLINE, b";4:2"),
    (Flags::UNDERCURL, b";4:3"),
    (Flags::DOTTED_UNDERLINE, b";4:4"),
    (Flags::DASHED_UNDERLINE, b";4:5"),
    (Flags::INVERSE, b";7"),
    (Flags::HIDDEN, b";8"),
    (Flags::STRIKEOUT, b";9"),
];

/// The styles that show without a letter.
const SHOWN: Flags = Flags::ALL_UNDERLINES
    .union(Flags::INVERSE)
    .union(Flags::STRIKEOUT);

/// All styles that are kept.
const KEPT: Flags = SHOWN
    .union(Flags::BOLD)
    .union(Flags::DIM)
    .union(Flags::ITALIC)
    .union(Flags::HIDDEN);

/// The colours and the style of a cell.
type Dress = (Color, Color, Flags);

/// How a cell looks that no program coloured.
const PLAIN: Dress = (
    Color::Named(NamedColor::Foreground),
    Color::Named(NamedColor::Background),
    Flags::empty(),
);

fn dress(cell: &Cell) -> Dress {
    (cell.fg, cell.bg, cell.flags & KEPT)
}

/// Whether nothing of a cell can be seen.
fn is_blank(cell: &Cell) -> bool {
    cell.c == ' ' && cell.bg == PLAIN.1 && !cell.flags.intersects(SHOWN)
}

/// Whether the line of a row goes on in the next one.
#[must_use]
pub fn goes_on(row: &Row<Cell>) -> bool {
    row.last()
        .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
}

/// Adds a row to the text. It ends with a new line, unless its line goes on in the next row.
pub fn write_row(row: &Row<Cell>, into: &mut Vec<u8>) {
    let goes_on = goes_on(row);
    let used = if goes_on {
        row.len()
    } else {
        let last = row.into_iter().rposition(|cell| !is_blank(cell));
        last.map_or(0, |last| last + 1)
    };
    let mut now = PLAIN;
    let mut in_tab = false;
    let mut bytes = [0; 4];
    for (column, cell) in row.into_iter().take(used).enumerate() {
        // The engine fills up to the next stop of a tab with blanks.
        in_tab &= column % TAB != 0 && is_blank(cell);
        let spacer = Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER;
        if in_tab || cell.flags.intersects(spacer) {
            continue;
        }
        let own = dress(cell);
        if own != now {
            put_on(own, into);
            now = own;
        }
        in_tab = cell.c == '\t';
        match u8::try_from(cell.c) {
            Ok(letter @ (b' '..=b'~' | b'\t')) => into.push(letter),
            _ if cell.c.is_control() => into.push(b' '),
            _ => into.extend(cell.c.encode_utf8(&mut bytes).as_bytes()),
        }
        for mark in cell.zerowidth().into_iter().flatten() {
            into.extend(mark.encode_utf8(&mut bytes).as_bytes());
        }
    }
    if now != PLAIN {
        into.extend(b"\x1b[0m");
    }
    if !goes_on {
        into.push(b'\n');
    }
}

/// Changes the colours and the style, the way a program does.
fn put_on((letters, background, style): Dress, into: &mut Vec<u8>) {
    into.extend(b"\x1b[0");
    for (flag, code) in &STYLES {
        if style.contains(*flag) {
            into.extend(*code);
        }
    }
    colour(letters, 30, into);
    colour(background, 40, into);
    into.push(b'm');
}

fn colour(colour: Color, first: u8, into: &mut Vec<u8>) {
    let mut number = |value: u8| {
        into.push(b';');
        for (part, shown) in [(100, value >= 100), (10, value >= 10), (1, true)] {
            if shown {
                into.push(b'0' + value / part % 10);
            }
        }
    };
    match colour {
        Color::Named(name) => match u8::try_from(name as usize) {
            Ok(index @ 0..8) => number(first + index),
            Ok(index @ 8..16) => number(first + 52 + index),
            // The usual letters or background.
            _ => {}
        },
        Color::Indexed(index) => [first + 8, 5, index].map(number).into_iter().collect(),
        Color::Spec(exact) => [first + 8, 2, exact.r, exact.g, exact.b]
            .map(number)
            .into_iter()
            .collect(),
    }
}

/// The text without its colours and without what stands where a line was cut.
#[must_use]
pub fn plain(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let mut plain = String::with_capacity(text.len());
    for (place, part) in text.split('\x1b').enumerate() {
        let shown = if place == 0 {
            part
        } else {
            part.split_once('m').map_or("", |(_, shown)| shown)
        };
        plain.extend(shown.split(char::from(CUT)));
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copying::Dims;
    use alacritty_terminal::Term;
    use alacritty_terminal::event::VoidListener;
    use alacritty_terminal::index::Line;
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::Processor;

    const COLUMNS: usize = 24;

    fn printed(text: &[u8]) -> Term<VoidListener> {
        let dims = Dims {
            columns: COLUMNS,
            rows: 8,
        };
        let mut term = Term::new(Config::default(), &dims, VoidListener);
        let mut parser: Processor = Processor::new();
        parser.advance(&mut term, text);
        term
    }

    fn written(term: &Term<VoidListener>) -> Vec<u8> {
        let mut text = Vec::new();
        for row in 0..8 {
            write_row(&term.grid()[Line(row)], &mut text);
        }
        text
    }

    #[test]
    fn what_is_written_looks_the_same_when_it_is_read() {
        let lines: [&str; 8] = [
            "plain letters",
            "\x1b[1;31mred\x1b[0m \x1b[92;44mbright on blue\x1b[0m",
            "\x1b[38;5;208mlisted\x1b[48;2;1;20;255m exact\x1b[0m",
            "\x1b[2;3;7mall \x1b[8;9mof\x1b[0m \x1b[4:3mthem\x1b[0m",
            "a\ttab\tand two",
            "e\u{301} \u{65e5}\u{672c} \u{1f980}",
            "\x1b[41m   \x1b[0m  \x1b[4m  \x1b[0m",
            "this line is longer than the 24 columns",
        ];
        for line in lines {
            let first = printed(line.as_bytes());
            let text = written(&first);
            let again = printed(&text.replace_ends());
            for (one, other) in first.grid().display_iter().zip(again.grid().display_iter()) {
                assert_eq!(one.point, other.point);
                assert_eq!(dress(one.cell), dress(other.cell), "{line:?}");
                assert_eq!(one.cell.c, other.cell.c, "{line:?}");
                assert_eq!(one.cell.zerowidth(), other.cell.zerowidth(), "{line:?}");
            }
        }
    }

    /// A program ends its lines with two characters.
    trait Ends {
        fn replace_ends(&self) -> Vec<u8>;
    }

    impl Ends for Vec<u8> {
        fn replace_ends(&self) -> Vec<u8> {
            let text = String::from_utf8(self.clone()).unwrap();
            text.trim_end_matches('\n').replace('\n', "\r\n").into()
        }
    }

    #[test]
    fn the_text_without_colours_is_the_text() {
        let term =
            printed(b"\x1b[1;38;5;208mone\x1b[0m\ttwo\r\nthis line is longer than the 24 columns");
        let text = written(&term);
        assert_eq!(
            plain(&text).trim_end(),
            "one\ttwo\nthis line is longer than the 24 columns"
        );
        assert_eq!(plain(b"cut\x1f here\n"), "cut here\n");
    }
}
