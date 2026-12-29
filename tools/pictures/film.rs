//! What the film is told with: the desk of the tests, picture by picture. The scenes are in story.rs.
//!
//! Each picture goes to the output after a line that says what belongs to it (see `Film::line`). encode.swift reads
//! that, writes the words and the pointer on it, and makes the film. Draken draws everything else itself: a key that is
//! pressed here is pressed on its desk, and a click is a click there.

#[path = "story.rs"]
pub mod story;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{StdoutLock, Write, stdout};
use std::rc::Rc;
use std::sync::Arc;
use std::thread::{JoinHandle, spawn};
use std::time::Duration;

use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::outside::ShellEvent;
use draken::sheet::{Act, Side as List};
use draken::turn::Shows;

use super::programs::{DATABASE, Program};
use super::support::chip::{Chip, Picture};
use super::support::table::place_of;
use super::{Glass, Ground, SCALE, SHIFTED, Window, screen};

const PICTURES_A_SECOND: f32 = 30.0;
/// The screen of the film in points. The title stands above it.
const SCREEN: [f32; 4] = [0.0, 0.0, 1_280.0, 600.0];
/// The main terminal of the cluster, which has room for a split at each side.
const MAIN: [u32; 2] = [432, 214];
const HOME: [f32; 2] = [424.0, 193.0];
/// The whole screen, looked at from its middle.
const WHOLE: [f32; 3] = [640.0, 300.0, 1.0];
/// How much of the way to the place it looks at the film goes with each picture.
const LOOK_PART: f32 = 0.17;
/// How long the keys stay on the picture.
const KEYS_SECS: f32 = 1.3;
/// How many pictures are laid together at the same time, each on a thread of its own.
const AT_ONCE: usize = 8;

/// A terminal of the film: the number of its window, and its own in the order in which they were opened there.
#[derive(Clone, Copy, PartialEq)]
struct Terminal {
    window: usize,
    shell: usize,
}

/// The main terminal of the team.
const TEAM: Terminal = Terminal {
    window: 0,
    shell: 0,
};

/// A program that runs in a terminal of the film.
struct Runs {
    at: Terminal,
    program: Program,
    began: f32,
    shown: String,
}

/// What of the picture the short one of the README takes.
#[derive(Clone, Copy, PartialEq)]
enum Short {
    In,
    Out,
}

struct Film {
    windows: Vec<Window>,
    /// The windows that are seen, the one with the keys last.
    seen: Vec<usize>,
    /// The window over the screen of the first window: there the drum turns.
    over: Glass,
    runs: Vec<Runs>,
    desktop: Arc<Vec<[f32; 3]>>,
    /// The pictures that are being laid together, the next one first.
    making: VecDeque<JoinHandle<Vec<u8>>>,
    secs: f32,
    pointer: Option<[f32; 2]>,
    title: String,
    caption: String,
    keys: String,
    keys_until: f32,
    pressed_until: f32,
    cuts: bool,
    short: Short,
    /// The place the film looks at and how close, and where it goes to.
    look: [f32; 3],
    look_to: [f32; 3],
    out: StdoutLock<'static>,
}

