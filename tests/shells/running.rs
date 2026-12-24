//! What a real terminal must do, with the real engine.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use draken::config::Prompt;
use draken::error::Error;
use draken::outside::{Grain, Scroll, Select, ShellEvent, Size, Spot};
use draken::screen::Style;

use super::stage::{Actor, Home};

#[test]
fn a_new_size_reaches_the_program() {
    let home = Home::new("size", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    actor.run("stty size", 0);
    assert!(actor.text().contains("24 80"), "{}", actor.text());
    actor.shell.resize(Size {
        columns: 100,
        rows: 30,
        cell: [10, 20],
    });
    actor.run("stty size", 0);
    assert!(actor.text().contains("30 100"), "{}", actor.text());
    assert_eq!((actor.screen.columns, actor.screen.rows), (100, 30));
    actor.end();
}

#[test]
fn how_a_program_ended_is_told() {
    for (line, code) in [
        ("exit 3", Some(3)),
        ("exit 0", Some(0)),
        ("kill -9 $$", None),
    ] {
        let home = Home::new("ended", &[]);
        let mut actor = Actor::zsh(&home, Prompt::Mine);
        actor.run("true", 0);
        actor.type_text(&format!("{line}\r"));
        actor.wait_for("the end", |actor| {
            actor.others.contains(&ShellEvent::Ended(code))
        });
        actor.end();
    }
}

#[test]
fn a_program_that_ignores_the_hang_up_keeps_nobody_waiting() {
    let home = Home::new("stubborn", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    actor.run("true", 0);
    actor.type_text("trap '' HUP; echo ready; exec sleep 3\r");
    actor.wait_for("the program", |actor| actor.text().contains("\nready"));
    let start = Instant::now();
    actor.shell.stop();
    let stopped = actor.shell.stopped();
    let took = start.elapsed();
    assert!(
        !stopped && took < Duration::from_millis(500),
        "{stopped} {took:?}"
    );
    actor.wait_for("the end", |actor| actor.shell.stopped());
}

#[test]
fn a_program_that_is_not_there_is_named() {
    let home = Home::new("missing", &[]);
    let order = draken::outside::ShellOrder {
        token: String::new(),
        program: "/no/such/shell".to_owned(),
        lang: String::new(),
        prompt: Prompt::Mine,
        folder: None,
        size: Size {
            columns: 80,
            rows: 24,
            cell: [10, 20],
        },
        scrollback_lines: 10,
        keeps: super::stage::KEEPS,
        events_max: 16,
        told: draken::outside::ToldColours {
            palette: draken::theme::Palette::Classic,
            letters: draken::theme::Colour::WHITE,
            background: draken::theme::Colour::BLACK,
        },
    };
    let around = draken::outside::Surroundings {
        program: order.program.clone(),
        folder: home.0.clone(),
        old_lines: home.0.clone(),
        environment: Vec::new(),
    };
    let started = draken::engine::start(&order, &around, std::sync::Arc::new(|| {}));
    assert!(matches!(started, Err(Error::Program { program, .. }) if program == "/no/such/shell"));
}

#[test]
fn text_is_selected_and_scrolled_back_to() {
    let home = Home::new("select", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    actor.run("clear; echo one two-three", 0);
    let row = actor
        .rows()
        .iter()
        .position(|row| row == "one two-three")
        .unwrap();
    let spot = |column| Spot {
        column,
        row,
        right_half: false,
    };
    actor.shell.select(Select::From(spot(5), Grain::Letters));
    actor.shell.select(Select::To(Spot {
        right_half: true,
        ..spot(8)
    }));
    assert_eq!(actor.shell.selected().as_deref(), Some("wo-t"));
    actor.look();
    let marked = actor
        .screen
        .cells
        .iter()
        .filter(|cell| cell.style.has(Style::SELECTED))
        .count();
    assert_eq!(marked, 4);
    actor.shell.select(Select::From(spot(1), Grain::Rows));
    assert_eq!(actor.shell.selected().as_deref(), Some("one two-three\n"));
    actor.shell.select(Select::Nothing);
    assert_eq!(actor.shell.selected(), None);
    actor.run("seq 1 100", 0);
    actor.shell.scroll(Scroll::Lines(1_000));
    actor.look();
    assert!(actor.screen.scrolled_back > 50 && actor.screen.cursor.is_none());
    actor.shell.scroll(Scroll::Bottom);
    actor.shell.clear_scrollback();
    actor.shell.scroll(Scroll::Lines(1_000));
    actor.look();
    assert_eq!(
        actor.screen.scrolled_back, 0,
        "there is nothing to scroll back to"
    );
    actor.end();
}

#[test]
fn a_program_may_fill_the_clipboard_and_never_read_it() {
    let home = Home::new("clipboard", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    actor.run("printf '\\e]52;c;aGVsbG8=\\a'", 0);
    actor.wait_for("the copy", |actor| {
        actor
            .others
            .contains(&ShellEvent::Copied("hello".to_owned()))
    });
    // The answer would arrive as typed letters.
    actor.run(
        "printf '\\e]52;c;?\\a'; read -t 1 -k 1 answer; echo \"[$answer]\"",
        0,
    );
    assert!(actor.text().contains("\n[]"), "{}", actor.text());
    actor.end();
}

#[test]
fn a_program_that_asks_is_told_the_colours_and_the_size() {
    let home = Home::new("asks", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    let ask = |what: &str| {
        format!("printf '{what}'; IFS= read -rs -t 2 -d $'\\a' answer; echo \"[${{answer#?}}]\"")
    };
    actor.run(&ask("\\e]11;?\\a"), 0);
    assert!(
        actor.text().contains("[]11;rgb:0000/0000/0000]"),
        "{}",
        actor.text()
    );
    actor.run(&ask("\\e]10;?\\a"), 0);
    assert!(
        actor.text().contains("[]10;rgb:0000/ffff/4141]"),
        "{}",
        actor.text()
    );
    actor.end();
}

#[test]
fn a_flood_of_output_arrives_whole() {
    let home = Home::new("flood", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    // 10 MiB in lines that are counted; `tests/budgets` takes ten times as much at full speed.
    actor.run("seq -f %.0f 1 1500000 | head -c 10485760 | tee >(wc -l > lines); sleep 0.1; echo; cat lines", 0);
    let prompt = |rows: &[String]| rows.iter().rposition(|row| row.contains('%'));
    actor.wait_for("the next prompt", |actor| prompt(&actor.rows()).is_some());
    let rows = actor.rows();
    let end = prompt(&rows).unwrap();
    let count: usize = rows[end - 1].trim().parse().unwrap();
    let last = rows[..end - 1]
        .iter()
        .rev()
        .filter_map(|row| row.parse::<usize>().ok())
        .nth(1)
        .unwrap();
    assert!(
        last == count || last + 1 == count,
        "the last whole line is {last} of {count}\n{}",
        actor.text()
    );
    // None of them is lost, though far more came than stay in memory.
    actor.shell.scroll(Scroll::Lines(i32::MAX));
    let line = actor.rows().iter().position(|row| row == "1");
    assert_eq!(line, None);
    actor.wait_for("the first line", |actor| {
        actor.text().contains("\n1\n2\n3\n4\n")
    });
    actor.end();
}

#[test]
fn a_flood_wakes_the_desk_once_until_it_asks() {
    let home = Home::new("wakes", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    actor.run("true", 0);
    let before = actor.wakes.load(Ordering::Relaxed);
    actor.type_text("seq 1 20000; exit 0\r");
    // Nobody asks for output until the end; only what is reported wakes meanwhile.
    let (mut reported, mut ended) = (0, false);
    let limit = Instant::now() + Duration::from_secs(20); // constant: far above any shell's end
    while !ended && Instant::now() < limit {
        while let Some(event) = actor.shell.next_event() {
            reported += 1;
            ended |= matches!(event, ShellEvent::Ended(_));
        }
        std::thread::yield_now();
    }
    let wakes = actor.wakes.load(Ordering::Relaxed) - before;
    assert!(
        ended && wakes <= reported + 2,
        "{wakes} for {reported} reports"
    );
    assert!(actor.shell.take_output());
    actor.end();
}
