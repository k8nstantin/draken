//! The preview: all terminals with their splits, or the virtual splits of one side, under the wheel with Cmd held.

use std::time::Duration;

use draken::compose::Shape;
use draken::desk::Order;
use draken::frame::{Paint, Quad};
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::Scroll;
use draken::pace::Seen;
use draken::parts::Side;
use draken::roll::{Card, Spot, Through};

use super::sides::{around, hide};
use super::support::several::Several;
use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// So far the wheel turns for the next picture, toward the operator.
const ONE: f32 = -45.0;
const SHIFT: Mods = Mods::CMD.with(Mods::SHIFT);

/// Three terminals: 1 with a split on the right and one below, 2 with none, and 5 with one on the left. 5 shows.
fn three(settings: &str) -> Table {
    let mut table = Table::new(settings);
    table.split();
    table.press(Key::Down, "", SHIFT);
    table.settle();
    for _ in 0..2 {
        table.cmd('t');
        table.settle();
    }
    table.press(Key::Left, "", SHIFT);
    table.settle();
    assert_eq!(table.desk.order(), [5, 4, 1]);
    assert_eq!(table.row(), [6, 5]);
    table
}

/// Turns the wheel with Cmd held, over the place where the mouse is. It has rested before.
fn roll(table: &mut Table, points: f32) {
    table.now += SECOND / 4;
    table.desk.wheel(points, Mods::CMD, table.now);
    table.turn();
}

fn let_go(table: &mut Table) {
    table.desk.let_go_of_cmd();
    table.turn();
}

/// The numbers the preview goes through; none when it is not open.
fn cards(table: &Table) -> Vec<u8> {
    let roll = table.desk.preview();
    roll.map_or_else(Vec::new, |roll| {
        roll.cards().iter().map(|card| card.number).collect()
    })
}

fn chosen(table: &Table) -> Option<u8> {
    Some(table.desk.preview()?.chosen()?.number)
}

/// Where the picture of this one stands.
fn spot(table: &Table, number: u8) -> Spot {
    let mut spots = table.desk.spots().into_iter();
    let (_, spot) = spots.find(|(card, _)| card.number == number).unwrap();
    spot
}

/// A place on the picture where none lies over it: near its top for one above the chosen one, else near its bottom.
fn on(table: &Table, number: u8) -> [f32; 2] {
    let [left, top, wide, high] = spot(table, number).place;
    let is_above = spot(table, number).index < spot(table, chosen(table).unwrap()).index;
    let y = if is_above {
        top + 3.0
    } else {
        top + high - 3.0
    };
    [left + wide / 2.0, y]
}

/// How many letters stand inside of a place.
fn letters(table: &mut Table, [left, top, wide, high]: [f32; 4]) -> usize {
    let is_in = |quad: &&Quad| {
        let [x, y, w, h] = quad.place;
        let across = x >= left && x + w <= left + wide;
        quad.paint == Paint::Letter as u32 && across && y >= top && y + h <= top + high
    };
    table.frame().quads.iter().filter(is_in).count()
}

#[test]
fn on_a_terminal_it_goes_through_all_of_them_and_letting_go_takes_the_chosen_one() {
    let mut table = three("");
    // From 5, which is the last one, away from the operator to those above it.
    table.point([600.0, 300.0]);
    roll(&mut table, -ONE);
    assert_eq!((cards(&table), chosen(&table)), (vec![1, 4, 5], Some(4)));
    assert_eq!(table.desk.spots().len(), 3);
    assert_eq!(
        table.desk.order(),
        [5, 4, 1],
        "nothing comes before it is let go"
    );
    // Little by little it goes on too, and it stops at both ends.
    for _ in 0..5 {
        roll(&mut table, 9.0);
    }
    assert_eq!(chosen(&table), Some(1));
    roll(&mut table, 900.0);
    assert_eq!(chosen(&table), Some(1));
    roll(&mut table, 20.0 * ONE);
    assert_eq!(chosen(&table), Some(5));
    roll(&mut table, 2.0 * -ONE);
    let_go(&mut table);
    assert!(table.desk.preview().is_none());
    assert_eq!(table.desk.order(), [1, 5, 4]);
    assert_eq!(
        (table.row(), table.selected()),
        (vec![1, 3, 2], 3),
        "as it was left"
    );
    // From one without any splits all others are found.
    table.cmd('4');
    assert!(table.row().is_empty());
    roll(&mut table, ONE);
    let_go(&mut table);
    assert_eq!((table.row(), table.selected()), (vec![6, 5], 6));
}

