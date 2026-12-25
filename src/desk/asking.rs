//! Saving the text of terminals, and the question before they close.

use std::time::Instant;

use tracing::info;

use super::{Desk, Order};
use crate::error::Error;
use crate::keys::{Key, Mods, Press};
use crate::lanes::{Job, Ticket};
use crate::outside::SaveOrder;
use crate::sheet::Reply;
use crate::stack::Number;

/// What closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Closes {
    /// The split of this shell, or the terminal with all its splits.
    One(Ticket),
    /// This window with all its terminals.
    Window,
    /// Every window.
    All,
}

/// The keys that answer.
const REPLIES: [(Key, Reply); 6] = [
    (Key::Return, Reply::Yes),
    (Key::Char('y'), Reply::Yes),
    (Key::Char('Y'), Reply::Yes),
    (Key::Char('n'), Reply::No),
    (Key::Char('N'), Reply::No),
    (Key::Escape, Reply::Stay),
];

/// Something that closes as soon as its text is saved.
pub(super) struct Closing {
    what: Closes,
    /// The shells whose text is still to be saved.
    left: Vec<Ticket>,
    /// The one whose text is being saved.
    now: Ticket,
}

impl Desk {
    /// Whether closing would lose something the operator worked on.
    #[must_use]
    pub fn worth_asking(&self) -> bool {
        self.config.ask_save && self.terminals.values().any(|one| one.used)
    }

    /// Asks once for all terminals of all windows.
    pub fn ask_about_all(&mut self, now: Instant) {
        self.ask(Closes::All, now);
    }

    /// Closes this window with all its terminals, once it is answered whether their text is saved.
    pub fn close_window(&mut self, now: Instant) {
        self.ask(Closes::Window, now);
    }

    /// Closes this window with all its terminals; saves their text before, if that is wanted.
    pub fn close_all(&mut self, save: bool, now: Instant) {
        self.asked.clear();
        self.begin_closing(Closes::Window, save, now);
    }

    /// Asks whether the text is saved before something closes. Where there is nothing to ask it closes at once.
    pub(super) fn ask(&mut self, what: Closes, now: Instant) {
        if self.asked.contains(&what) {
            return;
        }
        let one = |ticket: Ticket| self.by_ticket(ticket).is_some_and(|(_, used)| used);
        let worth = match what {
            // With splits more closes than the operator sees, so that is asked in any case.
            Closes::One(ticket) => {
                (self.config.ask_save && one(ticket)) || self.closing_with(ticket).len() > 1
            }
            Closes::Window => self.worth_asking(),
            Closes::All => true,
        };
        if worth {
            self.asked.push(what);
            self.close_menu();
            self.close_roll();
        } else {
            self.begin_closing(what, false, now);
        }
    }

    /// The number of the terminal with this shell, and whether the operator ever used it.
    fn by_ticket(&self, ticket: Ticket) -> Option<(Number, bool)> {
        let mut all = self.terminals.iter();
        all.find(|(_, one)| one.ticket == ticket)
            .map(|(number, one)| (*number, one.used))
    }

    /// The shells that close with this one: those of all splits, when it is that of a terminal.
    fn closing_with(&self, ticket: Ticket) -> Vec<Ticket> {
        let number = self.by_ticket(ticket).map(|(number, _)| number);
        let parts = number.and_then(|number| self.parts.get(&number));
        let Some(parts) = parts else {
            return vec![ticket];
        };
        let numbers = parts.numbers().into_iter();
        let one = |number| Some(self.terminals.get(&number)?.ticket);
        numbers.filter_map(one).collect()
    }

    /// What the operator is asked at this moment.
    #[must_use]
    pub fn question(&self) -> Option<String> {
        Some(match self.asked.first()? {
            Closes::Window | Closes::All => {
                "Save the text of all terminals before they close?".to_owned()
            }
            Closes::One(ticket) if self.closing_with(*ticket).len() > 1 => {
                let splits = self.closing_with(*ticket).len() - 1;
                let whose = if splits == 1 { "split" } else { "splits" };
                format!(
                    "Save the text of this terminal and its {splits} {whose} before they close?"
                )
            }
            Closes::One(ticket) => match self.by_ticket(*ticket) {
                Some((number, _)) if self.selected() != Some(number) => {
                    format!("Save the text of terminal {number} before it closes?")
                }
                _ => "Save the text before it closes?".to_owned(),
            },
        })
    }

