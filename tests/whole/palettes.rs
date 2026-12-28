//! A palette on a terminal: its letters, its background and its basic colours for the terminal and all its splits,
//! what a new one takes over, what is chosen last, and what is remembered.

use draken::keys::{Key, Mods};
use draken::look::Look;
use draken::outside::ToldColours;
use draken::sheet::{Act, Shows};
use draken::theme::{Colour, Palette};

use super::called::{MIDDLE, call, chosen};
use super::moving::{SECOND, two};
use super::support::several::Several;
use super::support::table::Table;

/// A place in the first terminal of a window, in pixels.
const INSIDE: [f32; 2] = [100.0, 100.0];
const DRACULA: [&str; 2] = ["#f8f8f2", "#282a36"];
const NORD: [&str; 2] = ["#d8dee9", "#2e3440"];
/// The letters and the background of the settings where the file names none.
const OWN: [&str; 2] = ["#4fd8ff", "#000000"];

fn look(table: &Table, number: u8) -> Look {
    table.desk.terminal(number).unwrap().look
}

/// The palette, the letters and the background of a terminal.
fn wears(table: &Table, number: u8) -> (Palette, [String; 2]) {
    let look = look(table, number);
    (
        look.palette,
        [look.letters, look.background].map(Colour::code),
    )
}

fn wearing(palette: Palette, [letters, background]: [&str; 2]) -> (Palette, [String; 2]) {
    (palette, [letters.to_owned(), background.to_owned()])
}

/// What the program of a shell was told last.
fn told(table: &Table, index: usize) -> (Palette, [String; 2]) {
    let ToldColours {
        palette,
        letters,
        background,
    } = table
        .shell(index)
        .lock()
        .unwrap()
        .told
        .expect("it was told");
    (palette, [letters, background].map(Colour::code))
}

/// Chooses a palette in the menu of the terminal at a place of the window, and closes the menu.
fn dress(table: &mut Table, at: [f32; 2], palette: Palette) {
    table.right_click(at);
    table.choose(&Act::Palette(palette));
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    assert!(table.desk.sheets().is_empty());
}

/// What the look file holds, once it is written.
fn look_file(table: &mut Table) -> toml::Table {
    table.pass(SECOND);
    table.settle();
    let look = table.world.state.lock().unwrap().look.clone();
    look.unwrap_or_default().parse().unwrap()
}

/// Terminal 1 with two splits and a virtual one, and terminal 5 in a cluster of its own, in front.
fn cluster_and_another() -> Table {
    let mut table = Table::new("");
    table.split();
    table.split();
    table.cmd('b');
    table.settle();
    table.cmd('t');
    table.settle();
    let mut roots: Vec<u8> = table.desk.roots().collect();
    roots.sort_unstable();
    assert_eq!(roots, [1, 5]);
    table
}

#[test]
fn a_palette_dresses_a_terminal_with_all_its_splits_and_no_other() {
    let mut table = cluster_and_another();
    table.cmd('1');
    table.settle();
    let before = look(&table, 1);
    dress(&mut table, INSIDE, Palette::Dracula);
    for number in 1..=4 {
        assert_eq!(wears(&table, number), wearing(Palette::Dracula, DRACULA));
        let index = usize::from(number) - 1;
        assert_eq!(told(&table, index), wearing(Palette::Dracula, DRACULA));
        // How solid the letters and the background are is as before.
        let now = look(&table, number);
        assert_eq!(now.letters_level.target(), before.letters_level.target());
        let solid = now.background_level.target();
        assert!((solid - before.background_level.target()).abs() < f32::EPSILON);
    }
    assert_eq!(wears(&table, 5), wearing(Palette::Draken, OWN));
    assert_eq!(told(&table, 4), wearing(Palette::Draken, OWN));
}

#[test]
fn the_mark_of_the_menu_stands_at_the_palette_of_its_terminal() {
    let mut table = Table::new("");
    let marked = |table: &Table| {
        let sheets = table.desk.sheets();
        let sheet = sheets.first().expect("the menu");
        let mark = sheet
            .pieces
            .iter()
            .find(|one| matches!(one.shows, Shows::Mark(_)));
        let [left, top, _, high] = mark.expect("a mark").place;
        // The name right of the mark, in its row: left of it the menu has its own lines.
        let beside = |one: &&draken::sheet::Piece| {
            let [x, y, _, tall] = one.place;
            x > left && y < top + high && top < y + tall
        };
        let mut texts = sheet.pieces.iter().filter(beside).filter_map(|one| {
            if let Shows::Text(text, _) = &one.shows {
                Some(text.clone())
            } else {
                None
            }
        });
        texts.next().expect("the name beside the mark")
    };
    table.right_click(INSIDE);
    table.choose(&Act::Side(draken::sheet::Side::Palette));
    assert_eq!(marked(&table), "Draken");
    // The menu stays open, with its mark at the new one.
    table.choose(&Act::Palette(Palette::TokyoNight));
    assert_eq!(marked(&table), "Tokyo Night");
    assert_eq!(look(&table, 1).palette, Palette::TokyoNight);
}

