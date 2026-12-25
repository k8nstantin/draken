//! A terminal with splits on all four sides: added, made virtual and brought back, selected, pulled and closed.

use std::path::Path;
use std::time::Duration;

use draken::arrows::Way;
use draken::commands::Command;
use draken::config::Kind;
use draken::desk::Order;
use draken::frame::{Paint, Quad};
use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::{Scroll, Select, Size};
use draken::parts::Side;
use draken::sheet::Act;
use draken::theme::Colour;

use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
const WINDOW: [f32; 2] = [824.0, 520.0];
const SHIFT: Mods = Mods::CMD.with(Mods::SHIFT);
const OPTION: Mods = Mods::CMD.with(Mods::OPTION);
const BLUE: Colour = Colour::hex(0x4f_d8_ff);

const fn arrow(side: Side) -> Key {
    match side {
        Side::Left => Key::Left,
        Side::Right => Key::Right,
        Side::Up => Key::Up,
        Side::Down => Key::Down,
    }
}

/// Splits the selected one on a side, with the key.
fn split(table: &mut Table, side: Side) {
    table.press(arrow(side), "", SHIFT);
    table.settle();
}

/// 1 has 2 on the right, and 3 below it.
///
/// The strip has 28 of the 520 points, and 1 and 3 share the other 492: so 3 begins at 28 + 246 = 274.
fn mixed(settings: &str) -> Table {
    let mut table = Table::new(settings);
    split(&mut table, Side::Right);
    split(&mut table, Side::Down);
    assert_eq!(table.row(), [1, 3, 2]);
    table
}

/// 1 has 2 and 3 on the left, 4 above it, 5 and 6 below it, and 7 on the right, in a window with room for them.
///
/// The four columns have 406 points each, and the four in that of the terminal have 255 of the 1020 below the strip.
pub fn around(settings: &str) -> Table {
    let mut table = Table::new(settings);
    table.desk.resized([1_624.0, 1_048.0], 1.0, table.now);
    for side in [
        Side::Left,
        Side::Left,
        Side::Up,
        Side::Down,
        Side::Down,
        Side::Right,
    ] {
        split(&mut table, side);
    }
    assert_eq!(table.row(), [3, 2, 4, 1, 5, 6, 7]);
    table
}

fn size(table: &Table, number: usize) -> (usize, usize) {
    let Size { columns, rows, .. } = table.shell(number - 1).lock().unwrap().size.unwrap();
    (columns, rows)
}

fn front(table: &Table) -> u8 {
    table.selected()
}

/// Makes these splits virtual, one after the other.
pub fn hide(table: &mut Table, numbers: &[u8]) {
    for number in numbers {
        table.desk.select(*number);
        table.cmd('b');
    }
}

fn pull(table: &mut Table, from: [f32; 2], to: [f32; 2]) {
    table.point(from);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.point(to);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    table.settle();
}

#[test]
fn each_arrow_key_splits_on_its_side_and_the_new_one_has_the_keys() {
    let [wide, high] = WINDOW;
    for (side, row, places, sizes) in [
        (
            Side::Left,
            [2, 1],
            [[0.0, 0.0, 412.0, high], [412.0, 0.0, 412.0, high]],
            [(38, 23); 2],
        ),
        (
            Side::Right,
            [1, 2],
            [[0.0, 0.0, 412.0, high], [412.0, 0.0, 412.0, high]],
            [(38, 23); 2],
        ),
        (
            Side::Up,
            [2, 1],
            [[0.0, 0.0, wide, 274.0], [0.0, 274.0, wide, 246.0]],
            [(80, 11); 2],
        ),
        (
            Side::Down,
            [1, 2],
            [[0.0, 0.0, wide, 274.0], [0.0, 274.0, wide, 246.0]],
            [(80, 11); 2],
        ),
    ] {
        let mut table = Table::new("");
        table.says(0, "at:/tmp/shop/");
        split(&mut table, side);
        assert_eq!(table.row(), row, "{side:?}");
        assert_eq!(table.places(), places, "{side:?}");
        assert_eq!([size(&table, 1), size(&table, 2)], sizes, "{side:?}");
        table.type_text("x");
        assert_eq!([table.sent(0), table.sent(1)], ["", "x"], "{side:?}");
        let order = table.shell(1).lock().unwrap().order.clone().unwrap();
        assert_eq!(order.folder.as_deref(), Some(Path::new("/tmp/shop")));
    }
}

