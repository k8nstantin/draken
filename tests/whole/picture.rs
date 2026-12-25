//! What is on the screen, read back from the real graphics chip.

use std::time::{Duration, Instant};

use draken::compose::{Scene, Strip, View, compose};
use draken::config::{Config, Effects, Kind};
use draken::decode::Decode;
use draken::frame::{Canvas, Frame};
use draken::layout::{Crowd, Under};
use draken::mood::Mood;
use draken::rain::Clock;
use draken::screen::{Cell, Cursor, CursorForm, Screen};
use draken::stack::Place;
use draken::stock::Stock;
use draken::store::Fonts;
use draken::theme::{Colour, Ink};

use super::support::chip::{Chip, Picture};
use super::support::page::{LAYOUT, PRINT};
use super::support::table::Blocks;
use super::support::text::screen;

const GREEN: Colour = Colour::hex(0x00_ff_41);
const SIZE: [u32; 2] = [424, 280];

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
            room: LAYOUT.whole(PRINT.cell),
            print: PRINT,
            calls: false,
            screen: self.screen,
            edition: None,
            decode: Some(decode),
            letters: self.letters.0,
            background: self.background.0,
            letters_level: self.letters.1,
            background_level: self.background.1,
            kind: Kind::Skull,
            mood: Mood::Ready,
            since_key: Duration::MAX,
            before: None,
        }
    }
}

struct Painting {
    chip: Chip,
    stock: Stock,
    config: Config,
    decode: Decode,
    now: Instant,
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
            lines: Vec::new(),
            strip: Strip::default(),
            badges: Vec::new(),
            roll: None,
            own: PRINT,
            places,
            streak: None,
            rain: Clock::default(),
            idle: 0.0,
            glitch: (0.0, 0),
            in_front: true,
            notice: None,
            sheets: &[],
            near: None,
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
    (12 + column * 10 + 5, 28 + row * 20 + 10)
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
        let under = LAYOUT.under(mouse, draken::curve::BULGE, &Crowd::default());
        let Under::Below(place) = under else {
            panic!("{column} {row}: {under:?}");
        };
        let spot = LAYOUT.whole(PRINT.cell).spot(place);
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
        assert_eq!(none.at(x, 98), clean.at(x, 98), "{x}: no glow is clean");
    }
    painting.config.glow = 1.0;
    painting.config.effects = Effects::Full;
    assert_eq!(
        painting.one(&shown, 1.0, 0.0).at(0, 0),
        [0, 0, 0, 255],
        "outside the glass it is black"
    );
}
