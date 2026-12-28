//! A split window as the real graphics chip paints it: what belongs to a split stays inside it, and all of it has the
//! colour of its letters.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use draken::desk::Order;
use draken::error::Error;
use draken::frame::{Canvas, Frame, Paint};
use draken::keys::{Key, Mods};
use draken::prompt::MARK;
use draken::store::{Fonts, Upload};

use super::support::chip::{Chip, Picture};
use super::support::table::{Blocks, PLACE, SCREEN, Table, with_edge};
use super::support::world::World;

const SIZE: [u32; 2] = [824, 532];
/// Below this row there is no strip, with its monsters and their red eyes.
const STRIP: usize = 28;

/// The chip as the canvas of a desk. The test keeps the other end and the last frame.
#[derive(Clone)]
struct Glass {
    chip: Rc<RefCell<Chip>>,
    last: Rc<RefCell<Frame>>,
}

impl Canvas for Glass {
    fn resize(&mut self, width: u32, height: u32) {
        self.chip.borrow_mut().resize(width, height);
    }

    fn begin(&mut self) -> Result<(), Error> {
        self.chip.borrow_mut().begin()
    }

    fn keep(&mut self, uploads: &[Upload]) {
        self.chip.borrow_mut().keep(uploads);
    }

    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        self.last.borrow_mut().clone_from(frame);
        self.chip.borrow_mut().show(frame)
    }
}

/// A window with two splits, the right one selected, with nothing in them.
fn two(settings: &str) -> (Table, Glass) {
    let world = World::default();
    world.edit(&with_edge(settings));
    let mut table = Table::in_world(Arc::new(world));
    table.wait_for(|table| {
        let mut orders = table.orders.iter();
        orders.any(|order| matches!(order, Order::Open(_)))
    });
    let glass = Glass {
        chip: Rc::new(RefCell::new(Chip::new(SIZE))),
        last: Rc::default(),
    };
    let size = [824.0, 532.0];
    let canvas = Box::new(glass.clone());
    table.desk.stands_on(SCREEN);
    table.desk.moved([PLACE[0], PLACE[1]]);
    table.desk.take_canvas(canvas, size, 1.0, table.now);
    let mut fonts = Blocks(vec!["Menlo".to_owned()]);
    fonts.set("Menlo", 1.2);
    table.desk.take_fonts(Box::new(fonts), table.now);
    table.settle();
    table.split();
    (table, glass)
}

/// The picture some time later.
fn picture(table: &mut Table, glass: &Glass) -> Picture {
    table.desk.spoiled();
    table.pass(Duration::from_secs(1));
    glass.chip.borrow().read()
}

/// The columns of the pixels below the strip that differ between two pictures: the first and the last.
fn changed(one: &Picture, other: &Picture) -> Option<(usize, usize)> {
    let differs = |x: &usize| (STRIP..one.height).any(|y| one.at(*x, y) != other.at(*x, y));
    let first = (0..one.width).find(differs)?;
    let last = (0..one.width).rev().find(differs)?;
    Some((first, last))
}

#[test]
fn letters_and_monster_stay_in_their_split_also_on_curved_glass() {
    // Without a glow, whose light goes everywhere; without rain and with a still monster, so that nothing else moves.
    for effects in ["glow", "full"] {
        let settings = format!(
            "effects = \"{effects}\"\nglow = 0.0\nrain = 0.0\nmonster_moves = false\nstreak_ms = 0\nidle_rain_secs = 0"
        );
        let (mut table, glass) = two(&settings);
        let empty = picture(&mut table, &glass);
        let again = picture(&mut table, &glass);
        assert_eq!(changed(&empty, &again), None, "nothing moves by itself");
        // A row that is full to its last column, everywhere, and the monster at the prompt.
        let full = "W".repeat(80);
        let mut lines = vec![full.as_str(); 23];
        let prompt = format!("{}     >>> {}", draken::prompt::MARK, "x".repeat(70));
        lines.push(&prompt);
        for (index, inside) in [(0, 0..824), (1, 824..1_648)] {
            let before = picture(&mut table, &glass);
            table.show(index, &lines);
            let after = picture(&mut table, &glass);
            let (first, last) = changed(&before, &after).unwrap();
            assert!(
                inside.contains(&first) && inside.contains(&last),
                "{effects} {index}: {first} {last}"
            );
            assert!(last - first > 780, "{effects} {index}: it is full");
        }
    }
}

