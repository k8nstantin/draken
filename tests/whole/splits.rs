//! Terminals side by side: splitting, selecting, pulling the lines, letters of several sizes.

use std::time::Duration;

use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::{Scroll, Select};

use super::support::table::Table;
use super::support::world::Goes;

const WIDTH: f32 = 824.0;
const BOTH: Mods = Mods::CMD.with(Mods::OPTION);
const SECOND: Duration = Duration::from_secs(1); // constant: some frames

fn columns(table: &Table, index: usize) -> usize {
    table.shell(index).lock().unwrap().size.unwrap().columns
}

fn sizes(table: &Table) -> Vec<draken::outside::Size> {
    let count = table.world.state.lock().unwrap().shells.len();
    let size = |index| table.shell(index).lock().unwrap().size.unwrap();
    (0..count).map(size).collect()
}

/// The places fill the window from left to right, without a gap and without an overlap.
fn assert_whole(places: &[[f32; 4]]) {
    let mut edge = 0.0;
    for [left, top, width, height] in places {
        assert_eq!((*left, *top, *height), (edge, 0.0, 520.0), "{places:?}");
        edge += width;
    }
    assert_eq!(edge, WIDTH, "{places:?}");
}

#[test]
fn splits_stand_beside_the_one_they_come_from_and_share_the_window() {
    let mut table = Table::new("");
    table.says(0, "end:0");
    table.says(0, "at:/tmp/my shöp; echo/");
    table.split();
    assert_eq!((table.row(), table.desk.order()), (vec![1, 2], &[2, 1][..]));
    let folder = |index| {
        let shell = table.shell(index);
        let order = shell.lock().unwrap().order.clone().unwrap();
        order.folder.map(|folder| folder.display().to_string())
    };
    assert_eq!(folder(0), None);
    assert_eq!(folder(1).as_deref(), Some("/tmp/my shöp; echo"));
    table.split();
    assert_eq!(table.row(), [1, 2, 3], "from the last one");
    table.cmd('1');
    table.split();
    assert_eq!(table.row(), [1, 4, 2, 3], "from the first one");
    table.cmd('2');
    table.split();
    assert_eq!(table.row(), [1, 4, 2, 5, 3], "from the middle");
    let places = table.places();
    assert_eq!(places.len(), 5);
    assert_whole(&places);
    let columns: Vec<_> = (0..5).map(|index| columns(&table, index)).collect();
    let (least, most) = (columns.iter().min(), columns.iter().max());
    assert!(most.unwrap() - least.unwrap() <= 1, "{columns:?}");
    assert_eq!(columns[0], 14, "a fifth of the window, less its margins");
    table.type_text("x");
    let sent: Vec<String> = (0..5).map(|index| table.sent(index)).collect();
    assert_eq!(sent, ["", "", "", "", "x"], "the new one has the keys");
}

#[test]
fn where_there_is_no_room_nothing_is_split() {
    let mut table = Table::new("");
    for _ in 0..5 {
        table.split();
    }
    let (row, before) = (table.row(), sizes(&table));
    assert_eq!(row.len(), 6);
    table.split();
    assert!(
        table.notice().unwrap().starts_with("No room"),
        "{:?}",
        table.notice()
    );
    assert_eq!((table.row(), sizes(&table)), (row, before));
    let mut table = Table::new("stack_max = 2");
    table.split();
    table.split();
    assert_eq!(table.notice().as_deref(), Some("2 terminals are the most"));
    assert_eq!(table.row(), [1, 2]);
}

#[test]
fn a_shell_that_does_not_come_leaves_the_other_splits_as_they_are() {
    for how in [Goes::Wrong, Goes::Nowhere] {
        let mut table = Table::new("");
        table.split();
        let before = columns(&table, 0);
        table.world.goes("start_shell", how);
        table.cmd('d');
        table.pass(SECOND * 4);
        assert_eq!(table.row(), [1, 2, 3], "{how:?}");
        assert!(columns(&table, 0) < before, "{how:?}");
        table.cmd('1');
        table.type_text("on");
        assert_eq!(table.sent(0), "on", "{how:?}");
        table.world.goes("start_shell", Goes::Well);
    }
}