#[test]
fn each_picture_has_the_splits_where_they_stand_and_what_is_printed_meanwhile() {
    let mut table = three("rain = 0.0\nmonster_moves = false");
    table.press(Key::Char('J'), "J", SHIFT);
    roll(&mut table, 3.0 * -ONE);
    table.pass(SECOND);
    let pictured = |number: u8, wanted: &[(u8, [f32; 4])]| {
        let shows = table.desk.pictured(number, table.now).unwrap();
        let views = shows
            .views
            .iter()
            .map(|view| (view.number, view.room.place));
        assert_eq!(views.collect::<Vec<_>>(), wanted);
        assert!(matches!(shows.shape, Shape::Window(_)));
        (shows.name.clone(), shows.says.clone())
    };
    let one = pictured(
        1,
        &[
            (1, [0.0, 0.0, 412.0, 274.0]),
            (3, [0.0, 274.0, 412.0, 246.0]),
            (2, [412.0, 0.0, 412.0, 520.0]),
        ],
    );
    assert_eq!(one, ("Draken".to_owned(), "2 splits".to_owned()));
    let four = pictured(4, &[(4, [0.0, 0.0, 824.0, 520.0])]);
    assert_eq!(four.1, "no splits");
    let five = pictured(
        5,
        &[
            (6, [0.0, 0.0, 412.0, 520.0]),
            (5, [412.0, 0.0, 412.0, 520.0]),
        ],
    );
    assert_eq!(five.1, "1 split");
    // 3 is the lower left quarter of the picture of 1, below its head of 32: nothing in it but what it prints.
    let [left, top, wide, high] = spot(&table, 1).place;
    let half = (high - 32.0) / 2.0;
    let quarter = [left, top + 32.0 + half - 2.0, wide / 2.0, half];
    table.show(2, &["x"]);
    table.pass(SECOND);
    let before = letters(&mut table, quarter);
    table.show(2, &["now this is printed"]);
    table.pass(SECOND);
    assert_eq!(letters(&mut table, quarter), before + 15);
}

#[test]
fn on_a_split_letting_go_changes_places_and_moves_nothing_else() {
    let mut table = around("");
    hide(&mut table, &[2, 5]);
    assert_eq!(table.row(), [3, 4, 1, 6, 7]);
    table.desk.select(7);
    let before = table.places();
    // The mouse is on 3, at the left; 5 is virtual too, but below.
    table.point([100.0, 500.0]);
    roll(&mut table, ONE);
    let side = Through::Side {
        side: Side::Left,
        from: Some(3),
    };
    assert_eq!(table.desk.preview().unwrap().through(), side);
    assert_eq!((cards(&table), chosen(&table)), (vec![3, 2], Some(2)));
    let_go(&mut table);
    assert_eq!((table.row(), table.selected()), (vec![2, 4, 1, 6, 7], 2));
    assert_eq!(table.places(), before);
    assert_eq!(table.desk.parts().unwrap().virtuals(Side::Left), [3]);
    // Where it was opened nothing is taken.
    roll(&mut table, ONE);
    roll(&mut table, -ONE);
    let_go(&mut table);
    assert_eq!(table.row(), [2, 4, 1, 6, 7]);
    // On a side where nothing is virtual there is nothing to go through, and that is said.
    table.point([1_500.0, 500.0]);
    roll(&mut table, ONE);
    assert!(table.desk.preview().is_none());
    assert!(table.notice().unwrap().starts_with("Nothing is virtual"));
}

