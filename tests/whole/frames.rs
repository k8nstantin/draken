//! When frames are drawn, and that none is drawn for nothing.

use std::time::Duration;

use draken::frame::Paint;
use draken::outside::ShellEvent;
use draken::pace::Seen;

use super::support::table::Table;

/// Nothing in it moves by itself.
const STILL: &str =
    "rain = 0.0\neffects = \"clean\"\nmonster_moves = false\nidle_rain_secs = 0\nstreak_ms = 0";
const MINUTE: Duration = Duration::from_secs(60); // constant: long enough to see a loop
const SECOND: Duration = Duration::from_secs(1); // constant: the unit of the rates

#[test]
fn nothing_is_drawn_and_nothing_is_asked_when_nothing_happens() {
    let mut table = Table::new(STILL);
    table.show(0, &["", "~ ^>>> "]);
    table.pass(MINUTE * 2);
    let (frames, calls, looks) = (
        table.frames(),
        table.world.all_calls(),
        table.world.calls("settings_stamp"),
    );
    let turns = table.pass(MINUTE);
    assert_eq!((table.frames(), table.world.all_calls()), (frames, calls));
    let looked = table.world.calls("settings_stamp") - looks;
    assert!(
        (58..=61).contains(&looked),
        "the settings file is looked at once a second: {looked}"
    );
    assert!(turns <= 130, "{turns}");
}

#[test]
fn a_window_nobody_sees_is_not_drawn_at_all() {
    let mut table = Table::new("");
    table.desk.seen(Seen::Not, table.now);
    table.turn();
    let (frames, looks) = (table.frames(), table.world.calls("settings_stamp"));
    for _ in 0..60 {
        table.show(0, &["much", "output"]);
        table.pass(SECOND);
    }
    assert_eq!(
        (table.frames(), table.world.calls("settings_stamp")),
        (frames, looks)
    );
    table.desk.seen(Seen::InFront, table.now);
    table.turn();
    assert_eq!(
        table.frames(),
        frames + 1,
        "and it is there at once when it is seen again"
    );
}

#[test]
fn frames_come_as_often_as_something_moves() {
    let count = |settings: &str, work: &dyn Fn(&mut Table)| {
        let mut table = Table::new(settings);
        table.pass(SECOND * 2);
        let before = table.frames();
        work(&mut table);
        table.frames() - before
    };
    let rain = count("", &|table| assert!(table.pass(SECOND) > 0));
    assert!((29..=31).contains(&rain), "rain and monsters: {rain}");
    let flood = |table: &mut Table| {
        for _ in 0..1_000 {
            table.show(0, &["output"]);
            table.pass(SECOND / 1_000);
        }
    };
    let busy = count(STILL, &flood);
    assert!((55..=61).contains(&busy), "output, in front: {busy}");
    let behind = count(STILL, &|table| {
        table.desk.seen(Seen::Behind, table.now);
        flood(table);
    });
    assert!(
        (9..=12).contains(&behind),
        "output, another app in front: {behind}"
    );
    let quiet = count("", &|table| {
        table.desk.seen(Seen::Behind, table.now);
        table.pass(SECOND * 10);
    });
    assert_eq!(quiet, 1, "no output, another app in front");
}

#[test]
fn the_letter_of_a_key_is_in_the_first_frame_after_it() {
    let mut table = Table::new(STILL);
    table.pass(SECOND);
    let before = table.frames();
    table.type_text("l");
    table.turn();
    assert_eq!(table.frames(), before, "nothing new to show yet");
    table.show(0, &["> l"]);
    table.turn();
    assert_eq!(
        table.frames(),
        before + 1,
        "it does not wait for another frame"
    );
    table.pass(SECOND / 20);
    assert_eq!(table.frames(), before + 1);
}

#[test]
fn a_key_without_an_answer_gets_one_frame_all_the_same() {
    let mut table = Table::new(STILL);
    table.pass(SECOND);
    let before = table.frames();
    table.type_text("secret");
    table.pass(SECOND / 100);
    assert_eq!(table.frames(), before);
    table.pass(SECOND / 20);
    assert_eq!(table.frames(), before + 1);
}

#[test]
fn a_frame_that_fails_is_tried_later_each_time() {
    let mut table = Table::new("");
    table.pass(SECOND);
    table.shown.lock().unwrap().failing = 7;
    let mut waits = Vec::new();
    let mut last = table.now;
    let mut tries = table.tries();
    let end = table.now + MINUTE * 3;
    while waits.len() < 9 && table.now < end {
        table.pass(SECOND / 20);
        if table.tries() > tries {
            tries = table.tries();
            waits.push((table.now - last).as_secs_f32().round());
            last = table.now;
        }
    }
    assert_eq!(
        waits,
        [0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 30.0, 30.0, 0.0],
        "seven fail, then all is as before"
    );
}

#[test]
fn a_terminal_behind_a_solid_one_costs_nothing() {
    let mut table = Table::new("background_opacity = 1.0\nmonster_moves = false");
    table.cmd('t');
    table.settle();
    table.pass(SECOND);
    let copies = table.shell(0).lock().unwrap().copies;
    for _ in 0..10 {
        table.show(0, &["behind"]);
        table.pass(SECOND / 10);
    }
    assert_eq!(table.shell(0).lock().unwrap().copies, copies);
    assert_eq!(
        table.shown.lock().unwrap().last.layers.len(),
        2,
        "the front one, and what lies above all"
    );
    table.cmd('g');
    table.pass(SECOND);
    assert_eq!(table.shown.lock().unwrap().last.layers.len(), 3);
    assert!(table.shell(0).lock().unwrap().copies > copies);
}

#[test]
fn a_bell_jolts_once_and_a_flood_of_bells_no_more_often() {
    let mut table = Table::new(STILL);
    table.pass(SECOND);
    let jolted = |table: &Table| table.shown.lock().unwrap().last.finish.glitch > 0.0;
    table
        .shell(0)
        .lock()
        .unwrap()
        .events
        .extend(vec![ShellEvent::Bell; 1_000]);
    table.turn();
    table.pass(SECOND / 20);
    assert!(jolted(&table));
    table.pass(SECOND);
    assert!(!jolted(&table), "it is over");
}

#[test]
fn the_cursor_leaves_a_streak_when_it_jumps_and_none_when_it_steps() {
    let mut table = Table::new(
        "rain = 0.0\neffects = \"clean\"\nmonster_moves = false\nstreak_ms = 500\ndecode_ms = 0",
    );
    table.pass(SECOND);
    let solids = |table: &Table| {
        let shown = table.shown.lock().unwrap();
        shown
            .last
            .quads
            .iter()
            .filter(|quad| quad.paint == Paint::Solid as u32)
            .count()
    };
    let before = solids(&table);
    table.show(0, &["> "]);
    table.turn();
    table.pass(SECOND / 20);
    assert_eq!(solids(&table), before);
    table.show(0, &["> cd somewhere", "", "", "here"]);
    table.turn();
    table.pass(SECOND / 20);
    assert_eq!(solids(&table), before + 10);
    table.pass(SECOND);
    assert_eq!(solids(&table), before);
}
