//! The right click: it opens the menu of the terminal it falls on, and every line of that menu is about that one.

use std::time::Duration;

use draken::cluster::Toward;
use draken::commands::Command;
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::look::Look;
use draken::mouse::{Asked, Button, Writing};
use draken::outside::Select;
use draken::pace::Seen;
use draken::prompt::MARK;
use draken::sheet::{Act, Piece, Reply, Sheet, Shows, Side};
use draken::theme::Colour;
use uuid::Uuid;

use super::support::several::Several;
use super::support::table::{Table, place_of};
use super::support::world::Saved;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// A place in each of three parts, from which the menu has room to the right or to the left.
const PARTS: [[f32; 2]; 3] = [[100.0, 30.0], [924.0, 30.0], [2_300.0, 30.0]];
/// The width of the menu with these letters in the main terminal and in a split, and its height.
const MENU: [f32; 3] = [272.0, 200.0, 532.0];
/// What a split in the middle of three can still have below it.
const DOWN: Command = Command::Split(Toward::Down);
const RIGHT: Command = Command::Split(Toward::Right);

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
    assert_eq!(table.seen(), [1, 2, 3]);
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
    assert!(is_menu(&sheet), "it is the menu");
    sheet
}

/// No other sheet has this line.
fn is_menu(sheet: &Sheet) -> bool {
    has(sheet, &Act::Command(Command::NewWindow))
}

fn has(sheet: &Sheet, act: &Act) -> bool {
    sheet.pieces.iter().any(|one| one.act.as_ref() == Some(act))
}

