//! "Make virtual" on what is selected: a terminal goes out of sight with all its splits; a split alone goes behind the
//! others of its place, or disappears whole, and comes back from the menu of its terminal.

use draken::cluster::Toward;
use draken::commands::Command;
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::sheet::{Act, Sheet, Shows as Drawn, Side};
use draken::turn::Shows;

use super::aimed::grey;
use super::logging::Book;
use super::moving::{SECOND, hide, shown, two};
use super::support::several::Several;
use super::support::table::{PLACE, Table, place_of};

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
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
        assert_eq!(table.world.calls("start_shell"), 3, "all run on");
        assert!(!table.desk.is_away());
        // The other one in its turn: the first is seen again.
        key(&mut table);
        assert_eq!((table.seen(), ring(&table, 2)), (vec![1, 3], vec![3, 2]));
    }
}

/// What the side list of Split has below its line Virtual, on the menu that is open.
fn virtuals(sheet: &Sheet) -> Vec<(Act, String)> {
    let brings = |one: &&draken::sheet::Piece| matches!(one.act, Some(Act::Bring(_)));
    let says = |row: &draken::sheet::Piece| {
        let [left, top, wide, high] = row.place;
        let mut texts = sheet.pieces.iter().filter_map(|one| {
            if let Drawn::Text(text, _) = &one.shows {
                Some((one.place, text.clone()))
            } else {
                None
            }
        });
        let (_, text) = texts
            .find(|([x, y, ..], _)| {
                (left..left + wide).contains(x) && (top..top + high).contains(y)
            })
            .expect("a name");
        (row.act.clone().expect("what it does"), text)
    };
    sheet.pieces.iter().filter(brings).map(says).collect()
}

/// Opens the menu there and in it the list of Split, and answers which virtual splits it names.
fn named(table: &mut Table, at: [f32; 2]) -> Vec<(Act, String)> {
    table.right_click(at);
    let menu = table.desk.sheets().remove(0);
    table.point(place_of(&menu, &Act::Side(Side::Split)));
    virtuals(&table.desk.sheets().remove(0))
}

fn close_menu(table: &mut Table) {
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.sheets().is_empty());
}

fn name(number: u8) -> (Act, String) {
    (Act::Bring(number), format!("split {number}  Draken"))
}

/// The four directions, each with a place in the split that is made there.
const WAYS: [(Key, [f32; 2]); 4] = [
    (Key::Up, IN_MAIN),
    (Key::Down, [100.0, HIGH + 200.0]),
    (Key::Left, IN_MAIN),
    (Key::Right, IN_SPLIT),
];

/// A split that way, which is made virtual by the key, or by the line of its menu when a place in it is given.
fn disappears(toward: &Key, at: Option<[f32; 2]>) {
    let what = format!("{toward:?}, by the menu at {at:?}");
    let mut table = Table::new("");
    let (window, places) = (table.frame, table.places());
    table.press(toward.clone(), "", SHIFTED);
    table.settle();
    assert_eq!(table.seen(), [1, 2]);
    assert!(table.frame != window);
    let sizes = table.shell(1).lock().expect("the shell").size;
    match at {
        Some(at) => line(&mut table, at),
        None => key(&mut table),
    }
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    assert_eq!(table.frame, window, "{what}: only the main one is left");
    assert_eq!(table.places(), places, "{what}");
    assert!(!table.desk.has_gaps() && !table.desk.is_away(), "{what}");
    assert_eq!(table.world.calls("start_shell"), 2, "it runs on");
    let now = table.shell(1).lock().expect("the shell").size;
    assert_eq!(now, sizes, "{what}: its size is as before");
}

#[test]
fn a_split_alone_at_its_place_disappears_whole_and_the_window_is_as_large_as_what_is_left() {
    for (toward, at) in WAYS {
        disappears(&toward, None);
        disappears(&toward, Some(at));
    }
}

#[test]
fn where_a_split_was_made_virtual_the_window_takes_no_mouse_and_a_new_split_has_room() {
    // 1 with 2 at its right and 3 below: without 2 the window is as wide as the main one.
    let mut table = with_split();
    table.click(IN_MAIN);
    table.press(Key::Down, "", SHIFTED);
    table.settle();
    table.click(IN_SPLIT);
    assert_eq!(table.desk.current(), Some(2));
    assert_eq!(table.frame[2..], [2.0 * WIDE, 2.0 * HIGH]);
    key(&mut table);
    assert_eq!(table.frame[2..], [WIDE, 2.0 * HIGH]);
    assert!(
        !table.desk.takes(IN_SPLIT),
        "what is behind there gets the mouse"
    );
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 3], Some(1)));
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    assert_eq!(table.notice(), None);
    assert_eq!(
        (table.seen(), table.desk.current()),
        (vec![1, 3, 4], Some(4))
    );
}

