//! The name: where it is seen, and that the one before is gone.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use draken::mood::Mood;
use draken::outside::ShellEvent;
use draken::store::{CellSize, Cut, Fonts, Image, LetterKey, Pen, Text};
use draken::windows::title;

use super::support::table::{Blocks, Table};

/// Fonts that keep every letter they were asked for, each once, in the order they were asked.
struct Heard {
    blocks: Blocks,
    letters: Arc<Mutex<String>>,
}

impl Pen for Heard {
    fn cell(&mut self, cut: Cut) -> CellSize {
        self.blocks.cell(cut)
    }

    fn draw(&mut self, letter: &LetterKey) -> Option<Image> {
        if let Text::One(char) = letter.text {
            self.letters.lock().unwrap().push(char);
        }
        self.blocks.draw(letter)
    }
}

impl Fonts for Heard {
    fn names(&self) -> &[String] {
        self.blocks.names()
    }

    fn set(&mut self, name: &str, line_height: f32) {
        self.blocks.set(name, line_height);
    }

    fn another(&self) -> Box<dyn Fonts> {
        self.blocks.another()
    }
}

/// The letters a terminal without text needs, whose program gave it this title.
fn letters_with(given: Option<&str>) -> String {
    let mut table = Table::new("rain = 0.0");
    if let Some(given) = given {
        let event = ShellEvent::Title(given.to_owned());
        table.shell(0).lock().unwrap().events.push_back(event);
        table.settle();
    }
    let letters = Arc::new(Mutex::new(String::new()));
    let fonts = Heard {
        blocks: Blocks(vec!["Menlo".to_owned()]),
        letters: Arc::clone(&letters),
    };
    table.desk.take_fonts(Box::new(fonts), table.now);
    table.frame();
    letters.lock().unwrap().clone()
}

#[test]
fn the_first_window_bears_the_name_and_a_further_one_its_number_too() {
    assert_eq!(title(1), "Draken");
    assert_eq!(title(2), "Draken 2");
}

#[test]
fn a_terminal_without_a_title_shows_the_name() {
    let letters = letters_with(None);
    // Each letter is drawn once, and the word "terminal" stands before the name.
    assert!(letters.contains("terminal"), "{letters}");
    assert!(letters.contains('D') && letters.contains('k'), "{letters}");
    let letters = letters_with(Some("vim"));
    assert!(letters.contains('v') && !letters.contains('D'), "{letters}");
}

#[test]
fn a_text_is_saved_in_the_folder_of_that_name() {
    let mut table = Table::new("");
    table.show(0, &["one"]);
    table.settle();
    table.cmd('s');
    table.settle();
    let state = table.world.state.lock().unwrap();
    let folders: Vec<_> = state.saved.iter().map(|one| &one.folder).collect();
    assert_eq!(folders, ["~/draken"]);
}

/// The program had another name before. A window of that time may still be open, but its marks are not for this one.
#[test]
fn a_mark_of_the_name_before_is_a_title_like_any_other() {
    let mut table = Table::new("");
    let token = {
        let shell = table.shell(0);
        let puppet = shell.lock().unwrap();
        puppet.order.as_ref().unwrap().token.clone()
    };
    let old = format!("kterm:{token}:run");
    let event = ShellEvent::Title(old.clone());
    table.shell(0).lock().unwrap().events.push_back(event);
    table.settle();
    assert_eq!(table.desk.terminal(1).unwrap().title, Some(old));
    assert_eq!(table.mood(1), Mood::Ready);
    table.says(0, "run");
    assert_eq!(table.mood(1), Mood::Working, "a mark of its own is one");
}

/// Every file under a folder.
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_under(&path));
        } else {
            found.push(path);
        }
    }
    found
}

#[test]
fn the_name_before_is_only_in_the_test_of_it() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let before = ["k", "term"].concat();
    let mut files: Vec<_> = ["Cargo.toml", "Cargo.lock", "config.example.toml"]
        .map(|name| project.join(name))
        .to_vec();
    for folder in ["src", "tests", "macos"] {
        files.extend(files_under(&project.join(folder)));
    }
    assert!(files.len() > 100, "{} files", files.len());
    let mut found = Vec::new();
    for file in files {
        let name = file.strip_prefix(project).unwrap().display().to_string();
        assert!(!name.contains(&before), "{name}");
        let text = String::from_utf8_lossy(&fs::read(&file).unwrap()).to_lowercase();
        let lines = text.lines().filter(|line| line.contains(&before));
        found.extend(lines.map(|line| line.trim().to_owned()));
    }
    assert_eq!(
        found,
        [format!("let old = format!(\"{before}:{{token}}:run\");")]
    );
}
