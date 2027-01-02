//! What the phone does in the terminals of a desk: its keys, its lines and its answers, the size it holds one at, and
//! the screen it is shown.

use std::collections::BTreeMap;
use std::time::Instant;

use super::Desk;
use super::phone::asked_on;
use crate::cells::Colours;
use crate::keys::{Key, Mods, Press};
use crate::outside::Spot;
use crate::paste::paste;
use crate::phone::ask::{Ask, read};
use crate::phone::card::What;
use crate::phone::does::{PhoneKey, Said, With};
use crate::phone::plain::rows;
use crate::phone::rows::Shown;
use crate::phone::turns::{Begins, GoesOn, Input, Reply, Turn};
use crate::stack::Number;
use crate::terminal::Terminal;

/// For so many checks of an answer its question is not told again. constant: the figure, the Return and what the agent
/// makes of them each take one.
const CHECKS: u32 = 3;

/// A line with more letters goes as a paste to a program that asked for that. constant: the spec of issue 41.
const LONG: usize = 200;

/// What came of a turn.
#[derive(Debug, Default)]
pub struct Did {
    /// What follows it in the same terminal, and when.
    pub next: Option<(Input, Instant)>,
    /// What the phone is told.
    pub said: Option<Said>,
}

impl Did {
    /// There is no such terminal any more. A key or a line for it is nothing that anybody waits for.
    #[must_use]
    pub fn nothing(turn: &Turn) -> Self {
        let said = match &turn.input {
            Input::Answer(reply) | Input::Look(reply) => Some(not_done(turn.id, reply)),
            Input::Key(_) | Input::Line(_) | Input::Return => None,
        };
        Self { next: None, said }
    }

    /// The line stays with the phone, since a question stands there.
    const fn not_sent(id: Number) -> Self {
        Self {
            next: None,
            said: Some(Said::NotSent(id)),
        }
    }
}

/// How the phone is told that an answer was not given.
const fn not_done(id: Number, reply: &Reply) -> Said {
    match reply.with {
        With::Choice(_) => Said::NotAnswered(id),
        With::Words(_) => Said::NotSent(id),
    }
}

impl Desk {
    /// Whether this terminal or split is here.
    #[must_use]
    pub fn holds(&self, id: Number) -> bool {
        self.terminals.contains_key(&id)
    }

    /// Lets each terminal that is open on a phone have the size it is held at, and every other one that of its place.
    pub fn hold(&mut self, open: &BTreeMap<Number, [usize; 2]>) {
        let mut has_changed = false;
        for (id, one) in &mut self.terminals {
            let held = open.get(id).copied();
            has_changed |= one.held != held;
            one.held = held;
        }
        if has_changed {
            self.fit();
        }
    }

    /// The screen of a terminal as the phone shows it.
    pub fn phone_screen(&mut self, id: Number, now: Instant) -> Option<Shown> {
        let one = self.terminals.get_mut(&id)?;
        one.refresh(now, &self.config);
        let colours = Colours {
            palette: one.look.palette,
            letters: one.look.letters,
            background: one.look.background,
        };
        Some(Shown::of(id, &one.screen, &colours))
    }

    /// A finger moves the view of a terminal by so many rows, as the wheel does.
    pub fn phone_scrolls(&mut self, id: Number, lines: i32, now: Instant) {
        let Some(one) = self.terminals.get(&id) else {
            return;
        };
        // For a program that takes the mouse the wheel turns in the middle.
        let spot = Spot {
            column: one.size().columns / 2,
            row: one.size().rows / 2,
            right_half: false,
        };
        self.scroll_in(id, lines, (Some(spot), Mods::NONE), now);
    }

    /// Does the next thing that the phone wants typed.
    pub fn phone_turn(&mut self, turn: &Turn, now: Instant) -> Did {
        let id = turn.id;
        match &turn.input {
            Input::Key(key) => self.phone_types(id, &key.press(), now),
            Input::Line(text) if text.0.is_empty() => {
                self.phone_types(id, &PhoneKey::Enter.press(), now)
            }
            Input::Line(text) => self.phone_line(id, &text.0, now),
            Input::Return if self.phone_asks(id, now) => Did::not_sent(id),
            Input::Return => self.phone_types(id, &PhoneKey::Enter.press(), now),
            Input::Answer(reply) => self.phone_answers(id, reply, now),
            Input::Look(reply) => self.phone_looks(id, reply, now),
        }
    }

