//! What the monster of a terminal feels, and the marks a shell or an agent sends to change it.

use std::time::Instant;

use crate::config::Config;
use crate::phone::card::{State, What};

/// What is said of a terminal whose agent asks for the operator.
pub const ASKS: &str = "needs you";

/// How the monster feels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    /// Waiting for a command.
    Ready,
    /// The operator types.
    Typing,
    /// A command runs.
    Working,
    /// A command ended well.
    Done,
    /// A command ended badly, and no key was pressed since.
    Failed,
    /// An agent asks for the operator.
    NeedsYou,
    /// Nothing happened for a while.
    Asleep,
}

/// What a shell or an agent says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A command begins.
    Run,
    /// The command ended with this code, or a prompt was shown.
    End(i32),
    /// An agent asks for the operator.
    NeedsYou,
    /// An agent works.
    Working,
    /// An agent finished well.
    Done,
    /// An agent failed.
    Failed,
    /// An agent waits for the next order.
    Ready,
}

/// How a mark begins. constant: `draken tell` and the zsh part write the same.
pub const MARK_START: &str = "draken:";

/// The variable in which a program finds the token its marks have to carry; the zsh part reads the same.
pub const MARK_VARIABLE: &str = "DRAKEN_TOKEN"; // not-a-secret: the name of the variable

/// The word for an agent that asks for the operator.
pub const NEEDS_YOU: &str = "needs-you";
/// The word for an agent at work.
pub const WORKING: &str = "working";
/// The word for an agent that finished well.
pub const DONE: &str = "done";

/// What an agent may tell, with the word for it.
pub const TOLD: [(&str, Mark); 5] = [
    (NEEDS_YOU, Mark::NeedsYou),
    (WORKING, Mark::Working),
    (DONE, Mark::Done),
    ("failed", Mark::Failed),
    ("ready", Mark::Ready),
];

/// What a window title turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// A mark of this terminal.
    Mark(Mark),
    /// The folder its shell stands in.
    At(String),
    /// It begins like a mark but is none: said in the log, never shown.
    Broken,
    /// A title.
    Text,
}

/// Tells a mark from a title. A mark carries the terminal's own token, so that no other text can be one by chance.
#[must_use]
pub fn read_title(title: &str, token: &str, most_bytes: usize) -> Title {
    let Some(rest) = title.strip_prefix(MARK_START) else {
        return Title::Text;
    };
    if title.len() > most_bytes || token.is_empty() {
        return Title::Broken;
    }
    let word = rest
        .strip_prefix(token)
        .and_then(|rest| rest.strip_prefix(':'));
    let Some(word) = word else {
        return Title::Broken;
    };
    if let Some(folder) = word.strip_prefix(AT) {
        return read_folder(folder).map_or(Title::Broken, Title::At);
    }
    read_word(word).map_or(Title::Broken, Title::Mark)
}

/// How the mark of a folder goes on after the token. constant: the zsh part writes the same.
const AT: &str = "at:";

/// The folder of a mark. The slash behind it proves that the mark came whole.
fn read_folder(text: &str) -> Option<String> {
    let folder = text.strip_suffix('/')?;
    let whole = folder.starts_with('/') && !folder.contains(char::is_control);
    whole.then(|| folder.to_owned())
}

fn read_word(word: &str) -> Option<Mark> {
    if word == "run" {
        return Some(Mark::Run);
    }
    if let Some(code) = word.strip_prefix("end:") {
        return code.parse().ok().map(Mark::End);
    }
    TOLD.iter()
        .find(|(name, _)| *name == word)
        .map(|(_, mark)| *mark)
}

/// What the marks have said so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    Nothing,
    Running,
    Good(Instant),
    Bad,
    Asking,
}

/// The mood of one terminal over time.
#[derive(Debug, Clone, Copy)]
pub struct Moods {
    said: Said,
    /// A command runs; an agent inside it may say something else in between.
    running: bool,
    /// An agent has said something since the last prompt.
    has_agent: bool,
    key: Option<Instant>,
    /// Since when nothing happened.
    quiet: Instant,
    /// Since when what was said is so.
    since: Instant,
}

