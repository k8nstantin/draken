//! The drum of issue 34: its empty outlines, the right button and what lies over the drum, that it stays when another
//! app takes the keys, its one size and its darkness.

use std::time::Duration;

use draken::commands::Command;
use draken::config::Tab;
use draken::control::Slide;
use draken::desk::Order;
use draken::frame::{Quad, Tool};
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::pace::Seen;
use draken::sheet::{Act, Reply};
use draken::turn::Shows;

use super::called::{
    ABOVE, BELOW, MIDDLE, SHIFTED, call, called, chosen, click, flat, is_called, nearest, said,
    started, with_outlines,
};
use super::drum::{cards, quads};
use super::support::several::Several;
use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// A point beside the pictures, the arrows and every sheet.
const BESIDE: [f32; 2] = [100.0, 100.0];
/// The grey of an outline, and the ground under it with how solid it is at the first darkness.
const GREY: [u8; 4] = [0x93, 0xa5, 0xb8, 255];
const HOLLOW: [u8; 4] = [0x06, 0x0a, 0x12, 89];

fn roots(table: &Table) -> Vec<u8> {
    table.desk.roots().collect()
}

/// The right button goes down at a point of the window over the screen.
fn right_press(table: &mut Table, at: [f32; 2]) {
    table.desk.over_pressed(at, Button::Right, table.now);
    table.turn();
}

/// Whether the menu is what lies over the drum, and nothing else.
fn has_menu(table: &Table) -> bool {
    let sheets = table.desk.sheets();
    let new_window = Act::Command(Command::NewWindow);
    let is_menu = |act: &Option<Act>| act.as_ref() == Some(&new_window);
    sheets.len() == 1 && sheets[0].pieces.iter().any(|piece| is_menu(&piece.act))
}

/// The veil behind the drum and the ground of the picture in the middle, which is the largest of its rectangles,
/// after the time of a fade.
fn veil_and_ground(table: &mut Table) -> [Quad; 2] {
    table.pass(SECOND);
    let frame = table.over_frame();
    let veil = flat(&frame)[0][0];
    let (_, quads) = nearest(&frame);
    let area = |quad: &&Quad| quad.place[2] * quad.place[3];
    let ground = quads
        .iter()
        .max_by(|one, other| area(one).total_cmp(&area(other)))
        .unwrap();
    [veil, *ground]
}

/// How solid those two are, of 255.
fn darkness(table: &mut Table) -> [u8; 2] {
    veil_and_ground(table).map(|quad| quad.ink[3])
}

/// Whether a corner of a sheet is at a point: the menu opens at the mouse, to the side that has room.
fn has_corner_at([left, top, wide, high]: [f32; 4], at: [f32; 2]) -> bool {
    [left, left + wide].contains(&at[0]) && [top, top + high].contains(&at[1])
}

#[test]
fn an_outline_has_a_broken_frame_in_grey_and_nothing_in_it() {
    let mut table = started();
    // Up from the front is the last of the six outlines.
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(Shows::Empty(5)));
    table.pass(SECOND);
    let frame = table.over_frame();
    let (middle, drawn) = nearest(&frame);
    assert_eq!(middle, MIDDLE);
    assert_eq!(said(drawn), 0, "no letters");
    // Its light, its ground, and its frame, which is broken: many short strokes, and none of them outside the picture.
    let ground = drawn.iter().find(|quad| quad.ink == HOLLOW).unwrap();
    let [left, top, wide, high] = ground.place;
    assert_eq!([wide, high], [1_071.0, 612.0], "sized as every picture");
    let strokes: Vec<&Quad> = drawn.iter().filter(|quad| quad.ink == GREY).collect();
    assert!(strokes.len() > 100, "{}", strokes.len());
    for stroke in &strokes {
        let [x, y, w, h] = stroke.place;
        assert!(x >= left && x + w <= left + wide, "{:?}", stroke.place);
        assert!(y >= top && y + h <= top + high, "{:?}", stroke.place);
        assert!(w.max(h) < 40.0, "a short stroke: {:?}", stroke.place);
    }
    let plain = |quad: &&Quad| quad.tool() == Tool::Plain;
    assert_eq!(drawn.iter().filter(plain).count(), drawn.len());
    assert!(!ground.shines(), "a ground adds nothing to the glow");
    // The outlines beside it are as empty, and the front has its lines: 82 letters beside the phrase, and after the
    // one turn of the drum the phrase of day 10 in its marks, 63 and 2, where that of day 9 had 22 and 2.
    let cards = cards(&frame);
    let letters: Vec<usize> = cards
        .iter()
        .map(|(_, layer)| said(quads(&frame, layer)))
        .collect();
    assert_eq!(letters, [0, 0, 0, 82 + 65, 0], "the front is the one below");
}

