//! The window in the hand of the operator: a mouse that rests with its button down moves it.

use std::time::Duration;

use draken::desk::Order;
use draken::grab::{LEAST, Pull};
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::{Grain, Select};

use super::support::several::Several;
use super::support::table::Table;

/// Longer than the hand has to rest. constant: past the 500 ms of grab_hold_ms.
const LONG: Duration = Duration::from_millis(600);
/// Shorter than that. constant: before the 500 ms of grab_hold_ms.
const SHORT: Duration = Duration::from_millis(490);
/// Far from every edge of a window of 824 x 520.
const MIDDLE: [f32; 2] = [400.0, 300.0];

fn down(table: &mut Table, at: [f32; 2], mods: Mods) {
    table.desk.mouse_moved(at, mods, table.now);
    table.desk.mouse_pressed(Button::Left, mods, table.now);
}

fn up(table: &mut Table) {
    let now = table.now;
    table.desk.mouse_released(Button::Left, Mods::NONE, now);
    table.turn();
}

/// What the window was told about being held since this was last asked.
fn held(table: &mut Table) -> Vec<Order> {
    table.turn();
    let orders = std::mem::take(&mut table.orders);
    let of_it = |order: &Order| matches!(order, Order::Grab(..) | Order::LetGo | Order::Drag);
    orders.into_iter().filter(of_it).collect()
}

fn selects(table: &Table) -> Vec<Select> {
    std::mem::take(&mut table.shell(0).lock().unwrap().selects)
}

fn takes_the_mouse(table: &mut Table) {
    {
        let shell = table.shell(0);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Drags, Writing::Sgr);
    }
    table.show(0, &["htop"]);
    table.pass(Duration::from_millis(100)); // constant: some frames
}

const MOVE: Order = Order::Grab(Pull::WHOLE, LEAST);

#[test]
fn a_mouse_that_rests_takes_the_window_and_lets_go_with_the_button() {
    let mut table = Table::new("");
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(SHORT);
    assert_eq!(held(&mut table), [], "not before the time");
    table.pass(LONG - SHORT);
    assert_eq!(held(&mut table), [MOVE]);
    table.point([600.0, 100.0]);
    table.pass(LONG);
    assert_eq!(held(&mut table), [], "only once");
    up(&mut table);
    assert_eq!(held(&mut table), [Order::LetGo]);
    table.pass(LONG);
    assert_eq!(held(&mut table), [], "no button is down");
}

#[test]
fn the_text_it_began_to_mark_is_not_marked_and_the_next_press_works_as_ever() {
    let mut table = Table::new("");
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(LONG);
    table.point([600.0, 100.0]);
    up(&mut table);
    let of_the_grab = selects(&table);
    assert!(
        matches!(of_the_grab[..], [Select::From(..), Select::Nothing]),
        "{of_the_grab:?}"
    );
    table.click([600.0, 100.0]);
    let after = selects(&table);
    assert!(
        matches!(after[..], [Select::From(_, Grain::Letters)]),
        "{after:?}"
    );
}

#[test]
fn held_anywhere_it_moves_near_a_border_too() {
    for split in [false, true] {
        let mut table = Table::new("");
        if split {
            table.split();
        }
        // Two places of ten columns need 248 points.
        let least = [if split { 248.0 } else { 240.0 }, 120.0];
        let wanted = Order::Grab(Pull::WHOLE, least);
        for at in [
            [1.0, 300.0],
            [39.0, 67.0],
            [400.0, 67.0],
            [785.0, 300.0],
            [400.0, 531.0],
            [785.0, 493.0],
        ] {
            down(&mut table, at, Mods::NONE);
            table.pass(LONG);
            assert_eq!(held(&mut table), [wanted], "{at:?} {split}");
            up(&mut table);
            assert_eq!(held(&mut table), [Order::LetGo]);
        }
    }
}

#[test]
fn a_drag_marks_text_however_long_the_button_stays_down() {
    let mut table = Table::new("");
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(SHORT);
    table.point([404.0, 300.0]);
    table.pass(LONG);
    table.point([500.0, 300.0]);
    table.pass(LONG);
    assert_eq!(held(&mut table), []);
    up(&mut table);
    let marks = selects(&table);
    assert!(
        matches!(marks[..], [Select::From(..), Select::To(_), Select::To(_)]),
        "{marks:?}"
    );
    // A hand is not still: 2 points are none.
    table.pass(LONG);
    down(&mut table, MIDDLE, Mods::NONE);
    table.point([402.0, 298.0]);
    table.pass(LONG);
    assert_eq!(held(&mut table), [MOVE]);
}

