//! The saved text: what the side list of See history says, the folder that a click opens, and the look that deletes
//! what is older than the time of the history.

use std::io;
use std::time::Duration;

use draken::cluster::Toward;
use draken::history::{Day, Pruned};
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::sheet::{Act, Side};
use draken::ttl::Ttl;

use super::called::{MIDDLE, call};
use super::logging::Book;
use super::sidelists::{heads, is_open, lit, menu, shown};
use super::support::several::Several;
use super::support::table::{Table, place_of, with_edge};
use super::support::world::Goes;

/// Somewhere in the only terminal, where the menu opens with room to its right.
const SPOT: [f32; 2] = [400.0, 20.0];
const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);
const LONG: Duration = Duration::from_secs(4); // constant: longer than any notice stays
/// Nothing moves by itself, so that an hour of the test is a few turns; and a look every minute.
const QUIET: &str =
    "rain = 0.0\nmonster_moves = false\nidle_rain_secs = 0\nhistory_check_secs = 60";
const NO: &str = "using the file: the test says no";

fn day(name: &str, files: u64, bytes: u64) -> Day {
    Day {
        name: name.to_owned(),
        files,
        bytes,
    }
}

/// So many days from the first of January 2026 on, each month with 28 of them and each day with one file.
fn days(count: u64) -> Vec<Day> {
    let name = |index: u64| {
        let (year, month, day) = (2026 + index / 336, index / 28 % 12 + 1, index % 28 + 1);
        format!("{year}-{month:02}-{day:02}")
    };
    (0..count).map(|index| day(&name(index), 1, 100)).collect()
}

fn holds(table: &Table, days: Option<Vec<Day>>) {
    table.world.state.lock().unwrap().days = days;
}

/// Opens the menu of the terminal and the list of the saved text in it, without waiting for the folder.
fn open_list(table: &mut Table) {
    table.right_click(SPOT);
    table.turn();
    table.point(place_of(&menu(table), &Act::Side(Side::History)));
}

/// The menu of a terminal with the list of the saved text open, after the folder was read.
fn history(settings: &str, days: Option<Vec<Day>>) -> Table {
    let mut table = Table::new(settings);
    holds(&table, days);
    table.right_click(SPOT);
    table.settle();
    table.point(place_of(&menu(&table), &Act::Side(Side::History)));
    table
}

/// The names of the lines of the list, without what stands at their right end.
fn names(table: &Table) -> Vec<String> {
    shown(table).into_iter().step_by(2).collect()
}

fn opened(table: &Table) -> Vec<(String, Option<String>)> {
    table.world.state.lock().unwrap().opened.clone()
}

fn folder(day: &str) -> Act {
    Act::Folder(Some(day.to_owned()))
}

#[test]
fn before_the_answer_one_grey_line_and_at_a_second_opening_what_was_read_last() {
    let mut table = Table::new("");
    holds(
        &table,
        Some(vec![
            day("2026-12-24", 18, 48_722),
            day("2026-12-23", 1, 418),
        ]),
    );
    table.world.goes("read_saved", Goes::Nowhere);
    open_list(&mut table);
    assert_eq!(shown(&table), ["Reading the folder"]);
    // Its one line is grey: the arrow to the right opens the list and leaves its own line lit, and Return does nothing.
    table.press(Key::Right, "", Mods::NONE);
    assert_eq!(lit(&menu(&table)), [Act::Side(Side::History)]);
    table.press(Key::Return, "\r", Mods::NONE);
    assert!(is_open(&table), "there is nothing to do yet");
    // The window takes its turns while the helper is held.
    table.pass(SECOND);
    assert_eq!(shown(&table), ["Reading the folder"]);
    table.world.goes("read_saved", Goes::Well);
    table.settle();
    let both = [
        "~/draken",
        "2 days · 47.9 KiB",
        "2026-12-24",
        "18 files · 47.5 KiB",
        "2026-12-23",
        "1 file · 418 bytes",
    ];
    assert_eq!(shown(&table), both);
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    assert!(!is_open(&table));
    // At the second opening the list has what was read last, until the new answer is there.
    holds(&table, Some(vec![day("2026-12-25", 2, 1_024)]));
    table.world.goes("read_saved", Goes::Nowhere);
    open_list(&mut table);
    assert_eq!(shown(&table), both);
    table.world.goes("read_saved", Goes::Well);
    table.settle();
    assert_eq!(
        shown(&table),
        ["~/draken", "1 day · 1 KiB", "2026-12-25", "2 files · 1 KiB"]
    );
    assert_eq!(table.world.calls("read_saved"), 2);
    assert_eq!(table.sent(0), "");
}

