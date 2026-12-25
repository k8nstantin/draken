//! Several terminals in one window.

use std::time::Duration;

use draken::keys::{Key, Mods};
use draken::mouse::Button;

use super::support::table::Table;
use super::support::world::Goes;

const SECOND: Duration = Duration::from_secs(1); // constant: longer than a dissolve settles
const BOTH: Mods = Mods::CMD.with(Mods::OPTION);

fn three() -> Table {
    let mut table = Table::new("stack_max = 8");
    table.cmd('t');
    table.cmd('t');
    table.settle();
    table
}

#[test]
fn keys_reach_the_front_one_only_and_the_others_run_on() {
    let mut table = three();
    assert_eq!(table.desk.order(), [3, 2, 1]);
    table.type_text("c");
    table.cmd('1');
    table.type_text("a");
    assert_eq!(
        (table.sent(0), table.sent(1), table.sent(2)),
        ("a".into(), String::new(), "c".into())
    );
    table.show(1, &["still running"]);
    table.turn();
    table.pass(SECOND / 10);
    let screen = &table.desk.terminal(2).unwrap().screen;
    assert_eq!(screen.cells[0].char, 's');
}

#[test]
fn a_new_one_looks_like_the_one_it_is_opened_from() {
    let mut table = Table::new("");
    table.cmd('l');
    table.cmd('m');
    table.cmd('=');
    table.cmd('t');
    let of = |table: &Table, number| {
        let terminal = table.desk.terminal(number).unwrap();
        (terminal.look, terminal.print)
    };
    assert_eq!(of(&table, 2), of(&table, 1));
    table.cmd('l');
    let looks = [1, 2].map(|number| of(&table, number).0.letters.code());
    assert_eq!(
        looks,
        ["#00ff41", "#ffb000"],
        "from then on each has its own"
    );
    table.cmd('=');
    let points = [1, 2].map(|number| of(&table, number).1.points);
    assert_eq!(points, [16.0, 17.0], "but each its own letters");
}

#[test]
fn numbers_are_kept_and_used_again_and_a_ninth_terminal_opens() {
    let mut table = three();
    table.cmd('2');
    table.cmd('w');
    table.settle();
    assert_eq!(table.desk.order(), [3, 1]);
    assert!(table.shell(1).lock().unwrap().hung_up);
    table.cmd('t');
    assert_eq!(table.desk.order(), [2, 3, 1]);
    for _ in 0..6 {
        table.cmd('t');
    }
    table.settle();
    // stack_max is about a terminal with its splits, not about how many terminals there are.
    assert_eq!(table.desk.order().len(), 9);
    assert_eq!(table.world.calls("start_shell"), 10);
}

#[test]
fn a_dissolve_let_go_early_springs_back_and_late_completes() {
    for (share, order) in [(0.49, [3, 2, 1]), (0.51, [2, 1, 3])] {
        for way in [1.0, -1.0] {
            let mut table = three();
            for _ in 0..10 {
                table.desk.wheel(way * share * 40.0, BOTH, table.now);
                table.pass(SECOND / 100);
            }
            assert_eq!(table.desk.order(), [3, 2, 1], "not before it is let go");
            table.desk.let_go(table.now);
            table.pass(SECOND);
            assert_eq!(table.desk.order(), order, "{share} {way}");
        }
    }
}

#[test]
fn the_push_that_is_left_in_the_wheel_does_not_dissolve_the_next() {
    let mut table = three();
    table.desk.wheel(300.0, BOTH, table.now);
    table.desk.let_go(table.now);
    for _ in 0..100 {
        table.desk.wheel(30.0, BOTH, table.now);
        table.pass(SECOND / 60);
    }
    assert_eq!(table.desk.order(), [2, 1, 3]);
}

#[test]
fn a_key_dissolves_too_and_the_last_one_alone_cannot() {
    let mut table = three();
    table.press(Key::Down, "", BOTH);
    table.pass(SECOND);
    assert_eq!(table.desk.order(), [2, 1, 3]);
    let mut table = Table::new("");
    table.press(Key::Down, "", BOTH);
    table.pass(SECOND);
    assert_eq!(table.desk.order(), [1]);
}

#[test]
fn a_click_on_a_small_monster_brings_its_terminal() {
    let mut table = three();
    // Three monsters of 36 points, from the buttons of the Mac.
    table
        .desk
        .mouse_moved([82.0 + 18.0, 14.0], Mods::NONE, table.now);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    assert_eq!(table.desk.order(), [1, 3, 2]);
}

#[test]
fn one_that_cannot_start_leaves_the_others_alone() {
    let mut table = Table::new("");
    table.world.goes("start_shell", Goes::Wrong);
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.order(), [2, 1]);
    table.type_text("x");
    table.cmd('1');
    table.type_text("y");
    assert_eq!(table.sent(0), "y");
    table.world.goes("start_shell", Goes::Well);
    table.cmd('2');
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    table.type_text("z");
    assert_eq!(table.sent(1), "z", "Return started it after all");
}
