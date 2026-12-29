//! The drum that the operator calls for: Draken starts with it, a key and its icon bring it, it flies in with Draken on
//! its front, and what is taken from it.

use std::time::Duration;

use draken::desk::Order;
use draken::frame::{Frame, Paint, Quad};
use draken::front::Counts;
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::spin::{EMPTY, HELD, HELP};
use draken::turn::Shows;

use super::drum::{cards, quads};
use super::support::table::Table;

pub const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// The middle of the screen of the test in pixels of the window over it: there the called drum rests.
pub const MIDDLE: [f32; 2] = [1_280.0, 850.0];
/// The middle of the picture below the one in the middle, and of the one above it.
pub const BELOW: [f32; 2] = [1_280.0, 1_290.0];
pub const ABOVE: [f32; 2] = [1_280.0, 410.0];
/// The middles of the arrows: up and down on the left, up and down on the right. And of the words between them.
const UP: [[f32; 2]; 2] = [[655.0, 798.0], [1_904.0, 798.0]];
const DOWN: [[f32; 2]; 2] = [[655.0, 902.0], [1_904.0, 902.0]];
const WORDS: [[f32; 2]; 2] = [[655.0, 850.0], [1_904.0, 850.0]];
/// What the front and the first terminals are, in short.
const FRONT: Shows = Shows::Front;
const ONE: Shows = Shows::Terminal(1);
const TWO: Shows = Shows::Terminal(2);
const THREE: Shows = Shows::Terminal(3);
/// What Draken says when its front is taken while it has terminals.
const NO_TERMINAL: &str = "This is Draken: roll to a terminal, or Cmd T makes a new one";

/// Draken as it starts with the drum: no terminal, and the flight is over.
pub fn started() -> Table {
    let mut table = Table::new("start = \"drum\"");
    table.pass(2 * SECOND);
    table
}

/// So many terminals without splits, the last one in front, and the called drum open over them after its flight.
pub fn called(count: usize) -> Table {
    let mut table = Table::new("ask_save = false");
    for _ in 1..count {
        table.cmd('t');
        table.settle();
    }
    call(&mut table);
    table
}

/// Cmd Shift D, and the time of the flight.
pub fn call(table: &mut Table) {
    table.press(Key::Char('D'), "D", SHIFTED);
    table.pass(2 * SECOND);
}

pub fn chosen(table: &Table) -> Option<Shows> {
    table.desk.drum().and_then(|drum| drum.chosen())
}

/// Whether the drum that is open is the called one.
pub fn is_called(table: &Table) -> bool {
    table.desk.drum().is_some_and(|drum| drum.is_called())
}

/// Every picture of the drum, from the one in the middle downwards, once around.
fn ring(table: &mut Table) -> Vec<Shows> {
    let first = chosen(table);
    let mut all = Vec::new();
    while let Some(next) = chosen(table) {
        all.push(next);
        table.press(Key::Down, "", Mods::NONE);
        if chosen(table) == first {
            break;
        }
    }
    table.pass(SECOND);
    all
}

/// What the called drum goes through with these in it: outlines fill it up to six places behind the front, and one
/// stands after the last terminal in any case.
pub fn with_outlines(shown: &[Shows]) -> Vec<Shows> {
    let terminals = shown.iter().filter(|one| one.number().is_some()).count();
    let outlines = (0..6_usize.saturating_sub(terminals).max(1)).map(Shows::Empty);
    shown.iter().copied().chain(outlines).collect()
}

/// The left button goes down and comes up at a point of the window over the screen.
pub fn click(table: &mut Table, at: [f32; 2]) {
    table.click_over(at);
    table.desk.over_released(Button::Left, table.now);
    table.turn();
}

/// What a part of a frame says, by the count of its letters that are drawn as a notice is.
pub fn said(quads: &[Quad]) -> usize {
    let is_letter = |quad: &&Quad| quad.paint == Paint::Notice as u32;
    quads.iter().filter(is_letter).count()
}

/// How many letters a text has without its spaces.
fn letters(text: &str) -> usize {
    text.chars().filter(|letter| *letter != ' ').count()
}

