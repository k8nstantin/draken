//! The side lists of the menu on a terminal: the mouse opens and closes them, the keys go into them and out of them,
//! the wheel turns one that has more lines than the window, and the mark stands at what is in use.

use draken::cluster::Toward;
use draken::commands::Command;
use draken::keys::{Key, Mods};
use draken::sheet::{Act, Piece, Sheet, Shows, Side};
use draken::theme::Colour;

use super::support::table::{Table, place_of};

/// Somewhere in the only terminal, where the menu opens with room to its right.
const SPOT: [f32; 2] = [400.0, 20.0];
const UP: Act = Act::Command(Command::Split(Toward::Up));
const DOWN: Act = Act::Command(Command::Split(Toward::Down));
const SPLIT: Act = Act::Side(Side::Split);

pub fn open(settings: &str) -> Table {
    let mut table = Table::new(settings);
    table.right_click(SPOT);
    table
}

/// The menu, which is the only sheet.
pub fn menu(table: &Table) -> Sheet {
    let mut sheets = table.desk.sheets();
    assert_eq!(sheets.len(), 1);
    sheets.remove(0)
}

pub fn is_open(table: &Table) -> bool {
    !table.desk.sheets().is_empty()
}

fn has(sheet: &Sheet, act: &Act) -> bool {
    sheet.pieces.iter().any(|one| one.act.as_ref() == Some(act))
}

/// What a sheet says, piece by piece.
pub fn texts(sheet: &Sheet) -> Vec<String> {
    let texts = sheet.pieces.iter().filter_map(|one| {
        if let Shows::Text(text, _) = &one.shows {
            Some(text.clone())
        } else {
            None
        }
    });
    texts.collect()
}

/// The lines that are lit: filled, and with something to do.
pub fn lit(sheet: &Sheet) -> Vec<Act> {
    let filled = |one: &&Piece| matches!(one.shows, Shows::Fill(draken::menu::LIT, 255));
    let lit = sheet.pieces.iter().filter(filled);
    lit.filter_map(|one| one.act.clone()).collect()
}

/// A point in the row of a line by what it says: a grey line has nothing else to find it by.
fn row_of(sheet: &Sheet, says: &str) -> [f32; 2] {
    let is_it = |one: &&Piece| matches!(&one.shows, Shows::Text(text, _) if text == says);
    let [left, top, ..] = sheet.pieces.iter().find(is_it).unwrap().place;
    [left + 2.0, top + 2.0]
}

/// Where the mark stands, by the name right of it in the same row.
fn marked(sheet: &Sheet) -> Vec<String> {
    let marks = sheet
        .pieces
        .iter()
        .filter(|one| matches!(one.shows, Shows::Mark(_)));
    let name = |mark: &Piece| {
        let in_row = |one: &&Piece| {
            let is_near =
                (one.place[1] - mark.place[1]).abs() < 12.0 && one.place[0] > mark.place[0];
            matches!(one.shows, Shows::Text(..)) && is_near
        };
        texts_of(sheet.pieces.iter().filter(in_row).collect())
    };
    marks.map(name).collect()
}

fn texts_of(pieces: Vec<&Piece>) -> String {
    let first = pieces.into_iter().find_map(|one| {
        if let Shows::Text(text, _) = &one.shows {
            Some(text.clone())
        } else {
            None
        }
    });
    first.unwrap()
}

#[test]
fn the_mouse_on_a_line_opens_its_list_and_the_list_stays_while_the_mouse_is_on_it() {
    let mut table = open("");
    let closed = menu(&table);
    assert_eq!(closed.also, None);
    assert!(!has(&closed, &UP), "the lines of Split stand in its list");
    table.point(place_of(&closed, &SPLIT));
    let split = menu(&table);
    let [left, top, ..] = split.also.expect("its list is open");
    assert_eq!(left, closed.place[0] + closed.place[2], "right of the menu");
    assert!(has(&split, &UP) && has(&split, &DOWN));
    assert_eq!(lit(&split), [SPLIT]);
    assert!(top < place_of(&split, &SPLIT)[1], "beside its line");
    // On the list the line under the mouse lights up, and the list stays, with its own line filled.
    table.point(place_of(&split, &DOWN));
    let on_list = menu(&table);
    assert_eq!(on_list.also, split.also);
    assert_eq!(lit(&on_list), [SPLIT, DOWN]);
    assert_eq!(table.sent(0), "", "no program hears of it");
}

