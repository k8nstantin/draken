//! The menu on the drum: which of its lines are grey on a picture, on the front and on an outline, and what each line
//! does for the terminal of a picture, where that terminal is.

use std::time::Duration;

use draken::cluster::Toward;
use draken::commands::Command;
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::menu::PLATE;
use draken::mouse::Button;
use draken::sheet::{Act, Piece, Reply, Sheet, Shows, Side};
use draken::theme::Colour;
use draken::turn::Shows as Picture;

use super::called::{ABOVE, MIDDLE, SHIFTED, call, called, chosen, is_called, started};
use super::support::table::{Table, place_of};

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// The lines that need a terminal, as the menu of a terminal without splits says them.
const FOR_ONE: [&str; 8] = [
    "Split",
    "Click through",
    "Copy",
    "Paste",
    "Save the text",
    "Palette",
    "Color",
    "Close this terminal",
];

fn roots(table: &Table) -> Vec<u8> {
    table.desk.roots().collect()
}

/// The right button goes down at a point of the window over the screen.
fn right_press(table: &mut Table, at: [f32; 2]) {
    table.desk.over_pressed(at, Button::Right, table.now);
    table.turn();
}

/// Turns the drum until the picture of this terminal is in the middle, and opens the menu on it.
fn menu_on(table: &mut Table, number: u8) {
    for _ in 0..12 {
        if chosen(table) == Some(Picture::Terminal(number)) {
            break;
        }
        table.press(Key::Down, "", Mods::NONE);
    }
    assert_eq!(chosen(table), Some(Picture::Terminal(number)));
    table.pass(SECOND);
    right_press(table, MIDDLE);
    assert_eq!(table.desk.sheets().len(), 1, "the menu");
}

/// The menu, which is the only sheet.
fn menu(table: &Table) -> Sheet {
    let mut sheets = table.desk.sheets();
    assert_eq!(sheets.len(), 1);
    sheets.remove(0)
}

/// What the grey lines of a sheet say, from the top down.
pub fn grey(sheet: &Sheet) -> Vec<String> {
    let rows = sheet
        .pieces
        .iter()
        .filter(|one| one.act == Some(Act::Nothing));
    let rows = rows.filter(|one| matches!(one.shows, Shows::Fill(_, 0)));
    let says = |row: &Piece| {
        let in_row = |one: &&Piece| {
            let [x, y, ..] = one.place;
            let [left, top, wide, high] = row.place;
            (left..left + wide).contains(&x) && (top - 12.0..top + high).contains(&y)
        };
        let mut texts = sheet.pieces.iter().filter(in_row).filter_map(|one| {
            if let Shows::Text(text, _) = &one.shows {
                Some(text.clone())
            } else {
                None
            }
        });
        texts.next().unwrap()
    };
    rows.map(says).collect()
}

/// The grey lines of the menu, and of the side list of Split when the line of Split works.
fn grey_with_split(table: &mut Table) -> Vec<String> {
    let closed = menu(table);
    let split = Act::Side(Side::Split);
    if closed
        .pieces
        .iter()
        .any(|one| one.act.as_ref() == Some(&split))
    {
        table.desk.over_moved(place_of(&closed, &split), table.now);
    }
    grey(&menu(table))
}

/// Escape closes the side list that is open, and then the menu.
fn close_menu(table: &mut Table) {
    if menu(table).also.is_some() {
        table.press(Key::Escape, "", Mods::NONE);
    }
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.sheets().is_empty());
}

/// Three terminals, each with a text of its own, the third in front, and the called drum open.
fn three(settings: &str) -> Table {
    let mut table = Table::new(settings);
    for index in 0..3 {
        if index > 0 {
            table.cmd('t');
            table.settle();
        }
        table.shell(index).lock().unwrap().text = format!("text {index}\n");
    }
    assert_eq!(roots(&table), [1, 2, 3]);
    call(&mut table);
    table
}

fn sent(table: &Table) -> [String; 3] {
    [0, 1, 2].map(|index| table.sent(index))
}

