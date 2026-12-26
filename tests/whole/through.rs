//! The click through the glass: what shows through and is clicked comes to the front.

use draken::commands::Command;
use draken::config::{Config, Tab};
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::{Select, ShellEvent};
use draken::pace::Seen;
use draken::sheet::{Act, Shows};

use super::support::several::Several;
use super::support::table::Table;

/// The middle of a cell of a window that is not split: 10 x 20 pixels each.
fn cell(column: f32, row: f32) -> [f32; 2] {
    [12.0 + 10.0 * column + 5.0, 40.0 + 20.0 * row + 10.0]
}

/// The place in the window where that cell of a terminal shows that is so many behind the front.
fn behind(depth: f32, column: f32, row: f32) -> [f32; 2] {
    let scale = 1.0 - 0.043 * depth;
    let [x, y] = cell(column, row);
    [
        824.0 * (1.0 - scale) / 2.0 + x * scale,
        532.0 * (1.0 - scale) * 0.19 + y * scale,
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

/// Two windows of 824 x 532 points, the second in front and 100 points right and 60 points below the first.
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
    // The second split begins at 824 pixels.
    let at = [824.0 + 12.0 + 25.0 - 100.0, 40.0 + 6.0 * 20.0 + 10.0 - 60.0];
    several.keys_go_to(1);
    several.click([20.0, 300.0]);
    assert_eq!(several.desk(1).current(), Some(1));
    several.keys_go_to(2);
    several.click(at);
    assert_eq!(several.front(), 1);
    assert_eq!(
        several.desk(1).current(),
        Some(3),
        "2 is in the other window"
    );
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
    several.desk(2).resized([1_648.0, 1_064.0], 2.0, now);
    several.pass(std::time::Duration::from_secs(1));
    let [x, y] = there(20.0, 6.0);
    several.click([x, y]);
    assert_eq!(several.front(), 2);
    several.click([x * 2.0, y * 2.0]);
    assert_eq!(several.front(), 1);
}

/// Two clear windows as in `two`, or with these settings. The second one is in front; a place of the first one is
/// 100 pixels further left and 60 further up in it.
fn clear(more: &str) -> Several {
    two(&format!("background_opacity = 0.0\n{more}"))
}

/// A click with Cmd in the window with the keys.
fn cmd_click(several: &mut Several, at: [f32; 2]) {
    several.drag(at, at, Mods::CMD);
}

/// The program of a shell asks for the clicks of the mouse.
fn takes_the_mouse(several: &mut Several, index: usize) {
    let shell = several.shell(index);
    let mut puppet = shell.lock().unwrap();
    puppet.screen.modes.mouse = Asked::Clicks;
    puppet.screen.modes.mouse_writing = Writing::Sgr;
    puppet.output = true;
    drop(puppet);
    several.pass(std::time::Duration::from_secs(1));
    several.sent();
}

#[test]
fn a_click_with_cmd_anywhere_on_a_window_behind_brings_it() {
    for (at, why) in [
        (there(30.0, 12.0), "an empty row"),
        (there(20.0, 6.0), "a letter of it"),
        ([720.0, 240.0], "its right margin"),
        ([300.0, 466.0], "its lower margin"),
        (cell(1.0, 0.0), "where the front has a letter of its own"),
    ] {
        let mut several = clear("");
        cmd_click(&mut several, at);
        assert_eq!(several.front(), 1, "{why}");
        assert_eq!(
            several.orders.last(),
            Some(&(1, draken::desk::Order::Front))
        );
    }
    // The first window further right and lower than the second: its strip and its left margin lie under that one.
    for (at, why) in [
        ([150.0, 50.0], "its strip"),
        ([54.0, 340.0], "its left margin"),
    ] {
        let mut several = clear("");
        several.windows.moved(1, [450.0, 300.0]);
        cmd_click(&mut several, at);
        assert_eq!(several.front(), 1, "{why}");
    }
    let mut several = two("background_opacity = 1.0");
    cmd_click(&mut several, there(30.0, 12.0));
    assert_eq!(several.front(), 1, "through a solid front");
}

#[test]
fn a_program_with_the_mouse_keeps_a_plain_click_and_hears_nothing_of_one_with_cmd() {
    let mut several = clear("");
    takes_the_mouse(&mut several, 1);
    let at = there(30.0, 12.0);
    several.click(at);
    assert_eq!(several.front(), 2, "a plain click is the program's");
    let sent = several.sent();
    assert_eq!(sent[1].matches("\x1b[<0;").count(), 2, "press and release");
    assert_eq!(sent[0], "");
    cmd_click(&mut several, at);
    assert_eq!(several.front(), 1);
    assert_eq!(several.sent(), ["", ""], "no program hears of it");
}

#[test]
fn a_plain_click_beside_the_letters_of_a_window_behind_brings_nothing() {
    let mut several = clear("");
    for at in [there(30.0, 12.0), [720.0, 240.0], cell(1.0, 0.0)] {
        several.click(at);
        assert_eq!(several.front(), 2, "{at:?}");
    }
    several.click(there(20.0, 6.0));
    assert_eq!(several.front(), 1, "on a letter it does, as before");
}

/// Three windows of 824 x 532 points: the third in front at 200, 150; the second at 400, 260; the first at 300, 200.
fn three_windows() -> Several {
    let mut several = clear("");
    several.cmd('n');
    several.windows.moved(3, [200.0, 150.0]);
    several.pass(std::time::Duration::from_secs(1));
    assert_eq!(several.windows.order(), [3, 2, 1]);
    several
}

#[test]
fn of_several_windows_behind_the_nearest_one_at_the_place_comes() {
    let both = [250.0, 150.0];
    let only_the_first = [120.0, 150.0];
    let none = [50.0, 250.0];
    for (at, front, why) in [
        (both, 2, "the second lies over the first there"),
        (only_the_first, 1, "left of the second"),
        (none, 3, "left of both"),
    ] {
        let mut several = three_windows();
        cmd_click(&mut several, at);
        assert_eq!(several.front(), front, "{why}");
    }
    let mut several = three_windows();
    let now = several.now;
    several.windows.seen(2, Seen::Not, now);
    cmd_click(&mut several, both);
    assert_eq!(several.front(), 1, "a covered window is passed over");
    let mut several = three_windows();
    several.windows.seen(1, Seen::Not, now);
    cmd_click(&mut several, only_the_first);
    assert_eq!(
        several.front(),
        3,
        "and nothing comes where only that one lies"
    );
}

/// How far a window is with closing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Closing {
    /// It is gone.
    Gone,
    /// It is still on the screen without a terminal, and waits for a program that ignores the hang-up.
    Still,
}

