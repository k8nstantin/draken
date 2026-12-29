//! The drum of live pictures, the map of a cluster that is larger than the screen, and the light of one that calls.

use std::time::Duration;

use draken::cluster::At;
use draken::frame::{Frame, Layer, Paint, Quad};
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::outside::ShellEvent;
use draken::pace::Seen;
use draken::sheet::Act;
use draken::theme::Colour;
use draken::turn::Shows;

use super::called::call;
use super::support::table::{SCREEN, Table};

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// A point of the main terminal, and one of a split to its right.
const MAIN: [f32; 2] = [400.0, 300.0];
const RIGHT: [f32; 2] = [1_200.0, 300.0];

fn split(table: &mut Table, key: Key) {
    table.press(key, "", SHIFTED);
    table.settle();
}

/// A terminal with a split on its right, and so many virtual ones behind that.
fn with_virtuals(count: usize) -> Table {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    for _ in 0..count {
        table.cmd('b');
        table.settle();
    }
    table
}

/// So many terminals without splits; the last one is in front.
fn terminals(count: usize) -> Table {
    let mut table = Table::new("");
    for _ in 1..count {
        table.cmd('t');
        table.settle();
    }
    table
}

fn chosen(table: &Table) -> Option<u8> {
    let chosen = table.desk.drum().and_then(|drum| drum.chosen());
    chosen.and_then(Shows::number)
}

/// The pictures of a frame: its tilted layers from the back to the front, each with its angle in pictures.
pub fn cards(frame: &Frame) -> Vec<(f32, &Layer)> {
    let angle = 34_f32.to_radians();
    let tilted = frame
        .layers
        .iter()
        .filter_map(|layer| Some((layer.tilt?, layer)));
    tilted
        .map(|(tilt, layer)| ((tilt.angle / angle * 100.0).round() / 100.0, layer))
        .collect()
}

pub fn quads<'a>(frame: &'a Frame, layer: &Layer) -> &'a [Quad] {
    &frame.quads[layer.quads.start as usize..layer.quads.end as usize]
}

/// How many letters a part of a frame has.
fn letters(quads: &[Quad]) -> usize {
    let is_letter = |quad: &&Quad| quad.paint == Paint::Letter as u32;
    quads.iter().filter(is_letter).count()
}

#[test]
fn the_wheel_with_cmd_turns_through_the_virtual_splits_and_changes_nothing_until_cmd_is_let_go() {
    let mut table = with_virtuals(2);
    assert_eq!(table.seen(), [1, 4]);
    let resizes = |table: &Table| -> Vec<usize> {
        (0..4)
            .map(|at| table.shell(at).lock().unwrap().resizes)
            .collect()
    };
    let before = resizes(&table);
    table.cmd_wheel(RIGHT, -3.0);
    assert_eq!(chosen(&table), Some(3), "the one that was covered last");
    assert_eq!(table.over, Some(SCREEN), "over all of the screen");
    table.now += SECOND;
    table.cmd_wheel(RIGHT, -20.0);
    assert_eq!(chosen(&table), Some(3), "half a step");
    table.cmd_wheel(RIGHT, -20.0);
    assert_eq!(chosen(&table), Some(2));
    table.now += SECOND;
    table.cmd_wheel(RIGHT, 40.0);
    assert_eq!(chosen(&table), Some(3), "back");
    table.pass(SECOND * 5);
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 4], Some(4)));
    // No key reaches a program meanwhile.
    table.press(Key::Char('x'), "x", Mods::NONE);
    table.desk.text("ö", table.now);
    assert_eq!((0..4).map(|at| table.sent(at)).collect::<String>(), "");
    table.let_go();
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 3], Some(3)));
    assert!(table.desk.drum().is_none());
    assert_eq!(table.over, None, "the window over the screen is gone");
    assert_eq!(resizes(&table), before, "no program was told a size");
    table.type_text("x");
    assert_eq!(table.sent(2), "x");
}