#[test]
fn on_the_front_and_on_an_outline_the_lines_that_need_a_terminal_are_grey() {
    // With terminals displayed.
    let mut table = called(2);
    // On the front and on the outline above it there is nothing to point at, so nothing to make virtual.
    for at in [MIDDLE, ABOVE] {
        right_press(&mut table, at);
        // Make virtual is the line after Split.
        let mut wanted = FOR_ONE.to_vec();
        wanted.insert(1, "Make virtual");
        assert_eq!(grey(&menu(&table)), wanted, "{at:?}");
        // A grey Split opens no list, and a click on it does nothing.
        let at = menu(&table).pieces.iter().find_map(|one| {
            matches!(&one.shows, Shows::Text(text, _) if text == "Split").then_some(one.place)
        });
        let [left, top, ..] = at.unwrap();
        table.desk.over_moved([left + 2.0, top + 2.0], table.now);
        assert_eq!(menu(&table).also, None);
        table
            .desk
            .over_pressed([left + 2.0, top + 2.0], Button::Left, table.now);
        table.desk.over_released(Button::Left, table.now);
        table.settle();
        assert_eq!((menu(&table).also, roots(&table)), (None, vec![1, 2]));
        // The arrows pass over the grey ones: from New window to New tab.
        table.press(Key::Down, "", Mods::NONE);
        table.press(Key::Down, "", Mods::NONE);
        table.press(Key::Up, "", Mods::NONE);
        table.press(Key::Up, "", Mods::NONE);
        table.press(Key::Up, "", Mods::NONE);
        close_menu(&mut table);
        assert!(is_called(&table) && roots(&table) == [1, 2]);
    }
    // With all hidden there is none to hide.
    table.press(Key::Escape, "", Mods::NONE);
    table.desk.go_away(table.now);
    table.turn();
    call(&mut table);
    right_press(&mut table, MIDDLE);
    let mut wanted = FOR_ONE.map(str::to_owned).to_vec();
    wanted.insert(1, "Make virtual".to_owned());
    wanted.push("Make virtual all".to_owned());
    assert_eq!(grey(&menu(&table)), wanted);
    // With none there is none to close either.
    let mut table = started();
    right_press(&mut table, MIDDLE);
    wanted.push("Close all".to_owned());
    assert_eq!(grey(&menu(&table)), wanted);
}

#[test]
fn on_a_picture_copy_is_grey_without_selected_text_and_the_sides_that_have_a_split() {
    // A terminal alone, which is not the one in front: it is out of sight, so there is nothing to make virtual.
    let mut table = called(2);
    menu_on(&mut table, 1);
    assert_eq!(
        grey_with_split(&mut table),
        ["Make virtual", "Copy", "Virtual"]
    );
    close_menu(&mut table);
    table.shell(0).lock().unwrap().selected = Some("some letters".to_owned());
    menu_on(&mut table, 1);
    assert_eq!(grey_with_split(&mut table), ["Make virtual", "Virtual"]);
    close_menu(&mut table);
    // The one in front is displayed, and can be made virtual.
    menu_on(&mut table, 2);
    assert_eq!(grey_with_split(&mut table), ["Copy", "Virtual"]);
    close_menu(&mut table);
    menu_on(&mut table, 1);
    assert!(menu(&table).pieces.iter().any(|one| {
        matches!(&one.shows, Shows::Text(text, _) if text == "Close this terminal")
    }));
    close_menu(&mut table);
    // The same while all are hidden.
    table.press(Key::Escape, "", Mods::NONE);
    table.desk.go_away(table.now);
    table.turn();
    call(&mut table);
    menu_on(&mut table, 1);
    assert_eq!(
        grey_with_split(&mut table),
        ["Make virtual", "Make virtual all", "Virtual"]
    );
    // A main one with a split to its right and one below: those two sides are grey, and the closing line says so.
    let mut table = Table::new("ask_save = false");
    table.split();
    table.cmd('1');
    table.press(Key::Down, "", SHIFTED);
    table.settle();
    assert_eq!(table.seen(), [1, 2, 3]);
    call(&mut table);
    menu_on(&mut table, 1);
    assert_eq!(
        grey_with_split(&mut table),
        ["Copy", "Down", "Right", "Virtual"]
    );
    assert!(menu(&table).pieces.iter().any(|one| {
        matches!(&one.shows, Shows::Text(text, _) if text == "Close with all its splits")
    }));
}

#[test]
fn save_paste_and_copy_on_a_picture_are_for_its_terminal_and_the_drum_stays() {
    let mut table = three("");
    table.world.state.lock().unwrap().clipboard = Some("from outside".to_owned());
    // The text of the first one is saved, and not that of the one in front.
    menu_on(&mut table, 1);
    table.choose_over(&Act::Command(Command::Save));
    table.settle();
    let saved = table.world.state.lock().unwrap().saved.clone();
    let texts: Vec<&str> = saved.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts, ["text 0\n"]);
    assert!(is_called(&table) && table.desk.sheets().is_empty());
    // What is pasted reaches the program of the second one.
    menu_on(&mut table, 2);
    table.choose_over(&Act::Command(Command::Paste));
    table.settle();
    assert_eq!(sent(&table), ["", "from outside", ""].map(str::to_owned));
    assert!(is_called(&table));
    // What is selected in the first one is copied.
    table.shell(0).lock().unwrap().selected = Some("of the first".to_owned());
    table.shell(2).lock().unwrap().selected = Some("of the third".to_owned());
    menu_on(&mut table, 1);
    table.choose_over(&Act::Command(Command::Copy));
    table.settle();
    let clipboard = table.world.state.lock().unwrap().clipboard.clone();
    assert_eq!(clipboard.as_deref(), Some("of the first"));
    assert!(is_called(&table));
    // Nothing else happened: the one in front is the third as before, and no terminal came or went.
    assert_eq!(
        (roots(&table), table.desk.current()),
        (vec![1, 2, 3], Some(3))
    );
    assert_eq!(table.world.calls("save"), 1);
    assert_eq!(table.world.calls("start_shell"), 3);
}