#[test]
fn return_and_a_click_on_an_outline_make_a_terminal_where_cmd_t_puts_it() {
    // With none, and Draken out of sight but for its drum.
    let mut table = started();
    table.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(Shows::Empty(0)));
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(roots(&table), [1]);
    assert!(table.desk.drum().is_none() && !table.desk.is_away());

    // With one displayed, by a click on the outline above the front: the new one stands in front, in the same window.
    call(&mut table);
    let ring = with_outlines(&[Shows::Front, Shows::Terminal(1)]);
    assert_eq!(table.desk.drum().unwrap().count(), ring.len());
    assert_eq!(ring.len(), 7, "the front, one terminal and five outlines");
    click(&mut table, ABOVE);
    table.settle();
    assert_eq!(roots(&table), [1, 2]);
    assert_eq!(table.desk.shows_root(), Some(2));
    assert!(table.desk.drum().is_none());

    // With all hidden: the new one is displayed, and the others stay hidden.
    table.desk.go_away(table.now);
    table.turn();
    call(&mut table);
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(Shows::Empty(3)));
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(roots(&table), [1, 2, 3]);
    assert_eq!(table.desk.shows_root(), Some(3));
    assert!(table.desk.drum().is_none() && !table.desk.is_away());
}

#[test]
fn a_press_on_an_outline_that_moves_drags_the_drum_and_makes_no_terminal() {
    let mut table = called(1);
    table.click_over(ABOVE);
    table.desk.over_moved([ABOVE[0] + 5.0, ABOVE[1]], table.now);
    table
        .desk
        .over_moved([ABOVE[0] + 60.0, ABOVE[1] + 20.0], table.now);
    table.desk.over_released(Button::Left, table.now);
    table.settle();
    assert_eq!(roots(&table), [1], "none was made");
    assert!(is_called(&table));
    table.pass(SECOND / 10);
    assert_eq!(nearest(&table.over_frame()).0, [1_340.0, 870.0]);
}

#[test]
fn with_no_number_left_an_outline_says_so_and_the_drum_stays() {
    let mut table = Table::new("stack_max = 64\nask_save = false");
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
    assert_eq!(table.world.state.lock().unwrap().shells.len(), 255);
    call(&mut table);
    table.pass(10 * SECOND);
    assert_eq!(table.notice(), None);
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(Shows::Empty(1)));
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    let most = "255 terminals are the most";
    assert_eq!(table.notice().as_deref(), Some(most));
    assert!(is_called(&table), "the drum stays");
    // Cmd T on the drum says the same, and the drum stays too.
    table.pass(10 * SECOND);
    table.cmd('t');
    assert_eq!(table.notice().as_deref(), Some(most));
    assert!(is_called(&table));
}

