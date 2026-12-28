//! A cluster of work: splitting in every direction, virtual splits, selecting, closing, and the window around it.

use std::time::Duration;

use draken::cluster::{At, Toward};
use draken::config::Kind;
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::{Scroll, Size};

use super::support::table::{PLACE, SCREEN, Table};
use super::support::world::Goes;

const BOTH: Mods = Mods::CMD.with(Mods::OPTION);
const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
const SECOND: Duration = Duration::from_secs(1); // constant: some frames
const LEFT: f32 = PLACE[0];
const TOP: f32 = PLACE[1];
const WIDE: f32 = PLACE[2];
const HIGH: f32 = PLACE[3];
const ARROWS: [(Toward, Key, [f32; 2]); 4] = [
    (Toward::Up, Key::Up, [0.0, -1.0]),
    (Toward::Down, Key::Down, [0.0, 1.0]),
    (Toward::Left, Key::Left, [-1.0, 0.0]),
    (Toward::Right, Key::Right, [1.0, 0.0]),
];

fn split(table: &mut Table, key: Key) {
    table.press(key, "", SHIFTED);
    table.settle();
}

fn size(table: &Table, index: usize) -> Size {
    table.shell(index).lock().unwrap().size.unwrap()
}

fn sizes(table: &Table) -> Vec<Size> {
    let count = table.world.state.lock().unwrap().shells.len();
    (0..count).map(|index| size(table, index)).collect()
}

/// Where the split of a terminal lies on the screen of the Mac, in points.
fn on_screen(table: &mut Table, number: u8) -> [f32; 2] {
    let at = table.desk.cluster().unwrap().place_of(number).unwrap().at;
    let root = table.desk.place_of_root();
    let [across, down] = [at.across, at.down].map(draken::layout::places);
    let [wide, high] = [WIDE, HIGH];
    let [left, top, ..] = table.frame;
    [left + root[0] + across * wide, top + root[1] + down * high]
}

/// What a terminal was started with: the folder of its order.
fn folder(table: &Table, index: usize) -> Option<String> {
    let shell = table.shell(index);
    let order = shell.lock().unwrap().order.clone().unwrap();
    order.folder.map(|folder| folder.display().to_string())
}

#[test]
fn a_split_in_each_direction_is_as_large_and_nothing_else_changes() {
    for (toward, key, [x, y]) in ARROWS {
        let mut table = Table::new("");
        table.says(0, "end:0");
        table.says(0, "at:/tmp/my shöp; echo/");
        for char in ['l', 'm', '=', '['] {
            table.cmd(char);
        }
        table.settle();
        let look = table.desk.terminal(1).unwrap().look;
        let (before, resizes) = (size(&table, 0), table.shell(0).lock().unwrap().resizes);
        split(&mut table, key);
        assert_eq!(table.seen(), [1, 2]);
        assert_eq!(table.desk.current(), Some(2), "the new one has the keys");
        assert_eq!(sizes(&table), [before, before], "{toward:?}");
        assert_eq!(
            table.shell(0).lock().unwrap().resizes,
            resizes,
            "told nothing"
        );
        // As much larger as one place, on the side of the new one; what was there stays.
        let [left, top] = [LEFT + x.min(0.0) * WIDE, TOP + y.min(0.0) * HIGH];
        let window = [left, top, WIDE * (1.0 + x.abs()), HIGH * (1.0 + y.abs())];
        assert_eq!(table.frames_ordered, [window], "{toward:?}");
        assert_eq!(on_screen(&mut table, 1), [LEFT, TOP]);
        assert_eq!(on_screen(&mut table, 2), [LEFT + x * WIDE, TOP + y * HIGH]);
        // It has everything of the one it comes from.
        let new = table.desk.terminal(2).unwrap();
        assert_eq!((new.look, new.print.points), (look, 16.0), "{toward:?}");
        assert_eq!(folder(&table, 1).as_deref(), Some("/tmp/my shöp; echo"));
        table.type_text("x");
        assert_eq!((table.sent(0), table.sent(1)), (String::new(), "x".into()));
    }
}

