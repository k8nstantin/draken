//! The programs in the terminals: opening, hearing what they report, closing.

use std::path::PathBuf;
use std::time::Instant;

use tracing::{debug, info, warn};

use super::asking::Closes;
use super::moving::Began;
use super::standing::Kept;
use super::{Desk, Leaving, Order};
use crate::cluster::Cluster;
use crate::config::{MonsterChanges, NAME, Start};
use crate::kept::bytes;
use crate::lanes::Job;
use crate::look::{Level, Look, Print};
use crate::mood::{ASKS, Mark, Title, read_title};
use crate::outside::{Gone, Keeps, Shell, ShellEvent, ShellOrder, Size, ToldColours};
use crate::pace::Seen;
use crate::shape::OneOf;
use crate::stack::Number;
use crate::terminal::{Call, Life, Terminal};
use crate::turn::Drum;

/// The longest title that is kept. constant: more never fits the strip.
const TITLE: usize = 200;

/// What a new terminal takes over from the one it is made from.
pub(super) struct Like {
    look: Look,
    print: Print,
    folder: Option<String>,
}

impl Desk {
    /// Begins, once: when the settings, the window and the fonts are all there. The first window of Draken begins as the
    /// parameter `start` says, with the called drum or with a terminal; a further one with a terminal.
    pub(super) fn open_first(&mut self, now: Instant) {
        if !self.opened || !self.ready() || self.due.exit.is_some() {
            return;
        }
        match (self.among.began, self.config.start) {
            (Began::Yes, Start::Drum | Start::Terminal) => {}
            (Began::First, Start::Drum) => self.begin_with_drum(now),
            (Began::First, Start::Terminal) | (Began::Further, Start::Drum | Start::Terminal) => {
                self.open_terminal(now);
            }
        }
    }

    /// The number of a new terminal; says so when there is none left.
    pub(super) fn free_number(&mut self, now: Instant) -> Option<Number> {
        let free = self.among.numbers.free();
        if free.is_none() {
            self.say(format!("{} terminals are the most", Number::MAX), now);
        }
        free
    }

    /// What a new terminal takes over from the selected one.
    pub(super) fn like_current(&self) -> Option<Like> {
        let old = self.terminals.get(&self.current()?)?;
        Some(Like {
            look: old.look,
            print: old.print,
            folder: old.folder.clone(),
        })
    }

    /// Opens a terminal in front of the others. It takes everything over from the selected one.
    pub(super) fn open_terminal(&mut self, now: Instant) {
        let Some(number) = self.free_number(now) else {
            return;
        };
        let like = match self.like_current() {
            Some(like) => like,
            None => Like {
                look: self.first_look(),
                print: self.print(self.config.font_size),
                folder: None,
            },
        };
        let kept = Kept::new(Cluster::new(number));
        self.clusters.insert(number, kept);
        self.stack.bring(number);
        self.among.began = Began::Yes;
        self.open(number, like, now);
    }

    /// Opens a terminal that has its place already, and is selected.
    pub(super) fn open(&mut self, number: Number, like: Like, now: Instant) {
        let size = Size {
            columns: 0,
            rows: 0,
            cell: [0, 0],
        };
        let session = (self.ways.new_session)();
        let look = (like.look, like.print);
        let terminal = Terminal::new((session, 0), String::new(), look, size, now);
        self.terminals.insert(number, terminal);
        self.among.numbers.note(number, true);
        self.filled = false;
        self.arrange();
        self.fit();
        self.start_shell(number, like.folder, now);
        self.front_changed();
    }

    /// Orders a shell for a terminal, in a folder or where Draken was started.
    pub(super) fn start_shell(&mut self, number: Number, folder: Option<String>, now: Instant) {
        let ticket = self.among.numbers.ticket();
        let token = format!("{:016x}{:016x}", (self.ways.chance)(), (self.ways.chance)());
        let keeps = self.keeps();
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        let (like, size) = ((terminal.look, terminal.print), terminal.size());
        let names = (terminal.session, ticket);
        *terminal = Terminal::new(names, token.clone(), like, size, now);
        let order = ShellOrder {
            token,
            program: self.config.shell.clone(),
            lang: self.config.lang.clone(),
            prompt: self.config.prompt,
            folder: folder.map(PathBuf::from),
            size,
            scrollback_lines: self.config.scrollback_lines,
            keeps,
            events_max: self.config.events_max,
            told: ToldColours {
                palette: terminal.look.palette,
                letters: terminal.look.letters,
                background: terminal.look.background,
            },
        };
        if let Err(error) = self
            .lanes
            .give(Job::StartShell(ticket, Box::new(order)), now)
            && let Some(terminal) = self.terminals.get_mut(&number)
        {
            terminal.not_started(&error);
        }
    }

    /// How the first terminal of the window looks. It starts with letters that can be seen.
    fn first_look(&self) -> Look {
        let config = &self.config;
        Look {
            letters: config.letters,
            background: config.background,
            palette: config.palette,
            letters_level: Level::at(
                config.letters_opacity.max(config.letters_start_floor),
                config.letters_start_floor,
            ),
            background_level: Level::at(config.background_opacity, config.glass_opacity),
            monster: config.monster,
        }
    }