#[test]
fn each_line_of_the_menu_and_each_monster_on_it_splits_on_its_side() {
    for side in Side::ALL {
        let row = match side {
            Side::Left | Side::Up => [2, 1],
            Side::Right | Side::Down => [1, 2],
        };
        let is_below = matches!(side, Side::Up | Side::Down);
        let mut table = Table::new("");
        table.right_click([100.0, 100.0]);
        table.choose(&Act::Command(Command::Split(side)));
        table.settle();
        assert_eq!(table.row(), row, "{side:?}");
        assert_eq!(table.places()[1][1] > 0.0, is_below, "{side:?}");
        let look = |table: &Table, number| {
            let look = table.desk.terminal(number).unwrap().look;
            (look.letters.code(), look.monster)
        };
        assert_eq!(look(&table, 2), look(&table, 1), "{side:?}");
        for place in 0..6 {
            let mut table = Table::new("");
            table.right_click([100.0, 100.0]);
            let sheets = table.desk.sheets();
            let acts = sheets[0].pieces.iter().filter_map(|one| one.act.clone());
            let on_side = |act: &Act| matches!(act, Act::Split(one, _) if *one == side);
            let themes: Vec<Act> = acts.filter(on_side).collect();
            assert_eq!(themes.len(), 6, "{side:?}");
            table.choose(&themes[place]);
            table.settle();
            assert_eq!(table.row(), row, "{side:?} {place}");
            assert_eq!(table.places()[1][1] > 0.0, is_below, "{side:?} {place}");
            let wanted = [
                ("#4fd8ff", Kind::Squid),
                ("#00ff41", Kind::Slime),
                ("#ffb000", Kind::Shades),
                ("#ff4fa3", Kind::Dragon),
                ("#b9ff00", Kind::Skull),
                ("#ffffff", Kind::Fang),
            ][place];
            assert_eq!(look(&table, 2), (wanted.0.to_owned(), wanted.1));
        }
    }
}

#[test]
fn in_a_window_without_splits_the_arrow_down_still_dissolves() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.order(), [2, 1]);
    table.press(Key::Down, "", OPTION);
    table.pass(SECOND * 2);
    assert_eq!(table.desk.order(), [1, 2]);
    assert!(table.row().is_empty());
}

#[test]
fn a_line_that_lies_is_pulled_up_and_down_as_far_as_three_rows() {
    let mut table = Table::new("");
    split(&mut table, Side::Down);
    // Three rows of 20 and 24 above and below them: the line stops at 28 + 84 and at 520 - 84.
    for (to, line, rows) in [(0.0, 112.0, [3, 19]), (520.0, 436.0, [19, 3])] {
        let from = table.places()[1][1];
        pull(&mut table, [300.0, from + 3.0], [700.0, to]);
        assert_eq!(table.places()[1][1], line, "{to}");
        assert_eq!([size(&table, 1).1, size(&table, 2).1], rows, "{to}");
        assert_eq!([size(&table, 1).0, size(&table, 2).0], [80, 80]);
    }
    pull(&mut table, [300.0, 436.0], [300.0, 300.0]);
    assert_eq!(table.places()[1][1], 300.0);
    assert_eq!(table.sent(0) + &table.sent(1), "", "no program heard of it");
}

#[test]
fn near_a_line_that_lies_it_lights_up_and_the_pointer_goes_up_and_down() {
    let mut table = Table::new("edge_points = 16.0");
    split(&mut table, Side::Down);
    // Strip and edge end at 44, the edge at the bottom begins at 504: the line is at 274.
    let line = table.places()[1][1];
    assert_eq!(line, 274.0);
    table.orders.clear();
    table.point([400.0, line]);
    table.turn();
    let arrows = Order::Point(Some((Way::UpDown, BLUE)));
    assert_eq!(table.orders, [arrows]);
    let lit = |quad: &Quad| {
        quad.paint == Paint::Always as u32 && quad.place == [16.0, 266.0, 792.0, 16.0]
    };
    assert_eq!(table.frame().quads.iter().filter(|one| lit(one)).count(), 1);
    table.orders.clear();
    table.point([400.0, line + 9.0]);
    table.turn();
    assert_eq!(table.orders, [Order::Point(None)]);
    assert!(!table.frame().quads.iter().any(lit));
}