/// What the story is told with.
impl Film {
    /// Seven terminals out of sight: a team with a split at each side, five more agents, and a release.
    fn new() -> Self {
        let over = Glass(Rc::new(RefCell::new(Chip::new(
            pixels().map(|side| side as u32),
        ))));
        let mut film = Self {
            windows: vec![Self::window(HOME, MAIN, 1.0, 11.0)],
            seen: vec![0],
            over,
            runs: Vec::new(),
            desktop: Arc::new(desktop(pixels())),
            making: VecDeque::new(),
            secs: 0.0,
            pointer: None,
            title: String::new(),
            caption: String::new(),
            keys: String::new(),
            keys_until: 0.0,
            pressed_until: 0.0,
            cuts: false,
            short: Short::Out,
            look: WHOLE,
            look_to: WHOLE,
            out: stdout().lock(),
        };
        let table = &mut film.windows[0].table;
        table.over_shown = Some(Arc::default());
        table.desk.take_over(Box::new(film.over.clone()));
        film.begins(TEAM, Program::Agent(0));
        for (side, back, program) in [
            (Key::Right, Key::Left, Program::Tests),
            (Key::Left, Key::Right, Program::Agent(1)),
            (Key::Up, Key::Down, Program::Server),
            (Key::Down, Key::Up, Program::Deploy),
        ] {
            film.split(side, program);
            film.back(back);
        }
        film.another(Program::Agent(2));
        film.split(Key::Right, Program::Tests);
        film.back(Key::Left);
        film.another(Program::Agent(3));
        film.another(Program::Agent(4));
        film.another(Program::Agent(5));
        film.another(Program::Agent(DATABASE));
        film.another(Program::Deploy);
        film.split(Key::Right, Program::Monitor);
        film.back(Key::Left);
        film.windows[0].table.cmd('1');
        film.windows[0].table.settle();
        film.windows[0].table.pass(Duration::from_secs(1));
        let now = film.windows[0].table.now;
        film.windows[0].table.desk.go_away(now);
        film.windows[0].table.turn();
        film
    }

    fn window(corner: [f32; 2], points: [u32; 2], opacity: f32, font_size: f32) -> Window {
        let mut window = Window::new(points, opacity, font_size);
        window.table.desk.stands_on(SCREEN);
        window.table.desk.moved(corner);
        window.table.frame = [corner[0], corner[1], points[0] as f32, points[1] as f32];
        window.table.type_text("x");
        window
    }

    /// A new main terminal in the first window.
    fn another(&mut self, program: Program) {
        self.windows[0].table.cmd('t');
        self.windows[0].table.settle();
        self.last_begins(program);
    }

    /// A split of the selected terminal of the first window, at this side.
    fn split(&mut self, side: Key, program: Program) {
        self.press("", side, "", SHIFTED);
        self.windows[0].table.type_text("x");
        self.last_begins(program);
    }

    /// The split at this side of the selected one is selected.
    fn back(&mut self, side: Key) {
        self.press("", side, "", super::BOTH);
    }

    fn last_begins(&mut self, program: Program) {
        let count = self.windows[0]
            .table
            .world
            .state
            .lock()
            .unwrap()
            .shells
            .len();
        self.begins(
            Terminal {
                window: 0,
                shell: count - 1,
            },
            program,
        );
    }

    /// A program begins in a terminal, in the place of the one that ran there.
    fn begins(&mut self, at: Terminal, program: Program) {
        self.runs.retain(|one| one.at != at);
        self.runs.push(Runs {
            at,
            program,
            began: self.secs,
            shown: String::new(),
        });
        let table = &mut self.windows[at.window].table;
        let title = ShellEvent::Title(program.title().to_owned());
        table
            .shell(at.shell)
            .lock()
            .unwrap()
            .events
            .push_back(title);
        table.says(at.shell, program.tells());
        self.write_screens();
    }

    /// Each terminal shows what its program has written by now: the last lines, when there are more than it has rows.
    fn write_screens(&mut self) {
        for one in &mut self.runs {
            let text = one.program.text(self.secs - one.began);
            let shell = self.windows[one.at.window].table.shell(one.at.shell);
            let mut puppet = shell.lock().unwrap();
            let size = puppet.size.unwrap();
            let lines: Vec<&str> = text.lines().collect();
            let text = lines[lines.len().saturating_sub(size.rows)..].join("\n");
            if text == one.shown && puppet.screen.columns == size.columns {
                continue;
            }
            puppet.screen = screen(size.columns, size.rows, &text);
            puppet.screen.cursor = None;
            puppet.output = true;
            one.shown = text;
        }
    }

    /// The window with the keys.
    fn front(&mut self) -> &mut Window {
        let front = *self.seen.last().expect("a window is seen");
        &mut self.windows[front]
    }

    fn keys_shown(&mut self, keys: &str) {
        if !keys.is_empty() {
            keys.clone_into(&mut self.keys);
            self.keys_until = self.secs + KEYS_SECS;
        }
    }