    pub(super) fn hear_shells(&mut self, now: Instant) {
        let drawn: Vec<Number> = self.drawn(now).iter().map(|place| place.number).collect();
        let pictured = self.pictured(&[], now);
        for number in self.numbers() {
            // One turn takes only so many, so that a program that floods does not keep the window waiting.
            for _ in 0..self.config.events_max {
                let event = self
                    .terminals
                    .get_mut(&number)
                    .and_then(Terminal::shell)
                    .and_then(|shell| shell.next_event());
                let Some(event) = event else { break };
                self.hear(number, event, now);
            }
            let is_lent = self.is_lent(number);
            let Some(terminal) = self.terminals.get_mut(&number) else {
                continue;
            };
            // Output that no frame waits for is left where it is: until it is asked for, it wakes nobody again.
            let (drawn, pictured) = (drawn.contains(&number), pictured.contains(&number));
            let is_awaited =
                (drawn && !self.pacing.changed) || (pictured && !self.over.changed) || is_lent;
            if terminal.stale && !is_awaited {
                continue;
            }
            if terminal.shell().is_some_and(|shell| shell.take_output()) {
                terminal.heard();
                self.pacing.changed |= drawn;
                self.over.changed |= pictured;
                if is_lent {
                    self.copy_lent(number, now);
                }
            }
        }
    }

    fn hear(&mut self, number: Number, event: ShellEvent, now: Instant) {
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        match event {
            ShellEvent::Title(text) => {
                match read_title(&text, &terminal.token, self.config.mark_max_bytes) {
                    Title::Mark(mark) => self.mark(number, mark, now),
                    Title::At(folder) => terminal.folder = Some(folder),
                    Title::Broken => debug!(number, "a title that looks like a mark was left out"),
                    Title::Text => {
                        let text = text
                            .chars()
                            .filter(|char| !char.is_control())
                            .take(TITLE)
                            .collect();
                        terminal.title = Some(text);
                        self.pacing.changed = true;
                    }
                }
            }
            ShellEvent::TitleGone => {
                terminal.title = None;
                self.pacing.changed = true;
            }
            ShellEvent::Copied(text) if text.len() <= self.config.paste_max_bytes => {
                self.give(Job::WriteClipboard(text), now);
            }
            ShellEvent::Copied(_) => self.say("Nothing copied: it is too large", now),
            ShellEvent::Bell => self.jolt(now),
            ShellEvent::Lost(count) => {
                warn!(
                    number,
                    count,
                    next = "a monster may show the wrong mood",
                    "events lost"
                );
            }
            ShellEvent::Gone(why) => self.old_lines_gone(number, &why, now),
            ShellEvent::Ended(code) => self.ended(number, code, now),
        }
    }

    /// How much old text each terminal keeps.
    pub(super) const fn keeps(&self) -> Keeps {
        Keeps {
            max_bytes: self.config.history_max_bytes.bytes(),
            free_min_bytes: self.config.disk_free_min_bytes,
        }
    }

    /// Says why the oldest lines of a terminal are gone.
    fn old_lines_gone(&mut self, number: Number, why: &Gone, now: Instant) {
        let keeps = self.keeps();
        let said = match why {
            Gone::Most => format!(
                "The oldest lines go now: more than {} are not kept",
                bytes(keeps.max_bytes)
            ),
            Gone::Disk => format!(
                "The oldest lines go now, so that {} of the disk stay free",
                bytes(keeps.free_min_bytes)
            ),
            Gone::Failed(cause) => format!("Old lines cannot be kept: {cause}"),
        };
        warn!(
            number,
            ?why,
            next = "the newest lines are kept",
            "old lines are gone"
        );
        self.say(said, now);
    }

    /// The bell: a jolt of the picture, never one on top of another.
    fn jolt(&mut self, now: Instant) {
        let lasts = self.config.glitch_ms;
        let over = self
            .jolt
            .is_none_or(|since| now.saturating_duration_since(since) >= lasts);
        if over && self.seen == Seen::InFront {
            self.jolt = Some(now);
            self.jolts = self.jolts.wrapping_add(1);
        }
    }

    fn mark(&mut self, number: Number, mark: Mark, now: Instant) {
        let is_selected = self.current() == Some(number);
        let shifts =
            mark == Mark::Run && self.config.monster_changes == MonsterChanges::EveryCommand;
        let roll = if shifts { (self.ways.chance)() } else { 0 };
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        if shifts {
            let (old, new) = (terminal.look.monster, another(terminal.look.monster, roll));
            terminal.look.monster = new;
            terminal.before = Some((old, now));
        }
        if let Mark::End(_) = mark {
            // The mark of the folder follows this one, if there is one to tell.
            terminal.folder = None;
        }
        let away = self.seen != Seen::InFront;
        terminal.moods.hear(mark, now);
        if mark != Mark::NeedsYou || terminal.call == Call::Told {
            return;
        }
        if terminal.call == Call::None {
            terminal.called = now;
        }
        if away {
            terminal.call = Call::Told;
            self.needs_operator(number, now);
        } else if !is_selected {
            terminal.call = Call::Shown;
        }
    }