impl Moods {
    /// A terminal that just opened.
    #[must_use]
    pub const fn new(now: Instant) -> Self {
        Self {
            said: Said::Nothing,
            running: false,
            has_agent: false,
            key: None,
            quiet: now,
            since: now,
        }
    }

    /// Hears a mark. Answers true when an agent has just begun to ask for the operator.
    pub fn hear(&mut self, mark: Mark, now: Instant) -> bool {
        let (asked, before) = (self.said == Said::Asking, self.state());
        self.quiet = now;
        self.said = match mark {
            Mark::Run | Mark::Working => Said::Running,
            Mark::NeedsYou => Said::Asking,
            Mark::Done => Said::Good(now),
            Mark::Failed => Said::Bad,
            Mark::Ready => Said::Nothing,
            // The first prompt also ends with a code, though no command ran before it.
            Mark::End(_) if !self.running => Said::Nothing,
            Mark::End(0) => Said::Good(now),
            Mark::End(_) => Said::Bad,
        };
        match mark {
            Mark::Run => self.running = true,
            Mark::End(_) => (self.running, self.has_agent) = (false, false),
            Mark::NeedsYou | Mark::Working | Mark::Done | Mark::Failed | Mark::Ready => {
                self.has_agent = true;
            }
        }
        self.changed_from(before, now);
        self.said == Said::Asking && !asked
    }

    /// The operator pressed a key in this terminal.
    pub fn key(&mut self, now: Instant) {
        let before = self.state();
        (self.key, self.quiet) = (Some(now), now);
        self.said = match self.said {
            Said::Bad => Said::Nothing,
            // Whoever asked has its answer; the program goes on.
            Said::Asking if self.running => Said::Running,
            Said::Asking => Said::Nothing,
            other @ (Said::Nothing | Said::Running | Said::Good(_)) => other,
        };
        self.changed_from(before, now);
    }

    fn changed_from(&mut self, before: State, now: Instant) {
        if self.state() != before {
            self.since = now;
        }
    }

    /// How the terminal stands for a phone. An agent that finished its turn is done as long as the command it runs in
    /// goes on; a shell whose command ended well is quiet.
    #[must_use]
    pub const fn state(&self) -> State {
        match self.said {
            Said::Asking => State::Asks,
            Said::Bad => State::Failed,
            Said::Running => State::Working,
            Said::Good(_) if self.running => State::Done,
            Said::Good(_) | Said::Nothing => State::Quiet,
        }
    }

    /// What stands in the terminal: an agent from its first mark until the shell shows a prompt again.
    #[must_use]
    pub const fn what(&self) -> What {
        match (self.has_agent, self.running) {
            (true, _) => What::Agent,
            (false, true) => What::Program,
            (false, false) => What::Shell,
        }
    }

    /// The answer of the operator did not reach who asked: it asks as before.
    pub fn asks_still(&mut self, now: Instant) {
        let before = self.state();
        self.said = Said::Asking;
        self.changed_from(before, now);
    }

    /// Since when it stands so.
    #[must_use]
    pub const fn since(&self) -> Instant {
        self.since
    }

    /// Whether an agent asks for the operator.
    #[must_use]
    pub fn is_asking(&self) -> bool {
        self.said == Said::Asking
    }

    /// The mood at a moment.
    #[must_use]
    pub fn mood(&self, now: Instant, config: &Config) -> Mood {
        let since = |then: Instant| now.saturating_duration_since(then);
        match self.said {
            Said::Asking => return Mood::NeedsYou,
            Said::Bad => return Mood::Failed,
            Said::Running => return Mood::Working,
            Said::Good(then) if since(then) < config.done_ms => return Mood::Done,
            Said::Good(_) | Said::Nothing => {}
        }
        if self.key.is_some_and(|key| since(key) < config.typing_ms) {
            Mood::Typing
        } else if since(self.quiet) >= config.asleep_secs {
            Mood::Asleep
        } else {
            Mood::Ready
        }
    }

