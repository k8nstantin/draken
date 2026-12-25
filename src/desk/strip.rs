//! What the strip at the top says and what a press there does, and the numbers at the places: which terminal of how many
//! this is, and how many virtual splits a side has.

use std::path::Path;
use std::time::Instant;

use super::Desk;
use super::rooms::Crowded;
use crate::compose::Strip;
use crate::config::NAME;
use crate::layout::{Crowd, holds};
use crate::mood::Mood;
use crate::parts::{Parts, Side};
use crate::roll::Hold;
use crate::sheet::shortened;
use crate::stack::Number;
use crate::terminal::{Call, Terminal};
use crate::units::floor;

/// What a terminal is called: its folder, and its title while that is not known.
pub(super) fn name(terminal: &Terminal) -> &str {
    let folder = terminal.folder.as_deref().map(Path::new);
    let folder = folder.and_then(Path::file_name);
    let folder = folder.and_then(|name| name.to_str());
    folder.or(terminal.title.as_deref()).unwrap_or(NAME)
}

impl Desk {
    /// Every terminal and split of the window.
    pub(super) fn numbers(&self) -> Vec<Number> {
        self.terminals.keys().copied().collect()
    }

    /// How many small monsters stand in the strip.
    pub(super) fn crowd(&self) -> Crowd {
        let mut splits = [0; 4];
        let all = self.parts().map_or_else(Vec::new, Parts::splits);
        for (_, side) in all {
            let [left, up, down, right] = &mut splits;
            *match side {
                Side::Left => left,
                Side::Up => up,
                Side::Down => down,
                Side::Right => right,
            } += 1;
        }
        Crowd {
            terminals: self.parts.len(),
            splits,
        }
    }

    /// What stands in the strip while this terminal shows.
    pub(super) fn strip(&self, shown: Option<&Parts>, now: Instant) -> Strip {
        let calls = |parts: &&Parts| {
            let numbers = parts.numbers();
            numbers.iter().any(|number| self.is_calling(*number, now))
        };
        let own = shown.and_then(|parts| self.terminals.get(&parts.terminal()));
        let splits = shown.map_or_else(Vec::new, Parts::splits).into_iter();
        let is_seen = |number| shown.is_some_and(|parts| parts.shows(number));
        Strip {
            crowd: self.crowd(),
            terminals: self.parts.keys().copied().collect(),
            shown: shown.map(Parts::terminal),
            splits: splits
                .map(|(number, _)| (number, is_seen(number)))
                .collect(),
            name: own.map(name).unwrap_or(NAME).to_owned(),
            calling: self
                .parts
                .values()
                .filter(calls)
                .map(Parts::terminal)
                .collect(),
            call: self.call(now),
        }
    }

    /// The split whose small monster has this place among those of the terminal that shows.
    pub(super) fn split_at(&self, index: usize) -> Option<Number> {
        let splits = self.parts()?.splits();
        splits.get(index).map(|(number, _)| *number)
    }

    /// The numbers that stand at the places of the terminal that shows.
    #[must_use]
    pub fn badges(&self) -> Vec<(Number, String)> {
        let Some(parts) = self.parts() else {
            return Vec::new();
        };
        let count = self.parts.len();
        let of = |number: Number| match parts.side_of(number) {
            Some(side) => {
                let hidden = parts.virtuals(side).len();
                (hidden > 0).then(|| format!("+{hidden} virtual"))
            }
            None => {
                let before = self.parts.keys().filter(|other| **other < number).count();
                (count > 1).then(|| format!("{}/{count}", before + 1))
            }
        };
        let drawn = parts.drawn(&self.layout).into_iter();
        drawn
            .filter_map(|(number, _)| Some((number, of(number)?)))
            .collect()
    }

    /// The place whose number stands there, in pixels.
    pub(super) fn badge_at(&self, at: [f32; 2]) -> Option<Number> {
        let mut all = self.badges().into_iter();
        let (number, _) = all.find(|(number, text)| {
            self.room(*number).is_some_and(|room| {
                let letters = text.chars().count();
                holds(self.layout.badge(&room, letters, self.own.cell), at)
            })
        })?;
        Some(number)
    }

    /// A press on the number of a place opens the preview: of all terminals, or of the virtual splits of its side.
    pub(super) fn press_badge(&mut self, number: Number, now: Instant) {
        let side = self.parts().and_then(|parts| parts.side_of(number));
        match side {
            Some(side) => self.open_side(side, Some(number), Hold::Free, now),
            None => self.open_terminals(Hold::Free, 0, now),
        };
    }

    /// Whether an agent in this one waits for the operator, who has not come to it yet.
    pub(super) fn is_calling(&self, number: Number, now: Instant) -> bool {
        self.terminals.get(&number).is_some_and(|one| {
            one.call != Call::None && one.mood(now, &self.config) == Mood::NeedsYou
        })
    }

    /// Those that call and are not selected, the one that called first at the front.
    fn calls(&self, now: Instant) -> Vec<Number> {
        let front = self.selected();
        let is_wanted = |number: &Number| Some(*number) != front && self.is_calling(*number, now);
        self.called.iter().copied().filter(is_wanted).collect()
    }

    /// Who calls, and the words that say so in the strip.
    #[must_use]
    pub fn call(&self, now: Instant) -> Option<(Number, String)> {
        let calls = self.calls(now);
        let number = *calls.first()?;
        let parts = self.owner(number)?;
        let own = |number| self.terminals.get(&number).map(name);
        let place = match parts.side_of(number) {
            Some(side) => {
                let hidden = if parts.shows(number) { "" } else { ", virtual" };
                let terminal = own(parts.terminal())?;
                format!("{terminal} · {}{hidden} · ", side.name())
            }
            None => String::new(),
        };
        let more = match calls.len() {
            1 => String::new(),
            count => format!(" (+{})", count - 1),
        };
        let end = format!(" needs you{more}");
        let [from, to] = self.layout.words(&self.crowd());
        let most = floor((to - from) / self.own.cell[0]);
        // The name of the one that calls gives way first: the terminal and the side say where to look.
        let taken = place.chars().count() + end.chars().count();
        let called = shortened(own(number)?.to_owned(), most.saturating_sub(taken).max(1));
        Some((number, shortened(format!("{place}{called}{end}"), most)))
    }

    /// Whether the mouse is on the words that say who calls.
    pub(super) fn is_on_call(&self, crowd: &Crowd) -> bool {
        let [from, to] = self.layout.words(crowd);
        self.pacing.lit && (from..to).contains(&self.flat()[0])
    }

    /// A press on those words goes to the one that called first.
    pub(super) fn answer_call(&mut self, now: Instant) {
        if let Some((number, _)) = self.call(now) {
            self.reach(number, Crowded::TakesAPlace, now);
        }
    }
}
