//! The right click: it opens the menu of the terminal it falls on, and every line of that menu is about that one.

use std::time::Duration;

use draken::commands::Command;
use draken::config::Kind;
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::look::{Look, Theme};
use draken::mouse::{Asked, Button, Writing};
use draken::outside::Select;
use draken::pace::Seen;
use draken::parts::Side;
use draken::sheet::{Act, Piece, Reply, Sheet, Shows};
use draken::theme::Colour;
use uuid::Uuid;

use super::support::several::Several;
use super::support::table::Table;
use super::support::world::Saved;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// A place in each of three parts, from which the menu has room to the right or to the left.
const PARTS: [[f32; 2]; 3] = [[100.0, 100.0], [400.0, 100.0], [700.0, 100.0]];
/// The menu with six themes in it: its width and its height with these letters.
const MENU: [f32; 2] = [332.0, 536.0];
/// A window in which the menu has room below each of these places.
const HIGH: [f32; 2] = [824.0, 640.0];
/// The six themes, with the names Draken gives them.
const THEMES: [(&str, Kind); 6] = [
    ("#4fd8ff", Kind::Squid),
    ("#00ff41", Kind::Slime),
    ("#ffb000", Kind::Shades),
    ("#ff4fa3", Kind::Dragon),
    ("#b9ff00", Kind::Skull),
    ("#ffffff", Kind::Fang),
];

/// Three parts side by side; the operator typed into each, and the last one is selected.
fn three(settings: &str) -> Table {
    let mut table = Table::new(settings);
    for index in 0..3 {
        if index > 0 {
            table.split();
        }
        table.type_text("x");
        table.sent(index);
        let shell = table.shell(index);
        let mut puppet = shell.lock().unwrap();
        puppet.text = format!("text {index}\n");
        puppet.selects.clear();
    }
    assert_eq!(table.row(), [1, 2, 3]);
    table
}

fn sent(table: &Table) -> Vec<String> {
    let count = table.world.state.lock().unwrap().shells.len();
    (0..count).map(|index| table.sent(index)).collect()
}

/// The menu, when it is the only thing that is open.
fn open_menu(table: &Table) -> Sheet {
    let mut sheets = table.desk.sheets();
    assert_eq!(sheets.len(), 1);
    let sheet = sheets.remove(0);
    assert!(
        has(&sheet, &Act::Command(Command::Split(Side::Right))),
        "it is the menu"
    );
    sheet
}

fn has(sheet: &Sheet, act: &Act) -> bool {
    sheet.pieces.iter().any(|one| one.act.as_ref() == Some(act))
}

fn says(sheet: &Sheet, text: &str) -> bool {
    let is_it = |one: &Piece| matches!(&one.shows, Shows::Text(own, _) if own == text);
    sheet.pieces.iter().any(is_it)
}

/// The colour a line of the menu is written in.
fn ink(sheet: &Sheet, text: &str) -> Colour {
    let mut inks = sheet.pieces.iter().filter_map(|one| {
        if let Shows::Text(own, ink) = &one.shows {
            (own == text).then_some(*ink)
        } else {
            None
        }
    });
    inks.next().unwrap()
}

fn look(table: &Table, number: u8) -> Look {
    table.desk.terminal(number).unwrap().look
}

/// Lets the program of a terminal ask for the mouse.
fn takes_the_mouse(table: &mut Table, index: usize) {
    {
        let shell = table.shell(index);
        let modes = &mut shell.lock().unwrap().screen.modes;
        (modes.mouse, modes.mouse_writing) = (Asked::Drags, Writing::Sgr);
    }
    table.show(index, &["htop"]);
    table.pass(SECOND / 10);
}

