//! The settings panel: every parameter is changed with it, and nothing of it reaches a program.

use std::time::Duration;

use draken::commands::Command;
use draken::config::{About, Config, Entry, Tab};
use draken::control::{field, read, typed};
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::shape::{Control, Live};
use draken::sheet::{Act, Shows};
use toml::Value;

use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: longer than a change waits to be written

fn open(settings: &str) -> Table {
    let mut table = Table::new(settings);
    // High enough for the longest tab.
    table.desk.resized([1_624.0, 3_000.0], 1.0, table.now);
    table.turn();
    table.cmd(',');
    table
}

fn texts(table: &Table) -> Vec<String> {
    let sheets = table.desk.sheets();
    let pieces = sheets.iter().flat_map(|sheet| &sheet.pieces);
    pieces
        .filter_map(|piece| {
            if let Shows::Text(text, _) = &piece.shows {
                Some(text.clone())
            } else {
                None
            }
        })
        .collect()
}

/// What stands in a field after it was emptied and this was typed.
fn type_in(table: &mut Table, name: &'static str, text: &str) {
    table.choose(&Act::Edit(name));
    for _ in 0..200 {
        table.press(Key::Backspace, "\u{8}", Mods::NONE);
    }
    table.type_text(text);
}

fn entry(config: &Config, name: &str) -> Entry {
    let mut entries = config.entries().into_iter();
    entries.find(|one| one.name == name).unwrap()
}

/// Another value than the one it starts with, that this parameter may have.
fn another(name: &str, control: &Control, start: &str) -> Value {
    match control {
        // These hold each other, and the size of the letters between them.
        _ if name == "size_min" => Value::Float(7.0),
        _ if name == "size_max" => Value::Float(100.0),
        _ if name == "font_size" => Value::Float(20.0),
        _ if name == "save_folder" => Value::from("~/other"),
        _ if name == "font" => Value::from("Monaco"),
        _ if name == "history_ttl" => Value::from("30 days"),
        Control::Switch => Value::from(start == "false"),
        Control::Colour => Value::from("#123456"),
        Control::Colours => Value::from(vec!["#123456", "#654321"]),
        Control::OneOf(names) => {
            let other = names.iter().find(|one| !start.contains(**one));
            Value::from(*other.unwrap())
        }
        Control::Kept => Value::from("unlimited"),
        Control::Text => Value::from("/other/ä \u{1b}"),
        // One of its ends, without the tail it has when it was a shorter number.
        Control::Number { low, high, whole } => {
            let ends = [*low, *high].map(|end| {
                let written = format!("{:.*}", if *whole { 0 } else { 3 }, end);
                typed(control, &written)
            });
            let [low, high] = ends;
            if Some(&low) == read(start).as_ref() {
                high
            } else {
                low
            }
        }
    }
}

/// What a parameter is in force with, as the settings file writes it.
fn in_force(table: &Table, name: &str) -> String {
    entry(table.desk.config(), name).value
}

/// What Draken wrote into its look file, once it had the time.
fn look_file(table: &mut Table) -> toml::Table {
    table.pass(SECOND);
    table.settle();
    let look = table.world.state.lock().unwrap().look.clone();
    look.unwrap().parse().unwrap()
}

/// Types something no parameter but free text may have; the panel must refuse it, and nothing may change.
fn try_nonsense(table: &mut Table, name: &'static str) {
    let before = in_force(table, name);
    type_in(table, name, "\u{fc}\u{fc}, nothing");
    table.press(Key::Return, "\r", Mods::NONE);
    let refused = texts(table).concat().contains("Not taken");
    if matches!(
        name,
        "shell" | "lang" | "shift_return" | "phone_interface" | "phone_address" | "phone_page"
    ) {
        assert!(!refused, "{name}");
        table.choose(&Act::Reset(name));
    } else {
        assert!(refused, "{name}");
        table.press(Key::Escape, "", Mods::NONE);
    }
    assert_eq!(in_force(table, name), before, "{name}");
}

/// Gives a parameter a value with what the panel has for it: a field, or something to click.
fn change(table: &mut Table, about: &About, wanted: &Value) {
    if matches!(about.control, Control::Switch | Control::OneOf(_)) {
        table.choose(&Act::Set(about.name, wanted.clone()));
    } else {
        try_nonsense(table, about.name);
        type_in(table, about.name, &field(&about.control, wanted));
        table.press(Key::Return, "\r", Mods::NONE);
    }
    let said = texts(table);
    assert!(!said.concat().contains("Not taken"), "{}", about.name);
}

