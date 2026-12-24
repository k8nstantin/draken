//! The click through the glass: what shows through and is clicked comes to the front.

use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::Select;

use super::support::several::Several;
use super::support::table::Table;

/// The middle of a cell of a window that is not split: 10 x 20 pixels each.
fn cell(column: f32, row: f32) -> [f32; 2] {
    [12.0 + 10.0 * column + 5.0, 28.0 + 20.0 * row + 10.0]
}

/// The place in the window where that cell of a terminal shows that is so many behind the front.
fn behind(depth: f32, column: f32, row: f32) -> [f32; 2] {
    let scale = 1.0 - 0.043 * depth;
    let [x, y] = cell(column, row);
    [
        824.0 * (1.0 - scale) / 2.0 + x * scale,
        520.0 * (1.0 - scale) * 0.19 + y * scale,
    ]
}

/// Three terminals in one window, the third in front. Each has a word in a row of its own; all of them have one in
/// the first row.
fn three() -> Table {
    let mut table = Table::new("background_opacity = 0.5");
    for _ in 0..2 {
        table.cmd('t');
        table.settle();
    }
    table.show(0, &["one", "", "", "one"]);
    table.show(1, &["two", "", "two"]);
    table.show(2, &["three", "three"]);
    table.frame();
    table
}

#[test]
fn the_nearest_letter_that_shows_comes_to_the_front() {
    let rows = [
        (cell(1.0, 1.0), [3, 2, 1], "a letter of its own"),
        (cell(1.0, 0.0), [3, 2, 1], "all have one there"),
        (behind(1.0, 1.0, 2.0), [2, 3, 1], "the second"),
        (behind(2.0, 1.0, 3.0), [1, 3, 2], "the last one"),
        (cell(40.0, 12.0), [3, 2, 1], "an empty place"),
        ([4.0, 300.0], [3, 2, 1], "beside the letters"),
    ];
    for (at, order, why) in rows {
        let mut table = three();
        table.click(at);
        assert_eq!(table.desk.order(), order, "{why}");
    }
}

#[test]
fn a_drag_and_a_solid_front_bring_nothing() {
    let mut table = three();
    let at = behind(1.0, 1.0, 2.0);
    let beside = [at[0] + 60.0, at[1]];
    let (now, left) = (table.now, draken::mouse::Button::Left);
    for (from, to) in [(at, beside), (beside, at)] {
        table.point(from);
        table.desk.mouse_pressed(left, Mods::NONE, now);
        table.point(to);
        table.desk.mouse_released(left, Mods::NONE, now);
        assert_eq!(table.desk.order(), [3, 2, 1]);
        let selects = std::mem::take(&mut table.shell(2).lock().unwrap().selects);
        assert!(matches!(selects[..], [Select::From(..), Select::To(_)]));
    }
    // Solid, and clear again.
    table.cmd('g');
    table.frame();
    table.frame();
    table.click(at);
    assert_eq!(table.desk.order(), [3, 2, 1], "nothing shows through");
    table.cmd('g');
    table.frame();
    table.frame();
    table.click(at);
    assert_eq!(table.desk.order(), [2, 3, 1]);
}

#[test]
fn a_click_during_which_the_menu_opened_brings_nothing() {
    let mut table = three();
    let (left, right) = (Button::Left, Button::Right);
    table.point(behind(1.0, 1.0, 2.0));
    table.desk.mouse_pressed(left, Mods::NONE, table.now);
    table.desk.mouse_pressed(right, Mods::NONE, table.now);
    table.desk.mouse_released(right, Mods::NONE, table.now);
    table.desk.mouse_released(left, Mods::NONE, table.now);
    table.turn();
    assert_eq!(table.desk.order(), [3, 2, 1]);
    assert_eq!(table.desk.sheets().len(), 1, "the menu is still open");
}

#[test]
fn a_program_with_the_mouse_keeps_its_clicks_but_for_those_with_cmd() {
    let mut table = three();
    {
        let shell = table.shell(2);
        let mut puppet = shell.lock().unwrap();
        puppet.screen.modes.mouse = Asked::Clicks;
        puppet.screen.modes.mouse_writing = Writing::Sgr;
        puppet.output = true;
    }
    table.frame();
    let at = behind(1.0, 1.0, 2.0);
    table.sent(2);
    table.click(at);
    assert_eq!(table.desk.order(), [3, 2, 1]);
    assert!(table.sent(2).contains("\x1b[<0;"), "it was told");
    let (now, left) = (table.now, draken::mouse::Button::Left);
    for (mods, order) in [(Mods::SHIFT, [3, 2, 1]), (Mods::CMD, [2, 3, 1])] {
        table.desk.mouse_pressed(left, mods, now);
        table.desk.mouse_released(left, mods, now);
        assert_eq!(table.desk.order(), order);
        assert_eq!(table.sent(2), "");
    }
}