#[test]
fn a_colour_on_a_picture_dresses_its_terminal_and_no_other() {
    let mut table = three("");
    let pink = Colour::hex(0xff_4f_a3);
    menu_on(&mut table, 2);
    table.choose_over(&Act::Letters(pink));
    let letters = |table: &Table, number| table.desk.terminal(number).unwrap().look.letters.code();
    assert_eq!(
        [1, 2, 3].map(|number| letters(&table, number)),
        ["#4fd8ff", "#ff4fa3", "#4fd8ff"]
    );
    // The menu stays with its mark at the new one, in its own grey and not in the colour of that terminal, and the
    // drum under it.
    let sheet = menu(&table);
    assert_eq!(sheet.pieces[1].shows, Shows::Frame(PLATE.line));
    assert!(sheet.also.is_some() && is_called(&table));
    assert_eq!(table.desk.current(), Some(3));
}

#[test]
fn the_closing_line_on_a_picture_asks_for_its_terminal_by_its_number() {
    for (reply, saves) in [(Reply::Yes, 1), (Reply::No, 0)] {
        let mut table = three("");
        table.press(Key::Escape, "", Mods::NONE);
        // The operator used the first one, and it has a split.
        table.cmd('1');
        table.type_text("x");
        table.split();
        table.cmd('3');
        call(&mut table);
        menu_on(&mut table, 1);
        table.choose_over(&Act::Command(Command::Close));
        let question = "2 terminals close: terminal 1 with its splits. Save their text?";
        assert_eq!(table.desk.question().as_deref(), Some(question));
        assert!(is_called(&table), "the question stands over the drum");
        table.choose_over(&Act::Answer(reply));
        table.settle();
        table.pass(SECOND);
        assert_eq!(table.world.calls("save"), saves, "{reply:?}");
        assert_eq!(
            roots(&table),
            [2, 3],
            "{reply:?}: it is gone, and the others are there"
        );
        assert_eq!(table.desk.current(), Some(3), "{reply:?}");
        assert!(is_called(&table), "{reply:?}: the drum is open");
        assert!(table.desk.sheets().is_empty());
    }
    // One that was never used closes at once, and one alone is asked about by its number.
    let mut table = three("");
    menu_on(&mut table, 2);
    table.choose_over(&Act::Command(Command::Close));
    table.settle();
    assert_eq!((roots(&table), table.desk.question()), (vec![1, 3], None));
    table.press(Key::Escape, "", Mods::NONE);
    table.cmd('1');
    table.type_text("x");
    table.cmd('3');
    call(&mut table);
    menu_on(&mut table, 1);
    table.choose_over(&Act::Command(Command::Close));
    let question = "Save the text of terminal 1 before it closes?";
    assert_eq!(table.desk.question().as_deref(), Some(question));
    table.choose_over(&Act::Answer(Reply::Stay));
    assert_eq!(roots(&table), [1, 3]);
    assert!(is_called(&table));
}

#[test]
fn a_split_on_a_picture_takes_its_terminal_as_a_click_does_and_splits_it() {
    let up = Act::Command(Command::Split(Toward::Up));
    // The one in front.
    let mut table = called(2);
    menu_on(&mut table, 2);
    table.choose_over(&up);
    table.settle();
    assert!(table.desk.drum().is_none(), "the drum is closed");
    assert_eq!(
        (roots(&table), table.desk.shows_root()),
        (vec![1, 2], Some(2))
    );
    let cluster = table.desk.cluster().unwrap();
    assert_eq!((cluster.count(), cluster.root()), (2, Some(2)));
    assert_eq!(table.desk.current(), Some(3), "the new split is worked in");
    assert_eq!(table.seen(), [2, 3]);
    assert!(
        cluster.is_taken(Toward::Down),
        "it stands above its main one"
    );
    // One of the hidden ones while all are hidden: it is displayed, and split.
    table.desk.go_away(table.now);
    table.turn();
    call(&mut table);
    menu_on(&mut table, 1);
    table.choose_over(&up);
    table.settle();
    assert!(table.desk.drum().is_none() && !table.desk.is_away());
    assert_eq!(table.desk.shows_root(), Some(1));
    assert_eq!(table.seen(), [1, 4]);
    assert!(table.desk.cluster().unwrap().is_taken(Toward::Down));
    assert_eq!(roots(&table), [1, 2]);
}

