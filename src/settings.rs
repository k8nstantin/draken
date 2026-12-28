//! The settings in force: the operator's file, and over it what the keys changed.

use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::config::Config;
use crate::lanes::Files;
use crate::look::{PALETTE, WORN};
use crate::shape::{GONE, Refusal, flat};
use crate::theme::Colour;

/// The settings of one window.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The operator's file.
    file: Table,
    /// What was changed in Draken and holds in this window.
    look: Table,
    /// What of it is remembered for every window and the next start.
    kept: Table,
    /// Whether that changed since it was last asked.
    news: bool,
    /// Whether what a key changes in this window is remembered too.
    pub first: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            file: Table::new(),
            look: Table::new(),
            kept: Table::new(),
            news: false,
            first: true,
        }
    }
}

/// Why a file was not taken. The one before it stays in force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreadable {
    /// Which file.
    pub which: &'static str,
    /// The line it was left at, counted from 1.
    pub line: usize,
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is not TOML at line {}", self.which, self.line)
    }
}

fn parse(which: &'static str, text: &str) -> Result<Table, Unreadable> {
    text.parse::<Table>().map_err(|error| {
        // The message of the library quotes the file, so only the line is told.
        let end = error.span().map_or(0, |span| span.start);
        let line = 1 + text.bytes().take(end).filter(|byte| *byte == b'\n').count();
        Unreadable { which, line }
    })
}

impl Settings {
    /// Takes the files a helper read. What cannot be read is named, and what was there stays.
    pub fn take(&mut self, files: &Files) -> Vec<Unreadable> {
        let mut wrong = Vec::new();
        match files
            .settings
            .as_deref()
            .map_or_else(|| Ok(Table::new()), |text| parse("config.toml", text))
        {
            Ok(table) => self.file = flat(&table),
            Err(error) => wrong.push(error),
        }
        match files.look.as_deref().map(|text| parse("look.toml", text)) {
            Some(Ok(table)) => {
                // What went is not kept, so that the file Draken writes loses it with the next change.
                self.kept = flat(&table);
                self.kept.retain(|name, _| !GONE.contains(&name));
                self.look.clone_from(&self.kept);
            }
            Some(Err(error)) => wrong.push(error),
            None => {}
        }
        wrong
    }

    /// The parameters both files make, and what was refused.
    #[must_use]
    pub fn config(&self) -> (Config, Vec<Refusal>) {
        let mut table = self.file.clone();
        table.extend(self.look.clone());
        Config::read(&table)
    }

    /// The parameters of the operator's file alone.
    #[must_use]
    pub fn of_file(&self) -> Config {
        Config::read(&self.file).0
    }

    /// The letters and the background that the operator's file names, or the fallback of each: what the palette
    /// `draken` wears, whatever palette the file names.
    #[must_use]
    pub fn own_colours(&self) -> (Colour, Colour) {
        let mut file = flat(&self.file);
        file.remove(PALETTE);
        let config = Config::read(&file).0;
        (config.letters, config.background)
    }

    /// Remembers a value for every window.
    pub fn remember(&mut self, name: &'static str, value: impl Into<Value>) {
        let value = value.into();
        self.look.insert(name.to_owned(), value.clone());
        self.kept.insert(name.to_owned(), value);
        self.news = true;
    }

    /// Takes a value that a key gave. It is remembered when this is the first window.
    pub fn change(&mut self, name: &'static str, value: impl Into<Value>) {
        if self.first {
            self.remember(name, value);
        } else {
            self.look.insert(name.to_owned(), value.into());
        }
    }

    /// Forgets what was changed of one parameter.
    pub fn forget_one(&mut self, name: &str) {
        self.look.remove(name);
        self.kept.remove(name);
        self.news = true;
    }

    /// Forgets everything that was changed in this window; in the first one also what is remembered.
    pub fn forget(&mut self) {
        self.look.clear();
        if self.first {
            self.kept.clear();
            self.news = true;
        }
    }

    /// Whether what is remembered changed since this was last asked.
    pub const fn take_news(&mut self) -> bool {
        std::mem::replace(&mut self.news, false)
    }

    /// The settings of a further window that opens now.
    #[must_use]
    pub fn for_another(&self) -> Self {
        Self {
            file: self.file.clone(),
            look: self.kept.clone(),
            kept: self.kept.clone(),
            news: false,
            first: false,
        }
    }