/// The layers of a frame that are not tilted: the veil first, then what stands beside the drum.
pub fn flat(frame: &Frame) -> Vec<&[Quad]> {
    let flat = frame.layers.iter().filter(|layer| layer.tilt.is_none());
    flat.map(|layer| quads(frame, layer)).collect()
}

/// The picture in the middle of the frame over the screen: where its middle is, and the quads it is drawn with.
pub fn nearest(frame: &Frame) -> ([f32; 2], &[Quad]) {
    let cards = cards(frame);
    let (_, layer) = cards.last().expect("a picture");
    (layer.tilt.expect("a picture").middle, quads(frame, layer))
}

/// How high the ground of the picture in the middle is, and how high the first letter of its front.
fn sizes(table: &mut Table) -> [f32; 2] {
    table.pass(SECOND);
    let frame = table.over_frame();
    let (_, quads) = nearest(&frame);
    let ground = quads.iter().find(|quad| quad.ink[3] == 255).unwrap();
    let letter = quads
        .iter()
        .find(|quad| quad.paint == Paint::Notice as u32)
        .unwrap();
    [ground.place[3], letter.place[3]]
}

#[test]
fn it_starts_with_the_called_drum_and_no_terminal_or_with_a_terminal_as_the_settings_say() {
    let mut table = started();
    assert_eq!(table.desk.roots().count(), 0);
    assert_eq!(table.world.calls("start_shell"), 0, "no shell is ordered");
    assert!(is_called(&table));
    let alone = with_outlines(&[FRONT]);
    assert_eq!(alone.len(), 7, "the front and six outlines");
    assert_eq!(ring(&mut table), alone);
    assert!(table.frame().quads.is_empty(), "the window shows nothing");

    let table = Table::new("start = \"terminal\"");
    assert_eq!(table.desk.roots().collect::<Vec<_>>(), [1]);
    assert!(table.desk.drum().is_none());

    // A value that is none of the two is named, and Draken runs on the drum: there the line is read.
    let mut table = Table::new("start = \"window\"");
    let named = "Settings: start one of: drum, terminal";
    assert_eq!(table.notice().as_deref(), Some(named));
    table.pass(2 * SECOND);
    let frame = table.over_frame();
    // Its letters without the spaces, and "spin me" on both sides: the drum always has something to turn to.
    assert_eq!(said(flat(&frame)[1]), 12 + 33);
    assert_eq!(ring(&mut table), with_outlines(&[FRONT]));
    assert_eq!(table.desk.roots().count(), 0);
}

#[test]
fn cmd_shift_d_calls_it_over_a_terminal_over_a_split_and_while_all_are_hidden() {
    let mut table = called(2);
    assert!(is_called(&table));
    let both = with_outlines(&[FRONT, TWO, ONE]);
    assert_eq!(both.len(), 7, "the front, two terminals and four outlines");
    assert_eq!(ring(&mut table), both, "the front first");
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.drum().is_none());

    // A split is no terminal of the list: the ring is the same with one selected.
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    assert_eq!(table.desk.current(), Some(3));
    call(&mut table);
    assert_eq!(ring(&mut table), both);
    table.press(Key::Escape, "", Mods::NONE);

    // With all hidden the keys call it too, and leaving it sends Draken out of sight again.
    table.desk.go_away(table.now);
    table.turn();
    table.orders.clear();
    call(&mut table);
    assert_eq!(ring(&mut table), both);
    table.press(Key::Escape, "", Mods::NONE);
    table.settle();
    assert_eq!(table.orders, [Order::Away]);
}

#[test]
fn the_key_opens_none_over_another_drum_a_question_or_a_held_mouse() {
    // The drum of the terminals is open, held by Cmd: it stays the one it is.
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.press(Key::Char('J'), "J", SHIFTED);
    table.press(Key::Char('D'), "D", SHIFTED);
    assert_eq!(
        (is_called(&table), chosen(&table)),
        (false, Some(ONE)),
        "the drum of issue 28"
    );
    table.press(Key::Escape, "", Mods::CMD);

    // A question waits for its answer.
    table.type_text("b");
    table.cmd('w');
    assert!(table.desk.question().is_some());
    table.press(Key::Char('D'), "D", SHIFTED);
    assert!(table.desk.drum().is_none(), "a question is asked");
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.desk.question(), None);

    // The mouse holds a selection.
    table.point([400.0, 300.0]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.press(Key::Char('D'), "D", SHIFTED);
    assert!(table.desk.drum().is_none(), "the mouse holds something");
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    call(&mut table);
    assert!(is_called(&table));
}

