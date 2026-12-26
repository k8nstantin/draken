//! A file or a folder that is dropped on the window: its path is pasted.

use std::path::Path;
use std::time::Instant;

use super::{Desk, Order};
use crate::pace::Seen;
use crate::paste::{Unfit, shell_word};
use crate::terminal::Life;

impl Desk {
    /// The operator dropped a file or a folder on the window, at this place in pixels if it is known. The split there is
    /// selected, and the path is pasted into it as one word with a space after it, and no Return. Of several files each
    /// comes on its own, with no turn between them. What cannot be pasted is said.
    pub fn dropped(&mut self, path: &Path, at: Option<[f32; 2]>, now: Instant) {
        self.wake_from_rain(now);
        if self.seen != Seen::InFront {
            self.orders.push(Order::Front);
        }
        if !self.asked.is_empty() {
            self.say("Nothing pasted: a question is open", now);
            return;
        }
        self.close_menu();
        self.close_drum(now);
        // With no question and no menu, what still covers the terminals is the settings panel.
        if self.covered() {
            self.say("Nothing pasted: the settings are open", now);
            return;
        }
        match at.map(|at| self.lies(at)) {
            Some(Some(under)) => self.select(under),
            Some(None) if self.is_split() => {
                self.say("Nothing pasted: no terminal stands there", now);
                return;
            }
            Some(None) | None => {}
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
            Err(why) => self.refuse(why, now),
        }
    }

    /// Says that a file is not pasted, or how many of one drop are not.
    fn refuse(&mut self, why: Unfit, now: Instant) {
        self.refused += 1;
        let text = match (self.refused, why) {
            (1, Unfit::ControlCharacter) => {
                "A file is not pasted: its name holds a line break or another control character"
                    .to_owned()
            }
            (1, Unfit::NotText) => "A file is not pasted: its name is not text".to_owned(),
            (count, _) => format!(
                "{count} files are not pasted: their names hold a line break or another control character, or are not text"
            ),
        };
        self.say(text, now);
    }
}