#[test]
fn it_selects_the_part_under_it_and_opens_the_menu_there() {
    for (button, mods) in [
        (Button::Right, Mods::NONE),
        (Button::Left, Mods::CTRL),
        (Button::Right, Mods::SHIFT),
    ] {
        let mut table = three("");
        table.desk.resized(HIGH, 1.0, table.now);
        for (place, number, left) in [
            (PARTS[0], 1, 100.0),
            (PARTS[1], 2, 400.0),
            (PARTS[2], 3, 700.0 - MENU[0]),
            (PARTS[0], 1, 100.0),
        ] {
            table.click_with(button, place, mods);
            assert_eq!(table.selected(), number, "{button:?} {place:?}");
            let sheet = open_menu(&table);
            assert_eq!(sheet.place, [left, 100.0, MENU[0], MENU[1]]);
            table.press(Key::Escape, "", Mods::NONE);
            assert!(table.desk.sheets().is_empty());
        }
        assert_eq!(sent(&table), ["", "", ""], "{button:?}");
        let selects = |index| table.shell(index).lock().unwrap().selects.len();
        assert_eq!([0, 1, 2].map(selects), [0; 3], "no text is selected");
    }
}

/// All of the menu is inside the window, and everything that can be clicked is inside the menu.
fn assert_whole(sheet: &Sheet, [wide, high]: [f32; 2], at: [f32; 2]) {
    let [left, top, w, h] = sheet.place;
    assert!(left >= 0.0 && top >= 0.0, "{at:?}");
    assert!(left + w <= wide && top + h <= high, "{at:?}");
    let acts = sheet.pieces.iter().filter(|one| one.act.is_some());
    // Eleven lines, for Copy and what only a split can are faint, and six colours, six monsters and six themes for each of the four sides.
    assert_eq!(acts.clone().count(), 11 + 36, "{at:?}");
    for piece in acts {
        let [x, y, w, h] = piece.place;
        assert!(w > 0.0 && h > 0.0 && x >= left && y >= top, "{piece:?}");
        assert!(x + w <= left + sheet.place[2] + 0.5, "{piece:?}");
        assert!(y + h <= top + sheet.place[3] + 0.5, "{piece:?}");
    }
}

#[test]
fn the_menu_is_whole_inside_the_window_wherever_it_is_clicked() {
    for window in [[824.0, 520.0], [240.0, 120.0], [400.0, 300.0]] {
        let [wide, high] = window;
        let sides = |long: f32| [1.0, long / 2.0, long - 1.0];
        let places = sides(wide).map(|x| sides(high).map(|y| [x, y]));
        for effects in ["glow", "full"] {
            let mut table = Table::new(&format!("effects = \"{effects}\""));
            table.desk.resized(window, 1.0, table.now);
            for at in places.concat() {
                table.right_click(at);
                assert_whole(&open_menu(&table), window, at);
                table.press(Key::Escape, "", Mods::NONE);
            }
        }
    }
}

#[test]
fn every_line_does_what_it_says_once_and_for_the_part_that_was_clicked() {
    /// What there is to see when a line was clicked in the menu of the second part.
    type Check = fn(&Table) -> bool;
    let lines: [(Command, Check); 9] = [
        (Command::Copy, |table| {
            table.world.state.lock().unwrap().clipboard.as_deref() == Some("of the second")
        }),
        (Command::Paste, |table| {
            sent(table) == ["", "from outside", ""]
        }),
        (Command::Split(Side::Right), |table| {
            table.row() == [1, 2, 3, 4]
        }),
        (Command::NewWindow, |table| {
            let is_one = |order: &&Order| **order == Order::NewWindow;
            table.orders.iter().filter(is_one).count() == 1
        }),
        (Command::NewTerminal, |table| {
            (table.row(), table.selected()) == (vec![], 4)
        }),
        (Command::Save, |table| {
            let saved = &table.world.state.lock().unwrap().saved;
            saved.iter().map(|one| one.text.as_str()).eq(["text 1\n"])
        }),
        (Command::FlipClickThrough, |table| {
            !table.desk.config().click_through
        }),
        (Command::Settings, |table| {
            let sheets = table.desk.sheets();
            sheets.len() == 1 && has(&sheets[0], &Act::ClosePanel)
        }),
        (Command::Close, |table| {
            let question = table.desk.question();
            question.as_deref() == Some("Save the text before it closes?")
        }),
    ];
    for (command, check) in lines {
        let mut table = three("");
        table.world.state.lock().unwrap().clipboard = Some("from outside".to_owned());
        let copied = Some("of the second".to_owned());
        table.shell(1).lock().unwrap().selected = copied;
        assert!(!check(&table), "{command:?}");
        table.right_click(PARTS[1]);
        table.choose(&Act::Command(command));
        table.settle();
        assert!(check(&table), "{command:?}");
        let is_menu = |sheet: &Sheet| has(sheet, &Act::Command(Command::Split(Side::Right)));
        assert!(!table.desk.sheets().iter().any(is_menu), "{command:?}");
        // Nothing else happened.
        assert!(sent(&table).iter().all(String::is_empty), "{command:?}");
        let calls = |name| table.world.calls(name);
        let wanted = |own: Command| usize::from(command == own);
        assert_eq!(calls("write_clipboard"), wanted(Command::Copy));
        assert_eq!(calls("read_clipboard"), wanted(Command::Paste));
        assert_eq!(calls("save"), wanted(Command::Save));
        let opened = wanted(Command::Split(Side::Right)) + wanted(Command::NewTerminal);
        assert_eq!(calls("start_shell"), 3 + opened, "{command:?}");
        let hung_up = |index| table.shell(index).lock().unwrap().hung_up;
        assert_eq!([0, 1, 2].map(hung_up), [false; 3], "{command:?}");
    }
}