/// Two windows of 824 x 520 points, the second in front and 100 points right and 60 points below the first.
fn two(settings: &str) -> Several {
    let mut several = Several::new(settings);
    several.cmd('n');
    several.windows.moved(1, [300.0, 200.0]);
    several.windows.moved(2, [400.0, 260.0]);
    several.show(
        0,
        &["", "", "", "", "", "", "a word that shows through", ""],
    );
    several.show(1, &["the front one", "", "the front one"]);
    several
}

/// Where a cell of the first window is in the second one.
fn there(column: f32, row: f32) -> [f32; 2] {
    let [x, y] = cell(column, row);
    [x - 100.0, y - 60.0]
}

#[test]
fn a_letter_of_another_window_brings_that_window() {
    let mut several = two("background_opacity = 0.0");
    several.click(cell(1.0, 0.0));
    assert_eq!(several.front(), 2, "a letter of its own");
    several.click(cell(30.0, 20.0));
    assert_eq!(several.front(), 2, "an empty place");
    several.click(there(30.0, 6.0));
    assert_eq!(several.front(), 2, "an empty place beside the word");
    several.click(there(20.0, 6.0));
    assert_eq!(several.front(), 1);
    assert_eq!(
        several.orders.last(),
        Some(&(1, draken::desk::Order::Front))
    );
    // The keys go there, and back the same way.
    several.press(Key::Char('x'), "x", Mods::NONE);
    assert_eq!(several.sent(), ["x", ""]);
    let [x, y] = cell(1.0, 2.0);
    several.click([x + 100.0, y + 60.0]);
    assert_eq!(several.front(), 2);
}

#[test]
fn a_window_brings_the_terminal_and_the_split_that_was_clicked() {
    let mut several = two("background_opacity = 0.0");
    several.keys_go_to(1);
    several.cmd('d');
    several.show(2, &["", "", "", "", "", "", "the right one"]);
    several.keys_go_to(2);
    // The second split begins at 412 pixels, and its letters lower than those of a whole window.
    let at = [412.0 + 12.0 + 25.0 - 100.0, 40.0 + 6.0 * 20.0 + 10.0 - 60.0];
    several.keys_go_to(1);
    several.click([20.0, 300.0]);
    assert_eq!(several.desk(1).order(), [1, 2]);
    several.keys_go_to(2);
    several.click(at);
    assert_eq!(several.front(), 1);
    assert_eq!(several.desk(1).order(), [2, 1]);
}

#[test]
fn a_solid_window_between_hides_what_is_behind_it() {
    let mut several = two("background_opacity = 0.0");
    several.cmd('n');
    several.windows.moved(3, [400.0, 260.0]);
    several.pass(std::time::Duration::from_secs(1));
    // The third one is clear and empty; the second one is solid now.
    several.keys_go_to(2);
    several.cmd('g');
    several.pass(std::time::Duration::from_secs(1));
    several.keys_go_to(3);
    several.click(there(20.0, 6.0));
    assert_eq!(several.front(), 3, "the second hides the word of the first");
    several.click(cell(1.0, 2.0));
    assert_eq!(several.front(), 2);
    // Beside the second one the first shows again.
    several.windows.moved(2, [3_000.0, 260.0]);
    several.keys_go_to(3);
    several.click(there(20.0, 6.0));
    assert_eq!(several.front(), 1);
}

#[test]
fn each_window_counts_its_own_pixels() {
    let mut several = two("background_opacity = 0.0");
    let now = several.now;
    // The second one is on a screen with twice as many pixels.
    several.desk(2).resized([1_648.0, 1_040.0], 2.0, now);
    several.pass(std::time::Duration::from_secs(1));
    let [x, y] = there(20.0, 6.0);
    several.click([x, y]);
    assert_eq!(several.front(), 2);
    several.click([x * 2.0, y * 2.0]);
    assert_eq!(several.front(), 1);
}
