//! What a line of the menu does at the place the menu was opened on: for the selected terminal as its key does, for
//! the terminal of a picture of the drum where that terminal is, and on the front or on an outline for no terminal.

use std::time::Instant;

use tracing::info;

use super::asking::{Closes, NO_TEXT};
use super::far::splits;
use super::moving::FILLING;
use super::orders::ForOne;
use super::sheets::Aim;
use super::{Desk, Order};
use crate::commands::Command;
use crate::lanes::{Job, Ticket};
use crate::look::Look;
use crate::prompt::without_monster;
use crate::sheet::Act;
use crate::stack::Number;
use crate::terminal::Terminal;

impl Desk {
    /// Does a line of the menu that was opened there.
    pub(super) fn line(&mut self, of: Aim, act: &Act, now: Instant) {
        match act {
            Act::Command(command) => match of {
                Aim::Terminal(_) => self.command(*command, now),
                Aim::Picture(number) => self.command_on_picture(number, *command, now),
                Aim::Front | Aim::Outline => self.command_on_nothing(*command, now),
            },
            Act::Letters(colour) => match of.number() {
                Some(number) if self.terminals.contains_key(&number) => {
                    self.dress_one(number, |look| look.letters = *colour, now);
                }
                Some(number) => {
                    let line = ForOne::Letters(*colour);
                    self.orders.push(Order::ForOne(number, line));
                }
                None => {}
            },
            Act::Palette(palette) => match of.number() {
                Some(number) if self.terminals.contains_key(&number) => {
                    self.choose_palette(number, *palette, now);
                }
                Some(number) => {
                    let line = ForOne::Palette(*palette);
                    self.orders.push(Order::ForOne(number, line));
                }
                None => {}
            },
            Act::Bring(split) => self.bring(of, *split, now),
            Act::Folder(day) => self.open_folder(day.clone(), now),
            Act::Side(_)
            | Act::Back
            | Act::Nothing
            | Act::Answer(_)
            | Act::Tab(_)
            | Act::Set(..)
            | Act::Slide(_)
            | Act::Edit(_)
            | Act::Reset(_)
            | Act::ClosePanel => {}
        }
        self.over.changed = true;
    }

    /// Brings back a virtual split of the terminal the menu was opened on: it is seen and selected. On a picture that
    /// terminal is taken first, as for a new split, and where another window displays it, that one brings it back.
    fn bring(&mut self, of: Aim, split: Number, now: Instant) {
        match of {
            Aim::Terminal(_) => self.seen_again(split),
            Aim::Picture(number) if self.take_picture(number, now) => self.seen_again(split),
            Aim::Picture(number) => {
                let line = ForOne::Brings(split);
                self.orders.push(Order::ForOne(number, line));
            }
            Aim::Front | Aim::Outline => {}
        }
    }

    /// Selects a virtual split, which is seen by that.
    pub(super) fn seen_again(&mut self, split: Number) {
        info!(number = split, "a virtual split is seen again");
        self.select(split);
    }

    /// Changes the look of one terminal, wherever it is, and of no other. A monster that becomes another one
    /// shape-shifts.
    pub(super) fn dress_one(
        &mut self,
        number: Number,
        change: impl FnOnce(&mut Look),
        now: Instant,
    ) {
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        change(&mut terminal.look);
        self.keep_look(number, now);
    }

    /// A line on the front of the drum or on an outline, where there is no terminal: a new window comes as Cmd N
    /// brings it there, "Make virtual" has nothing to point at, and every other line does what it does on the drum.
    fn command_on_nothing(&mut self, command: Command, now: Instant) {
        if command == Command::NewWindow {
            self.new_window_for_none(now);
        } else if command != Command::MakeVirtual {
            self.command_on_drum(command, now);
        }
    }

    /// "Make virtual" for the terminal of a picture of the drum. One that this window displays goes out of sight
    /// with its splits, this window keeps it, and the drum stays; one that another window displays is hidden there;
    /// a split that the drum of its place shows goes behind the others. One that is out of sight already stays so.
    pub(super) fn virtual_on_picture(&mut self, number: Number, now: Instant) {
        if self.shows_root() == Some(number) {
            if self.is_filling() {
                self.say(FILLING, now);
                return;
            }
            self.note_for_hiding();
            self.stay_with_drum(now);
        } else if self.far_one(number).is_some_and(|far| far.displayed) {
            let line = ForOne::Does(Command::MakeVirtual);
            self.orders.push(Order::ForOne(number, line));
        } else if !self.clusters.contains_key(&number) {
            self.put_behind(number);
        }
    }

    /// A line on a picture of the drum, for the terminal that the picture shows.
    fn command_on_picture(&mut self, number: Number, command: Command, now: Instant) {
        let ticket = self.terminals.get(&number).map(|one| one.ticket);
        if command == Command::NewWindow {
            self.show_beside(number, now);
        } else if command == Command::MakeVirtual {
            self.virtual_on_picture(number, now);
        } else if !for_one(command) {
            self.command_on_drum(command, now);
        } else if splits(command) {
            self.split_taken(number, command, now);
        } else if command == Command::Close {
            self.ask(ticket.map_or(Closes::Far(number), Closes::One), now);
        } else if let Some(ticket) = ticket {
            self.where_it_is((number, ticket), command, now);
        } else {
            // Another window has it, and does it there.
            let line = ForOne::Does(command);
            self.orders.push(Order::ForOne(number, line));
        }
    }

    /// A split on a picture: that terminal is taken first as a click on its picture takes it, since a split is made
    /// to be worked in, and the drum closes. Where the take displays it in another window, the split is made there.
    fn split_taken(&mut self, number: Number, command: Command, now: Instant) {
        if self.take_picture(number, now) {
            self.select(number);
            self.command(command, now);
        } else {
            let line = ForOne::Does(command);
            self.orders.push(Order::ForOne(number, line));
        }
    }

    /// Copies from, pastes into or saves the text of one terminal of this window where it is, displayed or hidden.
    /// Answers whether a helper saves its text now.
    pub(super) fn where_it_is(
        &mut self,
        (number, ticket): (Number, Ticket),
        command: Command,
        now: Instant,
    ) -> bool {
        if command == Command::Copy {
            let shell = self.terminals.get_mut(&number).and_then(Terminal::shell);
            if let Some(text) = shell.and_then(|shell| shell.selected()) {
                self.give(Job::WriteClipboard(without_monster(&text)), now);
            }
        } else if command == Command::Paste {
            self.give(Job::ReadClipboard(ticket), now);
        } else if command == Command::Save {
            let saves = self.save(ticket, now);
            if saves.is_none() {
                self.say(NO_TEXT, now);
            }
            return saves == Some(true);
        }
        false
    }
}

/// Whether a line of the menu is for one terminal: what it copies, pastes, saves, splits or closes.
fn for_one(command: Command) -> bool {
    matches!(
        command,
        Command::Copy
            | Command::Paste
            | Command::Save
            | Command::Close
            | Command::Split(_)
            | Command::NewVirtual
    )
}