#[test]
fn the_right_button_opens_the_menu_over_the_drum_on_a_picture_the_front_and_an_outline() {
    let mut table = called(2);
    let lines = |table: &Table| flat(&table.over_frame()).len();
    assert_eq!(lines(&table), 2, "the veil, and the arrows");
    let before = said(table.frame().quads.as_slice());
    // On the front, on the picture of a terminal and on an outline: the menu, and the drum under it.
    for at in [MIDDLE, BELOW, ABOVE] {
        right_press(&mut table, at);
        assert!(has_menu(&table) && is_called(&table), "{at:?}");
        let sheet = table.desk.sheets().remove(0);
        assert!(has_corner_at(sheet.place, at), "{:?}", sheet.place);
        table.pass(SECOND / 10);
        assert_eq!(lines(&table), 3, "it is drawn on the window of the drum");
        let own = said(table.frame().quads.as_slice());
        assert_eq!(own, before, "and not on the terminal's");
        // Esc closes the menu alone.
        table.press(Key::Escape, "", Mods::NONE);
        assert!(
            table.desk.sheets().is_empty() && is_called(&table),
            "{at:?}"
        );
    }
    assert_eq!(chosen(&table), Some(Shows::Front), "nothing was turned");
    assert_eq!((roots(&table), table.desk.current()), (vec![1, 2], Some(2)));
}

#[test]
fn a_press_beside_the_menu_closes_the_menu_alone_and_the_right_one_on_a_picture_moves_it() {
    let mut table = called(2);
    // With either button, also beside the pictures: the drum stays.
    for button in [Button::Left, Button::Right] {
        right_press(&mut table, MIDDLE);
        table.desk.over_pressed(BESIDE, button, table.now);
        table.desk.over_released(button, table.now);
        table.turn();
        assert!(table.desk.sheets().is_empty(), "{button:?}");
        assert!(is_called(&table), "{button:?}");
    }
    // A right press on the menu itself does nothing, and one on another picture moves the menu there.
    right_press(&mut table, MIDDLE);
    let first = table.desk.sheets()[0].place;
    right_press(&mut table, [MIDDLE[0] + 20.0, MIDDLE[1] + 20.0]);
    assert_eq!(table.desk.sheets()[0].place, first);
    right_press(&mut table, ABOVE);
    assert!(has_menu(&table));
    assert!(has_corner_at(table.desk.sheets()[0].place, ABOVE));
}

#[test]
fn under_the_menu_the_drum_hears_no_key_and_beside_the_pictures_the_right_button_closes_it() {
    let mut table = called(2);
    right_press(&mut table, MIDDLE);
    // The arrows of the keyboard go through the lines of the menu, and the drum does not turn.
    table.press(Key::Down, "", Mods::NONE);
    table.press(Key::Down, "", Mods::NONE);
    assert!(has_menu(&table));
    assert_eq!(chosen(&table), Some(Shows::Front));
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(Shows::Terminal(2)), "now it turns");
    // Beside the pictures the right button closes the drum, as before.
    table.pass(SECOND);
    right_press(&mut table, BESIDE);
    assert!(table.desk.drum().is_none() && table.desk.sheets().is_empty());
}

#[test]
fn the_right_button_opens_the_menu_in_a_drum_without_its_front_too() {
    let mut table = called(2);
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Char('J'), "J", SHIFTED);
    table.pass(SECOND);
    assert!(!is_called(&table));
    right_press(&mut table, MIDDLE);
    assert!(has_menu(&table) && table.desk.drum().is_some());
    assert_eq!(table.desk.current(), Some(2), "nothing is taken");
    // The drum closes: a menu that was opened on it goes with it.
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.drum().is_some(), "the first Esc closes the menu");
    table.press(Key::Escape, "", Mods::CMD);
    assert!(table.desk.drum().is_none() && table.desk.sheets().is_empty());
}

#[test]
fn a_menu_on_a_picture_closes_when_its_terminal_does() {
    let mut table = called(2);
    right_press(&mut table, BELOW);
    assert!(has_menu(&table));
    // The program of the second terminal ends, and nothing asks: its picture leaves the drum.
    table.ends(1, Some(0));
    table.pass(SECOND);
    assert!(is_called(&table));
    assert!(table.desk.sheets().is_empty(), "the menu went with it");
}

