//! The fire around the selected split, the thin lines between the others, and the red one around one that calls.

use std::time::Duration;

use draken::frame::{Paint, Quad};
use draken::keys::{Key, Mods};
use draken::pace::Seen;

use super::support::table::Table;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// Neither rain nor a flicker, so that every quad that stands free is a border.
const BARE: &str = "rain = 0.0\nstreak_ms = 0\ndecode_ms = 0\nidle_rain_secs = 0\nnotice_secs = 1";
const BLUE: [u8; 3] = [0x4f, 0xd8, 0xff];
const RED: [u8; 3] = [0xff, 0x4a, 0x3d];

/// The quads that lie on the borders of the splits: the lines between them, and what is around one below its bar.
fn borders(table: &mut Table) -> Vec<Quad> {
    let frame = table.frame();
    let above = frame.layers.last().unwrap().quads.clone();
    frame.quads[above.start as usize..above.end as usize]
        .iter()
        .filter(|quad| {
            let [_, top, wide, high] = quad.place;
            quad.paint == Paint::Always as u32 && (top >= 28.0 || (wide <= 1.0 && high > 400.0))
        })
        .copied()
        .collect()
}

/// Left, top, right and bottom of all of them together.
fn around(quads: &[Quad]) -> [f32; 4] {
    let start = [f32::MAX, f32::MAX, 0.0, 0.0];
    quads.iter().fold(start, |[l, t, r, b], quad| {
        let [x, y, w, h] = quad.place;
        [l.min(x), t.min(y), r.max(x + w), b.max(y + h)]
    })
}

fn three(more: &str) -> Table {
    let mut table = Table::new(&format!("{BARE}\n{more}"));
    table.split();
    table.split();
    table.pass(SECOND * 2);
    table
}

/// The flames: borders that are no thin line from the top to the bottom.
fn flames(quads: &[Quad]) -> Vec<Quad> {
    let line = |quad: &&Quad| quad.place[2] > 1.0 || quad.place[3] < 400.0;
    quads.iter().filter(line).copied().collect()
}

#[test]
fn the_fire_lies_on_the_four_sides_of_the_selected_split_and_over_no_letter() {
    let mut table = three("");
    for (number, [left, right]) in [
        ('1', [0.0, 824.0]),
        ('2', [824.0, 1_648.0]),
        ('3', [1_648.0, 2_472.0]),
    ] {
        table.cmd(number);
        let all = borders(&mut table);
        let fire = flames(&all);
        assert!(fire.len() > 100, "{number}: {}", fire.len());
        assert_eq!(around(&fire), [left, 28.0, right, 532.0], "{number}");
        // The letters begin 12 from each side, and the lines are the only borders between the others.
        for quad in &fire {
            let [x, y, w, h] = quad.place;
            let free = x + w <= left + 12.0 || x >= right - 12.0 || y + h <= 40.0 || y >= 520.0;
            assert!(free, "{number}: {quad:?}");
        }
        assert_eq!(all.len() - fire.len(), 2, "{number}: two thin lines");
    }
    let before = borders(&mut table);
    table.click([100.0, 200.0]);
    assert_ne!(borders(&mut table), before, "a click moves it");
    table.press(Key::Right, "", Mods::CMD.with(Mods::OPTION));
    assert_eq!(around(&flames(&borders(&mut table)))[0], 824.0);
}

#[test]
fn the_fire_has_the_colour_of_the_letters_also_when_that_changes() {
    let mut table = three("");
    let close = |quad: &Quad, colour: [u8; 3]| {
        // Darker and lighter shares of one colour keep the order of its red, green and blue.
        let pairs = [(0, 1), (1, 2), (0, 2), (1, 0), (2, 1), (2, 0)];
        let strong = pairs
            .iter()
            .filter(|(one, other)| colour[*one] < colour[*other]);
        strong
            .into_iter()
            .all(|(one, other)| quad.ink[*one] <= quad.ink[*other])
    };
    assert!(
        flames(&borders(&mut table))
            .iter()
            .all(|one| close(one, BLUE))
    );
    table.cmd('l');
    let green = [0x00, 0xff, 0x41];
    let fire = flames(&borders(&mut table));
    assert!(fire.iter().all(|one| close(one, green)));
}