    fn press(&mut self, shown: &str, key: Key, typed: &str, mods: Mods) {
        self.keys_shown(shown);
        let table = &mut self.front().table;
        table.press(key, typed, mods);
        table.settle();
    }

    /// The mouse moves to a place of the screen, slowly at first and at the end.
    fn glide(&mut self, to: [f32; 2], secs: f32) {
        let from = self.pointer.unwrap_or(to);
        let pictures = (secs * PICTURES_A_SECOND) as usize;
        for picture in 1..=pictures {
            let part = picture as f32 / pictures as f32;
            let part = part * part * (3.0 - 2.0 * part);
            self.pointer = Some([0, 1].map(|side| from[side] + (to[side] - from[side]) * part));
            self.tell_pointer();
            self.picture();
        }
    }

    /// What is under the mouse hears where it is: the drum while it is there, and else the window.
    fn tell_pointer(&mut self) {
        let Some(at) = self.pointer else { return };
        let table = &mut self.front().table;
        if table.desk.drum().is_some() {
            table
                .desk
                .over_moved(at.map(|side| side * SCALE as f32), table.now);
            return;
        }
        let [left, top, ..] = table.frame;
        let inside = [at[0] - left, at[1] - top].map(|side| side * SCALE as f32);
        table.desk.mouse_moved(inside, Mods::NONE, table.now);
    }

    fn click(&mut self, button: Button) {
        self.tell_pointer();
        self.pressed_until = self.secs + 0.25;
        let at = self.pointer.expect("the mouse is there");
        let table = &mut self.front().table;
        if table.desk.drum().is_some() {
            let at = at.map(|side| side * SCALE as f32);
            table.desk.over_pressed(at, button, table.now);
            table.desk.over_released(button, table.now);
        } else {
            table.desk.mouse_pressed(button, Mods::NONE, table.now);
            table.desk.mouse_released(button, Mods::NONE, table.now);
        }
        table.settle();
    }

    /// Where on the screen a click on the open menu does this.
    fn place(&mut self, act: &Act) -> [f32; 2] {
        let table = &mut self.front().table;
        let sheet = table.desk.sheets().pop().expect("a menu");
        // The menu of the drum stands on the screen, that of a terminal in its window.
        let [left, top, ..] = if table.desk.drum().is_some() {
            SCREEN
        } else {
            table.frame
        };
        let [x, y] = place_of(&sheet, act).map(|side| side / SCALE as f32);
        [left + x, top + y]
    }

    /// The mouse goes to the line of a side list, which opens it.
    fn over_line(&mut self, list: List) {
        let line = self.place(&Act::Side(list));
        self.glide(line, 0.5);
        self.front().table.settle();
        self.run(0.3);
    }

    fn run(&mut self, secs: f32) {
        for _ in 0..(secs * PICTURES_A_SECOND).round() as usize {
            self.picture();
        }
    }

    /// The next picture.
    fn picture(&mut self) {
        self.secs += 1.0 / PICTURES_A_SECOND;
        self.write_screens();
        for window in &mut self.windows {
            window
                .table
                .pass(Duration::from_secs_f32(1.0 / PICTURES_A_SECOND));
        }
        let mut laid: Vec<(Picture, [usize; 2])> = Vec::new();
        for number in &self.seen {
            let window = &self.windows[*number];
            if !window.table.desk.is_away() {
                let [left, top, ..] = window.table.frame;
                let at = [left, top].map(|side| (side * SCALE as f32).max(0.0) as usize);
                laid.push((window.glass.0.borrow().read(), at));
            }
        }
        let over =
            (self.seen.contains(&0) && self.windows[0].table.over.is_some()).then(|| self.over());
        for (now, to) in self.look.iter_mut().zip(self.look_to) {
            *now += (to - *now) * LOOK_PART;
        }
        let line = self.line();
        let desktop = Arc::clone(&self.desktop);
        self.making
            .push_back(spawn(move || lay(line, &desktop, &laid, over.as_ref())));
        if self.making.len() >= AT_ONCE {
            self.hand_on();
        }
    }