#[test]
fn where_there_is_no_room_on_a_side_nothing_is_split_there() {
    let mut table = Table::new("");
    let mut count = 1;
    loop {
        let before = (table.row(), table.places());
        split(&mut table, Side::Down);
        if table.row() == before.0 || count > 9 {
            assert_eq!((table.row(), table.places()), before);
            break;
        }
        count += 1;
    }
    // Below the strip there are 492 points, and three rows with what is free around them need 84.
    assert_eq!(count, 5);
    assert!(table.notice().unwrap().starts_with("No room"));
    split(&mut table, Side::Up);
    assert_eq!(table.row().len(), 5);
    split(&mut table, Side::Left);
    assert_eq!(table.row().len(), 6, "beside it there is room");
}

#[test]
fn the_mouse_reaches_the_split_under_it_above_and_below() {
    let mut table = mixed("");
    let (upper, lower) = ([200.0, 100.0], [200.0, 400.0]);
    table.click(upper);
    assert_eq!(front(&table), 1);
    table.click(lower);
    assert_eq!(front(&table), 3);
    // The wheel scrolls the one under it and selects nothing.
    table.point(upper);
    table.desk.wheel(40.0, Mods::NONE, table.now);
    let scrolled = |index| table.shell(index).lock().unwrap().scrolled.clone();
    assert_eq!((scrolled(0), scrolled(2)), (vec![Scroll::Lines(2)], vec![]));
    assert_eq!(front(&table), 3);
    // A selection that is pulled over the line stays in the split it began in.
    table.click(lower);
    pull(&mut table, upper, lower);
    let last = |index| match table.shell(index).lock().unwrap().selects.last() {
        Some(Select::To(spot)) => Some(spot.row),
        _ => None,
    };
    assert_eq!((last(0), last(2)), (Some(10), None));
    // A program with the mouse gets places of its own split: its first row is 12 below the line at 274.
    {
        let shell = table.shell(2);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Clicks, Writing::Sgr);
    }
    table.show(2, &["htop"]);
    table.pass(SECOND / 10);
    table.click([12.0 + 25.0, 274.0 + 12.0 + 65.0]);
    assert_eq!(table.sent(2), "\u{1b}[<0;3;4M\u{1b}[<0;3;4m");
    assert_eq!([table.sent(0), table.sent(1)], ["", ""]);
    // A dropped file goes to the one under the mouse too.
    for (at, number, index) in [(upper, 1, 0), (lower, 3, 2)] {
        table
            .desk
            .dropped(Path::new("/tmp/a.txt"), Some(at), table.now);
        table.settle();
        assert_eq!(front(&table), number);
        assert!(table.sent(index).contains("/tmp/a.txt"), "{number}");
    }
}

#[test]
fn a_letter_is_found_in_the_lower_split_and_not_in_the_one_above() {
    use draken::desk::Showing;
    let mut table = mixed("rain = 0.0\nbackground_opacity = 0.5");
    table.show(0, &["upper"]);
    table.show(2, &["lower"]);
    table.pass(SECOND);
    let shows = |at| table.desk.shows(at, table.now);
    assert_eq!(shows([17.0, 40.0 + 10.0]), Showing::Letter(1));
    assert_eq!(shows([17.0, 286.0 + 10.0]), Showing::Letter(3));
    assert_eq!(shows([17.0, 286.0 + 50.0]), Showing::Behind);
}

#[test]
fn a_shell_that_does_not_come_leaves_the_splits_above_and_below_as_they_are() {
    use super::support::world::Goes;
    for how in [Goes::Wrong, Goes::Nowhere] {
        let mut table = Table::new("");
        table.world.goes("start_shell", how);
        table.press(Key::Down, "", SHIFT);
        table.pass(SECOND * 4);
        assert_eq!(table.row(), [1, 2], "{how:?}");
        table.press(Key::Up, "", OPTION);
        table.type_text("on");
        assert_eq!(table.sent(0), "on", "{how:?}");
        table.world.goes("start_shell", Goes::Well);
    }
}

