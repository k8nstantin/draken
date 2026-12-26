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
    table.desk.dropped(Path::new(path), None, table.now);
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
    table.desk.dropped(broken, None, table.now);
    assert_eq!(table.sent(0), "");
    said(&table, "not text");
}

/// Drops at a place of the window and answers what the two splits got and which one is selected after it.
fn drop_at(table: &mut Table, at: Option<[f32; 2]>) -> (String, String, u8) {
    table.desk.dropped(Path::new("/tmp/a.png"), at, table.now);
    table.turn();
    (table.sent(0), table.sent(1), table.desk.current().unwrap())
}

#[test]
fn the_split_under_the_mouse_gets_it_and_is_selected() {
    let path = || "/tmp/a.png ".to_owned();
    let mut table = Table::new("");
    table.split();
    let [wide, high] = table.desk.layout().window;
    let (left, right) = ([wide * 0.25, high * 0.5], [wide * 0.75, high * 0.5]);
    assert_eq!(table.desk.current().unwrap(), 2);
    assert_eq!(drop_at(&mut table, Some(left)), (path(), String::new(), 1));
    assert_eq!(drop_at(&mut table, Some(right)), (String::new(), path(), 2));
    let on_none = [
        None,
        Some([wide * 0.75, 12.0]), // its bar
    ];
    for at in on_none {
        assert_eq!(
            drop_at(&mut table, at),
            (String::new(), path(), 2),
            "{at:?}"
        );
    }
    let on_the_bar_of_the_left = Some([wide * 0.25, 12.0]);
    let wanted = (path(), String::new(), 1);
    assert_eq!(drop_at(&mut table, on_the_bar_of_the_left), wanted);
    table.cmd('2');
    table.cmd('w');
    assert_eq!(table.desk.sheets().len(), 1, "the question");
    let nothing = (String::new(), String::new(), 2);
    assert_eq!(drop_at(&mut table, Some(left)), nothing);
    table.press(Key::Escape, "", Mods::NONE);
    table.ends(0, Some(2));
    assert_eq!(drop_at(&mut table, Some(left)).2, 1);
    said(&table, "has ended");
}

#[test]
fn one_message_counts_the_refused_files_of_a_drop() {
    let mut table = Table::new("");
    for path in ["/tmp/a\nb", "/tmp/c.png", "/tmp/d\te"] {
        table.desk.dropped(Path::new(path), None, table.now);
    }
    said(&table, "2 files are not pasted");
    table.turn();
    assert_eq!(table.sent(0), "/tmp/c.png ");
    drop_on(&mut table, "/tmp/a\nb");
    said(&table, "A file is not pasted");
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
    table.split();
    table.cmd(',');
    drop_on(&mut table, "/tmp/a.png");
    said(&table, "settings are open");
    assert_eq!(drop_at(&mut table, Some([400.0, 1_500.0])).2, 2);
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
    assert_eq!(table.sent(1), "x");
    drop_on(&mut table, "/tmp/a.png");
    said(&table, "question is open");
    assert_eq!((table.sent(0), table.sent(1)), Default::default());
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
    world.edit("");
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
