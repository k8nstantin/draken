//! Draws the pictures of the README: windows of Draken with a made-up session, on a plain dark ground.
//!
//! tools/pictures/draw.py builds it and runs it. It uses the desk of the tests, with the real fonts of the Mac and the
//! real graphics chip, at two pixels for a point.

#![allow(dead_code)]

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
use draken::prompt::{CELLS, MARK};
use draken::screen::{Cell, Cursor, CursorForm, Screen, Style};
use draken::store::{Fonts, Upload};
use draken::theme::Ink;
use support::chip::{Chip, Picture};
use support::table::Table;
use support::world::World;

/// Pixels of a point.
const SCALE: u32 = 2;
/// The corner of a window of the Mac, in pixels.
const CORNER: f32 = 20.0;
/// The room around a window, left and above it.
const GROUND: [usize; 2] = [60, 50];
/// The three buttons of a window of the Mac.
const BUTTONS: [[f32; 3]; 3] = [
    [255.0, 95.0, 87.0],
    [254.0, 188.0, 46.0],
    [40.0, 200.0, 64.0],
];

const BUILDER: &str = include_str!("builder.txt");
const REVIEWER: &str = include_str!("reviewer.txt");
const AGENT: &str = include_str!("agent.txt");
const TESTS: &str = include_str!("tests.txt");
const LOGS: &str = include_str!("logs.txt");
const CODE: &str = include_str!("code.txt");

fn main() {
    let into = env::args().nth(1).expect("the folder for the pictures");
    let save = |ground: Ground, name: &str| ground.save(&format!("{into}/{name}.bmp"));

    let mut window = Window::new([1240, 560], 0.75, 14.0);
    window.split_for(&[BUILDER, REVIEWER, TESTS]);
    window.table.says(0, "done");
    window.table.says(1, "needs-you");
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

    let mut window = Window::new([1000, 640], 0.75, 14.0);
    window.split_for(&[AGENT, CODE]);
    window.table.pass(Duration::from_secs(1));
    window.table.right_click([1130.0, 330.0]);
    save(alone(&window.picture(1.0)), "menu");

    window.table.press(Key::Escape, "", Mods::NONE);
    window.table.cmd(',');
    save(alone(&window.picture(1.0)), "settings");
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

    /// One split for each text. Each terminal counts as used, so that quitting asks.
    fn split_for(&mut self, texts: &[&str]) {
        for index in 0..texts.len() {
            if index > 0 {
                self.table.split();
            }
            self.table.type_text("x");
        }
        for (index, text) in texts.iter().enumerate() {
            self.show(index, text);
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

/// The screen of a terminal with this text. `^` is the monster, `§w` white, `§B` bold, and `§0` is as before.
fn screen(columns: usize, rows: usize, text: &str) -> Screen {
    let mut cells = vec![Cell::EMPTY; columns * rows];
    let (mut ink, mut style, mut end) = (Ink::Letters, Style::PLAIN, (0, 0));
    for (row, line) in text.trim_end_matches('\n').lines().enumerate().take(rows) {
        let (mut column, mut chars) = (0, line.chars());
        while let Some(char) = chars.next() {
            if char == '§' {
                match chars.next() {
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

    /// Lays a window on it, with its shadow, its round corners, its edge and its buttons.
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
            for (button, light) in BUTTONS.iter().enumerate() {
                let away = (x - (40.0 + 40.0 * button as f32)).hypot(y - 28.0);
                colour = mix(colour, *light, (12.5 - away).clamp(0.0, 1.0));
            }
            *here = mix(*here, colour, inside);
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