#[test]
fn over_the_main_one_the_drum_has_the_terminals_and_brings_one_as_it_was_left() {
    let mut table = with_virtuals(1);
    table.press(Key::Left, "", Mods::CMD.with(Mods::OPTION));
    assert_eq!(table.desk.current(), Some(1));
    split(&mut table, Key::Left);
    table.cmd('t');
    table.settle();
    assert_eq!(
        (table.desk.order(), table.desk.current()),
        (&[5, 1][..], Some(5))
    );
    table.cmd_wheel(MAIN, 1.0);
    assert_eq!(chosen(&table), Some(1), "away from the operator is up");
    table.let_go();
    assert_eq!(
        table.desk.current(),
        Some(4),
        "its selection as it was left"
    );
    assert_eq!(table.seen(), [1, 3, 4]);
    // From a split Cmd Shift J has the terminals too, and Cmd J in the main one.
    table.press(Key::Char('J'), "J", SHIFTED);
    assert_eq!(chosen(&table), Some(5));
    table.press(Key::Escape, "", Mods::CMD);
    assert_eq!((table.desk.drum(), table.desk.current()), (None, Some(4)));
    table.cmd('1');
    table.cmd('j');
    assert_eq!(chosen(&table), Some(5));
}

#[test]
fn the_keys_turn_it_and_return_takes_and_escape_leaves_all_as_it_was() {
    let mut table = with_virtuals(2);
    table.cmd('j');
    assert_eq!(chosen(&table), Some(3));
    table.press(Key::Down, "", Mods::CMD);
    assert_eq!(chosen(&table), Some(2));
    table.cmd('j');
    assert_eq!(chosen(&table), Some(4));
    table.press(Key::Up, "", Mods::CMD);
    assert_eq!(chosen(&table), Some(2));
    table.press(Key::Return, "\r", Mods::CMD);
    assert_eq!((chosen(&table), table.desk.current()), (None, Some(2)));
    table.let_go();
    assert_eq!(table.desk.current(), Some(2), "taken once");
    table.cmd('j');
    table.press(Key::Escape, "", Mods::CMD);
    assert_eq!((chosen(&table), table.desk.current()), (None, Some(2)));
    assert_eq!((0..4).map(|at| table.sent(at)).collect::<String>(), "");
}

/// How high the picture in the middle is, in pixels.
pub fn high(table: &mut Table) -> f32 {
    table.pass(SECOND);
    let frame = table.over_frame();
    let cards = cards(&frame);
    // The ground of a picture is the largest of its rectangles that is not its light.
    let quads = quads(&frame, cards.last().unwrap().1);
    let ground = quads.iter().find(|quad| quad.ink[3] == 255).unwrap();
    ground.place[3]
}

#[test]
fn cmd_plus_and_minus_size_the_drum_and_every_drum_has_that_size() {
    let mut table = terminals(2);
    let letters = table.desk.terminal(2).unwrap().print.points;
    table.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    let first = high(&mut table);
    table.cmd('+');
    let larger = high(&mut table);
    assert!((larger / first - 1.1).abs() < 0.01, "{first} {larger}");
    assert_eq!(chosen(&table), Some(1), "it turns to no other");
    table.press(Key::Escape, "", Mods::CMD);
    // The same terminal opens it as large again, and so does a new one.
    table.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    assert_eq!(high(&mut table), larger);
    table.press(Key::Escape, "", Mods::CMD);
    table.cmd('t');
    table.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    assert_eq!(high(&mut table), larger, "a new one");
    table.press(Key::Escape, "", Mods::CMD);
    // There is one drum: with another terminal in front it has the same size.
    table.cmd('1');
    table.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    assert_eq!(high(&mut table), larger, "with another one in front");
    table.cmd('-');
    assert_eq!(high(&mut table), first, "one step back");
    table.cmd('-');
    assert!(high(&mut table) < first);
    table.cmd('0');
    assert_eq!(high(&mut table), first, "as at first");
    table.press(Key::Escape, "", Mods::CMD);
    assert_eq!(table.desk.terminal(2).unwrap().print.points, letters);
    // While it is closed the same keys size the letters.
    table.cmd('+');
    assert!(table.desk.terminal(1).unwrap().print.points > letters);
}

