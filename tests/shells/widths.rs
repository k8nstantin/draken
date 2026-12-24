//! A terminal that gets wider or narrower while its shell waits at the prompt, or while a program runs.

use std::thread::sleep;
use std::time::{Duration, Instant};

use draken::config::Prompt;
use draken::outside::Size;

use super::stage::{Actor, Home};

/// A folder with a long name makes a prompt of 29 letters: `a_folder_with_18_c      >>> `.
const FOLDER: &str = "a_folder_with_18_c";
/// Longer than zsh takes to draw its prompt again.
const DRAWN: Duration = Duration::from_millis(400);

fn size(columns: usize) -> Size {
    Size {
        columns,
        rows: 24,
        cell: [10, 20],
    }
}

/// Looks for so long, as the desk does while nothing else happens.
fn look_for(actor: &mut Actor, long: Duration) {
    let end = Instant::now() + long;
    while Instant::now() < end {
        actor.look();
        sleep(Duration::from_millis(10)); // real-time: another program draws // constant: short to a test
    }
}

/// A shell in the folder, this wide, that has said a word.
fn said(name: &str, prompt: Prompt, columns: usize) -> (Home, Actor) {
    let home = Home::new(name, &[]);
    let mut actor = Actor::zsh(&home, prompt);
    actor.run(&format!("mkdir {FOLDER}; cd {FOLDER}"), 0);
    actor.shell.resize(size(columns));
    look_for(&mut actor, DRAWN);
    actor.run("echo a-$((40+2))-b", 0);
    look_for(&mut actor, DRAWN);
    (home, actor)
}

/// How often a word is a whole line of what would be saved.
fn count(actor: &Actor, word: &str) -> usize {
    actor.saved().lines().filter(|line| *line == word).count()
}

#[test]
fn no_output_is_lost_when_the_width_changes_at_the_prompt() {
    let ways: [&[usize]; 7] = [
        &[12, 16],
        &[12, 16, 10, 12],
        &[14, 18, 13, 14],
        &[25, 40],
        &[40, 60],
        &[60, 40, 60],
        &[80, 9, 80],
    ];
    std::thread::scope(|all| {
        for prompt in [Prompt::Monster, Prompt::Mine] {
            for ways in ways {
                all.spawn(move || {
                    let name = format!("widths-{prompt:?}-{ways:?}").replace([' ', ','], "");
                    let (_home, mut actor) = said(&name, prompt, ways[0]);
                    for way in &ways[1..] {
                        actor.shell.resize(size(*way));
                        look_for(&mut actor, DRAWN);
                        assert_eq!(count(&actor, "a-42-b"), 1, "{name}\n{}", actor.saved());
                    }
                    let saved = actor.saved();
                    let after = saved.split("a-42-b\n").nth(1).unwrap();
                    assert_eq!(after.matches(FOLDER).count(), 1, "{name}\n{saved}");
                    actor.run("echo c-$((40+2))-d", 0);
                    assert_eq!(count(&actor, "c-42-d"), 1);
                });
            }
        }
    });
}

#[test]
fn half_a_command_is_still_there_after_it() {
    let (_home, mut actor) = said("widths-half", Prompt::Monster, 25);
    actor.type_text("echo the-half-of-a-long-command-$((40+2))");
    look_for(&mut actor, DRAWN);
    for columns in [40, 18, 90] {
        actor.shell.resize(size(columns));
        look_for(&mut actor, DRAWN);
    }
    assert_eq!(count(&actor, "a-42-b"), 1, "{}", actor.saved());
    actor.run("-end", 0);
    assert_eq!(count(&actor, "the-half-of-a-long-command-42-end"), 1);
}

#[test]
fn what_a_running_program_wrote_is_not_emptied() {
    let (_home, mut actor) = said("widths-runs", Prompt::Monster, 25);
    actor.type_text("printf 'wrapped-%s-line' $((40+2))-and-more-than-25-letters; cat\r");
    actor.wait_for("its text", |actor| {
        actor
            .saved()
            .contains("wrapped-42-and-more-than-25-letters-line")
    });
    for columns in [60, 12, 80] {
        actor.shell.resize(size(columns));
        look_for(&mut actor, DRAWN);
    }
    let saved = actor.saved();
    assert!(
        saved.contains("wrapped-42-and-more-than-25-letters-line"),
        "{saved}"
    );
    assert_eq!(count(&actor, "a-42-b"), 1);
}
