//! The terminals of the window: where each one stands, which one is selected, and splitting.

use std::time::Instant;

use tracing::info;

use super::Desk;
use crate::cluster::{Cluster, Toward};
use crate::compose::Emptied;
use crate::layout::Room;
use crate::look::Print;
use crate::outside::Size;
use crate::stack::Number;
use crate::store::Cut;
use crate::units::{measure, whole};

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

    /// The terminal that is selected: the one with the keys.
    #[must_use]
    pub fn current(&self) -> Option<Number> {
        self.cluster()?.selected()
    }

    /// The main terminal of the cluster a terminal is in.
    pub(super) fn root_of(&self, number: Number) -> Option<Number> {
        let mut all = self.clusters.iter();
        all.find(|(_, kept)| kept.cluster.holds(number))
            .map(|(root, _)| *root)
    }

    /// The room of one terminal, if it is in the picture: a split that is seen, or one that stands behind the terminal
    /// in front.
    pub(super) fn room(&self, number: Number) -> Option<Room> {
        let cell = self.terminals.get(&number)?.print.cell;
        let cluster = self.cluster()?;
        let place = if self.filled {
            (cluster.selected() == Some(number)).then(|| self.layout.inside())?
        } else if self.is_split() {
            let mut all = cluster.places().iter();
            let own = all.find(|place| place.number() == Some(number))?;
            self.place_at(own.at)
        } else {
            // One behind another keeps its own size.
            let [left, top, ..] = self.place_at(crate::cluster::At::ROOT);
            let [wide, high] = self.place_of(self.root_of(number)?);
            [left, top, wide, high]
        };
        Some(self.layout.room(place, cell))
    }

    /// The splits that are in the picture, each with its number.
    pub(super) fn in_view(&self) -> Vec<Number> {
        let Some(cluster) = self.cluster() else {
            return Vec::new();
        };
        if self.filled {
            return cluster.selected().into_iter().collect();
        }
        let [width, height] = self.layout.window;
        let is_there = |[left, top, wide, high]: [f32; 4]| {
            left < width && top < height && left + wide > 0.0 && top + high > 0.0
        };
        let all = cluster.places().iter();
        all.filter(|place| is_there(self.place_at(place.at)))
            .filter_map(crate::cluster::Place::number)
            .collect()
    }

    /// The height of a row under the mouse in pixels.
    #[must_use]
    pub fn row_height(&self) -> f32 {
        let one = self
            .pointed()
            .and_then(|number| self.terminals.get(&number));
        one.map_or(self.own.cell[1], |one| one.print.cell[1])
    }

    /// Gives every terminal the size of a place of its cluster, seen or not; one that fills the window has the size of
    /// that.
    pub(super) fn fit(&mut self) {
        if !self.ready() {
            return;
        }
        let filled = self.current().filter(|_| self.filled);
        for root in self.clusters.keys() {
            let [wide, high] = self.place_of(*root);
            let own = self.clusters.get(root).into_iter();
            for number in own.flat_map(|kept| kept.cluster.numbers()) {
                let place = if filled == Some(number) {
                    self.layout.inside()
                } else {
                    [0.0, 0.0, wide, high]
                };
                if let Some(terminal) = self.terminals.get_mut(&number) {
                    terminal.resize(size(&self.layout.room(place, terminal.print.cell)));
                }
            }
        }
        self.pacing.changed = true;
    }

    /// Selects a terminal: its cluster comes to the front, a virtual one is seen, and the view slides to its place.
    pub fn select(&mut self, number: Number) {
        if self.current() == Some(number) || !self.terminals.contains_key(&number) {
            return;
        }
        let Some(root) = self.root_of(number) else {
            return;
        };
        let is_other = self.stack.bring(root);
        if let Some(cluster) = self.cluster_mut() {
            cluster.select(number);
        }
        self.filled = false;
        let at = self.cluster().map(Cluster::selected_at);
        if is_other || at.is_some_and(|at| !self.is_in_view(at)) {
            self.arrange();
        }
        self.fit();
        self.front_changed();
    }

    /// Selects the next split in a direction. In a terminal without splits the way down leads to the next terminal.
    pub(super) fn select_beside(&mut self, toward: Toward, now: Instant) {
        if !self.is_split() {
            if toward == Toward::Down {
                self.stack.dissolve(now, self.config.dissolve_settle_ms);
                self.pacing.changed = true;
            }
        } else if let Some(next) = self.cluster().and_then(|one| one.beside(toward)) {
            self.select(next);
        }
    }

    /// Lets the selected split fill the window, or puts it back.
    pub(super) fn flip_filled(&mut self) {
        self.filled = self.is_split() && !self.filled;
        self.fit();
    }

    /// Makes a split next to the selected one. It is as large, and looks like that one.
    pub(super) fn split(&mut self, toward: Toward, now: Instant) {
        if self.cluster().is_some_and(|one| one.is_taken(toward)) {
            self.say(
                "A split stands there: Cmd B adds a virtual one behind it",
                now,
            );
            return;
        }
        self.add(|cluster, number| cluster.split(toward, number), now);
    }

    /// Makes a split at the place of the selected one, which goes behind it and runs on.
    pub(super) fn split_virtual(&mut self, now: Instant) {
        let cluster = self.cluster();
        if cluster.is_some_and(|one| one.selected() == one.root()) {
            self.say(
                "A virtual split needs a split: Cmd T makes a new terminal",
                now,
            );
            return;
        }
        self.add(|cluster, number| cluster.cover(number), now);
    }

    /// Makes virtual what is selected: a split alone, and a terminal without splits or a main one with all its splits,
    /// which stay on the drum. All of it runs on.
    pub(super) fn make_virtual(&mut self, now: Instant) {
        let displayed = self.current().filter(|_| self.shows_root().is_some());
        match displayed.filter(|number| !self.clusters.contains_key(number)) {
            Some(split) => self.put_behind(split),
            None => self.put_away(now),
        }
    }

    /// Makes a split of the terminal in front virtual, when it is seen: the one that was seen before it at its place
    /// steps forward, or the place stands empty. One that fills the window is put back first.
    pub(super) fn put_behind(&mut self, number: Number) {
        let is_front = self.cluster().is_some_and(|one| one.holds(number));
        let cluster = self.cluster_mut().filter(|_| is_front);
        if !cluster.is_some_and(|one| one.put_behind(number)) {
            return;
        }
        info!(number, "a split is made virtual");
        self.filled = false;
        let at = self.cluster().map(Cluster::selected_at);
        if at.is_some_and(|at| !self.is_in_view(at)) {
            self.arrange();
        }
        self.fit();
        self.front_changed();
        self.over.changed = true;
    }

    /// The split that runs at an empty place, at a point of the flat window.
    fn virtual_at(&self, point: [f32; 2]) -> Option<Number> {
        let at = self.stands_at(point)?;
        let place = self.cluster()?.place(at)?;
        let first = place.ring().first().copied();
        first.filter(|_| place.stands_empty())
    }

    /// A press on an empty place, or Cmd with the wheel over it: the split that is virtual there is seen and selected
    /// again. Answers whether the point was on one.
    pub(super) fn bring_back(&mut self, point: [f32; 2]) -> bool {
        let Some(number) = self.virtual_at(point) else {
            return false;
        };
        info!(number, "a virtual split is seen again");
        self.select(number);
        true
    }

    /// The places of the terminal in front that stand empty, each with the count of those that run there.
    #[must_use]
    pub fn emptied(&self) -> Vec<Emptied> {
        let Some(cluster) = self.cluster().filter(|_| self.is_split() && !self.filled) else {
            return Vec::new();
        };
        let empty = cluster.places().iter().filter(|place| place.stands_empty());
        let all = empty.map(|place| Emptied {
            place: self.place_at(place.at),
            count: place.ring().len(),
        });
        all.collect()
    }

    /// Adds a terminal to the cluster in front, as `puts` does it, and opens it.
    fn add(&mut self, puts: impl FnOnce(&mut Cluster, Number) -> bool, now: Instant) {
        let most = self.config.stack_max;
        if self.cluster().is_some_and(|one| one.count() >= most) {
            self.say(
                format!("A terminal and its splits: {most} are the most"),
                now,
            );
            return;
        }
        let like = self.like_current();
        let (Some(like), Some(number)) = (like, self.free_number(now)) else {
            return;
        };
        if self.cluster_mut().is_some_and(|one| puts(one, number)) {
            self.open(number, like, now);
        }
    }

    /// Takes a terminal out of the window, the main one with its whole cluster. Answers which ones went.
    pub(super) fn leave(&mut self, number: Number) -> Vec<Number> {
        let Some(root) = self.root_of(number) else {
            return Vec::new();
        };
        self.filled = false;
        if root == number {
            self.stack.remove(root);
            let gone = self.clusters.remove(&root);
            return gone.map_or_else(Vec::new, |kept| kept.cluster.numbers().collect());
        }
        if let Some(kept) = self.clusters.get_mut(&root) {
            kept.cluster.remove(number);
        }
        vec![number]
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
