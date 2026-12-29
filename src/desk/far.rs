//! What a desk knows of the main terminals of other windows, and what it does when the windows act together: it tells
//! of its own, and does a line of the menu that was ordered for one of its terminals.

use std::time::Instant;

use uuid::Uuid;

use super::asking::Closes;
use super::orders::ForOne;
use super::{Desk, Order};
use crate::cluster::Toward;
use crate::commands::Command;
use crate::stack::Number;
use crate::theme::{Colour, Palette};

/// What a terminal does as soon as its window displays it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Due {
    /// A split, by its command.
    Splits(Command),
    /// This virtual split of it comes back.
    Brings(Number),
}

/// What a window knows of a main terminal that another window has.
#[derive(Debug, Clone, PartialEq)]
pub struct Far {
    /// Its number.
    pub root: Number,
    /// How many terminals it is, with its splits.
    pub count: usize,
    /// Whether one of them was used.
    pub used: bool,
    /// Whether text is selected in the main one.
    pub has_text: bool,
    /// The sides where the main one has a split.
    pub taken: Vec<Toward>,
    /// The colour of the letters of the main one.
    pub letters: Option<Colour>,
    /// The palette of the main one.
    pub palette: Option<Palette>,
    /// Its virtual splits, each with its name.
    pub virtuals: Vec<(Number, String)>,
    /// Whether its window displays it.
    pub displayed: bool,
    /// The sessions of all its terminals: their saved text stays while they run.
    pub sessions: Vec<Uuid>,
}

impl Desk {
    /// What the other windows are told of the main terminals of this one.
    pub fn far(&mut self) -> Vec<Far> {
        let shown = self.shows_root();
        let roots: Vec<Number> = self.roots().collect();
        let mut all = Vec::new();
        for root in roots {
            let numbers = self.clusters.get(&root).map(|kept| kept.cluster.numbers());
            let numbers: Vec<Number> = numbers.into_iter().flatten().collect();
            let used = |number: &Number| self.terminals.get(number).is_some_and(|one| one.used);
            let session = |number: &Number| self.terminals.get(number).map(|one| one.session);
            let sessions = numbers.iter().filter_map(session).collect();
            all.push(Far {
                root,
                count: numbers.len(),
                used: numbers.iter().any(used),
                has_text: self.has_text(root),
                taken: self
                    .in_its_cluster(root)
                    .map_or_else(Vec::new, |(_, taken)| taken),
                letters: self.terminals.get(&root).map(|one| one.look.letters),
                palette: self.terminals.get(&root).map(|one| one.look.palette),
                virtuals: self.virtuals_of(root),
                displayed: shown == Some(root),
                sessions,
            });
        }
        all
    }

    /// Notes what the other windows tell of their main terminals. The window itself shows of them only which there
    /// are; the rest is for the drum and the menu on it.
    pub fn know_of(&mut self, elsewhere: Vec<Far>) {
        if self.among.elsewhere == elsewhere {
            return;
        }
        let roots = |all: &[Far]| all.iter().map(|far| far.root).collect::<Vec<Number>>();
        if roots(&self.among.elsewhere) != roots(&elsewhere) {
            self.pacing.changed = true;
        }
        self.over.changed |= self.over.drum.is_some();
        self.among.elsewhere = elsewhere;
    }

    /// Whether no other window has a terminal.
    pub(super) const fn is_alone(&self) -> bool {
        self.among.elsewhere.is_empty()
    }

    /// What is known of a main terminal that another window has.
    pub(super) fn far_one(&self, root: Number) -> Option<&Far> {
        self.among.elsewhere.iter().find(|far| far.root == root)
    }

    /// Whether a terminal is displayed, in this window or in another one.
    pub(super) fn any_displayed(&self) -> bool {
        self.shows_root().is_some() || self.among.elsewhere.iter().any(|far| far.displayed)
    }

    /// Whether this window fills the screen.
    #[must_use]
    pub const fn is_filling(&self) -> bool {
        self.pointer.filling
    }

    /// "Make virtual all": every terminal of every window goes out of sight and runs on, and nothing is asked.
    pub(super) fn hide_all(&mut self) {
        self.orders.push(Order::HideAll);
    }

    /// "Close all": asks once, always, and then every terminal of every window closes. Draken stays.
    pub(super) fn close_all_by_line(&mut self, now: Instant) {
        self.ask(Closes::AllAndStay, now);
    }

    /// Notes where what this window shows stands, before all are hidden: there it is displayed again.
    pub fn note_for_hiding(&mut self) {
        if !self.is_away() {
            self.note_where_it_stood();
        }
    }

    /// Does a line of the menu for a main terminal of this window, where it is. A split is made when the terminal is
    /// displayed here, as the take before the order has left it. What is said of it goes to the window that ordered
    /// it, too.
    pub fn do_for(&mut self, root: Number, line: ForOne, now: Instant) {
        let Some(ticket) = self.terminals.get(&root).map(|one| one.ticket) else {
            return;
        };
        let before = self.notice.clone();
        match line {
            ForOne::Does(command) if splits(command) => {
                self.once_displayed(root, Due::Splits(command), now);
            }
            ForOne::Does(Command::MakeVirtual) => {
                if self.shows_root() == Some(root) {
                    self.put_away(now);
                }
            }
            ForOne::Does(command) => {
                if self.where_it_is((root, ticket), command, now) {
                    self.among.for_other.push(ticket);
                }
            }
            ForOne::Letters(colour) => self.dress_one(root, |look| look.letters = colour, now),
            ForOne::Palette(palette) => self.choose_palette(root, palette, now),
            ForOne::Brings(split) => self.once_displayed(root, Due::Brings(split), now),
            ForOne::Closes(save) => {
                let own = self.clusters.get(&root).map(|kept| kept.cluster.numbers());
                let own: Vec<Number> = own.into_iter().flatten().collect();
                let tickets = own.iter().filter_map(|number| self.terminals.get(number));
                self.among.for_other = tickets.map(|one| one.ticket).collect();
                self.begin_closing(Closes::One(ticket), save, now);
            }
        }
        if self.notice != before {
            self.pass_word();
        }
    }

    /// Notes what a main terminal is to do as soon as this window displays it. A window that is still to open does it
    /// when it has its size.
    fn once_displayed(&mut self, root: Number, due: Due, now: Instant) {
        self.among.due = Some((root, due));
        if self.canvas.is_some() {
            self.do_as_displayed(now);
        }
    }

    /// Makes the split that was ordered for a main terminal, or brings the virtual one back, when this window displays
    /// that terminal.
    pub(super) fn do_as_displayed(&mut self, now: Instant) {
        let due = self.among.due.take();
        match due.filter(|(root, _)| self.shows_root() == Some(*root)) {
            Some((root, Due::Splits(command))) => {
                self.select(root);
                self.command(command, now);
            }
            Some((root, Due::Brings(split))) if self.root_of(split) == Some(root) => {
                self.seen_again(split);
            }
            Some((_, Due::Brings(_))) | None => {}
        }
    }

    /// Notes what was said last for the window that ordered a line here.
    pub(super) fn pass_word(&mut self) {
        self.among.word = self.notice().map(str::to_owned);
    }

    /// What was said here of a line that another window ordered, since this was last asked.
    pub fn take_word(&mut self) -> Option<String> {
        self.among.word.take()
    }
}

/// Whether a command makes a split.
pub(super) const fn splits(command: Command) -> bool {
    matches!(command, Command::Split(_) | Command::NewVirtual)
}
