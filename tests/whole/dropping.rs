//! Files and folders dropped on the window.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::pace::Seen;
use draken::paste::shell_word;
use draken::sheet::Act;

use super::support::table::Table;
use super::support::world::{Goes, World};

fn drop_on(table: &mut Table, path: &str) {
    table.desk.dropped(Path::new(path), table.now);
    table.turn();
}

fn said(table: &Table, part: &str) {
    let notice = table.notice().unwrap_or_default();
    assert!(notice.contains(part), "{notice:?} says nothing of {part:?}");
}

#[test]
fn a_dropped_file_or_folder_is_pasted_as_one_word_and_not_sent_off() {
    let mut table = Table::new("");
    assert!(!table.desk.terminal(1).unwrap().used);
    drop_on(&mut table, "/tmp/my cat.png");
    assert_eq!(table.sent(0), r"/tmp/my\ cat.png ");
    assert!(table.desk.terminal(1).unwrap().used);
    drop_on(&mut table, "/tmp/shop");
    assert_eq!(table.sent(0), "/tmp/shop ");
    table.shell(0).lock().unwrap().screen.modes.wrapped_paste = true;
    table.show(0, &[">"]);
    drop_on(&mut table, "/tmp/a.pdf");
    assert_eq!(table.sent(0), "\u{1b}[200~/tmp/a.pdf \u{1b}[201~");
    assert_eq!(table.notice(), None);
}

#[test]
fn a_path_above_the_limit_of_a_paste_is_not_pasted_at_all() {
    let mut table = Table::new("paste_max_bytes = 1024");
    drop_on(&mut table, &format!("/{}", "x".repeat(1_022)));
    assert_eq!(table.sent(0).len(), 1_024);
    table.show(0, &[">"]);
    drop_on(&mut table, &format!("/{}", "x".repeat(1_023)));
    assert_eq!(table.sent(0), "");
    said(&table, "1025");
}

#[test]
fn several_files_come_in_order_and_one_that_is_refused_stops_none() {
    let mut table = Table::new("");
    for path in ["/tmp/a.png", "/tmp/b\nrm -rf", "/tmp/c.png"] {
        drop_on(&mut table, path);
    }
    assert_eq!(table.sent(0), "/tmp/a.png /tmp/c.png ");
    said(&table, "line break");
    let broken = Path::new(OsStr::from_bytes(b"/tmp/\xff"));
    table.desk.dropped(broken, table.now);
    assert_eq!(table.sent(0), "");
    said(&table, "not text");
}

#[test]
fn the_selected_split_gets_it() {
    let mut table = Table::new("");
    table.split();
    drop_on(&mut table, "/tmp/a.png");
    assert_eq!(
        (table.sent(0), table.sent(1)),
        (String::new(), "/tmp/a.png ".to_owned())
    );
}

#[test]
fn the_window_comes_to_the_front_also_for_a_file_that_is_refused() {
    let fronts = |table: &Table| {
        let orders = table.orders.iter();
        orders.filter(|order| **order == Order::Front).count()
    };
    for path in ["/tmp/a.png", "/tmp/a\nb"] {
        let mut table = Table::new("");
        drop_on(&mut table, path);
        assert_eq!(fronts(&table), 0, "it is there");
        table.desk.seen(Seen::Behind, table.now);
        drop_on(&mut table, path);
        assert_eq!(fronts(&table), 1, "{path:?}");
    }
}

#[test]
fn nothing_is_pasted_under_a_question_or_the_settings() {
    let mut table = Table::new("");
    // High enough for the whole tab.
    table.desk.resized([1_624.0, 3_000.0], 1.0, table.now);
    table.turn();
    table.cmd(',');
    drop_on(&mut table, "/tmp/a.png");
    said(&table, "settings are open");
    table.choose(&Act::Edit("rain"));
    let before = format!("{:?}", table.desk.sheets());
    drop_on(&mut table, "/tmp/a.png");
    assert_eq!(format!("{:?}", table.desk.sheets()), before);
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    assert_eq!(table.desk.sheets().len(), 0);
    table.type_text("x");
    table.cmd('w');
    assert_eq!(table.desk.sheets().len(), 1, "the question");
    assert_eq!(table.sent(0), "x");
    drop_on(&mut table, "/tmp/a.png");
    said(&table, "question is open");
    assert_eq!(table.sent(0), "");
    assert_eq!(table.desk.sheets().len(), 1);
}

#[test]
fn an_open_menu_closes_and_the_path_is_pasted() {
    let mut table = Table::new("");
    table.right_click([400.0, 300.0]);
    assert_eq!(table.desk.sheets().len(), 1);
    drop_on(&mut table, "/tmp/a.png");
    assert_eq!(table.desk.sheets().len(), 0);
    assert_eq!(table.sent(0), "/tmp/a.png ");
}

#[test]
fn a_drop_ends_the_idle_rain_and_is_pasted() {
    let mut table = Table::new("idle_rain_secs = 60");
    table.pass(Duration::from_secs(61)); // constant: past idle_rain_secs
    drop_on(&mut table, "/tmp/a.png");
    assert_eq!(table.sent(0), "/tmp/a.png ");
    table.type_text("x");
    assert_eq!(table.sent(0), "x", "the rain has ended");
}

#[test]
fn a_terminal_without_a_running_program_says_so() {
    let mut table = Table::new("");
    table.ends(0, Some(2));
    drop_on(&mut table, "/tmp/a.png");
    assert_eq!(table.sent(0), "");
    said(&table, "has ended");

    let world = Arc::new(World::default());
    world.goes("start_shell", Goes::Nowhere);
    let mut table = Table::in_world(Arc::clone(&world));
    table.open();
    table.wait_for(|_| world.calls("start_shell") == 1);
    drop_on(&mut table, "/tmp/a.png");
    said(&table, "not started");
    world.goes("start_shell", Goes::Well);
}

#[test]
fn a_real_shell_reads_the_word_as_the_path_it_was() {
    let signs: String = (' '..='~').filter(|char| *char != '/').collect();
    let path = format!("/tmp/{signs} Grüße\u{a0}猫");
    let word = shell_word(Path::new(&path)).unwrap();
    let read = Command::new("/bin/zsh") // constant: the shell of the Mac
        .args(["-f", "-c", &format!("print -rN -- {word} end")])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(read.stdout).unwrap(),
        format!("{path}\0end\0")
    );
}