#[test]
fn clicks_bring_one_and_more_to_the_front_and_letting_go_changes_nothing_more() {
    let mut table = around("");
    split_left(&mut table);
    hide(&mut table, &[8, 3]);
    assert_eq!(table.row(), [2, 4, 1, 5, 6, 7]);
    table.point([100.0, 500.0]);
    roll(&mut table, ONE);
    assert_eq!((cards(&table), chosen(&table)), (vec![2, 8, 3], Some(8)));
    let at = on(&table, 3);
    table.click_with(Button::Left, at, Mods::CMD);
    assert_eq!(
        (table.row(), table.selected()),
        (vec![3, 2, 4, 1, 5, 6, 7], 3)
    );
    assert!(
        table.desk.preview().is_some(),
        "it stays open for the next one"
    );
    let at = on(&table, 8);
    table.click_with(Button::Left, at, Mods::CMD);
    assert_eq!(table.row(), [8, 3, 2, 4, 1, 5, 6, 7]);
    let_go(&mut table);
    assert_eq!(
        (table.row(), table.selected()),
        (vec![8, 3, 2, 4, 1, 5, 6, 7], 8)
    );
}

fn split_left(table: &mut Table) {
    table.press(Key::Left, "", SHIFT);
    table.settle();
}

#[test]
fn a_click_without_room_says_so_and_brings_nothing() {
    let mut table = Table::new("");
    table.split();
    hide(&mut table, &[2]);
    for _ in 0..5 {
        table.split();
    }
    let before = (table.row(), table.places());
    table.point([800.0, 300.0]);
    roll(&mut table, ONE);
    let at = on(&table, 2);
    table.click_with(Button::Left, at, Mods::CMD);
    assert!(table.notice().unwrap().starts_with("No room"));
    assert!(table.desk.preview().is_some());
    // Letting go still changes places: for that there is room.
    let_go(&mut table);
    assert_eq!(table.row(), [1, 3, 4, 5, 6, 2]);
    assert_eq!(table.places(), before.1);
}

#[test]
fn it_opens_by_key_and_by_number_and_return_escape_and_a_click_end_it() {
    let mut table = three("");
    hide(&mut table, &[6]);
    table.cmd('6');
    // By key, in a split: its side. There is no other, for 6 itself is in sight.
    table.cmd('j');
    assert!(table.notice().unwrap().starts_with("Nothing is virtual"));
    // With Shift it is that of all terminals, in a split too, and it begins with the next one.
    table.press(Key::Char('J'), "J", SHIFT);
    assert_eq!((cards(&table), chosen(&table)), (vec![1, 4, 5], Some(5)));
    table.press(Key::Up, "", Mods::CMD);
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(1));
    table.cmd('j');
    assert_eq!(chosen(&table), Some(4), "the same key goes on");
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!((cards(&table), table.selected()), (vec![], 6));
    let_go(&mut table);
    assert_eq!(table.selected(), 6, "Esc changes nothing");
    // The number at the terminal opens it without Cmd, and it waits. Its plate ends beside the bar at the right.
    assert_eq!(table.badges(), [(5, "3/3")]);
    table.click([800.0, 45.0]);
    assert_eq!((cards(&table), chosen(&table)), (vec![1, 4, 5], Some(5)));
    let_go(&mut table);
    table.desk.wheel(-ONE, Mods::NONE, table.now);
    table.press(Key::Return, "\r", Mods::NONE);
    assert_eq!((cards(&table), table.selected()), (vec![], 4));
    // A click takes the picture under it, and one beside them closes it.
    table.click([800.0, 45.0]);
    let at = on(&table, 1);
    table.click(at);
    assert_eq!((cards(&table), table.desk.order()[0]), (vec![], 1));
    table.cmd('1');
    table.cmd('j');
    assert_eq!(chosen(&table), Some(4));
    table.click([2.0, 510.0]);
    assert_eq!((cards(&table), table.selected()), (vec![], 1));
    let_go(&mut table);
    assert_eq!(table.selected(), 1);
}

