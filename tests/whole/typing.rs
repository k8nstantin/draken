//! Keys, paste, copy and the mouse, all the way to the program.

use std::time::Duration;

use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::{Grain, Scroll, Select, ShellEvent};
use draken::prompt::MARK;

use super::support::table::Table;

#[test]
fn what_is_typed_reaches_the_program() {
    let mut table = Table::new("");
    table.type_text("ls é");
    table.press(Key::Return, "\r", Mods::NONE);
    table.press(Key::Return, "\r", Mods::SHIFT);
    table.press(Key::Char('c'), "\u{3}", Mods::CTRL);
    table.desk.text("ü", table.now);
    assert_eq!(table.sent(0), "ls é\r\u{1b}\r\u{3}ü");
}

#[test]
fn no_command_key_ever_reaches_the_program() {
    let mut table = Table::new("");
    let mut keys: Vec<Key> = (' '..='~')
        .filter(|char| !"wqdtn".contains(*char))
        .map(Key::Char)
        .collect();
    keys.extend([
        Key::Return,
        Key::Tab,
        Key::Backspace,
        Key::Escape,
        Key::Up,
        Key::Down,
        Key::Function(5),
    ]);
    for key in keys {
        for mods in [
            Mods::CMD,
            Mods::CMD.with(Mods::SHIFT),
            Mods::CMD.with(Mods::OPTION),
        ] {
            table.press(key.clone(), "x", mods);
            assert_eq!(table.sent(0), "", "{key:?} {mods:?}");
        }
    }
}

#[test]
fn a_full_screen_program_gets_its_arrow_keys() {
    let mut table = Table::new("");
    table.press(Key::Up, "", Mods::NONE);
    table
        .shell(0)
        .lock()
        .unwrap()
        .screen
        .modes
        .keys
        .application_cursor = true;
    table.show(0, &["vim"]);
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(
        table.sent(0),
        "\u{1b}[A\u{1b}OA",
        "without a frame in between"
    );
}

#[test]
fn a_paste_arrives_whole_or_not_at_all() {
    let mut table = Table::new("paste_max_bytes = 1024");
    let paste = |table: &mut Table, text: Option<&str>| {
        table.world.state.lock().unwrap().clipboard = text.map(str::to_owned);
        table.cmd('v');
        table.settle();
        table.sent(0)
    };
    assert_eq!(paste(&mut table, Some("a\u{1b}[201~b")), "a[201~b");
    table.shell(0).lock().unwrap().screen.modes.wrapped_paste = true;
    table.show(0, &[">"]);
    assert_eq!(
        paste(&mut table, Some("two\nlines")),
        "\u{1b}[200~two\nlines\u{1b}[201~"
    );
    table.show(0, &[">"]);
    assert_eq!(paste(&mut table, Some(&"x".repeat(1025))), "");
    assert!(
        table.notice().unwrap().contains("1025"),
        "{:?}",
        table.notice()
    );
    assert_eq!(paste(&mut table, None), "");
    assert_eq!(
        table.notice().as_deref(),
        Some("There is no text on the clipboard")
    );
}

#[test]
fn a_program_that_does_not_read_gets_no_more() {
    let mut table = Table::new("paste_max_bytes = 1024");
    table.turn();
    for _ in 0..3 {
        table.desk.text(&"x".repeat(400), table.now);
    }
    assert_eq!(table.sent(0).len(), 800);
    assert!(table.notice().unwrap().contains("not reading"));
    table.show(0, &["it reads again"]);
    table.turn();
    table.desk.text("y", table.now);
    assert_eq!(table.sent(0), "y");
}

#[test]
fn a_copy_holds_the_text_and_no_monster() {
    let mut table = Table::new("");
    table.shell(0).lock().unwrap().selected = Some(format!("~/code {MARK}     >>> ls"));
    table.cmd('c');
    table.settle();
    assert_eq!(
        table.world.state.lock().unwrap().clipboard.as_deref(),
        Some("~/code >>> ls")
    );
    table
        .shell(0)
        .lock()
        .unwrap()
        .events
        .push_back(ShellEvent::Copied("from the program".to_owned()));
    table.settle();
    assert_eq!(
        table.world.state.lock().unwrap().clipboard.as_deref(),
        Some("from the program")
    );
}

