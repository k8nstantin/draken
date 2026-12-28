//! The threads that make the calls outside, so that the window never waits for one that hangs.
//!
//! Each lane does one job at a time, in order. A job that takes too long is told once, and its lane gets no more
//! work until it answers.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::error::Error;
use crate::history::{Day, Prune, Pruned};
use crate::outside::{Outside, SaveOrder, Shell, ShellOrder, Wake};

/// Tells one shell of a terminal from the next.
pub type Ticket = u64;

/// What Draken knows of the settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Known {
    /// Nothing yet: Draken just started.
    Nothing,
    /// The date it had when it was last read; none when there was no file.
    Date(Option<SystemTime>),
}

/// How long the jobs of the helpers may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Saving the text of a terminal.
    pub save: Duration,
    /// Everything else.
    pub usual: Duration,
}

/// Work for a helper.
pub enum Job {
    /// Read the settings file if it is not the known one; when nothing is known, the look file too.
    Settings {
        /// What is known of it.
        known: Known,
        /// The largest file.
        most_bytes: usize,
    },
    /// Keep what the keys changed.
    WriteLook(String),
    /// Open the settings file in an editor.
    OpenSettings,
    /// Put the zsh part in its place.
    WriteZshPart,
    /// Start a shell for this terminal.
    StartShell(Ticket, Box<ShellOrder>),
    /// Save the text of this terminal.
    Save(Ticket, SaveOrder),
    /// Read what the folder of the saved text holds; the folder is named as the settings name it.
    ReadSaved(String),
    /// Delete the saved text that is older than a time.
    PruneSaved(Prune),
    /// Open a folder of the saved text in the Finder: that of a day, or the folder of all days.
    OpenFolder {
        /// The folder of all days, as the settings name it.
        folder: String,
        /// The day, by the name of its folder.
        day: Option<String>,
    },
    /// Read the clipboard for this terminal.
    ReadClipboard(Ticket),
    /// Put text on the clipboard.
    WriteClipboard(String),
    /// Show a Mac notification.
    ShowNotice {
        /// Its title.
        title: String,
        /// What it says.
        text: String,
    },
}

/// The files a settings job read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    /// The date of the settings file.
    pub stamp: Option<SystemTime>,
    /// What it holds.
    pub settings: Option<String>,
    /// What the look file holds, when it was asked for.
    pub look: Option<String>,
}

/// What came of a job.
pub enum Answer {
    /// The settings file: `None` when it did not change.
    Settings(Result<Option<Files>, Error>),
    /// The look was written.
    LookWritten(Result<(), Error>),
    /// The settings file was opened.
    SettingsOpened(Result<(), Error>),
    /// The zsh part was written.
    ZshPartWritten(Result<(), Error>),
    /// The shell of a terminal.
    ShellStarted(Ticket, Result<Box<dyn Shell>, Error>),
    /// The text of a terminal was saved, and this is where.
    Saved(Ticket, Result<String, Error>),
    /// What the folder of the saved text holds; `None` when there is no such folder.
    SavedRead(Result<Option<Vec<Day>>, Error>),
    /// The saved text was looked through, and this came of it.
    SavedPruned(Result<Pruned, Error>),
    /// A folder of the saved text was opened.
    FolderOpened(Result<(), Error>),
    /// The clipboard for a terminal.
    ClipboardRead(Ticket, Result<Option<String>, Error>),
    /// Text was put on the clipboard.
    ClipboardWritten(Result<(), Error>),
    /// The notification was shown.
    NoticeShown(Result<(), Error>),
}

/// One of the four lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneName {
    /// Files and shells.
    Files,
    /// Saving, which may take long.
    Saving,
    /// The clipboard.
    Clipboard,
    /// Notifications.
    Notices,
}

impl LaneName {
    /// What the operator is told about it.
    const fn said(self) -> &'static str {
        match self {
            Self::Files => "the disk",
            Self::Saving => "the disk the text is saved on",
            Self::Clipboard => "the clipboard",
            Self::Notices => "the Mac's notification centre",
        }
    }

    const ALL: [Self; 4] = [Self::Files, Self::Saving, Self::Clipboard, Self::Notices];
}

struct Lane {
    name: LaneName,
    /// How long one of its jobs may take.
    limit: Duration,
    jobs: SyncSender<Job>,
    /// How many jobs have no answer yet.
    open: usize,
    /// Since when the first of them has been worked on.
    since: Option<Instant>,
    /// Whether it was said that it takes too long.
    late: bool,
}

/// The four lanes and their answers.
pub struct Lanes {
    lanes: [Lane; 4],
    answers: Receiver<(LaneName, Answer)>,
}

impl Job {
    const fn lane(&self) -> LaneName {
        match self {
            Self::Settings { .. }
            | Self::WriteLook(_)
            | Self::OpenSettings
            | Self::WriteZshPart
            | Self::OpenFolder { .. }
            | Self::StartShell(..) => LaneName::Files,
            // One at a time: no text is looked at while one is written.
            Self::Save(..) | Self::ReadSaved(_) | Self::PruneSaved(_) => LaneName::Saving,
            Self::ReadClipboard(_) | Self::WriteClipboard(_) => LaneName::Clipboard,
            Self::ShowNotice { .. } => LaneName::Notices,
        }
    }