#[test]
fn each_split_burns_in_its_own_colour_and_a_line_has_that_of_the_left_one() {
    // Without fire the selected split has a line of four sides in the very colour of its letters.
    let mut table = three("fire_width = 0");
    for (number, colours) in [('2', 1), ('3', 2)] {
        table.cmd(number);
        (0..colours).for_each(|_| table.cmd('l'));
    }
    let (green, amber) = ([0x00, 0xff, 0x41], [0xff, 0xb0, 0x00]);
    // The two lines have 55 of 100 parts of the colour of the split at their left.
    let lines = [[43, 119, 140], [0, 140, 36]];
    for (x, colour) in [
        (100.0, BLUE),
        (924.0, green),
        (1_748.0, amber),
        (924.0, green),
    ] {
        table.click([x, 200.0]);
        let all = borders(&mut table);
        assert_eq!(all.len(), 2 + 4, "{x}");
        let ink = |quad: &Quad| [quad.ink[0], quad.ink[1], quad.ink[2]];
        assert_eq!([ink(&all[0]), ink(&all[1])], lines, "{x}");
        assert!(all[2..].iter().all(|quad| ink(quad) == colour), "{x}");
    }
    // With fire: green flames have most green, amber ones most red, blue ones most blue.
    let mut table = three("");
    for (number, colours) in [('2', 1), ('3', 2)] {
        table.cmd(number);
        (0..colours).for_each(|_| table.cmd('l'));
    }
    for (x, most) in [(100.0, 2), (924.0, 1), (1_748.0, 0)] {
        table.click([x, 200.0]);
        let fire = flames(&borders(&mut table));
        assert!(fire.len() > 100, "{x}");
        let is_most = |quad: &Quad| quad.ink[..3].iter().all(|part| *part <= quad.ink[most]);
        assert!(fire.iter().all(is_most), "{x}");
    }
}

#[test]
fn the_fire_is_as_wide_as_it_is_told_and_none_is_a_line() {
    let widest = |table: &mut Table| {
        let fire = flames(&borders(table));
        let left = around(&fire)[0];
        let there = fire.iter().filter(|quad| {
            let [x, y, w, _] = quad.place;
            x < left + 14.0 && y > 100.0 && y < 400.0 && x + w <= left + 14.0
        });
        there
            .map(|quad| quad.place[0] + quad.place[2] - left)
            .fold(0.0, f32::max)
    };
    let (slim, wide) = (
        widest(&mut three("fire_width = 3")),
        widest(&mut three("fire_width = 12")),
    );
    // The longest flames are 1.67 times as long as the fire is wide, and never reach a letter.
    assert!(slim > 3.0 && slim <= 5.01, "{slim}");
    assert!(wide > 9.0 && wide <= 12.0, "{wide}");
    let mut table = three("fire_width = 0");
    let all = borders(&mut table);
    assert_eq!(all.len(), 2 + 4, "two thin lines, and one of four sides");
    assert_eq!(around(&all[2..]), [1_648.0, 28.0, 2_472.0, 532.0]);
    assert!(all[2..].iter().all(|quad| quad.ink[..3] == BLUE));
}

#[test]
fn fire_that_may_not_move_stands_still_and_asks_for_no_frame() {
    let mut table = three("monster_moves = false\neffects = \"clean\"");
    // By then the monsters sleep: a change of their mood is a frame.
    table.pass(SECOND * 120);
    let before = borders(&mut table);
    let frames = table.frames();
    table.pass(SECOND * 60);
    assert_eq!(table.frames(), frames);
    assert_eq!(borders(&mut table), before);
    let mut table = three("");
    let before = borders(&mut table);
    table.pass(SECOND);
    assert_ne!(borders(&mut table), before, "else it moves");
}

#[test]
fn only_the_window_with_the_keys_burns_and_only_when_it_is_split() {
    let mut table = three("");
    table.desk.seen(Seen::Behind, table.now);
    let all = borders(&mut table);
    assert_eq!((all.len(), flames(&all).len()), (2, 0), "thin lines alone");
    table.desk.seen(Seen::InFront, table.now);
    assert!(!flames(&borders(&mut table)).is_empty());
    let mut table = Table::new(BARE);
    table.pass(SECOND * 2);
    assert_eq!(borders(&mut table), []);
}

#[test]
fn a_split_whose_agent_calls_has_a_red_line_until_it_is_selected() {
    let red = |table: &mut Table| {
        let all = borders(table);
        all.into_iter()
            .filter(|quad| quad.ink[..3] == RED)
            .collect::<Vec<_>>()
    };
    let mut table = three("");
    assert_eq!(red(&mut table), []);
    table.says(1, "needs-you");
    let line = red(&mut table);
    assert_eq!(
        (line.len(), around(&line)),
        (4, [824.0, 28.0, 1_648.0, 532.0])
    );
    let light: Vec<u8> = (0..16)
        .map(|_| {
            table.pass(SECOND / 10);
            red(&mut table)[0].ink[3]
        })
        .collect();
    let (least, most) = (light.iter().min().unwrap(), light.iter().max().unwrap());
    assert!(most - least > 150 && *least > 30, "it blinks: {light:?}");
    table.desk.seen(Seen::Behind, table.now);
    assert_eq!(red(&mut table)[0].ink[3], 255, "behind it is red and still");
    table.desk.seen(Seen::InFront, table.now);
    assert_eq!(red(&mut table).len(), 4, "not selected yet");
    table.cmd('2');
    assert_eq!(red(&mut table), []);
    table.cmd('1');
    assert_eq!(red(&mut table), [], "it was seen");
    let mut table = three("monster_moves = false");
    table.says(0, "needs-you");
    let line = red(&mut table);
    assert_eq!((line.len(), line[0].ink[3]), (4, 255), "red and still");
}
