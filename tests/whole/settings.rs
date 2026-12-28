//! The settings: at the start, while running, and what the keys change of them.

use std::sync::Arc;
use std::time::Duration;

use draken::config::Effects;
use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::sheet::Act;

use super::support::table::Table;
use super::support::world::{Goes, World};

const SECOND: Duration = Duration::from_secs(1); // constant: the settings check of the fallbacks
const LONG: Duration = Duration::from_secs(4); // constant: longer than any notice stays

#[test]
fn the_file_and_what_the_keys_changed_hold_from_the_start() {
    let world = World::default();
    world.edit("rain = 0.25\neffects = \"clean\"\nstack_max = 2");
    world.state.lock().unwrap().look = Some("effects = \"full\"".to_owned());
    let mut table = Table::in_world(Arc::new(world));
    table.open();
    table.settle();
    let config = table.desk.config();
    assert_eq!(
        (config.rain, config.effects, config.stack_max),
        (0.25, Effects::Full, 2)
    );
    assert_eq!(table.notice(), None);
}

#[test]
fn no_shell_starts_before_the_settings_are_known() {
    let world = Arc::new(World::default());
    world.edit("shell = \"/bin/special\"");
    world.goes("read_settings", Goes::Nowhere);
    let mut table = Table::in_world(Arc::clone(&world));
    table.give_window();
    for _ in 0..20 {
        table.turn();
    }
    assert_eq!(world.calls("start_shell"), 0);
    world.goes("read_settings", Goes::Well);
    table.wait_for(|table| table.world.calls("start_shell") > 0);
    table.settle();
    assert_eq!(
        table
            .shell(0)
            .lock()
            .unwrap()
            .order
            .as_ref()
            .unwrap()
            .program,
        "/bin/special"
    );
}

#[test]
fn a_change_of_the_file_takes_effect_while_running() {
    let mut table = Table::new("letters = \"#00ff41\"");
    table.world.edit(
        "letters = \"#ff0000\"\nrain = 0.0\nglass_blur = true\nfont_size = 30\nedge_points = 0.0",
    );
    table.pass(SECOND);
    table.settle();
    assert_eq!(table.desk.config().rain, 0.0);
    assert_eq!(
        table.desk.terminal(1).unwrap().look.letters.code(),
        "#ff0000"
    );
    assert!(table.orders.contains(&Order::Blur(true)));
    let size = table.shell(0).lock().unwrap().size.unwrap();
    assert_eq!(
        (size.columns, size.rows, size.cell),
        (40, 12, [20, 40]),
        "larger letters are fewer"
    );
}

#[test]
fn a_file_of_before_that_names_what_went_with_the_monsters_is_read_without_a_word() {
    let world = World::default();
    world.edit(
        "monster = \"fang\"\nstack_monsters = [\"slime\", \"skull\"]\n\
         monster_changes = \"every command\"\nrain = 0.25",
    );
    let look = "monster = \"dragon\"\nmonster_changes = \"never\"\neffects = \"full\"";
    world.state.lock().unwrap().look = Some(look.to_owned());
    let mut table = Table::in_world(Arc::new(world));
    table.open();
    table.settle();
    assert_eq!(
        table.notice(),
        None,
        "nothing is refused and nothing is said"
    );
    let config = table.desk.config();
    assert_eq!((config.rain, config.effects), (0.25, Effects::Full));
    // What is remembered from now on has none of the three.
    table.cmd('l');
    table.pass(SECOND);
    table.settle();
    let kept = table.world.state.lock().unwrap().look.clone().unwrap();
    assert!(!kept.contains("monster"), "{kept}");
    assert!(kept.contains("effects = \"full\""), "{kept}");
}

#[test]
fn an_unknown_name_beside_those_that_went_is_still_named() {
    let mut table = Table::new("monster = \"fang\"\nmonstre = 1\nrain = 0.25");
    let said = table.notice().unwrap();
    assert!(said.contains("monstre"), "{said}");
    assert!(!said.contains("monster"), "{said}");
    assert_eq!(table.desk.config().rain, 0.25);
    table.pass(LONG);
    assert_eq!(table.notice(), None);
}

