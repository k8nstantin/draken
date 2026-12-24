//! A real shell, and a home folder that is gone after the test.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use draken::config::{FALLBACK_SHELL, Prompt};
use draken::engine;
use draken::outside::{Keeps, Shell, ShellEvent, ShellOrder, Size, Surroundings, ToldColours};
use draken::prompt::ZSH_PART;
use draken::screen::Screen;
use draken::theme::{Colour, Palette};

/// A folder of its own under the target folder.
pub struct Home(pub PathBuf);

impl Home {
    pub fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("zsh")).unwrap();
        fs::write(folder.join("zsh/.zshenv"), ZSH_PART).unwrap();
        for (name, text) in files {
            fs::write(folder.join(name), text).unwrap();
        }
        Self(folder)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        // A shell that was hung up may write its last file here a moment later.
        let limit = Instant::now() + Duration::from_secs(5); // constant: far above any shell's end
        while let Err(error) = fs::remove_dir_all(&self.0) {
            if Instant::now() > limit {
                assert!(thread::panicking(), "{error}: {}", self.0.display());
                return;
            }
            thread::sleep(Duration::from_millis(5)); // real-time: another program's end // constant: short to a test
        }
    }
}

/// What these tests keep on the disk.
pub const KEEPS: Keeps = Keeps {
    max_bytes: 1 << 30,
    free_min_bytes: 1 << 30,
};

/// A real shell on a stage.
pub struct Actor {
    pub shell: Box<dyn Shell>,
    pub screen: Screen,
    /// Every title it gave.
    pub titles: Vec<String>,
    pub others: Vec<ShellEvent>,
    /// How often it woke whoever listens.
    pub wakes: Arc<AtomicUsize>,
    woken: Receiver<()>,
}

pub const TOKEN: &str = "0123abcd"; // not-a-secret: made up for these tests

/// What is ordered for each shell of these tests.
pub fn order(program: &str, prompt: Prompt) -> ShellOrder {
    ShellOrder {
        token: TOKEN.to_owned(),
        program: program.to_owned(),
        lang: "en_US.UTF-8".to_owned(),
        prompt,
        folder: None,
        size: Size {
            columns: 80,
            rows: 24,
            cell: [10, 20],
        },
        scrollback_lines: 1_000,
        keeps: KEEPS,
        events_max: 256,
        told: ToldColours {
            palette: Palette::Matrix,
            letters: Colour::hex(0x00_ff_41),
            background: Colour::BLACK,
        },
    }
}

impl Actor {
    pub fn zsh(home: &Home, prompt: Prompt) -> Self {
        Self::start(home, FALLBACK_SHELL, prompt)
    }

    pub fn start(home: &Home, program: &str, prompt: Prompt) -> Self {
        let (wake, woken) = sync_channel(1);
        let order = order(program, prompt);
        let own = home.0.display().to_string();
        let prompt = if prompt == Prompt::Monster {
            "monster"
        } else {
            "mine"
        };
        let environment = [
            ("HOME", own.as_str()),
            ("ZDOTDIR", &format!("{own}/zsh")),
            ("TERM", "xterm-256color"),
            ("TERM_PROGRAM", "Draken"),
            ("LANG", "en_US.UTF-8"),
            ("DRAKEN_TOKEN", TOKEN),
            ("DRAKEN_PROMPT", prompt),
            ("DRAKEN_USER_ZDOTDIR", ""),
        ];
        let around = Surroundings {
            program: program.to_owned(),
            folder: home.0.clone(),
            old_lines: home.0.join("old"),
            environment: environment
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .to_vec(),
        };
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let wake = Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            // A wake while one waits already, or after the test, is not needed.
            if wake.try_send(()).is_err() {}
        });
        let shell = engine::start(&order, &around, wake).unwrap();
        let mut actor = Self::with(shell);
        (actor.wakes, actor.woken) = (wakes, woken);
        actor
    }

    /// With a shell that was started already, and wakes nobody.
    pub fn with(shell: Box<dyn Shell>) -> Self {
        Self {
            shell,
            screen: Screen::default(),
            titles: Vec::new(),
            others: Vec::new(),
            wakes: Arc::default(),
            woken: sync_channel(1).1,
        }
    }

    pub fn look(&mut self) {
        self.shell.take_output();
        while let Some(event) = self.shell.next_event() {
            if let ShellEvent::Title(title) = event {
                self.titles.push(title);
            } else {
                self.others.push(event);
            }
        }
        // After the events: what was printed before a mark is on the screen when the mark is known.
        self.shell.copy(&mut self.screen);
    }

    /// Looks again and again until this is so.
    pub fn wait_for(&mut self, what: &str, so: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(60); // constant: far above 10 MiB of output on a busy Mac
        while Instant::now() < end {
            self.look();
            if so(self) {
                return;
            }
            // Nothing new inside this time is no fault: it looks again.
            if self.woken.recv_timeout(Duration::from_millis(20)).is_err() {}
        }
        panic!(
            "{what} never came; {:?} {:?}\n{}",
            self.titles,
            self.others,
            self.text()
        );
    }

    /// Types a line and waits until its command has ended with this code.
    pub fn run(&mut self, line: &str, code: i32) {
        let ends = |actor: &Self| {
            actor
                .titles
                .iter()
                .filter(|title| title.contains(":end:"))
                .count()
        };
        self.wait_for("the prompt", |actor| ends(actor) > 0);
        let before = ends(self);
        self.type_text(&format!("{line}\r"));
        self.wait_for(line, |actor| ends(actor) > before);
        let last = self.titles.iter().rfind(|title| title.contains(":end:"));
        assert_eq!(
            last.unwrap(),
            &format!("draken:{TOKEN}:end:{code}"),
            "{line}\n{}",
            self.text()
        );
    }

    /// Everything it holds, as it would be saved.
    pub fn saved(&self) -> String {
        let mut text = Vec::new();
        self.shell.text().write(&mut text).unwrap();
        String::from_utf8(text).unwrap()
    }

    pub fn type_text(&mut self, text: &str) {
        assert!(self.shell.send(text.as_bytes().to_vec()));
    }

    pub fn rows(&self) -> Vec<String> {
        self.screen
            .lines()
            .map(|line| {
                line.iter()
                    .map(|cell| cell.char)
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }

    pub fn text(&self) -> String {
        self.rows().join("\n").trim_end().to_owned()
    }

    /// Hangs up and waits until nothing of it is left.
    pub fn end(mut self) {
        self.shell.stop();
        self.wait_for("the end", |actor| actor.shell.stopped());
    }
}

impl Drop for Actor {
    /// Also when a test fails nothing goes on that could make its folder again.
    fn drop(&mut self) {
        self.shell.stop();
        let limit = Instant::now() + Duration::from_secs(5); // constant: far above any shell's end
        while !self.shell.stopped() && Instant::now() < limit {
            thread::sleep(Duration::from_millis(5)); // real-time: another program's end // constant: short to a test
        }
    }
}