#[test]
fn an_arrow_to_a_side_that_is_all_virtual_opens_it_and_the_chosen_one_comes() {
    let mut table = around("");
    hide(&mut table, &[2, 3]);
    table.desk.select(1);
    table.press(Key::Left, "", Mods::CMD.with(Mods::OPTION));
    assert_eq!((cards(&table), chosen(&table)), (vec![2, 3], Some(2)));
    table.press(Key::Down, "", Mods::CMD);
    let_go(&mut table);
    assert_eq!((table.row(), table.selected()), (vec![3, 4, 1, 5, 6, 7], 3));
    // One virtual split alone is enough to show.
    hide(&mut table, &[7]);
    table.desk.select(1);
    table.press(Key::Right, "", Mods::CMD.with(Mods::OPTION));
    assert_eq!(cards(&table), [7]);
    let_go(&mut table);
    assert_eq!(table.selected(), 7);
}

#[test]
fn while_it_is_open_no_program_gets_a_key_or_the_wheel() {
    let mut table = three("");
    for index in 0..6 {
        {
            let shell = table.shell(index);
            let modes = &mut shell.lock().unwrap().screen.modes;
            (modes.mouse, modes.mouse_writing) = (Asked::Moves, Writing::Sgr);
        }
        table.show(index, &["htop"]);
    }
    table.pass(SECOND);
    let quiet = |table: &Table| {
        let sent: String = (0..6).map(|index| table.sent(index)).collect();
        let is_still = |index| table.shell(index).lock().unwrap().scrolled.is_empty();
        sent.is_empty() && (0..6).all(is_still)
    };
    table.point([200.0, 300.0]);
    assert!(!quiet(&table), "a program hears the mouse");
    table.point([600.0, 300.0]);
    quiet(&table);
    roll(&mut table, -ONE);
    table.type_text("ls");
    table.desk.text("é", table.now);
    table.point([500.0, 200.0]);
    table.right_click(on(&table, 4));
    assert!(table.desk.sheets().is_empty());
    assert_eq!(chosen(&table), Some(4));
    let_go(&mut table);
    // The wheel turns on by itself for a while, and nothing runs away under the mouse.
    for _ in 0..30 {
        table.now += SECOND / 60;
        table.desk.wheel(30.0, Mods::NONE, table.now);
    }
    assert!(quiet(&table));
    table.now += SECOND / 4;
    table.desk.wheel(60.0, Mods::NONE, table.now);
    assert!(!quiet(&table), "after a rest it scrolls again");
}

#[test]
fn the_wheel_alone_scrolls_as_before_and_cmd_let_go_without_a_preview_does_nothing() {
    let mut table = three("");
    table.point([600.0, 300.0]);
    table.desk.wheel(40.0, Mods::NONE, table.now);
    let scrolled = table.shell(4).lock().unwrap().scrolled.clone();
    assert_eq!(scrolled, [Scroll::Lines(2)]);
    let_go(&mut table);
    assert_eq!((table.selected(), cards(&table)), (6, vec![]));
}

#[test]
fn with_one_terminal_there_is_nothing_to_show() {
    let mut table = Table::new("");
    table.point([400.0, 300.0]);
    roll(&mut table, ONE);
    assert!(table.desk.preview().is_none());
    assert!(
        table
            .notice()
            .unwrap()
            .starts_with("This is the only terminal")
    );
    let_go(&mut table);
    table.cmd('j');
    assert!(table.desk.preview().is_none());
}

#[test]
fn what_closes_meanwhile_leaves_it_and_the_next_one_is_chosen() {
    let mut table = three("");
    table.cmd('4');
    table.cmd('j');
    roll(&mut table, -ONE);
    assert_eq!(chosen(&table), Some(4));
    table.ends(3, Some(0));
    assert_eq!((cards(&table), chosen(&table)), (vec![1, 5], Some(5)));
    // Of the splits of a side one closes, then the one it was opened on: the chosen one comes there.
    let mut table = around("");
    split_left(&mut table);
    hide(&mut table, &[8, 3]);
    table.point([100.0, 500.0]);
    roll(&mut table, ONE);
    assert_eq!(cards(&table), [2, 8, 3]);
    table.ends(7, Some(0));
    assert_eq!((cards(&table), chosen(&table)), (vec![2, 3], Some(3)));
    table.ends(1, Some(0));
    assert_eq!((cards(&table), chosen(&table)), (vec![3], Some(3)));
    let_go(&mut table);
    assert_eq!(table.row(), [3, 4, 1, 5, 6, 7]);
    // With the last one it closes.
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.cmd('j');
    table.ends(0, Some(0));
    assert!(table.desk.preview().is_none());
}