#[test]
fn a_split_of_a_split_stands_on_that_side_of_the_terminal_and_the_newest_furthest_out() {
    let mut table = around("stack_max = 8");
    let (column, row) = (406.0, 255.0);
    assert_eq!(
        table.places(),
        [
            [0.0, 0.0, column, 1_048.0],
            [column, 0.0, column, 1_048.0],
            [2.0 * column, 0.0, column, 28.0 + row],
            [2.0 * column, 28.0 + row, column, row],
            [2.0 * column, 28.0 + 2.0 * row, column, row],
            [2.0 * column, 28.0 + 3.0 * row, column, row],
            [3.0 * column, 0.0, column, 1_048.0],
        ]
    );
    let sizes = [1, 2, 3, 4, 5, 6, 7].map(|number| size(&table, number));
    let (high, low) = ((38, 49), (38, 11));
    assert_eq!(sizes, [low, high, high, low, low, low, high]);
    // An eighth one is the last there may be; nothing is added after it.
    table.cmd('2');
    split(&mut table, Side::Right);
    assert_eq!(table.row(), [3, 2, 4, 1, 5, 6, 7, 8]);
    split(&mut table, Side::Up);
    assert_eq!(table.row().len(), 8);
    assert_eq!(table.notice().as_deref(), Some("8 terminals are the most"));
    // Another terminal has its own eight.
    table.cmd('t');
    table.settle();
    split(&mut table, Side::Left);
    assert_eq!(table.row(), [10, 9]);
}

#[test]
fn a_new_terminal_has_no_splits_and_starts_in_the_folder_of_the_selected_one() {
    let mut table = mixed("");
    table.says(1, "at:/tmp/shop/");
    table.cmd('2');
    table.cmd('t');
    table.settle();
    assert_eq!((table.row(), front(&table)), (vec![], 4));
    let order = table.shell(3).lock().unwrap().order.clone().unwrap();
    assert_eq!(order.folder.as_deref(), Some(Path::new("/tmp/shop")));
    table.cmd('1');
    assert_eq!(table.row(), [1, 3, 2], "the other one is as it was");
}

#[test]
fn a_virtual_split_runs_on_with_its_size_and_the_others_get_its_room() {
    let mut table = around("");
    let before = size(&table, 3);
    table.desk.select(3);
    table.cmd('b');
    assert_eq!((front(&table), table.row()), (1, vec![2, 4, 1, 5, 6, 7]));
    assert_eq!(table.badges(), [(2, "+1 virtual")]);
    assert_eq!(size(&table, 3), before, "it keeps the size it had");
    assert_eq!(size(&table, 2).0, 51, "a third of the window");
    assert_eq!(table.places().len(), 6);
    // It is alive: what it prints is kept, and it needs no frame.
    table.show(2, &["still here"]);
    table.pass(SECOND);
    let text = |table: &Table| {
        let screen = &table.desk.terminal(3).unwrap().screen;
        screen
            .cells
            .iter()
            .map(|cell| cell.char)
            .collect::<String>()
    };
    assert!(!table.shell(2).lock().unwrap().hung_up);
    hide(&mut table, &[2]);
    assert_eq!(table.badges(), [], "none of that side is in sight");
    assert_eq!(table.row(), [4, 1, 5, 6, 7]);
    // Its small monster brings it back, furthest out on its side.
    let first_split = 1_624.0 - 6.0 - 6.0 * 36.0 - 3.0 * 10.0 + 18.0;
    table.click([first_split, 10.0]);
    assert_eq!((front(&table), table.row()[0]), (3, 3));
    table.pass(SECOND);
    assert!(text(&table).starts_with("still here"));
    assert_eq!(table.badges(), [(3, "+1 virtual")]);
    table.cmd('2');
    assert_eq!(table.row(), [2, 3, 4, 1, 5, 6, 7], "its number does so too");
    // The terminal itself cannot be virtual, by key or by menu.
    table.cmd('1');
    table.cmd('b');
    assert_eq!(table.row().len(), 7);
    assert!(table.notice().unwrap().contains("only its splits"));
}

#[test]
fn a_menu_line_makes_the_split_under_it_virtual() {
    let mut table = mixed("");
    table.right_click([600.0, 100.0]);
    table.choose(&Act::Command(Command::MakeVirtual));
    assert_eq!((table.row(), front(&table)), (vec![1, 3], 1));
    assert!(table.desk.sheets().is_empty());
    assert_eq!(table.world.calls("start_shell"), 3);
}

