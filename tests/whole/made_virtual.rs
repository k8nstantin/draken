//! "Make virtual" on what is selected: a terminal goes out of sight with all its splits; a split alone goes behind the
//! others of its place, or leaves its place empty with an outline, and comes back on a click.

use draken::cluster::Toward;
use draken::commands::Command;
use draken::compose::Emptied;
use draken::frame::Paint;
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::sheet::Act;
use draken::turn::Shows;

use super::aimed::grey;
use super::moving::{SECOND, hide, shown, two};
use super::support::several::Several;
use super::support::table::{PLACE, Table};

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
const BOTH: Mods = Mods::CMD.with(Mods::OPTION);
const MAKE_VIRTUAL: Act = Act::Command(Command::MakeVirtual);
const WIDE: f32 = PLACE[2];
const HIGH: f32 = PLACE[3];
/// A place in the main terminal and one in the split at its right, under their bars, in pixels of the window.
const IN_MAIN: [f32; 2] = [100.0, 200.0];
const IN_SPLIT: [f32; 2] = [WIDE + 100.0, 200.0];
/// The middle of the drum of the place of that split, in pixels of the window over the screen: the split stands
/// there from 1684 to 2508 and from 600 to 1132, counted from 0, 30.
const IN_DRUM: [f32; 2] = [2_096.0, 836.0];

/// A terminal with a split at its right, which is selected.
fn with_split() -> Table {
    let mut table = Table::new("");
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 2], Some(2)));
    table
}

/// Cmd Shift M.
fn key(table: &mut Table) {
    table.press(Key::Char('M'), "M", SHIFTED);
    table.settle();
}

/// The line of the menu, opened at a point of the window.
fn line(table: &mut Table, at: [f32; 2]) {
    table.right_click(at);
    table.choose(&MAKE_VIRTUAL);
    table.settle();
}

/// All that run at the place of a terminal, the one that is seen first.
fn ring(table: &Table, number: u8) -> Vec<u8> {
    let cluster = table.desk.cluster().expect("a cluster in front");
    let place = cluster.place_of(number).expect("its place");
    place.ring().to_vec()
}

#[test]
fn a_split_with_one_behind_it_goes_behind_and_that_one_is_seen_and_selected() {
    for by_key in [true, false] {
        let mut table = with_split();
        table.cmd('b');
        table.settle();
        assert_eq!((table.seen(), ring(&table, 2)), (vec![1, 3], vec![3, 2]));
        let window = table.frame;
        if by_key {
            key(&mut table);
        } else {
            line(&mut table, IN_SPLIT);
        }
        assert_eq!((table.seen(), ring(&table, 2)), (vec![1, 2], vec![2, 3]));
        assert_eq!(table.desk.current(), Some(2), "{by_key}");
        let place = table.desk.cluster().unwrap().place_of(2).unwrap();
        let counts = [place.count_of(2), place.count_of(3)];
        assert_eq!(counts, [Some(0), Some(1)], "each keeps its count");
        assert_eq!(table.frame, window, "the window stays");
        assert_eq!(table.desk.emptied(), [], "no place stands empty");
        assert_eq!(table.world.calls("start_shell"), 3, "all run on");
        assert!(!table.desk.is_away());
        // The other one in its turn: the first is seen again.
        key(&mut table);
        assert_eq!((table.seen(), ring(&table, 2)), (vec![1, 3], vec![3, 2]));
    }
}

#[test]
fn a_split_alone_at_its_place_leaves_an_outline_that_says_one_virtual() {
    for by_key in [true, false] {
        let mut table = with_split();
        let (window, places) = (table.frame, table.places());
        assert_eq!(places.len(), 2);
        if by_key {
            key(&mut table);
        } else {
            line(&mut table, IN_SPLIT);
        }
        assert_eq!(table.seen(), [1], "{by_key}");
        assert_eq!(table.desk.current(), Some(1), "the one it was split from");
        assert_eq!(table.frame, window, "the place keeps its room");
        assert_eq!(table.world.calls("start_shell"), 2, "it runs on");
        let empty = Emptied {
            place: places[1],
            count: 1,
        };
        assert_eq!(table.desk.emptied(), [empty]);
        assert_eq!(empty.says(), "1 virtual");
        // The frame has the ground of the outline there, its broken lines and the letters of its words.
        let frame = table.frame();
        let [left, top, wide, high] = empty.place;
        let inside = |quad: &&draken::frame::Quad| {
            let [x, y, w, h] = quad.place;
            x >= left && y >= top && x + w <= left + wide && y + h <= top + high
        };
        let there: Vec<_> = frame.quads.iter().filter(inside).collect();
        assert!(there.iter().any(|quad| quad.place == empty.place));
        let words = |quad: &&&draken::frame::Quad| quad.paint == Paint::Notice as u32;
        assert_eq!(
            there.iter().filter(words).count(),
            8,
            "the letters of 1 virtual"
        );
        assert!(there.len() > 8 + 1 + 16, "and a frame of broken lines");
        assert_eq!(table.places(), [places[0]], "one terminal is drawn");
    }
}

