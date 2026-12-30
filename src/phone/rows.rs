//! A screen as a phone shows it: rows of runs, each with its text, its two colours as they are drawn, and its style.

use serde::Serialize;

use crate::cells::Colours;
use crate::screen::{Cell, Screen, Style};
use crate::stack::Number;
use crate::theme::Colour;

/// Letters that look the same, one after the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    /// The letters. The blanks at the end of a row are left out.
    #[serde(rename = "t")]
    pub text: String,
    /// The colour of the letters, when it is not that of the terminal.
    #[serde(rename = "i", skip_serializing_if = "Option::is_none")]
    pub ink: Option<u32>,
    /// The colour behind them, when it is not that of the terminal.
    #[serde(rename = "p", skip_serializing_if = "Option::is_none")]
    pub paper: Option<u32>,
    /// 1 bold, 2 italic, 4 underlined, 8 struck through, 16 two columns wide.
    #[serde(rename = "s", skip_serializing_if = "is_plain")]
    pub style: u8,
}

/// The letters of one row.
pub type Row = Vec<Run>;

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde hands a reference to it"
)]
const fn is_plain(style: &u8) -> bool {
    *style == 0
}

/// The screen of the terminal that is open on the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The number of the terminal.
    pub id: Number,
    /// How many columns it has.
    pub columns: usize,
    /// Its rows.
    pub rows: Vec<Row>,
    /// The row and the column of the cursor, when it is seen.
    pub cursor: Option<[usize; 2]>,
    /// How many rows it is scrolled back.
    pub back: usize,
    /// The colour of its letters.
    pub ink: u32,
    /// The colour of its ground.
    pub paper: u32,
}

/// What is new on that screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenNews {
    /// The number of the terminal.
    pub id: Number,
    /// How many columns it has.
    pub columns: usize,
    /// How many rows it has.
    pub count: usize,
    /// The rows that have changed, each with its place; all of them for one who saw another screen before.
    pub rows: Vec<(usize, Row)>,
    /// Whether all that was there before goes.
    pub is_whole: bool,
    /// The row and the column of the cursor.
    pub cursor: Option<[usize; 2]>,
    /// How many rows it is scrolled back.
    pub back: usize,
    /// The colour of its letters.
    pub ink: u32,
    /// The colour of its ground.
    pub paper: u32,
}

/// A colour as one number, red in the highest byte of three.
fn number(colour: Colour) -> u32 {
    u32::from_be_bytes([0, colour.red, colour.green, colour.blue])
}

/// How a cell looks.
fn style(cell: &Cell) -> u8 {
    let lines = [
        Style::UNDERLINE,
        Style::DOUBLE_UNDERLINE,
        Style::BROKEN_UNDERLINE,
    ];
    let has = |style| cell.style.has(style);
    u8::from(has(Style::BOLD))
        | u8::from(has(Style::ITALIC)) << 1
        | u8::from(lines.into_iter().any(has)) << 2
        | u8::from(has(Style::STRIKE)) << 3
        | u8::from(has(Style::WIDE)) << 4
}

impl Shown {
    /// The screen of a terminal in these colours.
    #[must_use]
    pub fn of(id: Number, screen: &Screen, colours: &Colours) -> Self {
        let row = |(at, line): (usize, &[Cell])| row(screen, at * screen.columns, line, colours);
        Self {
            id,
            columns: screen.columns,
            rows: screen.lines().enumerate().map(row).collect(),
            cursor: screen.cursor.map(|cursor| [cursor.row, cursor.column]),
            back: screen.scrolled_back,
            ink: number(colours.letters),
            paper: number(colours.background),
        }
    }

    /// What somebody has to hear who was shown that one last, or none; none when nothing is new.
    #[must_use]
    pub fn news(&self, last: Option<&Self>) -> Option<ScreenNews> {
        if last == Some(self) {
            return None;
        }
        let size = |shown: &Self| (shown.id, shown.columns, shown.rows.len());
        let last = last.filter(|last| size(last) == size(self));
        let is_new =
            |(at, row): &(usize, &Row)| last.and_then(|last| last.rows.get(*at)) != Some(*row);
        let rows = self.rows.iter().enumerate().filter(is_new);
        Some(ScreenNews {
            id: self.id,
            columns: self.columns,
            count: self.rows.len(),
            rows: rows.map(|(at, row)| (at, row.clone())).collect(),
            is_whole: last.is_none(),
            cursor: self.cursor,
            back: self.back,
            ink: self.ink,
            paper: self.paper,
        })
    }
}