#[test]
fn every_parameter_can_be_changed_and_put_back_and_refuses_what_it_may_not_be() {
    for about in Config::about() {
        let name = about.name;
        let mut table = open("edge_points = 16.0");
        table.choose(&Act::Tab(about.tab));
        // What is in force is the fallback, but for how Draken starts: the tests begin with a terminal.
        let start = in_force(&table, name);
        let wanted = another(name, &about.control, &start);
        change(&mut table, &about, &wanted);
        // It is in force now, or the panel says that it waits.
        let now = in_force(&table, name);
        if about.live == Live::No {
            assert_eq!(now, start, "{name}");
            assert!(texts(&table).concat().contains("after a restart"), "{name}");
        } else {
            assert_eq!(read(&now), Some(wanted.clone()), "{name}");
        }
        assert_eq!(look_file(&mut table).get(name), Some(&wanted), "{name}");
        table.choose(&Act::Reset(name));
        assert_eq!(in_force(&table, name), start, "{name}");
        assert_eq!(look_file(&mut table).get(name), None, "{name}");
        let sheets = table.desk.sheets();
        let mut acts = sheets[0].pieces.iter().filter_map(|one| one.act.as_ref());
        assert!(acts.all(|act| *act != Act::Reset(name)), "{name}");
        assert_eq!(table.sent(0), "", "{name}");
    }
}

#[test]
fn a_reset_goes_back_to_the_settings_file() {
    let mut table = open("rain = 0.25");
    type_in(&mut table, "rain", "0.75");
    table.press(Key::Return, "\r", Mods::NONE);
    assert_eq!(table.desk.config().rain, 0.75);
    table.choose(&Act::Reset("rain"));
    assert_eq!(table.desk.config().rain, 0.25);
}

#[test]
fn the_look_is_that_of_the_selected_split_and_changes_at_once() {
    let mut table = Table::new("");
    table.split();
    table.cmd('=');
    table.desk.resized([1_624.0, 3_000.0], 1.0, table.now);
    table.cmd(',');
    table.choose(&Act::Set("letters", Value::from("#ffb000")));
    let letters = |table: &Table, number| table.desk.terminal(number).unwrap().look.letters.code();
    assert_eq!(
        (letters(&table, 1), letters(&table, 2)),
        ("#4fd8ff".into(), "#ffb000".into())
    );
    table.choose(&Act::Tab(Tab::Text));
    assert!(
        texts(&table).contains(&"16.0".to_owned()),
        "{:?}",
        texts(&table)
    );
    type_in(&mut table, "font_size", "20");
    table.press(Key::Return, "\r", Mods::NONE);
    let points = |table: &Table, number| table.desk.terminal(number).unwrap().print.points;
    assert_eq!((points(&table, 1), points(&table, 2)), (15.0, 20.0));
}

#[test]
fn a_slider_follows_the_mouse_until_it_is_let_go() {
    let mut table = open("");
    let place = |table: &Table| {
        let sheets = table.desk.sheets();
        let slider = |one: &&draken::sheet::Piece| matches!(&one.act, Some(Act::Slide(slide)) if slide.name == "rain");
        sheets[0].pieces.iter().find(slider).unwrap().place
    };
    let [left, top, wide, high] = place(&table);
    let y = top + high / 2.0;
    table.point([left + wide / 2.0, y]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    assert_eq!(table.desk.config().rain, 0.5);
    table.point([left + wide + 500.0, y + 300.0]);
    assert_eq!(table.desk.config().rain, 1.0, "also beside it");
    table.point([0.0, y]);
    assert_eq!(table.desk.config().rain, 0.0);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    table.point([left + wide / 2.0, y]);
    assert_eq!(table.desk.config().rain, 0.0);
    assert_eq!(table.world.calls("write_look"), 0, "not with every step");
    table.pass(SECOND);
    assert_eq!(table.world.calls("write_look"), 1);
}

#[test]
fn no_key_no_click_and_no_paste_reaches_a_program() {
    let mut table = Table::new("");
    table.cmd(',');
    table.type_text("rm -rf");
    table.desk.text("ü", table.now);
    for key in [Key::Return, Key::Down, Key::PageUp, Key::Left, Key::End] {
        table.press(key, "x", Mods::NONE);
        table.press(Key::Char('c'), "\u{3}", Mods::CTRL);
    }
    table.world.state.lock().unwrap().clipboard = Some("paste".to_owned());
    table.cmd('v');
    table.settle();
    for x in (0..824).step_by(41) {
        for y in (30..520).step_by(35) {
            table.click([x as f32, y as f32]);
            if table.desk.sheets().is_empty() {
                // That was on the button that closes it.
                table.cmd(',');
            }
            table.desk.wheel(-20.0, Mods::NONE, table.now);
        }
    }
    let shell = table.shell(0);
    assert_eq!(shell.lock().unwrap().selects, []);
    assert_eq!(shell.lock().unwrap().scrolled, []);
    assert_eq!(table.sent(0), "");
}

#[test]
fn a_paste_goes_into_the_field_that_is_typed_in() {
    let mut table = open("");
    table.choose(&Act::Tab(Tab::Saving));
    type_in(&mut table, "save_folder", "~/");
    table.world.state.lock().unwrap().clipboard = Some("my texts\n".to_owned());
    table.cmd('v');
    table.settle();
    table.press(Key::Return, "\r", Mods::NONE);
    assert_eq!(table.desk.config().save_folder, "~/my texts");
    assert_eq!(table.sent(0), "");
}

#[test]
fn escape_leaves_the_field_and_then_the_panel_and_comma_closes_it_too() {
    let mut table = open("");
    type_in(&mut table, "rain", "0.9");
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.desk.sheets().len(), 1);
    assert_ne!(table.desk.config().rain, 0.9);
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.desk.sheets().len(), 0);
    table.cmd(',');
    assert_eq!(table.desk.sheets().len(), 1);
    table.cmd(',');
    assert_eq!(table.desk.sheets().len(), 0);
    table.type_text("on");
    assert_eq!(table.sent(0), "on");
}