#[test]
fn it_closes_and_changes_nothing_when_the_window_loses_the_keys() {
    let mut table = three("");
    table.press(Key::Char('J'), "J", SHIFT);
    roll(&mut table, 3.0 * -ONE);
    table.desk.seen(Seen::Behind, table.now);
    assert!(table.desk.preview().is_none());
    table.desk.seen(Seen::InFront, table.now);
    let_go(&mut table);
    assert_eq!(table.desk.order(), [5, 4, 1]);
}

#[test]
fn cmd_let_go_because_the_window_lost_the_keys_takes_nothing() {
    // The Mac says first that Cmd is let go and then that the keys are gone, and both come before the next turn.
    let mut table = three("");
    table.point([600.0, 300.0]);
    roll(&mut table, -ONE);
    assert_eq!(chosen(&table), Some(4));
    table.desk.let_go_of_cmd();
    table.desk.seen(Seen::Behind, table.now);
    table.turn();
    assert!(table.desk.preview().is_none());
    assert_eq!(table.desk.order(), [5, 4, 1]);
    // And no other window is brought to the front.
    let mut several = two("");
    turn_wheel(&mut several, ONE);
    assert_eq!(several.desk(2).preview().unwrap().chosen(), Some(other(1)));
    several.orders.clear();
    several.desk(2).let_go_of_cmd();
    let now = several.now;
    several.windows.seen(2, Seen::Behind, now);
    several.settle();
    assert_eq!((several.front(), several.orders.as_slice()), (2, &[][..]));
}

#[test]
fn a_key_right_after_cmd_is_let_go_reaches_the_taken_one() {
    let mut table = three("");
    table.point([600.0, 300.0]);
    roll(&mut table, -ONE);
    table.desk.let_go_of_cmd();
    table.press(Key::Char('x'), "x", Mods::NONE);
    table.settle();
    assert_eq!((table.selected(), table.sent(3)), (4, "x".to_owned()));
}

#[test]
fn a_split_with_letters_too_large_for_the_place_stays_virtual() {
    let mut table = Table::new("");
    table.split();
    for _ in 0..12 {
        table.cmd('=');
    }
    hide(&mut table, &[2]);
    for _ in 0..5 {
        table.split();
    }
    let before = (table.row(), table.places());
    table.point([800.0, 300.0]);
    roll(&mut table, ONE);
    assert_eq!(chosen(&table), Some(2));
    let_go(&mut table);
    assert!(table.notice().unwrap().starts_with("No room"));
    assert_eq!((table.row(), table.places()), before);
}

#[test]
fn in_a_window_too_small_for_its_places_splits_still_change_places() {
    let mut table = Table::new("");
    table.split();
    hide(&mut table, &[2]);
    for _ in 0..5 {
        table.split();
    }
    table.desk.resized([400.0, 300.0], 1.0, table.now);
    table.settle();
    table.point([390.0, 200.0]);
    roll(&mut table, ONE);
    let_go(&mut table);
    assert_eq!(table.row(), [1, 3, 4, 5, 6, 2]);
}

#[test]
fn the_taken_split_fills_the_window_when_the_one_it_was_opened_on_did() {
    let mut table = around("");
    hide(&mut table, &[2]);
    table.desk.select(3);
    table.press(Key::Return, "\r", SHIFT);
    let whole = [[0.0, 0.0, 1_624.0, 1_048.0]];
    assert_eq!(table.places(), whole);
    table.point([800.0, 500.0]);
    roll(&mut table, ONE);
    let_go(&mut table);
    assert_eq!(
        (table.selected(), table.places().as_slice()),
        (2, &whole[..])
    );
    table.press(Key::Right, "", Mods::CMD.with(Mods::OPTION));
    assert_eq!(table.places().len(), 6);
}