#[test]
fn the_mouse_on_another_line_closes_the_list_and_a_grey_line_lights_nothing() {
    let mut table = open("");
    let closed = menu(&table);
    table.point(place_of(&closed, &SPLIT));
    let split = menu(&table).also;
    // On Palette that one closes, and the other opens.
    table.point(place_of(&closed, &Act::Side(Side::Palette)));
    let palette = menu(&table);
    assert!(!has(&palette, &UP));
    assert!(palette.also.is_some() && palette.also != split);
    assert_eq!(lit(&palette), [Act::Side(Side::Palette)]);
    // On a line without a list it closes.
    table.point(place_of(&palette, &Act::Command(Command::Paste)));
    assert_eq!(menu(&table).also, None);
    assert_eq!(lit(&menu(&table)), [Act::Command(Command::Paste)]);
    // On a grey line too, and that lights nothing.
    table.point(place_of(&menu(&table), &SPLIT));
    assert!(menu(&table).also.is_some());
    table.point(row_of(&closed, "Copy"));
    assert_eq!((menu(&table).also, lit(&menu(&table))), (None, Vec::new()));
    // Beside the menu nothing changes, and no program hears of any of it.
    table.point(place_of(&menu(&table), &SPLIT));
    table.point([5.0, 500.0]);
    assert!(menu(&table).also.is_some());
    assert_eq!(table.sent(0), "");
}

#[test]
fn a_click_on_a_line_with_a_list_opens_the_list_and_the_menu_stays() {
    let mut table = open("");
    table.choose(&Act::Side(Side::Colour));
    table.settle();
    let sheet = menu(&table);
    assert!(sheet.also.is_some());
    assert!(has(&sheet, &Act::Letters(Colour::WHITE)));
    assert_eq!(table.seen(), [1]);
}

#[test]
fn right_and_return_open_a_list_and_left_and_escape_close_it_alone() {
    let mut table = open("");
    let press = |table: &mut Table, key: Key| table.press(key, "", Mods::NONE);
    press(&mut table, Key::Down);
    press(&mut table, Key::Down);
    assert_eq!(lit(&menu(&table)), [SPLIT]);
    assert_eq!(menu(&table).also, None, "the arrows alone open none");
    for (opens, closes) in [(Key::Right, Key::Left), (Key::Return, Key::Escape)] {
        press(&mut table, opens.clone());
        let sheet = menu(&table);
        assert!(sheet.also.is_some(), "{opens:?}");
        assert_eq!(lit(&sheet), [SPLIT, UP], "its first line is lit");
        // In the list the arrows go through its lines and around; Virtual is grey in a terminal without splits.
        let mut seen = Vec::new();
        for _ in 0..5 {
            press(&mut table, Key::Down);
            seen.push(lit(&menu(&table))[1].clone());
        }
        let toward = |toward| Act::Command(Command::Split(toward));
        let wanted = [
            Toward::Down,
            Toward::Left,
            Toward::Right,
            Toward::Up,
            Toward::Down,
        ];
        assert_eq!(seen, wanted.map(toward));
        press(&mut table, closes.clone());
        let sheet = menu(&table);
        assert_eq!((sheet.also, lit(&sheet)), (None, vec![SPLIT]), "{closes:?}");
    }
    // Escape with no list open closes the menu.
    press(&mut table, Key::Escape);
    assert!(!is_open(&table));
    assert_eq!((table.seen(), table.sent(0)), (vec![1], String::new()));
}

#[test]
fn return_does_the_lit_line_of_a_list_and_another_key_closes_all_and_reaches_the_terminal() {
    let mut table = open("");
    for key in [Key::Down, Key::Down, Key::Right, Key::Down] {
        table.press(key, "", Mods::NONE);
    }
    assert_eq!(lit(&menu(&table)), [SPLIT, DOWN]);
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert!(!is_open(&table), "the menu is closed");
    assert_eq!(table.seen(), [1, 2], "split down");
    assert_eq!(table.sent(0), "");
    // With a list open, a letter closes list and menu, and the terminal gets it.
    table.right_click(SPOT);
    for key in [Key::Down, Key::Down, Key::Right] {
        table.press(key, "", Mods::NONE);
    }
    assert!(menu(&table).also.is_some());
    table.type_text("x");
    assert!(!is_open(&table));
    assert_eq!(
        table.sent(0),
        "x",
        "the menu was opened on the first terminal"
    );
    // The arrow to the right on a line without a list is such a key too.
    table.right_click(SPOT);
    table.press(Key::Down, "", Mods::NONE);
    table.press(Key::Right, "\u{1b}[C", Mods::NONE);
    assert!(!is_open(&table));
    assert_eq!(table.sent(0), "\u{1b}[C");
}