/// The only program of a window ends by itself, and the window closes.
fn closes(several: &mut Several, number: usize, closing: Closing) {
    let shell = several.shell(number - 1);
    let mut puppet = shell.lock().unwrap();
    puppet.ignores_hang_up = closing == Closing::Still;
    puppet.events.push_back(ShellEvent::Ended(Some(0)));
    puppet.output = true;
    drop(puppet);
    several.turn();
    several.turn();
    let is_there = several.windows.order().contains(&number);
    assert_eq!(is_there, closing == Closing::Still);
    assert!(!is_there || several.desk(number).order().is_empty());
}

/// A click with Cmd in the third of three windows, during which these windows close.
fn click_while_closing(several: &mut Several, at: [f32; 2], windows: &[(usize, Closing)]) {
    let now = several.now;
    let desk = several.desk(3);
    desk.mouse_moved(at, Mods::CMD, now);
    desk.mouse_pressed(Button::Left, Mods::CMD, now);
    for (number, closing) in windows {
        closes(several, *number, *closing);
    }
    // The app drops what the mouse does in a window that is gone; at the worst the next one hears of it.
    let hears = several.front();
    let desk = several.desk(hears);
    desk.mouse_released(Button::Left, Mods::CMD, now);
    several.turn();
}

#[test]
fn a_window_behind_that_closes_during_the_click_is_passed_over() {
    let both = [250.0, 150.0];
    for closing in [Closing::Gone, Closing::Still] {
        let mut several = three_windows();
        click_while_closing(&mut several, both, &[(2, closing)]);
        assert_eq!(several.front(), 1, "the next one there, {closing:?}");
        assert_eq!(
            several.orders.last(),
            Some(&(1, draken::desk::Order::Front))
        );
        let mut several = three_windows();
        click_while_closing(&mut several, both, &[(2, closing), (1, closing)]);
        assert_eq!(several.front(), 3, "none is left there, {closing:?}");
    }
}

#[test]
fn a_window_in_front_that_closes_during_the_click_brings_nothing() {
    let only_the_first = [120.0, 150.0];
    let mut several = three_windows();
    click_while_closing(&mut several, only_the_first, &[(3, Closing::Gone)]);
    assert_eq!(several.windows.order(), [2, 1]);
    let mut several = three_windows();
    click_while_closing(&mut several, only_the_first, &[(3, Closing::Still)]);
    assert_eq!(several.windows.order(), [3, 2, 1]);
}

