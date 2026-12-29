//! The wide edge: it takes the window at once, lights up under the mouse and leaves the text its room.

use std::time::Duration;

use draken::arrows::Way;

use draken::desk::Order;
use draken::frame::{Frame, Paint, Quad};
use draken::grab::{End, Pull};

use draken::keys::{Key, Mods};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::Select;

use draken::theme::Colour;

use super::support::several::Several;
use super::support::table::Table;

/// The colour of the letters at the start.
const INK: Colour = Colour::hex(0x4f_d8_ff);
/// Longer than a held mouse has to rest. constant: past the 500 ms of grab_hold_ms.
const LONG: Duration = Duration::from_millis(600);
/// Inside of the edge, far from every side of a window of 824 x 532.
const MIDDLE: [f32; 2] = [300.0, 300.0];

/// A window with an edge of 16 points.
fn table() -> Table {
    Table::new("edge_points = 16.0")
}

fn press(table: &mut Table, at: [f32; 2], mods: Mods) {
    table.desk.mouse_moved(at, mods, table.now);
    table.desk.mouse_pressed(Button::Left, mods, table.now);
}

fn release(table: &mut Table) {
    let now = table.now;
    table.desk.mouse_released(Button::Left, Mods::NONE, now);
}

/// What the window was told of the mouse since this was last asked.
fn told(table: &mut Table) -> Vec<Order> {
    table.turn();
    let orders = std::mem::take(&mut table.orders).into_iter();
    let of_it = |order: &Order| {
        matches!(
            order,
            Order::Grab(..) | Order::LetGo | Order::Drag | Order::Point(_) | Order::Through(_)
        )
    };
    orders.filter(of_it).collect()
}

fn grabs(table: &mut Table) -> Vec<Order> {
    let told = told(table).into_iter();
    told.filter(|order| !matches!(order, Order::Point(_)))
        .collect()
}

/// The least size of the window: 240 points across, and three rows with the bar, the margins and the edge.
const LEAST: [f64; 2] = [240.0, 144.0];

const fn pull(across: End, down: End) -> Order {
    Order::Grab(Pull { across, down }, LEAST)
}

const fn arrows(way: Way) -> Order {
    Order::Point(Some((way, INK)))
}

/// The places of the bright bars of the lit edge in a frame.
fn lit(frame: &Frame) -> Vec<[f32; 4]> {
    let bright = |quad: &&Quad| quad.paint == Paint::Always as u32 && quad.ink[3] == 235;
    let bright = frame.quads.iter().filter(bright);
    bright
        .map(|quad| quad.place.map(|side| (side * 10.0).round() / 10.0))
        .collect()
}

#[test]
fn a_press_on_a_side_or_a_corner_takes_the_window_at_once() {
    use End::{First, Last, Neither};
    let rows = [
        ([400.0, 0.0], pull(Neither, First)),
        ([400.0, 15.0], pull(Neither, First)),
        ([400.0, 519.0], pull(Neither, Last)),
        ([400.0, 505.0], pull(Neither, Last)),
        ([0.0, 300.0], pull(First, Neither)),
        ([15.0, 300.0], pull(First, Neither)),
        ([823.0, 300.0], pull(Last, Neither)),
        ([809.0, 300.0], pull(Last, Neither)),
        ([31.0, 3.0], pull(First, First)),
        ([793.0, 3.0], pull(Last, First)),
        ([3.0, 489.0], pull(First, Last)),
        ([820.0, 517.0], pull(Last, Last)),
    ];
    for scale in [1.0, 2.0] {
        for settings in ["", "\neffects = \"full\""] {
            let mut table = Table::new(&format!("edge_points = 16.0{settings}"));
            let size = [824.0 * scale, 520.0 * scale];
            table.desk.resized(size, scale, table.now);
            for (at, wanted) in rows {
                // Glass that bulges moves what lies further in; the outermost row stays on the edge.
                let is_outer = at[0] < 4.0 || at[1] < 4.0 || at[0] > 819.0 || at[1] > 515.0;
                if !settings.is_empty() && (!is_outer || at[0] == 31.0 || at[1] == 489.0) {
                    continue;
                }
                press(&mut table, at.map(|side| side * scale), Mods::NONE);
                assert_eq!(grabs(&mut table), [wanted], "{at:?} {scale} {settings}");
                table.pass(LONG);
                assert_eq!(grabs(&mut table), [], "only once");
                release(&mut table);
                assert_eq!(grabs(&mut table), [Order::LetGo], "{at:?}");
            }
        }
    }
}