#[test]
fn those_that_do_not_show_follow_a_new_size_once_when_it_has_settled() {
    // A solid background: through the glass the one behind would show, and get its size at once.
    let mut table = Table::new("background_opacity = 1.0");
    split(&mut table, Side::Right);
    split(&mut table, Side::Right);
    hide(&mut table, &[3]);
    let hidden = size(&table, 3);
    table.cmd('t');
    table.settle();
    for step in 1..=5_u8 {
        let wide = 824.0 + 160.0 * f32::from(step);
        table.desk.resized([wide, 520.0], 1.0, table.now);
        table.pass(SECOND / 20);
        assert_eq!(size(&table, 4).0, 80 + 16 * usize::from(step), "it shows");
        assert_eq!(size(&table, 1).0, 38, "not yet");
    }
    table.pass(SECOND / 2);
    assert_eq!([size(&table, 1).0, size(&table, 2).0], [78, 78]);
    assert_eq!(size(&table, 3), hidden, "a virtual one has no place");
}

#[test]
fn the_arrows_go_to_what_stands_on_their_side_and_across_from_the_cursor() {
    let mut table = around("");
    let go = |table: &mut Table, from: u8, side| {
        table.desk.select(from);
        table.press(arrow(side), "", OPTION);
        front(table)
    };
    use Side::{Down, Left, Right, Up};
    for (from, side, to) in [
        (1, Left, 2),
        (2, Left, 3),
        (3, Left, 3),
        (3, Right, 2),
        (1, Up, 4),
        (4, Up, 4),
        (4, Down, 1),
        (1, Down, 5),
        (5, Down, 6),
        (6, Down, 6),
        (6, Up, 5),
        (4, Left, 2),
        (6, Right, 7),
        (7, Right, 7),
        (7, Up, 7),
        (2, Down, 2),
    ] {
        assert_eq!(go(&mut table, from, side), to, "{from} {side:?}");
    }
    // Beside the whole column it is the one at the height of the cursor.
    for (row, to) in [(0, 4), (14, 1), (26, 5), (45, 6)] {
        let mut lines = vec![""; row];
        lines.push("ls");
        table.show(6, &lines);
        table.pass(SECOND / 10);
        assert_eq!(go(&mut table, 7, Left), to, "row {row}");
    }
    assert_eq!(table.row().len(), 7, "nothing was split or moved");
    assert!(table.desk.preview().is_none());
}

#[test]
fn the_arrow_down_dissolves_only_a_terminal_without_splits() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    split(&mut table, Side::Right);
    table.press(Key::Down, "", OPTION);
    table.pass(SECOND * 2);
    assert_eq!(table.desk.order(), [2, 1], "it has one, and none below");
    // Also when that one is virtual: a terminal with splits is no sheet of glass.
    hide(&mut table, &[3]);
    table.press(Key::Down, "", OPTION);
    table.pass(SECOND * 2);
    assert_eq!(table.desk.order(), [2, 1]);
    table.cmd('1');
    table.press(Key::Down, "", OPTION);
    table.pass(SECOND * 2);
    assert_eq!(table.desk.order(), [2, 1], "that without any goes behind");
}

#[test]
fn a_line_that_stands_goes_through_the_whole_height_and_stops_at_ten_columns() {
    let mut table = mixed("");
    // The terminal and what is below it get narrower together; at 412 both lines meet at 274.
    for (at, to, columns) in [(400.0, 0.0, 10), (100.0, 824.0, 67), (274.0, 412.0, 38)] {
        let from = table.places()[0][2];
        pull(&mut table, [from, at], [to, at]);
        let sizes = [size(&table, 1), size(&table, 3)];
        assert_eq!(sizes, [(columns, 11), (columns, 11)], "{to}");
    }
    assert_eq!(size(&table, 2).0, 38);
}

#[test]
fn thin_lines_stand_and_lie_between_the_splits() {
    // The fire is around the selected one; in a window behind there is none, and only the lines are left.
    let mut table = mixed("rain = 0.0\nmonster_moves = false");
    table.desk.seen(draken::pace::Seen::Behind, table.now);
    let frame = table.frame();
    let thin = |quad: &&Quad| {
        let [_, _, wide, high] = quad.place;
        // The small monsters have dots as thin as that, but none as long.
        quad.paint == Paint::Always as u32 && wide.min(high) == 1.0 && wide.max(high) > 100.0
    };
    let lines = frame.quads.iter().filter(thin).map(|one| one.place);
    let lines: Vec<_> = lines.collect();
    assert_eq!(lines, [[411.5, 28.0, 1.0, 492.0], [0.0, 273.5, 412.0, 1.0]]);
}