    /// Calls the operator, who is in another app: the Dock icon bounces, and the Mac shows a notification.
    fn needs_operator(&mut self, number: Number, now: Instant) {
        info!(number, "an agent needs the operator");
        self.orders.push(Order::Attention);
        if self.config.notify {
            let text = format!("Terminal {number} {ASKS}.");
            self.give(
                Job::ShowNotice {
                    title: NAME.to_owned(),
                    text,
                },
                now,
            );
        }
    }

    fn ended(&mut self, number: Number, code: Option<i32>, now: Instant) {
        info!(number, code, "program ended");
        let Some(terminal) = self.terminals.get_mut(&number) else {
            return;
        };
        terminal.refresh(now, &self.config);
        let how = code.map_or_else(
            || "It was ended by a signal".to_owned(),
            |code| format!("It ended with {code}"),
        );
        terminal.end(format!("{how}. Return starts a new shell."));
        terminal.moods.hear(Mark::End(code.unwrap_or(1)), now);
        let ticket = terminal.ticket;
        self.pacing.changed = true;
        // The main one stays when it has splits, for they would go with it.
        let alone = self
            .clusters
            .get(&number)
            .is_none_or(|kept| kept.cluster.count() == 1);
        if code == Some(0) && alone {
            self.ask(Closes::One(ticket), now);
        }
    }

    /// Every terminal of the window.
    pub(super) fn numbers(&self) -> Vec<Number> {
        self.terminals.keys().copied().collect()
    }

    /// Closes a terminal, the main one with all its splits. The one that was here before comes up, when it is hidden;
    /// without one the window goes, and with the last terminal Draken ends. Under the called drum the window stays
    /// with nothing in it, and the drum stays open.
    pub(super) fn close(&mut self, number: Number, now: Instant) {
        let front = self.stack.front();
        self.let_go_of(number, now);
        let is_gone = self.stack.front() != front;
        let is_left = self.terminals.is_empty() || (is_gone && !self.has_next());
        if is_left && self.drum().is_some_and(Drum::is_called) {
            self.stay_with_drum(now);
        } else if self.terminals.is_empty() {
            self.quit(now);
        } else if is_left {
            self.orders.push(Order::PutAway);
        } else {
            self.arrange();
            self.fit();
            self.front_changed();
        }
    }

    pub(super) fn let_go_of(&mut self, number: Number, now: Instant) {
        for gone in self.leave(number) {
            self.among.numbers.note(gone, false);
            if let Some(terminal) = self.terminals.remove(&gone) {
                self.see_out(terminal.life, now);
            }
        }
    }

    fn see_out(&mut self, life: Life, now: Instant) {
        match life {
            Life::Running(shell)
            | Life::Ended {
                left: Some(shell), ..
            } => self.hang_up(shell, now),
            Life::Starting | Life::Ended { left: None, .. } => {}
        }
    }

    pub(super) fn hang_up(&mut self, mut shell: Box<dyn Shell>, now: Instant) {
        shell.stop();
        self.leaving.push(Leaving {
            shell,
            until: now + self.config.stop_secs,
        });
    }

    /// Tells the programs that asked for it whether Draken is the app in front.
    pub(super) fn tell_focus(&mut self, in_front: bool, now: Instant) {
        let bytes: &[u8] = if in_front { b"\x1b[I" } else { b"\x1b[O" };
        for terminal in self.terminals.values_mut() {
            terminal.refresh(now, &self.config);
            let wants = terminal.modes().wants_focus;
            if let Some(shell) = terminal.shell().filter(|_| wants)
                && !shell.send(bytes.to_vec())
            {
                debug!("focus not told: the program has ended");
            }
        }
    }
}

/// Any monster but this one.
fn another<T: OneOf + PartialEq + Copy>(current: T, roll: u64) -> T {
    let others: Vec<T> = T::ALL
        .iter()
        .map(|(_, one)| *one)
        .filter(|one| *one != current)
        .collect();
    let count = u64::try_from(others.len()).unwrap_or(u64::MAX);
    let place = roll
        .checked_rem(count)
        .and_then(|place| usize::try_from(place).ok());
    place
        .and_then(|place| others.get(place))
        .copied()
        .unwrap_or(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Kind;

    #[test]
    fn a_monster_never_turns_into_itself_and_can_become_every_other() {
        for (_, kind) in Kind::ALL {
            let turned: Vec<Kind> = (0..5).map(|roll| another(*kind, roll)).collect();
            assert!(!turned.contains(kind));
            assert!(
                Kind::ALL
                    .iter()
                    .all(|(_, other)| other == kind || turned.contains(other))
            );
        }
    }
}