#[test]
fn a_split_window_comes_whole_with_the_split_that_was_clicked() {
    for (x, part) in [(100.0, 1), (924.0, 3), (1_748.0, 4), (100.0, 1)] {
        let mut several = clear("");
        several.keys_go_to(1);
        several.cmd('d');
        several.cmd('d');
        // Another one is selected than the one that will be clicked.
        let other = if part == 1 {
            [1_748.0, 300.0]
        } else {
            [100.0, 300.0]
        };
        several.click(other);
        assert_ne!(several.desk(1).current(), Some(part));
        // The one in front lies over the part that will be clicked.
        let [left, top, ..] = several.places[&1];
        several.windows.moved(2, [left + x - 100.0, top + 60.0]);
        several.keys_go_to(2);
        cmd_click(&mut several, [100.0, 300.0 - 60.0]);
        assert_eq!(several.front(), 1, "{x}");
        assert_eq!(several.desk(1).current(), Some(part), "{x}");
        let count = several.desk(1).cluster().unwrap().count();
        assert_eq!(count, 3, "all its splits are there");
    }
}

#[test]
fn a_drag_with_cmd_brings_nothing_and_marks_text() {
    let mut several = clear("");
    let at = there(30.0, 12.0);
    several.drag(at, [at[0] + 60.0, at[1]], Mods::CMD);
    assert_eq!(several.front(), 2);
    let selects = std::mem::take(&mut several.shell(1).lock().unwrap().selects);
    assert!(matches!(selects[..], [Select::From(..), Select::To(_)]));
}

#[test]
fn switched_off_no_click_goes_through_the_glass() {
    let mut several = clear("click_through = false");
    for at in [there(30.0, 12.0), there(20.0, 6.0), cell(1.0, 0.0)] {
        cmd_click(&mut several, at);
        assert_eq!(several.front(), 2, "with Cmd {at:?}");
    }
    several.click(there(20.0, 6.0));
    assert_eq!(several.front(), 2, "a plain click on a letter");
    // In one window too: the letter of a terminal behind.
    let mut table = Table::new("background_opacity = 0.5\nclick_through = false");
    table.cmd('t');
    table.settle();
    table.show(0, &["one", "", "one"]);
    table.show(1, &["two"]);
    table.frame();
    for mods in [Mods::NONE, Mods::CMD] {
        table.click_with(Button::Left, behind(1.0, 1.0, 2.0), mods);
        assert_eq!(table.desk.order(), [2, 1]);
    }
}

/// The key that stands in the line of the switch in the open menu.
fn switch_says(table: &Table) -> String {
    let sheets = table.desk.sheets();
    let texts = sheets[0].pieces.iter().filter_map(|one| match &one.shows {
        Shows::Text(text, _) => Some(text.clone()),
        Shows::Fill(..) | Shows::Patch(_) | Shows::Frame(_) | Shows::Face(..) => None,
    });
    let mut after = texts.skip_while(|text| text != "Click through");
    after.nth(1).expect("the line of the switch")
}

#[test]
fn the_line_of_the_menu_flips_the_switch_and_says_how_it_stands() {
    let mut table = Table::new("");
    let at = [100.0, 100.0];
    table.right_click(at);
    assert_eq!(switch_says(&table), "on");
    table.choose(&Act::Command(Command::FlipClickThrough));
    table.settle();
    assert!(table.desk.sheets().is_empty(), "the menu is closed");
    assert!(!table.desk.config().click_through);
    table.right_click(at);
    assert_eq!(switch_says(&table), "off");
    // Without selected text the arrows reach it as the ninth line.
    for _ in 0..9 {
        table.press(Key::Down, "", Mods::NONE);
    }
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert!(table.desk.sheets().is_empty());
    assert!(table.desk.config().click_through);
    assert_eq!(table.sent(0), "", "the program hears nothing of it");
}

#[test]
fn the_switch_is_remembered_and_the_other_windows_follow() {
    let mut several = clear("");
    let now = several.now;
    several.desk(2).command(Command::FlipClickThrough, now);
    several.pass(std::time::Duration::from_secs(1));
    assert!(!several.desk(1).config().click_through, "the other window");
    cmd_click(&mut several, there(30.0, 12.0));
    assert_eq!(
        several.front(),
        2,
        "it is off in the window that was not asked"
    );
    let kept = several.world.state.lock().unwrap().look.clone();
    assert!(kept.unwrap().contains("click_through = false"));
    // Draken started again in the same world.
    let mut table = Table::in_world(std::sync::Arc::clone(&several.world));
    table.open();
    table.settle();
    assert!(!table.desk.config().click_through);
}

#[test]
fn the_switch_stands_once_in_the_tab_glass_and_a_wrong_value_is_not_taken() {
    let about = Config::about();
    let own: Vec<_> = about
        .iter()
        .filter(|one| one.name == "click_through")
        .collect();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].tab, Tab::Glass);
    assert!(Config::default().click_through, "on at the start");
    let table = Table::new("click_through = \"yes\"");
    assert!(table.desk.config().click_through, "the start value holds");
}