#[test]
fn the_menu_that_is_opened_ten_times_asks_for_one_reading_while_one_is_under_way() {
    let mut table = Table::new("");
    table.world.goes("read_saved", Goes::Nowhere);
    for _ in 0..10 {
        table.right_click(SPOT);
        table.turn();
        table.press(Key::Escape, "", Mods::NONE);
    }
    // The helper asks on a thread of its own, which may come later than the ten openings.
    table.wait_for(|table| table.world.calls("read_saved") > 0);
    assert_eq!(table.world.calls("read_saved"), 1);
    table.world.goes("read_saved", Goes::Well);
    table.settle();
    table.right_click(SPOT);
    table.settle();
    assert_eq!(table.world.calls("read_saved"), 2, "one for each opening");
    // Nothing reads the folder by itself.
    table.pass(10 * MINUTE);
    assert_eq!(table.world.calls("read_saved"), 2);
}

#[test]
fn no_folder_an_empty_one_and_one_day_with_one_file() {
    let none = history("", None);
    assert_eq!(shown(&none), ["~/draken", "nothing saved yet"]);
    let own = [Act::Side(Side::History)];
    assert_eq!(lit(&menu(&none)), own, "only the line of the menu is lit");
    let has = |table: &Table, act: &Act| {
        let pieces = menu(table).pieces;
        pieces.iter().any(|one| one.act.as_ref() == Some(act))
    };
    assert!(!has(&none, &Act::Folder(None)), "what is not there is grey");
    let empty = history("", Some(Vec::new()));
    assert_eq!(shown(&empty), ["~/draken", "nothing saved yet"]);
    assert!(
        has(&empty, &Act::Folder(None)),
        "an empty one can be opened"
    );
    let one = history(
        "save_folder = \"~/texts\"",
        Some(vec![day("2026-12-24", 1, 418)]),
    );
    assert_eq!(
        shown(&one),
        [
            "~/texts",
            "1 day · 418 bytes",
            "2026-12-24",
            "1 file · 418 bytes"
        ]
    );
    let read = one.world.state.lock().unwrap().read_folders.clone();
    assert_eq!(read, ["~/texts"], "the folder as the settings name it");
}

#[test]
fn twenty_days_are_turned_by_the_wheel_with_the_folder_in_its_place() {
    let mut table = history("", Some(days(20)));
    // The window is 532 points high: the folder, the thin line under it and sixteen days have room.
    let newest: Vec<String> = (5..=20)
        .rev()
        .map(|day| format!("2026-01-{day:02}"))
        .collect();
    let oldest: Vec<String> = (1..=16)
        .rev()
        .map(|day| format!("2026-01-{day:02}"))
        .collect();
    assert_eq!(names(&table)[0], "~/draken");
    assert_eq!(
        shown(&table)[1],
        "20 days · 1.9 KiB",
        "it counts all of them"
    );
    assert_eq!(names(&table)[1..], newest);
    assert_eq!(heads(&table), [Toward::Down]);
    let wheel = |table: &mut Table, pixels: f32| {
        table.desk.wheel(pixels, Mods::NONE, table.now);
        table.turn();
    };
    wheel(&mut table, -18.0);
    assert_eq!(names(&table)[0], "~/draken", "the first line stays");
    assert_eq!(names(&table)[1], "2026-01-19", "a line at a time");
    assert_eq!(heads(&table), [Toward::Up, Toward::Down]);
    wheel(&mut table, -9_000.0);
    assert_eq!(names(&table)[0], "~/draken");
    assert_eq!(
        names(&table)[1..],
        oldest,
        "to the oldest day and no further"
    );
    assert_eq!(heads(&table), [Toward::Up]);
    // A click on a day that was turned into sight opens that day, and the menu closes.
    table.choose(&folder("2026-01-01"));
    table.settle();
    assert_eq!(
        opened(&table),
        [("~/draken".to_owned(), Some("2026-01-01".to_owned()))]
    );
    assert!(!is_open(&table));
    // Back to the newest and no further.
    let mut table = history("", Some(days(20)));
    wheel(&mut table, -9_000.0);
    wheel(&mut table, 9_000.0);
    assert_eq!(names(&table)[1..], newest);
    assert_eq!(table.sent(0), "");
}

