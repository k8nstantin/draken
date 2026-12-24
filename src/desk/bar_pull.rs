//! The bar of old text beside a terminal, while the mouse pulls it.

use super::Desk;
use super::pointer::Holding;
use crate::outside::Scroll;
use crate::stack::Number;

impl Desk {
    /// A press on the bar of a terminal takes hold of it. Beside the bar it comes to the mouse first.
    pub(super) fn take_bar(&mut self, number: Number) {
        let (Some(room), Some(terminal)) = (self.room(number), self.terminals.get(&number)) else {
            return;
        };
        let screen = &terminal.screen;
        let bar = self.layout.bar(&room, screen.held);
        let [_, top, _, high] = bar.place(screen.scrolled_back);
        let y = self.flat()[1];
        let grip = if (top..top + high).contains(&y) {
            y - top
        } else {
            high / 2.0
        };
        self.pointer.holding = Holding::Bar(grip);
        self.pull_bar(number, y - grip);
    }

    /// Scrolls a terminal to where the top of its bar is pulled.
    pub(super) fn pull_bar(&mut self, number: Number, top: f32) {
        let (Some(room), Some(terminal)) = (self.room(number), self.terminals.get_mut(&number))
        else {
            return;
        };
        let back = self.layout.bar(&room, terminal.screen.held).back(top);
        if let Some(shell) = terminal.shell() {
            shell.scroll(Scroll::To(back));
        }
        terminal.stale = true;
        self.pacing.changed = true;
    }
}