    /// When the mood changes by itself, if it will.
    #[must_use]
    pub fn changes_at(&self, now: Instant, config: &Config) -> Option<Instant> {
        match self.mood(now, config) {
            Mood::NeedsYou | Mood::Failed | Mood::Working | Mood::Asleep => None,
            Mood::Done => match self.said {
                Said::Good(then) => then.checked_add(config.done_ms),
                Said::Nothing | Said::Running | Said::Bad | Said::Asking => None,
            },
            Mood::Typing => self.key.and_then(|key| key.checked_add(config.typing_ms)),
            Mood::Ready => self.quiet.checked_add(config.asleep_secs),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    // not-a-secret: the made-up token of these tests
    const TOKEN: &str = "a1b2";
    const ALL: [Mark; 8] = [
        Mark::Run,
        Mark::End(0),
        Mark::End(1),
        Mark::NeedsYou,
        Mark::Working,
        Mark::Done,
        Mark::Failed,
        Mark::Ready,
    ];

    fn title(text: &str) -> Title {
        read_title(text, TOKEN, 256)
    }

    #[test]
    fn a_mark_is_read_only_with_the_right_token() {
        assert_eq!(title("draken:a1b2:run"), Title::Mark(Mark::Run));
        assert_eq!(title("draken:a1b2:end:0"), Title::Mark(Mark::End(0)));
        assert_eq!(title("draken:a1b2:end:130"), Title::Mark(Mark::End(130)));
        assert_eq!(title("draken:a1b2:needs-you"), Title::Mark(Mark::NeedsYou));
        for broken in [
            "draken:zzzz:run",
            "draken:a1b2:",
            "draken:a1b2:end:",
            "draken:a1b2:end:x",
            "draken:run",
            "draken:a1b2run",
        ] {
            assert_eq!(title(broken), Title::Broken, "{broken}");
        }
        assert_eq!(title("vim draken:a1b2:run"), Title::Text);
        assert_eq!(read_title("draken::run", "", 256), Title::Broken);
        assert_eq!(read_title("draken:a1b2:run", TOKEN, 5), Title::Broken);
    }

    #[test]
    fn a_mark_cut_anywhere_is_never_another_mark() {
        let whole = "draken:a1b2:end:130";
        for cut in 0..whole.len() {
            let part = whole.get(..cut).unwrap();
            let read = title(part);
            let number_cut = ["draken:a1b2:end:1", "draken:a1b2:end:13"].contains(&part);
            assert!(number_cut || !matches!(read, Title::Mark(_)), "{cut}");
        }
    }

    #[test]
    fn a_folder_is_told_whole_or_not_at_all() {
        let at = |folder: &str| Title::At(folder.to_owned());
        assert_eq!(title("draken:a1b2:at://"), at("/"));
        assert_eq!(title("draken:a1b2:at:/tmp/"), at("/tmp"));
        assert_eq!(
            title("draken:a1b2:at:/tmp/my shöp; rm -rf ~/"),
            at("/tmp/my shöp; rm -rf ~")
        );
        for broken in [
            "draken:a1b2:at:",
            "draken:a1b2:at:/",
            "draken:a1b2:at:/tmp",
            "draken:a1b2:at:tmp/",
            "draken:a1b2:at:/a\u{1b}b/",
            "draken:a1b2:at:/a\nb/",
            "draken:zzzz:at:/tmp/",
        ] {
            assert_eq!(title(broken), Title::Broken, "{broken:?}");
        }
        let long = format!("draken:a1b2:at:/{}/", "x".repeat(300));
        assert_eq!(title(&long), Title::Broken, "longer than a mark may be");
    }

    /// What the second of two marks leads to.
    fn after_two(first: Mark, second: Mark) -> Mood {
        let ran = |mood| {
            if first == Mark::Run {
                mood
            } else {
                Mood::Ready
            }
        };
        match second {
            Mark::Run | Mark::Working => Mood::Working,
            Mark::NeedsYou => Mood::NeedsYou,
            Mark::Done => Mood::Done,
            Mark::Failed => Mood::Failed,
            Mark::Ready => Mood::Ready,
            Mark::End(0) => ran(Mood::Done),
            Mark::End(_) => ran(Mood::Failed),
        }
    }

    #[test]
    fn every_mark_after_every_mark() {
        let now = Instant::now();
        for (first, second) in ALL
            .iter()
            .flat_map(|first| ALL.map(|second| (*first, second)))
        {
            let mut moods = Moods::new(now);
            moods.hear(first, now);
            moods.hear(second, now);
            let mood = moods.mood(now, &Config::default());
            assert_eq!(mood, after_two(first, second), "{first:?} then {second:?}");
        }
    }

    #[test]
    fn a_key_ends_a_failure_and_answers_who_asked() {
        let config = Config::default();
        let now = Instant::now();
        let after_key = |marks: &[Mark]| {
            let mut moods = Moods::new(now);
            for mark in marks {
                moods.hear(*mark, now);
            }
            moods.key(now);
            moods.mood(now, &config)
        };
        assert_eq!(after_key(&[Mark::Run, Mark::End(1)]), Mood::Typing);
        assert_eq!(after_key(&[Mark::Run, Mark::NeedsYou]), Mood::Working);
        assert_eq!(after_key(&[Mark::NeedsYou]), Mood::Typing);
        assert_eq!(after_key(&[Mark::Run]), Mood::Working);
        assert_eq!(after_key(&[]), Mood::Typing);
    }

    #[test]
    fn joy_typing_and_waking_end_by_themselves() {
        let config = Config::default();
        let now = Instant::now();
        let mut moods = Moods::new(now);
        let at = |moods: &Moods, ms| moods.mood(now + Duration::from_millis(ms), &config);
        moods.hear(Mark::Run, now);
        moods.hear(Mark::End(0), now);
        assert_eq!(
            (at(&moods, 1_499), at(&moods, 1_500)),
            (Mood::Done, Mood::Ready)
        );
        assert_eq!(
            moods.changes_at(now, &config),
            Some(now + Duration::from_millis(1_500))
        );
        assert_eq!(
            (at(&moods, 59_999), at(&moods, 60_000)),
            (Mood::Ready, Mood::Asleep)
        );
        moods.hear(Mark::Ready, now);
        moods.key(now);
        assert_eq!(
            (at(&moods, 699), at(&moods, 700)),
            (Mood::Typing, Mood::Ready)
        );
        moods.hear(Mark::Run, now);
        assert_eq!(
            (at(&moods, 900_000), moods.changes_at(now, &config)),
            (Mood::Working, None)
        );
    }

    #[test]
    fn an_agent_is_there_from_its_first_mark_to_the_next_prompt() {
        let now = Instant::now();
        let mut moods = Moods::new(now);
        let mut after = |mark| {
            moods.hear(mark, now);
            moods.what()
        };
        assert_eq!(after(Mark::End(0)), What::Shell);
        assert_eq!(after(Mark::Run), What::Program);
        for mark in [Mark::Ready, Mark::Working, Mark::NeedsYou, Mark::Done] {
            assert_eq!(after(mark), What::Agent, "{mark:?}");
        }
        assert_eq!(after(Mark::End(1)), What::Shell);
    }

    #[test]
    fn only_the_first_call_for_the_operator_counts_until_it_is_answered() {
        let now = Instant::now();
        let mut moods = Moods::new(now);
        assert!(moods.hear(Mark::NeedsYou, now));
        assert!(!moods.hear(Mark::NeedsYou, now));
        moods.key(now);
        assert!(moods.hear(Mark::NeedsYou, now));
    }
}