#[test]
fn the_icon_in_the_dock_calls_it_while_terminals_are_displayed() {
    let mut table = Table::new("ask_save = false");
    table.cmd('t');
    table.settle();
    table.desk.dock_clicked(table.now);
    assert!(is_called(&table));
    assert!(table.desk.drum().unwrap().flies(table.now), "it flies in");
    table.pass(2 * SECOND);
    let both = with_outlines(&[FRONT, TWO, ONE]);
    assert_eq!(ring(&mut table), both, "the front first");
    assert_eq!(table.desk.roots().count(), 2, "none is hidden");
}

#[test]
fn the_icon_in_the_dock_leaves_an_open_drum_as_it_is() {
    // The called drum, turned to a terminal and at rest: no second flight, and it stays where it was turned to.
    let mut table = called(2);
    table.press(Key::Down, "", Mods::NONE);
    table.pass(SECOND);
    assert_eq!(chosen(&table), Some(TWO));
    table.desk.dock_clicked(table.now);
    assert_eq!((is_called(&table), chosen(&table)), (true, Some(TWO)));
    assert!(!table.desk.drum().unwrap().flies(table.now));
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.drum().is_none());

    // The drum of the terminals, held by Cmd: it stays the one it is.
    table.press(Key::Char('J'), "J", SHIFTED);
    table.desk.dock_clicked(table.now);
    assert_eq!(
        (is_called(&table), chosen(&table)),
        (false, Some(ONE)),
        "the drum of issue 28"
    );
}

#[test]
fn the_icon_in_the_dock_opens_none_over_a_question_and_one_when_all_are_hidden() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.type_text("b");
    table.cmd('w');
    assert!(table.desk.question().is_some());
    table.desk.dock_clicked(table.now);
    assert!(table.desk.drum().is_none(), "a question is asked");
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.desk.question(), None);

    // With all hidden the click opens none by itself: the keys that the Mac gives back call it, and then there is one.
    table.desk.go_away(table.now);
    table.turn();
    table.desk.dock_clicked(table.now);
    table.turn();
    assert!(table.desk.drum().is_none());
    table.desk.called();
    table.desk.dock_clicked(table.now);
    table.pass(2 * SECOND);
    assert!(is_called(&table));
    table.desk.dock_clicked(table.now);
    assert!(
        !table.desk.drum().unwrap().flies(table.now),
        "one drum, not two"
    );
    assert_eq!(ring(&mut table), with_outlines(&[FRONT, TWO, ONE]));
}

#[test]
fn it_flies_in_from_a_corner_growing_while_the_screen_darkens_and_has_its_arrows_after() {
    let mut table = Table::new("monster_moves = false");
    table.press(Key::Char('D'), "D", SHIFTED);
    let seen = |table: &Table| {
        let frame = table.over_frame();
        let flats = flat(&frame);
        let cards = cards(&frame);
        let (_, layer) = cards.last().unwrap();
        let scale = (layer.scale * 1_000.0).round() / 1_000.0;
        (flats.len(), flats[0][0].ink[3], layer.at, scale)
    };
    // It begins at the right top of the screen, as chance has it here, at 0.03 of its size, and nothing is dark yet.
    assert_eq!(seen(&table), (1, 0, [2_521.6, -25.5], 0.03));
    // The front with its octopus, which stands still in this test: what differs is its mood alone.
    let octopus = |table: &Table| {
        let frame = table.over_frame();
        let (_, quads) = nearest(&frame);
        let always = |quad: &&Quad| quad.paint == Paint::Always as u32;
        let drawn = quads.iter().filter(always);
        drawn.map(|quad| (quad.place, quad.ink)).collect::<Vec<_>>()
    };
    let working = octopus(&table);
    // After 500 of its 1250 ms it has come 0.784 of the way, and the screen is so dark.
    table.pass(Duration::from_millis(500));
    let (flats, veil, at, scale) = seen(&table);
    assert_eq!((flats, veil, scale), (1, 138, 0.79), "no arrows yet");
    assert!(at[0] > 0.0 && at[0] < 2_521.6, "{at:?}");
    table.pass(Duration::from_millis(750));
    table.pass(SECOND);
    assert_eq!(seen(&table), (2, 176, [0.0, 0.0], 1.0), "with its arrows");
    assert_eq!(chosen(&table), Some(FRONT), "the front in the middle");
    // The octopus worked while it flew, and is ready now: so many of its rectangles are others.
    let ready = octopus(&table);
    let others = working
        .iter()
        .zip(&ready)
        .filter(|(one, other)| one != other);
    assert_eq!((working.len(), ready.len(), others.count()), (198, 198, 6));
}

