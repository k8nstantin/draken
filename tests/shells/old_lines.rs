//! Old lines go to the disk and come back, with a real shell and the real engine.

use std::fs;

use draken::config::Prompt;
use draken::outside::{Gone, Grain, Keeps, Scroll, Select, ShellEvent, Size, Spot};
use draken::theme::Ink;

use super::stage::{Actor, Home, KEEPS};

/// Numbered lines in colour; every tenth is longer than 80 columns.
fn numbered(actor: &mut Actor, from: usize, to: usize) {
    let line =
        "printf \"\\033[3%dm%07d\\033[0m the old line%s\\n\", 1 + n % 6, n, n % 10 ? \"\" : more";
    let more = "for (i = 0; i < 9; i++) more = more \" and more\"";
    let awk = format!("awk 'BEGIN {{ {more}; for (n = {from}; n < {to}; n++) {line} }}'");
    actor.run(&awk, 0);
}

/// The numbers at the beginning of lines.
fn numbers(text: &str) -> Vec<usize> {
    let number = |line: &str| line.get(..7)?.parse().ok();
    text.lines().filter_map(number).collect()
}

fn size(columns: usize) -> Size {
    Size {
        columns,
        rows: 24,
        cell: [10, 20],
    }
}

/// Scrolls to a place and waits until it is shown.
fn go(actor: &mut Actor, by: Scroll, what: &str, so: impl Fn(&Actor) -> bool) {
    actor.shell.scroll(by);
    actor.wait_for(what, so);
}

fn top(actor: &Actor) -> Option<usize> {
    numbers(&actor.text()).first().copied()
}