#[test]
fn the_drum_stays_when_another_app_takes_the_keys() {
    let mut table = called(2);
    table.desk.seen(Seen::Behind, table.now);
    table.pass(2 * SECOND);
    assert!(is_called(&table), "it stays over the other app");
    // It is drawn at the pace of a window in front: a turn is seen at once.
    let frames = table.over_frames();
    click(&mut table, [655.0, 902.0]);
    table.pass(SECOND / 4);
    assert_eq!(
        chosen(&table),
        Some(Shows::Terminal(2)),
        "an arrow turns it"
    );
    assert!(table.over_frames() > frames + 5, "{}", table.over_frames());
    // Covered by a window of the other app: the same.
    table.desk.seen(Seen::Not, table.now);
    table.pass(2 * SECOND);
    assert!(is_called(&table));
    let frames = table.over_frames();
    click(&mut table, [655.0, 798.0]);
    table.pass(SECOND / 4);
    assert_eq!(chosen(&table), Some(Shows::Front), "and back");
    assert!(table.over_frames() > frames + 5, "{}", table.over_frames());
    // A press beside the pictures ends it, and a take does.
    click(&mut table, BESIDE);
    assert!(table.desk.drum().is_none());
    table.desk.seen(Seen::InFront, table.now);
    call(&mut table);
    table.desk.seen(Seen::Behind, table.now);
    table.turn();
    click(&mut table, BELOW);
    assert_eq!(
        (table.desk.drum().is_some(), table.desk.current()),
        (false, Some(2))
    );
}

#[test]
fn with_all_hidden_draken_stays_in_sight_with_its_drum_when_the_keys_go() {
    let mut table = called(2);
    table.press(Key::Escape, "", Mods::NONE);
    table.desk.go_away(table.now);
    table.turn();
    call(&mut table);
    table.orders.clear();
    table.desk.seen(Seen::Behind, table.now);
    table.pass(2 * SECOND);
    assert!(is_called(&table));
    assert_eq!(table.orders, [], "it is not sent out of sight");
    // The press beside the pictures ends the drum, and then Draken goes.
    click(&mut table, BESIDE);
    table.settle();
    assert_eq!(table.orders, [Order::Away]);
}

#[test]
fn the_keys_of_the_transparency_change_the_drum_and_no_terminal() {
    let mut table = called(2);
    let look = table.desk.terminal(2).unwrap().look;
    let solid = |table: &Table| table.desk.config().drum_opacity;
    assert_eq!((solid(&table), darkness(&mut table)), (0.69, [176, 255]));
    // Cmd [ makes it darker and Cmd ] clearer, by a step of the opacity keys.
    table.cmd('[');
    assert_eq!((solid(&table), darkness(&mut table)), (0.79, [201, 255]));
    table.cmd(']');
    table.cmd(']');
    assert_eq!((solid(&table), darkness(&mut table)), (0.59, [150, 218]));
    // Cmd G makes it solid, and again brings back the last value that was not.
    table.cmd('g');
    assert_eq!((solid(&table), darkness(&mut table)), (1.0, [255, 255]));
    table.cmd('[');
    assert_eq!(solid(&table), 1.0, "no more than solid");
    table.cmd('g');
    assert_eq!((solid(&table), darkness(&mut table)), (0.59, [150, 218]));
    // It fades: half a fade after the key it is between the two.
    table.cmd('[');
    table.pass(Duration::from_millis(120));
    let veil = flat(&table.over_frame())[0][0].ink[3];
    assert!(veil > 150 && veil < 176, "{veil}");
    assert_eq!(
        table.desk.terminal(2).unwrap().look,
        look,
        "no terminal changed"
    );
    assert_eq!(chosen(&table), Some(Shows::Front), "and nothing turned");
    // It is remembered with the look, and the next drum is as dark.
    table.press(Key::Escape, "", Mods::NONE);
    table.pass(2 * SECOND);
    table.settle();
    let written = table.world.state.lock().unwrap().look.clone();
    let written = written.unwrap_or_default();
    assert!(written.contains("drum_opacity = 0.69"), "{written}");
    // With no drum open the keys change the terminal, as before.
    table.cmd('[');
    let after = table.desk.terminal(2).unwrap().look;
    assert!(after.background_level.target() > look.background_level.target());
    assert_eq!(solid(&table), 0.69);
}

