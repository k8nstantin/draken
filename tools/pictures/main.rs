//! Draws the pictures of the README: windows of Draken with a made-up session, on a plain dark ground.
//!
//! tools/pictures/draw.py builds it and runs it. It uses the desk of the tests, with the real fonts of the Mac and the
//! real graphics chip, at two pixels for a point. With the word film it draws the film instead, which is in film.rs.

#![allow(dead_code)]

#[path = "../../../tools/pictures/film.rs"]
mod film;
#[path = "../../../tools/pictures/programs.rs"]
mod programs;
#[path = "../../../tests/whole/support/mod.rs"]
mod support;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use std::{env, fs};

use draken::desk::Order;
use draken::error::Error;
use draken::frame::{Canvas, Frame};
use draken::keys::{Key, Mods};
use draken::letters::MacFonts;
use draken::mouse::Button;
use draken::phone::face::{Face, Qr, Stands};
use draken::prompt::{CELLS, MARK};
use draken::screen::{Cell, Cursor, CursorForm, Screen, Style};
use draken::store::{Fonts, Upload};
use draken::theme::Ink;
use draken::turn::Shows;
use support::chip::{Chip, Picture};
use support::table::Table;
use support::world::World;

/// Pixels of a point.
const SCALE: u32 = 2;
/// The corner of a window of the Mac, in pixels.
const CORNER: f32 = 20.0;
/// The room around a window, left and above it.
const GROUND: [usize; 2] = [60, 50];

const BUILDER: &str = include_str!("builder.txt");
const REVIEWER: &str = include_str!("reviewer.txt");
const AGENT: &str = include_str!("agent.txt");
const TESTS: &str = include_str!("tests.txt");
const LOGS: &str = include_str!("logs.txt");
const CODE: &str = include_str!("code.txt");

fn main() {
    let into = env::args()
        .nth(1)
        .expect("the folder for the pictures, or film");
    if into == "film" {
        return film::story::draw();
    }
    let save = |ground: Ground, name: &str| ground.save(&format!("{into}/{name}.bmp"));

    // A split is as large as the terminal it comes from: the window grows to three of them.
    let mut window = Window::new([414, 560], 0.75, 14.0);
    window.stands(HOME);
    window.beside(REVIEWER, &[(LEFT, BUILDER), (RIGHT, TESTS)]);
    window.table.says(1, "done");
    window.table.says(0, "needs-you");
    window.table.click([1200.0, 900.0]);
    save(alone(&window.picture(2.0)), "splits");

    window.table.desk.ask_about_all(window.table.now);
    save(alone(&window.picture(1.0)), "save");

    let mut behind = Window::new([900, 520], 0.85, 14.0);
    behind.show(0, LOGS);
    let mut front = Window::new([900, 520], 0.3, 15.0);
    front.show(0, CODE);
    let mut ground = Ground::new([2600, 1600]);
    ground.lay(&behind.picture(2.0), GROUND);
    ground.lay(&front.picture(2.0), [740, 500]);
    save(ground, "see-through");

    let mut window = Window::new([500, 640], 0.75, 14.0);
    window.stands(AT_LEFT);
    window.beside(AGENT, &[(RIGHT, CODE)]);
    window.table.pass(Duration::from_secs(1));
    window.table.right_click([1130.0, 330.0]);
    save(alone(&window.picture(1.0)), "menu");

    window.table.press(Key::Escape, "", Mods::NONE);
    window.table.cmd(',');
    save(alone(&window.picture(1.0)), "settings");

    let mut called = Called::new();
    save(called.picture(), "drum");
    // Not for the README: the one menu on the front of the drum and on the picture of a terminal, the picture of a
    // cluster in the middle, and the drum on its flight, to look at.
    called.menu();
    save(called.picture(), "drum-menu-front");
    called.window.table.press(Key::Escape, "", Mods::NONE);
    called.window.table.press(Key::Down, "", Mods::NONE);
    save(called.picture(), "drum-cluster");
    called.menu();
    save(called.picture(), "drum-menu-terminal");
    called.window.table.press(Key::Escape, "", Mods::NONE);
    called.window.table.press(Key::Escape, "", Mods::NONE);
    called.call();
    called.window.table.pass(Duration::from_millis(350));
    save(called.picture(), "drum-flight");
    called.window.table.pass(Duration::from_secs(2));
    called.window.table.press(Key::Return, "\r", Mods::NONE);
    save(called.picture(), "drum-said");
    // The card of the phone: with a code to scan, and once a phone is paired.
    for (name, face) in cards_of_the_phone() {
        called.wireless(face);
        save(called.picture(), name);
    }
}