    fn done(self, outside: &dyn Outside, wake: &Wake) -> Answer {
        match self {
            Self::Settings { known, most_bytes } => {
                Answer::Settings(read(outside, known, most_bytes))
            }
            Self::WriteLook(text) => Answer::LookWritten(outside.write_look(&text)),
            Self::OpenSettings => Answer::SettingsOpened(outside.open_settings()),
            Self::WriteZshPart => Answer::ZshPartWritten(outside.write_zsh_part()),
            Self::StartShell(ticket, order) => {
                Answer::ShellStarted(ticket, outside.start_shell(&order, Arc::clone(wake)))
            }
            Self::Save(ticket, order) => Answer::Saved(ticket, outside.save(&order)),
            Self::ReadSaved(folder) => Answer::SavedRead(outside.read_saved(&folder)),
            Self::PruneSaved(order) => Answer::SavedPruned(outside.prune_saved(&order)),
            Self::OpenFolder { folder, day } => {
                Answer::FolderOpened(outside.open_folder(&folder, day.as_deref()))
            }
            Self::ReadClipboard(ticket) => Answer::ClipboardRead(ticket, outside.read_clipboard()),
            Self::WriteClipboard(text) => Answer::ClipboardWritten(outside.write_clipboard(text)),
            Self::ShowNotice { title, text } => {
                Answer::NoticeShown(outside.show_notice(&title, &text))
            }
        }
    }
}

fn read(outside: &dyn Outside, known: Known, most_bytes: usize) -> Result<Option<Files>, Error> {
    let stamp = outside.settings_stamp()?;
    if known == Known::Date(stamp) {
        return Ok(None);
    }
    let settings = outside.read_settings(most_bytes)?;
    let look = if known == Known::Nothing {
        outside.read_look(most_bytes)?
    } else {
        None
    };
    Ok(Some(Files {
        stamp,
        settings,
        look,
    }))
}

/// One lane: job after job, until Draken ends.
fn work_through(
    jobs: Receiver<Job>,
    name: LaneName,
    outside: &dyn Outside,
    wake: &Wake,
    answers: &Sender<(LaneName, Answer)>,
) {
    for job in jobs {
        if answers.send((name, job.done(outside, wake))).is_err() {
            return;
        }
        wake();
    }
}

impl Lanes {
    /// Starts the lanes: each takes at most `queue` waiting jobs.
    #[must_use]
    pub fn start(outside: &Arc<dyn Outside>, wake: &Wake, queue: usize, limits: Limits) -> Self {
        // It holds no more than the open jobs, and those are limited.
        let (answers_in, answers): (Sender<_>, _) = channel(); // bounded-by: 4 x (queue + 1) open jobs
        let lanes = LaneName::ALL.map(|name| {
            let (jobs, work) = sync_channel::<Job>(queue);
            let (outside, wake, answers) =
                (Arc::clone(outside), Arc::clone(wake), answers_in.clone());
            thread::spawn(move || work_through(work, name, &*outside, &wake, &answers));
            Lane {
                name,
                limit: if name == LaneName::Saving {
                    limits.save
                } else {
                    limits.usual
                },
                jobs,
                open: 0,
                since: None,
                late: false,
            }
        });
        Self { lanes, answers }
    }

    fn lane(&mut self, name: LaneName) -> &mut Lane {
        let [files, saving, clipboard, notices] = &mut self.lanes;
        match name {
            LaneName::Files => files,
            LaneName::Saving => saving,
            LaneName::Clipboard => clipboard,
            LaneName::Notices => notices,
        }
    }

    /// Gives a job to its lane.
    ///
    /// # Errors
    /// When its queue is full, or the job before it has not answered in time.
    pub fn give(&mut self, job: Job, now: Instant) -> Result<(), Error> {
        let lane = self.lane(job.lane());
        let busy = Error::Busy {
            what: lane.name.said(),
        };
        if lane.late || lane.jobs.try_send(job).is_err() {
            return Err(busy);
        }
        lane.open += 1;
        lane.since.get_or_insert(now);
        Ok(())
    }

    /// The next answer, and whether it came after it was said that it takes too long.
    pub fn take(&mut self, now: Instant) -> Option<(Answer, bool)> {
        let (name, answer) = self.answers.try_recv().ok()?; // safe-because: no answer is the usual case
        Some((answer, self.took(name, now)))
    }

    /// The same, waiting for it: only for the end of Draken, when there is no window left to serve.
    ///
    /// # Errors
    /// When no answer came within the limit.
    pub fn take_within(&mut self, limit: Duration) -> Result<Answer, RecvTimeoutError> {
        let (name, answer) = self.answers.recv_timeout(limit)?;
        self.took(name, Instant::now());
        Ok(answer)
    }

    fn took(&mut self, name: LaneName, now: Instant) -> bool {
        let lane = self.lane(name);
        lane.open = lane.open.saturating_sub(1);
        lane.since = (lane.open > 0).then_some(now);
        std::mem::take(&mut lane.late)
    }

    /// The lanes that have just taken too long; each is named once.
    pub fn late(&mut self, now: Instant) -> Vec<(LaneName, Error)> {
        let over = |lane: &&mut Lane| {
            !lane.late
                && lane
                    .since
                    .is_some_and(|since| now.saturating_duration_since(since) >= lane.limit)
        };
        let late = self.lanes.iter_mut().filter(over);
        late.map(|lane| {
            lane.late = true;
            (
                lane.name,
                Error::Late {
                    what: lane.name.said(),
                },
            )
        })
        .collect()
    }

    /// When a job will have taken too long.
    #[must_use]
    pub fn late_at(&self) -> Option<Instant> {
        let waiting = self.lanes.iter().filter(|lane| !lane.late);
        waiting
            .filter_map(|lane| lane.since.map(|since| since + lane.limit))
            .min()
    }

    /// Whether every job was answered.
    #[must_use]
    pub fn idle(&self) -> bool {
        self.lanes.iter().all(|lane| lane.open == 0)
    }
}