#[test]
fn the_arrow_down_goes_through_all_twenty_and_the_list_follows_the_lit_line() {
    let mut table = history("", Some(days(20)));
    table.press(Key::Right, "", Mods::NONE);
    assert_eq!(
        lit(&menu(&table))[1],
        Act::Folder(None),
        "the folder is the first line"
    );
    for day in (1..=20).rev() {
        table.press(Key::Down, "", Mods::NONE);
        let name = format!("2026-01-{day:02}");
        assert_eq!(lit(&menu(&table))[1], folder(&name));
        assert!(names(&table).contains(&name), "{name} is in sight");
        assert_eq!(names(&table)[0], "~/draken");
    }
    // Return opens the lit day.
    table.press(Key::Return, "\r", Mods::NONE);
    table.settle();
    assert_eq!(
        opened(&table),
        [("~/draken".to_owned(), Some("2026-01-01".to_owned()))]
    );
    assert!(!is_open(&table));
}

#[test]
fn four_hundred_days_are_all_reached() {
    let mut table = history("", Some(days(400)));
    assert_eq!(shown(&table)[1], "400 days · 39 KiB");
    assert_eq!(names(&table)[1], "2027-03-08", "the newest");
    table.desk.wheel(-90_000.0, Mods::NONE, table.now);
    table.turn();
    assert_eq!(names(&table)[0], "~/draken");
    assert_eq!(names(&table).last().unwrap(), "2026-01-01", "the oldest");
    assert_eq!(names(&table).len(), 17);
    // Up from the folder leads to the oldest day, with the keys as with the wheel.
    let mut table = history("", Some(days(400)));
    table.press(Key::Right, "", Mods::NONE);
    table.press(Key::Up, "", Mods::NONE);
    assert_eq!(lit(&menu(&table))[1], folder("2026-01-01"));
    assert_eq!(names(&table).last().unwrap(), "2026-01-01");
}

#[test]
fn a_reading_that_fails_shows_one_grey_line_and_says_why() {
    let mut table = Table::new("");
    table.world.goes("read_saved", Goes::Wrong);
    open_list(&mut table);
    table.settle();
    assert_eq!(shown(&table), ["The folder cannot be read"]);
    assert_eq!(
        table.notice().as_deref(),
        Some(format!("The folder cannot be read: {NO}").as_str())
    );
    // It is tried when the operator opens the menu again, and not before.
    table.pass(10 * MINUTE);
    assert_eq!(table.world.calls("read_saved"), 1);
}

#[test]
fn a_list_that_is_shorter_after_a_reading_stops_at_its_new_last_line() {
    let mut table = history("", Some(days(40)));
    table.desk.wheel(-90_000.0, Mods::NONE, table.now);
    table.turn();
    assert_eq!(names(&table).last().unwrap(), "2026-01-01");
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    // The look removed days in the meantime: the next reading has eighteen.
    holds(&table, Some(days(18)));
    table.world.goes("read_saved", Goes::Nowhere);
    open_list(&mut table);
    table.desk.wheel(-90_000.0, Mods::NONE, table.now);
    table.turn();
    assert_eq!(
        names(&table).len(),
        17,
        "still the forty that were read last"
    );
    table.world.goes("read_saved", Goes::Well);
    table.settle();
    assert_eq!(shown(&table)[1], "18 days · 1.7 KiB");
    assert_eq!(names(&table).len(), 17);
    assert_eq!(names(&table).last().unwrap(), "2026-01-01");
    assert_eq!(names(&table)[1], "2026-01-16");
}

