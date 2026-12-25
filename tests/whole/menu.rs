//! The menu on the monster, with the mouse and with the keys.

use std::time::Duration;

use draken::commands::Command;
use draken::config::Kind;
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Writing};
use draken::parts::Side;
use draken::prompt::MARK;
use draken::shape::OneOf;
use draken::sheet::{Act, Reply, Shows};
use draken::theme::Colour;

use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// On the small monster of the only terminal: the 36 points beside the buttons of the Mac.
const SMALL: [f32; 2] = [100.0, 10.0];
/// On that of its only split, which has the last 36 points of the strip.
const SPLIT: [f32; 2] = [800.0, 10.0];

fn open(settings: &str) -> Table {
    let mut table = Table::new(settings);
    table.click(SMALL);
    assert_eq!(table.desk.sheets().len(), 1);
    table
}

fn is_open(table: &Table) -> bool {
    !table.desk.sheets().is_empty()
}

#[test]
fn it_opens_under_the_monster_at_the_prompt_and_under_the_small_one() {
    let mut table = Table::new("");
    // High enough that the menu has room below the monster.
    table.desk.resized([824.0, 640.0], 1.0, table.now);
    table.show(0, &["old", "", &format!("shop {MARK}     >>> ls")]);
    table.pass(SECOND / 10);
    for (at, wanted) in [
        ([12.0 + 50.0, 28.0 + 40.0], false),
        ([12.0 + 45.0, 28.0 + 50.0], false),
        ([12.0 + 51.0, 28.0 + 21.0], true),
        ([12.0 + 109.0, 28.0 + 59.0], true),
        ([12.0 + 111.0, 28.0 + 50.0], false),
    ] {
        // It stands on the row of its prompt and the one above it.
        let wanted = wanted || (at[1] < 28.0 + 60.0 && (62.0..122.0).contains(&at[0]));
        table.click(at);
        assert_eq!(is_open(&table), wanted, "{at:?}");
        if wanted {
            let [left, top, ..] = table.desk.sheets()[0].place;
            assert_eq!([left, top], [62.0, 88.0], "right under it");
            table.press(Key::Escape, "", Mods::NONE);
        }
    }
    table.click(SMALL);
    let [left, top, ..] = table.desk.sheets()[0].place;
    assert_eq!([left, top], [82.0, 28.0], "right under it");
    table.press(Key::Escape, "", Mods::NONE);
    table.split();
    table.click(SPLIT);
    let [left, top, wide, _] = table.desk.sheets()[0].place;
    assert_eq!((left + wide, top), (824.0, 28.0), "held inside the window");
}

#[test]
fn a_monster_of_another_split_selects_it_and_a_small_one_only_selects() {
    let mut table = Table::new("");
    table.split();
    table.show(0, &["", &format!("{MARK}     >>> ")]);
    table.pass(SECOND / 10);
    table.click([30.0, 70.0]);
    assert!(is_open(&table));
    assert_eq!(table.selected(), 1);
    table.press(Key::Escape, "", Mods::NONE);
    table.click(SPLIT);
    assert!(!is_open(&table), "that of the other one selects it");
    assert_eq!(table.selected(), 2);
    table.click(SPLIT);
    assert!(is_open(&table));
}

#[test]
fn every_line_does_once_what_its_key_does() {
    for (command, check) in [
        (
            Command::Split(Side::Right),
            (|table| table.row() == [1, 2]) as fn(&Table) -> bool,
        ),
        (Command::NewWindow, |table| {
            table.orders.ends_with(&[Order::NewWindow])
        }),
        (Command::NewTerminal, |table| table.desk.order() == [2, 1]),
        (Command::Save, |table| table.world.calls("save") == 1),
        (Command::FlipClickThrough, |table| {
            !table.desk.config().click_through
        }),
        (Command::Settings, |table| is_open(table)),
        (Command::Close, |table| table.desk.question().is_some()),
    ] {
        let mut table = Table::new("");
        table.type_text("x");
        assert!(!check(&table), "{command:?}");
        table.click(SMALL);
        table.choose(&Act::Command(command));
        table.settle();
        assert!(check(&table), "{command:?}");
        assert_eq!(table.sent(0), "x", "{command:?}");
    }
}