#[test]
fn rain_and_fire_stay_inside_of_their_split() {
    let mut table = mixed("rain = 1.0");
    table.cmd('3');
    let frame = table.frame();
    let places = table.places();
    for (layer, &[left, top, wide, high]) in frame.layers.iter().zip(&places) {
        let range = layer.quads.start as usize..layer.quads.end as usize;
        let rain = frame.quads[range].iter();
        let rain: Vec<_> = rain.filter(|one| one.paint == Paint::Rain as u32).collect();
        assert!(rain.len() > 20, "{}", rain.len());
        for quad in rain {
            let [x, y, w, h] = quad.place;
            assert!(x >= left && x + w <= left + wide, "{:?}", quad.place);
            assert!(y >= top && y + h <= top + high, "{:?}", quad.place);
        }
    }
    // The fire is around the lower one, from its line down and as wide as the terminal. What else is solid below the
    // strip is the line beside the right split, half a point to the left of 412.
    let above = frame.layers.last().unwrap().quads.clone();
    let solid = frame.quads[above.start as usize..above.end as usize].iter();
    let solid = solid.filter(|one| one.paint == Paint::Always as u32);
    let below = solid.filter(|one| one.place[1] >= 28.0 && one.place[0] < 411.0);
    let fire: Vec<_> = below.collect();
    assert!(fire.len() > 200, "{}", fire.len());
    for quad in fire {
        let [x, y, w, _] = quad.place;
        assert!(y >= 273.5 && x + w <= 412.5, "{:?}", quad.place);
    }
}

#[test]
fn a_split_that_closes_leaves_its_room_and_brings_no_virtual_one_forward() {
    let mut table = around("ask_save = false");
    hide(&mut table, &[3, 6]);
    assert_eq!(table.row(), [2, 4, 1, 5, 7]);
    for (closed, row) in [
        (2, vec![4, 1, 5, 7]),
        (5, vec![4, 1, 7]),
        (7, vec![4, 1]),
        (4, vec![]),
    ] {
        table.desk.select(closed);
        table.cmd('w');
        table.settle();
        assert_eq!((table.row(), front(&table)), (row, 1), "{closed}");
    }
    assert_eq!(table.places(), [[0.0, 0.0, 1_624.0, 1_048.0]]);
    // The two virtual ones are still there. One of them ends by itself, the other one closes from its small monster.
    table.ends(2, Some(0));
    assert_eq!(table.desk.parts().unwrap().numbers(), [1, 6]);
    table.click([1_600.0, 10.0]);
    assert_eq!(table.row(), [1, 6]);
    table.cmd('w');
    table.settle();
    assert_eq!(table.desk.parts().unwrap().numbers(), [1]);
    assert_eq!(table.desk.order(), [1]);
}

#[test]
fn closing_a_terminal_with_splits_is_asked_and_saves_all_texts_or_none() {
    use draken::sheet::Reply;
    for (reply, saves, closes) in [
        (Reply::Yes, 3, true),
        (Reply::No, 0, true),
        (Reply::Stay, 0, false),
    ] {
        // It is asked also where texts are never saved: more closes than is in sight.
        let mut table = Table::new("ask_save = false");
        table.cmd('t');
        table.settle();
        split(&mut table, Side::Right);
        split(&mut table, Side::Down);
        for number in ['2', '3', '4'] {
            table.cmd(number);
            table.type_text("x");
        }
        hide(&mut table, &[4]);
        table.cmd('w');
        let question = "Save the text of this terminal and its 2 splits before they close?";
        assert_eq!(table.desk.question().as_deref(), Some(question));
        table.choose(&Act::Answer(reply));
        table.settle();
        assert_eq!(table.world.calls("save"), saves, "{reply:?}");
        let hung_up = |index| table.shell(index).lock().unwrap().hung_up;
        assert_eq!([0, 1, 2, 3].map(hung_up), [false, closes, closes, closes]);
        let order = table.desk.order().to_vec();
        assert_eq!(order, if closes { vec![1] } else { vec![2, 1] });
    }
}

