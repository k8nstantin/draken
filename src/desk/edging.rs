//! The edge that takes the window: how wide it is, and what of it the mouse is near.

use super::pointer::Holding;
use super::{Desk, Order};
use crate::arrows::Way;
use crate::grab::Near;
use crate::keys::Mods;
use crate::layout::Under;
use crate::mouse::Button;
use crate::parts::Lies;

impl Desk {
    /// Says whether the window fills the screen. There it has no edge and cannot be grabbed.
    pub fn fills_screen(&mut self, filling: bool) {
        if self.pointer.filling != filling {
            self.pointer.filling = filling;
            self.lay_edge();
        }
    }

    /// Gives the edge the width it has now, and the terminals the room that is left.
    pub(super) fn lay_edge(&mut self) {
        self.measure_edge();
        self.fit();
    }

    /// Gives the edge the width it has now.
    pub(super) fn measure_edge(&mut self) {
        let wanted = if self.pointer.filling {
            0.0
        } else {
            self.config.edge_points
        };
        self.layout.edge = self.layout.edge_of(wanted);
        self.pacing.changed = true;
        // What is lit may lie elsewhere now. Before the mouse was in the window nothing is.
        if self.pointer.near.is_some() && self.pointer.holding == Holding::Nothing {
            self.look_at_edge();
        }
    }

    /// The side or the line between two splits where the mouse is, if it is on one. Beyond the window it is on none.
    fn near(&self) -> Option<Near> {
        let ([x, y], [width, height]) = (self.pointer.at, self.layout.window);
        if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
            return None;
        }
        let crowd = self.crowd();
        let under = self.layout.under([x, y], self.bulge(), &crowd);
        match under {
            Under::Edge(pull) => Some(Near::Side(pull)),
            Under::Below(at) if self.layout.edge > 0.0 && !self.is_busy() => {
                match self.parts().and_then(|parts| parts.at(at, &self.layout)) {
                    Some(Lies::Line(line)) => Some(Near::Line(line)),
                    Some(Lies::Split(_)) | None => None,
                }
            }
            Under::Below(_) | Under::Small(_) | Under::Strip => None,
        }
    }

    /// Lights what the mouse is near, and lets the pointer show which way it goes.
    pub(super) fn look_at_edge(&mut self) {
        self.light(self.near());
    }

    /// Keeps the arrows in the colour of the letters, which may be another one while the mouse rests.
    pub(super) fn keep_light(&mut self) {
        self.light(self.pointer.near);
    }

    fn light(&mut self, near: Option<Near>) {
        let front = self.selected().and_then(|front| self.terminals.get(&front));
        let ink = front.map_or(self.config.letters, |front| front.look.letters);
        let shown = near.and_then(Way::of).map(|way| (way, ink));
        if self.pointer.shown != shown {
            self.pointer.shown = shown;
            self.orders.push(Order::Point(shown));
        }
        if self.pointer.near != near {
            self.pointer.near = near;
            self.pacing.changed = true;
        }
    }

    /// The mouse moved. Answers whether it is on the edge, where a move is no news for a terminal. A slider of the panel
    /// that is pulled as far as there still hears of it.
    pub(super) fn moved_on_edge(&mut self) -> bool {
        if self.pointer.holding != Holding::Nothing {
            return false;
        }
        self.look_at_edge();
        matches!(self.pointer.near, Some(Near::Side(_))) && !self.covered()
    }

    /// A button went down. Answers whether the edge took it: the left one does, and then the window follows the mouse at
    /// once. With Cmd it goes through the glass there as anywhere.
    pub(super) fn pressed_on_edge(&mut self, button: Button, mods: Mods) -> bool {
        if button != Button::Left || mods.has(Mods::CMD) {
            return false;
        }
        self.look_at_edge();
        let Some(Near::Side(pull)) = self.pointer.near else {
            return false;
        };
        self.pointer.click = None;
        self.pointer.holding = Holding::Grabbed;
        self.orders.push(Order::Grab(pull));
        true
    }

    /// The mouse left the window. What a button holds stays held, and lit.
    pub fn mouse_left(&mut self) {
        if self.pointer.holding == Holding::Nothing {
            self.light(None);
        }
    }
}