#[test]
fn rain_falls_in_each_split_and_not_over_its_edges() {
    let (mut table, glass) = two("rain = 1.0\nglow = 0.0");
    picture(&mut table, &glass);
    let frame = glass.last.borrow().clone();
    assert_eq!(frame.layers.len(), 3, "two splits and what lies over them");
    for (layer, [from, to]) in frame.layers.iter().zip([[0.0, 824.0], [824.0, 1_648.0]]) {
        let range = layer.quads.start as usize..layer.quads.end as usize;
        let quads = frame.quads[range].iter();
        let rain: Vec<_> = quads
            .filter(|quad| quad.paint == Paint::Rain as u32)
            .collect();
        assert!(rain.len() > 100, "{}", rain.len());
        for quad in rain {
            let [left, top, wide, high] = quad.place;
            assert!(left >= from && left + wide <= to, "{:?}", quad.place);
            assert!(top >= 0.0 && top + high <= 532.0, "{:?}", quad.place);
        }
    }
}

/// Of the pixels that are bright enough to have a colour: how many there are, and how many have not the colour the
/// letters have, which is told by the order of their red, green and blue.
fn tints(picture: &Picture, order: [usize; 3]) -> (usize, usize) {
    let (mut bright, mut wrong) = (0, 0);
    for y in STRIP..picture.height {
        for x in 0..picture.width {
            let pixel = picture.at(x, y);
            if pixel[..3].iter().all(|part| *part < 40) {
                continue;
            }
            bright += 1;
            let [most, middle, least] = order.map(|part| u32::from(pixel[part]));
            // Rounding may turn two that are nearly the same around.
            wrong += usize::from(most + 2 < middle || middle + 2 < least);
        }
    }
    (bright, wrong)
}

#[test]
fn rain_and_fire_have_the_colour_of_the_letters_at_any_clearness_of_the_glass() {
    let (red, green, blue) = (0, 1, 2);
    for clearness in ["0.0", "0.5", "1.0"] {
        let settings =
            format!("background_opacity = {clearness}\nrain = 1.0\nidle_rain_secs = 0\nglow = 1.0");
        let (mut table, glass) = two(&settings);
        let first = picture(&mut table, &glass);
        let (bright, wrong) = tints(&first, [blue, green, red]);
        assert!(bright > 5_000, "{clearness}: {bright}");
        assert_eq!(wrong, 0, "{clearness}: of {bright} not blue");
        let (_, wrong) = tints(&first, [green, blue, red]);
        assert!(wrong > 1_000, "the test can tell blue from green");
        // Where nothing else is there is as much as the glass lets through.
        let clearest = first.bytes.chunks(4).map(|pixel| pixel[3]).min().unwrap();
        let wanted: f32 = clearness.parse::<f32>().unwrap() * 255.0;
        assert!((f32::from(clearest) - wanted).abs() <= 1.0, "{clearest}");
        table.cmd('l');
        table.cmd('1');
        table.cmd('l');
        let second = picture(&mut table, &glass);
        let (bright, wrong) = tints(&second, [green, blue, red]);
        assert!(bright > 5_000 && wrong == 0, "{clearness}: {wrong}");
    }
}

/// Nothing that moves or glows, so that a pixel has the very colour of what is there.
const PLAIN: &str = "effects = \"clean\"\nrain = 0.0\nmonster_moves = false\ndecode_ms = 0\nstreak_ms = 0\nidle_rain_secs = 0\nnotice_secs = 1\nfire_width = 0";
/// Where the parts of a window with three of them begin and end.
const THIRDS: [std::ops::Range<usize>; 3] = [0..824, 824..1_648, 1_648..2_472];

/// Three splits, each with its monster at the prompt.
fn three(settings: &str) -> (Table, Glass) {
    let (mut table, glass) = two(settings);
    table.split();
    for index in 0..3 {
        table.show(index, &["", "", &format!("{MARK}     >>> ls")]);
    }
    (table, glass)
}