#[test]
fn cmd_m_is_no_key_any_more_and_reaches_no_program() {
    let mut table = Table::new("");
    table.type_text("x");
    assert_eq!(table.sent(0), "x");
    let before = table.desk.terminal(1).unwrap().look;
    table.press(Key::Char('m'), "m", Mods::CMD);
    table.pass(SECOND);
    table.settle();
    assert_eq!(table.sent(0), "", "the program hears nothing of it");
    assert_eq!(table.desk.terminal(1).unwrap().look, before);
    assert_eq!(table.world.calls("write_look"), 0);
    assert_eq!(table.notice(), None);
    assert_eq!(table.desk.order(), [1], "it stays where it is");
}

#[test]
fn what_needs_a_restart_says_so_and_waits() {
    let mut table = Table::new("");
    table.world.edit("stack_max = 3");
    table.pass(SECOND);
    table.settle();
    assert_eq!(
        table.notice().as_deref(),
        Some("With the next start: stack_max")
    );
    assert_eq!(table.desk.config().stack_max, 32);
}

#[test]
fn a_wrong_value_is_said_once_and_the_rest_holds() {
    let mut table = Table::new("rain = 7\ncolour = \"red\"\nfont_size = 20");
    let said = table.notice().unwrap();
    assert!(said.contains("rain") && said.contains("colour"), "{said}");
    assert_eq!(
        (table.desk.config().rain, table.desk.config().font_size),
        (0.45, 20.0)
    );
    table.pass(LONG);
    assert_eq!(table.notice(), None);
    table.pass(LONG);
    assert_eq!(table.notice(), None, "it is said once");
}

#[test]
fn whatever_happens_to_the_file_the_last_good_settings_stay() {
    let large = format!("# {}", "x".repeat(70_000));
    for (what, text, said) in [
        (
            "not TOML",
            "rain = = 1",
            "config.toml is not TOML at line 1",
        ),
        ("too large", &large, "over 65536 bytes"),
    ] {
        let mut table = Table::new("rain = 0.25");
        table.world.edit(text);
        table.pass(SECOND);
        table.settle();
        assert!(
            table.notice().unwrap().contains(said),
            "{what}: {:?}",
            table.notice()
        );
        assert_eq!(table.desk.config().rain, 0.25, "{what}");
        table.world.edit("rain = 0.5");
        table.pass(LONG);
        table.settle();
        assert_eq!(table.desk.config().rain, 0.5, "{what}: good again");
    }
}

#[test]
fn a_disk_that_fails_or_never_answers_leaves_the_fallbacks_and_a_window() {
    for how in [Goes::Wrong, Goes::Nowhere] {
        let world = Arc::new(World::default());
        world.goes("read_settings", how);
        world.edit("rain = 0.25");
        let mut table = Table::in_world(Arc::clone(&world));
        if how == Goes::Nowhere {
            table.pass(LONG);
        }
        table.wait_for(|table| {
            table
                .orders
                .iter()
                .any(|order| matches!(order, Order::Open(_)))
        });
        assert_eq!(table.desk.config().rain, 0.45, "{how:?}");
        assert!(table.notice().is_some(), "{how:?}");
        world.goes("read_settings", Goes::Well);
    }
}

#[test]
fn letters_that_were_left_invisible_can_be_seen_at_the_start() {
    let table = Table::new("letters_opacity = 0.0\nbackground_opacity = 0.0");
    let look = table.desk.terminal(1).unwrap().look;
    assert!((look.letters_level.target() - 0.3).abs() < 1e-6);
    assert!(look.background_level.target().abs() < 1e-6);
}

