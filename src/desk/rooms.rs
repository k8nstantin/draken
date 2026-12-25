//! Where the terminals of the window and their splits stand, and what the operator does with them: selecting, splitting,
//! making virtual, bringing to the front and pulling.

use std::time::Instant;

use super::Desk;
use crate::grab::{Line, Run};
use crate::layout::Room;
use crate::look::{Print, Theme};
use crate::outside::Size;
use crate::parts::{Next, Parts, Side};
use crate::roll::Hold;
use crate::stack::Number;
use crate::store::Cut;
use crate::units::{measure, whole};

/// The fewest columns a split has room for. constant: with fewer nothing can be read.
const FEWEST: usize = 10;
/// The fewest rows. constant: a prompt with its monster takes two, and the last line above it is still seen.
const LOWEST: usize = 3;

/// What becomes of a virtual split that is to come to the front where there is no room for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Crowded {
    /// It stays virtual, and Draken says why.
    Stays,
    /// It takes the place of the outermost one of its side.
    TakesAPlace,
}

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

    /// The terminal that shows, with its splits; none in a window that is closing.
    #[must_use]
    pub fn parts(&self) -> Option<&Parts> {
        self.parts.get(&self.stack.front()?)
    }

    pub(super) fn parts_mut(&mut self) -> Option<&mut Parts> {
        self.parts.get_mut(&self.stack.front()?)
    }

    /// The one the keys go to: a terminal or one of its splits.
    #[must_use]
    pub fn selected(&self) -> Option<Number> {
        self.parts().map(Parts::selected)
    }

    /// The terminal with its splits that this one belongs to.
    pub(super) fn owner(&self, number: Number) -> Option<&Parts> {
        self.parts.values().find(|parts| parts.holds(number))
    }

    /// Whether splits are in sight.
    pub(super) fn is_split(&self) -> bool {
        self.parts().is_some_and(Parts::split)
    }

    /// The rooms of a terminal and its splits, of each one that is drawn while it shows.
    pub(super) fn rooms_of(&self, parts: &Parts) -> Vec<(Number, Room)> {
        let is_split = parts.split();
        let room = |(number, place): (Number, [f32; 4])| {
            let cell = self.terminals.get(&number)?.print.cell;
            let room = if is_split {
                self.layout.split(place, cell)
            } else {
                self.layout.whole(cell)
            };
            Some((number, room))
        };
        let places = parts.drawn(&self.layout);
        places.into_iter().filter_map(room).collect()
    }

    /// The room of each one of the window that has one: a virtual one has none.
    pub(super) fn rooms(&self) -> Vec<(Number, Room)> {
        let all = self.parts.values();
        all.flat_map(|parts| self.rooms_of(parts)).collect()
    }

    /// The room of one.
    pub(super) fn room(&self, number: Number) -> Option<Room> {
        let mut rooms = self.rooms_of(self.owner(number)?).into_iter();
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

    /// Gives each one the size it has room for. One that has no room now keeps the size it had.
    pub(super) fn fit(&mut self) {
        self.due.fit = None;
        self.fit_these(|_| true);
    }

    /// The same for those that are drawn. The others follow when the size of the window has settled.
    pub(super) fn fit_drawn(&mut self, now: Instant) {
        let drawn = self.drawn(now);
        self.fit_these(|number| drawn.iter().any(|place| place.number == number));
    }

    fn fit_these(&mut self, wanted: impl Fn(Number) -> bool) {
        if !self.ready() {
            return;
        }
        for (number, room) in self.rooms() {
            if let Some(terminal) = self.terminals.get_mut(&number).filter(|_| wanted(number)) {
                terminal.resize(size(&room));
            }
        }
        self.pacing.changed = true;
    }

    /// Selects one that is in sight on its terminal, and brings that terminal to the front.
    pub fn select(&mut self, number: Number) {
        let Some(terminal) = self.owner(number).map(Parts::terminal) else {
            return;
        };
        if self.selected() == Some(number) {
            return;
        }
        if let Some(parts) = self.parts.get_mut(&terminal) {
            parts.select(number);
        }
        self.stack.bring(terminal);
        self.fit();
        self.front_changed();
    }

    /// Selects one wherever it is: a virtual one comes to the front first.
    pub(super) fn reach(&mut self, number: Number, crowded: Crowded, now: Instant) {
        let Some(parts) = self.owner(number) else {
            return;
        };
        if parts.shows(number) {
            self.select(number);
            return;
        }
        let terminal = parts.terminal();
        let mut wanted = parts.clone();
        wanted.bring(number);
        if !self.has_room(&wanted) {
            let side = parts.side_of(number);
            let outer = side.and_then(|side| parts.outermost(side));
            let outer = outer.filter(|_| crowded == Crowded::TakesAPlace);
            wanted = parts.clone();
            if let Some(outer) = outer {
                wanted.change(outer, number);
            } else {
                self.say_no_room(now);
            }
        }
        self.parts.insert(terminal, wanted);
        self.stack.bring(terminal);
        self.fit();
        self.front_changed();
    }

    /// Puts a virtual split in the place of one in sight, which is virtual then. One whose letters are too large for
    /// that place stays virtual. In a window that is too small for its places already they change all the same.
    pub(super) fn change_places(&mut self, old: Number, new: Number, now: Instant) {
        let Some(parts) = self.parts() else {
            return;
        };
        let mut wanted = parts.clone();
        wanted.change(old, new);
        if self.has_room(parts) && !self.has_room(&wanted) {
            self.say_no_room(now);
            return;
        }
        self.parts.insert(wanted.terminal(), wanted);
        self.fit();
        self.front_changed();
    }

    /// Selects what comes on a side of the selected one: where there are several, the one across from the cursor. Where
    /// all are virtual the preview shows them.
    pub(super) fn select_beside(&mut self, side: Side, now: Instant) {
        let next = self.parts().and_then(|parts| {
            let front = parts.selected();
            let room = self.room(front)?;
            let cursor = self.terminals.get(&front)?.screen.cursor;
            let (column, row) = cursor.map_or((room.columns / 2, room.rows / 2), |cursor| {
                (cursor.column, cursor.row)
            });
            let [x, y] = room.grid.at(column, row);
            let [wide, high] = room.grid.cell;
            let middle = [x + wide / 2.0, y + high / 2.0];
            parts.next(front, side, middle, &self.layout)
        });
        match next {
            Some(Next::One(next)) => self.select(next),
            Some(Next::Virtual(side)) => {
                self.open_side(side, None, Hold::Held, now);
            }
            None => {}
        }
    }

    /// Lets the selected one fill the window, or puts it back.
    pub(super) fn flip_filled(&mut self) {
        if let Some(parts) = self.parts_mut() {
            parts.filled = parts.split() && !parts.filled;
        }
        self.fit();
    }

    /// Adds a split on a side of the terminal that shows, if there is room. It looks like the selected one, but for the
    /// colour and the monster when a theme is given.
    pub(super) fn split(&mut self, side: Side, theme: Option<Theme>, now: Instant) {
        let Some(parts) = self.parts() else {
            return;
        };
        let (terminal, front, count) = (parts.terminal(), parts.selected(), parts.numbers().len());
        let mut wanted = parts.clone();
        let most = self.config.stack_max;
        if count >= most {
            self.say(format!("{most} terminals are the most"), now);
            return;
        }
        let Some(number) = self.free_number(now) else {
            return;
        };
        let Some(old) = self.terminals.get(&front) else {
            return;
        };
        let look = theme.map_or(old.look, |theme| old.look.with(theme));
        let (print, folder) = (old.print, old.folder.clone());
        wanted.put(side, number);
        if !self.has_room_beside(&wanted, print) {
            self.say_no_room(now);
            return;
        }
        self.parts.insert(terminal, wanted);
        self.open(number, (look, print), folder, now);
    }

    /// Takes the selected split out of sight. It goes on running, and the terminal is selected.
    pub(super) fn make_virtual(&mut self, now: Instant) {
        let Some(parts) = self.parts_mut() else {
            return;
        };
        let front = parts.selected();
        if front == parts.terminal() {
            self.say(
                "This is the terminal itself: only its splits can be virtual",
                now,
            );
            return;
        }
        parts.hide(front);
        self.fit();
        self.front_changed();
        self.say(format!("Split {front} is virtual now and runs on"), now);
    }

    pub(super) fn say_no_room(&mut self, now: Instant) {
        self.say(
            "No room for another split: make one virtual, or the window larger",
            now,
        );
    }

    /// Whether each one has as many columns and rows as it needs when they stand so.
    pub(super) fn has_room(&self, parts: &Parts) -> bool {
        self.has_room_beside(parts, self.own)
    }

    /// The same with one among them that is not open yet, and has these letters.
    fn has_room_beside(&self, parts: &Parts, new: Print) -> bool {
        let is_large_enough = |(number, place): (Number, [f32; 4])| {
            let one = self.terminals.get(&number);
            let cell = one.map_or(new.cell, |one| one.print.cell);
            let [wide, high] = self.layout.least(FEWEST, LOWEST, cell, place);
            let long = |run| self.layout.along(place, run)[1];
            long(Run::Across) >= wide && long(Run::Down) >= high
        };
        parts.places(&self.layout).into_iter().all(is_large_enough)
    }

    /// Pulls a line to a place in the window. Nothing gets smaller by it than one may be.
    pub(super) fn pull_line(&mut self, line: Line, [x, y]: [f32; 2]) {
        let layout = self.layout;
        let Some(parts) = self.parts() else {
            return;
        };
        let least: Vec<_> = self
            .rooms_of(parts)
            .into_iter()
            .map(|(number, room)| {
                let least = layout.least(FEWEST, LOWEST, room.grid.cell, room.place);
                (number, least)
            })
            .collect();
        let least = |number| {
            let mut all = least.iter();
            all.find(|(one, _)| *one == number)
                .map_or([0.0, 0.0], |(_, least)| *least)
        };
        let to = match line.run {
            Run::Across => x,
            Run::Down => y,
        };
        if let Some(parts) = self.parts_mut() {
            parts.pull(line, to, &layout, &least);
        }
        self.fit();
    }

    /// Takes a split away from its terminal, or a terminal out of the window.
    pub(super) fn leave(&mut self, number: Number) {
        if self.parts.remove(&number).is_some() {
            self.stack.remove(number);
            return;
        }
        for parts in self.parts.values_mut() {
            parts.remove(number);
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