#[test]
fn every_line_is_there_by_scrolling_and_by_saving() {
    let home = Home::new("old-lines", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    numbered(&mut actor, 0, 200_000);
    actor.shell.resize(size(53));
    numbered(&mut actor, 200_000, 300_000);
    let saved = numbers(&actor.saved());
    assert_eq!(saved.len(), 300_000);
    assert!(saved.iter().enumerate().all(|(at, number)| at == *number));
    // By scrolling: over many blocks from the first line on, where the width changed, and into the lines in memory.
    go(
        &mut actor,
        Scroll::Lines(i32::MAX),
        "the first line",
        |actor| top(actor) == Some(0),
    );
    read_on(&mut actor, 0, 15_000);
    for from in [193_000, 285_000] {
        let held = actor.screen.held;
        let back = held - from;
        go(&mut actor, Scroll::To(back), "a line far away", |actor| {
            top(actor).is_some_and(|line| line.abs_diff(from) < 2_000)
        });
        let first = top(&actor).unwrap();
        read_on(&mut actor, first, (from + 15_000).min(300_000));
    }
    assert_eq!(actor.screen.scrolled_back, 0);
    actor.end();
}

/// Scrolls down from a line to another, and sees each line in its turn.
fn read_on(actor: &mut Actor, from: usize, to: usize) {
    let mut seen = from;
    while seen + 1 < to {
        let shown = numbers(&actor.text());
        let follow = shown.windows(2).all(|two| two[0] + 1 == two[1]);
        let (first, last) = (shown[0], shown[shown.len() - 1]);
        assert!(follow && first <= seen + 1, "{seen}\n{}", actor.text());
        seen = seen.max(last);
        if seen + 1 < to {
            let before = actor.text();
            go(actor, Scroll::Lines(-10), "the next lines", |actor| {
                actor.text() != before
            });
        }
    }
}

#[test]
fn what_is_looked_at_stays_while_output_goes_on() {
    let home = Home::new("stays", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    numbered(&mut actor, 0, 3_000);
    // In memory, and a little later on the disk: it stays the same.
    actor.shell.scroll(Scroll::Lines(500));
    actor.look();
    let before = actor.text();
    let first = top(&actor).unwrap();
    assert!((2_300..2_600).contains(&first), "{before}");
    numbered(&mut actor, 3_000, 30_000);
    actor.look();
    assert_eq!(actor.text(), before);
    assert!(actor.screen.scrolled_back > 27_000 && actor.screen.cursor.is_none());
    // Row by row from there, up and down again.
    for _ in 0..40 {
        actor.shell.scroll(Scroll::Lines(100));
        actor.look();
        actor.shell.scroll(Scroll::Lines(-100));
        actor.look();
    }
    actor.wait_for("the same lines", |actor| actor.text() == before);
    // The bar at its ends, and a line far away.
    let held = actor.screen.held;
    go(&mut actor, Scroll::To(held), "the first line", |actor| {
        actor.text().contains("0000000 the old line")
    });
    assert_eq!(actor.screen.scrolled_back, actor.screen.held);
    go(
        &mut actor,
        Scroll::To(held / 2),
        "a line far away",
        |actor| top(actor).is_some_and(|line| (10_000..20_000).contains(&line)),
    );
    go(&mut actor, Scroll::To(0), "the last line", |actor| {
        actor.text().contains("0029999") && actor.screen.scrolled_back == 0
    });
    assert!(actor.screen.cursor.is_some());
    actor.end();
}

#[test]
fn old_lines_keep_their_colours_and_are_selected_like_all_others() {
    let home = Home::new("colours", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    numbered(&mut actor, 0, 12_000);
    let held = actor.screen.held;
    go(&mut actor, Scroll::To(held - 100), "an old line", |actor| {
        top(actor).is_some_and(|line| line < 200)
    });
    let first = top(&actor).unwrap();
    let row = actor.rows().iter().position(|row| row.starts_with("00"));
    let row = row.unwrap();
    let cell = actor.screen.cells[row * actor.screen.columns];
    assert_eq!(cell.ink, Ink::Listed(u8::try_from(1 + first % 6).unwrap()));
    let spot = |row| Spot {
        column: 0,
        row,
        right_half: false,
    };
    actor.shell.select(Select::From(spot(row), Grain::Rows));
    let line = format!("{first:07} the old line");
    assert!(actor.shell.selected().unwrap().starts_with(&line));
    // It goes along while it scrolls into the next block.
    for _ in 0..30 {
        actor.shell.scroll(Scroll::Lines(-100));
        actor.look();
    }
    assert!(actor.shell.selected().unwrap().starts_with(&line));
    // It was 3,000 rows, and every tenth line takes two; those from the disk come a moment later.
    let on = first + (3_000 - row) * 10 / 11;
    actor.wait_for("the rows it was scrolled by", |actor| {
        top(actor).is_some_and(|line| line.abs_diff(on) <= 2)
    });
    actor.shell.select(Select::Nothing);
    assert_eq!(actor.shell.selected(), None);
    // Another width while it is looked at: the same line stays on top.
    let before = top(&actor).unwrap();
    actor.shell.resize(size(40));
    actor.look();
    assert_eq!(top(&actor).unwrap().abs_diff(before), 0);
    assert_eq!((actor.screen.columns, actor.screen.rows), (40, 24));
    actor.end();
}

#[test]
fn what_is_erased_is_erased_on_the_disk_too() {
    let home = Home::new("erased", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    for by_key in [true, false] {
        numbered(&mut actor, 0, 5_000);
        assert!(numbers(&actor.saved()).len() == 5_000);
        if by_key {
            actor.shell.clear_scrollback();
        } else {
            actor.run("printf '\\033[3J'", 0);
        }
        actor.wait_for("an empty scrollback", |actor| actor.screen.held == 0);
        let left = numbers(&actor.saved());
        assert!(left.len() < 24 && left.iter().all(|line| *line > 4_900));
        actor.run("printf '\\033[2J\\033[3J\\033[H'", 0);
    }
    numbered(&mut actor, 0, 4_000);
    assert_eq!(numbers(&actor.saved()).len(), 4_000);
    go(
        &mut actor,
        Scroll::Lines(i32::MAX),
        "the first line",
        |actor| top(actor) == Some(0),
    );
    actor.end();
}

#[test]
fn a_program_with_a_screen_of_its_own_leaves_the_old_lines_alone() {
    let home = Home::new("other-screen", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    numbered(&mut actor, 0, 5_000);
    actor.run("printf '\\033[?1049h in vim \\033[H'; sleep 0.2", 0);
    actor.shell.scroll(Scroll::Lines(100));
    actor.look();
    assert_eq!((actor.screen.scrolled_back, actor.screen.held), (0, 0));
    assert_eq!(numbers(&actor.saved()).len(), 5_000);
    actor.shell.resize(size(60));
    actor.run("printf '\\033[?1049l'", 0);
    assert_eq!(numbers(&actor.saved()).len(), 5_000);
    let held = actor.screen.held;
    assert!(held > 4_900, "{held}");
    actor.end();
}

#[test]
fn nobody_finds_the_old_lines_and_they_go_with_the_terminal() {
    let home = Home::new("nameless", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    let folder = home.0.join("old");
    actor.run("echo little", 0);
    assert!(!folder.exists(), "few lines have no file");
    numbered(&mut actor, 0, 5_000);
    actor.wait_for("the first old lines on the disk", |_| folder.exists());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    // Saving goes on when the terminal is gone.
    let text = actor.shell.text();
    actor.end();
    let mut saved = Vec::new();
    text.write(&mut saved).unwrap();
    assert_eq!(numbers(&String::from_utf8(saved).unwrap()).len(), 5_000);
}

#[test]
fn a_limit_or_a_disk_without_room_is_told_once_and_the_program_runs_on() {
    let small = Keeps {
        max_bytes: 200_000,
        ..KEEPS
    };
    let full = Keeps {
        free_min_bytes: 1 << 60,
        ..KEEPS
    };
    for (keeps, name) in [(small, "small"), (full, "full")] {
        let home = Home::new(name, &[]);
        let mut actor = Actor::zsh(&home, Prompt::Mine);
        actor.shell.keep(keeps);
        numbered(&mut actor, 0, 20_000);
        let told = |actor: &Actor| {
            let gone = actor.others.iter().filter_map(|event| match event {
                ShellEvent::Gone(why) => Some(why.clone()),
                ShellEvent::Title(_)
                | ShellEvent::TitleGone
                | ShellEvent::Copied(_)
                | ShellEvent::Bell
                | ShellEvent::Lost(_)
                | ShellEvent::Ended(_) => None,
            });
            gone.collect::<Vec<Gone>>()
        };
        actor.wait_for("the reason", |actor| !told(actor).is_empty());
        numbered(&mut actor, 20_000, 30_000);
        let told = told(&actor);
        assert_eq!(told.len(), 1, "{told:?}");
        let most = if name == "small" { 9_000 } else { 2_100 };
        actor.wait_for("the limit in force", |actor| actor.screen.held < most);
        let left = numbers(&actor.saved());
        assert!(left.windows(2).all(|two| two[0] + 1 == two[1]));
        assert_eq!(left.last(), Some(&29_999));
        if name == "small" {
            assert_eq!(told, [Gone::Most]);
            assert!((3_000..most).contains(&left.len()), "{}", left.len());
        } else {
            assert!(matches!(told[0], Gone::Failed(_)));
            assert!((900..most).contains(&left.len()), "{}", left.len());
        }
        // With nothing to keep the newest are still there.
        actor.shell.keep(Keeps {
            max_bytes: 0,
            ..KEEPS
        });
        numbered(&mut actor, 30_000, 32_000);
        actor.wait_for("nothing on the disk", |actor| actor.screen.held < 2_100);
        actor.end();
    }
}

#[test]
fn one_line_longer_than_the_screen_and_all_that_stays_is_no_trouble() {
    let home = Home::new("long", &[]);
    let mut actor = Actor::zsh(&home, Prompt::Mine);
    // Together with the one in the command. 400,000 letters are 5,000 rows without an end.
    actor.run(
        "head -c 400000 /dev/zero | tr '\\0' 'Q'; echo; echo after",
        0,
    );
    let whole = |text: &str| {
        let longest = text.lines().max_by_key(|line| line.len()).unwrap();
        assert_eq!(longest, "Q".repeat(400_000), "it is one line");
        text.matches('Q').count()
    };
    assert_eq!(whole(&actor.saved()), 400_001);
    std::thread::sleep(std::time::Duration::from_millis(1_500)); // real-time: until the keeper tidies up // constant: longer than that
    assert_eq!(whole(&actor.saved()), 400_001);
    go(
        &mut actor,
        Scroll::Lines(i32::MAX),
        "the first row",
        |actor| actor.screen.scrolled_back == actor.screen.held && actor.text().contains("QQQQ"),
    );
    actor.end();
}