#[test]
fn what_the_keys_change_is_written_once_and_cmd_0_forgets_it() {
    let mut table = Table::new("rain = 0.25");
    for key in ['g', 'l', 'r', '=', 'e'] {
        table.cmd(key);
    }
    assert_eq!(table.world.calls("write_look"), 0, "not with every key");
    table.pass(SECOND);
    table.settle();
    assert_eq!(table.world.calls("write_look"), 1);
    let look = table.world.state.lock().unwrap().look.clone().unwrap();
    for line in [
        "background_opacity = 1.0",
        "letters = \"#00ff41\"",
        "rain = 0.0",
        "font_size = 16.0",
        "effects = \"full\"",
    ] {
        assert!(look.contains(line), "{line} is not in {look}");
    }
    table.cmd('0');
    table.pass(SECOND);
    table.settle();
    let config = table.desk.config();
    assert_eq!(
        (config.rain, config.font_size, config.effects),
        (0.25, 15.0, Effects::Glow)
    );
    assert_eq!(
        table.desk.terminal(1).unwrap().look.letters.code(),
        "#4fd8ff"
    );
    let look = table.world.state.lock().unwrap().look.clone().unwrap();
    assert!(!look.contains('='), "{look}");
}

#[test]
fn only_the_look_of_the_first_terminal_is_remembered_by_keys_and_that_of_any_by_the_panel() {
    let mut table = Table::new("");
    table.split();
    let kept = |table: &mut Table| {
        table.pass(SECOND);
        table.settle();
        table.world.state.lock().unwrap().look.clone()
    };
    for key in ['g', 'l', 'm', ']'] {
        table.cmd(key);
    }
    assert_eq!(kept(&mut table), None, "that was the second one");
    table.cmd('1');
    table.cmd('l');
    let look = kept(&mut table).unwrap();
    assert!(look.contains("letters = \"#00ff41\""), "{look}");
    table.cmd('2');
    table.cmd(',');
    table.choose(&Act::Set("letters", "#ffb000".into()));
    let look = kept(&mut table).unwrap();
    assert!(look.contains("letters = \"#ffb000\""), "{look}");
    let letters = [1, 2].map(|number| table.desk.terminal(number).unwrap().look.letters.code());
    assert_eq!(letters, ["#00ff41", "#ffb000"]);
    // Cmd 0 gives the selected one the look of the settings file, and forgets what is remembered.
    table.cmd(',');
    table.cmd('0');
    let letters = [1, 2].map(|number| table.desk.terminal(number).unwrap().look.letters.code());
    assert_eq!(letters, ["#00ff41", "#4fd8ff"]);
    assert!(!kept(&mut table).unwrap().contains('='));
}

#[test]
fn a_program_is_told_the_colours_of_its_own_split() {
    let mut table = Table::new("");
    table.split();
    let told = |table: &Table| {
        [0, 1].map(|index| {
            let told = table.shell(index).lock().unwrap().told.unwrap();
            [told.letters, told.background].map(|colour| colour.code())
        })
    };
    let start = ["#4fd8ff", "#000000"].map(str::to_owned);
    assert_eq!(told(&table), [start.clone(), start.clone()]);
    table.cmd('l');
    table.press(Key::Char('l'), "L", Mods::CMD.with(Mods::SHIFT));
    let other = ["#00ff41", "#001a08"].map(str::to_owned);
    assert_eq!(told(&table), [start.clone(), other]);
    table.cmd(',');
    table.choose(&Act::Set("letters", "#ffb000".into()));
    let amber = ["#ffb000", "#001a08"].map(str::to_owned);
    assert_eq!(told(&table), [start, amber]);
}

#[test]
fn rain_comes_back_as_it_was_and_the_next_font_is_named() {
    let mut table = Table::new("rain = 0.25");
    table.cmd('r');
    table.cmd('r');
    assert_eq!(table.desk.config().rain, 0.25);
    table.press(
        draken::keys::Key::Char('f'),
        "F",
        Mods::CMD.with(Mods::SHIFT),
    );
    assert_eq!(
        (table.desk.config().font.as_str(), table.notice().as_deref()),
        ("Monaco", Some("Monaco"))
    );
}

#[test]
fn a_font_that_is_not_there_is_refused() {
    let mut table = Table::new("");
    table.world.edit("font = \"Comic Sans\"");
    table.pass(SECOND);
    table.settle();
    assert!(table.notice().unwrap().contains("Comic Sans"));
    assert_eq!(table.desk.config().font, "Menlo");
    let table = Table::new("font = \"monaco\"");
    assert_eq!(table.desk.config().font, "Monaco", "capitals do not matter");
}