#[test]
fn a_click_and_the_arrows_select_and_stop_at_the_ends() {
    let mut table = Table::new("");
    table.split();
    table.split();
    let before = sizes(&table);
    let front = |table: &Table| table.desk.order()[0];
    table.click([100.0, 200.0]);
    assert_eq!(front(&table), 1);
    let seen: Vec<_> = [Key::Left, Key::Right, Key::Right, Key::Right, Key::Left]
        .map(|key| {
            table.press(key, "", BOTH);
            front(&table)
        })
        .to_vec();
    assert_eq!(seen, [1, 2, 3, 3, 2]);
    table.click([800.0, 200.0]);
    table.type_text("c");
    assert_eq!((table.sent(1), table.sent(2)), (String::new(), "c".into()));
    assert_eq!(sizes(&table), before, "selecting changes no size");
}

#[test]
fn the_wheel_scrolls_the_split_under_the_mouse_and_selects_nothing() {
    let mut table = Table::new("");
    table.split();
    table.point([100.0, 200.0]);
    table.desk.wheel(40.0, Mods::NONE, table.now);
    let scrolled = |index| table.shell(index).lock().unwrap().scrolled.clone();
    assert_eq!((scrolled(0), scrolled(1)), (vec![Scroll::Lines(2)], vec![]));
    assert_eq!(table.desk.order(), [2, 1]);
}

#[test]
fn a_selection_that_is_pulled_over_a_line_stays_in_its_split() {
    let mut table = Table::new("");
    table.split();
    table.point([400.0, 200.0]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.point([700.0, 240.0]);
    let to = |index| match table.shell(index).lock().unwrap().selects.last() {
        Some(Select::To(spot)) => Some((spot.column, spot.row)),
        _ => None,
    };
    assert_eq!((to(0), to(1)), (Some((37, 10)), None));
    assert_eq!(table.desk.order(), [1, 2]);
}

#[test]
fn a_program_with_the_mouse_gets_places_of_its_own_split() {
    let mut table = Table::new("");
    table.split();
    {
        let shell = table.shell(1);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Clicks, Writing::Sgr);
    }
    table.show(1, &["htop"]);
    table.pass(SECOND / 10);
    // The second split begins at 412, its letters 12 further and 40 from the top.
    table.click([412.0 + 12.0 + 25.0, 40.0 + 65.0]);
    assert_eq!(table.sent(1), "\u{1b}[<0;3;4M\u{1b}[<0;3;4m");
    assert_eq!(table.sent(0), "");
}

#[test]
fn a_line_is_pulled_as_far_as_ten_columns_and_shares_outlast_the_window() {
    let mut table = Table::new("");
    table.split();
    table.split();
    let shares = |table: &Table| -> Vec<f32> {
        let row = table.desk.parts().row();
        row.iter().map(|part| part.share).collect()
    };
    let third = shares(&table)[2];
    for (to, wanted) in [(0.0, [10, 40]), (WIDTH, [40, 10])] {
        table.point([WIDTH / 3.0 + 3.0, 300.0]);
        if to > 0.0 {
            table.point([124.0, 300.0]);
        }
        table
            .desk
            .mouse_pressed(Button::Left, Mods::NONE, table.now);
        table.point([to, 300.0]);
        table
            .desk
            .mouse_released(Button::Left, Mods::NONE, table.now);
        table.settle();
        assert_eq!([columns(&table, 0), columns(&table, 1)], wanted, "{to}");
    }
    assert_eq!(shares(&table)[2], third, "the others keep their share");
    assert_eq!(table.sent(0) + &table.sent(1), "", "no program heard of it");
    let before = shares(&table);
    table.desk.resized([400.0, 300.0], 1.0, table.now);
    let small = table.places();
    assert_eq!(small.iter().map(|place| place[2]).sum::<f32>(), 400.0);
    table.desk.resized([WIDTH, 520.0], 1.0, table.now);
    assert_eq!(shares(&table), before);
    assert_whole(&table.places());
}

#[test]
fn a_closed_split_gives_its_room_to_the_others_in_proportion() {
    for (closed, wanted) in [(1, [2, 3]), (2, [1, 3]), (3, [1, 2])] {
        let mut table = Table::new("");
        table.split();
        table.split();
        table.point([WIDTH / 3.0, 300.0]);
        table
            .desk
            .mouse_pressed(Button::Left, Mods::NONE, table.now);
        table.point([WIDTH / 6.0, 300.0]);
        table
            .desk
            .mouse_released(Button::Left, Mods::NONE, table.now);
        let before: Vec<_> = table.desk.parts().row().to_vec();
        table.press(Key::Char(char::from(b'0' + closed)), "", Mods::CMD);
        table.cmd('w');
        table.settle();
        assert_eq!(table.row(), wanted);
        let after = table.desk.parts().row();
        let left = before.iter().filter(|part| part.number != closed);
        let left: Vec<_> = left.map(|part| part.share).collect();
        let was = left[0] / left[1];
        assert!((after[0].share / after[1].share - was).abs() < 1e-3);
        assert_whole(&table.places());
        assert!(wanted.contains(&table.desk.order()[0]), "one is selected");
    }
}