/// What a sheet says, piece by piece.
fn texts(sheet: &Sheet) -> Vec<&str> {
    let texts = sheet.pieces.iter().filter_map(|one| {
        if let Shows::Text(text, _) = &one.shows {
            Some(text.as_str())
        } else {
            None
        }
    });
    texts.collect()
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
        for (place, number, left) in [
            (PARTS[0], 1, 100.0),
            (PARTS[1], 2, 924.0),
            (PARTS[2], 3, 2_472.0 - 320.0 - MENU[1]),
            (PARTS[0], 1, 100.0),
        ] {
            table.click_with(button, place, mods);
            assert_eq!(
                table.desk.current().unwrap(),
                number,
                "{button:?} {place:?}"
            );
            let sheet = open_menu(&table);
            let wide = if number == 1 { MENU[0] } else { MENU[1] };
            // The window is 544 high: the menu of sixteen lines has no room under the bar, and is whole inside it.
            assert_eq!(sheet.place, [left, 0.0, wide, MENU[2]]);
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
    // Sixteen lines, of which Copy is grey without selected text, and no row of colours. A window of 120 points has
    // room for five of them.
    let (count, grey) = if high == 120.0 { (5, 1) } else { (16, 1) };
    assert_eq!(acts.clone().count(), count, "{at:?}");
    let works = |one: &&Piece| one.act != Some(Act::Nothing);
    assert_eq!(acts.clone().filter(works).count(), count - grey, "{at:?}");
    assert!(
        !sheet
            .pieces
            .iter()
            .any(|one| matches!(one.shows, Shows::Patch(_)))
    );
    for piece in acts {
        let [x, y, w, h] = piece.place;
        assert!(w > 0.0 && h > 0.0 && x >= left && y >= top, "{piece:?}");
        assert!(x + w <= left + sheet.place[2] + 0.5, "{piece:?}");
        assert!(y + h <= top + sheet.place[3] + 0.5, "{piece:?}");
    }
}

#[test]
fn the_menu_is_whole_inside_the_window_wherever_it_is_clicked() {
    for window in [[824.0, 532.0], [240.0, 120.0], [400.0, 300.0]] {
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
    let lines: [(Command, Check); 10] = [
        (Command::Copy, |table| {
            table.world.state.lock().unwrap().clipboard.as_deref() == Some("of the second")
        }),
        (Command::Paste, |table| {
            sent(table) == ["", "from outside", ""]
        }),
        (DOWN, |table| table.seen() == [1, 2, 3, 4]),
        (Command::NewVirtual, |table| table.seen() == [1, 4, 3]),
        (Command::NewWindow, |table| {
            let is_one = |order: &&Order| **order == Order::NewWindow;
            table.orders.iter().filter(is_one).count() == 1
        }),
        (Command::NewTerminal, |table| {
            (table.seen(), table.desk.order()) == (vec![4], &[4, 1])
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
        assert!(!table.desk.sheets().iter().any(is_menu), "{command:?}");
        // Nothing else happened.
        assert!(sent(&table).iter().all(String::is_empty), "{command:?}");
        let calls = |name| table.world.calls(name);
        let wanted = |own: Command| usize::from(command == own);
        assert_eq!(calls("write_clipboard"), wanted(Command::Copy));
        assert_eq!(calls("read_clipboard"), wanted(Command::Paste));
        assert_eq!(calls("save"), wanted(Command::Save));
        let opened = wanted(DOWN) + wanted(Command::NewVirtual) + wanted(Command::NewTerminal);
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
    assert!(says(&open_menu(&table), "Close with all its splits"));
    table.right_click(PARTS[1]);
    let sheet = open_menu(&table);
    assert!(says(&sheet, "Close this split") && !says(&sheet, "Close this terminal"));
    assert!(
        !sheet
            .pieces
            .iter()
            .any(|one| matches!(one.shows, Shows::Face(..)))
    );
    let wanted = [
        vec!["New window", "⌘N"],
        vec!["Split"],
        vec!["Make virtual", "⌘⇧M"],
        vec!["Click through", "on"],
        vec!["Copy", "⌘C"],
        vec!["Paste", "⌘V"],
        vec!["Save the text", "⌘S"],
        vec!["Palette"],
        vec!["Color"],
        vec!["New tab", "⌘T"],
        vec!["Settings", "⌘,"],
        vec!["Close this split", "⌘W"],
        vec!["Make virtual all"],
        vec!["Close all"],
        vec!["See history"],
        vec!["Control remotely"],
    ];
    assert_eq!(texts(&sheet), wanted.concat());
    // The lines of Split stand in its side list, with their keys.
    table.point(place_of(&sheet, &Act::Side(Side::Split)));
    let with_side = open_menu(&table);
    let wanted = [
        ["Up", "⌘⇧↑"],
        ["Down", "⌘⇧↓"],
        ["Left", "⌘⇧←"],
        ["Right", "⌘⇧→"],
        ["Virtual", "⌘B"],
    ];
    assert_eq!(texts(&with_side)[25..], wanted.concat());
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
            assert_eq!(table.seen(), [1, 3], "{what}");
            let (wide, high) = (824.0, 532.0);
            assert_eq!(after, [[0.0, 0.0, wide, high], [wide, 0.0, wide, high]]);
        } else {
            assert_eq!((table.seen(), after), (vec![1, 2, 3], before), "{what}");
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
    assert_eq!(ink(&sheet, "Paste"), draken::menu::LETTERS);
    assert_eq!(ink(&sheet, "Copy"), draken::menu::GREY);
    let [left, top, ..] = sheet.place;
    // In the middle of the fifth line, below the first thin line: in this window a line is 29 high.
    table.click([left + 40.0, top + 5.0 + 4.5 * 29.0 + 12.0]);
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
    // The part begins at 824, its letters 12 further and 40 from the top: that is column 3 and row 4.
    let at = [824.0 + 12.0 + 25.0, 40.0 + 65.0];
    let both = Mods::SHIFT.with(Mods::CTRL);
    for (button, mods) in [(Button::Right, Mods::SHIFT), (Button::Left, both)] {
        table.click([50.0, 500.0]);
        table.click([50.0, 500.0]);
        assert_eq!(table.desk.current().unwrap(), 1);
        table.click_with(button, at, mods);
        assert!(table.desk.sheets().is_empty(), "{button:?}");
        assert_eq!(table.desk.current().unwrap(), 2, "{button:?}");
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
    table.point([824.0 + 12.0 + 25.0, 40.0 + 65.0]);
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
    assert_eq!(table.desk.current().unwrap(), 1);
    assert_eq!(open_menu(&table).place, first.place);
    table.right_click(PARTS[2]);
    assert_eq!(table.desk.current().unwrap(), 3);
    assert_eq!(open_menu(&table).place[0], 2_472.0 - 320.0 - MENU[1]);
    table.press(Key::Escape, "", Mods::NONE);
    // A question.
    table.cmd('w');
    let asked = table.desk.sheets();
    for place in [PARTS[0], [5.0, 5.0], [800.0, 10.0], [1_236.0, 400.0]] {
        table.right_click(place);
        assert_eq!(table.desk.sheets(), asked, "{place:?}");
        assert_eq!(table.desk.current().unwrap(), 3, "{place:?}");
    }
    table.right_click([1_236.0, 276.0]);
    let question = table.desk.question();
    assert!(question.is_some(), "on an answer it is no answer");
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.seen(), [1, 2, 3]);
    // The panel, with something typed that is not taken yet.
    table.desk.resized([2_472.0, 3_000.0], 1.0, table.now);
    table.cmd(',');
    table.choose(&Act::Edit("rain"));
    table.type_text("0.");
    let panel = table.desk.sheets();
    for place in [PARTS[0], [300.0, 10.0], [1_600.0, 10.0], [1_500.0, 500.0]] {
        table.right_click(place);
        assert_eq!(table.desk.sheets(), panel, "{place:?}");
        assert_eq!(table.desk.current().unwrap(), 3, "{place:?}");
    }
    assert_eq!(sent(&table), ["", "", ""]);
}

#[test]
fn a_split_without_a_choice_has_the_theme_of_the_one_it_comes_from() {
    type Way = (&'static str, fn(&mut Table));
    let ways: [Way; 3] = [
        ("the line", |table| {
            table.right_click(PARTS[1]);
            table.choose(&Act::Command(DOWN));
        }),
        ("return", |table| {
            table.right_click(PARTS[1]);
            // The second line is Split. Its list opens with its first line that is not grey, which is Up here.
            for key in [Key::Down, Key::Down, Key::Right, Key::Down] {
                table.press(key, "", Mods::NONE);
            }
            table.press(Key::Return, "\r", Mods::NONE);
        }),
        ("the key", |table| {
            table.press(Key::Down, "", Mods::CMD.with(Mods::SHIFT));
        }),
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
        assert_eq!(table.seen(), [1, 2, 3, 4], "{what}");
        assert_eq!(look(&table, 4), from, "{what}");
    }
}

#[test]
fn it_opens_on_the_bar_and_on_the_monsters_as_everywhere() {
    let mut table = three("");
    table.show(1, &["", &format!("{MARK}     >>> ")]);
    table.pass(SECOND / 10);
    // In the bar of the second one: its small monster, its name, its count. Then the monster at its prompt.
    for x in [12.0, 200.0, 800.0] {
        let at = [824.0 + x, 10.0];
        table.cmd('1');
        table.right_click(at);
        assert_eq!(table.desk.current(), Some(2), "{at:?}");
        // Whole inside the window, which is too low for the menu to stand below the bar.
        assert_eq!(open_menu(&table).place[1], 0.0);
        table.press(Key::Escape, "", Mods::NONE);
    }
    let inside = [824.0 + 12.0 + 20.0, 40.0 + 30.0];
    table.right_click(inside);
    assert_eq!(open_menu(&table).place[0], inside[0], "at the mouse");
    let has_moved = |order: &Order| *order == Order::Drag;
    assert!(!table.orders.iter().any(has_moved));
}

#[test]
fn a_left_click_on_a_monster_is_a_click_like_any_other_there() {
    let mut table = three("");
    table.show(1, &["", &format!("{MARK}     >>> ")]);
    table.pass(SECOND / 10);
    table.click([824.0 + 12.0 + 20.0, 40.0 + 30.0]);
    assert!(table.desk.sheets().is_empty());
    assert_eq!(table.desk.current(), Some(2));
    let selects = table.shell(1).lock().unwrap().selects.clone();
    assert!(matches!(selects[..], [Select::From(..)]), "{selects:?}");
    // That in the bar selects, and takes hold of the window as the bar does.
    table.click([2.0 * 824.0 + 20.0, 14.0]);
    assert!(table.desk.sheets().is_empty());
    assert_eq!(table.desk.current(), Some(3));
    assert!(table.orders.contains(&Order::Drag));
}

#[test]
fn a_menu_closes_with_its_part_and_reaches_no_other() {
    // The program ends in a part the operator never used, so that nothing is asked.
    let mut table = Table::new("");
    table.split();
    table.right_click(PARTS[1]);
    table.ends(1, Some(0));
    assert_eq!(table.seen(), [1]);
    assert!(table.desk.sheets().is_empty());
    // Where the text is asked about, the question takes the place of the menu.
    let mut table = three("");
    table.right_click(PARTS[1]);
    table.ends(1, Some(0));
    assert!(table.desk.question().is_some());
    assert_eq!(table.desk.sheets().len(), 1);
    table.press(Key::Char('n'), "n", Mods::NONE);
    table.settle();
    assert_eq!(table.seen(), [1, 3]);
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
fn a_direction_that_is_taken_is_faint_and_does_nothing() {
    let mut table = three("");
    table.right_click(PARTS[1]);
    let split = Act::Side(Side::Split);
    table.point(place_of(&open_menu(&table), &split));
    let sheet = open_menu(&table);
    for (text, toward) in [("Left", Toward::Left), ("Right", Toward::Right)] {
        assert!(
            !has(&sheet, &Act::Command(Command::Split(toward))),
            "{text}"
        );
        assert_ne!(ink(&sheet, text), ink(&sheet, "Up"), "{text}");
    }
    assert!(has(&sheet, &Act::Command(Command::NewVirtual)));
    // A click on a grey one does nothing, and the menu stays as it is.
    let grey = sheet
        .pieces
        .iter()
        .rev()
        .find(|one| one.act == Some(Act::Nothing));
    let [left, top, wide, high] = grey.unwrap().place;
    table.click([left + wide / 2.0, top + high / 2.0]);
    table.settle();
    assert_eq!(table.seen(), [1, 2, 3]);
    assert_eq!(open_menu(&table).also, sheet.also);
    table.right_click(PARTS[0]);
    table.point(place_of(&open_menu(&table), &split));
    let sheet = open_menu(&table);
    assert!(
        !has(&sheet, &Act::Command(Command::NewVirtual)),
        "the main one"
    );
    assert_eq!(ink(&sheet, "Virtual"), ink(&sheet, "Copy"));
}

#[test]
fn in_the_idle_rain_the_first_one_only_wakes() {
    let mut table = three("");
    table.pass(301 * SECOND);
    let raining = table.frame().quads.len();
    table.right_click(PARTS[0]);
    assert!(table.desk.sheets().is_empty());
    assert_eq!(table.desk.current().unwrap(), 3);
    assert!(table.frame().quads.len() < raining, "the rain is gone");
    table.right_click(PARTS[0]);
    open_menu(&table);
    assert_eq!(table.desk.current().unwrap(), 1);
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
    several.choose(&Act::Command(RIGHT));
    assert_eq!(several.desk(1).cluster().unwrap().count(), 2);
    assert_eq!(several.desk(2).order(), [2]);
}

#[test]
fn a_menu_goes_when_a_click_through_the_glass_selects_another_part() {
    let mut table = three("");
    table.right_click(PARTS[0]);
    table.desk.select(2);
    assert!(table.desk.sheets().is_empty());
}
