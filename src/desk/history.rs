//! The saved text on a desk: the reading for the side list of the menu, the folder that a click opens, and the look
//! that deletes what is older than the time of the history.

use std::time::{Duration, Instant};

use tracing::{debug, info, warn};
use uuid::Uuid;

use super::Desk;
use crate::error::Error;
use crate::history::{Day, Prune, Pruned, READING, UNREADABLE, lines};
use crate::lanes::Job;
use crate::lines::{Line, turn};
use crate::sheet::{Act, Side};

/// What a desk holds of the saved text beside the lines of the menu.
#[derive(Default)]
pub(super) struct Texts {
    /// The menu opened, and its reading is not asked for yet.
    pub(super) wanted: bool,
    /// A reading for the menu is under way.
    reading: bool,
    /// Where the look through the saved text stands.
    pub(super) look: Look,
    /// What was last said of a look that failed. It is said once for as long as it stays the same.
    trouble: Option<String>,
}

/// Where the look through the saved text stands.
#[derive(Default, PartialEq, Eq)]
pub(super) enum Look {
    /// It is due as soon as the window is open: in the window that Draken began with.
    AtStart,
    /// It is due at its time.
    #[default]
    Waits,
    /// One is under way.
    UnderWay,
}

impl Desk {
    /// The sessions of the terminals that run, in every window.
    fn sessions(&self) -> Vec<Uuid> {
        let own = self.terminals.values().map(|one| one.session);
        let far = self.among.elsewhere.iter();
        own.chain(far.flat_map(|far| far.sessions.iter().copied()))
            .collect()
    }

    /// What is due for the saved text in a turn.
    pub(super) fn mind_saved(&mut self, now: Instant) {
        self.read_for_menu(now);
        self.prune_when_due(now);
    }

    /// The reading for the menu: one for each opening, and none while one is under way. Until it answers the side list
    /// shows what was read last.
    fn read_for_menu(&mut self, now: Instant) {
        if !std::mem::take(&mut self.texts.wanted) {
            return;
        }
        if self.sheets.history.is_empty() {
            self.sheets.history = vec![Line::grey(READING)];
        }
        if self.texts.reading {
            return;
        }
        match self
            .lanes
            .give(Job::ReadSaved(self.config.save_folder.clone()), now)
        {
            Ok(()) => self.texts.reading = true,
            // That the disk does not answer was said when it began.
            Err(error) => {
                debug!(%error, next = "read when the menu opens again", "saved text not read");
            }
        }
    }

    /// The answer of a reading: the lines of the side list. A list that is shorter now stops at its new last line.
    pub(super) fn saved_read(&mut self, read: Result<Option<Vec<Day>>, Error>, now: Instant) {
        self.texts.reading = false;
        self.sheets.history = match read {
            Ok(days) => lines(&self.config.save_folder, days.as_deref()),
            Err(error) => {
                self.failed(UNREADABLE, &error, now);
                vec![Line::grey(UNREADABLE)]
            }
        };
        let cursor = &self.sheets.cursor;
        let is_there = |act: &Act| {
            self.sheets
                .history
                .iter()
                .any(|line| line.act.as_ref() == Some(act))
        };
        let lit_is_gone = matches!(&cursor.lit, Some(act @ Act::Folder(_)) if !is_there(act));
        if let (Some(open), Some(Side::History)) = (self.sheets.menu, cursor.side) {
            let turned = turn(cursor.turned, 0, self.sizes(open, Side::History));
            self.sheets.cursor.turned = turned;
        }
        if lit_is_gone {
            self.sheets.cursor.lit = Some(Act::Side(Side::History));
        }
        self.pacing.changed = true;
        self.over.changed = true;
    }

    /// Opens a folder of the saved text in the Finder: that of a day, or the folder of all days. A drum that is open
    /// closes first, as on Escape: it would lie over the window of the Finder.
    pub(super) fn open_folder(&mut self, day: Option<String>, now: Instant) {
        self.close_drum(now);
        let folder = self.config.save_folder.clone();
        self.give(Job::OpenFolder { folder, day }, now);
    }

    /// The look through the saved text, in the first window alone and only while the history has a time: it is due
    /// when Draken has begun, and then one `history_check_secs` after each answer and after each refusal, never sooner.
    fn prune_when_due(&mut self, now: Instant) {
        let Some(older_than) = self.config.history_ttl.lasts() else {
            return;
        };
        if !self.settings.first || !self.opened {
            self.due.prune = None;
            return;
        }
        let every = self.config.history_check_secs;
        let wait = match self.texts.look {
            Look::UnderWay => return,
            Look::AtStart => Duration::ZERO,
            Look::Waits => every,
        };
        self.texts.look = Look::Waits;
        if *self.due.prune.get_or_insert(now + wait) > now {
            return;
        }
        let order = Prune {
            folder: self.config.save_folder.clone(),
            older_than,
            running: self.sessions(),
        };
        self.due.prune = match self.lanes.give(Job::PruneSaved(order), now) {
            Ok(()) => {
                self.texts.look = Look::UnderWay;
                None
            }
            Err(error) => {
                info!(%error, next = "looked through again later", "saved text not looked through");
                Some(now + every)
            }
        };
    }

    /// What came of a look: what was deleted is said, and what failed is said once for as long as it stays the same.
    /// The log has the counts. Neither has the name of a file.
    pub(super) fn saved_pruned(&mut self, pruned: Result<Pruned, Error>, now: Instant) {
        self.texts.look = Look::Waits;
        self.due.prune = Some(now + self.config.history_check_secs);
        let (deleted, trouble) = match pruned {
            Ok(pruned) => {
                info!(
                    deleted = pruned.deleted,
                    young = pruned.young,
                    running = pruned.running,
                    foreign = pruned.foreign,
                    failed = pruned.failed,
                    "saved text looked through"
                );
                (
                    pruned.said(self.config.history_ttl),
                    pruned.said_of_failed(),
                )
            }
            Err(error) => (
                None,
                Some(format!("The saved text is not looked through: {error}")),
            ),
        };
        let news = trouble.clone().filter(|_| trouble != self.texts.trouble);
        if let Some(trouble) = &news {
            warn!(
                what = trouble,
                next = "looked through again later",
                "saved text not deleted"
            );
        }
        self.texts.trouble = trouble;
        let said: Vec<String> = deleted.into_iter().chain(news).collect();
        if !said.is_empty() {
            self.say(said.join("; "), now);
        }
    }
}