#[test]
fn the_front_has_draken_its_names_the_phrase_of_the_day_and_the_report() {
    // Draken, AI 大师, 孙子 Sun Tzu, the phrase of day 9 in its marks, and "3 terminals · 0 splits · 2 virtual": the
    // window displays one of the three.
    let table = called(3);
    let counted = Counts {
        terminals: 3,
        splits: 0,
        virtuals: 2,
    };
    assert_eq!(table.desk.counts(&[]), counted);
    let frame = table.over_frame();
    let (middle, quads) = nearest(&frame);
    assert_eq!(middle, MIDDLE);
    // And the last line, "Right click: the menu · ⌘ T: new tab", which has 28 letters.
    assert_eq!(said(quads), 6 + 4 + 8 + 24 + 27 + 28);
    let white = |quad: &&Quad| quad.paint == Paint::Notice as u32 && quad.ink[..3] == [255; 3];
    let whites = quads.iter().filter(white).count();
    assert_eq!(whites, 6 + 24, "Draken and the phrase, in white");
    // The terminals have no line of it, and an outline has nothing in it: two outlines are seen above the front and
    // two terminals below it, from the farthest to the nearest.
    let cards = cards(&frame);
    let others: Vec<(f32, usize)> = cards[..4]
        .iter()
        .map(|(at, layer)| (*at, said(super::drum::quads(&frame, layer))))
        .collect();
    assert_eq!(others, [(-2.0, 0), (2.0, 31), (-1.0, 0), (1.0, 31)]);

    // With splits, a virtual one counted, and one terminal out of sight behind the other: "2 terminals · 2 splits · 2 virtual".
    let mut table = Table::new("");
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    table.cmd('b');
    table.settle();
    table.cmd('t');
    table.settle();
    call(&mut table);
    let counted = Counts {
        terminals: 2,
        splits: 2,
        virtuals: 2,
    };
    assert_eq!(table.desk.counts(&[]), counted);
    let frame = table.over_frame();
    assert_eq!(said(nearest(&frame).1), 6 + 4 + 8 + 24 + 27 + 28);

    // With none: "No terminal yet · Return or a click makes one".
    let table = started();
    assert_eq!(table.desk.counts(&[]), Counts::default());
    let frame = table.over_frame();
    assert_eq!(said(nearest(&frame).1), 6 + 4 + 8 + 24 + 36 + 28);
}

/// How many letters the picture of the front has, at so many pictures from the middle, once the drum rests.
fn said_on_front(table: &mut Table, away: f32) -> usize {
    table.pass(SECOND);
    let frame = table.over_frame();
    let cards = cards(&frame);
    let is_there = |(at, _): &&(f32, &draken::frame::Layer)| (at - away).abs() < 0.01;
    let (_, layer) = cards.iter().find(is_there).expect("the front");
    said(quads(&frame, layer))
}