#[test]
fn it_inherits_from_the_one_that_was_selected_last_and_a_new_terminal_does_too() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    table.cmd('m');
    split(&mut table, Key::Down);
    let monster = |table: &Table, number| table.desk.terminal(number).unwrap().look.monster;
    assert_ne!(monster(&table, 1), monster(&table, 2));
    assert_eq!(monster(&table, 3), monster(&table, 2));
    table.cmd('1');
    table.says(0, "at:/tmp/one/");
    split(&mut table, Key::Left);
    assert_eq!(
        monster(&table, 4),
        monster(&table, 1),
        "the one selected last"
    );
    assert_eq!(folder(&table, 3).as_deref(), Some("/tmp/one"));
    table.cmd('2');
    table.says(1, "at:/tmp/two/");
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.order(), [5, 1]);
    assert_eq!(monster(&table, 5), monster(&table, 2));
    assert_eq!(folder(&table, 4).as_deref(), Some("/tmp/two"));
}

#[test]
fn above_the_right_one_and_right_of_the_upper_one_are_one_place() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    split(&mut table, Key::Up);
    table.cmd('1');
    split(&mut table, Key::Up);
    assert_eq!(table.seen(), [1, 2, 3, 4]);
    let before = sizes(&table);
    split(&mut table, Key::Right);
    assert_eq!(table.seen(), [1, 2, 3, 4], "nothing is added");
    assert_eq!(
        table.notice().as_deref(),
        Some("A split stands there: Cmd B adds a virtual one behind it")
    );
    assert_eq!(sizes(&table), before);
    assert_eq!(table.frame, [LEFT, TOP - HIGH, 2.0 * WIDE, 2.0 * HIGH]);
    assert!(!table.desk.has_gaps());
}

#[test]
fn a_virtual_split_takes_the_place_and_the_other_runs_on_behind_it() {
    let mut table = Table::new("");
    table.cmd('b');
    assert_eq!(
        table.notice().as_deref(),
        Some("A virtual split needs a split: Cmd T makes a new terminal")
    );
    assert_eq!(table.world.state.lock().unwrap().shells.len(), 1);
    split(&mut table, Key::Right);
    let (frame, before) = (table.frame, size(&table, 1));
    table.cmd('b');
    table.settle();
    assert_eq!(table.seen(), [1, 3]);
    assert_eq!(table.frame, frame, "the window stays");
    assert_eq!(sizes(&table), [before; 3]);
    let ring = |table: &Table| {
        let cluster = table.desk.cluster().unwrap();
        cluster.place_of(2).unwrap().ring().to_vec()
    };
    assert_eq!(ring(&table), [3, 2], "the old one is the next");
    table.show(1, &["still here"]);
    table.pass(SECOND);
    table.cmd('2');
    table.pass(SECOND);
    assert_eq!(table.seen(), [1, 2], "its number brings it back");
    let shown = table
        .desk
        .terminal(2)
        .unwrap()
        .screen
        .lines()
        .next()
        .unwrap();
    let text: String = shown.iter().map(|cell| cell.char).collect();
    assert!(text.starts_with("still here"), "{text}");
}

#[test]
fn the_window_moves_only_as_far_as_the_screen_makes_it() {
    // No room on the right: what is there goes to the left, as far as is needed.
    let mut table = Table::new("");
    table.frame = [1_600.0, TOP, WIDE, HIGH];
    table.desk.moved([1_600.0, TOP]);
    split(&mut table, Key::Right);
    assert_eq!(table.frame, [2_560.0 - 2.0 * WIDE, TOP, 2.0 * WIDE, HIGH]);
    // A third one fits too, a fourth one does not: the window fills the screen across and shows the new one.
    split(&mut table, Key::Right);
    assert_eq!(table.frame, [2_560.0 - 3.0 * WIDE, TOP, 3.0 * WIDE, HIGH]);
    let before = sizes(&table);
    split(&mut table, Key::Right);
    assert_eq!(table.frame, [0.0, TOP, 2_560.0, HIGH]);
    assert_eq!(on_screen(&mut table, 4), [2_560.0 - WIDE, TOP]);
    assert_eq!(sizes(&table)[..3], before[..], "sliding changes no size");
    // The first one is wholly in view as soon as it is selected.
    table.cmd('1');
    assert_eq!(on_screen(&mut table, 1), [0.0, TOP]);
    assert_eq!(table.frame, [0.0, TOP, 2_560.0, HIGH]);
    // Up and down it is the same, below the menu bar.
    let mut table = Table::new("");
    for _ in 0..3 {
        split(&mut table, Key::Up);
    }
    assert_eq!(table.frame, [LEFT, SCREEN[1], WIDE, SCREEN[3]]);
    assert_eq!(on_screen(&mut table, 4), [LEFT, SCREEN[1]]);
}

