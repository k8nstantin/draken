//! What a line of the menu does at the place the menu was opened on: for the selected terminal as its key does, for
//! the terminal of a picture of the drum where that terminal is, and on the front or on an outline for no terminal.

use std::time::Instant;

use super::asking::Closes;
use super::far::splits;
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
                Aim::Nothing => self.command_on_nothing(*command, now),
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
            Act::Folder(_)
            | Act::Side(_)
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
        let old = terminal.look.monster;
        change(&mut terminal.look);
        if terminal.look.monster != old {
            terminal.before = Some((old, now));
        }
        self.keep_look(number, now);
    }

    /// A line on the front of the drum or on an outline, where there is no terminal: a new window comes as Cmd N
    /// brings it there, and every other line does what its key does on the drum.
    fn command_on_nothing(&mut self, command: Command, now: Instant) {
        if command == Command::NewWindow {
            self.new_window_for_none(now);
        } else {
            self.command_on_drum(command, now);
        }
    }

    /// A line on a picture of the drum, for the terminal that the picture shows.
    fn command_on_picture(&mut self, number: Number, command: Command, now: Instant) {
        let ticket = self.terminals.get(&number).map(|one| one.ticket);
        if command == Command::NewWindow {
            self.show_beside(number, now);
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
                self.say("There is no text to save", now);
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
