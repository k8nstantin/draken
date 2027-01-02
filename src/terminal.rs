//! One terminal: its program, what is on its screen, and how it looks and feels.

use std::time::{Duration, Instant};

use tracing::warn;
use uuid::Uuid;

use crate::config::Config;
use crate::decode::{Decode, Rules};
use crate::error::Error;
use crate::lanes::Ticket;
use crate::look::{Look, Print};
use crate::mood::{Mood, Moods};
use crate::outside::{Scroll, Select, Shell, Size};
use crate::phone::standing::Standing;
use crate::screen::{Edition, Modes, Screen};
use crate::scroll::moved_up;
use crate::units::{measure, share};

/// Whether the program of a terminal runs.
pub enum Life {
    /// It was ordered.
    Starting,
    /// It runs.
    Running(Box<dyn Shell>),
    /// It ended.
    Ended {
        /// What the operator is told.
        how: String,
        /// What it left on the screen and above it; none when it never started.
        left: Option<Box<dyn Shell>>,
    },
}

/// What came of sending bytes to a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    /// They are on their way.
    Yes,
    /// There is no program to take them.
    NoProgram,
    /// So much waits for it already that no more is taken.
    NotReading,
}

/// Whether an agent calls for the operator, who has not come to its terminal since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// None does.
    None,
    /// One does, and only its terminal shows it.
    Shown,
    /// One does, and the operator was told in another app.
    Told,
}

/// One terminal.
pub struct Terminal {
    /// Tells its shell from one that had its number before.
    pub ticket: Ticket,
    /// Names it for good, from when it opens to when it closes, whichever shell runs in it.
    pub session: Uuid,
    /// Tells its marks from other titles.
    pub token: String,
    /// Its program.
    pub life: Life,
    /// How it looks.
    pub look: Look,
    /// Its letters.
    pub print: Print,
    /// How its monster feels.
    pub moods: Moods,
    /// What it shows.
    pub screen: Screen,
    /// Its letters that have not settled.
    pub decode: Decode,
    /// The title its program gave it.
    pub title: Option<String>,
    /// The folder its shell stands in, while it waits for a command.
    pub folder: Option<String>,
    /// Whether an agent in it calls for the operator.
    pub call: Call,
    /// The question on its screen, looked at while a phone is in.
    pub standing: Standing,
    /// Since when it does, or did last.
    pub called: Instant,
    /// Whether the operator ever typed or pasted into it.
    pub used: bool,
    /// Whether the program may have changed the screen since it was copied.
    pub stale: bool,
    /// How often the screen has changed.
    changes: u64,
    size: Size,
    /// The columns and rows that a phone holds it at, while it is open there.
    pub held: Option<[usize; 2]>,
    /// The size its program was ordered with.
    ordered: Size,
    spare: Screen,
    rows: Vec<u64>,
    last_key: Option<Instant>,
    /// Bytes sent since anything came back.
    unread: usize,
    /// Where the cursor came from, and when.
    streak: Option<((usize, usize), Instant)>,
}

impl Terminal {
    /// A terminal whose program was just ordered.
    #[must_use]
    pub fn new(
        (session, ticket): (Uuid, Ticket),
        token: String,
        (look, print): (Look, Print),
        size: Size,
        now: Instant,
    ) -> Self {
        Self {
            ticket,
            session,
            token,
            life: Life::Starting,
            look,
            print,
            moods: Moods::new(now),
            screen: Screen::default(),
            decode: Decode::default(),
            title: None,
            folder: None,
            call: Call::None,
            standing: Standing::default(),
            called: now,
            used: false,
            stale: false,
            changes: 0,
            size,
            held: None,
            ordered: size,
            spare: Screen::default(),
            rows: Vec::new(),
            last_key: None,
            unread: 0,
            streak: None,
        }
    }

    /// Gives it the program it waited for, at the size the window has by now.
    pub fn begin(&mut self, mut shell: Box<dyn Shell>) {
        if self.ordered != self.size {
            shell.resize(self.size);
        }
        self.life = Life::Running(shell);
        self.stale = true;
    }

