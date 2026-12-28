//! What the keys changed: it takes effect at once, is written a little later, and wins over the settings file.

use std::time::Instant;

use toml::Value;
use tracing::info;

use super::{Desk, Order};
use crate::config::Config;
use crate::lanes::{Job, Known};
use crate::look::WORN;
use crate::outside::ToldColours;
use crate::palettes::{follows_letters, table};
use crate::settings::{Settings, short};
use crate::shape::OneOf;
use crate::stack::Number;
use crate::terminal::Terminal;
use crate::theme::{Colour, Palette};

/// The size of the letters of Draken itself in points. constant: the look of the strip, the menu and the panel.
const OWN: f32 = 13.0;

impl Desk {
    /// Remembers a value for every window, and lets it take effect.
    pub(super) fn remember(&mut self, name: &'static str, value: impl Into<Value>, now: Instant) {
        self.settings.remember(name, value);
        self.take_changed(now);
    }

    /// Takes a value that a key or the menu gave. What they change in a further window stays there.
    pub(super) fn change(&mut self, name: &'static str, value: impl Into<Value>, now: Instant) {
        self.settings.change(name, value);
        self.take_changed(now);
    }

    /// Lets the settings as they are now take effect. What is to be remembered is written a little later, and the
    /// other windows hear of it.
    pub(super) fn take_changed(&mut self, now: Instant) {
        if self.settings.take_news() {
            self.due.save = Some(now + self.config.look_save_ms);
            self.shares = true;
        }
        let (config, _) = self.settings.config();
        let old = self.config.clone();
        self.config.adopt(&config);
        self.after_change(&old, now);
    }

    /// Whether the look of a terminal is remembered: that of the first one in the window.
    pub(super) fn is_first(&self, number: Number) -> bool {
        self.clusters.keys().next() == Some(&number)
    }

    /// The look of a terminal was changed: its program hears the colours, and that of the first terminal is kept.
    pub(super) fn keep_look(&mut self, number: Number, now: Instant) {
        self.pacing.changed = true;
        self.tell_colours(number);
        let first = self
            .terminals
            .get(&number)
            .filter(|_| self.is_first(number));
        let Some(look) = first.map(|first| first.look) else {
            return;
        };
        self.settings.change("palette", look.palette.name());
        self.settings.change("letters", look.letters.code());
        self.settings.change("background", look.background.code());
        self.settings
            .change("letters_opacity", short(look.letters_level.target()));
        self.settings
            .change("background_opacity", short(look.background_level.target()));
        self.change("monster", look.monster.name(), now);
    }

    /// What the other windows have to take over, if anything: the settings, and what is known of their file.
    pub fn take_shared(&mut self) -> Option<(Settings, Known)> {
        std::mem::take(&mut self.shares).then(|| (self.settings.clone(), self.known))
    }

    /// Takes over what another window read or remembered. Its theme stays its own.
    pub fn follow(&mut self, (settings, known): &(Settings, Known), now: Instant) {
        self.known = *known;
        self.settings.follow(settings);
        let (config, _) = self.settings.config();
        self.take_config(&config, now);
    }

    /// Whether what the keys change in this window is remembered: so it is in the one that has the lowest terminal.
    pub const fn set_first(&mut self, first: bool) {
        self.settings.first = first;
    }

    /// The letters and the background that a palette brings: its own, and for `draken` those of the settings file.
    pub(super) fn colours_of(&self, palette: Palette) -> (Colour, Colour) {
        if follows_letters(palette) {
            self.settings.own_colours()
        } else {
            let own = table(palette);
            (own.letters, own.background)
        }
    }

    /// Dresses terminals in a palette: its letters, its background and its basic colours. How solid they are stays,
    /// and the program of each is told its new colours.
    pub(super) fn dress_in(&mut self, numbers: &[Number], palette: Palette) {
        let (letters, background) = self.colours_of(palette);
        for number in numbers {
            if let Some(terminal) = self.terminals.get_mut(number) {
                let look = &mut terminal.look;
                (look.palette, look.letters, look.background) = (palette, letters, background);
                self.tell_colours(*number);
            }
        }
        self.pacing.changed = true;
    }

    /// A palette from the menu: a terminal with all its splits, the virtual ones too, wears it, and that of the first
    /// terminal is kept.
    pub(super) fn choose_palette(&mut self, number: Number, palette: Palette, now: Instant) {
        let all = self.with_its_splits(number);
        self.dress_in(&all, palette);
        for one in all {
            self.keep_look(one, now);
        }
    }

    /// A palette from the settings panel, which is in the settings by now: the selected terminal wears it with all
    /// its splits, and its letters and its background are remembered with it.
    pub(super) fn wear_palette_of_panel(&mut self, now: Instant) {
        let palette = self.config.palette;
        let (letters, background) = self.colours_of(palette);
        self.settings.remember("letters", letters.code());
        self.settings.remember("background", background.code());
        self.take_changed(now);
        if let Some(front) = self.current() {
            let all = self.with_its_splits(front);
            self.dress_in(&all, palette);
        }
    }

    /// A terminal with all its splits, the virtual ones too: what a palette from the menu or the panel dresses.
    fn with_its_splits(&self, number: Number) -> Vec<Number> {
        let kept = self
            .root_of(number)
            .and_then(|root| self.clusters.get(&root));
        kept.map_or_else(Vec::new, |kept| kept.cluster.numbers().collect())
    }

