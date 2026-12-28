//! Several windows: what each has of its own, what they share, and how they open and close.

use std::time::Duration;

use draken::commands::Command;
use draken::config::{Effects, Kind};
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::outside::ShellEvent;
use draken::shape::OneOf;
use draken::sheet::Act;

use super::support::several::Several;

const SECOND: Duration = Duration::from_secs(1); // constant: longer than a change waits to be written

/// The colour and the monster of every terminal of a window.
fn themes(several: &mut Several, window: usize) -> Vec<(String, Kind)> {
    let desk = several.desk(window);
    let look = |number: u8| desk.terminal(number).map(|one| one.look);
    let looks = (1..=255).filter_map(look);
    looks
        .map(|look| (look.letters.code(), look.monster))
        .collect()
}

fn blue() -> (String, Kind) {
    ("#4fd8ff".to_owned(), Kind::Squid)
}

/// What is remembered of one parameter.
fn remembered(several: &mut Several, name: &str) -> Option<String> {
    several.pass(SECOND);
    let look = several.world.state.lock().unwrap().look.clone()?;
    let mut lines = look.lines().filter_map(|line| line.split_once(" = "));
    lines
        .find(|(other, _)| *other == name)
        .map(|(_, value)| value.to_owned())
}

#[test]
fn each_window_has_its_own_terminals_and_keys() {
    let mut several = Several::new("");
    several.press(Key::Char('a'), "a", Mods::NONE);
    several.cmd('n');
    assert_eq!(several.windows.order(), [2, 1], "the new one has the keys");
    several.press(Key::Char('b'), "b", Mods::NONE);
    several.cmd('d');
    several.press(Key::Char('c'), "c", Mods::NONE);
    several.cmd('t');
    assert_eq!(several.sent(), ["a", "b", "c", ""]);
    assert_eq!(several.desk(1).order(), [1]);
    assert_eq!(
        several.desk(2).order(),
        [4, 2],
        "no two have the same number"
    );
    assert!(several.desk(1).cluster().unwrap().count() == 1);
    // The window behind takes no key and draws nothing until its program prints.
    several.pass(SECOND);
    let frames = several.frames(1);
    several.press(Key::Char('d'), "d", Mods::NONE);
    several.pass(5 * SECOND);
    assert_eq!(several.frames(1), frames);
    assert_eq!(several.sent(), ["", "", "", "d"]);
    several.shell(0).lock().unwrap().output = true;
    several.pass(SECOND);
    assert!(several.frames(1) > frames, "its program printed something");
}

#[test]
fn the_next_window_comes_until_each_was_in_front() {
    let mut several = Several::new("");
    several.orders.clear();
    several.cmd('`');
    let to_front = |several: &Several| {
        let orders = several.orders.iter();
        orders.filter(|(_, order)| *order == Order::Front).count()
    };
    assert_eq!(to_front(&several), 0, "there is no other");
    several.cmd('n');
    several.cmd('n');
    assert_eq!(several.windows.order(), [3, 2, 1]);
    let mut fronts = Vec::new();
    for _ in 0..6 {
        several.cmd('`');
        fronts.push(several.front());
    }
    assert_eq!(fronts, [1, 2, 3, 1, 2, 3]);
    assert_eq!(to_front(&several), 6);
}

#[test]
fn windows_close_one_by_one_and_the_last_one_ends_draken() {
    let mut several = Several::new("windows_max = 3");
    several.cmd('n');
    several.cmd('n');
    several.cmd('n');
    assert_eq!(several.windows.order(), [3, 2, 1]);
    let notice = several.desk(3).notice().map(str::to_owned);
    assert_eq!(notice.as_deref(), Some("3 windows are the most"));
    let now = several.now;
    several.desk(2).close_front(now);
    several.settle();
    assert_eq!(several.windows.order(), [3, 1]);
    let stopped = |several: &Several| {
        let shells = 0..3;
        let stopped = shells.map(|index| several.shell(index).lock().unwrap().hung_up);
        stopped.collect::<Vec<bool>>()
    };
    assert_eq!(stopped(&several), [false, true, false]);
    several.cmd('n');
    assert_eq!(
        several.windows.order(),
        [2, 3, 1],
        "its number is free again"
    );
    several.cmd('w');
    several.cmd('w');
    assert!(!several.ended);
    several.cmd('w');
    assert!(several.ended);
}