#[test]
fn the_veil_and_the_ground_of_a_picture_follow_the_darkness() {
    for (value, wanted) in [
        ("0.0", [0, 0]),
        ("0.345", [88, 128]),
        ("0.69", [176, 255]),
        ("1.0", [255, 255]),
    ] {
        let mut table = Table::new(&format!("start = \"drum\"\ndrum_opacity = {value}"));
        table.pass(2 * SECOND);
        assert_eq!(darkness(&mut table), wanted, "{value}");
    }
    // Solid in the settings: the first Cmd G goes to 0.69, since no other value was given.
    let mut table = Table::new("start = \"drum\"\ndrum_opacity = 1.0");
    table.pass(2 * SECOND);
    table.cmd('g');
    assert_eq!(table.desk.config().drum_opacity, 0.69);
    // A value that is none: named, and the drum is as dark as at first.
    let mut table = Table::new("start = \"drum\"\ndrum_opacity = 1.5");
    let named = "Settings: drum_opacity a number from 0 to 1";
    assert_eq!(table.notice().as_deref(), Some(named));
    table.pass(2 * SECOND);
    assert_eq!(darkness(&mut table), [176, 255]);
}

#[test]
fn the_size_and_the_darkness_hold_in_every_window_and_after_a_start() {
    let mut several = Several::new("ask_save = false");
    several.cmd('n');
    // In the second window: called, two steps smaller and a step darker.
    several.press(Key::Char('D'), "D", SHIFTED);
    several.cmd('-');
    several.cmd('-');
    several.cmd('[');
    several.press(Key::Escape, "", Mods::NONE);
    let kept = |several: &mut Several, number| {
        let config = several.desk(number).config();
        (config.drum_steps, config.drum_opacity)
    };
    assert_eq!(kept(&mut several, 2), (-2, 0.79));
    assert_eq!(
        kept(&mut several, 1),
        (-2, 0.79),
        "the first window has them too"
    );
    // A desk that starts with the look file that was written has them.
    several.pass(2 * SECOND);
    several.settle();
    let look = several.world.state.lock().unwrap().look.clone().unwrap();
    assert!(look.contains("drum_steps = -2") && look.contains("drum_opacity = 0.79"));
    let world = super::support::world::World::default();
    world.edit("start = \"drum\"");
    world.state.lock().unwrap().look = Some(look);
    let mut table = Table::in_world(std::sync::Arc::new(world));
    table.open();
    table.settle();
    table.pass(2 * SECOND);
    assert_eq!(table.desk.config().drum_steps, -2);
    let [veil, ground] = veil_and_ground(&mut table);
    assert_eq!([veil.ink[3], ground.ink[3]], [201, 255]);
    assert_eq!(ground.place[3], 506.0, "two steps under 612");

    // Cmd 0 on the drum gives the first size back, and leaves the darkness.
    table.cmd('0');
    let config = table.desk.config();
    assert_eq!((config.drum_steps, config.drum_opacity), (0, 0.79));
    // A wrong value runs on the first size and is named.
    let table = Table::new("drum_steps = 8");
    let named = "Settings: drum_steps a whole number from -11 to 7";
    assert_eq!(table.notice().as_deref(), Some(named));
    assert_eq!(table.desk.config().drum_steps, 0);
}

#[test]
fn the_drum_of_the_splits_is_as_large_as_that_of_the_terminals() {
    let mut table = Table::new("");
    table.press(Key::Right, "", SHIFTED);
    table.settle();
    table.cmd('b');
    table.settle();
    table.cmd('t');
    table.settle();
    table.press(Key::Char('J'), "J", SHIFTED);
    let terminals = super::drum::high(&mut table);
    table.press(Key::Escape, "", Mods::CMD);
    table.cmd('1');
    table.settle();
    table.cmd('j');
    assert!(
        table.desk.drum().is_some(),
        "that of the splits of the place"
    );
    let splits = super::drum::high(&mut table);
    assert_eq!((terminals, splits), (612.0, 612.0), "0.36 of the screen");
}

