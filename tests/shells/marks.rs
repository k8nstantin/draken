//! The zsh part: the operator's own files, the monster's prompt, and the marks.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use draken::config::{Config, FALLBACK_SHELL, Places, Prompt};
use draken::engine;
use draken::log::Log;
use draken::mac::Mac;
use draken::mood::{Mood, Moods, Title, read_title};
use draken::outside::Outside;
use draken::prompt::{CELLS, MARK};

use super::stage::{Actor, Home, TOKEN, order};

#[test]
fn the_default_prompt_becomes_the_monsters() {
    let home = Home::new("default", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Monster);
    actor.wait_for("the prompt", |actor| actor.text().contains(">>>"));
    let row = actor
        .rows()
        .iter()
        .position(|row| row.contains(">>>"))
        .unwrap();
    assert!(
        row > 0 && actor.rows()[row - 1].is_empty(),
        "the row above belongs to the monster\n{}",
        actor.text()
    );
    let line = &actor.screen.lines().nth(row).unwrap().to_vec();
    let mark = line.iter().position(|cell| cell.char == MARK).unwrap();
    let start = line.iter().position(|cell| cell.char == '>').unwrap();
    assert_eq!(start - mark, CELLS);
    assert_eq!(
        actor.screen.cursor.unwrap().column,
        start + 4,
        "zsh counts the monster's cells as we do"
    );
    // A long line is where a wrong count shows: zsh draws it again when a letter in it goes.
    actor.type_text(&"x".repeat(100));
    actor.type_text("\u{1}y\u{5}\u{7f}");
    actor.wait_for("the long line", |actor| {
        // 99 letters are also there for a moment while the 100 still arrive, so the last one typed has to be there too.
        actor.text().contains('y') && actor.text().matches('x').count() == 99
    });
    assert!(actor.rows()[row].contains(">>> yxxx"), "{}", actor.text());
    actor.end();
}

#[test]
fn a_prompt_of_ones_own_stays_and_so_does_the_default_when_it_is_asked_for() {
    let home = Home::new("own", &[(".zshrc", "PROMPT='mine: '")]);
    let mut actor = Actor::zsh(&home, Prompt::Monster);
    actor.run("true", 0);
    assert!(
        actor.text().contains("mine: true") && !actor.text().contains(MARK),
        "{}",
        actor.text()
    );
    actor.end();
    let home = Home::new("mine", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    actor.run("true", 0);
    assert!(
        actor.text().contains("% true") && !actor.text().contains(MARK),
        "{}",
        actor.text()
    );
    actor.end();
}

#[test]
fn the_operators_own_files_are_loaded_in_their_order() {
    let names = [".zshenv", ".zprofile", ".zshrc", ".zlogin"];
    let files = names.map(|name| (name, format!("LOADED=\"$LOADED {name}\"\n")));
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(name, text)| (*name, text.as_str()))
        .collect();
    let home = Home::new("files", &files);
    let mut actor = Actor::zsh(&home, Prompt::Monster);
    actor.run(
        "echo \"[$LOADED ] ${ZDOTDIR-none} ${DRAKEN_USER_ZDOTDIR-none}\"",
        0,
    );
    assert!(
        actor
            .text()
            .contains("[ .zshenv .zprofile .zshrc .zlogin ] none none"),
        "{}",
        actor.text()
    );
    actor.end();
}

#[test]
fn commands_are_marked_with_how_they_ended() {
    let home = Home::new("codes", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Monster);
    actor.run("false", 1);
    actor.run("(exit 42)", 42);
    actor.run("true", 0);
    let runs = actor
        .titles
        .iter()
        .filter(|title| **title == format!("draken:{TOKEN}:run"))
        .count();
    assert_eq!(runs, 3);
    actor.end();
}

#[test]
fn a_real_zsh_learns_the_name_and_its_marks_move_the_monster() {
    // It bears the name of zsh, so that it is started as one, and gives the real one a home of this test.
    let shim = format!("#!/bin/sh\nHOME=${{0%/*}} exec {FALLBACK_SHELL} \"$@\"\n");
    let home = Home::new("name", &[("a-zsh", &shim)]);
    let program = home.0.join("a-zsh");
    let mode = <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755);
    fs::set_permissions(&program, mode).unwrap();
    let mac = Mac::new(Places::under(home.0.clone()), engine::start);
    mac.write_zsh_part().unwrap();
    let order = order(program.to_str().unwrap(), Prompt::Monster);
    let mut actor = Actor::with(mac.start_shell(&order, Arc::new(|| {})).unwrap());
    actor.run("echo \"in $TERM_PROGRAM.\"", 0);
    assert!(actor.text().contains("in Draken."), "{}", actor.text());
    actor.run("false", 1);
    let (now, config) = (Instant::now(), Config::default());
    let mut moods = Moods::new(now);
    let mut felt = Vec::new();
    for title in &actor.titles {
        if let Title::Mark(mark) = read_title(title, TOKEN, config.mark_max_bytes) {
            moods.hear(mark, now);
            felt.push(moods.mood(now, &config));
        }
    }
    let wanted = [
        Mood::Ready,
        Mood::Working,
        Mood::Done,
        Mood::Working,
        Mood::Failed,
    ];
    assert_eq!(felt, wanted, "{:?}", actor.titles);
    actor.end();
}