#[test]
fn it_marks_no_text_and_no_program_hears_of_it() {
    let mut table = table();
    {
        let shell = table.shell(0);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Moves, Writing::Sgr);
    }
    table.show(0, &["htop"]);
    table.pass(Duration::from_millis(100)); // constant: some frames
    table.point(MIDDLE);
    assert_ne!(table.sent(0), "", "it hears of every move");
    let of_before = table.shell(0).lock().unwrap().selects.len();
    press(&mut table, [5.0, 300.0], Mods::NONE);
    table.point([60.0, 300.0]);
    table.pass(LONG);
    release(&mut table);
    table.turn();
    assert_eq!(table.sent(0), "");
    assert_eq!(table.shell(0).lock().unwrap().selects.len(), of_before);
}

#[test]
fn the_side_under_the_mouse_is_lit_and_the_pointer_says_which_way_it_goes() {
    let mut table = table();
    table.point(MIDDLE);
    assert_eq!(told(&mut table), []);
    assert_eq!(lit(&table.frame()), [[0.0; 4]; 0]);
    let right = [813.3, 5.3, 5.3, 521.3];
    let bottom = [5.3, 521.3, 813.3, 5.3];
    table.point([815.0, 300.0]);
    assert_eq!(told(&mut table), [arrows(Way::Across)]);
    assert_eq!(lit(&table.frame()), [right]);
    table.point([820.0, 200.0]);
    assert_eq!(told(&mut table), [], "it is still the same side");
    table.point([815.0, 512.0]);
    assert_eq!(told(&mut table), [arrows(Way::Falling)]);
    assert_eq!(lit(&table.frame()), [right, bottom]);
    table.point([400.0, 522.0]);
    assert_eq!(told(&mut table), [arrows(Way::UpDown)]);
    assert_eq!(lit(&table.frame()), [bottom]);
    table.point(MIDDLE);
    assert_eq!(told(&mut table), [Order::Point(None)]);
    assert_eq!(lit(&table.frame()), [[0.0; 4]; 0]);
    table.point([400.0, 522.0]);
    table.desk.mouse_left();
    assert_eq!(
        told(&mut table),
        [arrows(Way::UpDown), Order::Point(None)],
        "the mouse left the window"
    );
    assert_eq!(lit(&table.frame()), [[0.0; 4]; 0]);
}

#[test]
fn a_mouse_that_goes_along_a_side_draws_one_frame() {
    let mut table = Table::new("edge_points = 16.0\nrain = 0.0\nmonster_moves = false");
    table.point(MIDDLE);
    table.pass(Duration::from_secs(1)); // constant: everything has come to rest
    let before = table.frames();
    for y in 100..400_u16 {
        table.point([5.0, f32::from(y)]);
        table.pass(Duration::from_millis(5)); // constant: as fast as a mouse tells of moves
    }
    assert_eq!(table.frames(), before + 1);
}

#[test]
fn what_is_pulled_stays_lit_until_the_button_comes_up() {
    let mut table = table();
    press(&mut table, [5.0, 300.0], Mods::NONE);
    assert_eq!(
        told(&mut table),
        [arrows(Way::Across), pull(End::First, End::Neither)]
    );
    // A window at its smallest size lets the mouse go on alone, and out of it.
    table.point(MIDDLE);
    table.desk.mouse_left();
    assert_eq!(told(&mut table), []);
    assert_eq!(lit(&table.frame()).len(), 1);
    release(&mut table);
    assert_eq!(told(&mut table), [Order::LetGo, Order::Point(None)]);
    assert_eq!(lit(&table.frame()).len(), 0);
    press(&mut table, [5.0, 300.0], Mods::NONE);
    table.point([-40.0, 300.0]);
    release(&mut table);
    assert_eq!(told(&mut table).last(), Some(&Order::Point(None)));
}

#[test]
fn only_what_is_outside_can_be_pulled_and_is_lit() {
    let mut table = table();
    table.split();
    table.press(Key::Down, "", Mods::CMD.with(Mods::SHIFT));
    table.settle();
    told(&mut table);
    // Two places side by side, a third one below the right one; each is 792 wide and 500 high.
    for x in [800.0, 808.0, 816.0] {
        table.point([x, 200.0]);
        assert_eq!(told(&mut table), [], "between two of them: {x}");
        assert_eq!(lit(&table.frame()), [[0.0; 4]; 0]);
    }
    table.point([1_610.0, 700.0]);
    assert_eq!(
        told(&mut table),
        [arrows(Way::Across)],
        "right of the third"
    );
    table.point([1_000.0, 1_024.0]);
    assert_eq!(told(&mut table), [arrows(Way::UpDown)], "below the third");
    // Below the first one nothing stands: that is its own edge.
    table.point([300.0, 524.0]);
    assert_eq!(told(&mut table), [], "the same way");
    assert_eq!(lit(&table.frame()), [[5.3, 521.3, 813.3, 5.3]]);
    table.point([300.0, 700.0]);
    assert_eq!(told(&mut table), [Order::Point(None)], "a gap");
}