#[test]
fn every_turn_of_the_drum_gives_the_front_the_next_phrase_and_a_turn_back_does_too() {
    // Draken 6, AI 大师 4, 孙子 Sun Tzu 8, "3 terminals · 0 splits · 2 virtual" 27, the last line 28: 73 letters beside
    // the phrase in its two marks. The phrases of the days 9, 10 and 11 have 22, 63 and 67 letters.
    let beside = 6 + 4 + 8 + 27 + 28;
    let mut table = called(3);
    assert_eq!(table.desk.phrase(), "In war, speed comes first.");
    assert_eq!(said_on_front(&mut table, 0.0), beside + 22 + 2, "day 9");
    // One step down: the front stands one above the middle, and says the phrase of day 10.
    table.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(THREE));
    assert_eq!(said_on_front(&mut table, -1.0), beside + 63 + 2, "day 10");
    // The step back up is a turn too: the front is in the middle again, with the phrase of day 11 and not of day 9.
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(FRONT));
    assert_eq!(said_on_front(&mut table, 0.0), beside + 67 + 2, "day 11");
    let eleventh =
        "A plain, quick campaign has been heard of. A clever, long one has never been seen.";
    assert_eq!(table.desk.phrase(), eleventh);
    // Closed and called again it goes on from there: the flight is no turn.
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.drum().is_none());
    assert_eq!(table.desk.phrase(), eleventh, "while no drum is open");
    call(&mut table);
    assert_eq!(chosen(&table), Some(FRONT));
    assert_eq!(
        said_on_front(&mut table, 0.0),
        beside + 67 + 2,
        "still day 11"
    );
    // And the drum of the terminals, which has no front, turns the same drum: one turn more.
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Char('J'), "J", SHIFTED);
    table.pass(SECOND);
    assert!(table.desk.drum().is_some_and(|drum| !drum.is_called()));
    table.press(Key::Escape, "", Mods::NONE);
    call(&mut table);
    assert_eq!(said_on_front(&mut table, 0.0), beside + 52 + 2, "day 12");
}

#[test]
fn the_ring_has_the_front_and_every_terminal_once_and_one_that_closes_leaves_it() {
    assert_eq!(ring(&mut started()), with_outlines(&[FRONT]));
    assert_eq!(ring(&mut called(1)), with_outlines(&[FRONT, ONE]));
    let mut table = called(4);
    let four = Shows::Terminal(4);
    let all = with_outlines(&[FRONT, four, THREE, TWO, ONE]);
    assert_eq!(all[5..], [Shows::Empty(0), Shows::Empty(1)], "two outlines");
    assert_eq!(ring(&mut table), all);
    // Each is there once, with as many as fit beside the one in the middle.
    let frame = table.over_frame();
    let seen: Vec<f32> = cards(&frame).iter().map(|(at, _)| *at).collect();
    assert_eq!(seen, [-2.0, 2.0, -1.0, 1.0, 0.0]);
    // The program of the second one ends, and nothing asks: it leaves the drum, which stays open.
    table.ends(1, Some(0));
    table.pass(SECOND);
    assert!(is_called(&table));
    let left = with_outlines(&[FRONT, four, THREE, ONE]);
    assert_eq!(
        left.len(),
        7,
        "an outline more, in the place of the one that closed"
    );
    assert_eq!(ring(&mut table), left);
}

#[test]
fn an_arrow_turns_one_picture_on_either_side_and_the_words_do_nothing() {
    let mut table = called(2);
    for side in 0..2 {
        click(&mut table, DOWN[side]);
        assert_eq!(chosen(&table), Some(TWO), "down {side}");
        table.pass(SECOND);
        click(&mut table, UP[side]);
        assert_eq!(chosen(&table), Some(FRONT), "up {side}");
        table.pass(SECOND);
        click(&mut table, WORDS[side]);
        assert_eq!(chosen(&table), Some(FRONT), "the words {side}");
        assert!(is_called(&table), "nothing is taken, and it stays open");
    }
    assert_eq!(table.desk.current(), Some(2), "nothing was taken");
    // The right button does nothing on an arrow and on the words: it turns nothing and opens no menu.
    table.desk.over_pressed(DOWN[0], Button::Right, table.now);
    table.desk.over_pressed(WORDS[0], Button::Right, table.now);
    assert_eq!(chosen(&table), Some(FRONT));
    assert!(table.desk.sheets().is_empty() && is_called(&table));
    // A click right beside an arrow is one beside the pictures: it closes.
    click(&mut table, [UP[0][0] - 40.0, UP[0][1]]);
    assert!(table.desk.drum().is_none());

    // So is one in the corner of its square: the button is round.
    call(&mut table);
    click(&mut table, [UP[0][0] - 19.0, 787.0]);
    assert!(table.desk.drum().is_none());
}