#[test]
fn a_click_on_a_picture_takes_it_and_one_beside_them_takes_none() {
    let mut table = with_virtuals(2);
    // The split stands on the screen from 1684 to 2508 and from 600 to 1132, counted from 0, 30.
    let middle = [2_096.0, 836.0];
    table.cmd('j');
    table.pass(SECOND);
    table.click_over([middle[0], middle[1] + 330.0]);
    assert_eq!(
        (chosen(&table), table.desk.current()),
        (None, Some(2)),
        "the one below"
    );
    table.cmd('j');
    table.pass(SECOND);
    table.click_over(middle);
    assert_eq!(table.desk.current(), Some(4), "the one in the middle");
    table.cmd('j');
    table.click_over([300.0, 300.0]);
    assert_eq!(
        (chosen(&table), table.desk.current()),
        (None, Some(4)),
        "beside them"
    );
    // The Mac takes Cmd away from the window when a click gives the keys to that over the screen.
    table.cmd('j');
    table.pass(SECOND);
    table.desk.let_go_of_cmd();
    table.click_over([middle[0], middle[1] + 330.0]);
    assert_eq!(table.desk.current(), Some(3), "the one that was clicked");
    // The right button takes nothing: it opens the menu on the picture, and the drum stays under it.
    table.cmd('j');
    table.desk.over_pressed(middle, Button::Right, table.now);
    assert!(table.desk.drum().is_some());
    assert_eq!(table.desk.sheets().len(), 1, "the menu");
    assert_eq!(table.desk.current(), Some(3), "nothing was taken");
}

#[test]
fn a_click_on_the_count_opens_it_and_it_takes_by_itself_after_900_ms() {
    let mut table = with_virtuals(2);
    // The count stands at the right end of the bar.
    table.click([1_630.0, 14.0]);
    assert_eq!(chosen(&table), Some(3));
    table.pass(Duration::from_millis(850));
    assert_eq!((chosen(&table), table.desk.current()), (Some(3), Some(4)));
    table.press(Key::Down, "", Mods::NONE);
    table.pass(Duration::from_millis(850));
    assert_eq!(chosen(&table), Some(2), "the time begins anew");
    table.pass(Duration::from_millis(100));
    assert_eq!((chosen(&table), table.desk.current()), (None, Some(2)));
}

#[test]
fn it_stays_when_the_keys_are_lost_and_under_a_question_and_takes_nothing() {
    let mut table = with_virtuals(2);
    table.cmd('j');
    // The Mac says first that Cmd is let go, and then that the keys are lost: the drum stays over the other app.
    table.desk.let_go_of_cmd();
    table.desk.seen(Seen::Behind, table.now);
    table.turn();
    assert_eq!((chosen(&table), table.desk.current()), (Some(3), Some(4)));
    table.pass(2 * SECOND);
    assert_eq!(
        (chosen(&table), table.desk.current()),
        (Some(3), Some(4)),
        "nothing is taken by itself"
    );
    // The keys come back, and with them the word that Cmd is not held: still nothing is taken.
    table.desk.seen(Seen::InFront, table.now);
    table.desk.let_go_of_cmd();
    table.turn();
    assert_eq!((chosen(&table), table.desk.current()), (Some(3), Some(4)));
    // Cmd is pressed on the drum again and let go: now the one in the middle is taken.
    table.cmd('j');
    assert_eq!(chosen(&table), Some(2));
    table.let_go();
    table.turn();
    assert_eq!((chosen(&table), table.desk.current()), (None, Some(2)));

    // A question that opens while the drum is open stands over it, and the drum stays.
    table.cmd('j');
    table.type_text("x");
    table.desk.ask_about_all(table.now);
    table.turn();
    assert!(table.desk.drum().is_some() && table.desk.question().is_some());
    assert_eq!(table.desk.current(), Some(2), "nothing is taken");
}