fn cards_of_the_phone() -> [(&'static str, Face); 5] {
    let letters = format!(
        "https://k8nstantin.github.io/draken/phone/#1:192.168.100.200:47365:a-mac-with-a-name.local:{:A<43}:{:B<22}",
        "", ""
    );
    let code = Qr::of(&letters).expect("a code");
    let qr = Arc::new(code);
    let paired = |first: &str, says: &str| Face::Paired {
        first: first.to_owned(),
        says: says.to_owned(),
    };
    [
        ("drum-hint", Face::Hint(Arc::clone(&qr))),
        ("drum-code", Face::Code(Arc::clone(&qr))),
        ("drum-over", Face::Over),
        ("drum-paired", paired("Pixel 9", "Connected")),
        (
            "drum-several",
            paired("2 of 3 connected", "Galaxy S24, Tab S9"),
        ),
    ]
}

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
const BOTH: Mods = Mods::CMD.with(Mods::OPTION);
/// The key that makes a split at one side of the main terminal, and the key that leads back to the main one.
type Side = [(Key, Mods); 2];
const LEFT: Side = [(Key::Left, SHIFTED), (Key::Right, BOTH)];
const RIGHT: Side = [(Key::Right, SHIFTED), (Key::Left, BOTH)];
/// The screen that the called drum is drawn on, in points, and where the main terminal stands on it.
const SCREEN: [f32; 4] = [0.0, 0.0, 1_600.0, 1_000.0];
const HOME: [f32; 2] = [590.0, 360.0];
/// Where a window stands that gets a split at its right alone.
const AT_LEFT: [f32; 2] = [80.0, 200.0];

/// The called drum over a session of three terminals: one with a split at each of its sides, one with a split at its
/// right and one below it, and one alone.
struct Called {
    window: Window,
    over: Glass,
}

impl Called {
    fn new() -> Self {
        let mut window = Window::new([420, 280], 0.85, 12.0);
        window.stands(HOME);
        // A split, and back to the main one for the next.
        let plus = [
            (Key::Right, SHIFTED),
            (Key::Left, BOTH),
            (Key::Left, SHIFTED),
            (Key::Right, BOTH),
            (Key::Up, SHIFTED),
            (Key::Down, BOTH),
            (Key::Down, SHIFTED),
        ];
        let angle = [
            (Key::Right, SHIFTED),
            (Key::Left, BOTH),
            (Key::Down, SHIFTED),
        ];
        window.steps(&plus);
        window.table.cmd('t');
        window.table.settle();
        window.steps(&angle);
        window.table.cmd('t');
        window.table.settle();
        let texts = [
            BUILDER, REVIEWER, TESTS, AGENT, CODE, LOGS, CODE, TESTS, AGENT,
        ];
        for (index, text) in texts.iter().enumerate() {
            window.show(index, text);
        }
        window.table.says(0, "done");
        window.table.says(1, "needs-you");
        window.table.cmd('1');
        window.table.settle();
        let pixels = [SCREEN[2], SCREEN[3]].map(|side| (side as u32) * SCALE);
        let over = Glass(Rc::new(RefCell::new(Chip::new(pixels))));
        let mut called = Self { window, over };
        called.call();
        called.window.table.pass(Duration::from_secs(2));
        called
    }

    /// Cmd Shift D. The window over the screen of the tests is paper, with a pixel for a point: here the chip paints
    /// it, at two pixels a point.
    fn call(&mut self) {
        let table = &mut self.window.table;
        table.press(Key::Char('D'), "D", SHIFTED);
        let pixels = [SCREEN[2], SCREEN[3]].map(|side| side * SCALE as f32);
        table.desk.take_over(Box::new(self.over.clone()));
        table.desk.over_framed(pixels, table.now);
    }

    /// The drum turns to the card of the phone, which shows this.
    fn wireless(&mut self, face: Face) {
        let table = &mut self.window.table;
        table.desk.phone_stands(&Stands { face, ..Stands::default() });
        table.pass(Duration::from_millis(300));
        while table.desk.drum().and_then(|drum| drum.chosen()) != Some(Shows::Phone) {
            table.press(Key::Down, "", Mods::NONE);
            table.pass(Duration::from_secs(1));
        }
    }

    /// The right button on the picture in the middle of the drum: the menu opens over it.
    fn menu(&mut self) {
        let table = &mut self.window.table;
        let middle = [SCREEN[2], SCREEN[3]].map(|side| side * SCALE as f32 / 2.0);
        table.desk.over_pressed(middle, Button::Right, table.now);
        table.pass(Duration::from_millis(300));
    }

    /// The screen as it is now: the window of the terminal in front, and over all of it the veil, the drum and its
    /// arrows.
    fn picture(&mut self) -> Ground {
        let window = self.window.picture(0.3);
        self.window.table.desk.over_spoiled();
        self.window.table.pass(Duration::from_millis(100));
        let over = self.over.0.borrow().read();
        let mut ground = Ground::new([over.width, over.height]);
        let [left, top, ..] = self.window.table.frame;
        ground.lay(
            &window,
            [left, top].map(|side| (side * SCALE as f32) as usize),
        );
        ground.cover(&over);
        ground
    }
}

/// The chip, for the desk that paints on it and for the eye that reads it.
#[derive(Clone)]
struct Glass(Rc<RefCell<Chip>>);

impl Canvas for Glass {
    fn resize(&mut self, width: u32, height: u32) {
        self.0.borrow_mut().resize(width, height);
    }

    fn begin(&mut self) -> Result<(), Error> {
        self.0.borrow_mut().begin()
    }

    fn keep(&mut self, uploads: &[Upload]) {
        self.0.borrow_mut().keep(uploads);
    }

    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        self.0.borrow_mut().show(frame)
    }
}