#[test]
fn the_pictures_stay_inside_the_window_at_every_size() {
    let mut table = three("edge_points = 16.0");
    for _ in 0..5 {
        table.cmd('t');
        table.settle();
    }
    for window in [
        [240.0, 120.0],
        [824.0, 520.0],
        [2_560.0, 700.0],
        [700.0, 1_400.0],
    ] {
        table.desk.resized(window, 1.0, table.now);
        table.press(Key::Char('J'), "J", SHIFT);
        for step in 0..8 {
            roll(&mut table, if step == 0 { -900.0 } else { 45.0 });
            for (_, spot) in table.desk.spots() {
                let [left, top, wide, high] = spot.place;
                assert!(left >= 0.0 && top >= 0.0, "{window:?} {spot:?}");
                assert!(left + wide <= window[0], "{window:?} {spot:?}");
                assert!(top + high <= window[1], "{window:?} {spot:?}");
            }
            table.frame();
        }
        table.press(Key::Escape, "", Mods::NONE);
    }
}

/// Window 1 with a terminal and a split of it, and window 2 with two terminals and the keys.
fn two(settings: &str) -> Several {
    let mut several = Several::new(settings);
    several.cmd('d');
    several.cmd('n');
    several.cmd('t');
    assert_eq!(several.windows.order(), [2, 1]);
    several.turn();
    several
}

fn turn_wheel(several: &mut Several, points: f32) {
    let (front, now) = (several.front(), several.now);
    let desk = several.desk(front);
    desk.mouse_moved([400.0, 300.0], Mods::CMD, now);
    desk.wheel(points, Mods::CMD, now);
    several.turn();
}

const fn other(number: u8) -> Card {
    Card {
        window: Some(1),
        number,
    }
}

#[test]
fn a_terminal_of_another_window_is_shown_alive_and_brings_its_window() {
    let mut several = two("rain = 0.0\nmonster_moves = false");
    several.keys_go_to(1);
    several.cmd('1');
    several.keys_go_to(2);
    turn_wheel(&mut several, ONE);
    let roll = several.desk(2).preview().unwrap();
    let cards = [Card::here(1), Card::here(2), other(1)];
    assert_eq!((roll.cards(), roll.chosen()), (&cards[..], Some(other(1))));
    // At rest nothing is drawn, and what its split prints shows here too.
    several.pass(2 * SECOND);
    let frames = several.frames(2);
    several.pass(SECOND);
    assert_eq!(several.frames(2), frames);
    several.show(1, &["news from the split"]);
    assert!(several.frames(2) > frames);
    let desk = several.desk(2);
    assert_eq!(desk.watches(), [other(1)]);
    several.orders.clear();
    several.desk(2).let_go_of_cmd();
    several.settle();
    assert_eq!(several.front(), 1);
    assert_eq!(several.orders, [(1, Order::Front)]);
    assert!(several.desk(2).preview().is_none());
    assert_eq!(several.desk(1).parts().unwrap().in_sight(), [1, 2]);
    // What is printed there now is no news for the other one any more.
    several.pass(SECOND);
    let frames = several.frames(2);
    several.show(1, &["and more"]);
    assert_eq!(several.frames(2), frames);
}

#[test]
fn a_terminal_that_lies_behind_in_another_window_comes_to_its_front() {
    let mut several = two("");
    several.keys_go_to(1);
    several.cmd('t');
    let shows = |several: &mut Several| several.desk(1).parts().unwrap().terminal();
    assert_eq!(shows(&mut several), 3);
    several.keys_go_to(2);
    turn_wheel(&mut several, ONE);
    assert_eq!(several.desk(2).preview().unwrap().chosen(), Some(other(1)));
    several.desk(2).let_go_of_cmd();
    several.settle();
    assert_eq!((several.front(), shows(&mut several)), (1, 1));
}

#[test]
fn a_window_that_closes_takes_its_terminals_out_of_it() {
    let mut several = two("");
    turn_wheel(&mut several, ONE);
    assert_eq!(several.desk(2).preview().unwrap().cards().len(), 3);
    let now = several.now;
    several.desk(1).close_window(now);
    several.pass(SECOND);
    assert_eq!(several.windows.order(), [2]);
    let left = several.desk(2).preview().unwrap().cards().to_vec();
    assert_eq!(left, [Card::here(1), Card::here(2)]);
}