#[test]
fn colours_and_monsters_are_picked_while_it_stays_open() {
    let mut table = Table::new("");
    table.split();
    table.click(SPLIT);
    let green = Colour::hex(0x00_ff_41);
    table.choose(&Act::Letters(green));
    for (_, kind) in Kind::ALL {
        table.choose(&Act::Monster(*kind));
        assert_eq!(table.desk.terminal(2).unwrap().look.monster, *kind);
    }
    let sheets = table.desk.sheets();
    assert_eq!(sheets.len(), 1, "it stays open");
    let ground = &sheets[0].pieces[1].shows;
    assert_eq!(*ground, Shows::Frame(green), "it has the colour too");
    let look = |table: &Table, number| {
        let look = table.desk.terminal(number).unwrap().look;
        (look.letters, look.monster)
    };
    let blue = Colour::hex(0x4f_d8_ff);
    assert_eq!(look(&table, 2), (green, Kind::Slime));
    assert_eq!(
        look(&table, 1),
        (blue, Kind::Squid),
        "the other keeps its own"
    );
    table.pass(SECOND);
    let kept = |table: &Table| table.world.state.lock().unwrap().look.clone();
    assert_eq!(kept(&table), None, "only that of the first is remembered");
    table.press(Key::Escape, "", Mods::NONE);
    table.right_click([100.0, 100.0]);
    table.choose(&Act::Letters(green));
    table.choose(&Act::Monster(Kind::Slime));
    table.pass(SECOND);
    let kept = kept(&table).unwrap();
    assert!(kept.contains("letters = \"#00ff41\"") && kept.contains("monster = \"slime\""));
}

#[test]
fn the_arrows_and_return_go_through_the_lines() {
    let mut table = open("");
    // Without a selected text there are eleven lines to go through, and the third of them splits to the right.
    for _ in 0..15 {
        table.press(Key::Down, "", Mods::NONE);
    }
    table.press(Key::Up, "", Mods::NONE);
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(table.row(), [1, 2], "after going around once");
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "");
}

#[test]
fn the_line_under_the_mouse_lights_up() {
    let mut table = open("");
    let place = |table: &Table, command| {
        let sheets = table.desk.sheets();
        let mut pieces = sheets[0].pieces.iter();
        let act = Some(Act::Command(command));
        let piece = pieces.find(|piece| piece.act == act).unwrap();
        (piece.place, piece.shows.clone())
    };
    let ([left, top, ..], shows) = place(&table, Command::Save);
    assert!(matches!(shows, Shows::Fill(_, 0)));
    table.point([left + 5.0, top + 5.0]);
    assert!(matches!(
        place(&table, Command::Save).1,
        Shows::Fill(_, 255)
    ));
    assert!(matches!(
        place(&table, Command::Split(Side::Right)).1,
        Shows::Fill(_, 0)
    ));
}

#[test]
fn a_click_elsewhere_and_escape_only_close_it_and_no_key_is_lost() {
    let mut table = open("");
    table.click([200.0, 400.0]);
    assert!(!is_open(&table));
    table.click(SMALL);
    table.press(Key::Escape, "\u{1b}", Mods::NONE);
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "");
    table.click(SMALL);
    table.type_text("ls");
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "ls");
    table.click(SMALL);
    table.desk.text("é", table.now);
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "é");
    table.click(SMALL);
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.order(), [2, 1], "a Command key too");
    // That of the second terminal stands beside that of the first.
    table.click([SMALL[0] + 36.0, SMALL[1]]);
    table.press(Key::Return, "\r", Mods::NONE);
    assert_eq!(table.sent(1), "\r", "Return without a lit line");
}

#[test]
fn a_program_with_the_mouse_hears_nothing_of_it() {
    let mut table = Table::new("");
    {
        let shell = table.shell(0);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Moves, Writing::Sgr);
    }
    table.show(0, &["htop"]);
    table.pass(SECOND / 10);
    table.point([300.0, 300.0]);
    assert_ne!(table.sent(0), "", "it hears the mouse");
    table.click(SMALL);
    let [left, top, wide, high] = table.desk.sheets()[0].place;
    for step in 0..20 {
        let share = step as f32 / 20.0;
        table.point([left + wide * share, top + high * share]);
        table.desk.wheel(40.0, Mods::NONE, table.now);
    }
    table.click([left + 2.0, top + high - 2.0]);
    assert!(is_open(&table), "beside the lines nothing happens");
    table.click([left - 50.0, top + 100.0]);
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "");
}

#[test]
fn open_it_asks_for_no_frame_of_its_own() {
    let mut table = open("rain = 0.0\nmonster_moves = false\nidle_rain_secs = 0");
    table.pass(SECOND * 120);
    let frames = table.frames();
    table.pass(SECOND * 60);
    assert_eq!(table.frames(), frames);
    assert!(is_open(&table));
}

#[test]
fn a_question_is_answered_by_the_mouse_and_by_nothing_beside_it() {
    for (reply, saves, closes) in [
        (Reply::Yes, 1, true),
        (Reply::No, 0, true),
        (Reply::Stay, 0, false),
    ] {
        let mut table = Table::new("");
        table.cmd('t');
        table.settle();
        table.type_text("x");
        table.cmd('w');
        table.click([5.0, 500.0]);
        table.desk.wheel(100.0, Mods::NONE, table.now);
        assert!(table.desk.question().is_some(), "{reply:?}");
        table.choose(&Act::Answer(reply));
        table.settle();
        assert_eq!(table.world.calls("save"), saves, "{reply:?}");
        assert_eq!(table.desk.order().len(), if closes { 1 } else { 2 });
        assert!(!is_open(&table));
    }
}