#[test]
fn another_terminal_stands_where_the_first_one_did_and_comes_back_as_it_was() {
    let mut table = Table::new("");
    split(&mut table, Key::Left);
    split(&mut table, Key::Up);
    let whole = table.frame;
    table.cmd('t');
    table.settle();
    assert_eq!(table.frame, PLACE);
    assert_eq!(table.seen(), [4]);
    table.cmd('1');
    assert_eq!((table.frame, table.desk.current()), (whole, Some(1)));
    table.cmd('4');
    table.cmd('2');
    assert_eq!((table.frame, table.seen()), (whole, vec![1, 2, 3]));
    // The operator moves the window: the others come along.
    table.frame = [whole[0] + 50.0, whole[1] - 20.0, whole[2], whole[3]];
    table.desk.moved([table.frame[0], table.frame[1]]);
    table.cmd('4');
    assert_eq!(table.frame, [LEFT + 50.0, TOP - 20.0, WIDE, HIGH]);
}

#[test]
fn a_terminal_without_splits_never_moves_its_window() {
    let mut table = Table::new("");
    table.desk.moved([-300.0, 900.0]);
    for char in ['t', 't', '1', '3', 'w'] {
        table.cmd(char);
        table.settle();
    }
    assert!(
        table.frames_ordered.is_empty(),
        "{:?}",
        table.frames_ordered
    );
}

#[test]
fn where_nothing_stands_nothing_is_drawn_and_the_mouse_is_not_taken() {
    let mut table = Table::new("edge_points = 16.0\nmonster_moves = false");
    split(&mut table, Key::Right);
    split(&mut table, Key::Down);
    assert!(table.desk.has_gaps());
    let [wide, high] = [table.frame[2], table.frame[3]];
    let gap = [200.0, high - 200.0];
    assert!(!table.desk.takes(gap));
    for on in [
        [200.0, 200.0],
        [wide - 200.0, 200.0],
        [wide - 200.0, high - 200.0],
    ] {
        assert!(table.desk.takes(on), "{on:?}");
    }
    let frame = table.frame();
    let lies_there = |place: [f32; 4]| draken::layout::holds(place, gap);
    assert!(!frame.quads.iter().any(|quad| lies_there(quad.place)));
    // What comes there all the same does nothing.
    let sent = |table: &Table| [0, 1, 2].map(|index| table.sent(index));
    table.click(gap);
    table.desk.wheel(90.0, Mods::NONE, table.now);
    table.right_click(gap);
    table.desk.dropped("/tmp/a".as_ref(), Some(gap), table.now);
    assert_eq!(sent(&table), ["", "", ""]);
    assert_eq!(table.desk.current(), Some(3));
    assert!(table.desk.sheets().is_empty());
    assert_eq!(
        table.notice().as_deref(),
        Some("Nothing pasted: no terminal stands there")
    );
    let scrolled = |index| table.shell(index).lock().unwrap().scrolled.clone();
    assert!((0..3).all(|index| scrolled(index).is_empty()));
    // The menu lies over it: then the click beside the menu is Draken's.
    table.right_click([200.0, 200.0]);
    assert!(table.desk.takes(gap));
}