#[test]
fn a_click_on_the_folder_opens_it_beside_a_saving_that_is_held() {
    let mut table = history("", Some(days(2)));
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    // A saving is held: the reading waits behind it, for both are work of one helper.
    table.world.goes("save", Goes::Nowhere);
    table.type_text("x");
    table.cmd('s');
    table.right_click(SPOT);
    table.turn();
    table.pass(SECOND);
    assert_eq!(table.world.calls("read_saved"), 1, "the second one waits");
    // The folder is opened by another helper, at once.
    table.choose(&Act::Folder(None));
    table.wait_for(|table| table.world.calls("open_folder") == 1);
    assert_eq!(opened(&table), [("~/draken".to_owned(), None)]);
    assert!(!is_open(&table), "the menu is closed");
    table.world.goes("save", Goes::Well);
    table.settle();
    assert_eq!(table.world.calls("read_saved"), 2);
}

#[test]
fn a_folder_that_never_opens_is_said_in_time_and_gets_no_second_order() {
    let mut table = history("", Some(days(2)));
    table.world.goes("open_folder", Goes::Nowhere);
    table.choose(&folder("2026-01-02"));
    table.pass(LONG);
    let said = table.notice().unwrap_or_default();
    assert!(said.contains("did not answer in time"), "{said}");
    table.type_text("on");
    assert_eq!(table.sent(0), "on", "the window goes on");
    // A helper that does not answer gets no more work: a second click opens nothing.
    table.right_click(SPOT);
    table.turn();
    table.choose(&Act::Folder(None));
    table.pass(SECOND);
    assert_eq!(table.world.calls("open_folder"), 1);
    assert!(!is_open(&table));
    table.world.goes("open_folder", Goes::Well);
    table.settle();
    assert_eq!(
        opened(&table),
        [("~/draken".to_owned(), Some("2026-01-02".to_owned()))],
        "what was ordered first, and nothing else"
    );
}

#[test]
fn a_reading_that_never_answers_is_said_in_time_and_the_list_has_it_when_it_comes() {
    let mut table = Table::new(QUIET);
    holds(&table, Some(days(2)));
    table.world.goes("read_saved", Goes::Nowhere);
    open_list(&mut table);
    // A job of this helper may take 120 seconds: then the disk is said to take long, and the window goes on.
    table.pass(2 * MINUTE - 3 * SECOND);
    assert_eq!(table.notice(), None);
    table.pass(4 * SECOND);
    assert_eq!(
        table.notice().as_deref(),
        Some("the disk the text is saved on did not answer in time")
    );
    assert_eq!(shown(&table), ["Reading the folder"]);
    // The menu opened once more asks for no second reading while the first is under way.
    table.press(Key::Escape, "", Mods::NONE);
    table.press(Key::Escape, "", Mods::NONE);
    open_list(&mut table);
    table.pass(SECOND);
    assert_eq!(table.world.calls("read_saved"), 1);
    table.world.goes("read_saved", Goes::Well);
    table.settle();
    assert_eq!(names(&table), ["~/draken", "2026-01-02", "2026-01-01"]);
}

#[test]
fn a_folder_that_is_gone_is_said_with_the_cause() {
    let mut table = history("", Some(days(2)));
    table.world.goes("open_folder", Goes::Wrong);
    table.choose(&folder("2026-01-02"));
    table.settle();
    assert!(opened(&table).is_empty());
    assert_eq!(
        table.notice().as_deref(),
        Some(format!("The folder cannot be opened: {NO}").as_str())
    );
    assert!(!is_open(&table));
    // It is tried when the operator clicks again, and not before.
    table.pass(10 * MINUTE);
    assert_eq!(table.world.calls("open_folder"), 1);
}

