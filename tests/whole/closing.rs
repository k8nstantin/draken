//! Saving the text, and the question before a terminal or the window closes.

use std::time::Duration;

use draken::desk::{Order, SaveFirst};
use draken::keys::{Key, Mods};
use uuid::Uuid;

use super::support::table::Table;
use super::support::world::{Goes, Saved};

const SECOND: Duration = Duration::from_secs(1); // constant: the unit of the limits
const ONE: &str = "Save the text before it closes?";

/// Two terminals the operator has typed into; the second one is in front.
fn two(settings: &str) -> Table {
    let mut table = Table::new(settings);
    table.type_text("a");
    table.cmd('t');
    table.settle();
    table.type_text("b");
    for (index, text) in ["first\n", "second\n"].into_iter().enumerate() {
        table.sent(index);
        text.clone_into(&mut table.shell(index).lock().unwrap().text);
    }
    table
}

fn saved(table: &Table) -> Vec<Saved> {
    table.world.state.lock().unwrap().saved.clone()
}

fn texts(table: &Table) -> Vec<String> {
    saved(table).into_iter().map(|one| one.text).collect()
}

#[test]
fn a_key_saves_the_text_with_the_folder_it_stands_in() {
    let mut table = two("save_folder = \"~/texts\"");
    table.says(1, "end:0");
    table.says(1, "at:/home/shop/");
    table.cmd('s');
    table.settle();
    let wanted = Saved {
        session: Uuid::from_u128(2),
        folder: "~/texts".to_owned(),
        stands_in: Some("/home/shop".to_owned()),
        text: "second\n".to_owned(),
    };
    assert_eq!(saved(&table), [wanted]);
    assert_eq!(table.notice().as_deref(), Some("Saved in the file 1"));
    assert_eq!(table.desk.order(), [2, 1], "it stays open");
}

/// The sessions of the texts that were saved, in the order of saving, as the world counts them.
fn sessions(table: &Table) -> Vec<u128> {
    let all = saved(table).into_iter();
    all.map(|one| one.session.as_u128()).collect()
}

/// The text of the terminal in front is saved.
fn save(table: &mut Table) {
    table.cmd('s');
    table.settle();
}

#[test]
fn every_terminal_is_a_session_of_its_own_and_stays_it_however_often_it_is_saved() {
    let mut table = two("");
    save(&mut table);
    table.cmd('d');
    table.settle();
    save(&mut table);
    save(&mut table);
    table.cmd('1');
    save(&mut table);
    assert_eq!(sessions(&table), [2, 3, 3, 1]);
}

#[test]
fn another_shell_in_the_same_terminal_is_the_same_session_and_another_terminal_is_not() {
    let mut table = two("");
    save(&mut table);
    table.ends(1, Some(3));
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(table.world.state.lock().unwrap().shells.len(), 3);
    save(&mut table);
    table.cmd('w');
    table.settle();
    assert_eq!(table.desk.order(), [1]);
    table.cmd('t');
    table.settle();
    assert_eq!(table.desk.order(), [2, 1], "it has the same number");
    save(&mut table);
    assert_eq!(sessions(&table), [2, 2, 3]);
}

