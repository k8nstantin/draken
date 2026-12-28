//! The settings panel on a desk: what it shows, its keys, what is typed in it, and what it sets.

use std::time::Instant;

use toml::Value;

use super::Desk;
use super::sheets::FIELD;
use crate::commands::{Command, command};
use crate::config::Config;
use crate::control::typed;
use crate::keys::{Key, Mods, Press};
use crate::lanes::Job;
use crate::look::{BACKGROUND, LETTERS, PALETTE};
use crate::panel::{Facts, Panel};
use crate::units::floor;

impl Desk {
    /// The parameters with the look of the selected terminal, as the panel shows them.
    pub(super) fn in_front(&self) -> Config {
        let (mut config, _) = self.settings.config();
        let front = self.current().and_then(|front| self.terminals.get(&front));
        if let Some(front) = front {
            config.letters = front.look.letters;
            config.background = front.look.background;
            config.palette = front.look.palette;
            config.letters_opacity = front.look.letters_level.target();
            config.background_opacity = front.look.background_level.target();
            config.font_size = front.print.points;
        }
        config
    }

    /// Does something with the panel, if it is open, and with what it shows.
    pub(super) fn with_panel<T>(
        &mut self,
        does: impl FnOnce(&mut Panel, &Facts<'_>) -> T,
    ) -> Option<T> {
        let (now, start) = (self.in_front(), self.settings.of_file());
        let facts = Facts {
            ground: self.ground(),
            now: &now,
            start: &start,
        };
        let panel = self.sheets.panel.as_mut()?;
        self.pacing.changed = true;
        Some(does(panel, &facts))
    }

    /// Opens the settings panel, or closes it.
    pub(super) fn flip_panel(&mut self) {
        self.sheets.panel = match self.sheets.panel {
            Some(_) => None,
            None => Some(Panel::new()),
        };
        self.pacing.changed = true;
    }

    /// The button came up: the slider is let go.
    pub(super) fn let_go_of_slider(&mut self) {
        if let Some(panel) = &mut self.sheets.panel {
            panel.held = None;
        }
    }

    /// Escape closes the panel, or first the field that is typed in. A key with Command does what it always does, but
    /// for those that change what a program has.
    pub(super) fn key_on_panel(&mut self, press: &Press, now: Instant) -> bool {
        if press.mods.has(Mods::CMD) {
            let what = command(press);
            if what == Some(Command::Paste) && self.typing() {
                self.give(Job::ReadClipboard(FIELD), now);
            }
            return matches!(what, Some(Command::Paste | Command::ClearScrollback) | None);
        }
        if !self.typing() {
            if press.key == Key::Escape {
                self.flip_panel();
            } else {
                self.with_panel(|panel, facts| panel.key(&press.key, facts));
            }
            return true;
        }
        if press.key == Key::Return {
            self.end_typing(now);
        } else if press.key == Key::Escape {
            self.with_panel(|panel, _| (panel.typing, panel.refused) = (None, None));
        } else if press.key == Key::Backspace {
            self.with_panel(|panel, _| panel.typing.as_mut().and_then(|one| one.text.pop()));
        } else if matches!(press.key, Key::Char(_)) && !press.mods.has(Mods::CTRL) {
            self.with_panel(|panel, _| panel.type_text(&press.typed));
        }
        true
    }

    pub(super) fn typing(&self) -> bool {
        self.sheets
            .panel
            .as_ref()
            .is_some_and(|panel| panel.typing.is_some())
    }

    /// Takes what was typed in a field as the new value. What is wrong stays there to be corrected.
    pub(super) fn end_typing(&mut self, now: Instant) {
        let Some(panel) = &self.sheets.panel else {
            return;
        };
        let Some(typing) = panel.typing.clone() else {
            return;
        };
        let control = panel.about(typing.name).map(|about| &about.control);
        let Some(value) = control.map(|control| typed(control, &typing.text)) else {
            return;
        };
        if self.set(typing.name, value, now) {
            self.with_panel(|panel, _| panel.typing = None);
        }
    }

    /// Gives a parameter a new value, if it is one it may have. Else the panel says what is allowed.
    pub(super) fn set(&mut self, name: &'static str, value: Value, now: Instant) -> bool {
        let wants = Config::refusal(name, &value).or_else(|| self.no_font(name, &value));
        let good = wants.is_none();
        self.with_panel(|panel, _| panel.refused = wants.map(|wants| (name, wants)));
        if good {
            self.remember(name, value, now);
            // A palette dresses the selected terminal with all its splits, as the menu does it.
            if name == PALETTE {
                self.wear_palette_of_panel(now);
            } else {
                self.wear_in_front(name, now);
            }
        }
        good
    }

    /// Gives a parameter back the value it has without what was changed in Draken.
    pub(super) fn unset(&mut self, name: &'static str, now: Instant) {
        self.settings.forget_one(name);
        if name == PALETTE {
            // Its letters and its background came with it, and go with it.
            self.settings.forget_one(LETTERS);
            self.settings.forget_one(BACKGROUND);
        }
        self.take_changed(now);
        self.wear_in_front(name, now);
        self.with_panel(|panel, _| (panel.refused, panel.typing) = (None, None));
    }

    /// Why a font cannot be taken: this Mac does not have it.
    fn no_font(&self, name: &str, value: &Value) -> Option<String> {
        let wanted = value.as_str().filter(|_| name == "font")?;
        let names = self.fonts.as_ref()?.names();
        let found = names.iter().any(|name| name.eq_ignore_ascii_case(wanted));
        (!found).then(|| "a font this Mac has, with letters of equal width".to_owned())
    }

    /// The wheel turns the panel a strip at a time.
    pub(super) fn turn_panel(&mut self, pixels: f32) {
        let by = self.wheel_lines(pixels);
        if by != 0 {
            self.with_panel(|panel, facts| panel.scroll(by, facts));
        }
    }

    /// How many lines the wheel has turned now, with what it had turned of a line before; above zero is on to the end.
    pub(super) fn wheel_lines(&mut self, pixels: f32) -> isize {
        self.sheets.turned += pixels / self.own.cell[1];
        let lines = self.sheets.turned.trunc();
        self.sheets.turned -= lines;
        let count = isize::try_from(floor(lines.abs())).unwrap_or(isize::MAX);
        if lines > 0.0 { -count } else { count }
    }
}
