//! What all windows of Draken do together: they end, they close every terminal and one of them stays, they hide every
//! terminal into one of them, and one does a line of the menu that another one ordered for its terminal.

use std::time::Instant;

use tracing::info;

use crate::desk::{Cargo, Comes, ForOne};
use crate::stack::Number;
use crate::windows::{WindowNumber, Windows};

impl Windows {
    /// Cmd Q: where something would be lost the operator is asked once for all, and else every window closes and
    /// Draken ends.
    pub(crate) fn quit(&mut self, number: WindowNumber, now: Instant) {
        if self.order.iter().any(|one| one.desk.worth_asking()) {
            if let Some(desk) = self.desk_mut(number) {
                desk.ask_about_all(now);
            }
        } else {
            self.close_all(false, now);
        }
    }

    /// Every window closes with its terminals, and Draken ends.
    pub(crate) fn close_all(&mut self, save: bool, now: Instant) {
        for one in &mut self.order {
            one.desk.close_all(save, now);
        }
    }

    /// "Close all": every terminal of every window closes, and every window but this one is done with. This one stays
    /// with nothing in it and opens the called drum. A window whose text cannot be saved stays as it is, and says why.
    pub(crate) fn close_and_stay(&mut self, number: WindowNumber, save: bool, now: Instant) {
        info!(number, save, "every terminal closes, and one window stays");
        for one in &mut self.order {
            if one.number == number {
                one.desk.close_all_and_stay(save, now);
            } else {
                one.desk.close_all(save, now);
            }
        }
    }

    /// "Hide all": every terminal of every window goes out of sight and runs on. This window keeps them all and opens
    /// the called drum; the others are done with. Not while a window fills the screen.
    pub(crate) fn hide_all(&mut self, number: WindowNumber, now: Instant) {
        if self.order.iter().any(|one| one.desk.is_filling()) {
            self.say(number, "Leave the full screen first", now);
            return;
        }
        let others = self.order.iter().filter(|one| one.number != number);
        let others: Vec<WindowNumber> = others.map(|one| one.number).collect();
        let mut all_came = true;
        for other in others {
            all_came &= self.empty_into(other, number, now);
        }
        if let Some(desk) = self.desk_mut(number) {
            desk.note_for_hiding();
            desk.stay_with_drum(now);
        }
        if !all_came {
            self.say(number, "One starts or closes just now: try again", now);
        }
    }

    /// Hides what a window shows. Another window keeps all its terminals, and this one goes; the last one stays, empty.
    pub(crate) fn put_away(&mut self, number: WindowNumber, now: Instant) {
        let other = self.order.iter().find(|one| one.number != number);
        let Some(other) = other.map(|one| one.number) else {
            if let Some(desk) = self.desk_mut(number) {
                desk.go_away(now);
            }
            return;
        };
        if !self.empty_into(number, other, now) {
            self.say(number, "One starts or closes just now: try again", now);
        }
    }

    /// Hands every main terminal of one window to another, which keeps them hidden; the window that is empty then is
    /// done with. Answers whether all of them could go: one that starts or closes just now stays where it is.
    fn empty_into(&mut self, from: WindowNumber, to: WindowNumber, now: Instant) -> bool {
        let roots = self.desk_mut(from).map_or_else(Vec::new, |desk| {
            desk.note_for_hiding();
            desk.order().to_vec()
        });
        for root in roots {
            if let Some(cargo) = self.hand_over(from, root) {
                self.receive(to, cargo, Comes::Hidden);
            }
        }
        let is_empty = self.desk(from).is_some_and(|desk| desk.order().is_empty());
        if is_empty && let Some(desk) = self.desk_mut(from) {
            desk.quit(now);
        }
        is_empty
    }

    /// A line of the menu for a main terminal, done in the window that has it. What that window says of it is said in
    /// the window that ordered it too, also when it comes later.
    pub(crate) fn for_one(
        &mut self,
        number: WindowNumber,
        (root, line): (Number, ForOne),
        now: Instant,
    ) {
        let mut all = self.order.iter_mut();
        let Some(owner) = all.find(|one| one.desk.has(root)) else {
            self.say(number, "It starts or closes just now: try again", now);
            return;
        };
        owner.desk.do_for(root, line, now);
        if owner.number != number {
            self.speaks_to = Some(number);
        }
        self.pass_words(now);
    }

    /// What a window said of a line that another one ordered goes to that one.
    pub(crate) fn pass_words(&mut self, now: Instant) {
        let Some(to) = self.speaks_to else {
            return;
        };
        let words = self.order.iter_mut().filter(|one| one.number != to);
        let words: Vec<String> = words.filter_map(|one| one.desk.take_word()).collect();
        for word in words {
            self.say(to, &word, now);
        }
    }

    pub(crate) fn hand_over(&mut self, number: WindowNumber, root: Number) -> Option<Cargo> {
        self.desk_mut(number)?.hand_over(root)
    }

    pub(crate) fn receive(&mut self, number: WindowNumber, cargo: Cargo, comes: Comes) {
        if let Some(desk) = self.desk_mut(number) {
            desk.receive(cargo, comes);
        }
    }

    pub(crate) fn say(&mut self, number: WindowNumber, text: &str, now: Instant) {
        if let Some(desk) = self.desk_mut(number) {
            desk.say(text, now);
        }
    }
}

/// What a window is told of the terminals of the others: what every other window tells of its own.
pub(crate) fn of_others<T: Clone>(all: &[(WindowNumber, Vec<T>)], own: WindowNumber) -> Vec<T> {
    let others = all.iter().filter(|(number, _)| *number != own);
    others.flat_map(|(_, far)| far.iter().cloned()).collect()
}