#[test]
fn a_click_and_the_arrows_select_past_empty_places_and_stop_at_the_ends() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    split(&mut table, Key::Right);
    split(&mut table, Key::Down);
    table.cmd('1');
    split(&mut table, Key::Down);
    // 1 2 3
    // 5 . 4
    let before = sizes(&table);
    for (from, key, to) in [
        ('5', Key::Right, 4),
        ('4', Key::Left, 5),
        ('4', Key::Up, 3),
        ('4', Key::Down, 4),
        ('1', Key::Left, 1),
        ('1', Key::Up, 1),
        ('1', Key::Right, 2),
        ('2', Key::Down, 2),
    ] {
        table.cmd(from);
        table.press(key.clone(), "", BOTH);
        assert_eq!(table.desk.current(), Some(to), "{from} {key:?}");
    }
    table.cmd('1');
    let [left, top] = on_screen(&mut table, 5);
    let at = [left - table.frame[0] + 100.0, top - table.frame[1] + 200.0];
    table.click(at);
    table.type_text("c");
    assert_eq!((table.sent(0), table.sent(4)), (String::new(), "c".into()));
    assert_eq!(sizes(&table), before, "selecting changes no size");
}

#[test]
fn the_wheel_scrolls_the_split_under_the_mouse_and_selects_nothing() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    table.point([100.0, 200.0]);
    table.desk.wheel(40.0, Mods::NONE, table.now);
    let scrolled = |index| table.shell(index).lock().unwrap().scrolled.clone();
    assert_eq!((scrolled(0), scrolled(1)), (vec![Scroll::Lines(2)], vec![]));
    assert_eq!(table.desk.current(), Some(2));
}

#[test]
fn a_program_with_the_mouse_gets_places_of_its_own_split_also_when_the_view_slid() {
    let mut table = Table::new("");
    for _ in 0..3 {
        split(&mut table, Key::Right);
    }
    {
        let shell = table.shell(3);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Clicks, Writing::Sgr);
    }
    table.show(3, &["htop"]);
    table.pass(SECOND / 10);
    // The last one ends with the screen; its letters begin 12 further and 40 from the top.
    let left = 2_560.0 - WIDE;
    table.click([left + 12.0 + 25.0, 40.0 + 65.0]);
    assert_eq!(table.sent(3), "\u{1b}[<0;3;4M\u{1b}[<0;3;4m");
    assert_eq!(table.sent(2), "");
}

#[test]
fn a_selection_that_is_pulled_out_of_its_split_stays_in_it() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    table.point([400.0, 200.0]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.point([1_200.0, 240.0]);
    let to = |index| match table.shell(index).lock().unwrap().selects.last() {
        Some(draken::outside::Select::To(spot)) => Some((spot.column, spot.row)),
        _ => None,
    };
    assert_eq!((to(0), to(1)), (Some((79, 10)), None));
    assert_eq!(table.desk.current(), Some(1));
}

#[test]
fn the_pulled_edge_changes_all_alike_and_back_again() {
    let mut table = Table::new("edge_points = 16.0");
    split(&mut table, Key::Right);
    split(&mut table, Key::Down);
    table.cmd('b');
    table.settle();
    let before = sizes(&table);
    let [_, _, wide, high] = table.frame;
    // Twice 100 points wider: each place, the virtual one too, has 100 points or 10 columns more.
    table
        .desk
        .resized([wide + 200.0, high + 80.0], 1.0, table.now);
    let larger = sizes(&table);
    assert_eq!(larger.len(), 4);
    for (one, was) in larger.iter().zip(&before) {
        assert_eq!((one.columns, one.rows), (was.columns + 10, was.rows + 2));
    }
    // The least: ten columns of 10 points and three rows of 20, with the margins, twice, and the edges.
    let least = table.desk.least();
    assert_eq!(least, [280.0, 256.0]);
    table
        .desk
        .resized(least.map(draken::units::narrow), 1.0, table.now);
    assert!(
        sizes(&table)
            .iter()
            .all(|one| (one.columns, one.rows) == (10, 3))
    );
    table.desk.resized([wide, high], 1.0, table.now);
    assert_eq!(sizes(&table), before);
    assert_eq!(
        table.frames_ordered.len(),
        2,
        "the hand decides, not Draken"
    );
}

