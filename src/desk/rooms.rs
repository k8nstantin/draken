//! Where the terminals of the window stand: one behind the other, or as splits side by side.

use std::time::Instant;

use super::Desk;
use crate::layout::Room;
use crate::look::{Print, Theme};
use crate::outside::Size;
use crate::parts::Side;
use crate::stack::Number;
use crate::store::Cut;
use crate::units::{measure, whole};

/// The fewest columns a split has room for. constant: with fewer nothing can be read.
const FEWEST: usize = 10;

impl Desk {
    /// Letters of so many points, in the font in force.
    pub(super) fn print(&mut self, points: f32) -> Print {
        let cut = Cut::of(points * self.layout.scale);
        // Before the fonts are found nothing is drawn, and no terminal is open.
        let cell = self.fonts.as_mut().map_or([1.0, 1.0], |fonts| {
            let cell = fonts.cell(cut);
            [cell.width, cell.height].map(|side| measure(side as usize))
        });
        Print { points, cut, cell }
    }

    /// The room of every terminal that has one now.
    pub(super) fn rooms(&self) -> Vec<(Number, Room)> {
        let cell = |number: Number| Some(self.terminals.get(&number)?.print.cell);
        let width = self.layout.window[0];
        if !self.parts.split() {
            let all = self.terminals.iter();
            return all
                .map(|(number, one)| (*number, self.layout.whole(one.print.cell)))
                .collect();
        }
        let spans = match self.stack.front().filter(|_| self.parts.filled) {
            Some(front) => vec![(front, [0.0, width])],
            None => self.parts.spans(width),
        };
        let room = |(number, span)| Some((number, self.layout.split(span, cell(number)?)));
        spans.into_iter().filter_map(room).collect()
    }

    /// The room of one terminal.
    pub(super) fn room(&self, number: Number) -> Option<Room> {
        let mut rooms = self.rooms().into_iter();
        rooms
            .find(|(other, _)| *other == number)
            .map(|(_, room)| room)
    }

    /// The height of a row under the mouse in pixels.
    #[must_use]
    pub fn row_height(&self) -> f32 {
        let one = self
            .pointed()
            .and_then(|number| self.terminals.get(&number));
        one.map_or(self.own.cell[1], |one| one.print.cell[1])
    }

    /// Gives every terminal the size it has room for. One that has no room now keeps the size it had.
    pub(super) fn fit(&mut self) {
        if !self.ready() {
            return;
        }
        for (number, room) in self.rooms() {
            if let Some(terminal) = self.terminals.get_mut(&number) {
                terminal.resize(size(&room));
            }
        }
        self.pacing.changed = true;
    }

    /// Puts a terminal in front, or into the selected split when it stands in none.
    pub fn select(&mut self, number: Number) {
        let Some(front) = self.stack.front() else {
            return;
        };
        if front == number || !self.terminals.contains_key(&number) {
            return;
        }
        if self.parts.split() && !self.parts.holds(number) {
            self.parts.swap(front, number);
        }
        self.parts.filled = false;
        self.stack.bring(number);
        self.fit();
        self.front_changed();
    }

    /// Selects the split next to the selected one.
    pub(super) fn select_beside(&mut self, side: Side) {
        let front = self.stack.front();
        if let Some(next) = front.and_then(|front| self.parts.beside(front, side)) {
            self.select(next);
        }
    }

    /// Lets the selected split fill the window, or puts it back.
    pub(super) fn flip_filled(&mut self) {
        self.parts.filled = self.parts.split() && !self.parts.filled;
        self.fit();
    }

    /// Makes a split to the right of the selected one, if there is room. It looks like that one, but for the colour and
    /// the monster when a theme is given.
    pub(super) fn split(&mut self, theme: Option<Theme>, now: Instant) {
        let Some(front) = self.stack.front() else {
            return;
        };
        let Some(number) = self.free_number(now) else {
            return;
        };
        let Some(old) = self.terminals.get(&front) else {
            return;
        };
        let look = theme.map_or(old.look, |theme| old.look.with(theme));
        let (print, folder) = (old.print, old.folder.clone());
        let parts = self.parts.with(front, number);
        let is_too_narrow = |(number, span): (Number, [f32; 2])| {
            let cell = self
                .terminals
                .get(&number)
                .map_or(print.cell, |one| one.print.cell);
            span[1] - span[0] < self.layout.width_for(FEWEST, cell, span)
        };
        let spans = parts.spans(self.layout.window[0]);
        if spans.into_iter().any(is_too_narrow) {
            self.say(
                "No room for another split: a wider window or smaller letters make some",
                now,
            );
            return;
        }
        self.parts = parts;
        self.open(number, (look, print), folder, now);
    }

    /// The share of the width that a split needs at least.
    fn least(&self, number: Number) -> f32 {
        let cell = self
            .terminals
            .get(&number)
            .map_or([0.0, 0.0], |one| one.print.cell);
        let width = self.layout.window[0];
        let spans = self.parts.spans(width).into_iter();
        let mut own = spans.filter_map(|(one, span)| (one == number).then_some(span));
        let span = own.next().unwrap_or([0.0, width]);
        self.layout.width_for(FEWEST, cell, span) / width
    }

    /// Pulls the line behind the split with this place to a place in the window.
    pub(super) fn pull_line(&mut self, line: usize, x: f32) {
        let mut beside = self.parts.row().iter().skip(line).map(|part| part.number);
        let (Some(left), Some(right)) = (beside.next(), beside.next()) else {
            return;
        };
        let least = [self.least(left), self.least(right)];
        self.parts.pull(line, x / self.layout.window[0], least);
        self.fit();
    }

    /// Takes a terminal out of the window; another one of the splits is selected then.
    pub(super) fn leave(&mut self, number: Number) {
        let held = self.parts.holds(number);
        self.stack.remove(number);
        let next = self
            .stack
            .order()
            .iter()
            .copied()
            .find(|other| held && self.parts.holds(*other));
        self.parts.remove(number);
        if let Some(next) = next {
            self.stack.bring(next);
        }
    }
}

/// The size a program is told for a room.
pub(super) fn size(room: &Room) -> Size {
    Size {
        columns: room.columns,
        rows: room.rows,
        cell: room
            .grid
            .cell
            .map(|side| u16::try_from(whole(side)).unwrap_or(u16::MAX)),
    }
}