#[test]
fn an_empty_place_is_taken_and_an_arrow_passes_over_it() {
    // 1, 2 and 3 in a row; 2 is made virtual.
    let mut table = with_split();
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    table.click(IN_SPLIT);
    assert_eq!(table.desk.current(), Some(2));
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 3], Some(1)));
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    assert_eq!(
        table.notice().as_deref(),
        Some("A split stands there: Cmd B adds a virtual one behind it")
    );
    assert_eq!(table.world.calls("start_shell"), 3, "no split into it");
    table.press(Key::Right, "", BOTH);
    assert_eq!(table.desk.current(), Some(3), "the arrow passes over it");
    // The last one too: the one that is seen next on the way back is selected.
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    assert_eq!(table.desk.emptied().len(), 2);
    let taken = table.desk.cluster().unwrap().is_taken(Toward::Right);
    assert!(taken);
}

#[test]
fn a_click_on_the_outline_and_cmd_with_the_wheel_bring_the_split_back() {
    let mut table = with_split();
    let places = table.places();
    key(&mut table);
    assert_eq!(table.seen(), [1]);
    table.click(IN_SPLIT);
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 2], Some(2)));
    assert_eq!(table.desk.emptied(), []);
    assert_eq!(table.places(), places, "it stands where it stood");
    assert!(table.desk.drum().is_none());
    key(&mut table);
    assert_eq!(table.seen(), [1]);
    table.cmd_wheel(IN_SPLIT, -40.0);
    table.let_go();
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 2], Some(2)));
    assert!(table.desk.drum().is_none(), "the wheel opened no drum");
    // A click on the main terminal beside an outline is a click like any other.
    key(&mut table);
    table.click(IN_MAIN);
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
}

#[test]
fn a_virtual_split_that_calls_comes_back_by_a_click_on_the_bar_of_the_selected_one() {
    let mut table = with_split();
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    table.says(1, "needs-you");
    assert_eq!(table.seen(), [1], "nothing moves");
    assert_eq!(table.desk.emptied().len(), 1);
    // The bar of the main terminal is lit for it; a click there brings the one that called.
    table.click([400.0, 14.0]);
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 2], Some(2)));
    assert_eq!(table.desk.emptied(), []);
}

#[test]
fn a_virtual_split_whose_program_ends_gives_its_place_to_the_next_in_line() {
    // 1, 2 and 3 in a row; 2 is virtual and alone at its place.
    let mut table = with_split();
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    table.click(IN_SPLIT);
    key(&mut table);
    assert_eq!(table.seen(), [1, 3]);
    table.ends(1, Some(0));
    table.pass(SECOND);
    let cluster = table.desk.cluster().unwrap();
    assert_eq!(cluster.numbers().collect::<Vec<_>>(), [1, 3]);
    assert_eq!(cluster.places().len(), 2, "its place went");
    assert_eq!(
        table.desk.emptied(),
        [],
        "what was split from it stepped in"
    );
    assert_eq!(table.frame[2..], [2.0 * WIDE, HIGH]);
}

#[test]
fn a_split_that_fills_the_window_is_put_back_and_made_virtual() {
    let mut table = with_split();
    table.press(Key::Return, "\r", SHIFTED);
    table.settle();
    assert_eq!(table.places().len(), 1, "it fills the window");
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    assert_eq!(table.desk.emptied().len(), 1);
    assert_eq!(table.places().len(), 1, "the main one in its own place");
    assert_eq!(table.places()[0][2..], [WIDE, HIGH]);
}

