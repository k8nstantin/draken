//! The menu, with the mouse and with the keys.

use std::time::Duration;

use draken::cluster::Toward;
use draken::commands::Command;
use draken::config::{Kind, Tab};
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Writing};
use draken::shape::OneOf;
use draken::sheet::{Act, Reply, Shows};
use draken::theme::Colour;

use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// Somewhere in the only terminal, where the menu opens.
const SPOT: [f32; 2] = [400.0, 20.0];
const UP: Command = Command::Split(Toward::Up);

fn open(settings: &str) -> Table {
    let mut table = Table::new(settings);
    table.right_click(SPOT);
    assert_eq!(table.desk.sheets().len(), 1);
    table
}

fn is_open(table: &Table) -> bool {
    !table.desk.sheets().is_empty()
}

#[test]
fn every_line_does_once_what_its_key_does() {
    for (command, check) in [
        (UP, (|table| table.seen() == [1, 2]) as fn(&Table) -> bool),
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
        table.right_click(SPOT);
        table.choose(&Act::Command(command));
        table.settle();
        assert!(check(&table), "{command:?}");
        assert_eq!(table.sent(0), "x", "{command:?}");
    }
}

#[test]
fn a_colour_is_picked_while_it_stays_open_and_the_monster_in_the_panel() {
    let mut table = Table::new("");
    table.desk.resized([824.0, 2_000.0], 1.0, table.now);
    table.split();
    table.right_click([924.0, 30.0]);
    let green = Colour::hex(0x00_ff_41);
    table.choose(&Act::Letters(green));
    let sheets = table.desk.sheets();
    assert_eq!(sheets.len(), 1, "it stays open");
    let ground = &sheets[0].pieces[1].shows;
    assert_eq!(*ground, Shows::Frame(green), "it has the colour too");
    table.press(Key::Escape, "", Mods::NONE);
    table.cmd(',');
    table.choose(&Act::Tab(Tab::Monster));
    let look = |table: &Table, number| {
        let look = table.desk.terminal(number).unwrap().look;
        (look.letters, look.monster)
    };
    let blue = Colour::hex(0x4f_d8_ff);
    for (name, kind) in Kind::ALL {
        let act = Act::Set("monster", (*name).into());
        table.choose(&act);
        assert_eq!(look(&table, 2), (green, *kind));
        assert_eq!(
            look(&table, 1),
            (blue, Kind::Squid),
            "that one keeps its own"
        );
        // The panel marks the one it has now, and no other.
        let sheets = table.desk.sheets();
        let faces = sheets[0].pieces.windows(2).filter(|two| {
            matches!(two[0].shows, Shows::Face(..)) && matches!(two[1].shows, Shows::Frame(_))
        });
        let marked: Vec<_> = faces.filter_map(|two| two[0].act.clone()).collect();
        assert_eq!(marked, [act]);
    }
    table.press(Key::Escape, "", Mods::NONE);
    let last = look(&table, 2);
    for key in ['d', 'b', 't'] {
        table.cmd(key);
        table.settle();
        let new = table.desk.current().unwrap();
        assert_eq!(
            look(&table, new),
            last,
            "{key}: what is made from it has it"
        );
    }
}

#[test]
fn the_arrows_and_return_go_through_the_lines() {
    let mut table = open("");
    // Without a selected text there are thirteen lines to go through, and the second of them is Split.
    for _ in 0..15 {
        table.press(Key::Down, "", Mods::NONE);
    }
    // Its list opens with Up lit, and Return does that.
    table.press(Key::Right, "", Mods::NONE);
    assert!(table.desk.sheets()[0].also.is_some());
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(table.seen(), [1, 2], "after going around once");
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
    assert!(matches!(place(&table, Command::Paste).1, Shows::Fill(_, 0)));
}

#[test]
fn a_click_elsewhere_and_escape_only_close_it_and_no_key_is_lost() {
    let mut table = open("");
    table.click([200.0, 400.0]);
    assert!(!is_open(&table));
    table.right_click(SPOT);
    table.press(Key::Escape, "\u{1b}", Mods::NONE);
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "");
    table.right_click(SPOT);
    table.type_text("ls");
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "ls");
    table.right_click(SPOT);
    table.desk.text("é", table.now);
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "é");
    table.right_click(SPOT);
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.order(), [2, 1], "a Command key too");
    table.right_click(SPOT);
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
    table.right_click(SPOT);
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