    /// Gives terminals what one parameter says of their look now. Others change nothing here.
    fn wear(&mut self, name: &str, numbers: &[Number], now: Instant) {
        if name == "palette" {
            self.dress_in(numbers, self.config.palette);
            return;
        }
        let (config, fade) = (self.config.clone(), self.config.glass_fade_ms);
        for number in numbers {
            let Some(terminal) = self.terminals.get_mut(number) else {
                continue;
            };
            let look = &mut terminal.look;
            match name {
                "letters" => look.letters = config.letters,
                "background" => look.background = config.background,
                "monster" => look.monster = config.monster,
                "letters_opacity" => look.letters_level.go(config.letters_opacity, now, fade),
                "background_opacity" => {
                    look.background_level
                        .go(config.background_opacity, now, fade);
                }
                "font_size" => self.set_size(*number, config.font_size),
                _ => return,
            }
            self.tell_colours(*number);
        }
        self.fit();
    }

    /// The operator gave one parameter of the look a value: the selected terminal takes it, and no other.
    pub(super) fn wear_in_front(&mut self, name: &str, now: Instant) {
        if let Some(front) = self.current() {
            self.wear(name, &[front], now);
        }
    }

    /// Writes what is remembered.
    pub(super) fn save_look(&mut self, now: Instant) {
        self.due.save = None;
        self.give(Job::WriteLook(self.settings.look_text()), now);
    }

    /// The look of the settings file again.
    pub(super) fn reset_look(&mut self, now: Instant) {
        self.settings.forget();
        self.take_changed(now);
        for name in WORN {
            self.wear_in_front(name, now);
        }
        self.say("The look of the settings file", now);
    }

    /// Takes settings that changed while Draken runs, and says which of them have to wait.
    pub(super) fn adopt(&mut self, new: &Config, now: Instant) {
        let waiting = self.take_config(new, now);
        if !waiting.is_empty() {
            let names = waiting.join(", ");
            info!(names, "these take effect with the next start");
            self.say(format!("With the next start: {names}"), now);
        }
    }

    /// Takes other values of the parameters. A terminal keeps what a key gave it, unless that parameter is one that
    /// changed. Answers which take effect with the next start only.
    fn take_config(&mut self, new: &Config, now: Instant) -> Vec<&'static str> {
        let old = self.config.clone();
        let waiting = self.config.adopt(new);
        let (before, after) = (old.entries(), self.config.entries());
        let changed = before.iter().zip(&after).filter(|(old, new)| old != new);
        let all = self.numbers();
        for (_, entry) in changed {
            self.wear(entry.name, &all, now);
        }
        self.after_change(&old, now);
        waiting
    }

    /// Does what a change of the parameters asks for beyond the next frame.
    fn after_change(&mut self, old: &Config, now: Instant) {
        if old.font != self.config.font {
            self.check_font(&old.font, now);
        }
        let letters = |config: &Config| (config.font.clone(), config.line_height.to_bits());
        if letters(old) != letters(&self.config) {
            self.set_letters();
            self.fit();
        }
        if old.edge_points.to_bits() != self.config.edge_points.to_bits() {
            self.lay_edge();
        }
        if old.glass_blur != self.config.glass_blur {
            self.orders.push(Order::Blur(self.config.glass_blur));
        }
        self.over.follow(&self.config, now);
        let is_kept = |config: &Config| (config.history_max_bytes, config.disk_free_min_bytes);
        if is_kept(old) != is_kept(&self.config) {
            let keeps = self.keeps();
            let shells = self.terminals.values_mut().filter_map(Terminal::shell);
            shells.for_each(|shell| shell.keep(keeps));
        }
        for number in self.numbers() {
            self.tell_colours(number);
        }
        self.pacing.changed = true;
    }

    /// Tells the program of a terminal its colours, for programs that ask whether the background is dark.
    fn tell_colours(&mut self, number: Number) {
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        let told = ToldColours {
            palette: terminal.look.palette,
            letters: terminal.look.letters,
            background: terminal.look.background,
        };
        if let Some(shell) = terminal.shell() {
            shell.told_colours(told);
        }
    }

    /// Goes back to another font when the one in the settings is not there.
    pub(super) fn check_font(&mut self, before: &str, now: Instant) {
        let Some(fonts) = &self.fonts else { return };
        let wanted = &self.config.font;
        // Names are compared as people write them: without looking at capitals.
        let found = fonts
            .names()
            .iter()
            .find(|name| name.eq_ignore_ascii_case(wanted))
            .cloned();
        let text = format!("No font {wanted} with letters of equal width: {before} stays");
        if found.is_none() {
            tracing::warn!(
                font = wanted,
                next = "the font before it stays",
                "font not found"
            );
            self.say(text, now);
        }
        self.config.font = found.unwrap_or_else(|| before.to_owned());
    }

    /// Takes the font in force; every letter is drawn again.
    pub(super) fn set_letters(&mut self) {
        let Some(fonts) = &mut self.fonts else { return };
        fonts.set(&self.config.font, self.config.line_height);
        self.stock.empty();
        self.over.stock.empty();
        self.over.changed = true;
        self.own = self.print(OWN);
        let sizes: Vec<(Number, f32)> = self
            .terminals
            .iter()
            .map(|(number, one)| (*number, one.print.points))
            .collect();
        for (number, points) in sizes {
            self.set_size(number, points);
        }
    }

    /// Gives the letters of one terminal a size in points. Its room is worked out with `fit`.
    pub(super) fn set_size(&mut self, number: Number, points: f32) {
        let print = self.print(points);
        if let Some(terminal) = self.terminals.get_mut(&number) {
            terminal.print = print;
        }
    }
}