#[test]
fn a_move_that_comes_after_the_time_takes_the_window_first() {
    let mut table = Table::new("");
    down(&mut table, MIDDLE, Mods::NONE);
    // No turn came in between: the thread was busy.
    table.now += LONG;
    table.point([500.0, 300.0]);
    assert_eq!(held(&mut table), [MOVE]);
    let marks = selects(&table);
    assert!(matches!(marks[..], [Select::From(..), Select::Nothing]));
}

#[test]
fn a_program_with_the_mouse_hears_of_a_click_and_a_drag_but_not_of_a_grab() {
    let mut table = Table::new("");
    takes_the_mouse(&mut table);
    table.sent(0);
    // The cell in column 3 and row 5, counted from 1.
    let at = [12.0 + 25.0, 40.0 + 90.0];
    down(&mut table, at, Mods::NONE);
    table.pass(SHORT);
    assert_eq!(table.sent(0), "", "it may still become a grab");
    up(&mut table);
    assert_eq!(table.sent(0), "\x1b[<0;3;5M\x1b[<0;3;5m");
    down(&mut table, at, Mods::NONE);
    table.point([at[0] + 2.0, at[1]]);
    assert_eq!(table.sent(0), "");
    table.point([at[0] + 20.0, at[1]]);
    table.pass(LONG);
    assert_eq!(table.sent(0), "\x1b[<0;3;5M\x1b[<32;5;5M");
    up(&mut table);
    assert_eq!(table.sent(0), "\x1b[<0;5;5m");
    assert_eq!(held(&mut table), []);
    down(&mut table, at, Mods::NONE);
    table.pass(LONG);
    table.point([at[0] + 20.0, at[1]]);
    up(&mut table);
    assert_eq!(table.sent(0), "");
    assert_eq!(held(&mut table).len(), 2, "taken and let go");
    // With Shift the text is marked, as ever. What was sent took every mark away.
    selects(&table);
    down(&mut table, at, Mods::SHIFT);
    table.pass(LONG);
    up(&mut table);
    assert_eq!((table.sent(0).as_str(), held(&mut table)), ("", vec![]));
    let marks = selects(&table);
    assert!(matches!(marks[..], [Select::From(..)]), "{marks:?}");
}

#[test]
fn a_program_that_no_longer_wants_the_mouse_or_is_gone_gets_no_late_press() {
    let mut table = Table::new("");
    table.split();
    table.cmd('1');
    takes_the_mouse(&mut table);
    table.sent(0);
    down(&mut table, [100.0, 300.0], Mods::NONE);
    table.shell(0).lock().unwrap().screen.modes.mouse = Asked::Nothing;
    table.show(0, &["> "]);
    table.pass(Duration::from_millis(100)); // constant: some frames
    up(&mut table);
    assert_eq!(table.sent(0), "");
    takes_the_mouse(&mut table);
    down(&mut table, [100.0, 300.0], Mods::NONE);
    table.press(Key::Right, "", Mods::CMD.with(Mods::OPTION));
    up(&mut table);
    assert_eq!(
        (table.sent(0), table.sent(1)),
        (String::new(), String::new())
    );
}

#[test]
fn a_key_a_double_click_and_a_window_that_fills_the_screen_do_not_take_it() {
    for mods in [Mods::SHIFT, Mods::CMD, Mods::OPTION, Mods::ALT] {
        let mut table = Table::new("");
        down(&mut table, MIDDLE, mods);
        table.pass(LONG);
        assert_eq!(held(&mut table), [], "{mods:?}");
        assert!(matches!(selects(&table)[..], [Select::From(..)]));
    }
    let mut table = Table::new("");
    table.click(MIDDLE);
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(LONG);
    assert_eq!(held(&mut table), [], "a double click");
    let marks = selects(&table);
    assert!(matches!(
        marks[..],
        [
            Select::From(_, Grain::Letters),
            Select::From(_, Grain::Words)
        ]
    ));
    up(&mut table);
    table.pass(LONG);
    for (filling, wanted) in [(true, vec![]), (false, vec![MOVE])] {
        table.desk.fills_screen(filling);
        down(&mut table, MIDDLE, Mods::NONE);
        table.pass(LONG);
        assert_eq!(held(&mut table), wanted, "{filling}");
        up(&mut table);
        table.pass(LONG);
        held(&mut table);
    }
}