#[test]
fn a_program_that_ends_closes_no_terminal_with_splits() {
    let mut table = mixed("");
    table.ends(0, Some(0));
    assert_eq!(table.row(), [1, 3, 2], "the terminal stays, and says so");
    assert!(table.desk.question().is_none());
    // One that ends in a split closes that split.
    table.ends(1, Some(0));
    table.ends(2, Some(0));
    assert_eq!((table.row(), table.desk.order()), (vec![], &[1][..]));
    // Without splits it is closed as before, and here it was the last one.
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.ends(1, Some(0));
    assert_eq!(table.desk.order(), [1]);
}

#[test]
fn one_that_fills_the_window_goes_back_when_another_one_is_selected() {
    let mut table = mixed("");
    let before = table.places();
    table.press(Key::Return, "\r", SHIFT);
    assert_eq!(table.places(), [[0.0, 0.0, 824.0, 520.0]]);
    assert_eq!(size(&table, 3), (80, 23));
    table.press(Key::Return, "\r", SHIFT);
    assert_eq!(table.places(), before);
    // An arrow leaves it for the one beside its place.
    table.press(Key::Return, "\r", SHIFT);
    table.press(Key::Up, "", OPTION);
    assert_eq!((front(&table), table.places()), (1, before));
}

#[test]
fn one_that_needs_the_operator_lights_the_strip_and_moves_nothing() {
    const WORDS: [f32; 2] = [400.0, 14.0];
    let mut table = mixed("");
    table.says(0, "at:/tmp/shop/");
    table.says(1, "at:/tmp/tests/");
    table.cmd('1');
    let call = |table: &Table| table.desk.call(table.now).map(|(_, words)| words);
    assert_eq!(call(&table), None);
    // A split in sight.
    table.says(1, "needs-you");
    assert_eq!(
        call(&table).as_deref(),
        Some("shop · right · tests needs you")
    );
    assert_eq!((table.row(), front(&table)), (vec![1, 3, 2], 1));
    table.type_text("x");
    assert_eq!([table.sent(0), table.sent(1)], ["x", ""], "the keys stay");
    // The call ends by itself, and the light goes out.
    table.says(1, "working");
    assert_eq!(call(&table), None);
    // A virtual one, and one of another terminal; the first one that called is named.
    hide(&mut table, &[2]);
    table.cmd('t');
    table.settle();
    table.says(3, "at:/tmp/other/");
    table.cmd('1');
    table.says(1, "needs-you");
    table.says(3, "needs-you");
    let words = "shop · right, virtual · tests needs you (+1)";
    assert_eq!(call(&table).as_deref(), Some(words));
    assert_eq!((table.row(), front(&table)), (vec![1, 3], 1));
    table.frame();
    table.click(WORDS);
    assert_eq!((table.row(), front(&table)), (vec![1, 3, 2], 2));
    assert_eq!(call(&table).as_deref(), Some("other needs you"));
    table.frame();
    table.click(WORDS);
    assert_eq!((table.row(), front(&table)), (vec![], 4));
    assert_eq!(call(&table), None, "the light is out");
    table.frame();
    table.orders.clear();
    table.click(WORDS);
    assert_eq!(
        table.orders,
        [Order::Drag],
        "the strip moves the window again"
    );
}

#[test]
fn a_call_from_where_there_is_no_room_takes_the_outermost_place_of_its_side() {
    let mut table = Table::new("");
    split(&mut table, Side::Right);
    split(&mut table, Side::Right);
    hide(&mut table, &[2]);
    for _ in 0..4 {
        split(&mut table, Side::Right);
    }
    // Six stand side by side, and there is no room for a seventh.
    assert_eq!(table.row(), [1, 3, 4, 5, 6, 7]);
    table.cmd('1');
    let before = table.places();
    // Its small monster says so, and changes nothing.
    table.cmd('2');
    assert!(table.notice().unwrap().starts_with("No room"));
    assert_eq!((table.row(), front(&table)), (vec![1, 3, 4, 5, 6, 7], 1));
    table.says(1, "needs-you");
    table.frame();
    table.click([400.0, 14.0]);
    assert_eq!((table.row(), front(&table)), (vec![1, 3, 4, 5, 6, 2], 2));
    assert_eq!(table.places(), before);
    assert_eq!(table.desk.parts().unwrap().virtuals(Side::Right), [7]);
}