#[test]
fn a_click_on_a_day_over_the_drum_closes_the_drum_first() {
    let mut table = Table::new("");
    holds(&table, Some(days(3)));
    call(&mut table);
    table.desk.over_pressed(MIDDLE, Button::Right, table.now);
    table.settle();
    assert!(table.desk.drum().is_some() && is_open(&table));
    table.choose_over(&folder("2026-01-03"));
    table.settle();
    assert_eq!(
        opened(&table),
        [("~/draken".to_owned(), Some("2026-01-03".to_owned()))]
    );
    assert!(table.desk.drum().is_none(), "it would lie over the Finder");
    assert!(!is_open(&table));
}

#[test]
fn the_mouse_over_the_menu_on_the_drum_draws_the_window_of_the_drum_alone() {
    let mut table = Table::new(QUIET);
    holds(&table, Some(days(40)));
    call(&mut table);
    table.desk.over_pressed(MIDDLE, Button::Right, table.now);
    table.settle();
    let history = place_of(&menu(&table), &Act::Side(Side::History));
    table.desk.over_moved(history, table.now);
    table.pass(SECOND);
    let frames = |table: &Table| {
        let under = table.shown.lock().unwrap().frames;
        let over = table.over_shown.as_ref().unwrap().lock().unwrap().frames;
        (under, over)
    };
    let (under, over) = frames(&table);
    // From day to day in the list: each move lights another line.
    for day in ["2026-02-12", "2026-02-11", "2026-02-10"] {
        let at = place_of(&menu(&table), &folder(day));
        table.desk.over_moved(at, table.now);
        table.pass(SECOND);
        assert_eq!(lit(&menu(&table))[1], folder(day));
    }
    let (under_after, over_after) = frames(&table);
    assert_eq!(
        under_after, under,
        "the terminals under the drum are not drawn again"
    );
    assert_eq!(over_after, over + 3, "one frame for each line that lit up");
}

fn looks(table: &Table) -> usize {
    table.world.calls("prune_saved")
}

fn answers(table: &Table, pruned: Pruned) {
    table.world.state.lock().unwrap().pruned = pruned;
}

/// The time of one look and a little more: the next one is given and has answered.
fn next_look(table: &mut Table) {
    table.pass(MINUTE + SECOND);
    table.settle();
}

#[test]
fn with_forever_nothing_is_read_and_nothing_is_deleted_at_the_start_or_later() {
    let mut table = Table::new(QUIET);
    table.pass(10 * MINUTE);
    assert_eq!(looks(&table), 0);
    assert_eq!(table.world.calls("read_saved"), 0);
    // A time that is set while Draken runs waits for the next start.
    table
        .world
        .edit(&with_edge(&format!("{QUIET}\nhistory_ttl = \"1 hours\"")));
    table.pass(2 * SECOND);
    table.settle();
    assert_eq!(
        table.notice().as_deref(),
        Some("With the next start: history_ttl")
    );
    assert_eq!(table.desk.config().history_ttl, Ttl::Forever);
    table.pass(10 * MINUTE);
    assert_eq!(looks(&table), 0, "a time typed wrong deletes nothing");
}

