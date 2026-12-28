//! What the helpers answer.

use std::time::Instant;

use tracing::{info, warn};

use super::{Desk, Order, start_lanes};
use crate::error::Error;
use crate::lanes::{Answer, Files, Job, Known, LaneName};
use crate::layout::Layout;
use crate::outside::Shell;
use crate::stock::Stock;

impl Desk {
    /// Lets the files helper look whether the settings changed.
    pub(super) fn look_at_settings(&mut self, now: Instant) {
        // Whatever becomes of the first look, the look file is asked for only then.
        let known = self.known;
        if known == Known::Nothing {
            self.known = Known::Date(None);
        }
        let job = Job::Settings {
            known,
            most_bytes: self.config.config_max_bytes,
        };
        if let Err(error) = self.lanes.give(job, now) {
            // That the disk does not answer was said when it began.
            tracing::debug!(%error, next = "looked at again later", "settings not looked at");
        }
        self.due.check = Some(now + self.config.config_check_secs);
    }

    pub(super) fn take_answers(&mut self, now: Instant) {
        // bounded-by: each lane has only so many open jobs
        while let Some((answer, late)) = self.lanes.take(now) {
            if late {
                info!("a late helper answered");
            }
            self.take_answer(answer, late, now);
        }
    }

    fn take_answer(&mut self, answer: Answer, late: bool, now: Instant) {
        match answer {
            Answer::Settings(Ok(None)) => self.settings_fine(),
            Answer::Settings(Ok(Some(files))) => self.take_settings(&files, now),
            Answer::Settings(Err(error)) => {
                self.settings_trouble(&error.to_string(), now);
                self.open_window(now);
            }
            Answer::ShellStarted(ticket, started) => self.shell_started(ticket, started, now),
            Answer::ClipboardRead(ticket, Ok(text)) if !late => {
                self.paste(ticket, text.as_deref(), now)
            }
            // It was said that the paste failed: now it would surprise.
            Answer::ClipboardRead(_, Ok(_)) => {}
            Answer::ClipboardRead(_, Err(error)) => self.failed("Nothing pasted", &error, now),
            Answer::Saved(ticket, saved) => self.saved(ticket, saved, now),
            Answer::SavedRead(read) => self.saved_read(read, now),
            Answer::SavedPruned(pruned) => self.saved_pruned(pruned, now),
            Answer::FolderOpened(Err(error)) => {
                self.failed("The folder cannot be opened", &error, now)
            }
            Answer::ClipboardWritten(Err(error)) => self.failed("Nothing copied", &error, now),
            Answer::LookWritten(Err(error)) => self.failed("The look is not saved", &error, now),
            Answer::SettingsOpened(Err(error)) => {
                self.failed("The settings file does not open", &error, now)
            }
            Answer::ZshPartWritten(Err(error)) => {
                self.failed("The monster's prompt is missing", &error, now)
            }
            Answer::NoticeShown(Err(error)) => {
                // The Dock icon has bounced already, so the operator is not left without a sign.
                warn!(%error, next = "the Dock icon is the only sign", "notification not shown");
            }
            Answer::ClipboardWritten(Ok(()))
            | Answer::LookWritten(Ok(()))
            | Answer::SettingsOpened(Ok(()))
            | Answer::FolderOpened(Ok(()))
            | Answer::ZshPartWritten(Ok(()))
            | Answer::NoticeShown(Ok(())) => {}
        }
    }

    pub(super) fn failed(&mut self, what: &str, error: &Error, now: Instant) {
        warn!(%error, what, next = "the operator may try again", "call failed");
        self.say(format!("{what}: {error}"), now);
    }

    /// A helper takes too long: what waits for it is told.
    pub(super) fn lane_is_late(&mut self, name: LaneName, error: &Error, now: Instant) {
        if name == LaneName::Saving {
            // Whatever was to close stays open.
            self.closing = None;
        }
        self.say(error.to_string(), now);
        self.open_window(now);
    }

    fn settings_fine(&mut self) {
        if self.trouble.take().is_some() {
            info!("the settings file can be read again");
        }
    }

    /// Says what is wrong with the settings, once for as long as it stays the same.
    fn settings_trouble(&mut self, what: &str, now: Instant) {
        if self.trouble.as_deref() != Some(what) {
            warn!(
                what,
                next = "the last good settings stay",
                "settings not usable"
            );
            self.say(format!("Settings: {what}"), now);
            self.trouble = Some(what.to_owned());
        }
    }

    fn take_settings(&mut self, files: &Files, now: Instant) {
        let first = !self.opened;
        self.known = Known::Date(files.stamp);
        let unreadable = self.settings.take(files);
        let (config, refused) = self.settings.config();
        let wrong: Vec<String> = unreadable
            .iter()
            .map(ToString::to_string)
            .chain(
                refused
                    .iter()
                    .map(|one| format!("{} {}", one.name, one.wants)),
            )
            .collect();
        if first {
            self.config = config;
            self.begin_with_settings();
        } else {
            self.adopt(&config, now);
            self.shares = true;
        }
        if wrong.is_empty() {
            self.settings_fine();
        } else {
            self.settings_trouble(&wrong.join("; "), now);
        }
        self.open_window(now);
    }

    /// The settings at the start: also those that nothing can change later.
    fn begin_with_settings(&mut self) {
        let config = &self.config;
        self.lanes = start_lanes(&self.ways, config);
        self.stock = Stock::new(config.letter_store_max);
        self.over.begin(config);
        for entry in config.entries() {
            info!(name = entry.name, value = entry.value, "parameter");
        }
    }

    /// Orders the window, once: when the settings are known, or when it is known that they do not come.
    fn open_window(&mut self, now: Instant) {
        if self.opened {
            return;
        }
        self.order_window();
        self.give(Job::WriteZshPart, now);
        self.open_first(now);
    }

    pub(super) fn order_window(&mut self) {
        self.opened = true;
        let config = &self.config;
        // The size of a cell before the font is found: that of Menlo, which most fonts for this share.
        let cell = [
            (config.font_size * 0.602).round(),
            (config.font_size * config.line_height).round(),
        ];
        let size = Layout::window_for(
            config.start_columns,
            config.start_rows,
            cell,
            config.edge_points,
        );
        self.orders.push(Order::Open(size));
        self.orders.push(Order::Blur(self.config.glass_blur));
    }

    fn shell_started(&mut self, ticket: u64, started: Result<Box<dyn Shell>, Error>, now: Instant) {
        let keeps = self.keeps();
        let waiting = self.terminals.values_mut().find(|one| one.ticket == ticket);
        match (waiting, started) {
            (Some(terminal), Ok(mut shell)) => {
                // They may have changed since it was ordered.
                shell.keep(keeps);
                terminal.begin(shell);
                info!("shell started");
            }
            (Some(terminal), Err(error)) => {
                terminal.not_started(&error);
            }
            // Its terminal was closed while it started.
            (None, Ok(shell)) => self.hang_up(shell, now),
            (None, Err(error)) => info!(%error, "shell of a closed terminal not started"),
        }
        self.pacing.changed = true;
    }
}