#[test]
fn the_mouse_selects_letters_words_and_rows() {
    let mut table = Table::new("");
    let at = |column: u8, row: u8| {
        [
            12.0 + 10.0 * f32::from(column) + 2.0,
            40.0 + 20.0 * f32::from(row) + 5.0,
        ]
    };
    table.desk.mouse_moved(at(3, 2), Mods::NONE, table.now);
    for _ in 0..3 {
        table
            .desk
            .mouse_pressed(Button::Left, Mods::NONE, table.now);
        table
            .desk
            .mouse_released(Button::Left, Mods::NONE, table.now);
    }
    table.pass(Duration::from_secs(1)); // constant: longer than a double click
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.desk.mouse_moved(at(7, 4), Mods::NONE, table.now);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    table.desk.mouse_moved(at(9, 9), Mods::NONE, table.now);
    let shell = table.shell(0);
    let selects = &shell.lock().unwrap().selects;
    let grains: Vec<_> = selects
        .iter()
        .filter_map(|one| {
            if let Select::From(_, grain) = one {
                Some(*grain)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        grains,
        [Grain::Letters, Grain::Words, Grain::Rows, Grain::Letters]
    );
    let ends: Vec<_> = selects
        .iter()
        .filter_map(|one| {
            if let Select::To(spot) = one {
                Some((spot.column, spot.row))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(ends, [(7, 4)], "only while the button is down");
}

#[test]
fn a_program_that_asked_for_the_mouse_gets_it_but_not_with_shift() {
    let mut table = Table::new("");
    {
        let shell = table.shell(0);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Clicks, Writing::Sgr);
    }
    table.show(0, &["htop"]);
    table.pass(Duration::from_millis(100)); // constant: some frames
    table.desk.mouse_moved([15.0, 30.0], Mods::NONE, table.now);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    table.desk.wheel(40.0, Mods::NONE, table.now);
    assert_eq!(
        table.sent(0),
        "\u{1b}[<0;1;1M\u{1b}[<0;1;1m\u{1b}[<64;1;1M\u{1b}[<64;1;1M"
    );
    table
        .desk
        .mouse_pressed(Button::Left, Mods::SHIFT, table.now);
    assert_eq!(table.sent(0), "");
    assert!(matches!(
        table.shell(0).lock().unwrap().selects.last(),
        Some(Select::From(..))
    ));
}

#[test]
fn the_wheel_scrolls_back_or_sends_arrows_to_a_full_screen_program() {
    let mut table = Table::new("");
    for _ in 0..4 {
        table.desk.wheel(15.0, Mods::NONE, table.now);
    }
    assert_eq!(
        table.shell(0).lock().unwrap().scrolled,
        [Scroll::Lines(1); 3],
        "a part of a row waits for the rest"
    );
    table.shell(0).lock().unwrap().screen.modes.full_screen = true;
    table.show(0, &["less"]);
    table.pass(Duration::from_millis(100)); // constant: some frames
    table.desk.wheel(-40.0, Mods::NONE, table.now);
    assert_eq!(table.sent(0), "\u{1b}[B\u{1b}[B");
}

#[test]
fn the_strip_moves_the_window() {
    let mut table = Table::new("");
    table.desk.mouse_moved([300.0, 10.0], Mods::NONE, table.now);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.turn();
    assert!(table.orders.contains(&Order::Drag));
}

#[test]
fn the_key_that_ends_the_idle_rain_is_not_typed() {
    let mut table = Table::new("idle_rain_secs = 60");
    table.pass(Duration::from_secs(61)); // constant: past idle_rain_secs
    table.type_text("a");
    assert_eq!(table.sent(0), "");
    table.type_text("b");
    assert_eq!(table.sent(0), "b");
}

#[test]
fn new_letters_flicker_but_not_the_ones_that_are_typed() {
    let mut table = Table::new("decode_ms = 1000\nmonster_moves = false\nrain = 0.0");
    let flickers = |table: &Table| {
        let decode = &table.desk.terminal(1).unwrap().decode;
        decode.moves(table.now, Duration::from_secs(1)) // constant: decode_ms above
    };
    table.pass(Duration::from_secs(2)); // constant: until the first prompt has settled
    assert!(!flickers(&table));
    table.type_text("l");
    table.show(0, &["> l"]);
    table.turn();
    table.pass(Duration::from_millis(50)); // constant: some frames, still inside typing_quiet_ms
    assert!(!flickers(&table), "typed letters are there at once");
    table.pass(Duration::from_secs(1)); // constant: past typing_quiet_ms
    table.show(0, &["> ls", "a new line"]);
    table.turn();
    table.pass(Duration::from_millis(50)); // constant: some frames
    assert!(flickers(&table));
    let screen = &table.desk.terminal(1).unwrap().screen;
    let row: String = screen
        .lines()
        .nth(1)
        .unwrap()
        .iter()
        .map(|cell| cell.char)
        .collect();
    assert_eq!(
        row.trim_end(),
        "a new line",
        "the cells hold the real letters all the while"
    );
}