    /// Takes over what another window read or remembered since. The theme of this one stays its own.
    pub fn follow(&mut self, other: &Self) {
        self.file.clone_from(&other.file);
        let names: BTreeSet<&String> = self.kept.keys().chain(other.kept.keys()).collect();
        for name in names {
            let value = other.kept.get(name);
            if WORN.contains(&name.as_str()) || self.kept.get(name) == value {
                continue;
            }
            match value {
                Some(value) => self.look.insert(name.clone(), value.clone()),
                None => self.look.remove(name),
            };
        }
        self.kept.clone_from(&other.kept);
    }

    /// The look file.
    #[must_use]
    pub fn look_text(&self) -> String {
        format!(
            "# What the keys, the menu and the panel changed. Written by Draken; Cmd 0 empties it.\n{}",
            self.kept
        )
    }
}

/// An opacity or a size as it is remembered: without the tail that comes of a shorter number.
#[must_use]
pub fn short(value: f32) -> f64 {
    (f64::from(value) * 1_000.0).round() / 1_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(settings: Option<&str>, look: Option<&str>) -> Files {
        Files {
            stamp: None,
            settings: settings.map(str::to_owned),
            look: look.map(str::to_owned),
        }
    }

    #[test]
    fn what_the_keys_changed_wins_until_it_is_forgotten() {
        let mut settings = Settings::default();
        assert_eq!(
            settings.take(&files(
                Some("rain = 0.25\nfont_size = 20"),
                Some("font_size = 30")
            )),
            []
        );
        let (config, refused) = settings.config();
        assert_eq!(
            (config.rain, config.font_size, refused.len()),
            (0.25, 30.0, 0)
        );
        settings.remember("rain", short(0.7));
        assert_eq!(settings.config().0.rain, 0.7);
        assert_eq!(settings.of_file().rain, 0.25);
        let again = files(None, Some(&settings.look_text()));
        let mut other = Settings::default();
        assert_eq!(other.take(&again), []);
        assert_eq!(
            (other.config().0.rain, other.config().0.font_size),
            (0.7, 30.0)
        );
        settings.forget();
        assert_eq!(
            (settings.config().0.rain, settings.config().0.font_size),
            (0.25, 20.0)
        );
    }

    #[test]
    fn a_further_window_keeps_what_its_keys_change_and_takes_over_what_is_remembered() {
        let mut first = Settings::default();
        first.take(&files(
            Some("rain = 0.25"),
            Some("letters = \"#ffffff\"\nglow = 0.5"),
        ));
        let mut second = first.for_another();
        assert_eq!(second.config(), first.config());
        second.change("glow", 0.75);
        second.change("letters", "#ff0000");
        assert!(!second.take_news() && second.look_text() == first.look_text());
        assert_eq!(second.config().0.glow, 0.75);
        // What the first one remembers holds there too, but for its theme.
        first.change("rain", 0.5);
        first.change("glow", 1.0);
        first.change("letters", "#00ff00");
        assert!(first.take_news() && !first.take_news());
        second.follow(&first);
        let config = second.config().0;
        assert_eq!((config.rain, config.glow), (0.5, 1.0));
        assert_eq!(config.letters.code(), "#ff0000");
        assert_eq!(second.look_text(), first.look_text());
        // Without its keys it has the look of the file; what is remembered stays.
        second.forget();
        assert_eq!((second.config().0.rain, second.take_news()), (0.25, false));
        assert_eq!(second.look_text(), first.look_text());
        // The panel remembers from everywhere.
        second.remember("rain", 0.125);
        second.forget_one("glow");
        assert!(second.take_news());
        first.follow(&second);
        assert_eq!(first.config().0.rain, 0.125);
        assert_eq!(first.config().0.glow, Config::default().glow);
        assert_eq!(first.config().0.letters.code(), "#00ff00");
    }

    #[test]
    fn a_file_that_cannot_be_read_leaves_the_last_one() {
        let mut settings = Settings::default();
        settings.take(&files(Some("rain = 0.25"), None));
        let wrong = settings.take(&files(Some("letters = \"#ffffff\"\nrain = = 1"), None));
        assert_eq!(
            wrong,
            [Unreadable {
                which: "config.toml",
                line: 2
            }]
        );
        assert_eq!(settings.config().0.rain, 0.25);
        settings.take(&files(None, None));
        assert_eq!(
            settings.config().0,
            Config::default(),
            "no file is no settings"
        );
    }
}