    /// Gives the next picture to the encoder. Answers whether there was one.
    fn hand_on(&mut self) -> bool {
        let Some(next) = self.making.pop_front() else {
            return false;
        };
        let bytes = next.join().expect("the picture is laid");
        self.out.write_all(&bytes).expect("the encoder reads");
        true
    }

    /// The window over the screen. The desk of the tests gives it a pixel for a point; here it has two.
    fn over(&mut self) -> Picture {
        let over = self.over.0.borrow().read();
        let [wide, high] = pixels();
        if [over.width, over.height] == [wide, high] {
            return over;
        }
        let table = &mut self.windows[0].table;
        table
            .desk
            .over_framed([wide as f32, high as f32], table.now);
        self.over.0.borrow().read()
    }

    /// What belongs to the picture: whether it grows out of the one before, whether the short film has it, the pointer
    /// or `-`, whether a button is down, the keys, the caption, and the title with the line below it, and what is
    /// looked at and how close. Between them stand tabs.
    fn line(&mut self) -> String {
        let pointer = self
            .pointer
            .map_or_else(|| "-".to_owned(), |[x, y]| format!("{x:.1} {y:.1}"));
        let keys = if self.secs < self.keys_until {
            self.keys.as_str()
        } else {
            ""
        };
        let cuts = std::mem::take(&mut self.cuts);
        let [x, y, close] = self.look;
        format!(
            "{}\t{}\t{pointer}\t{}\t{keys}\t{}\t{}\t{x:.2} {y:.2} {close:.4}\n",
            u8::from(cuts),
            u8::from(self.short == Short::In),
            u8::from(self.secs < self.pressed_until),
            self.caption,
            self.title,
        )
    }
}

/// The size of the screen of the film in pixels.
fn pixels() -> [usize; 2] {
    [SCREEN[2], SCREEN[3]].map(|side| side as usize * SCALE as usize)
}

/// The windows and the window over the screen on the desktop, after the line that belongs to the picture: blue, green,
/// red and a byte for nothing, for each pixel from the left top.
fn lay(
    line: String,
    desktop: &[[f32; 3]],
    windows: &[(Picture, [usize; 2])],
    over: Option<&Picture>,
) -> Vec<u8> {
    let [wide, high] = pixels();
    let mut ground = Ground {
        wide,
        high,
        pixels: desktop.to_vec(),
    };
    for (window, at) in windows {
        ground.lay(window, *at);
    }
    if let Some(over) = over {
        ground.cover(over);
    }
    let mut bytes = line.into_bytes();
    bytes.reserve(ground.pixels.len() * 4);
    for [red, green, blue] in &ground.pixels {
        let [blue, green, red] = [*blue, *green, *red].map(|part| part.round() as u8);
        bytes.extend([blue, green, red, 255]);
    }
    bytes
}

/// A dark desktop with two soft lights, so that glass has something to show.
fn desktop([wide, high]: [usize; 2]) -> Vec<[f32; 3]> {
    let light = |x: f32, y: f32, at: [f32; 2], size: f32| {
        let far = ((x - at[0]).powi(2) + (y - at[1]).powi(2)).sqrt() / size;
        (1.0 - far).max(0.0).powi(2)
    };
    let pixel = |index: usize| {
        let (x, y) = (
            (index % wide) as f32 / high as f32,
            (index / wide) as f32 / high as f32,
        );
        let blue = light(x, y, [0.35, 0.1], 1.3);
        let violet = light(x, y, [1.75, 1.0], 1.2);
        // A little grain: without it the soft lights show their steps.
        let grain = ((index as u32).wrapping_mul(2_654_435_761) >> 24) as f32 / 255.0 - 0.5;
        [
            12.0 + 10.0 * blue + 52.0 * violet + grain,
            15.0 + 46.0 * blue + 14.0 * violet + grain,
            24.0 + 74.0 * blue + 70.0 * violet + grain,
        ]
    };
    (0..wide * high).map(pixel).collect()
}