#[test]
fn a_click_elsewhere_in_it_takes_what_was_typed() {
    let mut table = open("");
    type_in(&mut table, "rain", "0.9");
    table.choose(&Act::Edit("glow"));
    assert_eq!(table.desk.config().rain, 0.9);
}

#[test]
fn a_font_this_mac_does_not_have_is_refused() {
    let mut table = open("");
    table.choose(&Act::Tab(Tab::Text));
    type_in(&mut table, "font", "Comic Sans");
    table.press(Key::Return, "\r", Mods::NONE);
    assert!(texts(&table).concat().contains("a font this Mac has"));
    assert_eq!(table.desk.config().font, "Menlo");
}

#[test]
fn the_settings_file_is_opened_by_its_button() {
    let mut table = open("");
    table.choose(&Act::Command(Command::OpenSettings));
    table.settle();
    assert_eq!(table.world.calls("open_settings"), 1);
}

#[test]
fn the_smallest_window_and_the_largest_letters_leave_everything_in_reach() {
    let mut table = Table::new("font_size = 72");
    table.desk.resized([240.0, 120.0], 1.0, table.now);
    table.turn();
    table.cmd(',');
    let end = table.desk.sheets()[0].place;
    assert_eq!(end, [0.0, 28.0, 240.0, 92.0]);
    // The bar that shows where it is scrolled to keeps clear of the round corners, at its head and at its foot.
    let bar = |table: &Table| {
        let pieces = table.desk.sheets()[0].pieces.clone();
        let last = pieces.last().unwrap();
        assert!(matches!(last.shows, Shows::Fill(_, 150)));
        (last.place[1], last.place[1] + last.place[3])
    };
    assert_eq!(bar(&table).0, 36.0);
    table.press(Key::End, "", Mods::NONE);
    assert!((bar(&table).1 - 112.0).abs() < 0.01, "{:?}", bar(&table));
    table.choose(&Act::Command(Command::OpenSettings));
    table.settle();
    assert_eq!(table.world.calls("open_settings"), 1);
    table.press(Key::Home, "", Mods::NONE);
    table.choose(&Act::Tab(Tab::Look));
}

#[test]
fn what_a_field_shows_can_be_typed_back() {
    for about in Config::about() {
        let value = read(&entry(&Config::default(), about.name).value).unwrap();
        assert_eq!(
            typed(&about.control, &field(&about.control, &value)),
            value,
            "{}",
            about.name
        );
        assert_eq!(Config::refusal(about.name, &value), None, "{}", about.name);
    }
}

#[test]
fn open_it_asks_for_no_frame_of_its_own() {
    let mut table = open("rain = 0.0\nmonster_moves = false\nidle_rain_secs = 0");
    table.pass(SECOND * 120);
    let frames = table.frames();
    table.pass(SECOND * 60);
    assert_eq!(table.frames(), frames);
}

#[test]
fn a_palette_has_the_name_of_the_menu_and_a_click_writes_that_of_the_file() {
    let mut table = open("");
    let named = [
        ("Draken", "draken"),
        ("Solarized Dark", "solarized_dark"),
        ("Solarized Light", "solarized_light"),
        ("Dracula", "dracula"),
        ("Nord", "nord"),
        ("Gruvbox Dark", "gruvbox_dark"),
        ("One Dark", "one_dark"),
        ("Tokyo Night", "tokyo_night"),
        ("Monokai", "monokai"),
    ];
    table.press(Key::End, "", Mods::NONE);
    for (seen, own) in named {
        table.choose(&Act::Set("palette", own.into()));
        assert_eq!(in_force(&table, "palette"), format!("{own:?}"), "{seen}");
        let sheet = &table.desk.sheets()[0];
        let button = sheet
            .pieces
            .iter()
            .find(|one| one.act == Some(Act::Set("palette", own.into())));
        let [left, top, wide, high] = button.unwrap().place;
        let inside = sheet.pieces.iter().filter(|one| {
            let [x, y, ..] = one.place;
            x >= left && x < left + wide && y >= top && y < top + high
        });
        let mut says = Vec::new();
        for one in inside {
            if let Shows::Text(text, _) = &one.shows {
                says.push(text.as_str());
            }
        }
        assert_eq!(says, [seen]);
    }
    assert!(!texts(&table).concat().contains("solarized_"));
}
