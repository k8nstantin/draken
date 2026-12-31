//! The wheel: scrolling, and the gesture that dissolves a terminal.

use std::time::{Duration, Instant};

use super::Desk;
use super::pointer::Target;
use crate::keys::Mods;
use crate::mouse::{Act, Asked, Button};
use crate::outside::{Scroll, Spot};
use crate::stack::Number;

/// How long the wheel must rest before it can dissolve again.
pub(super) const REST: Duration = Duration::from_millis(200); // constant: longer than the gap between two events of one push

impl Desk {
    /// The wheel turned by so many pixels; above zero is away from the operator.
    pub fn wheel(&mut self, pixels: f32, mods: Mods, now: Instant) {
        if self.wheel_on_sheet(pixels) || self.wheel_on_drum(pixels, mods, now) {
            return;
        }
        if mods.has(Mods::CMD) && mods.has(Mods::OPTION) {
            self.pull(pixels, now);
            return;
        }
        if self.wake_from_rain(now) || self.wheel_opens_drum(pixels, mods, now) {
            return;
        }
        self.pointer.wheel += pixels / self.row_height();
        let lines = self.pointer.wheel.trunc();
        self.pointer.wheel -= lines;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a wheel turns by a few rows, and a cast stops at the end"
        )]
        let lines = lines as i32;
        if lines != 0 {
            self.scroll(lines, mods, now);
        }
    }

    /// Scrolls the terminal under the mouse. Which one is selected does not change.
    fn scroll(&mut self, lines: i32, mods: Mods, now: Instant) {
        let Some(number) = self.pointed() else {
            return;
        };
        let spot = match self.target() {
            Target::Cell(_, spot) => Some(spot),
            Target::Light(_)
            | Target::Head(_)
            | Target::Caller(_)
            | Target::Count(_)
            | Target::Bar(_)
            | Target::Nothing => None,
        };
        self.scroll_in(number, lines, (spot, mods), now);
    }

    /// Scrolls a terminal, as the wheel does at this spot of it.
    pub(super) fn scroll_in(
        &mut self,
        number: Number,
        lines: i32,
        (spot, mods): (Option<Spot>, Mods),
        now: Instant,
    ) {
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        let modes = terminal.modes();
        let count = usize::try_from(lines.unsigned_abs())
            .unwrap_or(1)
            .min(terminal.size().rows);
        if modes.mouse != Asked::Nothing && !mods.has(Mods::SHIFT) {
            let Some(spot) = spot else {
                return;
            };
            let button = if lines > 0 {
                Button::WheelUp
            } else {
                Button::WheelDown
            };
            for _ in 0..count {
                self.report(number, (button, Act::Press), spot, mods, now);
            }
        } else if modes.full_screen {
            // A full-screen program keeps no lines to scroll in: it gets arrow keys, as in every terminal.
            let way = if lines > 0 { "A" } else { "B" };
            let start = if modes.keys.application_cursor {
                "\x1bO"
            } else {
                "\x1b["
            };
            self.send_to(
                number,
                format!("{start}{way}").repeat(count).into_bytes(),
                now,
            );
        } else {
            if let Some(shell) = terminal.shell() {
                shell.scroll(Scroll::Lines(lines));
            }
            terminal.stale = true;
            self.pacing.changed = true;
        }
    }

    /// Dissolves the front terminal as far as the wheel turns, whichever way it turned first.
    fn pull(&mut self, pixels: f32, now: Instant) {
        let resting = self
            .pointer
            .ignored
            .is_none_or(|since| now.saturating_duration_since(since) >= REST);
        // In a split window nothing of the same window lies behind.
        if !resting || self.stack.settling() || self.is_split() {
            self.pointer.ignored = Some(now);
            return;
        }
        self.pointer.ignored = None;
        self.last_input = now;
        if !self.stack.held() {
            self.pointer.way = pixels.signum();
        }
        let whole = self.config.dissolve_points * self.layout.scale;
        self.stack.pull(
            pixels * self.pointer.way / whole,
            now,
            self.config.dissolve_settle_ms,
        );
        self.pacing.changed = true;
    }

    /// The operator let go of the wheel, or of the keys held with it.
    pub fn let_go(&mut self, now: Instant) {
        if self.stack.held() {
            self.stack.let_go(now);
            self.pointer.ignored = Some(now);
            self.pacing.changed = true;
        }
    }
}
