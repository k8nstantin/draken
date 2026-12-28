//! Saving the text of terminals, and the question before they close.

use std::time::Instant;

use tracing::info;

use super::orders::{ForOne, SaveFirst};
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
    /// The terminal of this shell, and with it all its splits when it is a main one.
    One(Ticket),
    /// This main terminal of another window with all its splits: the question stands here, and it closes there.
    Far(Number),
    /// Every window, and Draken ends.
    All,
    /// Every terminal of every window, as "Close all" orders it: this window stays and opens the called drum.
    AllAndStay,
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

/// What is said where a terminal has nothing to save. constant: the words of the notice.
pub(super) const NO_TEXT: &str = "There is no text to save";

impl Desk {
    /// Whether closing would lose something the operator worked on.
    #[must_use]
    pub fn worth_asking(&self) -> bool {
        self.config.ask_save && self.terminals.values().any(|one| one.used)
    }

    /// Whether a terminal is about to close: it is asked about, or its text is being saved.
    pub(super) fn is_closing(&self, ticket: Ticket) -> bool {
        let is_in = |what: &Closes| match what {
            Closes::One(root) => {
                let one = self.by_ticket(ticket);
                *root == ticket || one.is_some_and(|(it, _)| self.with_splits(*root).contains(&it))
            }
            Closes::All | Closes::AllAndStay => true,
            Closes::Far(_) => false,
        };
        let closing = self.closing.as_ref().map(|one| &one.what);
        self.asked.iter().chain(closing).any(is_in)
    }

    /// Asks once for all terminals of all windows.
    pub fn ask_about_all(&mut self, now: Instant) {
        self.ask(Closes::All, now);
    }

    /// Closes the main terminal in front with all its splits, as the red button does.
    pub fn close_front(&mut self, now: Instant) {
        let root = self
            .stack
            .front()
            .and_then(|root| self.terminals.get(&root));
        if let Some(ticket) = root.map(|one| one.ticket) {
            self.ask(Closes::One(ticket), now);
        }
    }

    /// Closes this window with all its terminals; saves their text before, if that is wanted.
    pub fn close_all(&mut self, save: SaveFirst, now: Instant) {
        self.asked.clear();
        self.begin_closing(Closes::All, save, now);
    }

    /// Closes every terminal of this window; saves their text before, if that is wanted. The window stays with nothing
    /// in it and opens the called drum, as the first window does at the start.
    pub fn close_all_and_stay(&mut self, save: SaveFirst, now: Instant) {
        self.asked.clear();
        self.begin_closing(Closes::AllAndStay, save, now);
    }

    /// Asks whether the text is saved before something closes. Where there is nothing to ask it closes at once.
    pub(super) fn ask(&mut self, what: Closes, now: Instant) {
        if self.asked.contains(&what) {
            return;
        }
        let one = |ticket: Ticket| self.by_ticket(ticket).is_some_and(|(_, used)| used);
        let worth = match what {
            // More than one closes only after a question.
            Closes::One(ticket) if self.with_splits(ticket).len() > 1 => true,
            Closes::One(ticket) => self.config.ask_save && one(ticket),
            Closes::Far(root) => {
                let far = self.far_one(root);
                far.is_some_and(|far| far.count > 1 || (self.config.ask_save && far.used))
            }
            Closes::All | Closes::AllAndStay => true,
        };
        if worth {
            self.asked.push(what);
            self.close_menu();
        } else {
            self.begin_closing(what, SaveFirst::No, now);
        }
    }

    /// The number of the terminal with this shell, and whether the operator ever used it.
    fn by_ticket(&self, ticket: Ticket) -> Option<(Number, bool)> {
        let mut all = self.terminals.iter();
        all.find(|(_, one)| one.ticket == ticket)
            .map(|(number, one)| (*number, one.used))
    }

    /// The terminals that close with the one of this shell: all of the cluster when it is the main one.
    fn with_splits(&self, ticket: Ticket) -> Vec<Number> {
        let Some((number, _)) = self.by_ticket(ticket) else {
            return Vec::new();
        };
        let kept = self.clusters.get(&number);
        kept.map_or_else(|| vec![number], |kept| kept.cluster.numbers().collect())
    }

    /// What the operator is asked at this moment.
    #[must_use]
    pub fn question(&self) -> Option<String> {
        Some(match self.asked.first()? {
            Closes::All | Closes::AllAndStay => {
                "Save the text of all terminals before they close?".to_owned()
            }
            Closes::Far(root) => {
                let count = self.far_one(*root).map_or(1, |far| far.count);
                words_for(*root, count)
            }
            Closes::One(ticket) => match self.by_ticket(*ticket) {
                Some((number, _)) if self.with_splits(*ticket).len() > 1 => {
                    words_for(number, self.with_splits(*ticket).len())
                }
                Some((number, _)) if self.current() != Some(number) => words_for(number, 1),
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
        let save = match reply {
            Reply::Stay => return,
            Reply::Yes => SaveFirst::Yes,
            Reply::No => SaveFirst::No,
        };
        match what {
            Closes::All => self.orders.push(Order::CloseAll(save)),
            Closes::AllAndStay => self.orders.push(Order::CloseAndStay(save)),
            Closes::One(_) | Closes::Far(_) => self.begin_closing(what, save, now),
        }
    }

    pub(super) fn begin_closing(&mut self, what: Closes, save: SaveFirst, now: Instant) {
        let own = match what {
            Closes::One(ticket) => self.with_splits(ticket),
            Closes::All | Closes::AllAndStay => self.numbers(),
            Closes::Far(root) => {
                // The window that has it closes it, and saves its text.
                self.orders.push(Order::ForOne(root, ForOne::Closes(save)));
                return;
            }
        };
        let all = self.terminals.iter();
        let left = all
            .filter(|(number, one)| save == SaveFirst::Yes && one.used && own.contains(number))
            .map(|(_, one)| one.ticket);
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
            Closes::All => self.quit(now),
            Closes::AllAndStay => {
                for root in self.stack.order().to_vec() {
                    self.let_go_of(root, now);
                }
                self.stay_with_drum(now);
            }
            // Another window closes that one: nothing of it is ever kept here.
            Closes::Far(_) => {}
        }
    }

    /// Lets a helper save the text of a terminal. Answers whether it takes the job, or `None` when there is no text.
    pub(super) fn save(&mut self, ticket: Ticket, now: Instant) -> Option<bool> {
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
            self.say(NO_TEXT, now);
        }
    }

    /// A text was saved, or not.
    pub(super) fn saved(&mut self, ticket: Ticket, saved: Result<String, Error>, now: Instant) {
        let waits = self.closing.as_ref().is_some_and(|one| one.now == ticket);
        let for_other = self.among.for_other.contains(&ticket);
        self.among.for_other.retain(|other| *other != ticket);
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
        if for_other {
            self.pass_word();
        }
    }
}

/// The question before a terminal closes that is not the selected one, or that has splits.
fn words_for(number: Number, count: usize) -> String {
    if count > 1 {
        format!("{count} terminals close: terminal {number} with its splits. Save their text?")
    } else {
        format!("Save the text of terminal {number} before it closes?")
    }
}
