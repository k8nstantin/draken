//! What waits to be typed into the terminals for the phones, each terminal in its own order, and how an answer to a
//! question goes: what is typed first, and what after a look at the screen.

use std::time::Instant;

use crate::phone::ask::{Ask, Question};
use crate::phone::does::{PhoneKey, With};
use crate::phone::gate::PhoneId;
use crate::phone::told::Told;
use crate::stack::Number;

/// So much waits for one phone at most, for all terminals together. constant: far more than a thumb gives in the time of one answer.
const MOST: usize = 64;

/// An answer that is on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The question it was given to.
    pub asked: Question,
    /// The answer.
    pub with: With,
}

/// Something to do in a terminal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// A key.
    Key(PhoneKey),
    /// A line, with Return a moment later.
    Line(Told),
    /// That Return, which a question on the screen keeps back.
    Return,
    /// An answer to a question.
    Answer(Reply),
    /// The look at what came of an answer.
    Look(Reply),
}

/// How an answer begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Begins {
    /// With the number of the choice.
    Number(usize),
    /// With Escape: the question goes, and the words come after it.
    Escape,
    /// Not at all: that question does not stand there.
    Not,
}

/// How it goes on after a look at the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoesOn {
    /// It is done.
    Done,
    /// The choice is marked and waits for Return.
    Return,
    /// The question is gone: now the words.
    Words,
    /// It did not work, and nothing more is typed.
    Fails,
}

impl Reply {
    fn stands<'a>(&self, now: Option<&'a Ask>) -> Option<&'a Ask> {
        now.filter(|ask| ask.question == self.asked)
    }

    /// What is typed first, when this stands on the screen of a terminal that asks.
    #[must_use]
    pub fn begins(&self, now: Option<&Ask>) -> Begins {
        let has = |choice| (1..=self.asked.choices.len()).contains(&choice);
        match (self.stands(now), &self.with) {
            (Some(_), With::Choice(choice)) if has(*choice) => Begins::Number(*choice),
            (Some(_), With::Words(_)) => Begins::Escape,
            (Some(_), With::Choice(_)) | (None, _) => Begins::Not,
        }
    }

    /// What is typed after that, when this stands on the screen by now.
    #[must_use]
    pub fn goes_on(&self, now: Option<&Ask>) -> GoesOn {
        match (self.stands(now), &self.with) {
            (Some(ask), With::Choice(choice)) if ask.at == *choice => GoesOn::Return,
            (Some(_), _) => GoesOn::Fails,
            (None, With::Choice(_)) => GoesOn::Done,
            (None, With::Words(_)) => GoesOn::Words,
        }
    }
}

/// One thing that waits.
#[derive(Debug)]
struct Waiting {
    who: PhoneId,
    id: Number,
    due: Instant,
    input: Input,
}

/// All that waits.
#[derive(Debug, Default)]
pub struct Turns(Vec<Waiting>);

/// What is to be done now, and its place in the order of its terminal.
#[derive(Debug)]
pub struct Turn {
    /// The phone that wants it.
    pub who: PhoneId,
    /// The terminal.
    pub id: Number,
    /// What is to be done.
    pub input: Input,
    place: usize,
}

impl Turns {
    /// Adds something of a phone for a terminal, after all that waits for it already. Answers whether there was room.
    pub fn add(&mut self, (who, id): (PhoneId, Number), input: Input, now: Instant) -> bool {
        let has_room = self.0.iter().filter(|one| one.who == who).count() < MOST;
        if has_room {
            self.0.push(Waiting {
                who,
                id,
                due: now,
                input,
            });
        }
        has_room
    }

    /// Lets something else come before all that waits for the same terminal, after a while.
    pub fn follow(&mut self, turn: &Turn, input: Input, due: Instant) {
        let place = turn.place.min(self.0.len());
        let (who, id) = (turn.who, turn.id);
        self.0.insert(
            place,
            Waiting {
                who,
                id,
                due,
                input,
            },
        );
    }

    /// The first thing of each terminal, with its place.
    fn firsts(&self) -> impl Iterator<Item = (usize, &Waiting)> {
        let is_first = |(place, one): &(usize, &Waiting)| {
            !self.0.iter().take(*place).any(|before| before.id == one.id)
        };
        self.0.iter().enumerate().filter(is_first)
    }

    /// Takes the next thing that is due.
    pub fn take(&mut self, now: Instant) -> Option<Turn> {
        let place = self.firsts().find(|(_, one)| one.due <= now)?.0;
        let Waiting { who, id, input, .. } = self.0.remove(place);
        Some(Turn {
            who,
            id,
            input,
            place,
        })
    }

