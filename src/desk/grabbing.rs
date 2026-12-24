//! The window in the hand of the operator: a button that rests on a terminal takes hold of it.

use std::time::Instant;

use super::pointer::Holding;
use super::{Desk, Order};
use crate::grab::pull_at;
use crate::keys::Mods;
use crate::mouse::{Act, Button};
use crate::outside::Select;

impl Desk {
    /// Says whether the window fills the screen. There it cannot be grabbed.
    pub const fn fills_screen(&mut self, filling: bool) {
        self.pointer.filling = filling;
    }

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

    /// The mouse has rested long enough: it takes hold of the window, and the press means nothing else any more.
    pub(super) fn grab(&mut self, now: Instant) {
        if self.covered() || self.stack.front().is_none() {
            self.stop_resting(now);
            return;
        }
        self.pointer.rests = None;
        if self.pointer.holding == Holding::Selecting {
            self.mark_text(Select::Nothing);
        }
        self.pointer.click = None;
        self.pointer.holding = Holding::Grabbed;
        let edge_points = self.config.grab_edge_points;
        let pull = pull_at(&self.layout, self.pointer.pressed, edge_points);
        self.orders.push(Order::Grab(pull));
    }

    /// The button that held the window came up.
    pub(super) fn let_go_of_window(&mut self) {
        self.pointer.holding = Holding::Nothing;
        self.orders.push(Order::LetGo);
    }

    /// The press will not grab the window. A program that does not know of it yet hears of it now.
    pub(super) fn stop_resting(&mut self, now: Instant) {
        self.pointer.rests = None;
        let Holding::Withheld(number, spot) = self.pointer.holding else {
            return;
        };
        let press = (Button::Left, Act::Press);
        let is_heard =
            self.stack.front() == Some(number) && self.report(number, press, spot, Mods::NONE, now);
        self.pointer.holding = if is_heard {
            Holding::Reported(Button::Left)
        } else {
            Holding::Nothing
        };
    }
}