#[test]
fn the_last_line_says_what_closes_and_each_line_has_its_key() {
    let mut table = Table::new("");
    table.right_click(PARTS[0]);
    let sheet = open_menu(&table);
    assert!(says(&sheet, "Close this terminal") && !says(&sheet, "Close this split"));
    table.press(Key::Escape, "", Mods::NONE);
    table.split();
    table.right_click(PARTS[0]);
    assert!(
        says(&open_menu(&table), "Close this terminal"),
        "with a split"
    );
    table.right_click(PARTS[2]);
    let sheet = open_menu(&table);
    assert!(says(&sheet, "Close this split") && !says(&sheet, "Close this terminal"));
    let shows = sheet.pieces.iter().filter_map(|one| match &one.shows {
        Shows::Text(text, _) => Some(text.as_str()),
        Shows::Fill(..) | Shows::Patch(_) | Shows::Frame(_) | Shows::Face(..) => None,
    });
    let wanted = [
        ["Copy", "⌘C"],
        ["Paste", "⌘V"],
        ["Split left  ←", "⌘⇧←"],
        ["Split right →", "⌘D"],
        ["Split up    ↑", "⌘⇧↑"],
        ["Split down  ↓", "⌘⇧↓"],
        ["Make this split virtual", "⌘B"],
        ["New window", "⌘N"],
        ["New terminal", "⌘T"],
        ["Save the text", "⌘S"],
        ["Click through", "on"],
        ["Settings", "⌘,"],
        ["Close this split", "⌘W"],
    ];
    assert_eq!(shows.collect::<Vec<_>>(), wanted.concat());
}

#[test]
fn closing_a_part_saves_its_text_or_drops_it_or_leaves_it() {
    type Answer = fn(&mut Table);
    let answers: [(&str, Answer, bool, bool); 4] = [
        (
            "yes",
            |table| table.choose(&Act::Answer(Reply::Yes)),
            true,
            true,
        ),
        (
            "no",
            |table| table.choose(&Act::Answer(Reply::No)),
            false,
            true,
        ),
        (
            "keep",
            |table| table.choose(&Act::Answer(Reply::Stay)),
            false,
            false,
        ),
        (
            "escape",
            |table| table.press(Key::Escape, "", Mods::NONE),
            false,
            false,
        ),
    ];
    for (what, answer, saves, closes) in answers {
        let mut table = three("save_folder = \"~/texts\"");
        let before = table.places();
        table.right_click(PARTS[1]);
        table.choose(&Act::Command(Command::Close));
        answer(&mut table);
        table.settle();
        let wanted = Saved {
            session: Uuid::from_u128(2),
            folder: "~/texts".to_owned(),
            stands_in: None,
            text: "text 1\n".to_owned(),
        };
        let saved = table.world.state.lock().unwrap().saved.clone();
        assert_eq!(saved, vec![wanted; usize::from(saves)], "{what}");
        assert_eq!(table.shell(1).lock().unwrap().hung_up, closes, "{what}");
        assert!(table.desk.sheets().is_empty(), "{what}");
        let after = table.places();
        if closes {
            assert_eq!(table.row(), [1, 3], "{what}");
            let half = 412.0;
            assert_eq!(after, [[0.0, 0.0, half, 520.0], [half, 0.0, half, 520.0]]);
        } else {
            assert_eq!((table.row(), after), (vec![1, 2, 3], before), "{what}");
        }
        assert_eq!(sent(&table), ["", "", ""], "{what}");
    }
}