#[test]
fn the_full_screen_makes_all_larger_and_gives_them_back() {
    let mut table = Table::new("edge_points = 16.0");
    split(&mut table, Key::Right);
    let (before, [_, _, wide, high]) = (sizes(&table), table.frame);
    let [_, _, broad, tall] = SCREEN;
    table.desk.fills_screen(true);
    table.desk.resized([broad, tall], 1.0, table.now);
    table.turn();
    // Half of 2560 without twice 12 is 1256; 1700 without 40 above and 12 below is 1648.
    let filled = sizes(&table);
    assert!(
        filled
            .iter()
            .all(|one| (one.columns, one.rows) == (125, 82))
    );
    // One more there is as large as the others, and the view slides to it.
    split(&mut table, Key::Right);
    assert_eq!(size(&table, 2).columns, 125);
    table.turn();
    table.desk.fills_screen(false);
    table.desk.resized([wide, high], 1.0, table.now);
    table.turn();
    assert_eq!(sizes(&table)[..2], before[..]);
    assert_eq!(size(&table, 2), before[0]);
    assert_eq!(
        table.frame[2],
        3.0 * (wide - 32.0) / 2.0 + 32.0,
        "it grew again"
    );
}

#[test]
fn closing_a_split_lets_the_next_in_line_step_in() {
    // 1 2 3 in a row, 4 below 2, and 5 virtual at 3.
    let make = || {
        let mut table = Table::new("");
        split(&mut table, Key::Right);
        split(&mut table, Key::Right);
        table.cmd('b');
        table.settle();
        table.cmd('2');
        split(&mut table, Key::Down);
        table
    };
    let at = |table: &Table, number| {
        let cluster = table.desk.cluster().unwrap();
        cluster
            .place_of(number)
            .map(|place| (place.at.across, place.at.down))
    };
    // The one at 2,0 is the virtual 4; behind it is 3.
    let mut table = make();
    assert_eq!(table.seen(), [1, 2, 4, 5]);
    let before = sizes(&table);
    table.cmd('4');
    table.cmd('w');
    table.settle();
    assert_eq!(table.seen(), [1, 2, 3, 5], "the virtual one steps in");
    assert_eq!(table.desk.current(), Some(3));
    // Straight on goes before the one below.
    table.cmd('2');
    table.cmd('w');
    table.settle();
    assert_eq!(at(&table, 3), Some((1, 0)));
    assert_eq!(
        at(&table, 5),
        Some((1, 1)),
        "what was split from there stays"
    );
    assert_eq!(table.desk.current(), Some(3));
    // Three had moved the window to the left, and it stays where it is.
    let left = 2_560.0 - 3.0 * WIDE;
    assert_eq!(table.frame, [left, TOP, 2.0 * WIDE, 2.0 * HIGH]);
    // Then the one below, and at last nothing.
    table.cmd('w');
    table.settle();
    assert_eq!(
        (at(&table, 5), table.desk.current()),
        (Some((1, 0)), Some(5))
    );
    table.cmd('w');
    table.settle();
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    assert_eq!(table.frame, [left, TOP, WIDE, HIGH], "that of one again");
    assert_eq!(size(&table, 0), before[0]);
}

#[test]
fn closing_the_main_one_closes_the_whole_cluster_after_a_question() {
    type Way = fn(&mut Table);
    let ways: [(&str, Way); 3] = [
        ("the key", |table| {
            table.cmd('1');
            table.cmd('w');
        }),
        ("the menu", |table| {
            table.right_click([100.0, 200.0]);
            let close = draken::commands::Command::Close;
            table.choose(&draken::sheet::Act::Command(close));
        }),
        // From a split too: the button is that of the whole.
        ("the red button", |table| table.click([14.0, 14.0])),
    ];
    for (what, close) in ways {
        let mut table = Table::new("");
        table.cmd('t');
        table.settle();
        table.cmd('1');
        split(&mut table, Key::Right);
        table.cmd('b');
        table.settle();
        close(&mut table);
        let question = table.desk.question();
        assert_eq!(
            question.as_deref(),
            Some("3 terminals close: terminal 1 with its splits. Save their text?"),
            "{what}"
        );
        table.press(Key::Escape, "", Mods::NONE);
        assert_eq!(table.seen(), [1, 4], "{what}: it stays");
        close(&mut table);
        table.press(Key::Char('n'), "n", Mods::NONE);
        table.pass(SECOND);
        table.settle();
        assert_eq!((table.desk.order(), table.seen()), (&[2][..], vec![2]));
        let stopped = |index| table.shell(index).lock().unwrap().hung_up;
        assert_eq!(
            [0, 1, 2, 3].map(stopped),
            [true, false, true, true],
            "{what}"
        );
        assert_eq!(table.frame, PLACE);
        assert!(!table.orders.contains(&Order::Exit));
    }
}

