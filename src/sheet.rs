//! What Draken shows above the terminals: the menu, the question and the settings panel are each one list of pieces.
//! The picture draws the list, and the mouse is asked against the same one.

use crate::cluster::Toward;
use crate::commands::Command;
use crate::config::{Kind, Tab};
use crate::control::Slide;
use crate::stack::Number;
use crate::theme::{Colour, Palette};
use crate::units::{floor, measure};

/// How solid the ground under Draken's own letters is, of 255. constant: the look of the menu.
const GROUND: u8 = 242;

/// What the operator answers when something closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// Save the text first.
    Yes,
    /// Close, and let the text go.
    No,
    /// Do not close.
    Stay,
}

/// A list beside a line of the menu that has more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Where a split comes, and a virtual one.
    Split,
    /// The palettes.
    Palette,
    /// The colours of the letters.
    Colour,
    /// The saved text, day by day.
    History,
}

/// What a click on a piece does.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// What a key does.
    Command(Command),
    /// Another colour of the letters.
    Letters(Colour),
    /// Another palette.
    Palette(Palette),
    /// Opens the side list of a line of the menu.
    Side(Side),
    /// Brings back this virtual split of the terminal.
    Bring(Number),
    /// Opens a folder of the saved text in the Finder: that of a day by its name, or the folder of all days.
    Folder(Option<String>),
    /// Nothing: a grey line of the menu, and the ground of its side list. It keeps a click from what lies below.
    Nothing,
    /// Answers the question.
    Answer(Reply),
    /// Another tab of the panel.
    Tab(Tab),
    /// Gives a parameter this value.
    Set(&'static str, toml::Value),
    /// Takes hold of a slider.
    Slide(Slide),
    /// Begins to type the value of a parameter.
    Edit(&'static str),
    /// Gives a parameter its start value.
    Reset(&'static str),
    /// Closes the panel.
    ClosePanel,
}

/// What a piece shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Shows {
    /// A filled rectangle, and how solid it is, of 255.
    Fill(Colour, u8),
    /// A colour to look at: it shows as it is, whatever the glow adds.
    Patch(Colour),
    /// The outline of a rectangle.
    Frame(Colour),
    /// Letters of Draken's own, from its left top.
    Text(String, Colour),
    /// A monster, as large as fits.
    Face(Kind, Colour),
    /// An arrow head that points this way and fills its place: at a line with a side list, and where a list goes on.
    Head(Toward, Colour),
    /// A check mark: this one is in use.
    Mark(Colour),
    /// A round dot of a colour to look at.
    Dot(Colour),
}

/// One piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Left, top, width and height in pixels.
    pub place: [f32; 4],
    /// What it shows.
    pub shows: Shows,
    /// What a click on it does.
    pub act: Option<Act>,
}

/// What a sheet lies on: the colour of its ground, how solid that is of 255, and the colour of the line around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plate {
    /// The colour of the ground.
    pub ground: Colour,
    /// How solid the ground is, of 255.
    pub solid: u8,
    /// The colour of the line around it.
    pub line: Colour,
}

impl Plate {
    /// The plate of a sheet that wears the colour of a terminal: next to black with a touch of that colour, and the
    /// line around it in the colour itself.
    #[must_use]
    pub fn of(ink: Colour) -> Self {
        Self {
            ground: ink.hollow(),
            solid: GROUND,
            line: ink,
        }
    }
}

/// One list of pieces on its ground.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Left, top, width and height of its ground in pixels.
    pub place: [f32; 4],
    /// A second ground: that of the side list of a menu.
    pub also: Option<[f32; 4]>,
    /// The pieces, the topmost last.
    pub pieces: Vec<Piece>,
}

fn inside([left, top, width, height]: [f32; 4], [x, y]: [f32; 2]) -> bool {
    (left..left + width).contains(&x) && (top..top + height).contains(&y)
}

impl Sheet {
    /// A sheet with nothing but its ground and the line around it, in the colour of a terminal.
    #[must_use]
    pub fn new(place: [f32; 4], ink: Colour) -> Self {
        Self::on(place, Plate::of(ink))
    }

    /// A sheet with nothing but its ground and the line around it, as its plate has them.
    #[must_use]
    pub fn on(place: [f32; 4], plate: Plate) -> Self {
        let mut sheet = Self {
            place,
            also: None,
            pieces: Vec::new(),
        };
        sheet.put(place, Shows::Fill(plate.ground, plate.solid));
        sheet.put(place, Shows::Frame(plate.line));
        sheet
    }

    /// Gives it a second ground with the line around it, over what it has. A click on that ground reaches nothing
    /// below it.
    pub fn lay_beside(&mut self, place: [f32; 4], plate: Plate) {
        self.also = Some(place);
        self.pieces.push(Piece {
            place,
            shows: Shows::Fill(plate.ground, plate.solid),
            act: Some(Act::Nothing),
        });
        self.put(place, Shows::Frame(plate.line));
    }