#[test]
fn nothing_but_the_light_is_drawn_on_the_edge() {
    let mut table = Table::new("edge_points = 16.0\nrain = 0.0\nmonster_moves = false");
    table.split();
    let frame = table.frame();
    // But for the trace of black, 1 of 255, that tells the glow where a terminal stands.
    let own = |quad: &&Quad| quad.paint == Paint::Always as u32 && quad.ink[3] > 1;
    let own: Vec<[f32; 4]> = frame
        .quads
        .iter()
        .filter(own)
        .map(|one| one.place)
        .collect();
    assert!(own.len() > 100, "the monsters, the fire and the line");
    for [left, top, wide, high] in &own {
        assert!(*left >= 15.0 && *top >= 16.0, "{left} {top}");
        assert!(
            left + wide <= 1_601.0 && top + high <= 517.0,
            "{left} {top}"
        );
    }
    assert!(own.contains(&[807.5, 16.0, 1.0, 500.0]), "the thin line");
}

#[test]
fn the_text_and_the_sheets_have_no_part_of_the_edge() {
    let mut table = table();
    let size = |table: &Table| table.shell(0).lock().unwrap().size.unwrap();
    // 824 without twice 16 and twice 12 is 768; 532 without twice 16, 40 above and 12 below is 448.
    assert_eq!((size(&table).columns, size(&table).rows), (76, 22));
    table.right_click([800.0, 500.0]);
    table.press(Key::Char(','), ",", Mods::CMD);
    for sheet in table.desk.sheets() {
        let [left, top, wide, high] = sheet.place;
        assert!(left >= 16.0 && top >= 16.0, "{:?}", sheet.place);
        assert!(left + wide <= 808.0 && top + high <= 516.0);
    }
}

#[test]
fn a_window_with_an_open_panel_is_resized_and_the_panel_stays() {
    let mut table = table();
    table.press(Key::Char(','), ",", Mods::CMD);
    assert_eq!(table.desk.sheets().len(), 1);
    press(&mut table, [820.0, 300.0], Mods::NONE);
    release(&mut table);
    let wanted = [pull(End::Last, End::Neither), Order::LetGo];
    assert_eq!(grabs(&mut table), wanted);
    assert_eq!(table.desk.sheets().len(), 1);
}

#[test]
fn the_setting_changes_an_open_window_and_zero_is_no_edge() {
    let mut table = table();
    let columns = |table: &Table| table.shell(0).lock().unwrap().size.unwrap().columns;
    assert_eq!(columns(&table), 76);
    for (points, wanted) in [("60.0", 68), ("0.0", 80), ("16.0", 76)] {
        table.world.edit(&format!("edge_points = {points}"));
        table.pass(Duration::from_secs(3)); // constant: past config_check_secs
        assert_eq!(columns(&table), wanted, "{points}");
    }
    let mut table = Table::new("edge_points = 0.0");
    press(&mut table, [1.0, 300.0], Mods::NONE);
    assert_eq!(told(&mut table), [], "it marks text, as ever");
    let shell = table.shell(0);
    let selects = std::mem::take(&mut shell.lock().unwrap().selects);
    assert!(matches!(selects[..], [Select::From(..)]), "{selects:?}");
}

#[test]
fn a_window_that_fills_the_screen_has_none() {
    let mut table = table();
    let columns = |table: &Table| table.shell(0).lock().unwrap().size.unwrap().columns;
    table.point([5.0, 300.0]);
    told(&mut table);
    table.desk.fills_screen(true);
    assert_eq!(told(&mut table), [Order::Point(None)]);
    assert_eq!(columns(&table), 80);
    press(&mut table, [5.0, 300.0], Mods::NONE);
    release(&mut table);
    let through = |order: &Order| matches!(order, Order::Through(_));
    assert!(told(&mut table).iter().all(through), "a click as any other");
    table.desk.fills_screen(false);
    table.turn();
    assert_eq!(columns(&table), 76);
}

#[test]
fn with_cmd_a_click_on_the_edge_goes_through_the_glass() {
    let mut table = Table::new("edge_points = 16.0\nbackground_opacity = 0.0");
    table.click_with(Button::Left, [5.0, 300.0], Mods::CMD);
    let told = grabs(&mut table);
    assert!(matches!(told[..], [Order::Through(_)]), "{told:?}");
}