#[test]
fn the_setting_says_how_long() {
    let mut table = Table::new("grab_hold_ms = 0");
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(LONG * 20);
    assert_eq!(held(&mut table), [], "0 is never");
    let mut table = Table::new("grab_hold_ms = 2000");
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(LONG);
    assert_eq!(held(&mut table), []);
    table.pass(LONG * 3);
    assert_eq!(held(&mut table), [MOVE]);
}

#[test]
fn the_bar_and_an_open_menu_keep_their_press_and_no_line_is_pulled() {
    let mut table = Table::new("");
    table.split();
    down(&mut table, [300.0, 10.0], Mods::NONE);
    table.pass(LONG);
    assert_eq!(held(&mut table), [Order::Drag], "the strip");
    up(&mut table);
    let before = table.places();
    down(&mut table, [824.0, 300.0], Mods::NONE);
    table.pass(LONG);
    table.point([900.0, 300.0]);
    up(&mut table);
    let whole = Order::Grab(Pull::WHOLE, [248.0, 120.0]);
    let wanted = [whole, Order::LetGo];
    assert_eq!(held(&mut table), wanted, "between two splits as anywhere");
    assert_eq!(table.places(), before);
    table.right_click(MIDDLE);
    down(&mut table, [30.0, 500.0], Mods::NONE);
    table.pass(LONG);
    assert_eq!(held(&mut table), [], "the menu");
}

#[test]
fn a_menu_that_opens_meanwhile_leaves_the_window_where_it_is() {
    let mut table = Table::new("");
    takes_the_mouse(&mut table);
    table.sent(0);
    down(&mut table, [37.0, 130.0], Mods::NONE);
    let now = table.now;
    table.desk.mouse_pressed(Button::Right, Mods::NONE, now);
    assert_eq!(table.sent(0), "\x1b[<0;3;5M", "the left one came first");
    table.pass(LONG);
    assert_eq!(held(&mut table), []);
    assert_eq!(table.desk.sheets().len(), 1);
}

#[test]
fn while_it_is_held_another_button_does_nothing_and_a_lost_one_is_made_good() {
    let mut table = Table::new("");
    down(&mut table, MIDDLE, Mods::NONE);
    table.pass(LONG);
    table.right_click(MIDDLE);
    assert!(table.desk.sheets().is_empty());
    assert_eq!(held(&mut table), [MOVE], "it is still held");
    // The button came up, and Draken was not told.
    down(&mut table, MIDDLE, Mods::NONE);
    assert_eq!(held(&mut table), [Order::LetGo]);
    table.pass(LONG);
    assert_eq!(held(&mut table), [MOVE]);
}

#[test]
fn of_two_windows_the_one_that_was_held_moves_and_no_other_comes_to_the_front() {
    let mut several = Several::new("background_opacity = 0.0");
    several.cmd('n');
    several.windows.moved(1, [300.0, 200.0]);
    several.windows.moved(2, [300.0, 200.0]);
    several.show(0, &["", "", "", "a word that shows through"]);
    several.orders.clear();
    // On a letter of the window behind.
    let at = [12.0 + 35.0, 40.0 + 70.0];
    for (time, wanted) in [
        (LONG, vec![(2, MOVE), (2, Order::LetGo)]),
        (SHORT, vec![(1, Order::Front)]),
    ] {
        let now = several.now;
        let desk = several.desk(2);
        desk.mouse_moved(at, Mods::NONE, now);
        desk.mouse_pressed(Button::Left, Mods::NONE, now);
        several.pass(time);
        let now = several.now;
        let desk = several.desk(2);
        desk.mouse_released(Button::Left, Mods::NONE, now);
        several.turn();
        assert_eq!(std::mem::take(&mut several.orders), wanted);
    }
}
