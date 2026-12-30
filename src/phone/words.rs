//! The messages between a phone and this Mac. Each is a length of four bytes, the highest first, and so much JSON.

use serde::{Deserialize, Serialize};

use crate::phone::card::Card;
use crate::phone::does::{Does, Said};
use crate::phone::rows::ScreenNews;

/// The number of these words. An app with another one is too old or too new. constant: it goes up with every change
/// that the other side cannot pass over.
pub const VERSION: u8 = 1;

/// How many bytes say how long a message is. constant: part of the words.
pub const HEAD: usize = 4;

/// The largest message of somebody who has not proved anything yet, in bytes. constant: a key, a code, a name and a
/// signature are not a quarter of it.
pub const STRANGER_MAX_BYTES: usize = 4_096;

/// What a phone says.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FromPhone {
    /// It wants to be paired.
    Pair {
        /// The code it has scanned.
        code: Told,
        /// Its public key.
        key: String,
        /// Its name.
        name: String,
        /// Its signature.
        sign: String,
    },
    /// It is paired, and wants to be let in.
    Login {
        /// Its signature.
        sign: String,
        /// The code it has scanned, when it comes by one: that one is used then.
        code: Option<Told>,
    },
    /// It is still there.
    Alive,
    /// It wants something of a terminal.
    #[serde(untagged)]
    Does(Does),
}

/// A secret that somebody tells. It is never printed.
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct Told(pub String);

impl std::fmt::Debug for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("hidden")
    }
}

/// What this Mac says.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ToPhone {
    /// The first word of every connection.
    Hello {
        /// The number of these words.
        version: u8,
        /// What a signature has to hold, as letters.
        random: String,
    },
    /// The phone is in.
    In {
        /// How often the phone says that it is there.
        alive_secs: u64,
    },
    /// It is not let in.
    No,
    /// What is new on the drum.
    Drum(DrumNews),
    /// What is new on the screen of the terminal that is open.
    Screen(ScreenNews),
    /// What came of something it wanted.
    Said(Said),
    /// The answer to `Alive`.
    Alive,
}

/// What is new on the drum: all that is not said is as it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DrumNews {
    /// How long Draken has been running, in milliseconds: the clock of the cards.
    pub now_ms: u64,
    /// The phrase of the front.
    pub phrase: &'static str,
    /// Every terminal there is.
    pub all: Vec<u8>,
    /// The cards that have changed.
    pub cards: Vec<Card>,
}

/// What a phone sees of Draken at a moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drum {
    /// How long Draken has been running, in milliseconds.
    pub now_ms: u64,
    /// The phrase of the front.
    pub phrase: &'static str,
    /// Its cards, the lowest number first.
    pub cards: Vec<Card>,
}

impl Drum {
    /// Whether both show the same, whatever the time.
    #[must_use]
    pub fn shows_as(&self, other: &Self) -> bool {
        self.phrase == other.phrase && self.cards == other.cards
    }

    /// What somebody has to hear who was shown that one last, or nothing yet; none when nothing is new.
    #[must_use]
    pub fn news(&self, last: Option<&Self>) -> Option<DrumNews> {
        if last.is_some_and(|last| last.shows_as(self)) {
            return None;
        }
        let known = last.map_or(&[][..], |last| &last.cards);
        let is_new = |card: &&Card| !known.contains(card);
        Some(DrumNews {
            now_ms: self.now_ms,
            phrase: self.phrase,
            all: self.cards.iter().map(|card| card.id).collect(),
            cards: self.cards.iter().filter(is_new).cloned().collect(),
        })
    }
}

/// A message as its bytes.
///
/// # Errors
/// When it cannot be written as JSON, or is too long for its head.
pub fn written(message: &ToPhone) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = vec![0; HEAD];
    serde_json::to_writer(&mut bytes, message)?;
    let long = u32::try_from(bytes.len() - HEAD).map_err(serde::ser::Error::custom)?;
    if let Some(head) = bytes.first_chunk_mut::<HEAD>() {
        *head = long.to_be_bytes();
    }
    Ok(bytes)
}

/// Why what came is no message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broken {
    /// It says that it is longer than it may be.
    TooLong,
    /// It is none of these words.
    Unknown,
}