#[test]
fn where_nothing_runs_behind_it_says_so_and_nothing_opens() {
    let mut table = Table::new("");
    table.cmd_wheel(MAIN, -50.0);
    let only = "This is the only terminal: Cmd T makes another one";
    assert_eq!(
        (chosen(&table), table.notice().as_deref()),
        (None, Some(only))
    );
    split(&mut table, Key::Right);
    table.cmd_wheel(RIGHT, -50.0);
    let none = "Nothing runs behind this split: Cmd B adds a virtual one";
    assert_eq!(
        (chosen(&table), table.notice().as_deref()),
        (None, Some(none))
    );
    assert_eq!(table.over, None);
    // The wheel alone scrolls.
    table.desk.wheel(40.0, Mods::NONE, table.now);
    assert_eq!(table.shell(1).lock().unwrap().scrolled.len(), 1);
}

#[test]
fn the_wheel_that_goes_on_by_itself_scrolls_nothing_until_it_rested() {
    let mut table = with_virtuals(1);
    table.cmd_wheel(RIGHT, -40.0);
    table.let_go();
    let scrolls = |table: &Table| table.shell(1).lock().unwrap().scrolled.len();
    for _ in 0..10 {
        table.now += Duration::from_millis(100);
        table.desk.wheel(-40.0, Mods::NONE, table.now);
    }
    assert_eq!(scrolls(&table), 0);
    table.now += Duration::from_millis(250);
    table.desk.wheel(-40.0, Mods::NONE, table.now);
    assert_eq!(scrolls(&table), 1);
}

#[test]
fn a_program_that_ends_by_itself_leaves_the_drum_as_it_is() {
    let mut table = with_virtuals(2);
    table.cmd('j');
    assert_eq!(chosen(&table), Some(3));
    // A program that ends by itself leaves its terminal there: the drum stays as it is.
    table.ends(1, Some(0));
    assert_eq!(chosen(&table), Some(3));
}

#[test]
fn the_pictures_are_live_and_stand_on_a_cylinder() {
    let mut table = terminals(5);
    // The one before the last is one step down.
    table.show(3, &["one"]);
    table.cmd_wheel(MAIN, -1.0);
    table.pass(SECOND);
    let frame = table.over_frame();
    let stands: Vec<f32> = cards(&frame).iter().map(|(at, _)| *at).collect();
    assert_eq!(stands, [-2.0, 2.0, -1.0, 1.0, 0.0], "the nearest last");
    let count = |frame: &Frame| {
        let cards = cards(frame);
        letters(quads(frame, cards.last().unwrap().1))
    };
    let before = count(&frame);
    table.show(3, &["one and more"]);
    table.pass(SECOND);
    assert_eq!(count(&table.over_frame()), before + 7, "7 letters more");
}

#[test]
fn the_picture_of_a_terminal_is_its_cluster_with_its_words() {
    let mut table = with_virtuals(1);
    split(&mut table, Key::Down);
    table.cmd('t');
    table.settle();
    table.cmd_wheel(MAIN, -1.0);
    table.pass(SECOND);
    let frame = table.over_frame();
    let cards = cards(&frame);
    // Two terminals: the other one stands there once.
    assert_eq!(
        cards.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        [-1.0, 0.0]
    );
    let middle = quads(&frame, cards.last().unwrap().1);
    let dark = table.desk.terminal(1).unwrap().look.background;
    let grounds: Vec<[f32; 4]> = middle
        .iter()
        .filter(|quad| quad.ink == Quad::plain([0.0; 4], dark, 255, Paint::Always).ink)
        .map(|quad| quad.place)
        .collect();
    let [main, right, below] = grounds[..] else {
        panic!("{grounds:?}")
    };
    // The same shape as in the window, only smaller, and all three equally large.
    assert_eq!((main[1], right[0]), (right[1], below[0]));
    assert!(right[0] > main[0] && below[1] > main[1]);
    assert!((main[2] / main[3] - 800.0 / 508.0).abs() < 0.1, "{main:?}");
}