/// One row, whose first cell has this place on the screen.
fn row(screen: &Screen, first: usize, line: &[Cell], colours: &Colours) -> Row {
    let mut runs: Row = Vec::new();
    let seen = line.iter().enumerate();
    for (column, cell) in seen.filter(|(_, cell)| !cell.style.has(Style::SPACER)) {
        let (ink, paper) = colours.inks(cell);
        let ink = Some(ink).filter(|ink| *ink != colours.letters).map(number);
        let (paper, style) = (paper.map(number), style(cell));
        let marked = screen.marked_at(first + column);
        let marked = marked.filter(|_| cell.style.has(Style::MARKED));
        let is_blank = cell.style.has(Style::HIDDEN) || cell.char.is_control();
        let letter = if is_blank { ' ' } else { cell.char };
        let is_alike = |run: &&mut Run| (run.ink, run.paper, run.style) == (ink, paper, style);
        let run = if let Some(run) = runs.last_mut().filter(is_alike) {
            run
        } else {
            let text = String::new();
            runs.push(Run {
                text,
                ink,
                paper,
                style,
            });
            let Some(run) = runs.last_mut() else { continue };
            run
        };
        match marked.filter(|_| !is_blank) {
            Some(marked) => run.text.push_str(marked),
            None => run.text.push(letter),
        }
    }
    // Blanks that nobody sees at the end are not sent.
    let is_seen = |run: &Run| run.paper.is_some() || run.style & UNDER != 0;
    while let Some(last) = runs.last_mut().filter(|last| !is_seen(last)) {
        last.text.truncate(last.text.trim_end_matches(' ').len());
        if !last.text.is_empty() {
            break;
        }
        runs.pop();
    }
    runs
}

/// The styles that are seen on a blank too. constant: the underline and the line through.
const UNDER: u8 = 4 | 8;

#[cfg(test)]
mod tests {
    use super::{Run, Shown};
    use crate::cells::Colours;
    use crate::screen::{Cell, Cursor, CursorForm, Screen, Style};
    use crate::theme::{Colour, Ink, Palette};

    const COLOURS: Colours = Colours {
        palette: Palette::Draken,
        letters: Colour::hex(0x4f_d8_ff),
        background: Colour::BLACK,
    };

    fn screen(columns: usize, lines: &[&str]) -> Screen {
        let line = |line: &&str| {
            let letters = line.chars().chain(std::iter::repeat(' ')).take(columns);
            letters
                .map(|char| Cell {
                    char,
                    ..Cell::EMPTY
                })
                .collect::<Vec<_>>()
        };
        Screen {
            columns,
            rows: lines.len(),
            cells: lines.iter().flat_map(line).collect(),
            ..Screen::default()
        }
    }

    fn run(text: &str) -> Run {
        Run {
            text: text.to_owned(),
            ink: None,
            paper: None,
            style: 0,
        }
    }

    #[test]
    fn a_row_is_runs_of_letters_that_look_alike() {
        let mut screen = screen(12, &["say hello", ""]);
        for cell in &mut screen.cells[4..9] {
            cell.ink = Ink::Exact(Colour::hex(0x01_02_03));
            cell.style = Style::BOLD.with(Style::UNDERLINE);
        }
        screen.cells[11].paper = Ink::Exact(Colour::hex(0xff_00_00));
        let shown = Shown::of(3, &screen, &COLOURS);
        let hello = Run {
            ink: Some(0x01_02_03),
            style: 5,
            ..run("hello")
        };
        let red = Run {
            paper: Some(0xff_00_00),
            ..run(" ")
        };
        assert_eq!(
            shown.rows,
            [vec![run("say "), hello, run("  "), red], Vec::new()]
        );
        let json = serde_json::to_string(&shown.rows[0][..2]).unwrap();
        assert_eq!(json, r#"[{"t":"say "},{"t":"hello","i":66051,"s":5}]"#);
    }

    #[test]
    fn wide_marked_hidden_and_inverse_letters() {
        let mut screen = screen(6, &["大 eab"]);
        screen.cells[0].style = Style::WIDE;
        screen.cells[1].style = Style::SPACER;
        screen.cells[2].style = Style::MARKED;
        screen.marked = vec![(2, "e\u{301}".to_owned())];
        screen.cells[3].style = Style::HIDDEN;
        screen.cells[4].style = Style::INVERSE;
        let shown = Shown::of(1, &screen, &COLOURS);
        let wide = Run {
            style: 16,
            ..run("大")
        };
        let inverse = Run {
            ink: Some(0),
            paper: Some(0x4f_d8_ff),
            ..run("b")
        };
        assert_eq!(shown.rows, [vec![wide, run("e\u{301} "), inverse]]);
    }

    #[test]
    fn only_the_rows_that_changed_are_told() {
        let mut one = screen(8, &["a", "b", "c"]);
        let first = Shown::of(1, &one, &COLOURS);
        let news = first.news(None).unwrap();
        assert_eq!((news.is_whole, news.rows.len(), news.count), (true, 3, 3));
        assert_eq!(first.news(Some(&first)), None);
        one.cells[8].char = 'x';
        let second = Shown::of(1, &one, &COLOURS);
        let news = second.news(Some(&first)).unwrap();
        assert_eq!(
            (news.is_whole, news.rows),
            (false, vec![(1, vec![run("x")])])
        );
        one.cursor = Some(Cursor {
            column: 2,
            row: 1,
            form: CursorForm::Block,
        });
        one.scrolled_back = 4;
        let third = Shown::of(1, &one, &COLOURS);
        let news = third.news(Some(&second)).unwrap();
        assert_eq!(
            (news.rows.len(), news.cursor, news.back),
            (0, Some([1, 2]), 4)
        );
        let other = Shown::of(2, &one, &COLOURS).news(Some(&third)).unwrap();
        assert_eq!((other.is_whole, other.rows.len()), (true, 3));
    }
}