#[test]
fn a_drum_that_flies_and_one_of_issue_28_have_no_arrows() {
    let mut table = called(2);
    table.press(Key::Escape, "", Mods::NONE);
    // While it flies it has no arrows: a click where they will stand closes it.
    table.press(Key::Char('D'), "D", SHIFTED);
    table.pass(Duration::from_millis(300));
    assert_eq!(flat(&table.over_frame()).len(), 1, "the veil alone");
    click(&mut table, DOWN[0]);
    assert!(table.desk.drum().is_none());

    // The drums of issue 28 have none, but a bar of help: a click there closes them, as before.
    table.press(Key::Char('J'), "J", SHIFTED);
    table.pass(SECOND);
    let frame = table.over_frame();
    assert_eq!(flat(&frame).len(), 2, "the veil and the bar");
    assert_eq!(said(flat(&frame)[1]), letters(HELD));
    table.click_over(DOWN[0]);
    assert!(table.desk.drum().is_none());
}

#[test]
fn the_bar_says_what_can_be_done_with_the_one_in_the_middle_and_stands_clear_of_it() {
    let mut table = called(1);
    let bar = |table: &Table| {
        let frame = table.over_frame();
        let quads = flat(&frame)[1].to_vec();
        let ground = quads
            .iter()
            .rfind(|quad| quad.ink[..3] == [0xdf, 0xe9, 0xf2] && quad.place[2] > 100.0);
        let [_, top, _, _] = ground.unwrap().place;
        (said(&quads) - 12, top)
    };
    assert_eq!(bar(&table).0, letters(HELP));
    // An outline in the middle: two steps down, after the one terminal.
    for wanted in [HELP, EMPTY] {
        table.press(Key::Down, "", Mods::NONE);
        table.pass(SECOND);
        assert_eq!(bar(&table).0, letters(wanted), "{:?}", chosen(&table));
    }
    // At every size the bar is below the picture in the middle.
    for _ in 0..12 {
        table.cmd('-');
    }
    for _ in 0..19 {
        table.pass(SECOND);
        let frame = table.over_frame();
        let (middle, quads) = nearest(&frame);
        let ground = quads.iter().find(|quad| quad.ink[3] == 255).unwrap();
        let foot = middle[1] + ground.place[3] / 2.0;
        assert!(bar(&table).1 > foot, "{foot}: {:?}", bar(&table));
        table.cmd('=');
    }
}

#[test]
fn at_the_smallest_size_the_front_says_only_what_has_letters_of_nine_points() {
    let mut table = Table::new("");
    table.desk.stands_on([0.0, 30.0, 1_400.0, 875.0]);
    call(&mut table);
    let on_front = |table: &Table| said(nearest(&table.over_frame()).1);
    // "1 terminal · 0 splits · 0 virtual".
    assert_eq!(on_front(&table), 6 + 4 + 8 + 24 + 26 + 28);
    for _ in 0..12 {
        table.cmd('-');
    }
    table.pass(SECOND);
    assert_eq!(on_front(&table), 6 + 8 + 26, "Draken, Sun Tzu, the counts");
}

#[test]
fn the_front_makes_a_terminal_when_there_is_none_and_else_says_what_it_is() {
    // Return on the front with no terminal.
    let mut table = started();
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(table.desk.roots().collect::<Vec<_>>(), [1]);
    assert!(table.desk.drum().is_none());
    assert!(!table.desk.is_away());
    // A click on it does the same.
    let mut table = started();
    click(&mut table, MIDDLE);
    table.settle();
    assert_eq!(table.desk.roots().collect::<Vec<_>>(), [1]);
    assert!(table.desk.drum().is_none());

    // With terminals nothing is taken, the drum stays, and the line is said where it is read: on the drum's window.
    let mut table = called(2);
    let lines = |table: &Table| said(flat(&table.over_frame())[1]);
    let help = 12 + letters(HELP);
    assert_eq!(lines(&table), help, "spin me, twice, and the bar of help");
    table.press(Key::Return, "\r", Mods::NONE);
    assert_eq!(table.notice().as_deref(), Some(NO_TERMINAL));
    assert_eq!((is_called(&table), chosen(&table)), (true, Some(FRONT)));
    assert_eq!(table.desk.current(), Some(2));
    table.pass(SECOND / 10);
    assert_eq!(lines(&table), 12 + 47, "the line in its place");
    // The line goes when its time is over.
    table.pass(10 * SECOND);
    assert_eq!((table.notice(), lines(&table)), (None, help));
    // A click on the front, also when it is not in the middle.
    table.press(Key::Down, "", Mods::NONE);
    table.pass(SECOND);
    click(&mut table, ABOVE);
    assert_eq!(table.notice().as_deref(), Some(NO_TERMINAL));
    assert_eq!((is_called(&table), chosen(&table)), (true, Some(TWO)));
}

