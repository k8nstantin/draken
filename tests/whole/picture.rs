//! What is on the screen, read back from the real graphics chip.

use std::time::{Duration, Instant};

use draken::compose::{Scene, View, compose};
use draken::config::{Config, Effects};
use draken::decode::Decode;
use draken::frame::{Canvas, Frame};
use draken::mood::Mood;
use draken::palettes::table;
use draken::rain::Clock;
use draken::screen::{Cell, Cursor, CursorForm, Screen};
use draken::shape::OneOf;
use draken::sheet::{Plate, Sheet};
use draken::stack::Place;
use draken::stock::Stock;
use draken::store::Fonts;
use draken::theme::{Colour, Ink, Palette};

use super::support::chip::{Chip, Picture};
use super::support::page::{LAYOUT, PRINT, room, site};
use super::support::table::Blocks;
use super::support::text::screen;

const GREEN: Colour = Colour::hex(0x00_ff_41);
const SIZE: [u32; 2] = [424, 292];

/// One terminal of a test picture: its screen, its letters and background, and how solid they are.
struct One<'a> {
    screen: &'a Screen,
    letters: (Colour, f32),
    background: (Colour, f32),
}

impl<'a> One<'a> {
    fn new(screen: &'a Screen, letters: f32, background: f32) -> Self {
        Self {
            screen,
            letters: (GREEN, letters),
            background: (Colour::BLACK, background),
        }
    }

    fn view(&self, index: usize, decode: &'a Decode) -> View<'a> {
        View {
            number: u8::try_from(index + 1).unwrap(),
            room: room(),
            site: site(),
            print: PRINT,
            calls: false,
            screen: self.screen,
            edition: None,
            decode: Some(decode),
            letters: self.letters.0,
            background: self.background.0,
            palette: draken::theme::Palette::Draken,
            letters_level: self.letters.1,
            background_level: self.background.1,
            mood: Mood::Ready,
            title: "",
        }
    }
}

struct Painting {
    chip: Chip,
    stock: Stock,
    config: Config,
    decode: Decode,
    now: Instant,
    sheets: Vec<Sheet>,
}

impl Painting {
    fn new() -> Self {
        let mut config = Config {
            rain: 0.0,
            effects: Effects::Clean,
            monster_moves: false,
            ..Config::default()
        };
        config.cursor_floor = 0.3;
        let mut fonts = Blocks(Vec::new());
        fonts.set("", 1.2);
        Self {
            chip: Chip::new(SIZE),
            stock: Stock::new(300),
            config,
            decode: Decode::default(),
            now: Instant::now(),
            sheets: Vec::new(),
        }
    }