#[test]
fn held_near_the_edge_but_not_on_it_the_window_moves() {
    let mut table = table();
    for at in [[17.0, 300.0], [806.0, 300.0], [400.0, 514.0], [400.0, 46.0]] {
        press(&mut table, at, Mods::NONE);
        table.pass(LONG);
        assert_eq!(
            grabs(&mut table),
            [Order::Grab(Pull::WHOLE, LEAST)],
            "{at:?}"
        );
        release(&mut table);
        table.pass(LONG);
        told(&mut table);
    }
}

#[test]
fn where_a_menu_lies_over_the_edge_its_line_takes_the_click() {
    // A split at the right and one below: at the lower right no split stands, and the lower edge of the one at the
    // right is inside of the window, from 516 points on.
    let mut table = table();
    let shifted = Mods::CMD.with(Mods::SHIFT);
    table.press(Key::Right, "", shifted);
    table.settle();
    table.click(MIDDLE);
    table.press(Key::Down, "", shifted);
    table.settle();
    told(&mut table);
    let at = [1_000.0, 524.0];
    press(&mut table, at, Mods::NONE);
    let grab = grabs(&mut table);
    assert!(matches!(grab[..], [Order::Grab(..)]), "no menu: {grab:?}");
    release(&mut table);
    table.pass(LONG);
    told(&mut table);

    table.right_click([990.0, 300.0]);
    let top = table.desk.sheets().last().cloned().unwrap();
    let act = top.at(at).cloned();
    assert!(act.is_some(), "a line of the menu is there");
    told(&mut table);
    press(&mut table, at, Mods::NONE);
    assert_eq!(grabs(&mut table), [], "the window stays where it is");
    release(&mut table);
    let now = table.desk.sheets().last().cloned();
    assert_ne!(now, Some(top), "the line {act:?} did what it says");
}

#[test]
fn a_click_on_the_edge_first_wakes_from_the_rain() {
    let mut table = Table::new("edge_points = 16.0\nidle_rain_secs = 5");
    table.pass(Duration::from_secs(20)); // constant: long past the 5 seconds
    let now = table.now;
    table.desk.mouse_pressed(Button::Left, Mods::NONE, now);
    release(&mut table);
    assert_eq!(grabs(&mut table), []);
}

#[test]
fn an_old_name_in_the_settings_file_is_said_and_the_rest_is_read() {
    let mut table = Table::new("grab_edge_points = 40.0\nrain = 0.25");
    assert!((table.desk.config().rain - 0.25).abs() < f32::EPSILON);
    table.turn();
    let said = table.notice().unwrap_or_default();
    assert!(said.contains("grab_edge_points"), "{said}");
}

#[test]
fn a_move_in_one_window_puts_out_the_light_of_the_others() {
    let mut several = Several::new("edge_points = 16.0");
    several.cmd('n');
    let now = several.now;
    several.desk(1).mouse_moved([5.0, 300.0], Mods::NONE, now);
    several.turn();
    let lit = |several: &mut Several| {
        let orders = std::mem::take(&mut several.orders).into_iter();
        let points = orders.filter(|(_, order)| matches!(order, Order::Point(_)));
        points.collect::<Vec<_>>()
    };
    assert_eq!(lit(&mut several), [(1, arrows(Way::Across))]);
    // The Mac did not say that the mouse left the first one.
    several.windows.mouse_in(2);
    several.turn();
    assert_eq!(lit(&mut several), [(1, Order::Point(None))]);
    several.windows.mouse_in(2);
    several.turn();
    assert_eq!(lit(&mut several), [], "it is said once");
}

#[test]
fn a_button_that_comes_up_on_the_edge_lights_it_at_once() {
    let mut table = table();
    press(&mut table, MIDDLE, Mods::NONE);
    table.point([5.0, 300.0]);
    assert_eq!(told(&mut table), [], "it marks text");
    release(&mut table);
    assert_eq!(told(&mut table), [arrows(Way::Across)]);
    assert_eq!(lit(&table.frame()).len(), 1);
}

#[test]
fn the_arrows_take_a_new_colour_while_the_mouse_rests() {
    let mut table = table();
    table.point([5.0, 300.0]);
    assert_eq!(told(&mut table), [arrows(Way::Across)]);
    table
        .world
        .edit("edge_points = 16.0\nletters = \"#ff0000\"");
    table.pass(Duration::from_secs(3)); // constant: past config_check_secs
    let red = Order::Point(Some((Way::Across, Colour::hex(0xff_00_00))));
    assert_eq!(told(&mut table), [red]);
}