#[test]
fn the_colours_have_their_names_and_the_mark_moves_with_the_one_that_is_chosen() {
    let mut table = open("");
    table.point(place_of(&menu(&table), &Act::Side(Side::Colour)));
    let sheet = menu(&table);
    let names = ["Cyan", "Green", "Amber", "Pink", "Lime", "White"];
    assert_eq!(texts(&sheet)[24..], names);
    assert_eq!(marked(&sheet), ["Cyan"]);
    let dots = sheet
        .pieces
        .iter()
        .filter(|one| matches!(one.shows, Shows::Dot(_)));
    assert_eq!(dots.count(), 6);
    // A choice dresses the terminal, the menu stays, and the mark stands at the new one.
    let pink = Colour::hex(0xff_4f_a3);
    table.choose(&Act::Letters(pink));
    assert_eq!(table.desk.terminal(1).unwrap().look.letters, pink);
    let sheet = menu(&table);
    assert_eq!(marked(&sheet), ["Pink"]);
    assert_eq!(
        sheet.pieces[1].shows,
        Shows::Frame(draken::menu::PLATE.line),
        "the menu keeps its own grey"
    );
    // By Return the same, and the menu closes.
    table.press(Key::Down, "", Mods::NONE);
    assert_eq!(lit(&menu(&table))[1], Act::Letters(Colour::hex(0xb9_ff_00)));
    table.press(Key::Return, "\r", Mods::NONE);
    assert!(!is_open(&table));
    assert_eq!(
        table.desk.terminal(1).unwrap().look.letters.code(),
        "#b9ff00"
    );
    assert_eq!(table.sent(0), "");
}

#[test]
fn a_colour_of_the_settings_that_has_no_name_shows_its_code_and_one_colour_is_one_line() {
    let mut table = open("letter_colours = [\"#123456\", \"#00ff41\"]\nletters = \"#00ff41\"");
    table.point(place_of(&menu(&table), &Act::Side(Side::Colour)));
    let sheet = menu(&table);
    assert_eq!(texts(&sheet)[24..], ["#123456", "Green"]);
    assert_eq!(marked(&sheet), ["Green"]);
    let mut table = open("letter_colours = [\"#ffffff\"]");
    table.point(place_of(&menu(&table), &Act::Side(Side::Colour)));
    let sheet = menu(&table);
    assert_eq!(texts(&sheet)[24..], ["White"]);
    assert!(marked(&sheet).is_empty(), "the letters have another colour");
}

/// Thirty colours by their codes, and the menu of a terminal with the list of them open.
fn thirty() -> (Table, Vec<String>) {
    let codes: Vec<String> = (0..30).map(|at| format!("#10{at:02x}00")).collect();
    let quoted: Vec<String> = codes.iter().map(|code| format!("\"{code}\"")).collect();
    let mut table = open(&format!("letter_colours = [{}]", quoted.join(", ")));
    table.point(place_of(&menu(&table), &Act::Side(Side::Colour)));
    (table, codes)
}

/// What the lines of the open side list say.
pub fn shown(table: &Table) -> Vec<String> {
    texts(&menu(table))[24..].to_vec()
}

/// The arrow heads that tell where a side list goes on. The first four are those of the lines with a list.
pub fn heads(table: &Table) -> Vec<Toward> {
    let sheet = menu(table);
    let more = sheet.pieces.iter().filter_map(|one| {
        if let Shows::Head(toward, _) = one.shows {
            Some(toward)
        } else {
            None
        }
    });
    more.skip(4).collect()
}