    fn paint(&mut self, ones: &[One<'_>], places: Vec<Place>) -> Picture {
        let scene = Scene {
            config: &self.config,
            layout: LAYOUT,
            now: self.now,
            time: Duration::from_secs(5), // constant: any moment
            views: ones
                .iter()
                .enumerate()
                .map(|(index, one)| one.view(index, &self.decode))
                .collect(),
            selected: places
                .iter()
                .rfind(|place| place.melt < 1.0)
                .map(|place| place.number),
            split: false,
            own: PRINT,
            places,
            streak: None,
            rain: Clock::default(),
            idle: 0.0,
            glitch: (0.0, 0),
            in_front: true,
            notice: None,
            sheets: &self.sheets,
            near: None,
            calling: None,
        };
        let mut frame = Frame::default();
        let mut fonts = Blocks(Vec::new());
        if compose(&scene, &mut self.stock, &mut fonts, &mut frame).is_err() {
            self.stock.empty();
            assert!(compose(&scene, &mut self.stock, &mut fonts, &mut frame).is_ok());
        }
        self.chip.keep(&self.stock.letters.take_uploads());
        self.chip.show(&frame).unwrap();
        self.chip.read()
    }

    fn one(&mut self, screen: &Screen, letters: f32, background: f32) -> Picture {
        self.paint(&[One::new(screen, letters, background)], vec![front(1)])
    }
}

const fn front(number: u8) -> Place {
    Place {
        number,
        depth: 0.0,
        melt: 0.0,
        presence: 1.0,
    }
}

/// The middle of a cell in pixels.
const fn middle(column: usize, row: usize) -> (usize, usize) {
    (12 + column * 10 + 5, 40 + row * 20 + 10)
}

fn at(picture: &Picture, column: usize, row: usize) -> [u8; 4] {
    let (x, y) = middle(column, row);
    picture.at(x, y)
}

#[test]
fn a_clear_background_leaves_the_letters_and_nothing_else() {
    let shown = screen(40, 12, &["", "a"]);
    let mut painting = Painting::new();
    let clear = painting.one(&shown, 1.0, 0.0);
    assert_eq!(
        at(&clear, 0, 1),
        [0, 255, 65, 255],
        "a letter keeps its full colour"
    );
    assert_eq!(
        at(&clear, 20, 8),
        [0, 0, 0, 0],
        "a cell without a letter is not there"
    );
    let solid = painting.one(&shown, 1.0, 1.0);
    assert_eq!(
        (at(&solid, 0, 1), at(&solid, 20, 8)),
        ([0, 255, 65, 255], [0, 0, 0, 255])
    );
    let glass = painting.one(&shown, 1.0, 0.38);
    let [.., alpha] = at(&glass, 20, 8);
    assert_eq!((at(&glass, 0, 1), alpha), ([0, 255, 65, 255], 97));
}

#[test]
fn letters_go_too_but_never_the_cursor() {
    let shown = screen(40, 12, &["", "abc"]);
    let mut painting = Painting::new();
    let gone = painting.one(&shown, 0.0, 0.0);
    assert_eq!(at(&gone, 1, 1), [0; 4]);
    let [red, green, blue, alpha] = at(&gone, 3, 1);
    assert_eq!(
        (red, alpha),
        (0, 77),
        "the cursor at cursor_floor, 0.3 of 255"
    );
    assert!(
        (76..=77).contains(&green) && (19..=20).contains(&blue),
        "{green} {blue}"
    );
    let half = painting.one(&shown, 0.5, 0.0);
    assert_eq!(
        at(&half, 1, 1)[1],
        128,
        "half of the green, over its dark halo"
    );
}

#[test]
fn a_solid_program_background_stays_when_the_terminals_own_goes() {
    let mut shown = screen(40, 12, &[]);
    shown.cells[40 * 3] = Cell {
        paper: Ink::Exact(Colour::hex(0x20_40_60)),
        ..Cell::EMPTY
    };
    let picture = Painting::new().one(&shown, 1.0, 0.0);
    assert_eq!(at(&picture, 0, 3), [0x20, 0x40, 0x60, 255]);
}

#[test]
fn a_letter_store_that_was_emptied_gives_the_same_picture() {
    let lines: Vec<String> = (0..10)
        .map(|row| {
            (0..40)
                .filter_map(|column| char::from_u32(0x4e00 + row * 40 + column))
                .collect()
        })
        .collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let few = screen(40, 12, &lines[..5]);
    let mut painting = Painting::new();
    let before = painting.one(&few, 1.0, 0.5);
    for half in [&lines[5..], &lines[..5], &lines[2..8]] {
        painting.one(&screen(40, 12, half), 1.0, 0.5);
    }
    assert!(painting.one(&few, 1.0, 0.5) == before);
}

#[test]
fn a_dissolve_ends_as_the_next_terminal_in_front() {
    let (one, two) = (
        screen(40, 12, &["first", "terminal"]),
        screen(40, 12, &["", "the second"]),
    );
    let mut painting = Painting::new();
    painting.config.rain = 0.45;
    let ones = [
        One::new(&one, 1.0, 0.7),
        One {
            letters: (Colour::hex(0x4f_d8_ff), 1.0),
            ..One::new(&two, 1.0, 0.7)
        },
    ];
    let place = |number, depth, melt| Place {
        number,
        depth,
        melt,
        presence: 1.0,
    };
    let melted = painting.paint(&ones, vec![place(2, 0.0, 0.0), place(1, 0.0, 1.0)]);
    let next = painting.paint(&ones, vec![place(2, 0.0, 0.0)]);
    let half = painting.paint(&ones, vec![place(2, 0.5, 0.0), place(1, 0.0, 0.5)]);
    assert!(melted == next, "nothing of the first is left");
    assert!(half != next);
}

#[test]
fn the_cell_under_the_mouse_is_the_one_that_is_drawn_there() {
    let mut painting = Painting::new();
    painting.config.effects = Effects::Full;
    for (column, row) in [(0, 0), (39, 0), (0, 11), (39, 11), (20, 6), (3, 9)] {
        let mut shown = screen(40, 12, &[]);
        shown.cursor = Some(Cursor {
            column,
            row,
            form: CursorForm::Block,
        });
        let picture = painting.one(&shown, 1.0, 1.0);
        shown.cursor = None;
        let without = painting.one(&shown, 1.0, 1.0);
        let spots = (0..picture.height).flat_map(|y| (0..picture.width).map(move |x| (x, y)));
        let lights = |x: usize, y: usize| picture.at(x, y)[1].abs_diff(without.at(x, y)[1]) > 100;
        let lit: Vec<_> = spots.filter(|(x, y)| lights(*x, *y)).collect();
        assert!(!lit.is_empty(), "{column} {row}");
        let mean = |values: Vec<usize>| {
            f32::from(u16::try_from(values.iter().sum::<usize>() / values.len()).unwrap())
        };
        let mouse = [
            mean(lit.iter().map(|(x, _)| *x).collect()),
            mean(lit.iter().map(|(_, y)| *y).collect()),
        ];
        let place = LAYOUT.seen(mouse, draken::curve::BULGE);
        let spot = room().spot(place);
        assert_eq!((spot.column, spot.row), (column, row));
    }
}

#[test]
fn a_glow_is_light_around_the_letters_and_clean_is_none() {
    let shown = screen(40, 12, &["", "", "", "    aaaa"]);
    let mut painting = Painting::new();
    let beside = |picture: &Picture| {
        let (x, y) = middle(6, 3);
        picture.at(x, y + 16)[1]
    };
    let clean = painting.one(&shown, 1.0, 1.0);
    painting.config.effects = Effects::Glow;
    let glow = painting.one(&shown, 1.0, 1.0);
    assert_eq!(beside(&clean), 0);
    assert!(beside(&glow) > 10, "{}", beside(&glow));
    painting.config.glow = 3.0;
    let strong = painting.one(&shown, 1.0, 1.0);
    assert!(
        beside(&strong) > beside(&glow) * 2,
        "{} {}",
        beside(&strong),
        beside(&glow)
    );
    painting.config.glow = 0.0;
    let none = painting.one(&shown, 1.0, 1.0);
    for x in 0..424 {
        assert_eq!(none.at(x, 110), clean.at(x, 110), "{x}: no glow is clean");
    }
    painting.config.glow = 1.0;
    painting.config.effects = Effects::Full;
    assert_eq!(
        painting.one(&shown, 1.0, 0.0).at(0, 0),
        [0, 0, 0, 255],
        "outside the glass it is black"
    );
}

/// How far two colours are from each other, in the part that differs most.
fn apart(one: [u8; 4], other: Colour) -> u8 {
    let [red, green, blue, _] = one;
    let parts = [(red, other.red), (green, other.green), (blue, other.blue)];
    let by = parts.map(|(one, other)| one.abs_diff(other));
    by.into_iter().max().unwrap()
}

/// A terminal in a palette, with a row of letters; each letter of this test fills its cell.
fn in_palette(painting: &mut Painting, palette: Palette, glow: f32) -> Picture {
    let shown = screen(40, 12, &["", "", "", "    a a a a a a a a"]);
    let of = table(palette);
    let one = One {
        letters: (of.letters, 1.0),
        background: (of.background, 1.0),
        ..One::new(&shown, 1.0, 1.0)
    };
    painting.config.effects = Effects::Glow;
    painting.config.glow = glow;
    painting.paint(&[one], vec![front(1)])
}

#[test]
fn each_palette_has_the_ground_of_its_table_and_letters_in_their_colour_whatever_the_glow_is() {
    let mut painting = Painting::new();
    for (name, palette) in Palette::ALL {
        let of = table(*palette);
        for glow in [0.0, 1.0, 3.0] {
            let picture = in_palette(&mut painting, *palette, glow);
            let ground = at(&picture, 30, 10);
            assert!(
                apart(ground, of.background) <= 2,
                "{name} {glow}: {ground:?}"
            );
            // A letter is at least as far from its ground as without a glow, less a tenth.
            let letter = at(&picture, 4, 3);
            let [red, green, blue, _] = letter;
            let seen = Colour { red, green, blue };
            let far = |one: Colour| one.bright().abs_diff(of.background.bright());
            assert!(
                far(seen) * 10 >= far(of.letters) * 9,
                "{name} {glow}: {letter:?}"
            );
        }
    }
}

#[test]
fn dark_letters_on_a_bright_ground_do_not_shine_and_bright_ones_do() {
    let mut painting = Painting::new();
    // Between two letters of the row, where the glow is strongest.
    let between = |painting: &mut Painting, palette, glow| {
        let picture = in_palette(painting, palette, glow);
        at(&picture, 9, 3)
    };
    let light = Palette::SolarizedLight;
    let paper = table(light).background;
    for glow in [1.0, 3.0] {
        let seen = between(&mut painting, light, glow);
        assert!(apart(seen, paper) <= 2, "{glow}: {seen:?}");
    }
    let dark = between(&mut painting, Palette::SolarizedDark, 1.0);
    assert!(
        apart(dark, table(Palette::SolarizedDark).background) > 20,
        "{dark:?}"
    );
}

#[test]
fn a_ground_that_a_program_asked_for_keeps_its_colour_in_the_glow_and_throws_no_light() {
    let mut shown = screen(40, 12, &[]);
    let amber = Colour::hex(0xff_b0_00);
    for column in 10..20 {
        shown.cells[40 * 3 + column] = Cell {
            paper: Ink::Exact(amber),
            ..Cell::EMPTY
        };
    }
    let mut painting = Painting::new();
    painting.config.effects = Effects::Glow;
    painting.config.glow = 3.0;
    let picture = painting.one(&shown, 1.0, 1.0);
    assert_eq!(at(&picture, 15, 3), [0xff, 0xb0, 0x00, 255]);
    let (x, y) = middle(15, 3);
    assert_eq!(
        picture.at(x, y + 14),
        [0, 0, 0, 255],
        "and beside it is black"
    );
}

/// A sheet of 100 by 80 pixels with a second ground at its right, over white, where a point is a pixel.
fn sheet_on_white() -> (Sheet, Picture) {
    let shown = screen(40, 12, &[]);
    let white = One {
        background: (Colour::WHITE, 1.0),
        ..One::new(&shown, 1.0, 1.0)
    };
    let plate = Plate {
        ground: Colour::hex(0x20_30_40),
        line: Colour::hex(0x80_90_a0),
    };
    let mut sheet = Sheet::on([150.0, 90.0, 100.0, 80.0], plate);
    sheet.lay_beside([250.0, 110.0, 60.0, 60.0], plate);
    let mut painting = Painting::new();
    painting.sheets = vec![sheet.clone()];
    let picture = painting.paint(&[white], vec![front(1)]);
    (sheet, picture)
}

#[test]
fn a_sheet_has_round_corners_and_no_shadow_lies_on_it() {
    let (sheet, picture) = sheet_on_white();
    let is_plate = |pixel: [u8; 4]| pixel[2] > pixel[0] + 8;
    for (x, y) in [
        (150, 90),
        (249, 90),
        (150, 169),
        (249, 169),
        (309, 110),
        (309, 169),
    ] {
        assert!(!is_plate(picture.at(x, y)), "the corner at {x} {y}");
        assert!(
            sheet.holds([x as f32, y as f32]),
            "and a click there is on the sheet"
        );
    }
    assert_eq!(picture.at(200, 90), [0x80, 0x90, 0xa0, 255], "the line");
    // The grounds have their one colour up to their lines, also where one stands beside the other.
    for (x, y) in [
        (151, 130),
        (248, 130),
        (200, 91),
        (200, 168),
        (251, 140),
        (308, 140),
        (280, 168),
    ] {
        assert_eq!(picture.at(x, y), [0x20, 0x30, 0x40, 255], "{x} {y}");
    }
}

#[test]
fn the_shadow_of_a_sheet_is_soft_and_ends_after_34_points() {
    let (_, picture) = sheet_on_white();
    // Below the sheet it is darkest, and gone 34 points outside of a place that is 12 points lower.
    let below: Vec<u8> = (170..220).map(|y| picture.at(200, y)[0]).collect();
    assert!((120..=140).contains(&below[0]), "{below:?}");
    assert!(below.is_sorted(), "{below:?}");
    assert_eq!(
        below[46..],
        [255; 4],
        "gone after 12 and 34 points: {below:?}"
    );
    assert!(
        below.windows(2).all(|two| two[1] - two[0] <= 12),
        "no edge: {below:?}"
    );
    let left: Vec<u8> = (110..150).rev().map(|x| picture.at(x, 140)[0]).collect();
    assert!(
        left[0] < 180 && left[34..].iter().all(|part| *part == 255),
        "{left:?}"
    );
    assert_eq!(picture.at(200, 67)[0], 255, "nothing 22 points above it");
}
