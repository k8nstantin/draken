//! What the operator's Command keys do.

use std::time::Instant;

use super::asking::Closes;
use super::rooms::Crowded;
use super::sheets::FIELD;
use super::{Desk, Order};
use crate::commands::Command;
use crate::config::{Config, Effects, GLOW_MOST};
use crate::lanes::Job;
use crate::look::{Look, after};
use crate::parts::{Parts, Side};
use crate::paste;
use crate::prompt::without_monster;
use crate::settings::short;
use crate::shape::OneOf;
use crate::stack::Number;
use crate::terminal::Terminal;

/// The terminal whose look is remembered. constant: the one a window starts with.
pub(super) const FIRST: Number = 1;

impl Desk {
    /// Does what a command asks for.
    pub fn command(&mut self, command: Command, now: Instant) {
        match command {
            Command::FlipBackground
            | Command::BackgroundClearer
            | Command::BackgroundDarker
            | Command::FlipLetters
            | Command::LettersStronger
            | Command::LettersFainter
            | Command::NextLetterColour
            | Command::NextBackgroundColour
            | Command::NextMonster => self.change_look(command, now),
            Command::Larger => self.resize_letters(1.0, now),
            Command::Smaller => self.resize_letters(-1.0, now),
            Command::ResetLook => self.reset_look(now),
            Command::NextFont => self.next_font(now),
            Command::NextEffects => {
                let next = self.config.effects.next();
                self.change("effects", next.name(), now);
                self.say(format!("Effects: {}", next.name()), now);
            }
            Command::GlowStronger => self.step_glow(self.config.glow_step, now),
            Command::GlowWeaker => self.step_glow(-self.config.glow_step, now),
            Command::FlipRain => self.flip_rain(now),
            Command::FlipClickThrough => {
                self.remember("click_through", !self.config.click_through, now);
            }
            Command::NewTerminal => self.open_terminal(now),
            Command::Split(side) => self.split(side, None, now),
            Command::Select(side) => self.select_beside(side, now),
            Command::MakeVirtual => self.make_virtual(now),
            Command::Preview => self.open_preview(now),
            Command::PreviewTerminals => self.preview_terminals(now),
            Command::Fill => self.flip_filled(),
            Command::Bring(number) => self.reach(number, Crowded::Stays, now),
            Command::Dissolve => self.dissolve(now),
            Command::Copy => self.copy(now),
            Command::Paste => self.read_clipboard(now),
            Command::ClearScrollback => {
                if let Some(shell) = self.front_mut().and_then(Terminal::shell) {
                    shell.clear_scrollback();
                }
                self.front_is_stale();
            }
            Command::Save => self.save_front(now),
            Command::Close => {
                if let Some(ticket) = self.front_mut().map(|one| one.ticket) {
                    self.ask(Closes::One(ticket), now);
                }
            }
            Command::Quit => self.orders.push(Order::Quit),
            Command::Hide => self.orders.push(Order::Hide),
            Command::NewWindow => self.orders.push(Order::NewWindow),
            Command::NextWindow => self.orders.push(Order::NextWindow),
            Command::Settings => self.flip_panel(),
            Command::OpenSettings => {
                self.give(Job::OpenSettings, now);
            }
            Command::FullScreen => self.orders.push(Order::FullScreen),
        }
    }

    /// Lets a terminal melt away behind the others. One with splits is left as it is: its arrow goes to what is below.
    fn dissolve(&mut self, now: Instant) {
        if self.parts().is_some_and(Parts::has_splits) {
            self.select_beside(Side::Down, now);
        } else {
            self.stack.dissolve(now, self.config.dissolve_settle_ms);
            self.pacing.changed = true;
        }
    }

    /// The screen of the front terminal was changed by the operator.
    pub(super) fn front_is_stale(&mut self) {
        if let Some(front) = self.front_mut() {
            front.stale = true;
        }
        self.pacing.changed = true;
    }

    /// Changes how the selected terminal looks.
    fn change_look(&mut self, command: Command, now: Instant) {
        let config = self.config.clone();
        self.dress(|look| dress(look, command, &config, now), now);
    }

    /// Changes the look of the selected terminal, and of no other. A monster that becomes another one shape-shifts.
    pub(super) fn dress(&mut self, change: impl FnOnce(&mut Look), now: Instant) {
        let Some(number) = self.selected() else {
            return;
        };
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        let old = terminal.look.monster;
        change(&mut terminal.look);
        if terminal.look.monster != old {
            terminal.before = Some((old, now));
        }
        self.keep_look(number, now);
    }