#[test]
fn the_wheel_turns_a_list_that_has_more_lines_than_the_window_a_line_at_a_time() {
    let (mut table, codes) = thirty();
    // The window is 532 points high: the list is as high, and seventeen of its lines have room.
    let [_, top, _, high] = menu(&table).also.unwrap();
    assert_eq!([top, high], [0.0, 532.0]);
    assert_eq!(shown(&table), codes[..17]);
    assert_eq!(heads(&table), [Toward::Down]);
    // A line at a time, on to its end: the wheel turns it by the height of Draken's own letters, as the panel.
    let is_text = |one: &&Piece| matches!(one.shows, Shows::Text(..));
    let letter = menu(&table).pieces.iter().find(is_text).unwrap().place[3];
    let wheel = |table: &mut Table, pixels: f32| {
        table.desk.wheel(pixels, Mods::NONE, table.now);
        table.turn();
    };
    wheel(&mut table, -letter);
    assert_eq!(shown(&table), codes[1..18]);
    assert_eq!(heads(&table), [Toward::Up, Toward::Down]);
    wheel(&mut table, -letter / 2.0);
    assert_eq!(shown(&table), codes[1..18], "half a line turns nothing yet");
    wheel(&mut table, -2.5 * letter);
    assert_eq!(shown(&table), codes[4..21]);
    // It stops at its last line and at its first.
    wheel(&mut table, -9_000.0);
    assert_eq!(shown(&table), codes[13..]);
    assert_eq!(heads(&table), [Toward::Up]);
    wheel(&mut table, 9_000.0);
    assert_eq!(shown(&table), codes[..17]);
    // No terminal scrolled, and no program heard the wheel.
    assert_eq!(table.sent(0), "");
    assert!(table.shell(0).lock().unwrap().scrolled.is_empty());
}

#[test]
fn the_arrows_take_a_long_list_along_with_the_lit_line() {
    let (mut table, codes) = thirty();
    // Up from the first line leads to the last one.
    table.press(Key::Down, "", Mods::NONE);
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(shown(&table), codes[13..]);
    let last = Colour::hex(0x10_1d_00);
    assert_eq!(lit(&menu(&table))[1], Act::Letters(last));
    table.press(Key::Down, "", Mods::NONE);
    assert_eq!(shown(&table), codes[..17], "and around to the first");
    assert_eq!(heads(&table), [Toward::Down]);
    assert_eq!(table.sent(0), "");
}

/// The menu of the only terminal in a window of so many points, opened there.
fn open_in(window: [f32; 2], at: [f32; 2]) -> Table {
    let mut table = Table::new("");
    table.desk.resized(window, 1.0, table.now);
    table.right_click(at);
    table
}

/// The lines of the menu or of a list that do something and can be clicked where they stand.
fn acts(sheet: &Sheet) -> Vec<Act> {
    let all = sheet.pieces.iter().filter_map(|one| one.act.clone());
    all.filter(|act| *act != Act::Nothing).collect()
}

fn wheel(table: &mut Table, points: f32) {
    table.desk.wheel(points, Mods::NONE, table.now);
    table.turn();
}

#[test]
fn in_a_narrow_window_a_click_opens_a_list_in_the_place_of_the_menu_and_its_first_line_leads_back()
{
    let mut table = open_in([400.0, 532.0], [390.0, 100.0]);
    let closed = menu(&table);
    assert_eq!(acts(&closed).len(), 14, "all but Copy");
    for (of, last) in [
        (Side::Split, Act::Command(Command::Split(Toward::Right))),
        (Side::Colour, Act::Letters(Colour::WHITE)),
    ] {
        // The mouse passes over the line, and nothing opens.
        table.point(place_of(&closed, &Act::Side(of)));
        assert_eq!(texts(&menu(&table)), texts(&closed), "{of:?}");
        assert_eq!(lit(&menu(&table)), [Act::Side(of)]);
        table.click(place_of(&closed, &Act::Side(of)));
        let list = menu(&table);
        assert_eq!(
            (acts(&list).first(), acts(&list).last()),
            (Some(&Act::Back), Some(&last))
        );
        assert_eq!(list.also, None);
        assert!(!has(&list, &Act::Side(of)), "the menu is not there");
        // On the list the mouse lights its lines, and the list stays.
        table.point(place_of(&list, &last));
        assert_eq!(lit(&menu(&table)), [last]);
        table.click(place_of(&list, &Act::Back));
        assert_eq!(texts(&menu(&table)), texts(&closed));
        assert_eq!(menu(&table).place, closed.place, "where it was");
    }
    table.choose(&Act::Side(Side::Colour));
    let pink = Colour::hex(0xff_4f_a3);
    table.click(place_of(&menu(&table), &Act::Letters(pink)));
    assert_eq!(table.desk.terminal(1).unwrap().look.letters, pink);
    assert_eq!(table.sent(0), "");
}