#[test]
fn what_is_changed_in_one_split_leaves_the_others_as_they_are() {
    let (mut table, glass) = three(PLAIN);
    let shift = Mods::CMD.with(Mods::SHIFT);
    let option = Mods::CMD.with(Mods::OPTION);
    let changes = [
        ("colour", 'l', Mods::CMD),
        ("background", 'l', shift),
        ("monster", 'm', Mods::CMD),
        ("darker", '[', Mods::CMD),
        ("clearer", ']', Mods::CMD),
        ("solid", 'g', Mods::CMD),
        ("fainter letters", '[', option),
    ];
    for (place, own) in THIRDS.into_iter().enumerate() {
        table.click([(own.start + 100) as f32, 400.0]);
        for (what, key, mods) in changes {
            let before = picture(&mut table, &glass);
            table.press(Key::Char(key), "", mods);
            let after = picture(&mut table, &glass);
            let (first, last) = changed(&before, &after).unwrap();
            // The line between two of them is one pixel wide, and lies on the edge.
            assert!(
                first + 1 >= own.start && last <= own.end,
                "{place} {what}: {first} {last}"
            );
            // Above the title too, up to the edge of the window.
            for (other, room) in THIRDS.into_iter().enumerate() {
                let same = room.clone().all(|x| before.at(x, 1) == after.at(x, 1));
                assert!(same || other == place, "{place} {what}: {other}");
            }
        }
    }
    let looks = [1, 2, 3].map(|number| table.desk.terminal(number).unwrap().look);
    assert!(looks.iter().all(|look| look.letters.code() == "#00ff41"));
}

#[test]
fn a_solid_split_beside_a_clear_one_has_its_background_to_its_edge_and_to_the_top() {
    let (mut table, glass) = three(PLAIN);
    // The first one solid and green, the second as clear as glass, the third half clear and blue.
    let shift = Mods::CMD.with(Mods::SHIFT);
    let steps: [(char, &[char], usize); 3] =
        [('1', &['g'], 1), ('2', &[']'; 10], 0), ('3', &['['; 1], 2)];
    for (number, keys, backgrounds) in steps {
        table.cmd(number);
        keys.iter().for_each(|key| table.cmd(*key));
        for _ in 0..backgrounds {
            table.press(Key::Char('l'), "L", shift);
        }
    }
    let picture = picture(&mut table, &glass);
    let levels = [1, 2, 3].map(|number| {
        let look = table.desk.terminal(number).unwrap().look;
        look.background_level.target()
    });
    assert_eq!((levels[0], levels[1]), (1.0, 0.0));
    assert!(levels[2] > 0.4 && levels[2] < 0.6, "{levels:?}");
    // The picture holds each colour already times its alpha.
    let part = |part: u8| f32::from(part) * levels[2];
    let wanted = [
        [0.0, 26.0, 8.0, 255.0],
        [0.0; 4],
        [0x0a, 0x0d, 0x1f, 255].map(part),
    ];
    // Two pixels from each edge, on the first row of the window and far below the letters.
    for (room, wanted) in THIRDS.into_iter().zip(wanted) {
        for x in [room.start + 2, room.start + 100, room.end - 3] {
            for y in [0, 2, 300, 529] {
                let pixel = picture.at(x, y);
                let near = pixel.iter().zip(wanted);
                let is_near = near
                    .clone()
                    .all(|(one, other)| (f32::from(*one) - other).abs() <= 1.0);
                assert!(is_near, "{x} {y}: {pixel:?}, not {wanted:?}");
            }
        }
    }
    let shadow = |table: &Table| {
        let mut orders = table.orders.iter().rev();
        orders
            .find(|order| matches!(order, Order::Shadow(_)))
            .copied()
    };
    assert_eq!(shadow(&table), Some(Order::Shadow(false)));
    // Only when all of them are solid the window throws one.
    table.cmd('2');
    table.cmd('g');
    table.pass(Duration::from_secs(1));
    assert_eq!(
        shadow(&table),
        Some(Order::Shadow(false)),
        "the third is still clear"
    );
    table.cmd('3');
    table.cmd('g');
    table.pass(Duration::from_secs(1));
    assert_eq!(shadow(&table), Some(Order::Shadow(true)));
}
