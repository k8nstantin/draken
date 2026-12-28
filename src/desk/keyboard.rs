//! Keys and typed text.

use std::time::Instant;

use super::Desk;
use crate::commands::command;
use crate::keys::{Key, Mods, Press, bytes};
use crate::pace::gap;
use crate::stack::Number;
use crate::terminal::{Life, Sent};

impl Desk {
    /// The operator pressed a key.
    pub fn key(&mut self, press: &Press, now: Instant) {
        if self.wake_from_rain(now) {
            return;
        }
        // What lies over the drum takes the key before the drum does.
        if self.key_on_sheet(press, now) || self.key_on_drum(press, now) {
            return;
        }
        if let Some(command) = command(press) {
            self.command(command, now);
            return;
        }
        if press.mods.has(Mods::CMD) {
            return;
        }
        let Some(front) = self.front_mut() else {
            return;
        };
        if matches!(front.life, Life::Ended { .. }) {
            if let (Key::Return, Some(number)) = (&press.key, self.current()) {
                self.start_shell(number, None, now);
                self.pacing.changed = true;
            }
            return;
        }
        // What a program asked of the keyboard may be newer than the last frame.
        front.used = true;
        front.refresh_modes();
        let modes = front.screen.modes.keys;
        let bytes = bytes(press, modes, &self.config.shift_return);
        self.send(bytes, now);
    }

    /// The operator typed text that no single key stands for: a letter with an accent, or one of an input method.
    pub fn text(&mut self, text: &str, now: Instant) {
        if self.wake_from_rain(now) || self.over.drum.is_some() || self.text_on_sheet(text) {
            return;
        }
        if let Some(front) = self.front_mut() {
            front.used = true;
        }
        self.send(text.as_bytes().to_vec(), now);
    }

    /// Notes that the operator is there. Answers true when that ended the rain; then it does nothing else.
    pub(super) fn wake_from_rain(&mut self, now: Instant) -> bool {
        self.last_input = now;
        let raining = self.idle.take().is_some();
        self.pacing.changed |= raining;
        raining
    }

    /// Sends bytes to the program of the selected terminal.
    fn send(&mut self, bytes: Vec<u8>, now: Instant) {
        if let Some(front) = self.current() {
            self.send_to(front, bytes, now);
        }
    }

    /// Sends bytes to the program of a terminal.
    pub(super) fn send_to(&mut self, number: Number, bytes: Vec<u8>, now: Instant) {
        let most = self.config.paste_max_bytes;
        if bytes.is_empty() {
            return;
        }
        if let Some(terminal) = self.terminals.get_mut(&number) {
            let sent = terminal.send(bytes, most, now);
            self.after_sending(sent, now);
        }
    }

    pub(super) fn after_sending(&mut self, sent: Sent, now: Instant) {
        // The program's answer is drawn as soon as it is there. A frame before it would show nothing new and put the
        // letter off by another frame, so the frame of the key itself waits for one.
        let alone = now + gap(self.config.fps_max);
        self.due.key.get_or_insert(alone);
        match sent {
            Sent::Yes | Sent::NoProgram => {}
            Sent::NotReading => self.say(
                "The program is not reading: nothing more is sent to it",
                now,
            ),
        }
    }
}