#[test]
fn a_new_tab_and_a_new_split_have_the_palette_they_came_from() {
    let mut table = Table::new("");
    dress(&mut table, INSIDE, Palette::Nord);
    table.split();
    assert_eq!(wears(&table, 2), wearing(Palette::Nord, NORD));
    assert_eq!(told(&table, 1), wearing(Palette::Nord, NORD));
    table.cmd('t');
    table.settle();
    assert_eq!(wears(&table, 3), wearing(Palette::Nord, NORD));
    assert_eq!(told(&table, 2), wearing(Palette::Nord, NORD));
}

#[test]
fn a_new_window_has_the_palette_of_the_settings_and_with_next_the_next_colour() {
    let wears = |several: &mut Several, window: usize, number: u8| {
        let look = several.desk(window).terminal(number).unwrap().look;
        (look.palette, look.letters.code(), look.background.code())
    };
    // With start it is the palette of the settings, with its own letters.
    let mut several = Several::new("palette = \"dracula\"\nnew_look = \"start\"");
    several.cmd('n');
    several.settle();
    let dracula = (
        Palette::Dracula,
        DRACULA[0].to_owned(),
        DRACULA[1].to_owned(),
    );
    assert_eq!(wears(&mut several, 1, 1), dracula);
    assert_eq!(wears(&mut several, 2, 2), dracula);
    // With next it is that palette, and the next of stack_colours for its letters.
    let settings = "palette = \"dracula\"\nnew_look = \"next\"\nstack_colours = [\"#ff4fa3\"]";
    let mut several = Several::new(settings);
    several.cmd('n');
    several.settle();
    let pink = (
        Palette::Dracula,
        "#ff4fa3".to_owned(),
        DRACULA[1].to_owned(),
    );
    assert_eq!(wears(&mut several, 2, 2), pink);
}

#[test]
fn what_is_chosen_last_rules_the_letters() {
    let mut table = Table::new("letter_colours = [\"#ff4fa3\", \"#00ff41\"]");
    let pink = Colour::hex(0xff_4f_a3);
    // A colour after a palette changes the letters and leaves the rest of the palette.
    dress(&mut table, INSIDE, Palette::Dracula);
    table.right_click(INSIDE);
    table.choose(&Act::Letters(pink));
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::Dracula, ["#ff4fa3", DRACULA[1]])
    );
    assert_eq!(
        told(&table, 0),
        wearing(Palette::Dracula, ["#ff4fa3", DRACULA[1]])
    );
    // A palette after a colour brings its own letters.
    dress(&mut table, INSIDE, Palette::Nord);
    assert_eq!(wears(&table, 1), wearing(Palette::Nord, NORD));
    // Cmd L gives the next colour of the list, and Cmd Shift L the next background; the palette stays.
    table.cmd('l');
    table.settle();
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::Nord, ["#ff4fa3", NORD[1]])
    );
    table.press(Key::Char('L'), "L", Mods::CMD.with(Mods::SHIFT));
    table.settle();
    let (palette, [letters, background]) = wears(&table, 1);
    assert_eq!((palette, letters.as_str()), (Palette::Nord, "#ff4fa3"));
    assert_ne!(background, NORD[1]);
    // The palette draken brings the letters and the background of the settings back.
    dress(&mut table, INSIDE, Palette::Draken);
    assert_eq!(wears(&table, 1), wearing(Palette::Draken, OWN));
}

#[test]
fn the_palette_of_the_first_terminal_is_remembered_and_cmd_0_gives_that_of_the_settings_back() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    // That of a further terminal is not remembered.
    dress(&mut table, INSIDE, Palette::Monokai);
    assert_eq!(look(&table, 2).palette, Palette::Monokai);
    assert_eq!(look_file(&mut table).get("palette"), None);
    table.cmd('1');
    table.settle();
    dress(&mut table, INSIDE, Palette::Dracula);
    let file = look_file(&mut table);
    let of = |name: &str| {
        file.get(name)
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
    };
    assert_eq!(of("palette").as_deref(), Some("dracula"));
    assert_eq!(of("letters").as_deref(), Some(DRACULA[0]));
    assert_eq!(of("background").as_deref(), Some(DRACULA[1]));
    // Cmd 0 gives the selected terminal the palette of the settings back with the rest of its look.
    table.cmd('0');
    table.pass(SECOND);
    table.settle();
    assert_eq!(wears(&table, 1), wearing(Palette::Draken, OWN));
    assert_eq!(told(&table, 0), wearing(Palette::Draken, OWN));
    assert_eq!(
        look(&table, 2).palette,
        Palette::Monokai,
        "the other one keeps its own"
    );
    assert_eq!(look_file(&mut table).get("palette"), None);
}

