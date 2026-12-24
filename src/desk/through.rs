//! The click through the glass: a letter that shows through brings its terminal to the front.

use std::time::Instant;

use super::orders::Click;
use super::{Desk, Order};
use crate::config::Effects;
use crate::curve::BULGE;
use crate::keys::Mods;
use crate::layout::Under;
use crate::mouse::Asked;
use crate::outside::Spot;
use crate::parts::Across;
use crate::screen::Style;
use crate::stack::Number;

/// How far the mouse may move between press and release and still click, in points. constant: a hand is not still.
const STILL: f32 = 3.0;

/// What shows at a place of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    /// A letter of this terminal.
    Letter(Number),
    /// No letter, and what is behind the window shows.
    Behind,
    /// No letter, and nothing shows through.
    Solid,
}

impl Desk {
    /// The place of the mouse in the flat picture.
    pub(super) fn flat(&self) -> [f32; 2] {
        self.layout.seen(self.pointer.at, self.bulge())
    }

    /// How much the glass bulges now.
    pub(super) fn bulge(&self) -> f32 {
        if self.config.effects == Effects::Full {
            BULGE
        } else {
            0.0
        }
    }

    /// What shows at a place of the window in pixels: the nearest letter, or whether what is behind the window does.
    #[must_use]
    pub fn shows(&self, at: [f32; 2], now: Instant) -> Showing {
        let fade = self.config.glass_fade_ms;
        let [x, y] = self.layout.seen(at, self.bulge());
        for place in self.drawn(now).iter().rev() {
            let (Some(room), Some(terminal)) =
                (self.room(place.number), self.terminals.get(&place.number))
            else {
                continue;
            };
            let ([left, top], scale) = self.layout.behind(place.depth);
            let spot = [(x - left) / scale, (y - top) / scale];
            let [from, _, wide, _] = room.place;
            if !(from..from + wide).contains(&spot[0]) {
                continue;
            }
            let seen = terminal.look.letters_level.now(now, fade) * place.presence > 0.0;
            if seen && room.holds(spot) && self.is_letter(place.number, room.spot(spot)) {
                return Showing::Letter(place.number);
            }
            if terminal.look.background_level.now(now, fade) * place.presence >= 1.0 {
                return Showing::Solid;
            }
        }
        Showing::Behind
    }

    /// Whether a cell of a terminal has a letter, as it was drawn last.
    fn is_letter(&self, number: Number, spot: Spot) -> bool {
        let row = self
            .terminals
            .get(&number)
            .and_then(|one| one.screen.lines().nth(spot.row));
        let cell = row.and_then(|row| row.get(spot.column));
        // The second half of a wide letter is a cell without one.
        cell.is_some_and(|cell| {
            (cell.char != ' ' || cell.style.has(Style::SPACER)) && !cell.style.has(Style::HIDDEN)
        })
    }

    /// The terminal that lies at a place of the window in pixels, with or without a letter there: the split at that
    /// place, and the selected one in a window that is not split, in the strip and on a line between two splits. None
    /// in a window that is closing: its terminals are gone.
    #[must_use]
    pub fn lies(&self, at: [f32; 2]) -> Option<Number> {
        let front = self.stack.front();
        let x = match self.layout.under(at, self.bulge(), self.terminals.len()) {
            Under::Below([x, _]) => x,
            Under::Edge(_) => self.layout.seen(at, self.bulge())[0],
            Under::SmallMonster(_) | Under::Strip => return front,
        };
        match self.parts.at(x, &self.layout) {
            Some(Across::Split(number)) => Some(number),
            Some(Across::Line(_)) | None => front,
        }
    }

    /// Whether the mouse is further from a place than a hand that rests lets it go.
    pub(super) fn has_left(&self, [x, y]: [f32; 2]) -> bool {
        let at = self.pointer.at;
        let moved = [at[0] - x, at[1] - y];
        moved.iter().any(|by| by.abs() > STILL * self.layout.scale)
    }

    /// The left button came up in the selected terminal where it went down. With Cmd the window that lies behind
    /// there comes to the front, or a terminal of this window whose letter shows there. Without, only a letter that
    /// shows brings its terminal, and a program that asked for the mouse keeps the click.
    pub(super) fn clicked(&mut self, from: [f32; 2], mods: Mods, now: Instant) {
        let at = self.pointer.at;
        let far = self.has_left(from);
        let with_cmd = mods.has(Mods::CMD);
        // A window that began to close while the button was down has no terminal, and nothing goes through it.
        let Some(front) = self.front_mut() else {
            return;
        };
        let own = front.modes().mouse != Asked::Nothing;
        if far || !self.config.click_through || (own && !with_cmd) {
            return;
        }
        let through = Order::Through(Click { at, with_cmd });
        match self.shows(at, now) {
            Showing::Letter(number) if Some(number) != self.stack.front() => self.select(number),
            Showing::Letter(_) | Showing::Solid if with_cmd => self.orders.push(through),
            Showing::Letter(_) | Showing::Solid => {}
            Showing::Behind => self.orders.push(through),
        }
    }
}