    fn phone_types(&mut self, id: Number, press: &Press, now: Instant) -> Did {
        let took = self.key_in(id, press, now);
        Did {
            next: None,
            said: (!took).then_some(Said::Busy(id)),
        }
    }

    /// Types a line; Return follows as a message of its own, since agents take one that comes in one piece with much
    /// text for a new line.
    fn phone_line(&mut self, id: Number, text: &str, now: Instant) -> Did {
        if self.phone_asks(id, now) {
            return Did::not_sent(id);
        }
        let is_long = text.chars().count() > LONG || text.contains(['\t', '\n']);
        let most = self.config.paste_max_bytes;
        let bytes = self.terminals.get_mut(&id).and_then(|one| {
            one.used = true;
            one.refresh_modes();
            // safe-because: one that is too large is sent as none, and the phone is told
            paste(text, one.modes().wrapped_paste && is_long, most).ok()
        });
        if !bytes.is_some_and(|bytes| self.send_to(id, bytes, now)) {
            return Did {
                next: None,
                said: Some(Said::Busy(id)),
            };
        }
        // A list of several rows may itself look like a question, in the line of the agent that it was typed into.
        let enter = if text.contains('\n') {
            Input::Key(PhoneKey::Enter)
        } else {
            Input::Return
        };
        Did {
            next: Some((enter, now + self.config.phone_return_ms)),
            said: None,
        }
    }

    /// A terminal at its newest line, as it stands at this moment.
    fn phone_looks_at(&mut self, id: Number, now: Instant) -> Option<&Terminal> {
        let one = self.terminals.get_mut(&id)?;
        one.to_newest();
        one.refresh(now, &self.config);
        Some(one)
    }

    /// Whether an agent or a program asks at this moment: no line goes there.
    fn phone_asks(&mut self, id: Number, now: Instant) -> bool {
        let one = self.phone_looks_at(id, now);
        one.is_some_and(|one| asked_on(one).is_some())
    }

    /// The question that stands on the screen of a terminal at this moment.
    fn phone_ask(&mut self, id: Number, now: Instant) -> Option<Ask> {
        read(&rows(&self.phone_looks_at(id, now)?.screen))
    }

    fn phone_answers(&mut self, id: Number, reply: &Reply, now: Instant) -> Did {
        let press = match reply.begins(self.phone_ask(id, now).as_ref()) {
            Begins::Number(choice) => figure(choice),
            Begins::Escape => PhoneKey::Esc.press(),
            Begins::Not => return self.phone_fails(id, reply, now),
        };
        if !self.key_in(id, &press, now) {
            return self.phone_fails(id, reply, now);
        }
        if let Some(one) = self.terminals.get_mut(&id) {
            let until = now + self.config.phone_check_ms * CHECKS;
            one.standing.answered(until);
        }
        let look = Input::Look(reply.clone());
        Did {
            next: Some((look, now + self.config.phone_check_ms)),
            said: None,
        }
    }

    fn phone_looks(&mut self, id: Number, reply: &Reply, now: Instant) -> Did {
        match (reply.goes_on(self.phone_ask(id, now).as_ref()), &reply.with) {
            (GoesOn::Return, _) => self.phone_types(id, &PhoneKey::Enter.press(), now),
            (GoesOn::Words, With::Words(words)) => self.phone_line(id, &words.0, now),
            (GoesOn::Fails, _) => self.phone_fails(id, reply, now),
            (GoesOn::Done | GoesOn::Words, _) => Did::default(),
        }
    }

    /// An answer did not reach who asked. When a question stands there still, the terminal asks as before.
    fn phone_fails(&mut self, id: Number, reply: &Reply, now: Instant) -> Did {
        let still_asks = self.phone_ask(id, now).is_some();
        if let Some(one) = self.terminals.get_mut(&id).filter(|_| still_asks) {
            one.standing.not_answered();
            // Who never told by a mark that it asks would never take it back.
            if one.moods.what() == What::Agent {
                one.moods.asks_still(now);
            }
        }
        Did {
            next: None,
            said: Some(not_done(id, reply)),
        }
    }
}

/// The key of a figure from 1 to 9.
fn figure(number: usize) -> Press {
    let typed = number.to_string();
    Press {
        key: Key::Char(typed.chars().next().unwrap_or('0')),
        typed,
        mods: Mods::NONE,
    }
}