#[test]
fn in_the_drum_of_a_place_the_one_that_is_seen_goes_behind_and_the_others_are_grey() {
    let mut table = with_split();
    table.cmd('b');
    table.settle();
    assert_eq!(ring(&table, 2), [3, 2]);
    // Cmd J opens the drum of the place of the selected split, one step on: the virtual one is in the middle.
    let chosen = |table: &Table| table.desk.drum().and_then(|drum| drum.chosen());
    let menu_in_middle = |table: &mut Table| {
        table.desk.over_pressed(IN_DRUM, Button::Right, table.now);
        table.turn();
        table.desk.sheets().remove(0)
    };
    table.cmd('j');
    table.pass(SECOND);
    assert_eq!(chosen(&table), Some(Shows::Terminal(2)));
    let menu = menu_in_middle(&mut table);
    let on_a_split = ["New window", "Copy"].map(str::to_owned);
    let mut wanted = on_a_split.to_vec();
    wanted.insert(1, "Make virtual".to_owned());
    assert_eq!(grey(&menu), wanted, "it is virtual already");
    table.press(Key::Escape, "", Mods::NONE);
    table.cmd('j');
    table.pass(SECOND);
    assert_eq!(chosen(&table), Some(Shows::Terminal(3)));
    let menu = menu_in_middle(&mut table);
    assert_eq!(grey(&menu), on_a_split);
    table.choose_over(&MAKE_VIRTUAL);
    table.pass(SECOND);
    assert_eq!((table.seen(), ring(&table, 2)), (vec![1, 2], vec![2, 3]));
    assert!(table.desk.drum().is_some(), "the drum is open after it");
    assert_eq!(table.world.calls("start_shell"), 3);
}

#[test]
fn a_terminal_goes_out_of_sight_with_all_its_splits_by_the_line_as_by_the_key() {
    for by_key in [true, false] {
        // Two windows; the first one shows terminal 1, which gets a split, and its main terminal is selected.
        let mut several = two();
        several.cmd('d');
        several.settle();
        several.cmd('1');
        several.settle();
        if by_key {
            hide(&mut several);
        } else {
            several.right_click(IN_MAIN);
            several.choose(&MAKE_VIRTUAL);
        }
        several.pass(SECOND);
        assert_eq!(shown(&mut several), [(2, 2)], "{by_key}");
        let roots: Vec<u8> = several.desk(2).roots().collect();
        assert_eq!(roots, [1, 2], "the other window keeps it, hidden");
        assert_eq!(several.world.calls("start_shell"), 3, "all run on");
        assert_eq!(several.windows.order().len(), 1);
    }
}

#[test]
fn the_picture_of_a_terminal_on_the_drum_counts_a_split_that_is_virtual_alone() {
    // The words under the picture of the terminal, in letters: "1 split, screen 1", then with ", 1 virtual" in them.
    let words = |table: &mut Table| {
        super::called::call(table);
        let frame = table.over_frame();
        let all = super::drum::cards(&frame);
        let said = |(_, layer): &(f32, &draken::frame::Layer)| {
            super::called::said(super::drum::quads(&frame, layer))
        };
        let count: usize = all.iter().map(said).sum();
        table.press(Key::Escape, "", Mods::NONE);
        table.settle();
        count
    };
    let mut table = with_split();
    let before = words(&mut table);
    key(&mut table);
    assert_eq!(table.seen(), [1]);
    assert_eq!(
        words(&mut table),
        before + ", 1 virtual".replace(' ', "").len()
    );
}

#[test]
fn a_terminal_that_is_hidden_and_taken_again_has_its_virtual_split_as_before() {
    // Two windows; the first one shows terminal 1 with a split, which is made virtual.
    let mut several = two();
    several.cmd('d');
    several.settle();
    several.press(Key::Char('M'), "M", SHIFTED);
    several.settle();
    assert_eq!(several.desk(1).emptied().len(), 1);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)], "the terminal stays");
    // Then the terminal with all of it, which the other window keeps; from its drum it is taken again.
    hide(&mut several);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(2, 2)]);
    several.press(Key::Char('J'), "J", SHIFTED);
    let front = several.front();
    several.desk(front).let_go_of_cmd();
    several.settle();
    several.pass(SECOND);
    let (window, _) = *shown(&mut several)
        .iter()
        .find(|(_, root)| *root == 1)
        .expect("terminal 1 is displayed again");
    let desk = several.desk(window);
    assert_eq!(desk.emptied().len(), 1, "its place stands empty as before");
    let cluster = desk.cluster().expect("its cluster");
    assert_eq!((cluster.count(), cluster.seen()), (2, 1));
    assert_eq!(several.world.calls("start_shell"), 3, "all run on");
}

#[test]
fn the_only_terminal_goes_out_of_sight_and_draken_with_it() {
    let mut several = Several::new("");
    several.right_click(IN_MAIN);
    several.choose(&MAKE_VIRTUAL);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), []);
    assert!(several.desk(1).is_away());
    assert_eq!(several.world.calls("start_shell"), 1, "it runs on");
    assert!(!several.ended);
}
