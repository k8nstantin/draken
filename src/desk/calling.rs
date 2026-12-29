//! The operator's eye: how much of the window is seen, and which agents call from where the operator does not look.

use std::time::Instant;

use super::Desk;
use crate::cluster::{At, Place};
use crate::compose::Calling;
use crate::mood::ASKS;
use crate::pace::Seen;
use crate::stack::Number;
use crate::terminal::Call;

impl Desk {
    /// The operator sees more or less of the window than before.
    pub fn seen(&mut self, seen: Seen, now: Instant) {
        if self.seen == seen {
            return;
        }
        let in_front = seen == Seen::InFront;
        if in_front != (self.seen == Seen::InFront) {
            self.tell_focus(in_front, now);
        }
        if in_front {
            self.last_input = now;
        } else {
            self.idle = None;
            self.stack.let_go(now);
            self.keys_left_drum();
        }
        self.seen = seen;
        self.pacing.changed = true;
        self.looked_at();
        // Files may have changed while another app was in front.
        self.due.check = in_front.then_some(now);
    }

    /// Another terminal is in front.
    pub(super) fn front_changed(&mut self) {
        self.note_front();
        self.pacing.changed = true;
        self.close_menu_of_another();
        self.looked_at();
    }

    /// The operator sees the front terminal: whatever it asked for is no news any more.
    fn looked_at(&mut self) {
        if self.seen == Seen::InFront
            && let Some(front) = self.front_mut()
        {
            front.call = Call::None;
        }
    }

    /// Whether an agent in a terminal waits for the operator, who has not come to it yet.
    pub(super) fn is_calling(&self, number: Number) -> bool {
        let one = self.terminals.get(&number);
        one.is_some_and(|one| one.call != Call::None && one.moods.is_asking())
    }

    /// Those that call from where nothing of them is seen, the one that called first at the front.
    fn unseen_callers(&self) -> Vec<Number> {
        let in_view = if self.is_split() {
            self.in_view()
        } else {
            self.current().into_iter().collect()
        };
        let is_out = |number: &Number| !in_view.contains(number) && self.is_calling(*number);
        let mut callers: Vec<Number> = self.terminals.keys().copied().filter(is_out).collect();
        callers.sort_by_key(|number| self.terminals.get(number).map(|one| one.called));
        callers
    }

    /// The terminal that a click on the bar of the selected one leads to, while that is lit for another one.
    pub(super) fn caller(&self) -> Option<Number> {
        self.unseen_callers().first().copied()
    }

    /// What the bar of the selected terminal says of those that call from elsewhere.
    pub(super) fn calling(&self) -> Option<Calling> {
        let callers = self.unseen_callers();
        let first = *callers.first()?;
        let more = match callers.len() - 1 {
            0 => String::new(),
            count => format!(", and {count} more"),
        };
        let root = self.root_of(first)?;
        // A virtual split may have no place.
        let place = self.clusters.get(&root)?.cluster.place_of(first);
        let mut says = format!("Terminal {root}");
        if let Some(place) = place.filter(|place| place.at != At::ROOT) {
            says = format!("{says}, {}", where_is(place.at));
        }
        if place.and_then(Place::number) != Some(first) {
            says.push_str(", virtual");
        }
        Some(Calling {
            ink: self.terminals.get(&first)?.look.letters,
            says: format!("{says}: {ASKS}{more}"),
        })
    }
}

/// A place in words, from the main one: "right", "left 2, up".
fn where_is(At { across, down }: At) -> String {
    let word = |steps: i32, [before, after]: [&str; 2]| {
        let way = if steps < 0 { before } else { after };
        match steps.unsigned_abs() {
            0 => None,
            1 => Some(way.to_owned()),
            many => Some(format!("{way} {many}")),
        }
    };
    let words = [word(across, ["left", "right"]), word(down, ["up", "down"])];
    let words: Vec<String> = words.into_iter().flatten().collect();
    words.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_told_from_the_main_one() {
        for ((across, down), words) in [
            ((1, 0), "right"),
            ((-1, 0), "left"),
            ((0, -1), "up"),
            ((0, 3), "down 3"),
            ((-2, 1), "left 2, down"),
        ] {
            assert_eq!(where_is(At { across, down }), words);
        }
    }
}