#[test]
fn cmd_t_on_it_makes_a_terminal_and_escape_or_a_click_beside_change_nothing() {
    // With none.
    let mut table = started();
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.roots().collect::<Vec<_>>(), [1]);
    assert!(table.desk.drum().is_none() && !table.desk.is_away());
    // With one displayed: the new one stands in front of it, in the same window.
    call(&mut table);
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.roots().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(table.desk.shows_root(), Some(2));
    assert!(table.desk.drum().is_none());

    // Escape and a click beside the pictures: with one displayed nothing changes, and Draken stays in sight.
    table.orders.clear();
    call(&mut table);
    table.press(Key::Escape, "", Mods::NONE);
    table.settle();
    call(&mut table);
    click(&mut table, [100.0, 100.0]);
    table.settle();
    assert!(table.desk.drum().is_none());
    assert_eq!(table.desk.shows_root(), Some(2));
    assert_eq!(table.orders, [], "nothing is ordered");

    // With none displayed Draken goes out of sight, also when it has no terminal at all.
    let mut table = started();
    table.orders.clear();
    table.press(Key::Escape, "", Mods::NONE);
    table.settle();
    assert_eq!(table.orders, [Order::Away]);
    let mut table = started();
    table.orders.clear();
    click(&mut table, [100.0, 100.0]);
    table.settle();
    assert_eq!(table.orders, [Order::Away]);
}

#[test]
fn a_click_takes_a_picture_and_a_move_of_more_than_four_points_drags_the_drum() {
    let mut table = called(2);
    // Pressed and let go: taken. The one below the front is the terminal used last.
    click(&mut table, BELOW);
    assert_eq!(
        (table.desk.drum().is_some(), table.desk.current()),
        (false, Some(2))
    );
    // Pressed, moved 3 points and let go: taken too.
    table.cmd('1');
    table.settle();
    call(&mut table);
    assert_eq!(ring(&mut table), with_outlines(&[FRONT, ONE, TWO]));
    table.click_over(BELOW);
    table.desk.over_moved([BELOW[0] + 3.0, BELOW[1]], table.now);
    table.desk.over_released(Button::Left, table.now);
    table.turn();
    assert_eq!(
        (table.desk.drum().is_some(), table.desk.current()),
        (false, Some(1))
    );

    // Pressed and moved 5 points: the drum goes with the mouse, and on with it.
    call(&mut table);
    let middle = |table: &mut Table| {
        table.pass(SECOND / 10);
        nearest(&table.over_frame()).0
    };
    assert_eq!(middle(&mut table), MIDDLE);
    table.click_over(BELOW);
    table.desk.over_moved([BELOW[0] + 5.0, BELOW[1]], table.now);
    assert_eq!(middle(&mut table), [1_285.0, 850.0]);
    table
        .desk
        .over_moved([BELOW[0] + 105.0, BELOW[1] - 50.0], table.now);
    assert_eq!(middle(&mut table), [1_385.0, 800.0]);
    // The button comes up: nothing is taken, and it stays where it was dragged to.
    table.desk.over_released(Button::Left, table.now);
    table.turn();
    assert_eq!((is_called(&table), chosen(&table)), (true, Some(FRONT)));
    assert_eq!(middle(&mut table), [1_385.0, 800.0]);
    // Its arrows went with it.
    click(&mut table, [DOWN[0][0] + 105.0, DOWN[0][1] - 50.0]);
    assert_eq!(chosen(&table), Some(ONE));
    // The next one stands in the middle again.
    table.press(Key::Escape, "", Mods::NONE);
    call(&mut table);
    assert_eq!(middle(&mut table), MIDDLE);

    // A press beside the pictures closes it, and a move after that drags nothing.
    table.click_over([100.0, 100.0]);
    table.desk.over_moved([300.0, 300.0], table.now);
    table.desk.over_released(Button::Left, table.now);
    table.turn();
    assert!(table.desk.drum().is_none());
    assert_eq!(table.desk.current(), Some(1));
}