    /// Whether a key was pressed while a question is open. Only the keys that answer it do anything.
    pub(super) fn answered(&mut self, press: &Press, now: Instant) -> bool {
        if self.asked.is_empty() {
            return false;
        }
        let bare = !press.mods.has(Mods::CMD) && !press.mods.has(Mods::CTRL);
        let reply = REPLIES.iter().find(|(key, _)| bare && *key == press.key);
        if let Some((_, reply)) = reply {
            self.reply(*reply, now);
        }
        true
    }

    /// Takes the answer to the question that is open.
    pub(super) fn reply(&mut self, reply: Reply, now: Instant) {
        if self.asked.is_empty() {
            return;
        }
        let what = self.asked.remove(0);
        self.pacing.changed = true;
        match (reply, what) {
            (Reply::Stay, _) => {}
            (Reply::Yes | Reply::No, Closes::All) => {
                self.orders.push(Order::CloseAll(reply == Reply::Yes));
            }
            (Reply::Yes | Reply::No, _) => self.begin_closing(what, reply == Reply::Yes, now),
        }
    }

    fn begin_closing(&mut self, what: Closes, save: bool, now: Instant) {
        let own = match what {
            Closes::One(ticket) => Some(self.closing_with(ticket)),
            Closes::Window | Closes::All => None,
        };
        let wanted = |ticket: Ticket| own.as_ref().is_none_or(|own| own.contains(&ticket));
        let all = self.terminals.values().filter(|one| save && one.used);
        let left = all.map(|one| one.ticket).filter(|one| wanted(*one));
        self.closing = Some(Closing {
            what,
            left: left.collect(),
            now: 0,
        });
        self.go_on_closing(now);
    }

    /// Saves the next text of what is to close; when none is left, it closes.
    fn go_on_closing(&mut self, now: Instant) {
        let Some(mut closing) = self.closing.take() else {
            return;
        };
        while let Some(ticket) = closing.left.pop() {
            match self.save(ticket, now) {
                Some(true) => {
                    self.say("Saving the text", now);
                    closing.now = ticket;
                    self.closing = Some(closing);
                    return;
                }
                // Why it is not saved was said, and what was to close stays open.
                Some(false) => return,
                // It is gone, or never had a program.
                None => {}
            }
        }
        match closing.what {
            Closes::One(ticket) => {
                if let Some((number, _)) = self.by_ticket(ticket) {
                    self.close(number, now);
                }
            }
            Closes::Window | Closes::All => self.quit(now),
        }
    }

    /// Lets a helper save the text of a terminal. Answers whether it takes the job, or `None` when there is no text.
    fn save(&mut self, ticket: Ticket, now: Instant) -> Option<bool> {
        let folder = self.config.save_folder.clone();
        let mut all = self.terminals.values_mut();
        let terminal = all.find(|one| one.ticket == ticket)?;
        let session = terminal.session;
        let stands_in = terminal.folder.clone();
        let text = terminal.shell()?.text();
        let order = SaveOrder {
            session,
            folder,
            stands_in,
            text,
        };
        Some(self.give(Job::Save(ticket, order), now))
    }

    /// Saves the text of the selected terminal.
    pub(super) fn save_front(&mut self, now: Instant) {
        let ticket = self.front_mut().map(|one| one.ticket);
        if ticket.and_then(|ticket| self.save(ticket, now)).is_none() {
            self.say("There is no text to save", now);
        }
    }

    /// A text was saved, or not.
    pub(super) fn saved(&mut self, ticket: Ticket, saved: Result<String, Error>, now: Instant) {
        let waits = self.closing.as_ref().is_some_and(|one| one.now == ticket);
        match saved {
            Ok(place) => {
                info!("text saved");
                self.say(format!("Saved in {place}"), now);
                if waits {
                    self.go_on_closing(now);
                }
            }
            Err(error) => {
                if waits {
                    self.closing = None;
                }
                self.failed("The text is not saved", &error, now);
            }
        }
    }
}