#[test]
fn every_text_of_a_cluster_is_saved_before_it_closes() {
    let mut table = Table::new("");
    split(&mut table, Key::Down);
    table.type_text("b");
    table.cmd('1');
    table.type_text("a");
    table.cmd('w');
    table.press(Key::Char('y'), "y", Mods::NONE);
    table.pass(SECOND);
    table.settle();
    assert_eq!(table.world.calls("save"), 2);
    table.pass(SECOND * 4);
    assert!(table.orders.contains(&Order::Exit), "it was the last one");
}

#[test]
fn a_text_that_cannot_be_saved_keeps_the_cluster_open() {
    let mut table = Table::new("");
    split(&mut table, Key::Down);
    table.type_text("b");
    table.world.goes("save", Goes::Wrong);
    table.cmd('1');
    table.cmd('w');
    table.press(Key::Char('y'), "y", Mods::NONE);
    table.pass(SECOND);
    assert_eq!(table.seen(), [1, 2]);
    assert!(table.notice().unwrap().starts_with("The text is not saved"));
}

#[test]
fn a_program_that_ends_by_itself_closes_nothing_else() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    split(&mut table, Key::Right);
    table.ends(0, Some(0));
    assert_eq!(
        table.seen(),
        [1, 2, 3],
        "the main one stays, as it has splits"
    );
    assert!(table.desk.question().is_none());
    table.ends(1, Some(0));
    assert_eq!(table.seen(), [1, 3], "a split goes, and the next steps in");
    table.ends(2, Some(1));
    assert_eq!(table.seen(), [1, 3], "one that failed stays and says so");
}

#[test]
fn a_shell_that_does_not_come_leaves_the_others_as_they_are() {
    for how in [Goes::Wrong, Goes::Nowhere] {
        let mut table = Table::new("");
        split(&mut table, Key::Right);
        let before = sizes(&table);
        table.world.goes("start_shell", how);
        table.cmd('d');
        table.pass(SECOND * 4);
        assert_eq!(table.seen(), [1, 2, 3], "{how:?}");
        assert_eq!(sizes(&table)[..2], before[..], "{how:?}");
        table.cmd('1');
        table.type_text("on");
        assert_eq!(table.sent(0), "on", "{how:?}");
        table.world.goes("start_shell", Goes::Well);
    }
}

#[test]
fn one_split_fills_the_window_and_goes_back() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    split(&mut table, Key::Down);
    let (before, frame) = (sizes(&table), table.frame);
    let fill = |table: &mut Table| table.press(Key::Return, "\r", SHIFTED);
    fill(&mut table);
    assert_eq!(table.places(), [[0.0, 0.0, 2.0 * WIDE, 2.0 * HIGH]]);
    let filled = sizes(&table);
    // 1648 without twice 12 is 1624; 1064 without 40 above and 12 below is 1012.
    assert_eq!((filled[2].columns, filled[2].rows), (162, 50));
    assert_eq!(filled[..2], before[..2], "the others are left alone");
    assert!(!table.desk.has_gaps());
    fill(&mut table);
    assert_eq!(sizes(&table), before);
    fill(&mut table);
    table.cmd('1');
    assert_eq!(sizes(&table), before, "selecting another one ends it");
    fill(&mut table);
    split(&mut table, Key::Left);
    assert_eq!(sizes(&table)[..3], before[..], "and so does a split");
    assert_eq!(table.frame[2], frame[2] + WIDE);
}