struct Window {
    table: Table,
    glass: Glass,
}

impl Window {
    /// A window of this size in points.
    fn new(points: [u32; 2], opacity: f32, font_size: f32) -> Self {
        let world = World::default();
        // Nothing sleeps, flickers or rains over the text while the picture is made.
        world.edit(&format!(
            "idle_rain_secs = 0\ndecode_ms = 0\nasleep_secs = 3600\nbackground_opacity = {opacity:?}\nfont_size = {font_size:?}"
        ));
        let mut table = Table::in_world(Arc::new(world));
        table.wait_for(|table| table.orders.iter().any(|one| matches!(one, Order::Open(_))));
        let pixels = points.map(|side| side * SCALE);
        let glass = Glass(Rc::new(RefCell::new(Chip::new(pixels))));
        let size = pixels.map(|side| side as f32);
        table
            .desk
            .take_canvas(Box::new(glass.clone()), size, SCALE as f32, table.now);
        let mut fonts = MacFonts::find();
        fonts.set("Menlo", 1.2);
        table.desk.take_fonts(Box::new(fonts), table.now);
        table.settle();
        Self { table, glass }
    }

    /// The window stands at this corner of the screen of the pictures, which has room for its splits around it.
    fn stands(&mut self, corner: [f32; 2]) {
        self.table.desk.stands_on(SCREEN);
        self.table.desk.moved(corner);
    }

    /// A main terminal with its text, and a split with its text at each of these sides; the main one is selected in
    /// the end. Each terminal counts as used, so that quitting asks.
    fn beside(&mut self, main: &str, sides: &[(Side, &str)]) {
        self.table.type_text("x");
        for ([split, back], _) in sides {
            self.steps(&[split.clone()]);
            self.table.type_text("x");
            self.steps(&[back.clone()]);
        }
        self.show(0, main);
        for (index, (_, text)) in sides.iter().enumerate() {
            self.show(index + 1, text);
        }
    }

    /// Keys that split and select, each when the one before has settled.
    fn steps(&mut self, keys: &[(Key, Mods)]) {
        for (key, mods) in keys {
            self.table.press(key.clone(), "", *mods);
            self.table.settle();
        }
    }

    fn show(&mut self, index: usize, text: &str) {
        let shell = self.table.shell(index);
        let mut strings = shell.lock().unwrap();
        let size = strings.size.unwrap();
        strings.screen = screen(size.columns, size.rows, text);
        strings.output = true;
    }

    /// How it looks after this time.
    fn picture(&mut self, secs: f32) -> Picture {
        self.table.desk.spoiled();
        self.table.pass(Duration::from_secs_f32(secs));
        self.glass.0.borrow().read()
    }
}

/// The screen of a terminal with this text. `^` is the monster, `§w` white, `§r`, `§g`, `§y`, `§m` and `§c` red,
/// green, yellow, magenta and cyan, `§d` grey, `§B` bold, and `§0` is as before.
fn screen(columns: usize, rows: usize, text: &str) -> Screen {
    let mut cells = vec![Cell::EMPTY; columns * rows];
    let (mut ink, mut style, mut end) = (Ink::Letters, Style::PLAIN, (0, 0));
    for (row, line) in text.trim_end_matches('\n').lines().enumerate().take(rows) {
        let (mut column, mut chars) = (0, line.chars());
        while let Some(char) = chars.next() {
            if char == '§' {
                match chars.next() {
                    Some('d') => ink = Ink::Listed(8),
                    Some('r') => ink = Ink::Listed(1),
                    Some('g') => ink = Ink::Listed(2),
                    Some('y') => ink = Ink::Listed(3),
                    Some('m') => ink = Ink::Listed(5),
                    Some('c') => ink = Ink::Listed(6),
                    Some('w') => ink = Ink::Listed(7),
                    Some('B') => style = Style::BOLD,
                    _ => (ink, style) = (Ink::Letters, Style::PLAIN),
                }
                continue;
            }
            let (char, wide) = if char == '^' {
                (MARK, CELLS)
            } else {
                (char, 1)
            };
            assert!(column < columns, "too long for {columns} letters: {line}");
            cells[row * columns + column] = Cell {
                char,
                ink,
                paper: Ink::Paper,
                style,
            };
            column += wide;
        }
        end = (column.min(columns - 1), row);
    }
    let cursor = Some(Cursor {
        column: end.0,
        row: end.1,
        form: CursorForm::Block,
    });
    Screen {
        columns,
        rows,
        cells,
        cursor,
        ..Screen::default()
    }
}