#[test]
fn with_a_time_the_look_is_due_at_the_start_and_a_check_after_each_answer() {
    let mut table = Table::new(&format!("{QUIET}\nhistory_ttl = \"30 days\""));
    assert_eq!(looks(&table), 1, "when Draken has begun");
    let session = table.desk.terminal(1).unwrap().session;
    let order = table.world.state.lock().unwrap().prunes[0].clone();
    assert_eq!(order.folder, "~/draken");
    assert_eq!(order.older_than, Duration::from_secs(2_592_000));
    // The window was only just ordered: no terminal has begun, and a new one has a session that saved nothing yet.
    assert!(order.running.is_empty());
    assert_eq!(
        table.notice(),
        None,
        "nothing was deleted, and nothing is said"
    );
    table.pass(MINUTE - SECOND);
    assert_eq!(looks(&table), 1, "never sooner");
    table.pass(2 * SECOND);
    table.settle();
    assert_eq!(looks(&table), 2);
    let second = table.world.state.lock().unwrap().prunes[1].clone();
    assert_eq!(second.running, [session], "the terminal that runs now");
    // A new time while Draken runs is not in force.
    table
        .world
        .edit(&with_edge(&format!("{QUIET}\nhistory_ttl = \"1 hour\"")));
    table.pass(2 * SECOND);
    table.settle();
    assert_eq!(
        table.notice().as_deref(),
        Some("With the next start: history_ttl")
    );
    next_look(&mut table);
    let last = table
        .world
        .state
        .lock()
        .unwrap()
        .prunes
        .last()
        .unwrap()
        .clone();
    assert_eq!(last.older_than, Duration::from_secs(2_592_000));
    assert_eq!(table.desk.config().history_ttl, Ttl::Days(30));
}

#[test]
fn what_was_deleted_is_said_in_counts_and_what_failed_is_said_once() {
    let mut table = Table::new(&format!("{QUIET}\nhistory_ttl = \"30 days\""));
    let pruned = |deleted, failed| Pruned {
        deleted,
        young: 5,
        running: 1,
        foreign: 2,
        failed,
        why: (failed > 0).then_some(io::ErrorKind::PermissionDenied),
    };
    answers(&table, pruned(12, 0));
    next_look(&mut table);
    assert_eq!(
        table.notice().as_deref(),
        Some("12 saved texts older than 30 days are deleted")
    );
    answers(&table, pruned(1, 3));
    next_look(&mut table);
    let both = "1 saved text older than 30 days is deleted; \
                3 saved texts could not be deleted: permission denied";
    assert_eq!(table.notice().as_deref(), Some(both));
    // The same three still cannot be deleted: that was said.
    answers(&table, pruned(0, 3));
    next_look(&mut table);
    assert_eq!(table.notice(), None);
    assert_eq!(looks(&table), 4, "and the look goes on after a failure");
    // All went, and later one fails again: it is said again.
    answers(&table, pruned(0, 0));
    next_look(&mut table);
    answers(&table, pruned(0, 3));
    next_look(&mut table);
    assert_eq!(
        table.notice().as_deref(),
        Some("3 saved texts could not be deleted: permission denied")
    );
}

#[test]
fn a_look_that_fails_is_said_once_and_the_next_one_is_due_a_check_later() {
    let mut table = Table::new(&format!("{QUIET}\nhistory_ttl = \"12 hours\""));
    table.world.goes("prune_saved", Goes::Wrong);
    next_look(&mut table);
    assert_eq!(looks(&table), 2);
    assert_eq!(
        table.notice().as_deref(),
        Some(format!("The saved text is not looked through: {NO}").as_str())
    );
    table.pass(LONG);
    assert_eq!(table.notice(), None);
    assert_eq!(looks(&table), 2, "no sooner");
    next_look(&mut table);
    assert_eq!(looks(&table), 3);
    assert_eq!(table.notice(), None, "it is said once");
    table.world.goes("prune_saved", Goes::Well);
    next_look(&mut table);
    assert_eq!((looks(&table), table.notice()), (4, None));
}