#[test]
fn every_way_to_close_asks_and_every_answer_does_what_it_says() {
    /// A way to close the terminal in front.
    type Way = (&'static str, fn(&mut Table));
    let ways: [Way; 2] = [
        ("the key", |table| table.cmd('w')),
        ("the end of its program", |table| table.ends(1, Some(0))),
    ];
    for (what, close) in ways {
        for (key, saves, closes) in [
            (Key::Char('y'), true, true),
            (Key::Return, true, true),
            (Key::Char('n'), false, true),
            (Key::Escape, false, false),
        ] {
            let mut table = two("");
            close(&mut table);
            assert_eq!(table.desk.question().as_deref(), Some(ONE), "{what}");
            table.press(key.clone(), "", Mods::NONE);
            table.settle();
            assert_eq!(table.desk.question(), None, "{what} {key:?}");
            assert_eq!(!saved(&table).is_empty(), saves, "{what} {key:?}");
            assert_eq!(table.desk.terminal(2).is_none(), closes, "{what} {key:?}");
            assert_eq!(
                (table.sent(0), table.sent(1)),
                (String::new(), String::new())
            );
        }
    }
}

#[test]
fn no_other_key_answers_or_reaches_a_program() {
    let mut table = two("");
    table.cmd('w');
    for char in ' '..='~' {
        if !"yYnN".contains(char) {
            table.press(Key::Char(char), &char.to_string(), Mods::NONE);
        }
        table.press(Key::Char(char), "", Mods::CMD);
    }
    table.desk.text("ü", table.now);
    for key in [Key::Tab, Key::Backspace, Key::Up, Key::Down] {
        table.press(key, "", Mods::NONE);
    }
    table.press(Key::Return, "", Mods::CMD);
    assert_eq!(table.desk.question().as_deref(), Some(ONE));
    assert_eq!(
        (table.sent(0), table.sent(1)),
        (String::new(), String::new())
    );
    assert_eq!(table.world.state.lock().unwrap().shells.len(), 2);
}

#[test]
fn one_that_ends_behind_is_named_and_two_are_asked_one_after_the_other() {
    let mut table = two("");
    table.ends(0, Some(0));
    table.cmd('2');
    table.ends(1, Some(0));
    let other = "Save the text of terminal 1 before it closes?";
    assert_eq!(table.desk.question().as_deref(), Some(other));
    table.press(Key::Char('n'), "n", Mods::NONE);
    table.settle();
    assert_eq!(table.desk.question().as_deref(), Some(ONE));
    table.press(Key::Char('y'), "y", Mods::NONE);
    table.settle();
    assert_eq!(texts(&table), ["second\n"]);
    assert!(table.orders.contains(&Order::Exit), "it was the last one");
}

#[test]
fn kept_open_an_ended_program_can_still_be_saved_and_started_again() {
    let mut table = two("");
    table.ends(1, Some(0));
    table.press(Key::Escape, "", Mods::NONE);
    table.cmd('s');
    table.settle();
    assert_eq!(texts(&table), ["second\n"]);
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    table.type_text("again");
    assert_eq!(table.sent(2), "again");
    assert_eq!(table.desk.order(), [2, 1]);
}

#[test]
fn ending_asks_once_for_all_and_saves_what_was_used() {
    let mut table = two("");
    table.cmd('t');
    table.settle();
    table.cmd('q');
    assert!(table.orders.contains(&Order::Quit) && table.desk.worth_asking());
    table.desk.ask_about_all(table.now);
    let all = "Save the text of all terminals before they close?";
    assert_eq!(table.desk.question().as_deref(), Some(all));
    table.press(Key::Return, "\r", Mods::NONE);
    assert!(table.orders.contains(&Order::CloseAll(SaveFirst::Yes)));
    assert_eq!(
        table.desk.order().len(),
        3,
        "not before all windows are told"
    );
    table.desk.close_all(SaveFirst::Yes, table.now);
    table.settle();
    let mut texts = texts(&table);
    texts.sort();
    assert_eq!(texts, ["first\n", "second\n"], "the third was never used");
    assert!(table.orders.contains(&Order::Exit));
}

#[test]
fn the_red_button_closes_the_terminal_that_is_seen_and_then_the_one_behind_it() {
    let mut table = two("");
    table.desk.close_front(table.now);
    assert!(table.desk.question().is_some());
    table.press(Key::Char('N'), "N", Mods::SHIFT);
    table.settle();
    assert_eq!(table.desk.order(), [1]);
    assert!(!table.orders.contains(&Order::Exit));
    table.desk.close_front(table.now);
    table.press(Key::Char('N'), "N", Mods::SHIFT);
    table.settle();
    assert_eq!(texts(&table), Vec::<String>::new());
    assert!(table.orders.contains(&Order::Exit));
}

#[test]
fn nothing_is_asked_where_no_key_was_pressed_or_nobody_wants_it() {
    let mut table = Table::new("");
    table.cmd('t');
    table.settle();
    table.cmd('w');
    table.settle();
    assert_eq!(
        (table.desk.question(), table.desk.order()),
        (None, &[1][..])
    );
    assert!(!table.desk.worth_asking());
    let mut table = two("ask_save = false");
    table.cmd('w');
    table.settle();
    assert_eq!(
        (table.desk.question(), table.desk.order()),
        (None, &[1][..])
    );
    assert!(!table.desk.worth_asking());
}

#[test]
fn a_save_that_fails_or_hangs_leaves_the_terminal_open_and_calls_nothing_saved() {
    for (how, said) in [
        (Goes::Wrong, "The text is not saved"),
        (Goes::Nowhere, "did not answer in time"),
    ] {
        let mut table = two("save_timeout_secs = 10");
        table.world.goes("save", how);
        table.cmd('w');
        table.press(Key::Return, "\r", Mods::NONE);
        if how == Goes::Nowhere {
            table.pass(SECOND * 3);
            assert_eq!(table.desk.order(), [2, 1], "it waits");
            table.pass(SECOND * 8);
        } else {
            table.settle();
        }
        let notice = table.notice().unwrap();
        assert!(notice.contains(said), "{notice}");
        assert_eq!(table.desk.order(), [2, 1], "{how:?}");
        table.type_text("on");
        assert_eq!(table.sent(1), "on", "{how:?}");
        // When it comes after all, it is told, and nothing closes any more.
        table.world.goes("save", Goes::Well);
        table.settle();
        if how == Goes::Nowhere {
            assert_eq!(table.notice().as_deref(), Some("Saved in the file 1"));
        }
        assert_eq!(table.desk.order(), [2, 1], "{how:?}");
    }
}

#[test]
fn ending_stays_when_one_of_the_texts_is_not_saved() {
    let mut table = two("");
    table.world.goes("save", Goes::Wrong);
    table.desk.close_all(SaveFirst::Yes, table.now);
    table.settle();
    assert_eq!(table.desk.order(), [2, 1]);
    assert!(!table.orders.contains(&Order::Exit));
}