#[test]
fn selected_text_outlives_it_and_can_be_copied() {
    let mut table = three("");
    // The operator pulls over some letters, as before every copy.
    table.point([20.0, 100.0]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.point([90.0, 100.0]);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    table.shell(0).lock().unwrap().selected = Some("some letters".to_owned());
    let before = table.shell(0).lock().unwrap().selects.clone();
    assert!(matches!(before[..], [Select::From(..), Select::To(_)]));
    table.right_click(PARTS[0]);
    assert_eq!(table.shell(0).lock().unwrap().selects, before);
    let sheet = open_menu(&table);
    assert_eq!(ink(&sheet, "Copy"), ink(&sheet, "Paste"));
    table.choose(&Act::Command(Command::Copy));
    table.settle();
    let clipboard = |table: &Table| table.world.state.lock().unwrap().clipboard.clone();
    assert_eq!(clipboard(&table).as_deref(), Some("some letters"));
    assert_eq!(table.shell(0).lock().unwrap().selects, before);
    // In the second part nothing is selected: its line is faint, and a click on it changes nothing.
    table.right_click(PARTS[1]);
    let sheet = open_menu(&table);
    assert!(says(&sheet, "Copy") && !has(&sheet, &Act::Command(Command::Copy)));
    assert_eq!(ink(&sheet, "Paste").code(), "#4fd8ff");
    assert_ne!(ink(&sheet, "Copy"), ink(&sheet, "Paste"));
    let [left, top, ..] = sheet.place;
    // Below the colours and the monsters, in the middle of the first line.
    table.click([left + 40.0, top + 42.0 + 46.0 + 17.0]);
    table.settle();
    assert_eq!(table.world.calls("write_clipboard"), 1);
    assert_eq!(open_menu(&table), sheet, "it stays open as it was");
}

#[test]
fn a_program_that_asked_for_the_mouse_gets_it_with_shift() {
    let mut table = three("");
    takes_the_mouse(&mut table, 1);
    table.right_click(PARTS[1]);
    open_menu(&table);
    table.press(Key::Escape, "", Mods::NONE);
    table.click_with(Button::Left, PARTS[1], Mods::CTRL);
    open_menu(&table);
    assert_eq!(sent(&table), ["", "", ""]);
    // The part begins at 274.67, its letters 12 further and 40 from the top: that is column 3 and row 4.
    let at = [275.0 + 12.0 + 25.0, 40.0 + 65.0];
    let both = Mods::SHIFT.with(Mods::CTRL);
    for (button, mods) in [(Button::Right, Mods::SHIFT), (Button::Left, both)] {
        table.click([50.0, 500.0]);
        table.click([50.0, 500.0]);
        assert_eq!(table.selected(), 1);
        table.click_with(button, at, mods);
        assert!(table.desk.sheets().is_empty(), "{button:?}");
        assert_eq!(table.selected(), 2, "{button:?}");
        let wanted = "\x1b[<2;3;4M\x1b[<2;3;4m";
        assert_eq!(sent(&table), ["", wanted, ""], "{button:?}");
    }
    // It keeps the button also when Shift comes up first.
    table
        .desk
        .mouse_pressed(Button::Right, Mods::SHIFT, table.now);
    table.point([at[0] + 10.0, at[1]]);
    table
        .desk
        .mouse_released(Button::Right, Mods::NONE, table.now);
    let wanted = "\x1b[<2;3;4M\x1b[<34;4;4M\x1b[<2;4;4m";
    assert_eq!(sent(&table), ["", wanted, ""]);
    // An open menu makes way for it.
    table.right_click(PARTS[0]);
    table.click_with(Button::Right, [at[0] + 150.0, at[1]], Mods::SHIFT);
    assert!(table.desk.sheets().is_empty());
    assert_eq!(sent(&table), ["", "\x1b[<2;18;4M\x1b[<2;18;4m", ""]);
}

#[test]
fn a_program_that_holds_the_left_button_hears_when_that_comes_up() {
    let mut table = three("");
    takes_the_mouse(&mut table, 1);
    table.point([275.0 + 12.0 + 25.0, 40.0 + 65.0]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table
        .desk
        .mouse_pressed(Button::Right, Mods::NONE, table.now);
    table
        .desk
        .mouse_released(Button::Right, Mods::NONE, table.now);
    open_menu(&table);
    assert_eq!(table.sent(1), "\x1b[<0;3;4M");
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    assert_eq!(table.sent(1), "\x1b[<0;3;4m");
    open_menu(&table);
}

#[test]
fn an_open_menu_moves_and_a_question_and_the_panel_stay_as_they_are() {
    let mut table = three("");
    table.right_click(PARTS[0]);
    let first = open_menu(&table);
    // On the menu itself it does nothing.
    let [left, top, ..] = first.place;
    table.right_click([left + 40.0, top + 200.0]);
    assert_eq!(table.selected(), 1);
    assert_eq!(open_menu(&table).place, first.place);
    table.right_click(PARTS[2]);
    assert_eq!(table.selected(), 3);
    assert_eq!(open_menu(&table).place[0], 700.0 - MENU[0]);
    table.press(Key::Escape, "", Mods::NONE);
    // A question.
    table.cmd('w');
    let asked = table.desk.sheets();
    for place in [PARTS[0], [5.0, 5.0], [800.0, 10.0], [412.0, 400.0]] {
        table.right_click(place);
        assert_eq!(table.desk.sheets(), asked, "{place:?}");
        assert_eq!(table.selected(), 3, "{place:?}");
    }
    table.right_click([412.0, 270.0]);
    let question = table.desk.question();
    assert!(question.is_some(), "on an answer it is no answer");
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.row(), [1, 2, 3]);
    // The panel, with something typed that is not taken yet.
    table.desk.resized([1_624.0, 3_000.0], 1.0, table.now);
    table.cmd(',');
    table.choose(&Act::Edit("rain"));
    table.type_text("0.");
    let panel = table.desk.sheets();
    for place in [PARTS[0], [300.0, 10.0], [1_600.0, 10.0], [1_500.0, 500.0]] {
        table.right_click(place);
        assert_eq!(table.desk.sheets(), panel, "{place:?}");
        assert_eq!(table.selected(), 3, "{place:?}");
    }
    assert_eq!(sent(&table), ["", "", ""]);
}

#[test]
fn each_of_the_six_makes_a_split_of_that_colour_and_monster() {
    for (code, monster) in THEMES {
        let mut table = three("");
        table.cmd('2');
        table.press(Key::Char('l'), "L", Mods::CMD.with(Mods::SHIFT));
        table.cmd(']');
        table.pass(SECOND);
        let from = look(&table, 2);
        assert_eq!(from.background.code(), "#001a08");
        table.right_click(PARTS[1]);
        let sheet = open_menu(&table);
        let theme = |piece: &Piece| match piece.act {
            Some(Act::Split(Side::Right, theme)) => Some(theme),
            _ => None,
        };
        let offered: Vec<Theme> = sheet.pieces.iter().filter_map(theme).collect();
        let named = offered.iter().map(|one| (one.letters.code(), one.monster));
        let wanted = THEMES.map(|(code, monster)| (code.to_owned(), monster));
        assert_eq!(named.collect::<Vec<_>>(), wanted);
        // Each is shown as it will be.
        let faces = sheet.pieces.iter().filter(|one| theme(one).is_some());
        let faces = faces.map(|one| one.shows.clone());
        let as_shown = offered
            .iter()
            .map(|one| Shows::Face(one.monster, one.letters));
        assert!(faces.eq(as_shown));
        let mut chosen = offered.iter();
        let chosen = chosen.find(|one| one.monster == monster).unwrap();
        table.choose(&Act::Split(Side::Right, *chosen));
        table.settle();
        assert!(table.desk.sheets().is_empty());
        assert_eq!((table.row(), table.selected()), (vec![1, 2, 3, 4], 4));
        let new = look(&table, 4);
        assert_eq!((new.letters.code().as_str(), new.monster), (code, monster));
        assert_eq!(new.background, from.background);
        assert_eq!(new.background_level, from.background_level);
        assert_eq!(look(&table, 2), from, "the one it comes from stays");
    }
}

#[test]
fn a_split_without_a_choice_has_the_theme_of_the_one_it_comes_from() {
    type Way = (&'static str, fn(&mut Table));
    let ways: [Way; 3] = [
        ("the line", |table| {
            table.right_click(PARTS[1]);
            table.choose(&Act::Command(Command::Split(Side::Right)));
        }),
        ("return", |table| {
            table.right_click(PARTS[1]);
            // Copy is faint, so the third line is Split right.
            table.press(Key::Down, "", Mods::NONE);
            table.press(Key::Down, "", Mods::NONE);
            table.press(Key::Down, "", Mods::NONE);
            table.press(Key::Return, "\r", Mods::NONE);
        }),
        ("the key", |table| table.cmd('d')),
    ];
    for (what, split) in ways {
        let mut table = three("");
        table.cmd('2');
        for char in ['l', 'l', 'm', '[', 'g'] {
            table.cmd(char);
        }
        table.press(Key::Char('l'), "L", Mods::CMD.with(Mods::SHIFT));
        table.press(Key::Char('['), "[", Mods::CMD.with(Mods::OPTION));
        table.pass(SECOND);
        let from = look(&table, 2);
        assert_eq!(from.letters.code(), "#ffb000");
        split(&mut table);
        table.settle();
        assert_eq!(table.row(), [1, 2, 3, 4], "{what}");
        assert_eq!(look(&table, 4), from, "{what}");
    }
}

#[test]
fn a_theme_under_the_mouse_has_a_frame_and_return_takes_it() {
    let mut table = three("");
    table.right_click(PARTS[0]);
    let sheet = open_menu(&table);
    let mut pieces = sheet.pieces.iter();
    let pink = pieces.find(|one| {
        matches!(
            one.act,
            Some(Act::Split(
                Side::Right,
                Theme {
                    monster: Kind::Dragon,
                    ..
                }
            ))
        )
    });
    let [left, top, wide, high] = pink.unwrap().place;
    let frame = Piece {
        place: [left, top, wide, high],
        shows: Shows::Frame(Colour::WHITE),
        act: None,
    };
    assert!(!sheet.pieces.contains(&frame));
    table.point([left + wide / 2.0, top + high / 2.0]);
    assert!(open_menu(&table).pieces.contains(&frame));
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(table.row(), [1, 2, 3, 4]);
    assert_eq!(look(&table, 4).monster, Kind::Dragon);
}

#[test]
fn the_right_button_opens_the_menu_of_any_small_monster() {
    let mut table = three("");
    table.desk.resized(HIGH, 1.0, table.now);
    // Each has 36 points: the terminal beside the buttons of the Mac, its splits with 6 free at the right.
    let held = 824.0 - MENU[0];
    for (x, number, from) in [
        (100.0, 1, 82.0),
        (764.0, 2, held),
        (800.0, 3, held),
        (764.0, 2, held),
    ] {
        table.right_click([x, 10.0]);
        assert_eq!(table.selected(), number);
        let [left, top, ..] = open_menu(&table).place;
        assert_eq!([left, top], [from, 28.0], "{x}");
    }
}

#[test]
fn between_the_parts_and_on_the_strip_it_is_the_menu_of_the_selected_one() {
    for place in [[274.0, 100.0], [549.0, 100.0], [300.0, 10.0], [600.0, 2.0]] {
        let mut table = three("");
        table.cmd('2');
        table.right_click(place);
        open_menu(&table);
        assert_eq!(table.selected(), 2, "{place:?}");
        let has_moved = |order: &Order| *order == Order::Drag;
        assert!(!table.orders.iter().any(has_moved), "{place:?}");
        let before = table.places();
        table.point([400.0, 100.0]);
        assert_eq!(table.places(), before, "no line is pulled");
    }
}

#[test]
fn a_menu_closes_with_its_part_and_reaches_no_other() {
    // The program ends in a part the operator never used, so that nothing is asked.
    let mut table = Table::new("");
    table.split();
    table.right_click(PARTS[2]);
    table.ends(1, Some(0));
    assert_eq!((table.row(), table.selected()), (vec![], 1));
    assert!(table.desk.sheets().is_empty());
    // Where the text is asked about, the question takes the place of the menu.
    let mut table = three("");
    table.right_click(PARTS[1]);
    table.ends(1, Some(0));
    assert!(table.desk.question().is_some());
    assert_eq!(table.desk.sheets().len(), 1);
    table.press(Key::Char('n'), "n", Mods::NONE);
    table.settle();
    assert_eq!(table.row(), [1, 3]);
    assert!(table.desk.sheets().is_empty());
    // The end of another part leaves the menu alone.
    let mut table = Table::new("");
    table.split();
    table.right_click(PARTS[0]);
    table.ends(1, Some(0));
    open_menu(&table);
    assert_eq!(table.desk.order(), [1]);
}

#[test]
fn where_there_is_no_room_for_a_split_the_menu_closes_and_it_is_said() {
    let mut table = Table::new("");
    for _ in 0..5 {
        table.split();
    }
    let row = table.row();
    table.right_click(PARTS[0]);
    let sheet = open_menu(&table);
    let mut acts = sheet.pieces.iter().filter_map(|one| one.act.clone());
    let theme = acts.find(|act| matches!(act, Act::Split(..))).unwrap();
    table.choose(&theme);
    assert!(table.notice().unwrap().starts_with("No room"));
    assert!(table.desk.sheets().is_empty());
    assert_eq!(table.row(), row);
}

#[test]
fn in_the_idle_rain_the_first_one_only_wakes() {
    let mut table = three("");
    table.pass(301 * SECOND);
    let raining = table.frame().quads.len();
    table.right_click(PARTS[0]);
    assert!(table.desk.sheets().is_empty());
    assert_eq!(table.selected(), 3);
    assert!(table.frame().quads.len() < raining, "the rain is gone");
    table.right_click(PARTS[0]);
    open_menu(&table);
    assert_eq!(table.selected(), 1);
}

#[test]
fn a_window_behind_comes_to_the_front_with_its_menu() {
    let mut several = Several::new("");
    several.cmd('n');
    several.windows.seen(1, Seen::Behind, several.now);
    several.orders.clear();
    let now = several.now;
    let desk = several.desk(1);
    desk.mouse_moved(PARTS[0], Mods::NONE, now);
    desk.mouse_pressed(Button::Right, Mods::NONE, now);
    desk.mouse_released(Button::Right, Mods::NONE, now);
    several.settle();
    assert_eq!(several.orders, [(1, Order::Front)]);
    assert_eq!(several.windows.order(), [1, 2]);
    assert_eq!(several.desk(1).sheets().len(), 1);
    several.choose(&Act::Command(Command::Split(Side::Right)));
    assert_eq!(several.desk(1).parts().unwrap().in_sight().len(), 2);
    assert_eq!(several.desk(2).order(), [1]);
}

#[test]
fn a_menu_goes_when_a_click_through_the_glass_selects_another_part() {
    let mut table = three("");
    table.right_click(PARTS[0]);
    table.desk.select(2);
    assert!(table.desk.sheets().is_empty());
}