#[test]
fn one_that_calls_says_so_in_its_picture_and_in_the_bar_of_the_selected_one() {
    let mut table = with_virtuals(1);
    table.cmd('1');
    let alarm = Quad::plain([0.0; 4], Colour::ALARM, 255, Paint::Always).ink;
    // The one that is seen lights its own bar, the virtual one that of the selected one.
    for (index, lit) in [(2, 3), (1, 2)] {
        table.says(index, "needs-you");
        let ink = table.desk.terminal(lit).unwrap().look.letters;
        let ink = ink.toward(Colour::BLACK, 0.55);
        let colour = Quad::plain([0.0; 4], ink, 255, Paint::Always).ink;
        let frame = table.frame();
        let bars: Vec<[f32; 4]> = frame
            .quads
            .iter()
            .filter(|quad| quad.ink == colour && quad.place[2] > 300.0 && quad.place[3] > 10.0)
            .map(|quad| quad.place)
            .collect();
        let left = if index == 2 { 824.0 } else { 0.0 };
        assert!(
            bars.iter()
                .any(|bar| bar[0] >= left && bar[0] < left + 200.0),
            "{bars:?}"
        );
        assert_eq!(table.desk.current(), Some(1), "nothing moves");
        assert_eq!(table.seen(), [1, 3]);
    }
    table.cmd_wheel(RIGHT, -1.0);
    table.pass(SECOND);
    let frame = table.over_frame();
    let is_red =
        |(_, layer): &&(f32, &Layer)| quads(&frame, layer).iter().any(|quad| quad.ink == alarm);
    assert_eq!(cards(&frame).iter().filter(is_red).count(), 2, "both call");
    table.press(Key::Escape, "", Mods::CMD);
    // The click on the bar of the selected one brings the one that called.
    table.click([400.0, 14.0]);
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 2], Some(2)));
    table.click([400.0, 14.0]);
    assert_eq!(
        table.desk.current(),
        Some(1),
        "its call is over: a click on a bar as before"
    );
}

/// The letters of a picture's bar in this colour, and in all, spaces left out: as many as are drawn as a notice is.
fn in_bar(quads: &[Quad], ink: Colour) -> (usize, usize) {
    let letters = || {
        quads
            .iter()
            .filter(|quad| quad.paint == Paint::Notice as u32)
    };
    let [red, green, blue] = [ink.red, ink.green, ink.blue];
    let own = letters().filter(|quad| quad.ink[..3] == [red, green, blue]);
    (own.count(), letters().count())
}

/// From where to where the letters of a picture's bar in this colour go, in pixels.
fn reach_in_bar(quads: &[Quad], ink: Colour) -> [f32; 2] {
    let own = quads.iter().filter(|quad| {
        quad.paint == Paint::Notice as u32 && quad.ink[..3] == [ink.red, ink.green, ink.blue]
    });
    own.fold([f32::MAX, 0.0], |[from, to], quad| {
        let [left, _, wide, _] = quad.place;
        [left.min(from), to.max(left + wide)]
    })
}

#[test]
fn a_long_name_never_takes_the_room_of_needs_you_and_goes_before_the_rest_at_the_smallest_size() {
    let mut table = Table::new("");
    let title = "a very long name of a terminal that finds no room in the bar of a small picture";
    let shell = table.shell(0);
    let named = ShellEvent::Title(title.to_owned());
    shell.lock().unwrap().events.push_back(named);
    // Another one has the keys: an agent that the operator looks at does not call.
    table.cmd('t');
    table.settle();
    call(&mut table);
    for _ in 0..2 {
        table.press(Key::Down, "", Mods::NONE);
        table.pass(SECOND);
    }
    let bar = |table: &Table| {
        let frame = table.over_frame();
        let cards = cards(&frame);
        let quads = quads(&frame, cards.last().unwrap().1);
        let [_, name_ends] = reach_in_bar(quads, Colour::WHITE);
        let [needs_you, _] = reach_in_bar(quads, Colour::ALARM);
        assert!(name_ends < needs_you, "{name_ends} {needs_you}");
        in_bar(quads, Colour::ALARM)
    };
    // The name takes the whole bar of a picture that has no room for the count beside it.
    let letters = table.desk.terminal(1).unwrap().look.letters;
    for _ in 0..12 {
        table.cmd('-');
    }
    table.pass(SECOND);
    let frame = table.over_frame();
    let quads = quads(&frame, cards(&frame).last().unwrap().1);
    let (counts, all) = in_bar(quads, letters);
    assert_eq!(
        table.desk.drum().unwrap().chosen(),
        Some(Shows::Terminal(1))
    );
    assert_eq!(counts, 0, "no count beside a name that is cut");
    assert!(all > 10, "{all} letters of the name");
    // Its eight letters are there at every size, from the smallest to the largest.
    table.says(0, "needs-you");
    table.pass(SECOND);
    for step in -11..=7 {
        let (red, all) = bar(&table);
        assert_eq!(red, 8, "needs you, at the step {step}");
        assert!(all > red, "and a part of the name, at the step {step}");
        table.cmd('=');
        table.pass(SECOND);
    }
}

