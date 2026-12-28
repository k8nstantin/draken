//! The window in the hand of the operator: a button that rests on a terminal takes hold of it.

use std::time::Instant;

use super::pointer::Holding;
use super::{Desk, Order};
use crate::grab::Pull;
use crate::keys::Mods;
use crate::mouse::{Act, Button};
use crate::outside::Select;

impl Desk {
    /// When a press on a terminal grabs the window, if the mouse rests until then; `None` is never.
    pub(super) fn may_grab(&self, button: Button, mods: Mods, now: Instant) -> Option<Instant> {
        let after = self.config.grab_hold_ms;
        let may = button == Button::Left
            && mods == Mods::NONE
            && !after.is_zero()
            && !self.pointer.filling;
        may.then(|| now + after)
    }

    /// Whether a move of the mouse is no news for a terminal: it holds the window, or still rests in a program that
    /// does not know of the press.
    pub(super) fn is_kept(&mut self, now: Instant) -> bool {
        if let Some(until) = self.pointer.rests {
            if until <= now {
                self.grab(now);
            } else if self.has_left(self.pointer.pressed) {
                self.stop_resting(now);
            }
        }
        matches!(
            self.pointer.holding,
            Holding::Grabbed | Holding::Withheld(..)
        )
    }

    /// The mouse has rested long enough: the window moves with it, and the press means nothing else any more.
    pub(super) fn grab(&mut self, now: Instant) {
        if self.covered() || self.current().is_none() {
            self.stop_resting(now);
            return;
        }
        self.pointer.rests = None;
        if self.pointer.holding == Holding::Selecting {
            self.mark_text(Select::Nothing);
        }
        self.pointer.click = None;
        self.pointer.holding = Holding::Grabbed;
        self.orders.push(Order::Grab(Pull::WHOLE, self.least()));
    }

    /// The button that held the window came up.
    pub(super) fn let_go_of_window(&mut self) {
        self.pointer.holding = Holding::Nothing;
        self.orders.push(Order::LetGo);
        self.look_at_edge();
    }

    /// The press will not grab the window. A program that does not know of it yet hears of it now.
    pub(super) fn stop_resting(&mut self, now: Instant) {
        self.pointer.rests = None;
        let Holding::Withheld(number, spot) = self.pointer.holding else {
            return;
        };
        let press = (Button::Left, Act::Press);
        let is_heard =
            self.current() == Some(number) && self.report(number, press, spot, Mods::NONE, now);
        self.pointer.holding = if is_heard {
            Holding::Reported(Button::Left)
        } else {
            Holding::Nothing
        };
    }
}
