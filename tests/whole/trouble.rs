//! Calls that fail, calls that never answer, and programs that end or do not.

use std::time::Duration;

use draken::commands::Command;
use draken::desk::{Order, SaveFirst};
use draken::keys::{Key, Mods};
use draken::outside::ShellEvent;
use draken::sheet::Act;

use super::support::table::Table;
use super::support::world::Goes;

const SECOND: Duration = Duration::from_secs(1); // constant: the unit of the limits

/// What makes the desk use a call, and which one that is.
type Use = (&'static str, fn(&mut Table));

const USES: [Use; 5] = [
    ("open_settings", |table| {
        table.cmd(',');
        // The button for it is at the end of every tab.
        table.press(Key::End, "", Mods::NONE);
        table.choose(&Act::Command(Command::OpenSettings));
        table.cmd(',');
    }),
    ("write_look", |table| {
        table.cmd('l');
        table.pass(SECOND);
    }),
    ("read_clipboard", |table| table.cmd('v')),
    ("write_clipboard", |table| {
        table.shell(0).lock().unwrap().selected = Some("text".to_owned());
        table.cmd('c');
    }),
    ("start_shell", |table| table.cmd('t')),
];

#[test]
fn a_call_that_fails_is_said_and_everything_goes_on() {
    for (call, use_it) in USES {
        let mut table = Table::new("");
        table.world.goes(call, Goes::Wrong);
        use_it(&mut table);
        table.settle();
        let ended = table.desk.terminal(2).is_some();
        assert!(
            ended
                || table
                    .notice()
                    .is_some_and(|text| text.contains("the test says no")),
            "{call}: {:?}",
            table.notice()
        );
        let frames = table.frames();
        table.pass(SECOND);
        assert!(table.frames() > frames + 20, "{call}");
        table.cmd('1');
        table.type_text("on");
        assert_eq!(table.sent(0), "on", "{call}");
    }
}

#[test]
fn a_call_that_never_answers_is_said_in_time_and_everything_goes_on() {
    for (call, use_it) in USES {
        let mut table = Table::new("");
        table.world.goes(call, Goes::Nowhere);
        let before = table.world.calls(call);
        use_it(&mut table);
        table.pass(SECOND * 4);
        let said = table.notice().unwrap_or_default();
        assert!(said.contains("did not answer in time"), "{call}: {said}");
        table.cmd('1');
        table.type_text("on");
        assert_eq!(table.sent(0), "on", "{call}");
        use_it(&mut table);
        table.pass(SECOND);
        assert_eq!(
            table.world.calls(call),
            before + 1,
            "{call}: it gets no more work"
        );
        table.world.goes(call, Goes::Well);
        table.settle();
        table.pass(SECOND * 4);
        let calls = table.world.calls(call);
        table.cmd('1');
        use_it(&mut table);
        table.settle();
        assert!(table.world.calls(call) > calls, "{call}: it works again");
    }
}

#[test]
fn a_paste_that_comes_too_late_is_not_pasted() {
    let mut table = Table::new("");
    table.world.state.lock().unwrap().clipboard = Some("late".to_owned());
    table.world.goes("read_clipboard", Goes::Nowhere);
    table.cmd('v');
    table.pass(SECOND * 4);
    table.world.goes("read_clipboard", Goes::Well);
    table.settle();
    assert_eq!(table.sent(0), "");
}

#[test]
fn a_shell_that_ends_well_closes_its_terminal_and_the_last_one_draken() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table
        .shell(1)
        .lock()
        .unwrap()
        .events
        .push_back(ShellEvent::Ended(Some(0)));
    table.settle();
    assert_eq!(table.desk.order(), [1]);
    assert!(!table.orders.contains(&Order::Exit));
    table
        .shell(0)
        .lock()
        .unwrap()
        .events
        .push_back(ShellEvent::Ended(Some(0)));
    table.settle();
    assert!(table.orders.contains(&Order::Exit));
}

#[test]
fn a_shell_that_ends_badly_leaves_its_screen_and_return_starts_another() {
    for (code, said) in [
        (Some(3), "It ended with 3"),
        (None, "It was ended by a signal"),
    ] {
        let mut table = Table::new("");
        table.show(0, &["last words"]);
        table
            .shell(0)
            .lock()
            .unwrap()
            .events
            .push_back(ShellEvent::Ended(code));
        table.settle();
        assert_eq!(table.desk.terminal(1).unwrap().screen.cells[0].char, 'l');
        let life = &table.desk.terminal(1).unwrap().life;
        assert!(matches!(life, draken::terminal::Life::Ended { how, .. } if how.starts_with(said)));
        table.type_text("x");
        assert_eq!(table.world.calls("start_shell"), 1, "only Return starts it");
        table.press(Key::Return, "\r", Mods::NONE);
        table.settle();
        table.type_text("ls");
        assert_eq!(
            (table.sent(0), table.sent(1)),
            (String::new(), "ls".to_owned())
        );
        let tokens: Vec<_> = (0..2)
            .map(|index| {
                table
                    .shell(index)
                    .lock()
                    .unwrap()
                    .order
                    .clone()
                    .unwrap()
                    .token
            })
            .collect();
        assert_ne!(tokens[0], tokens[1]);
    }
}

#[test]
fn a_program_that_ignores_the_hang_up_does_not_keep_draken() {
    let mut table = Table::new("");
    table.shell(0).lock().unwrap().ignores_hang_up = true;
    table.desk.close_all(SaveFirst::No, table.now);
    table.pass(SECOND);
    assert!(!table.orders.contains(&Order::Exit), "it gets its time");
    table.pass(SECOND + SECOND / 10);
    assert!(table.orders.contains(&Order::Exit));
}

#[test]
fn what_the_keys_changed_is_written_before_the_end() {
    let mut table = Table::new("");
    table.cmd('l');
    table.desk.close_all(SaveFirst::No, table.now);
    table.settle();
    assert_eq!(table.world.calls("write_look"), 1);
    assert!(table.orders.contains(&Order::Exit));
}

#[test]
fn a_terminal_closed_while_its_shell_starts_leaves_nothing_behind() {
    let mut table = Table::new("");
    table.world.goes("start_shell", Goes::Nowhere);
    table.cmd('t');
    table.cmd('w');
    assert_eq!(table.desk.order(), [1]);
    table.world.goes("start_shell", Goes::Well);
    table.wait_for(|table| table.world.state.lock().unwrap().shells.len() == 2);
    table.settle();
    assert!(table.shell(1).lock().unwrap().hung_up);
}
