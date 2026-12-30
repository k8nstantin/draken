//! What the phone wants of the terminals, and what it hears of it.

use serde::{Deserialize, Serialize};

use crate::keys::{Key, Mods, Press};
use crate::phone::ask::Question;
use crate::phone::words::Told;
use crate::stack::Number;

/// What a phone wants. What was typed is never printed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    /// It has this terminal open, and shows so much of it.
    Open {
        /// The number of the terminal.
        id: Number,
        /// How many columns and rows.
        size: [usize; 2],
    },
    /// It has none open any more.
    Leave,
    /// It shows more or less of the one that is open.
    Size([usize; 2]),
    /// A line for a terminal, with Return after it; one without letters is Return alone.
    Type {
        /// The number of the terminal.
        id: Number,
        /// The letters.
        text: Told,
    },
    /// A key for a terminal.
    Key {
        /// The number of the terminal.
        id: Number,
        /// The key.
        key: PhoneKey,
    },
    /// A terminal scrolls by so many rows; above zero is back to what was before.
    Scroll {
        /// The number of the terminal.
        id: Number,
        /// How many rows.
        rows: i32,
    },
    /// An answer to a question.
    Answer {
        /// The number of the terminal.
        id: Number,
        /// The question it was given to.
        asked: Question,
        /// The answer.
        with: With,
    },
    /// A new terminal, which the phone opens and shows so much of.
    New([usize; 2]),
}

/// An answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum With {
    /// The choice of this number, the first is 1.
    Choice(usize),
    /// Words in place of a choice.
    Words(Told),
}

/// The keys that a phone has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhoneKey {
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Return.
    Enter,
    /// Escape.
    Esc,
    /// Tab.
    Tab,
    /// Shift and Tab.
    ShiftTab,
    /// The space bar.
    Space,
    /// Ctrl C.
    Interrupt,
    /// The letter q, which ends a pager.
    Quit,
    /// A page up.
    PageUp,
    /// A page down.
    PageDown,
}

impl PhoneKey {
    /// The same key on the keyboard of the Mac.
    #[must_use]
    pub fn press(self) -> Press {
        let plain = |key| (key, "", Mods::NONE);
        let (key, typed, mods) = match self {
            Self::Up => plain(Key::Up),
            Self::Down => plain(Key::Down),
            Self::Left => plain(Key::Left),
            Self::Right => plain(Key::Right),
            Self::Enter => plain(Key::Return),
            Self::Esc => plain(Key::Escape),
            Self::Tab => plain(Key::Tab),
            Self::ShiftTab => (Key::Tab, "", Mods::SHIFT),
            Self::Space => (Key::Char(' '), " ", Mods::NONE),
            Self::Interrupt => (Key::Char('c'), "c", Mods::CTRL),
            Self::Quit => (Key::Char('q'), "q", Mods::NONE),
            Self::PageUp => plain(Key::PageUp),
            Self::PageDown => plain(Key::PageDown),
        };
        Press {
            key,
            typed: typed.to_owned(),
            mods,
        }
    }
}

/// What the phone hears of what it wanted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    /// The choice was not made: another question stands there, or none.
    NotAnswered(Number),
    /// The words were not typed.
    NotSent(Number),
    /// There is a new terminal, and it is open.
    New(Number),
    /// There is none, and why.
    NotNew(String),
    /// The program of this terminal takes nothing more just now.
    Busy(Number),
}

#[cfg(test)]
mod tests {
    use super::{Does, PhoneKey, Said, With};
    use crate::keys::{KeyModes, bytes};
    use crate::phone::ask::Question;
    use crate::phone::words::Told;

    fn told(text: &str) -> Told {
        Told(text.to_owned())
    }

    #[test]
    fn what_a_phone_says_is_read() {
        let read = |json: &str| serde_json::from_str::<Does>(json).unwrap();
        let open = Does::Open {
            id: 3,
            size: [42, 30],
        };
        assert_eq!(read(r#"{"open":{"id":3,"size":[42,30]}}"#), open);
        assert_eq!(read(r#""leave""#), Does::Leave);
        let key = Does::Key {
            id: 3,
            key: PhoneKey::ShiftTab,
        };
        assert_eq!(read(r#"{"key":{"id":3,"key":"shift_tab"}}"#), key);
        let asked = Question {
            text: "Go?".to_owned(),
            choices: vec!["Yes".to_owned(), "No".to_owned()],
        };
        let json = r#"{"answer":{"id":3,"asked":{"text":"Go?","choices":["Yes","No"]},"with":{"words":"later"}}}"#;
        let with = With::Words(told("later"));
        assert_eq!(read(json), Does::Answer { id: 3, asked, with });
        assert!(serde_json::from_str::<Does>(r#"{"open":{"id":256,"size":[1,1]}}"#).is_err());
    }

    #[test]
    fn what_was_typed_is_not_printed() {
        let typed = Does::Type {
            id: 1,
            text: told("a secret word"),
        };
        assert_eq!(format!("{typed:?}"), "Type { id: 1, text: hidden }");
    }

    #[test]
    fn the_keys_are_those_of_the_mac() {
        let sent = |key: PhoneKey| bytes(&key.press(), KeyModes::default(), "\n");
        for (key, wanted) in [
            (PhoneKey::Up, "\x1b[A"),
            (PhoneKey::Down, "\x1b[B"),
            (PhoneKey::Right, "\x1b[C"),
            (PhoneKey::Left, "\x1b[D"),
            (PhoneKey::Enter, "\r"),
            (PhoneKey::Esc, "\x1b"),
            (PhoneKey::Tab, "\t"),
            (PhoneKey::ShiftTab, "\x1b[Z"),
            (PhoneKey::Space, " "),
            (PhoneKey::Interrupt, "\x03"),
            (PhoneKey::Quit, "q"),
            (PhoneKey::PageUp, "\x1b[5~"),
            (PhoneKey::PageDown, "\x1b[6~"),
        ] {
            assert_eq!(sent(key), wanted.as_bytes(), "{key:?}");
        }
    }

    #[test]
    fn what_the_phone_hears_is_written() {
        let json = |said: &Said| serde_json::to_string(said).unwrap();
        assert_eq!(json(&Said::New(4)), r#"{"new":4}"#);
        assert_eq!(json(&Said::NotAnswered(4)), r#"{"not_answered":4}"#);
    }
}