#[test]
fn the_first_caller_is_brought_first_and_a_call_that_ends_leaves_no_light() {
    let mut table = terminals(3);
    table.says(1, "needs-you");
    table.now += SECOND;
    table.says(0, "needs-you");
    table.click([400.0, 14.0]);
    assert_eq!(table.desk.current(), Some(2), "the one that called first");
    table.says(0, "working");
    table.click([400.0, 14.0]);
    assert_eq!(table.desk.current(), Some(2));
}

#[test]
fn the_map_is_there_only_while_a_place_is_out_of_view_and_leads_to_it() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    split(&mut table, Key::Right);
    assert_eq!(table.over, None, "three fit: 2472 of 2560 points");
    split(&mut table, Key::Right);
    let [left, top, wide, high] = table.over.expect("a map");
    assert_eq!(
        (left + wide, top),
        (2_546.0, 44.0),
        "in the corner of the screen"
    );
    let frame = table.over_frame();
    assert!(frame.layers.iter().all(|layer| layer.tilt.is_none()));
    assert_eq!(table.desk.current(), Some(4));
    let resizes = table.shell(0).lock().unwrap().resizes;
    // Four places of 26 points with 4 between them, in the middle of its width.
    let first = (wide - 116.0) / 2.0 + 13.0;
    assert!(high < 80.0, "{high}");
    table.click_over([first, 18.0]);
    assert_eq!(table.desk.current(), Some(1), "the main one again");
    let root = table.desk.place_of_root();
    assert!(
        root[0] >= 0.0 && table.frame[0] + root[0] >= 0.0,
        "wholly in view"
    );
    assert_eq!(
        table.shell(0).lock().unwrap().resizes,
        resizes,
        "told no size"
    );
    assert!(table.over.is_some(), "now the last one is out of view");
    // In another app it goes, and comes back.
    table.desk.seen(Seen::Behind, table.now);
    table.turn();
    assert_eq!(table.over, None);
    table.desk.seen(Seen::InFront, table.now);
    table.turn();
    assert!(table.over.is_some());
    assert!(
        table
            .desk
            .cluster()
            .unwrap()
            .place(At { across: 3, down: 0 })
            .is_some()
    );
}

#[test]
fn nothing_opens_it_under_the_settings_or_a_menu_of_its_own() {
    let mut table = with_virtuals(1);
    table.cmd(',');
    table.cmd_wheel(RIGHT, -50.0);
    assert!(table.desk.drum().is_none());
    table.press(Key::Escape, "", Mods::NONE);
    table.right_click(RIGHT);
    let is_menu = |table: &Table| {
        let sheets = table.desk.sheets();
        sheets.iter().any(|sheet| {
            sheet
                .pieces
                .iter()
                .any(|one| matches!(one.act, Some(Act::Command(_))))
        })
    };
    assert!(is_menu(&table));
    table.cmd('j');
    assert!(
        !is_menu(&table),
        "the key closes the menu, and does what it does"
    );
    assert!(table.desk.drum().is_some());
}