#[test]
fn an_agent_tells_from_a_process_that_has_no_terminal() {
    let home = Home::new("tell", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Monster);
    actor.run("echo \"device $DRAKEN_TTY.\"", 0);
    let text = actor.text();
    let device = text
        .lines()
        .find_map(|line| line.strip_prefix("device "))
        .unwrap()
        .trim_end_matches('.')
        .to_owned();
    assert!(device.starts_with("/dev/ttys"), "{device}");
    let status = Command::new(env!("CARGO_BIN_EXE_draken"))
        .args(["tell", "needs-you"])
        .env("DRAKEN_TOKEN", TOKEN)
        .env("DRAKEN_TTY", &device)
        .status()
        .unwrap();
    assert!(status.success());
    let mark = format!("draken:{TOKEN}:needs-you");
    actor.wait_for("the mark", |actor| actor.titles.last() == Some(&mark));
    actor.end();
}

#[test]
fn a_folder_is_told_before_each_prompt_whatever_its_name() {
    let home = Home::new("folders", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Monster);
    actor.run("true", 0);
    let top = fs::canonicalize(&home.0).unwrap();
    let told = |actor: &Actor| {
        let last = actor.titles.last().unwrap();
        let folder = last.strip_prefix(&format!("draken:{TOKEN}:at:"));
        folder.map(str::to_owned)
    };
    for name in ["my shop", "Käse; echo oops", "100% $HOME"] {
        fs::create_dir(home.0.join(name)).unwrap();
        actor.run(&format!("cd '{}/{name}'", top.display()), 0);
        let whole = format!("{}/{name}/", top.display());
        actor.wait_for("the folder", |actor| told(actor).as_ref() == Some(&whole));
    }
    // A name that could be read as something else is not told: the last mark is how the command ended.
    actor.run(
        &format!("mkdir $'{0}/a\nb'; cd $'{0}/a\nb'", top.display()),
        0,
    );
    actor.run("true", 0);
    assert_eq!(
        actor.titles.last().unwrap(),
        &format!("draken:{TOKEN}:end:0")
    );
    actor.end();
}

#[test]
fn a_shell_stands_where_it_was_ordered_or_in_drakens_own_folder() {
    let home = Home::new("stands", &[("where", "#!/bin/sh\npwd > \"$0.$1\"\npwd\n")]);
    let program = home.0.join("where");
    let mode = <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o755);
    fs::set_permissions(&program, mode).unwrap();
    let there = home.0.join("shöp of mine");
    fs::create_dir(&there).unwrap();
    let mac = Mac::new(Places::under(home.0.clone()), engine::start);
    let stands_in = |folder: &Path| {
        let mut order = order(program.to_str().unwrap(), Prompt::Mine);
        order.folder = Some(folder.to_owned());
        let shell = mac.start_shell(&order, Arc::new(|| {})).unwrap();
        let mut actor = Actor::with(shell);
        actor.wait_for("the folder", |actor| actor.text().contains('/'));
        let said = actor.text().replace('\n', "");
        actor.end();
        said
    };
    let whole = |folder: &Path| fs::canonicalize(folder).unwrap().display().to_string();
    assert_eq!(stands_in(&there), whole(&there));
    fs::remove_dir(&there).unwrap();
    let own = std::env::current_dir().unwrap();
    let book = home.0.join("draken.log");
    let log = Log::start(book.clone(), 1_000_000, 1_000);
    let kept = tracing::subscriber::set_default(log.subscriber());
    assert_eq!(stands_in(&there), whole(&own), "it is gone");
    drop(kept);
    assert!(log.finish(Duration::from_secs(10))); // constant: far above any write
    let said = fs::read_to_string(book).unwrap();
    assert!(said.contains("the folder for a shell is gone"), "{said}");
    assert!(!said.contains("shöp"), "{said}");
}