#[test]
fn the_last_split_that_is_left_has_the_whole_window() {
    let mut table = Table::new("");
    table.split();
    table.cmd('w');
    table.settle();
    assert_eq!((table.row(), columns(&table, 0)), (vec![], 80));
}

#[test]
fn one_split_fills_the_window_and_goes_back() {
    let mut table = Table::new("");
    table.split();
    table.split();
    let before = sizes(&table);
    let fill = |table: &mut Table| {
        table.press(Key::Return, "\r", Mods::CMD.with(Mods::SHIFT));
    };
    fill(&mut table);
    assert_eq!(table.places(), [[0.0, 0.0, WIDTH, 520.0]]);
    let filled = sizes(&table);
    assert_eq!(filled[2].columns, 80);
    assert_eq!(filled[..2], before[..2], "the others are left alone");
    fill(&mut table);
    assert_eq!(sizes(&table), before);
    fill(&mut table);
    table.cmd('1');
    assert_eq!(sizes(&table), before, "selecting another one ends it");
}

#[test]
fn a_terminal_in_no_split_comes_into_the_selected_one() {
    let mut table = Table::new("");
    table.cmd('t');
    table.split();
    assert_eq!(table.row(), [2, 3]);
    table.cmd('1');
    table.settle();
    assert_eq!((table.row(), table.desk.order()[0]), (vec![2, 1], 1));
    assert_eq!(columns(&table, 0), 38);
    table.cmd('t');
    table.settle();
    assert_eq!(table.row(), [2, 4], "a new one too");
    assert_eq!(table.places().len(), 2);
}

#[test]
fn letters_grow_and_shrink_in_the_selected_split_alone() {
    let mut table = Table::new("");
    table.split();
    table.split();
    table.cmd('2');
    let before = sizes(&table);
    for _ in 0..3 {
        table.cmd('=');
    }
    table.settle();
    let after = sizes(&table);
    assert_eq!((after[0], after[2]), (before[0], before[2]));
    // 18 points are cells of 12 x 24; the split has 275 pixels.
    assert_eq!(
        (after[1].cell, after[1].columns, after[1].rows),
        ([12, 24], 20, 19)
    );
    table.split();
    let points = |table: &Table, number| table.desk.terminal(number).unwrap().print.points;
    assert_eq!(
        points(&table, 4),
        18.0,
        "a new one has the size it came from"
    );
    table.cmd('-');
    assert_eq!((points(&table, 4), points(&table, 2)), (17.0, 18.0));
    table.cmd('0');
    assert_eq!((points(&table, 4), points(&table, 2)), (15.0, 18.0));
}

#[test]
fn four_splits_draw_their_letters_each_in_its_own_size() {
    for most in [4_096, 260] {
        let mut table = Table::new(&format!(
            "letter_store_max = {most}\nrain = 0.0\nmonster_moves = false\ndecode_ms = 0"
        ));
        table.desk.resized([1_624.0, 520.0], 1.0, table.now);
        for _ in 0..3 {
            table.split();
            table.cmd('=');
        }
        for index in 0..4 {
            table.show(index, &["abcdefgh", "ABCDEFGH"]);
        }
        let frame = table.frame();
        let mut heights: Vec<_> = frame
            .halos
            .iter()
            .map(|halo| halo.place[3])
            .filter(|height| *height > 0.0)
            .collect();
        heights.sort_by(f32::total_cmp);
        heights.dedup();
        assert_eq!(heights.len(), 4, "{most}: {heights:?}");
    }
}

#[test]
fn a_split_and_its_window_begin_in_blue_with_the_squid() {
    let mut table = Table::new("");
    table.split();
    for number in [1, 2] {
        let look = table.desk.terminal(number).unwrap().look;
        assert_eq!(look.letters.code(), "#4fd8ff", "{number}");
        assert_eq!(look.monster, draken::config::Kind::Squid, "{number}");
    }
}

#[test]
fn a_dissolve_does_nothing_in_a_split_window() {
    let mut table = Table::new("");
    table.split();
    table.press(Key::Down, "", BOTH);
    table.desk.wheel(300.0, BOTH, table.now);
    table.desk.let_go(table.now);
    table.pass(SECOND);
    assert_eq!((table.row(), table.desk.order()), (vec![1, 2], &[2, 1][..]));
}
