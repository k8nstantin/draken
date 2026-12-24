//! A file or a folder that is dropped on the window: its path is pasted.

use std::path::Path;
use std::time::Instant;

use super::{Desk, Order};
use crate::pace::Seen;
use crate::paste::{Unfit, shell_word};
use crate::terminal::Life;

impl Desk {
    /// The operator dropped a file or a folder on the window. Its path is pasted into the selected terminal as one word
    /// with a space after it, and no Return. Of several files each comes on its own. What cannot be pasted is said.
    pub fn dropped(&mut self, path: &Path, now: Instant) {
        self.wake_from_rain(now);
        if self.seen != Seen::InFront {
            self.orders.push(Order::Front);
        }
        if !self.asked.is_empty() {
            self.say("Nothing pasted: a question is open", now);
            return;
        }
        self.close_menu();
        // With no question and no menu, what still covers the terminals is the settings panel.
        if self.covered() {
            self.say("Nothing pasted: the settings are open", now);
            return;
        }
        let Some(front) = self.front_mut() else {
            return;
        };
        let ticket = front.ticket;
        let runs = match front.life {
            Life::Running(_) => Ok(()),
            Life::Starting => Err("Nothing pasted: the shell has not started yet"),
            Life::Ended { .. } => Err("Nothing pasted: the program has ended"),
        };
        if let Err(why) = runs {
            self.say(why, now);
            return;
        }
        match shell_word(path) {
            Ok(word) => self.paste(ticket, Some(&format!("{word} ")), now),
            Err(Unfit::ControlCharacter) => self.say(
                "A file is not pasted: its name holds a line break or another control character",
                now,
            ),
            Err(Unfit::NotText) => self.say("A file is not pasted: its name is not text", now),
        }
    }
}