#[test]
fn in_a_narrow_window_the_keys_go_into_a_list_and_back() {
    let mut table = open_in([300.0, 532.0], [10.0, 40.0]);
    let press = |table: &mut Table, key: Key| table.press(key, "", Mods::NONE);
    press(&mut table, Key::Down);
    press(&mut table, Key::Down);
    for (opens, closes) in [
        (Key::Right, Key::Left),
        (Key::Return, Key::Escape),
        (Key::Right, Key::Return),
    ] {
        press(&mut table, opens.clone());
        assert_eq!(
            lit(&menu(&table)),
            [UP],
            "{opens:?}: its first line, not the one that leads back"
        );
        if closes == Key::Return {
            press(&mut table, Key::Up);
            assert_eq!(lit(&menu(&table)), [Act::Back]);
        }
        press(&mut table, closes.clone());
        assert_eq!(lit(&menu(&table)), [SPLIT], "{closes:?}");
        assert!(has(&menu(&table), &Act::Side(Side::History)));
    }
    press(&mut table, Key::Right);
    press(&mut table, Key::Down);
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert!(!is_open(&table));
    assert_eq!((table.seen(), table.sent(0)), (vec![1, 2], String::new()));
}

#[test]
fn in_a_low_window_the_wheel_and_the_arrows_reach_every_line_of_the_menu() {
    for high in [88.0, 120.0, 200.0] {
        let mut table = open_in([900.0, high], [10.0, 10.0]);
        let letter = 16.0;
        let mut seen: Vec<Act> = Vec::new();
        for _ in 0..15 {
            seen.extend(acts(&menu(&table)));
            wheel(&mut table, -letter);
        }
        let mut names: Vec<String> = seen.iter().map(|act| format!("{act:?}")).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 14, "{high}: all but Copy, which is grey");
        let at_end = [(Toward::Up, true)];
        assert_eq!(turns(&menu(&table)), at_end, "{high}: it is at its end");
        // The arrows take it along: the lit line is always in sight.
        for step in 0..30 {
            table.press(Key::Up, "", Mods::NONE);
            assert_eq!(lit(&menu(&table)).len(), 1, "{high}: step {step}");
        }
        // A list opens at its line, wherever the menu is turned to.
        while lit(&menu(&table)) != [Act::Side(Side::Palette)] {
            table.press(Key::Down, "", Mods::NONE);
        }
        table.press(Key::Right, "", Mods::NONE);
        assert!(menu(&table).also.is_some());
        assert_eq!(table.sent(0), "");
    }
}

/// The arrow heads up and down of a sheet, by where they stand from the left.
fn turns(sheet: &Sheet) -> Vec<(Toward, bool)> {
    let edge = sheet.place[0] + sheet.place[2];
    let heads = sheet.pieces.iter().filter_map(|one| {
        if let Shows::Head(toward @ (Toward::Up | Toward::Down), _) = one.shows {
            Some((toward, one.place[0] < edge))
        } else {
            None
        }
    });
    heads.collect()
}

#[test]
fn the_wheel_turns_the_menu_or_the_list_whichever_the_mouse_is_on() {
    let mut table = open_in([900.0, 200.0], [10.0, 10.0]);
    table.point(place_of(&menu(&table), &Act::Side(Side::Palette)));
    let list = menu(&table);
    let [left, top, ..] = list.also.expect("nine palettes beside the menu");
    assert_eq!(turns(&list), [(Toward::Down, true)], "the nine have room");
    // On the list, which has room: nothing turns, and the menu under it neither.
    table.point([left + 20.0, top + 20.0]);
    wheel(&mut table, -16.0);
    assert_eq!(acts(&menu(&table)), acts(&list));
    // On the menu: that turns, and the list closes, since its line is not under the mouse any more.
    table.point(place_of(&menu(&table), &Act::Command(Command::Paste)));
    wheel(&mut table, -16.0);
    let turned = menu(&table);
    assert_eq!(turned.also, None);
    assert!(!has(&turned, &Act::Command(Command::NewWindow)));
    assert_eq!(turns(&turned), [(Toward::Up, true), (Toward::Down, true)]);
}

#[test]
fn the_menu_closes_when_the_window_gets_too_small_for_its_place_and_stays_in_a_larger_one() {
    let mut table = open_in([900.0, 700.0], [100.0, 100.0]);
    let place = menu(&table).place;
    table.desk.resized([1_200.0, 900.0], 1.0, table.now);
    assert_eq!(menu(&table).place, place);
    table.desk.resized([600.0, 900.0], 1.0, table.now);
    assert!(!is_open(&table), "a list has no room beside it any more");
}
