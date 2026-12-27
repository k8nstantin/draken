//! The picture of a terminal on the called drum shows its cluster in its real shape, also when that is an odd one.

use std::time::Duration;

use draken::frame::{Paint, Quad};
use draken::keys::{Key, Mods};

use super::drum::{cards, quads};
use super::support::table::Table;

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
const BOTH: Mods = Mods::CMD.with(Mods::OPTION);
const SECOND: Duration = Duration::from_secs(1); // constant: some frames
/// The picture in the middle of the drum on the screen of the test: left, top, width and height in pixels.
const PICTURE: [f32; 4] = [745.0, 544.0, 1_071.0, 612.0];

/// A step of the operator: a split towards a side, or the selection goes to the place at a side.
#[derive(Clone, Copy)]
enum Step {
    Split(Key2),
    Go(Key2),
}

/// A side, as the arrow key of it.
#[derive(Clone, Copy)]
enum Key2 {
    Left,
    Right,
    Up,
    Down,
}

impl Key2 {
    const fn key(self) -> Key {
        match self {
            Self::Left => Key::Left,
            Self::Right => Key::Right,
            Self::Up => Key::Up,
            Self::Down => Key::Down,
        }
    }
}

/// The rooms of the cluster that these steps make, as its picture in the middle of the called drum has them: each a
/// left, top, width and height in pixels, the main one first.
fn rooms(steps: &[Step]) -> Vec<[f32; 4]> {
    let mut table = Table::new("");
    for step in steps {
        match *step {
            Step::Split(side) => table.press(side.key(), "", SHIFTED),
            Step::Go(side) => table.press(side.key(), "", BOTH),
        }
        table.settle();
    }
    table.press(Key::Char('D'), "D", SHIFTED);
    table.press(Key::Down, "", Mods::NONE);
    table.pass(2 * SECOND);
    let frame = table.over_frame();
    let cards = cards(&frame);
    let (_, layer) = cards.last().expect("the picture in the middle");
    let dark = table.desk.terminal(1).unwrap().look.background;
    let ground = Quad::plain([0.0; 4], dark, 255, Paint::Always).ink;
    let grounds = quads(&frame, layer)
        .iter()
        .filter(|quad| quad.ink == ground);
    grounds.map(|quad| quad.place).collect()
}

/// At which place each room stands, counted in rooms from the main one: across and down. It fails when a room is not
/// inside the picture, when two are not equally large, and when one lies on another.
fn shape(rooms: &[[f32; 4]]) -> Vec<[f32; 2]> {
    let [main_left, main_top, wide, high] = rooms[0];
    let [left, top, across, down] = PICTURE;
    for (index, room) in rooms.iter().enumerate() {
        assert_eq!(room[2..], [wide, high], "as large as the main one");
        let inside = room[0] >= left
            && room[1] >= top
            && room[0] + wide <= left + across
            && room[1] + high <= top + down;
        assert!(inside, "inside the picture: {room:?}");
        for other in &rooms[..index] {
            let apart = (room[0] - other[0]).abs() >= wide || (room[1] - other[1]).abs() >= high;
            assert!(apart, "{room:?} lies on {other:?}");
        }
    }
    let at = |room: &[f32; 4]| {
        [
            ((room[0] - main_left) / wide).round(),
            ((room[1] - main_top) / high).round(),
        ]
    };
    rooms.iter().map(at).collect()
}

#[test]
fn a_plus_of_five_has_a_room_at_each_side_of_the_main_one_and_none_in_the_corners() {
    use Key2::{Down, Left, Right, Up};
    let rooms = rooms(&[
        Step::Split(Right),
        Step::Go(Left),
        Step::Split(Left),
        Step::Go(Right),
        Step::Split(Up),
        Step::Go(Down),
        Step::Split(Down),
    ]);
    assert_eq!(
        shape(&rooms),
        [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, -1.0], [0.0, 1.0]],
        "five rooms, and no sixth"
    );
}

#[test]
fn an_angle_a_row_and_a_column_keep_their_shape() {
    use Key2::{Down, Left, Right};
    let angle = rooms(&[Step::Split(Right), Step::Go(Left), Step::Split(Down)]);
    assert_eq!(shape(&angle), [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    let row = rooms(&[Step::Split(Right), Step::Split(Right), Step::Split(Right)]);
    assert_eq!(
        shape(&row),
        [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]]
    );
    let column = rooms(&[Step::Split(Down), Step::Split(Down)]);
    assert_eq!(shape(&column), [[0.0, 0.0], [0.0, 1.0], [0.0, 2.0]]);
    // The row is as wide as the picture of 1071 pixels lets it be, and its rooms keep the shape of a terminal.
    let [_, _, wide, high] = row[0];
    assert_eq!([wide, high].map(f32::round), [266.0, 172.0]);
}