#[test]
fn cmd_plus_and_minus_size_it_with_its_front_also_when_no_terminal_is_there() {
    let mut table = started();
    let first = sizes(&mut table);
    let mut smaller = Vec::new();
    for _ in 0..12 {
        table.cmd('-');
        smaller.push(sizes(&mut table)[0]);
    }
    assert_eq!(
        first,
        [612.0, 74.0],
        "0.36 of the 1700 pixels of the screen"
    );
    // The eleventh step ends at 0.135 of the screen, half of the smallest of before, which was the third.
    let wanted = [
        556.0, 506.0, 460.0, 418.0, 380.0, 345.0, 314.0, 286.0, 260.0, 236.0, 230.0, 230.0,
    ];
    assert_eq!(smaller, wanted, "eleven steps, and no further");
    table.cmd('0');
    assert_eq!(sizes(&mut table), [612.0, 74.0], "as at first");
    let mut larger = Vec::new();
    for _ in 0..8 {
        table.cmd('+');
        larger.push(sizes(&mut table)[0]);
    }
    assert_eq!(
        larger,
        [673.0, 741.0, 815.0, 896.0, 986.0, 1_084.0, 1_193.0, 1_193.0],
        "seven steps, and no further"
    );
    assert_eq!(chosen(&table), Some(FRONT), "it turns to no other");
    // It keeps its size for the next call, and there is one drum: opened with Cmd Shift J it has that size too.
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    call(&mut table);
    assert_eq!(sizes(&mut table)[0], 1_193.0);
    table.press(Key::Escape, "", Mods::NONE);
    table.cmd('t');
    table.settle();
    table.press(Key::Char('J'), "J", SHIFTED);
    assert_eq!(super::drum::high(&mut table), 1_193.0);
    // The size is the parameter drum_steps, and is remembered with the look for the next start.
    assert_eq!(table.desk.config().drum_steps, 7);
    table.pass(2 * SECOND);
    table.settle();
    let look = table.world.state.lock().unwrap().look.clone();
    let look = look.unwrap_or_default();
    assert!(look.contains("drum_steps = 7"), "{look}");
}

#[test]
fn the_wheel_rolls_it_and_letting_go_of_cmd_takes_nothing() {
    let mut table = called(2);
    // A picture is 40 points of the wheel.
    table.desk.wheel(-40.0, Mods::NONE, table.now);
    table.turn();
    assert_eq!(chosen(&table), Some(TWO));
    table.pass(SECOND);
    assert_eq!(chosen(&table), Some(TWO), "it takes nothing by itself");
    // With Cmd held it rolls as well, and is no drum that Cmd holds: letting go takes nothing.
    table.desk.wheel(-40.0, Mods::CMD, table.now);
    table.turn();
    assert_eq!(chosen(&table), Some(ONE));
    table.let_go();
    table.pass(SECOND);
    assert_eq!((is_called(&table), chosen(&table)), (true, Some(ONE)));
    assert_eq!(table.desk.current(), Some(2), "nothing was taken");
}

#[test]
fn the_plus_of_a_keyboard_which_is_shift_with_the_equals_key_sizes_it_too() {
    let mut table = called(2);
    assert_eq!(sizes(&mut table), [612.0, 74.0]);
    table.press(Key::Char('='), "+", SHIFTED);
    assert_eq!(sizes(&mut table)[0], 673.0, "one step larger");
    table.cmd('-');
    assert_eq!(sizes(&mut table)[0], 612.0, "and back");
}