    /// Its program could not start; Return tries again.
    pub fn not_started(&mut self, error: &Error) {
        warn!(%error, next = "Return tries again", "shell not started");
        self.life = Life::Ended {
            how: format!("{error}. Return tries again."),
            left: None,
        };
    }

    /// Its program ended. What it left can still be read and saved.
    pub fn end(&mut self, how: String) {
        if let Some(shell) = self.shell() {
            shell.stop();
        }
        let left = match std::mem::replace(&mut self.life, Life::Starting) {
            Life::Running(shell) => Some(shell),
            Life::Ended { left, .. } => left,
            Life::Starting => None,
        };
        self.life = Life::Ended { how, left };
    }

    /// Its program, or what that left when it ended.
    pub fn shell(&mut self) -> Option<&mut Box<dyn Shell>> {
        match &mut self.life {
            Life::Running(shell) => Some(shell),
            Life::Ended { left, .. } => left.as_mut(),
            Life::Starting => None,
        }
    }

    /// What its program asked for; nothing any more once that has ended.
    #[must_use]
    pub fn modes(&self) -> Modes {
        match self.life {
            Life::Ended { .. } => Modes::default(),
            Life::Starting | Life::Running(_) => self.screen.modes,
        }
    }

    /// Which screen it shows now.
    #[must_use]
    pub const fn edition(&self) -> Edition {
        Edition {
            program: self.ticket,
            changes: self.changes,
        }
    }

    /// Its size.
    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Takes a size; while a phone holds it, that of the phone.
    pub fn resize(&mut self, size: Size) {
        let size = self.held.map_or(size, |[columns, rows]| Size {
            columns,
            rows,
            ..size
        });
        if self.size == size {
            return;
        }
        self.size = size;
        self.stale = true;
        if let Some(shell) = self.shell() {
            shell.resize(size);
        }
    }

    /// Sends bytes the operator typed or pasted.
    pub fn send(&mut self, bytes: Vec<u8>, most_waiting: usize, now: Instant) -> Sent {
        let count = bytes.len();
        let scrolled = self.screen.scrolled_back > 0;
        let unread = self.unread;
        let Some(shell) = self.shell() else {
            return Sent::NoProgram;
        };
        // One that answered has read what it was sent.
        let unread = if shell.take_output() { 0 } else { unread };
        let waiting = unread.saturating_add(count);
        if waiting > most_waiting {
            return Sent::NotReading;
        }
        if !shell.send(bytes) {
            return Sent::NoProgram;
        }
        shell.select(Select::Nothing);
        if scrolled {
            shell.scroll(Scroll::Bottom);
        }
        self.unread = waiting;
        self.last_key = Some(now);
        self.stale = true;
        self.moods.key(now);
        Sent::Yes
    }

    /// Goes to the newest line, where it was scrolled back.
    pub fn to_newest(&mut self) {
        if self.screen.scrolled_back > 0
            && let Some(shell) = self.shell()
        {
            shell.scroll(Scroll::Bottom);
            self.stale = true;
        }
    }

    /// Notes that its program wrote something.
    pub const fn heard(&mut self) {
        self.unread = 0;
        self.stale = true;
    }

    /// How long ago the last key was pressed in it.
    #[must_use]
    pub fn since_key(&self, now: Instant) -> Duration {
        self.last_key
            .map_or(Duration::MAX, |key| now.saturating_duration_since(key))
    }