#[test]
fn a_palette_of_the_settings_file_brings_its_letters_where_the_file_names_none() {
    let table = Table::new("palette = \"gruvbox_dark\"");
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::GruvboxDark, ["#ebdbb2", "#282828"])
    );
    let table = Table::new("palette = \"gruvbox_dark\"\nletters = \"#00ff41\"");
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::GruvboxDark, ["#00ff41", "#282828"])
    );
    // The name of before is read as draken, and the letters of the file are those of draken.
    let mut table = Table::new("palette = \"matrix\"\nletters = \"#00ff41\"");
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::Draken, ["#00ff41", OWN[1]])
    );
    dress(&mut table, INSIDE, Palette::Dracula);
    dress(&mut table, INSIDE, Palette::Draken);
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::Draken, ["#00ff41", OWN[1]])
    );
}

#[test]
fn the_panel_dresses_the_selected_terminal_with_its_splits_and_remembers_it() {
    let mut table = cluster_and_another();
    table.cmd('1');
    table.settle();
    table.cmd(',');
    table.choose(&Act::Tab(draken::config::Tab::Look));
    // The panel is turned until the palettes are in it.
    let one_dark = Act::Set("palette", "one_dark".into());
    for _ in 0..40 {
        let sheets = table.desk.sheets();
        let has = |sheet: &draken::sheet::Sheet| {
            let mut acts = sheet.pieces.iter().filter_map(|one| one.act.as_ref());
            acts.any(|act| *act == one_dark)
        };
        if sheets.last().is_some_and(has) {
            break;
        }
        table.desk.wheel(-40.0, Mods::NONE, table.now);
        table.turn();
    }
    table.choose(&one_dark);
    for number in 1..=4 {
        assert_eq!(
            wears(&table, number),
            wearing(Palette::OneDark, ["#abb2bf", "#282c34"])
        );
    }
    assert_eq!(look(&table, 5).palette, Palette::Draken);
    let file = look_file(&mut table);
    let of = |name: &str| {
        file.get(name)
            .and_then(toml::Value::as_str)
            .map(str::to_owned)
    };
    assert_eq!(of("palette").as_deref(), Some("one_dark"));
    assert_eq!(of("letters").as_deref(), Some("#abb2bf"));
    // Put back, it is the palette of the settings again, with its letters and its background.
    table.choose(&Act::Reset("palette"));
    assert_eq!(wears(&table, 1), wearing(Palette::Draken, OWN));
    let file = look_file(&mut table);
    assert_eq!(
        ["palette", "letters", "background"].map(|name| file.get(name).cloned()),
        [None, None, None]
    );
}

#[test]
fn a_palette_on_a_picture_dresses_its_terminal_and_the_drum_stays() {
    let mut table = Table::new("ask_save = false");
    table.cmd('t');
    table.settle();
    call(&mut table);
    for _ in 0..12 {
        if chosen(&table) == Some(draken::turn::Shows::Terminal(1)) {
            break;
        }
        table.press(Key::Down, "", Mods::NONE);
    }
    table.pass(SECOND);
    table
        .desk
        .over_pressed(MIDDLE, draken::mouse::Button::Right, table.now);
    table.turn();
    table.choose_over(&Act::Palette(Palette::SolarizedLight));
    assert_eq!(
        wears(&table, 1),
        wearing(Palette::SolarizedLight, ["#657b83", "#fdf6e3"])
    );
    assert_eq!(look(&table, 2).palette, Palette::Draken);
    assert!(table.desk.drum().is_some_and(|drum| drum.is_called()));
    assert_eq!(
        table.desk.sheets().len(),
        1,
        "the menu stays, with its mark"
    );
}

#[test]
fn a_palette_reaches_a_terminal_of_another_window() {
    let mut several = two();
    several.press(Key::Char('D'), "D", Mods::CMD.with(Mods::SHIFT));
    several.pass(2 * SECOND);
    let of = |several: &Several| {
        let desk = several.windows.desk(1).unwrap();
        desk.drum().and_then(|drum| drum.chosen())
    };
    for _ in 0..12 {
        if of(&several) == Some(draken::turn::Shows::Terminal(2)) {
            break;
        }
        several.press(Key::Down, "", Mods::NONE);
    }
    several.pass(SECOND);
    several.over_right(MIDDLE);
    several.choose_over(&Act::Palette(Palette::Monokai));
    let look = several.desk(2).terminal(2).unwrap().look;
    assert_eq!(look.palette, Palette::Monokai);
    assert_eq!(look.letters.code(), "#f8f8f2");
    assert_eq!(
        several.desk(1).terminal(1).unwrap().look.palette,
        Palette::Draken
    );
    assert!(several.desk(1).drum().is_some(), "the drum stays open");
}