#[test]
fn ending_draken_asks_once_for_all_windows() {
    let ways = [
        (Key::Return, true, 2),
        (Key::Char('n'), true, 0),
        (Key::Escape, false, 0),
    ];
    for (answer, ends, texts) in ways {
        let mut several = Several::new("");
        several.press(Key::Char('a'), "a", Mods::NONE);
        several.cmd('n');
        several.press(Key::Char('b'), "b", Mods::NONE);
        several.cmd('n');
        several.cmd('q');
        let question = several.desk(3).question();
        assert_eq!(
            question.as_deref(),
            Some("Save the text of all terminals before they close?")
        );
        assert_eq!(several.desk(1).question(), None);
        several.press(answer, "", Mods::NONE);
        assert_eq!(several.ended, ends);
        assert_eq!(several.world.state.lock().unwrap().saved.len(), texts);
    }
    let mut several = Several::new("");
    several.cmd('n');
    several.cmd('q');
    assert!(several.ended, "nothing was used");
}

#[test]
fn a_theme_stays_in_its_split_and_every_new_window_starts_blue() {
    let mut several = Several::new("");
    several.cmd('n');
    several.cmd('d');
    assert_eq!(themes(&mut several, 1), [blue()]);
    assert_eq!(themes(&mut several, 2), [blue(), blue()]);
    several.cmd('l');
    let green = ("#00ff41".to_owned(), Kind::Squid);
    assert_eq!(themes(&mut several, 2), [blue(), green.clone()]);
    assert_eq!(themes(&mut several, 1), [blue()]);
    assert_eq!(remembered(&mut several, "letters"), None);
    // A third window does not take it over from the second, but what the first remembers.
    several.cmd('n');
    assert_eq!(themes(&mut several, 3), [blue()]);
    several.keys_go_to(1);
    several.cmd('m');
    assert_eq!(
        remembered(&mut several, "monster").as_deref(),
        Some("\"fang\"")
    );
    several.cmd('n');
    let fang = ("#4fd8ff".to_owned(), Kind::Fang);
    assert_eq!(themes(&mut several, 4), std::slice::from_ref(&fang));
    assert_eq!(themes(&mut several, 1), [fang]);
    assert_eq!(themes(&mut several, 2), [blue(), green]);
    assert_eq!(themes(&mut several, 3), [blue()]);
}

#[test]
fn with_new_look_on_next_each_window_has_its_own_theme() {
    let mut several = Several::new("new_look = \"next\"");
    for _ in 2..=7 {
        several.cmd('n');
    }
    let wanted = [
        blue(),
        ("#00ff41".to_owned(), Kind::Slime),
        ("#ffb000".to_owned(), Kind::Shades),
        ("#ff4fa3".to_owned(), Kind::Dragon),
        ("#b9ff00".to_owned(), Kind::Skull),
        ("#4fd8ff".to_owned(), Kind::Fang),
        ("#00ff41".to_owned(), Kind::Squid),
    ];
    for (number, theme) in (1..).zip(wanted) {
        assert_eq!(themes(&mut several, number), [theme], "window {number}");
    }
    several.pass(SECOND);
    assert_eq!(several.world.state.lock().unwrap().look, None);
}