    /// Copies the screen if it may have changed, and finds what is new on it. Answers which share of it is.
    pub fn refresh(&mut self, now: Instant, config: &Config) -> f32 {
        if !std::mem::take(&mut self.stale) {
            return 0.0;
        }
        let mut new = std::mem::take(&mut self.spare);
        let Some(shell) = self.shell() else {
            self.spare = new;
            return 0.0;
        };
        // Asked before the copy: what comes after it wakes the desk again.
        let heard = shell.take_output();
        shell.copy(&mut new);
        if heard {
            self.unread = 0;
        }
        if new == self.screen {
            self.spare = new;
            return 0.0;
        }
        self.changes += 1;
        let mut rows = Vec::with_capacity(new.rows);
        new.fingerprints(&mut rows);
        let resized = (new.columns, new.rows) != (self.screen.columns, self.screen.rows);
        let scrolled = new.scrolled_back != self.screen.scrolled_back;
        let up = if resized {
            None
        } else {
            moved_up(&self.rows, &rows)
        };
        let fresh = if resized && !self.rows.is_empty() {
            Vec::new()
        } else {
            self.fresh(&new, &rows, up)
        };
        let rules = Rules {
            lasts: config.decode_ms,
            most: config.decode_max_cells,
            allowed: !new.modes.full_screen
                && !scrolled
                && self.since_key(now) >= config.typing_quiet_ms,
        };
        let size = new.cells.len();
        self.decode.note(
            size,
            up.unwrap_or(size) * new.columns.max(1),
            &fresh,
            now,
            rules,
        );
        self.follow_cursor(&new, up.unwrap_or(0), now);
        self.rows = rows;
        self.spare = std::mem::replace(&mut self.screen, new);
        measure(fresh.len()) / measure(size.max(1))
    }

    /// Copies the screen when what its program asked of the keyboard may have changed, without waiting for a frame.
    pub fn refresh_modes(&mut self) {
        if self.stale
            && let Life::Running(shell) = &self.life
        {
            shell.copy(&mut self.spare);
            self.screen.modes = self.spare.modes;
        }
    }

    /// The places of the letters that were not there before, after the old rows moved up.
    fn fresh(&self, new: &Screen, rows: &[u64], up: Option<usize>) -> Vec<usize> {
        let mut fresh = Vec::new();
        let old: Vec<_> = self
            .screen
            .lines()
            .zip(&self.rows)
            .skip(up.unwrap_or(usize::MAX))
            .collect();
        for (row, (line, print)) in new.lines().zip(rows).enumerate() {
            let before = old.get(row);
            if before.is_some_and(|(_, old)| *old == print) {
                continue;
            }
            for (column, cell) in line.iter().enumerate() {
                let same = before
                    .and_then(|(line, _)| line.get(column))
                    .is_some_and(|old| old.char == cell.char);
                if !same && cell.char != ' ' {
                    fresh.push(row * new.columns + column);
                }
            }
        }
        fresh
    }

    fn follow_cursor(&mut self, new: &Screen, up: usize, now: Instant) {
        let (Some(old), Some(cursor)) = (self.screen.cursor, new.cursor) else {
            return;
        };
        let from = (old.column, old.row.saturating_sub(up));
        // A single step is typing, and leaves no streak.
        if from.0.abs_diff(cursor.column) + from.1.abs_diff(cursor.row) * 2 > 1 {
            self.streak = Some((from, now));
        }
    }

    /// Where the streak of the cursor starts and how far it has faded, while it lasts.
    #[must_use]
    pub fn streak(&self, now: Instant, lasts: Duration) -> Option<((usize, usize), f32)> {
        let (from, since) = self.streak?;
        let faded = share(now.saturating_duration_since(since), lasts);
        (faded < 1.0).then_some((from, faded))
    }

    /// Whether a fade, a flicker or a streak goes on in it.
    #[must_use]
    pub fn moves(&self, now: Instant, config: &Config) -> bool {
        let fade = config.glass_fade_ms;
        self.look.letters_level.moves(now, fade)
            || self.look.background_level.moves(now, fade)
            || self.decode.moves(now, config.decode_ms)
            || self.streak(now, config.streak_ms).is_some()
    }

    /// How its monster feels.
    #[must_use]
    pub fn mood(&self, now: Instant, config: &Config) -> Mood {
        self.moods.mood(now, config)
    }
}