/// Two terminals, something typed in the one in front, and the called drum over them.
fn typed_and_called() -> Table {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.type_text("x");
    call(&mut table);
    table
}

/// How many layers of the window over the screen are flat: the veil, the arrows, and what lies over the drum.
fn flat_layers(table: &Table) -> usize {
    flat(&table.over_frame()).len()
}

#[test]
fn a_question_stands_over_the_drum_in_the_middle_of_the_screen_and_its_keys_answer_it() {
    let mut table = typed_and_called();
    table.desk.close_front(table.now);
    table.pass(SECOND / 10);
    assert!(table.desk.question().is_some() && is_called(&table));
    assert_eq!(flat_layers(&table), 3, "the veil, the arrows, the question");
    let sheet = table.desk.sheets().remove(0);
    let [left, top, wide, high] = sheet.place;
    let middle = [left + wide / 2.0, top + high / 2.0];
    assert!((middle[0] - 1_280.0).abs() < 2.0, "{middle:?}");
    assert!(middle[1] > 300.0 && middle[1] < 1_400.0, "{middle:?}");
    // Its keys go to it first: the drum does not turn, and Esc keeps the terminal and leaves the drum.
    table.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&table), Some(Shows::Front));
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.question().is_none() && is_called(&table));
    assert_eq!(roots(&table), [1, 2], "kept open");
    // Another app has the keys: the question and the drum stay, and a click on an answer works at once.
    table.desk.close_front(table.now);
    table.desk.seen(Seen::Behind, table.now);
    table.pass(SECOND);
    assert!(table.desk.question().is_some() && is_called(&table));
    table.choose_over(&Act::Answer(Reply::No));
    table.settle();
    assert_eq!(roots(&table), [1], "closed without a saving");
    assert!(is_called(&table), "the drum is open after it");
}

#[test]
fn the_settings_panel_opens_over_the_drum_and_a_slider_and_a_typed_value_work() {
    let mut table = typed_and_called();
    right_press(&mut table, MIDDLE);
    table.choose_over(&Act::Command(Command::Settings));
    assert!(is_called(&table));
    assert_eq!(table.desk.sheets().len(), 1, "the panel");
    table.pass(SECOND / 10);
    assert_eq!(
        flat_layers(&table),
        3,
        "it is drawn on the window of the drum"
    );
    // A slider in it works, and what it sets is seen at once: the drum under it gets clearer.
    table.choose_over(&Act::Tab(Tab::Glass));
    let slider = table.desk.sheets()[0].pieces.iter().find_map(|piece| {
        let is_it = |slide: &&Slide| slide.name == "drum_opacity";
        match &piece.act {
            Some(Act::Slide(slide)) => Some(*slide).filter(|slide| is_it(&slide)),
            Some(_) | None => None,
        }
    });
    table.choose_over(&Act::Slide(slider.expect("the slider of the drum")));
    let solid = table.desk.config().drum_opacity;
    assert!(solid > 0.3 && solid < 0.69, "{solid}");
    assert!(is_called(&table), "the drum is open under it");
    // A typed value too.
    table.choose_over(&Act::Edit("drum_opacity"));
    for _ in 0..8 {
        table.press(Key::Backspace, "\u{8}", Mods::NONE);
    }
    table.type_text("0.8");
    table.press(Key::Return, "\r", Mods::NONE);
    assert_eq!(table.desk.config().drum_opacity, 0.8);
    assert_eq!(darkness(&mut table)[0], 204, "the veil of 0.8");
    assert_eq!(
        chosen(&table),
        Some(Shows::Front),
        "no key reached the drum"
    );
    // The first Esc closes the panel, the second the drum.
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.sheets().is_empty() && is_called(&table));
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.drum().is_none());
}

#[test]
fn no_drum_opens_over_the_settings_panel_of_a_terminal() {
    let mut table = Table::new("");
    table.cmd(',');
    table.press(Key::Char('D'), "D", SHIFTED);
    assert!(table.desk.drum().is_none(), "its key does nothing there");
    assert_eq!(table.desk.sheets().len(), 1, "the panel stays");
}