#[test]
fn new_tab_makes_a_terminal_from_every_place_of_every_drum() {
    let new_tab = Act::Command(Command::NewTerminal);
    // On a picture, on the front and on an outline of the called drum.
    for (count, at) in [(3, MIDDLE), (4, ABOVE)] {
        let mut table = called(2);
        if count == 3 {
            menu_on(&mut table, 1);
        } else {
            right_press(&mut table, MIDDLE);
            table.choose_over(&new_tab);
            table.settle();
            assert_eq!(roots(&table), [1, 2, 3], "on the front");
            call(&mut table);
            right_press(&mut table, at);
        }
        table.choose_over(&new_tab);
        table.settle();
        assert_eq!(roots(&table).len(), count);
        assert!(table.desk.drum().is_none(), "the drum is closed");
        let newest = u8::try_from(count).unwrap();
        assert_eq!(
            table.desk.shows_root(),
            Some(newest),
            "the new one is displayed"
        );
    }
    // In a drum without its front, by the line and by the key.
    for by_key in [false, true] {
        let mut table = called(2);
        table.press(Key::Escape, "", Mods::NONE);
        table.press(Key::Char('J'), "J", SHIFTED);
        table.pass(SECOND);
        assert!(table.desk.drum().is_some() && !is_called(&table));
        if by_key {
            table.cmd('t');
        } else {
            right_press(&mut table, MIDDLE);
            table.choose_over(&new_tab);
        }
        table.settle();
        assert_eq!(roots(&table), [1, 2, 3], "{by_key}");
        assert!(table.desk.drum().is_none(), "{by_key}");
        assert_eq!(table.desk.shows_root(), Some(3), "{by_key}");
    }
}

#[test]
fn new_window_shows_the_terminal_of_a_picture_in_a_window_of_its_own() {
    let new_window = Act::Command(Command::NewWindow);
    let mut table = called(3);
    // The picture is not the one in the middle when the line is clicked: the menu was opened on it before.
    menu_on(&mut table, 1);
    table.orders.clear();
    table.choose_over(&new_window);
    table.settle();
    assert_eq!(table.orders, [Order::Beside(1)]);
    assert!(table.desk.drum().is_none());
    assert_eq!(table.world.calls("start_shell"), 3, "no terminal is made");
}

#[test]
fn new_window_on_the_front_brings_a_window_with_a_terminal_or_a_new_tab_where_none_is_displayed() {
    let new_window = Act::Command(Command::NewWindow);
    // By the line and by the key, on the front and on an outline, with a terminal displayed.
    for (by_key, at) in [
        (false, MIDDLE),
        (false, ABOVE),
        (true, MIDDLE),
        (true, ABOVE),
    ] {
        let mut table = called(1);
        table.orders.clear();
        if at == ABOVE {
            table.press(Key::Up, "", Mods::NONE);
            table.pass(SECOND);
        }
        if by_key {
            table.cmd('n');
        } else {
            right_press(&mut table, MIDDLE);
            table.choose_over(&new_window);
        }
        table.settle();
        assert_eq!(table.orders, [Order::NewWindow], "{by_key} {at:?}");
        assert!(table.desk.drum().is_none(), "{by_key} {at:?}");
        assert_eq!(
            roots(&table),
            [1],
            "the window orders it, and makes none itself"
        );
    }
    // With none displayed it does what New tab does: with all hidden, and with no terminal at all.
    for by_key in [false, true] {
        let mut hidden = called(1);
        hidden.press(Key::Escape, "", Mods::NONE);
        hidden.desk.go_away(hidden.now);
        hidden.turn();
        call(&mut hidden);
        for (mut table, wanted) in [(hidden, vec![1, 2]), (started(), vec![1])] {
            table.orders.clear();
            if by_key {
                table.cmd('n');
            } else {
                right_press(&mut table, MIDDLE);
                table.choose_over(&new_window);
            }
            table.settle();
            assert_eq!(roots(&table), wanted, "{by_key}");
            assert!(!table.orders.contains(&Order::NewWindow), "{by_key}");
            assert!(
                table.desk.drum().is_none() && !table.desk.is_away(),
                "{by_key}"
            );
        }
    }
}

#[test]
fn the_button_of_the_settings_panel_opens_the_file_over_the_drum_too() {
    let mut table = called(1);
    table.cmd(',');
    table.press(Key::End, "", Mods::NONE);
    table.choose_over(&Act::Command(Command::OpenSettings));
    table.settle();
    assert_eq!(table.world.calls("open_settings"), 1);
    assert!(is_called(&table));
}