    /// When the next one is due.
    #[must_use]
    pub fn next(&self) -> Option<Instant> {
        self.firsts().map(|(_, one)| one.due).min()
    }

    /// Only what these phones want is left.
    pub fn only_of(&mut self, is_there: impl Fn(PhoneId) -> bool) {
        self.0.retain(|one| is_there(one.who));
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Begins, GoesOn, Input, Reply, Turns};
    use crate::phone::ask::{Ask, Question};
    use crate::phone::does::{PhoneKey, With};
    use crate::phone::told::Told;

    fn question(text: &str) -> Question {
        Question {
            text: text.to_owned(),
            choices: vec!["Yes".to_owned(), "No".to_owned()],
        }
    }

    fn ask(text: &str, at: usize) -> Ask {
        Ask {
            question: question(text),
            at,
            lines: vec![[1, 1], [2, 2]],
            row: 0,
            has_own_mark: true,
        }
    }

    fn reply(with: With) -> Reply {
        Reply {
            asked: question("Go?"),
            with,
        }
    }

    #[test]
    fn a_choice_is_typed_only_at_its_own_question_and_confirmed_only_where_the_mark_stands_at_it() {
        let second = reply(With::Choice(2));
        assert_eq!(second.begins(Some(&ask("Go?", 1))), Begins::Number(2));
        assert_eq!(second.begins(Some(&ask("Stop?", 1))), Begins::Not);
        assert_eq!(second.begins(None), Begins::Not);
        for none in [0, 3] {
            let one = reply(With::Choice(none));
            assert_eq!(one.begins(Some(&ask("Go?", 1))), Begins::Not);
        }
        assert_eq!(second.goes_on(Some(&ask("Go?", 2))), GoesOn::Return);
        assert_eq!(second.goes_on(Some(&ask("Go?", 1))), GoesOn::Fails);
        assert_eq!(second.goes_on(None), GoesOn::Done);
        assert_eq!(second.goes_on(Some(&ask("Next?", 2))), GoesOn::Done);
    }

    #[test]
    fn words_are_typed_only_once_the_question_is_gone() {
        let words = reply(With::Words(Told("neither".to_owned())));
        assert_eq!(words.begins(Some(&ask("Go?", 1))), Begins::Escape);
        assert_eq!(words.begins(Some(&ask("Stop?", 1))), Begins::Not);
        assert_eq!(words.goes_on(None), GoesOn::Words);
        assert_eq!(words.goes_on(Some(&ask("Go?", 1))), GoesOn::Fails);
    }

    #[test]
    fn each_terminal_keeps_its_order_and_waits_for_nobody_else() {
        let now = Instant::now();
        let later = now + Duration::from_millis(60);
        let key = Input::Key;
        let mut turns = Turns::default();
        assert!(turns.add((7, 1), key(PhoneKey::Up), now));
        let first = turns.take(now).unwrap();
        assert!(turns.add((7, 1), key(PhoneKey::Down), now));
        turns.follow(&first, key(PhoneKey::Enter), later);
        assert!(turns.add((7, 2), key(PhoneKey::Esc), now));
        assert_eq!(turns.next(), Some(now));
        let taken = |turns: &mut Turns, at| turns.take(at).map(|turn| (turn.id, turn.input));
        assert_eq!(taken(&mut turns, now), Some((2, key(PhoneKey::Esc))));
        assert_eq!(taken(&mut turns, now), None);
        assert_eq!(turns.next(), Some(later));
        assert_eq!(taken(&mut turns, later), Some((1, key(PhoneKey::Enter))));
        assert_eq!(taken(&mut turns, later), Some((1, key(PhoneKey::Down))));
        assert_eq!(turns.next(), None);
    }

    #[test]
    fn no_more_waits_than_there_is_room_for_and_a_removed_phone_leaves_nothing() {
        let now = Instant::now();
        let mut turns = Turns::default();
        let added = (0..70).filter(|_| turns.add((7, 1), Input::Key(PhoneKey::Up), now));
        assert_eq!(added.count(), 64);
        // Another phone has room of its own.
        assert!(turns.add((8, 1), Input::Key(PhoneKey::Down), now));
        turns.only_of(|who| who == 8);
        assert_eq!(turns.take(now).unwrap().who, 8);
        assert_eq!(turns.next(), None);
    }
}