#[test]
fn letters_grow_in_the_selected_split_alone_and_its_place_stays() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    let (before, frame) = (sizes(&table), table.frame);
    for _ in 0..3 {
        table.cmd('=');
    }
    table.settle();
    let after = sizes(&table);
    assert_eq!((after[0], table.frame), (before[0], frame));
    // 18 points are cells of 12 x 24: 800 by 480 pixels hold 66 x 20.
    let Size {
        columns,
        rows,
        cell,
    } = after[1];
    assert_eq!((cell, columns, rows), ([12, 24], 66, 20));
    split(&mut table, Key::Down);
    assert_eq!(size(&table, 2), after[1], "a split of it has the same");
}

#[test]
fn four_splits_draw_their_letters_each_in_its_own_size() {
    for most in [4_096, 260] {
        let mut table = Table::new(&format!(
            "letter_store_max = {most}\nrain = 0.0\nmonster_moves = false\ndecode_ms = 0"
        ));
        for key in [Key::Right, Key::Down, Key::Left] {
            split(&mut table, key);
            table.cmd('=');
        }
        for index in 0..4 {
            table.show(index, &["abcdefgh", "ABCDEFGH"]);
        }
        let halos = table.frame().halos;
        let heights = halos.iter().map(|halo| halo.place[3]);
        let mut heights: Vec<_> = heights.filter(|height| *height > 0.0).collect();
        heights.sort_by(f32::total_cmp);
        heights.dedup();
        assert_eq!(heights.len(), 4, "{most}: {heights:?}");
    }
}

#[test]
fn as_many_as_the_settings_allow_virtual_ones_too() {
    let mut table = Table::new("stack_max = 3");
    split(&mut table, Key::Right);
    table.cmd('b');
    table.settle();
    for key in ['d', 'b'] {
        table.cmd(key);
        table.settle();
        assert_eq!(table.desk.cluster().unwrap().count(), 3);
        assert_eq!(
            table.notice().as_deref(),
            Some("A terminal and its splits: 3 are the most")
        );
    }
    // Another terminal has its own.
    table.cmd('t');
    table.settle();
    split(&mut table, Key::Right);
    assert_eq!(table.seen(), [4, 5]);
}

#[test]
fn a_window_has_as_many_as_there_are_numbers() {
    let mut table = Table::new("stack_max = 64");
    for _ in 0..4 {
        for count in 0..63 {
            table.cmd('d');
            // The helpers take only so many orders at a time.
            if count % 8 == 0 {
                table.settle();
            }
        }
        table.cmd('t');
    }
    table.settle();
    assert_eq!(
        table.notice().as_deref(),
        Some("255 terminals are the most")
    );
    assert_eq!(table.world.state.lock().unwrap().shells.len(), 255);
}

#[test]
fn a_dissolve_leads_to_the_next_terminal_but_not_out_of_a_split_one() {
    let mut table = Table::new("");
    split(&mut table, Key::Right);
    table.cmd('t');
    table.settle();
    table.press(Key::Down, "", BOTH);
    table.pass(SECOND);
    assert_eq!(
        (table.desk.order(), table.seen()),
        (&[1, 3][..], vec![1, 2])
    );
    assert_eq!(table.frame, [LEFT, TOP, 2.0 * WIDE, HIGH], "its window too");
    table.press(Key::Down, "", BOTH);
    table.desk.wheel(300.0, BOTH, table.now);
    table.desk.let_go(table.now);
    table.pass(SECOND);
    assert_eq!(table.desk.order(), [1, 3]);
    assert_eq!(
        table.desk.cluster().unwrap().selected_at(),
        At::ROOT.next(Toward::Right)
    );
}

#[test]
fn a_split_begins_in_blue_with_the_squid_as_its_terminal_does() {
    let mut table = Table::new("");
    split(&mut table, Key::Up);
    for number in [1, 2] {
        let look = table.desk.terminal(number).unwrap().look;
        assert_eq!(look.letters.code(), "#4fd8ff", "{number}");
        assert_eq!(look.monster, Kind::Squid, "{number}");
    }
}
