//! The bar of a terminal that is scrolled back, and what is kept of old lines.

use std::time::Duration;

use draken::frame::{Paint, Quad};
use draken::keys::Mods;
use draken::mouse::Button;
use draken::outside::{Gone, Keeps, Scroll, ShellEvent};
use draken::theme::Colour;

use super::support::table::Table;

const BLUE: Colour = Colour::hex(0x4f_d8_ff);
/// Where the bar moves in a window that is not split: left, top, width and height.
const TRACK: [f32; 4] = [813.0, 28.0, 3.0, 480.0];

/// Lets a shell be scrolled back by so many of its rows.
fn scrolled(table: &mut Table, index: usize, back: usize, held: usize) {
    table.show(index, &["an old line"]);
    let shell = table.shell(index);
    let mut puppet = shell.lock().unwrap();
    (puppet.screen.scrolled_back, puppet.screen.held) = (back, held);
    drop(puppet);
    table.settle();
}

/// The bars in the frame drawn now.
fn bars(table: &mut Table) -> Vec<[f32; 4]> {
    let frame = table.frame();
    let is_bar = |quad: &&Quad| {
        quad.paint == Paint::Always as u32 && quad.ink[3] == 150 && quad.place[2] <= 3.0
    };
    let bars = frame.quads.iter().filter(is_bar);
    bars.map(|quad| {
        assert_eq!(quad.ink[..3], [BLUE.red, BLUE.green, BLUE.blue]);
        quad.place
    })
    .collect()
}

fn scrolls(table: &Table, index: usize) -> Vec<Scroll> {
    std::mem::take(&mut table.shell(index).lock().unwrap().scrolled)
}

#[test]
fn the_bar_stands_where_the_lines_are_and_is_gone_at_the_newest() {
    let mut table = Table::new("");
    let [left, top, wide, high] = TRACK;
    for (back, from) in [
        (72, top),
        (36, top + high * 0.375),
        (1, top + high * 0.75 * 71.0 / 72.0),
    ] {
        scrolled(&mut table, 0, back, 72);
        let bars = bars(&mut table);
        assert_eq!(bars.len(), 1);
        assert_eq!(
            (bars[0][0], bars[0][2], bars[0][3]),
            (left, wide, high / 4.0)
        );
        assert!((bars[0][1] - from).abs() < 0.01, "{back} {bars:?}");
    }
    scrolled(&mut table, 0, 0, 72);
    assert!(bars(&mut table).is_empty());
}

#[test]
fn the_bar_is_pulled_to_the_first_and_to_the_last_line() {
    let mut table = Table::new("");
    scrolled(&mut table, 0, 1_000_000, 25_000_000);
    let bar = bars(&mut table)[0];
    let [x, y] = [bar[0] + 1.0, bar[1] + 10.0];
    table.point([x, y]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    let near = scrolls(&table, 0);
    assert!(
        matches!(near[..], [Scroll::To(back)] if back.abs_diff(1_000_000) < 100_000),
        "it does not jump when it is taken: {near:?}"
    );
    table.point([x - 300.0, 0.0]);
    table.point([x, 9_999.0]);
    assert_eq!(scrolls(&table, 0), [Scroll::To(25_000_000), Scroll::To(0)]);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    table.point([x, 100.0]);
    assert!(scrolls(&table, 0).is_empty(), "it was let go");
    // Beside the bar: it comes to the mouse.
    let above = [x, TRACK[1] + 14.0];
    table.click(above);
    assert_eq!(scrolls(&table, 0), [Scroll::To(25_000_000)]);
    // Without a bar there are only letters.
    scrolled(&mut table, 0, 0, 25_000_000);
    table.frame();
    table.click(above);
    assert!(scrolls(&table, 0).is_empty());
    assert_eq!(table.shell(0).lock().unwrap().selects.len(), 1);
}

#[test]
fn each_split_has_its_own_bar_beside_the_line_that_is_pulled() {
    let mut table = Table::new("");
    table.split();
    for index in [0, 1] {
        scrolled(&mut table, index, 10, 100);
    }
    let bars = bars(&mut table);
    let lefts: Vec<f32> = bars.iter().map(|bar| bar[0]).collect();
    assert_eq!(lefts, [401.0, 813.0]);
    let there = [bars[0][0] + 1.0, 300.0];
    table.click(there);
    assert_eq!(table.desk.order(), [1, 2], "its terminal is selected");
    assert!(matches!(scrolls(&table, 0)[..], [Scroll::To(_)]));
    assert!(scrolls(&table, 1).is_empty());
    // The line between the two is still pulled.
    table.point([411.0, 300.0]);
    table
        .desk
        .mouse_pressed(Button::Left, Mods::NONE, table.now);
    table.point([500.0, 300.0]);
    table
        .desk
        .mouse_released(Button::Left, Mods::NONE, table.now);
    assert!(scrolls(&table, 0).is_empty());
    assert!(table.places()[0][2] > 480.0);
}

#[test]
fn a_key_that_is_sent_goes_to_the_newest_line() {
    let mut table = Table::new("");
    scrolled(&mut table, 0, 5_000, 9_000);
    table.frame();
    scrolls(&table, 0);
    table.type_text("x");
    assert_eq!(scrolls(&table, 0), [Scroll::Bottom]);
}

#[test]
fn why_old_lines_go_is_said() {
    let mut table = Table::new("history_max_bytes = 104857600");
    for (why, says) in [
        (Gone::Most, "more than 100 MiB are not kept"),
        (Gone::Disk, "so that 10 GiB of the disk stay free"),
        (
            Gone::Failed("no space".to_owned()),
            "cannot be kept: no space",
        ),
    ] {
        let event = ShellEvent::Gone(why);
        table.shell(0).lock().unwrap().events.push_back(event);
        table.settle();
        let notice = table.notice().unwrap();
        assert!(notice.contains(says), "{notice}");
    }
}

#[test]
fn how_much_is_kept_changes_while_it_runs() {
    let mut table = Table::new("");
    table.split();
    let kept = |table: &Table, index: usize| table.shell(index).lock().unwrap().keeps;
    let start = Keeps {
        max_bytes: 2 << 30,
        free_min_bytes: 10 << 30,
    };
    let order = table.shell(0).lock().unwrap().order.clone().unwrap();
    assert_eq!(order.keeps, start);
    table
        .world
        .edit("history_max_bytes = \"unlimited\"\ndisk_free_min_bytes = 21474836480");
    table.pass(Duration::from_secs(5)); // constant: longer than it takes to look at the settings again
    table.settle();
    let now = Keeps {
        max_bytes: u64::MAX,
        free_min_bytes: 20 << 30,
    };
    for index in [0, 1] {
        assert_eq!(kept(&table, index), Some(now));
    }
}