#[test]
fn a_look_that_never_answers_is_said_once_and_no_second_one_is_given() {
    let mut table = Table::new(&format!("{QUIET}\nhistory_ttl = \"1 day\""));
    table.world.goes("prune_saved", Goes::Nowhere);
    table.pass(MINUTE + SECOND);
    assert_eq!(looks(&table), 2);
    // A job of this helper may take 120 seconds: then the disk is said to take long, once, and the window goes on.
    table.pass(2 * MINUTE - 3 * SECOND);
    assert_eq!(table.notice(), None);
    table.pass(4 * SECOND);
    assert_eq!(
        table.notice().as_deref(),
        Some("the disk the text is saved on did not answer in time")
    );
    table.pass(3 * MINUTE);
    assert_eq!(table.notice(), None, "it is said once");
    table.pass(10 * MINUTE);
    assert_eq!(
        looks(&table),
        2,
        "no work for a helper that does not answer"
    );
    table.world.goes("prune_saved", Goes::Well);
    table.settle();
    table.pass(MINUTE - 2 * SECOND);
    assert_eq!(looks(&table), 2, "a check after its answer, never sooner");
    table.pass(3 * SECOND);
    table.settle();
    assert_eq!(looks(&table), 3);
}

#[test]
fn the_first_window_alone_looks_with_the_sessions_of_all_windows() {
    let mut several = Several::new(&format!("{QUIET}\nhistory_ttl = \"1 day\""));
    several.cmd('n');
    several.settle();
    several.keys_go_to(1);
    several.cmd('d');
    several.settle();
    let session = |several: &mut Several, window, number| {
        let desk = several.desk(window);
        desk.terminal(number).unwrap().session
    };
    let mut all = vec![
        session(&mut several, 1, 1),
        session(&mut several, 2, 2),
        session(&mut several, 1, 3),
    ];
    all.sort();
    let looks = |several: &Several| several.world.calls("prune_saved");
    assert_eq!(looks(&several), 1, "at the start, by the first window");
    several.pass(MINUTE + SECOND);
    several.settle();
    assert_eq!(looks(&several), 2, "one window looks, not each");
    let mut running = several.world.state.lock().unwrap().prunes[1]
        .running
        .clone();
    running.sort();
    assert_eq!(
        running, all,
        "the split and the terminal of the other window too"
    );
    // The first window closes: the other one is the first now, and its look is due a check after it became so.
    let second = session(&mut several, 2, 2);
    several.keys_go_to(1);
    several.cmd('w');
    several.cmd('w');
    several.settle();
    let before = looks(&several);
    several.pass(MINUTE - 2 * SECOND);
    assert_eq!(looks(&several), before, "not at once");
    several.pass(3 * SECOND);
    several.settle();
    assert_eq!(looks(&several), before + 1);
    let last = several
        .world
        .state
        .lock()
        .unwrap()
        .prunes
        .last()
        .unwrap()
        .clone();
    assert_eq!(
        last.running,
        [second],
        "one window is left, with its terminal"
    );
}

#[test]
fn a_look_waits_behind_a_saving_that_is_held() {
    let mut table = Table::new(&format!("{QUIET}\nhistory_ttl = \"1 day\""));
    assert_eq!(looks(&table), 1);
    table.world.goes("save", Goes::Nowhere);
    table.type_text("x");
    table.cmd('s');
    table.pass(MINUTE + SECOND);
    assert_eq!(
        looks(&table),
        1,
        "no text is looked at while one is written"
    );
    table.world.goes("save", Goes::Well);
    table.settle();
    assert_eq!(looks(&table), 2);
}

#[test]
fn the_log_has_the_counts_of_a_look_and_no_name_of_a_file() {
    let book = Book::new("history", 1_000_000);
    let kept = tracing::subscriber::set_default(book.log.subscriber());
    let mut table = Table::new(&format!("{QUIET}\nhistory_ttl = \"30 days\""));
    let pruned = Pruned {
        deleted: 12,
        young: 5,
        running: 1,
        foreign: 2,
        failed: 3,
        why: Some(io::ErrorKind::PermissionDenied),
    };
    answers(&table, pruned);
    next_look(&mut table);
    drop(kept);
    let text = book.read();
    let counts = "deleted=12 young=5 running=1 foreign=2 failed=3 took_ms=";
    assert!(text.contains(counts), "{text}");
    assert!(
        text.contains("next_secs=60"),
        "when the next one comes: {text}"
    );
    assert!(
        text.contains("3 saved texts could not be deleted"),
        "{text}"
    );
    assert!(!text.contains(".txt"), "{text}");
}