    /// The letters of the selected terminal larger or smaller; those of the first one are remembered.
    fn resize_letters(&mut self, by: f32, now: Instant) {
        let Some(front) = self.selected() else {
            return;
        };
        let Some(terminal) = self.terminals.get(&front) else {
            return;
        };
        let size = (terminal.print.points + by).clamp(self.config.size_min, self.config.size_max);
        self.set_size(front, size);
        self.fit();
        if front == FIRST {
            self.change("font_size", short(size), now);
        }
        self.say(format!("{size} pt"), now);
    }

    fn next_font(&mut self, now: Instant) {
        let Some(fonts) = &self.fonts else { return };
        let names: Vec<&str> = fonts.names().iter().map(String::as_str).collect();
        let next = after(&names, self.config.font.as_str()).to_owned();
        self.change("font", next.clone(), now);
        self.say(next, now);
    }

    /// The glow stronger or weaker. Where there is none, more brings it back as it was, and less changes nothing.
    fn step_glow(&mut self, by: f32, now: Instant) {
        if self.config.effects != Effects::Clean {
            let glow = (self.config.glow + by).clamp(0.0, GLOW_MOST);
            self.change("glow", short(glow), now);
        } else if by > 0.0 {
            self.change("effects", Effects::Glow.name(), now);
        } else {
            return;
        }
        self.say(format!("Glow: {}", short(self.config.glow)), now);
    }

    /// Rain off, or on again as much as the settings file says; where that says none, as much as usual.
    fn flip_rain(&mut self, now: Instant) {
        let usual = Config::default().rain;
        let of_file = Some(self.settings.of_file().rain).filter(|rain| *rain > 0.0);
        let rain = if self.config.rain > 0.0 {
            0.0
        } else {
            of_file.unwrap_or(usual)
        };
        self.change("rain", short(rain), now);
    }

    /// Reads the clipboard for the selected terminal.
    fn read_clipboard(&mut self, now: Instant) {
        if let Some(ticket) = self.front_mut().map(|one| one.ticket) {
            self.give(Job::ReadClipboard(ticket), now);
        }
    }

    fn copy(&mut self, now: Instant) {
        let text = self
            .front_mut()
            .and_then(Terminal::shell)
            .and_then(|shell| shell.selected());
        if let Some(text) = text {
            self.give(Job::WriteClipboard(without_monster(&text)), now);
        }
    }

    /// Pastes what a helper read, if the terminal it was meant for is still there.
    pub(super) fn paste(&mut self, ticket: u64, text: Option<&str>, now: Instant) {
        if ticket == FIELD {
            self.text_on_sheet(text.unwrap_or(""));
            return;
        }
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            self.say("There is no text on the clipboard", now);
            return;
        };
        let most = self.config.paste_max_bytes;
        let Some(terminal) = self.terminals.values_mut().find(|one| one.ticket == ticket) else {
            return;
        };
        terminal.refresh(now, &self.config);
        match paste::paste(text, terminal.screen.modes.wrapped_paste, most) {
            Ok(bytes) => {
                terminal.used = true;
                let sent = terminal.send(bytes, most, now);
                self.after_sending(sent, now);
            }
            Err(large) => self.say(
                format!("Nothing pasted: {} bytes are more than {most}", large.bytes),
                now,
            ),
        }
    }
}

/// Changes a look as a key asks for it.
fn dress(look: &mut Look, command: Command, config: &Config, now: Instant) {
    let (step, fade) = (config.opacity_step, config.glass_fade_ms);
    if command == Command::FlipBackground {
        look.background_level.flip(now, fade);
    } else if command == Command::BackgroundClearer {
        look.background_level.step(-step, now, fade);
    } else if command == Command::BackgroundDarker {
        look.background_level.step(step, now, fade);
    } else if command == Command::FlipLetters {
        look.letters_level.flip(now, fade);
    } else if command == Command::LettersStronger {
        look.letters_level.step(step, now, fade);
    } else if command == Command::LettersFainter {
        look.letters_level.step(-step, now, fade);
    } else if command == Command::NextLetterColour {
        look.letters = after(&config.letter_colours, look.letters);
    } else if command == Command::NextBackgroundColour {
        look.background = after(&config.background_colours, look.background);
    } else if command == Command::NextMonster {
        look.monster = look.monster.next();
    }
}