/// Takes the first whole message out of what came so far; none when more has to come.
///
/// # Errors
/// When it is too long, by what its head says, or no message at all.
pub fn next(came: &mut Vec<u8>, most_bytes: usize) -> Result<Option<FromPhone>, Broken> {
    let Some((head, rest)) = came.split_first_chunk::<HEAD>() else {
        return Ok(None);
    };
    let long = usize::try_from(u32::from_be_bytes(*head)).unwrap_or(usize::MAX);
    if long > most_bytes {
        return Err(Broken::TooLong);
    }
    let Some(body) = rest.get(..long) else {
        return Ok(None);
    };
    let message = serde_json::from_slice(body).map_err(|_| Broken::Unknown)?;
    came.drain(..HEAD + long);
    Ok(Some(message))
}

#[cfg(test)]
mod tests {
    use super::{Broken, Drum, FromPhone, ToPhone, Told, next, written};
    use crate::phone::card::{Card, Part, State, What};
    use crate::phone::does::Does;

    fn framed(json: &str) -> Vec<u8> {
        let long = u32::try_from(json.len()).unwrap();
        [&long.to_be_bytes(), json.as_bytes()].concat()
    }

    fn card(id: u8, said: &str) -> Card {
        Card {
            id,
            name: "search".to_owned(),
            parts: vec![Part {
                id,
                name: "search".to_owned(),
                state: State::Working,
                since_ms: 5,
                is_virtual: false,
                what: What::Agent,
                is_whole: false,
                ask: None,
            }],
            said: said.to_owned(),
            last: Vec::new(),
        }
    }

    #[test]
    fn messages_are_taken_one_by_one_as_they_come() {
        let two = [
            framed(r#""alive""#),
            framed(r#"{"login":{"sign":"abc","more":1}}"#),
            framed(r#""leave""#),
        ]
        .concat();
        let mut came = Vec::new();
        let mut heard = Vec::new();
        for byte in two {
            came.push(byte);
            heard.extend(next(&mut came, 100).unwrap());
        }
        let sign = "abc".to_owned();
        let code = None;
        let login = FromPhone::Login { sign, code };
        let leave = FromPhone::Does(Does::Leave);
        assert_eq!(heard, [FromPhone::Alive, login, leave]);
        assert!(came.is_empty());
    }

    #[test]
    fn a_message_that_is_too_long_is_refused_by_its_head_alone() {
        assert_eq!(next(&mut vec![0, 0, 0, 101], 100), Err(Broken::TooLong));
        assert_eq!(next(&mut vec![0, 0, 0, 100], 100), Ok(None));
        assert_eq!(next(&mut vec![0, 0, 0], 100), Ok(None));
    }

    #[test]
    fn what_is_no_message_is_refused() {
        for json in [
            "",
            "{}",
            "7",
            r#""login""#,
            r#"{"open_file":{"path":"x"}}"#,
            r#"{"login":{}}"#,
            r#"{"back":{"ticket":"x"}}"#,
        ] {
            assert_eq!(next(&mut framed(json), 100), Err(Broken::Unknown), "{json}");
        }
    }

    #[test]
    fn a_secret_in_a_message_is_not_printed() {
        let said = FromPhone::Login {
            sign: "abc".to_owned(),
            code: Some(Told("letters".to_owned())),
        };
        assert_eq!(
            format!("{said:?}"),
            r#"Login { sign: "abc", code: Some(hidden) }"#
        );
    }

    #[test]
    fn a_message_to_the_phone_is_its_length_and_its_json() {
        let bytes = written(&ToPhone::No).unwrap();
        assert_eq!(bytes, framed(r#""no""#));
        let bytes = written(&ToPhone::In { alive_secs: 15 }).unwrap();
        assert_eq!(bytes, framed(r#"{"in":{"alive_secs":15}}"#));
    }

    #[test]
    fn only_what_is_new_on_the_drum_is_told() {
        let drum = |now_ms, cards| Drum {
            now_ms,
            phrase: "a phrase",
            cards,
        };
        let first = drum(1, vec![card(1, "one"), card(2, "two")]);
        let all = first.news(None).unwrap();
        assert_eq!((all.all, all.cards.len()), (vec![1, 2], 2));
        assert_eq!(drum(9, first.cards.clone()).news(Some(&first)), None);
        let second = drum(9, vec![card(2, "three")]);
        let news = second.news(Some(&first)).unwrap();
        assert_eq!((news.now_ms, news.all), (9, vec![2]));
        assert_eq!(news.cards, [card(2, "three")]);
        // One that closed is told by the list of all alone.
        let third = drum(10, Vec::new()).news(Some(&second)).unwrap();
        assert!(third.all.is_empty() && third.cards.is_empty());
    }
}
