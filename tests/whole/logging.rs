//! The log: what is in it, what never is, and how large it gets.

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use draken::keys::{Key, Mods};
use draken::log::Log;
use draken::outside::ShellEvent;

use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
const LIMIT: Duration = Duration::from_secs(10); // constant: far above any write

/// A log in a folder that is gone after the test.
pub struct Book {
    folder: PathBuf,
    pub log: Log,
}

impl Book {
    pub fn new(name: &str, most_bytes: usize) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-{}", std::process::id()));
        let log = Log::start(folder.join("draken.log"), most_bytes, 100_000);
        Self { folder, log }
    }

    pub fn read(&self) -> String {
        assert!(self.log.finish(LIMIT));
        fs::read_to_string(self.folder.join("draken.log")).unwrap()
    }
}

impl Drop for Book {
    fn drop(&mut self) {
        // A test that failed already is told by its own words, not by this.
        if let Err(error) = fs::remove_dir_all(&self.folder) {
            assert!(thread::panicking(), "{error}: {}", self.folder.display());
        }
    }
}

#[test]
fn nothing_the_operator_types_or_sees_is_in_the_log() {
    let book = Book::new("private", 1_000_000);
    let kept = tracing::subscriber::set_default(book.log.subscriber());
    let mut table = Table::new("letters = \"hunter2\"\nhunter2 = = 1");
    // Nothing of these settings is taken, so Draken begins with the called drum: Return on its front makes a terminal.
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    table.type_text("hunter2");
    table.world.state.lock().unwrap().clipboard = Some("hunter2".to_owned());
    table.cmd('v');
    table.settle();
    table.show(0, &["hunter2"]);
    table.pass(SECOND);
    {
        let shell = table.shell(0);
        let mut puppet = shell.lock().unwrap();
        puppet.selected = Some("hunter2".to_owned());
        for title in ["hunter2", "draken:hunter2:run"] {
            puppet.events.push_back(ShellEvent::Title(title.to_owned()));
        }
        puppet
            .events
            .push_back(ShellEvent::Copied("hunter2".to_owned()));
        puppet.events.push_back(ShellEvent::Lost(3));
        puppet.events.push_back(ShellEvent::Ended(Some(2)));
    }
    table.cmd('c');
    table.settle();
    table.shown.lock().unwrap().failing = 3;
    table.pass(SECOND * 10);
    drop(kept);
    let text = book.read();
    assert!(
        text.contains("program ended") && text.contains("config.toml is not TOML at line 2"),
        "{text}"
    );
    assert_eq!(
        text.matches("frame not shown").count(),
        3,
        "one line for each try that failed"
    );
    assert!(!text.contains("hunter2"), "{text}");
}

#[test]
fn an_idle_minute_says_nothing() {
    let book = Book::new("idle", 1_000_000);
    let kept = tracing::subscriber::set_default(book.log.subscriber());
    let mut table = Table::new("");
    table.pass(SECOND * 5);
    let before = book.read();
    table.pass(SECOND * 60);
    drop(kept);
    assert_eq!(book.read(), before);
    assert!(
        before.contains("parameter") && before.contains("fps_max"),
        "the values in force are in it once"
    );
}

#[test]
fn the_log_starts_again_before_it_is_too_large_and_keeps_one_old_file() {
    let book = Book::new("large", 10_000);
    let kept = tracing::subscriber::set_default(book.log.subscriber());
    for number in 0..1_000 {
        tracing::info!(target: "draken::test", number, "a line");
        tracing::info!(target: "a_library", "not ours");
    }
    drop(kept);
    let text = book.read();
    assert!(text.len() <= 10_000 && text.contains("number=999") && !text.contains("not ours"));
    let mut files: Vec<_> = fs::read_dir(&book.folder)
        .unwrap()
        .map(|file| file.unwrap())
        .collect();
    files.sort_by_key(fs::DirEntry::file_name);
    assert_eq!(files.len(), 2);
    assert!(
        files
            .iter()
            .all(|file| file.metadata().unwrap().len() <= 10_000)
    );
}