#[test]
fn all_four_splits_made_virtual_leave_the_terminal_alone_and_its_menu_names_them() {
    let mut table = Table::new("");
    let window = table.frame;
    for toward in [Key::Up, Key::Down, Key::Left, Key::Right] {
        table.press(toward.clone(), "", SHIFTED);
        table.settle();
        key(&mut table);
        assert_eq!((table.seen(), table.frame), (vec![1], window));
    }
    assert_eq!(named(&mut table, IN_MAIN), [2, 3, 4, 5].map(name));
    // Chosen by a click, one is back, seen and selected.
    table.choose(&Act::Bring(4));
    table.settle();
    assert!(table.desk.sheets().is_empty(), "the menu is closed");
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 4], Some(4)));
    // The menu of the split names the others too, and not the one that is seen.
    assert_eq!(named(&mut table, IN_MAIN), [2, 3, 5].map(name));
    // With the keys: the last of the list is the one above its first.
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Right, "", Mods::NONE);
    table.press(Key::Up, "", Mods::NONE);
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(
        (table.seen(), table.desk.current()),
        (vec![1, 4, 5], Some(5))
    );
    assert_eq!(table.world.calls("start_shell"), 5, "all ran on");
}

#[test]
fn a_terminal_without_a_virtual_split_has_five_lines_in_the_list_of_split() {
    let mut table = with_split();
    assert_eq!(named(&mut table, IN_MAIN), []);
    close_menu(&mut table);
    // One behind another is named as one without a place is.
    table.click(IN_SPLIT);
    table.cmd('b');
    table.settle();
    assert_eq!(table.seen(), [1, 3]);
    assert_eq!(named(&mut table, IN_SPLIT), [name(2)]);
    table.choose(&Act::Bring(2));
    table.settle();
    assert_eq!((table.seen(), ring(&table, 2)), (vec![1, 2], vec![2, 3]));
}

#[test]
fn a_click_where_the_split_stood_brings_nothing_back() {
    let mut table = with_split();
    key(&mut table);
    table.click(IN_SPLIT);
    table.cmd_wheel(IN_SPLIT, -40.0);
    table.let_go();
    assert_eq!(table.seen(), [1]);
}

#[test]
fn what_stepped_in_for_a_virtual_split_steps_out_when_it_comes_back() {
    // 1, 2 and 3 in a row; 2 is made virtual.
    let mut table = with_split();
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    let places = table.places();
    table.click(IN_SPLIT);
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 3], Some(3)));
    assert_eq!(table.frame[2..], [2.0 * WIDE, HIGH]);
    table.right_click(IN_MAIN);
    table.choose(&Act::Bring(2));
    table.settle();
    assert_eq!(table.places(), places);
    let cluster = table.desk.cluster().unwrap();
    assert_eq!(cluster.place_of(2).unwrap().at.across, 1);
    assert_eq!(cluster.place_of(3).unwrap().at.across, 2);
    assert_eq!(table.desk.current(), Some(2));
    assert!(cluster.is_taken(Toward::Right));
}

#[test]
fn the_log_says_that_a_split_is_made_virtual_and_that_it_is_seen_again() {
    let book = Book::new("made_virtual", 1_000_000);
    let kept = tracing::subscriber::set_default(book.log.subscriber());
    let mut table = with_split();
    table.click(IN_SPLIT);
    key(&mut table);
    table.right_click(IN_MAIN);
    table.choose(&Act::Bring(2));
    table.settle();
    drop(kept);
    let text = book.read();
    for line in [
        "a split is made virtual number=2",
        "a virtual split is seen again number=2",
    ] {
        assert_eq!(text.matches(line).count(), 1, "{line}: {text}");
    }
}

#[test]
fn a_virtual_split_that_calls_comes_back_by_a_click_on_the_bar_of_the_selected_one() {
    let mut table = with_split();
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    table.says(1, "needs-you");
    assert_eq!(table.seen(), [1], "nothing moves");
    // The bar of the main terminal is lit for it; a click there brings the one that called.
    table.click([400.0, 14.0]);
    table.settle();
    assert_eq!((table.seen(), table.desk.current()), (vec![1, 2], Some(2)));
}

#[test]
fn a_virtual_split_whose_program_ends_leaves_the_list_and_nothing_moves() {
    // 1, 2 and 3 in a row; 2 is virtual.
    let mut table = with_split();
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    table.click(IN_SPLIT);
    key(&mut table);
    let (window, places) = (table.frame, table.places());
    assert_eq!(named(&mut table, IN_MAIN), [name(2)]);
    table.ends(1, Some(0));
    table.pass(SECOND);
    assert_eq!(
        virtuals(&table.desk.sheets().remove(0)),
        [],
        "its line goes"
    );
    close_menu(&mut table);
    let cluster = table.desk.cluster().unwrap();
    assert_eq!(cluster.numbers().collect::<Vec<_>>(), [1, 3]);
    assert_eq!((table.frame, table.places()), (window, places));
}

#[test]
fn a_split_that_fills_the_window_is_put_back_and_made_virtual() {
    let mut table = with_split();
    table.press(Key::Return, "\r", SHIFTED);
    table.settle();
    assert_eq!(table.places().len(), 1, "it fills the window");
    key(&mut table);
    assert_eq!((table.seen(), table.desk.current()), (vec![1], Some(1)));
    assert_eq!(table.places().len(), 1, "the main one in its own place");
    assert_eq!(table.places()[0][2..], [WIDE, HIGH]);
    assert_eq!(table.frame[2..], [WIDE, HIGH]);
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
    let cluster = desk.cluster().expect("its cluster");
    assert_eq!((cluster.count(), cluster.places().len()), (2, 1));
    assert_eq!(cluster.virtuals().len(), 1, "it is named in its menu");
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