    /// Whether a place lies on its second ground.
    #[must_use]
    pub fn holds_beside(&self, at: [f32; 2]) -> bool {
        self.also.is_some_and(|place| inside(place, at))
    }

    /// Adds a piece that only shows.
    pub fn put(&mut self, place: [f32; 4], shows: Shows) {
        self.pieces.push(Piece {
            place,
            shows,
            act: None,
        });
    }

    /// Whether a place lies on its ground.
    #[must_use]
    pub fn holds(&self, at: [f32; 2]) -> bool {
        inside(self.place, at) || self.holds_beside(at)
    }

    /// What a click at a place does.
    #[must_use]
    pub fn at(&self, at: [f32; 2]) -> Option<&Act> {
        let mut pieces = self.pieces.iter().rev();
        pieces.find_map(|piece| piece.act.as_ref().filter(|_| inside(piece.place, at)))
    }
}

/// The ground of what is chosen: so dark that its white letters stay readable in the glow.
#[must_use]
pub fn chosen(ink: Colour) -> Colour {
    ink.toward(Colour::BLACK, 0.7)
}

/// Text in rows of at most so many letters, broken between words where that is possible.
#[must_use]
pub fn wrapped(text: &str, most: usize) -> Vec<String> {
    let most = most.max(1);
    let mut rows = vec![String::new()];
    for word in text.split_whitespace() {
        let mut letters = word.chars();
        // A word that is longer than a row goes on in the next one.
        let pieces: Vec<String> = std::iter::from_fn(|| {
            let piece: String = letters.by_ref().take(most).collect();
            (!piece.is_empty()).then_some(piece)
        })
        .collect();
        for piece in pieces {
            let long = piece.chars().count();
            match rows.last_mut() {
                Some(row) if row.is_empty() => row.push_str(&piece),
                Some(row) if row.chars().count() + 1 + long <= most => {
                    row.push(' ');
                    row.push_str(&piece);
                }
                _ => rows.push(piece),
            }
        }
    }
    rows
}

/// Text in one row of at most so many letters, with a sign at its end when some of it had no room.
#[must_use]
pub fn shortened(text: String, most: usize) -> String {
    if text.chars().count() <= most {
        return text;
    }
    let left = text.chars().take(most.saturating_sub(1));
    left.chain(['…']).collect()
}

/// The top of letters of this height that stand in the middle of a row.
#[must_use]
pub fn middle(top: f32, high: f32, letters: f32) -> f32 {
    top + ((high - letters) / 2.0).round()
}

/// How many letters of this width fit.
#[must_use]
pub fn letters_in(wide: f32, letter: f32) -> usize {
    floor((wide / letter.max(1.0)).max(0.0))
}

/// How wide so many letters are.
#[must_use]
pub fn width_of(text: &str, letter: f32) -> f32 {
    measure(text.chars().count()) * letter
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_that_has_no_room_says_so_at_its_end() {
        let short = |most| shortened("ümläut".to_owned(), most);
        assert_eq!(
            [6, 5, 1, 0].map(short),
            ["ümläut", "ümlä…", "…", "…"].map(str::to_owned)
        );
    }

    #[test]
    fn text_is_broken_between_words_and_no_letter_is_lost() {
        assert_eq!(wrapped("a bc def", 4), ["a bc", "def"]);
        assert_eq!(wrapped("abcdefgh ij", 3), ["abc", "def", "gh", "ij"]);
        assert_eq!(wrapped("", 5), [""]);
        for most in 0..40 {
            let text = "How solid the background is, and a_word_that_has_no_place_to_break";
            let rows = wrapped(text, most);
            assert!(rows.iter().all(|row| row.chars().count() <= most.max(1)));
            let letters = |text: &str| text.replace(' ', "");
            assert_eq!(letters(&rows.concat()), letters(text), "{most}");
        }
    }

    #[test]
    fn the_topmost_piece_that_does_something_is_clicked() {
        let mut sheet = Sheet::new([10.0, 10.0, 100.0, 100.0], Colour::WHITE);
        for (wide, act) in [(50.0, Act::ClosePanel), (20.0, Act::Edit("font"))] {
            sheet.pieces.push(Piece {
                place: [20.0, 20.0, wide, 10.0],
                shows: Shows::Frame(Colour::WHITE),
                act: Some(act),
            });
        }
        sheet.put([20.0, 20.0, 5.0, 5.0], Shows::Fill(Colour::WHITE, 255));
        assert_eq!(sheet.at([21.0, 21.0]), Some(&Act::Edit("font")));
        assert_eq!(sheet.at([45.0, 21.0]), Some(&Act::ClosePanel));
        assert_eq!(sheet.at([70.0, 21.0]), None);
        assert!(sheet.holds([10.0, 10.0]) && !sheet.holds([110.0, 50.0]));
    }
}