#[test]
fn what_is_remembered_holds_in_every_window() {
    let mut several = Several::new("");
    several.cmd('n');
    let glows = |several: &mut Several| [1, 2].map(|number| several.desk(number).config().glow);
    let start = glows(&mut several)[0];
    // A key in the second window changes that one alone.
    several.press(Key::Char('['), "[", Mods::CMD.with(Mods::SHIFT));
    let [one, two] = glows(&mut several);
    assert!(one == start && two < start, "{one} {two}");
    assert_eq!(remembered(&mut several, "glow"), None);
    // The panel remembers from every window, and it holds in all of them.
    several.cmd(',');
    // The panel is turned until the choice of the effects is in it, below the nine palettes.
    let clean = Act::Set("effects", "clean".into());
    for _ in 0..40 {
        let sheets = several.desk(2).sheets();
        let has = |sheet: &draken::sheet::Sheet| {
            sheet
                .pieces
                .iter()
                .any(|one| one.act.as_ref() == Some(&clean))
        };
        if sheets.last().is_some_and(has) {
            break;
        }
        several.wheel(-40.0);
    }
    several.choose(&clean);
    several.press(Key::Escape, "", Mods::NONE);
    let effects = [1, 2].map(|number| several.desk(number).config().effects);
    assert_eq!(effects, [Effects::Clean; 2]);
    let effects = remembered(&mut several, "effects");
    assert_eq!(effects.as_deref(), Some("\"clean\""));
    // So does a key in the first one, and the last change of either is what is written.
    several.keys_go_to(1);
    several.cmd('e');
    let effects = [1, 2].map(|number| several.desk(number).config().effects);
    assert!(effects[0] == effects[1] && effects[0] != Effects::Clean);
    let written = remembered(&mut several, "effects").unwrap();
    assert_eq!(written, format!("\"{}\"", effects[0].name()));
}

#[test]
fn the_window_with_the_lowest_terminal_is_the_one_whose_keys_are_remembered() {
    let mut several = Several::new("");
    several.cmd('n');
    several.cmd('n');
    let now = several.now;
    several.desk(1).close_front(now);
    several.settle();
    several.cmd('l');
    assert_eq!(
        remembered(&mut several, "letters"),
        None,
        "that was in the third"
    );
    several.keys_go_to(2);
    several.cmd('l');
    several.cmd('l');
    let amber = Some("\"#ffb000\"");
    assert_eq!(remembered(&mut several, "letters").as_deref(), amber);
    // Terminal 2 takes that with it to the other window.
    several.cmd('3');
    assert_eq!(several.desk(3).order(), [2]);
    several.keys_go_to(3);
    several.cmd('l');
    let green = remembered(&mut several, "letters");
    assert!(green.is_some() && green.as_deref() != amber);
}

#[test]
fn the_settings_file_is_read_by_the_window_with_the_keys_and_holds_in_all() {
    let mut several = Several::new("");
    several.cmd('n');
    several.cmd('n');
    several.world.edit("rain = 0.75\nletters = \"#ffb000\"");
    let looks = several.world.calls("read_settings");
    several.pass(5 * SECOND);
    for number in 1..=3 {
        assert_eq!(several.desk(number).config().rain, 0.75);
        assert_eq!(themes(&mut several, number)[0].0, "#ffb000");
    }
    assert_eq!(several.world.calls("read_settings"), looks + 1);
}

#[test]
fn an_agent_in_another_window_calls_with_its_number() {
    let mut several = Several::new("");
    several.cmd('n');
    several.cmd('t');
    several.keys_go_to(1);
    several.orders.clear();
    let token = |several: &Several| {
        let shell = several.shell(2);
        let puppet = shell.lock().unwrap();
        puppet.order.as_ref().unwrap().token.clone()
    };
    let title = ShellEvent::Title(format!("draken:{}:needs-you", token(&several)));
    several.shell(2).lock().unwrap().events.push_back(title);
    several.pass(SECOND);
    let notices = several.world.state.lock().unwrap().notices.clone();
    assert_eq!(notices.len(), 1);
    assert!(notices[0].contains("Terminal 3 needs you"), "{notices:?}");
    assert!(several.orders.contains(&(2, Order::Attention)));
}

#[test]
fn a_menu_opens_another_window_too() {
    let mut several = Several::new("");
    several.right_click([800.0, 14.0]);
    several.choose(&Act::Command(Command::NewWindow));
    assert_eq!(several.windows.order(), [2, 1]);
    assert!(several.desk(1).sheets().is_empty());
}

#[test]
fn when_the_mac_ends_draken_every_program_is_hung_up_on() {
    let mut several = Several::new("");
    several.cmd('n');
    several.cmd('d');
    several.windows.finish();
    for index in 0..3 {
        assert!(several.shell(index).lock().unwrap().hung_up, "{index}");
    }
}