/// A plain dark desktop, a little lighter at the top.
struct Ground {
    wide: usize,
    high: usize,
    pixels: Vec<[f32; 3]>,
}

/// One window with the same room on all sides.
fn alone(window: &Picture) -> Ground {
    let mut ground = Ground::new([
        window.width + 2 * GROUND[0],
        window.height + 2 * GROUND[1] + 10,
    ]);
    ground.lay(window, GROUND);
    ground
}

impl Ground {
    fn new([wide, high]: [usize; 2]) -> Self {
        let pixel = |index: usize| {
            let light = 1.0 - (index / wide) as f32 / high as f32;
            [
                16.0 + 10.0 * light,
                20.0 + 13.0 * light,
                27.0 + 17.0 * light,
            ]
        };
        Self {
            wide,
            high,
            pixels: (0..wide * high).map(pixel).collect(),
        }
    }

    /// Lays a window on it, with its shadow, its round corners and its edge. Its three buttons are Draken's own, in the
    /// bar of the main terminal: those of the Mac are hidden unless the window fills the screen.
    fn lay(&mut self, window: &Picture, [left, top]: [usize; 2]) {
        for (index, here) in self.pixels.iter_mut().enumerate() {
            let x = (index % self.wide) as f32 - left as f32 + 0.5;
            let y = (index / self.wide) as f32 - top as f32 + 0.5;
            let far = outside(window, x, y);
            if far > 0.0 {
                let shade = (1.0 - outside(window, x, y - 18.0).max(0.0) / 70.0).max(0.0);
                *here = here.map(|part| part * (1.0 - 0.55 * shade * shade));
            }
            let inside = (0.5 - far).clamp(0.0, 1.0);
            if inside <= 0.0 {
                continue;
            }
            let seen = window.at(
                (x as usize).min(window.width - 1),
                (y as usize).min(window.height - 1),
            );
            // What is behind shows as far as the window is clear there.
            let clear = 1.0 - f32::from(seen[3]) / 255.0;
            let mut colour =
                [0, 1, 2].map(|part| (f32::from(seen[part]) + here[part] * clear).min(255.0));
            if far > -2.0 {
                colour = colour.map(|part| part * 0.75 + 38.0);
            }
            *here = mix(*here, colour, inside);
        }
    }

    /// Lays on it what stands over the whole screen, as far as that is solid.
    fn cover(&mut self, over: &Picture) {
        for (index, here) in self.pixels.iter_mut().enumerate() {
            let seen = over.at(index % self.wide, index / self.wide);
            let clear = 1.0 - f32::from(seen[3]) / 255.0;
            *here = [0, 1, 2].map(|part| (f32::from(seen[part]) + here[part] * clear).min(255.0));
        }
    }

    /// Writes it as a BMP, which needs no library; draw.py makes a PNG of it.
    fn save(&self, path: &str) {
        let row = (self.wide * 3).next_multiple_of(4);
        let number = |number: usize| u32::try_from(number).unwrap().to_le_bytes();
        let mut bytes = b"BM".to_vec();
        for part in [54 + row * self.high, 0, 54, 40, self.wide, self.high] {
            bytes.extend(number(part));
        }
        bytes.extend([1, 0, 24, 0]);
        bytes.resize(54, 0);
        for line in self.pixels.chunks(self.wide).rev() {
            let start = bytes.len();
            bytes.extend(
                line.iter()
                    .flat_map(|[red, green, blue]| [blue, green, red])
                    .map(|part| part.round() as u8),
            );
            bytes.resize(start + row, 0);
        }
        fs::write(path, bytes).unwrap();
    }
}

/// How far a place is outside of a window with round corners; less than nothing is inside.
fn outside(window: &Picture, x: f32, y: f32) -> f32 {
    let half = [window.width as f32 / 2.0, window.height as f32 / 2.0];
    let [across, down] = [
        (x - half[0]).abs() - half[0] + CORNER,
        (y - half[1]).abs() - half[1] + CORNER,
    ];
    across.max(0.0).hypot(down.max(0.0)) + across.max(down).min(0.0) - CORNER
}

fn mix(from: [f32; 3], to: [f32; 3], part: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| from[i] * (1.0 - part) + to[i] * part)
}
