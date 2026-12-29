//! All terminals of Draken, whichever window shows them and whether one does: their numbers, and the order in which the
//! drum goes through them.

use std::cell::Cell;
use std::rc::Rc;

use crate::lanes::Ticket;
use crate::stack::Number;

/// The numbers of all terminals. Every window has the same ones, so no two terminals share one.
#[derive(Clone)]
pub struct Numbers {
    taken: Rc<[Cell<bool>]>,
    tickets: Rc<Cell<Ticket>>,
}

impl Default for Numbers {
    fn default() -> Self {
        Self {
            taken: (0..=Number::MAX).map(|_| Cell::new(false)).collect(),
            tickets: Rc::new(Cell::new(0)),
        }
    }
}

impl Numbers {
    /// The lowest number that no terminal has; none when all are taken.
    #[must_use]
    pub fn free(&self) -> Option<Number> {
        let mut all = (1..=Number::MAX).zip(self.taken.iter().skip(1));
        all.find(|(_, taken)| !taken.get())
            .map(|(number, _)| number)
    }

    /// Notes that a terminal has this number, or that it has it no longer.
    pub fn note(&self, number: Number, is_taken: bool) {
        if let Some(taken) = self.taken.get(usize::from(number)) {
            taken.set(is_taken);
        }
    }

    /// A ticket that no other shell has, whichever window orders it.
    #[must_use]
    pub fn ticket(&self) -> Ticket {
        self.tickets.set(self.tickets.get() + 1);
        self.tickets.get()
    }
}

/// The order in which a window turns through all terminals: the one it shows, then those it showed before, the last one
/// first, then all others by their numbers.
#[must_use]
pub fn order(shown: Option<Number>, before: &[Number], all: &[Number]) -> Vec<Number> {
    let mut rest = all.to_vec();
    rest.sort_unstable();
    let mut order: Vec<Number> = Vec::with_capacity(all.len());
    for number in shown.iter().chain(before).chain(&rest) {
        if all.contains(number) && !order.contains(number) {
            order.push(*number);
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_belongs_to_one_terminal_in_all_windows_until_it_is_given_back() {
        let one = Numbers::default();
        let other = one.clone();
        assert_eq!(one.free(), Some(1));
        one.note(1, true);
        assert_eq!(other.free(), Some(2));
        other.note(2, true);
        other.note(1, false);
        assert_eq!(one.free(), Some(1), "the lowest one");
        (1..=Number::MAX).for_each(|number| one.note(number, true));
        assert_eq!(other.free(), None);
        assert_eq!([one.ticket(), other.ticket(), one.ticket()], [1, 2, 3]);
    }

    #[test]
    fn the_last_ones_come_first_and_each_one_once() {
        let all = [5, 1, 4, 2, 3];
        assert_eq!(order(Some(1), &[1], &all), [1, 2, 3, 4, 5]);
        assert_eq!(order(Some(3), &[3, 1], &all), [3, 1, 2, 4, 5]);
        assert_eq!(order(Some(1), &[1, 3], &all), [1, 3, 2, 4, 5], "and back");
        assert_eq!(order(Some(4), &[4, 1, 3], &all), [4, 1, 3, 2, 5]);
        assert_eq!(
            order(Some(4), &[4, 9, 3], &all),
            [4, 3, 1, 2, 5],
            "one has closed"
        );
        assert_eq!(order(None, &[], &[]), Vec::<Number>::new());
    }
}
