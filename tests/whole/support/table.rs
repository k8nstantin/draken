//! A desk in a world the test controls, on a clock the test turns.

use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use draken::commands::Command;
use draken::desk::{Chance, Desk, NewSession, Order, Ways};
use draken::error::Error;
use draken::frame::{Canvas, Frame, Paint, Quad};
use draken::keys::{Key, Mods, Press};
use draken::mouse::Button;
use draken::outside::{Outside, ShellEvent};
use draken::sheet::{Act, Sheet, Side};
use draken::store::{CellSize, Cut, Face, Fonts, Image, LetterKey, Pen, Upload};
use uuid::Uuid;

use super::text::screen;
use super::world::{Strings, World};

/// What the canvas was given.
#[derive(Default)]
pub struct Shown {
    pub frames: usize,
    pub tries: usize,
    pub last: Frame,
    /// How many of the next tries fail.
    pub failing: usize,
}

pub struct Paper(pub Arc<Mutex<Shown>>);

impl Canvas for Paper {
    fn resize(&mut self, _: u32, _: u32) {}

    fn begin(&mut self) -> Result<(), Error> {
        let mut shown = self.0.lock().unwrap();
        shown.tries += 1;
        if shown.failing > 0 {
            shown.failing -= 1;
            return Err(Error::Picture {
                doing: "starting",
                cause: "the test says no".into(),
            });
        }
        Ok(())
    }

    fn keep(&mut self, _: &[Upload]) {}

    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        let mut shown = self.0.lock().unwrap();
        shown.frames += 1;
        shown.last = frame.clone();
        Ok(())
    }
}

/// Fonts whose letters are all full cells; at 15 pixels they are 10 x 20.
pub struct Blocks(pub Vec<String>);

impl Pen for Blocks {
    fn cell(&mut self, cut: Cut) -> CellSize {
        let height = draken::units::whole(cut.pixels() * 20.0 / 15.0);
        CellSize {
            width: height / 2,
            height,
        }
    }

    fn draw(&mut self, letter: &LetterKey) -> Option<Image> {
        let CellSize { width, height } = self.cell(letter.cut);
        let width = width * u32::from(letter.cells);
        let cover = if letter.face == Face::Bold { 200 } else { 255 };
        let pixels = vec![cover; (width * height) as usize];
        Some(Image {
            left: 0,
            top: 0,
            width,
            height,
            pixels,
            coloured: false,
        })
    }
}

impl Fonts for Blocks {
    fn names(&self) -> &[String] {
        &self.0
    }

    fn set(&mut self, _: &str, _: f32) {}

    fn another(&self) -> Box<dyn Fonts> {
        Box::new(Self(self.0.clone()))
    }
}

/// Numbers without a pattern, the same in every run.
pub fn chance() -> Chance {
    let rolls = Cell::new(0_u64);
    Rc::new(move || {
        rolls.set(rolls.get() + 1);
        let mut hasher = DefaultHasher::new();
        rolls.get().hash(&mut hasher);
        hasher.finish()
    })
}

/// The uuids of the sessions, in every run the same: the first one that opens has 1, the next one 2.
pub fn sessions() -> NewSession {
    let count = Cell::new(0_u128);
    Rc::new(move || {
        count.set(count.get() + 1);
        Uuid::from_u128(count.get())
    })
}

/// The side list of the menu in which a line stands, when it stands in one.
pub fn side_of(act: &Act) -> Option<Side> {
    if matches!(
        act,
        Act::Command(Command::Split(_) | Command::NewVirtual) | Act::Bring(_)
    ) {
        Some(Side::Split)
    } else if matches!(act, Act::Letters(_)) {
        Some(Side::Colour)
    } else if matches!(act, Act::Palette(_)) {
        Some(Side::Palette)
    } else if matches!(act, Act::Folder(_)) {
        Some(Side::History)
    } else if matches!(
        act,
        Act::Command(Command::WirelessOn | Command::WirelessOff | Command::RemovePhone)
    ) {
        Some(Side::Phone)
    } else {
        None
    }
}

/// The line of the menu that has a side list.
fn line_of(side: Side) -> Act {
    match side {
        Side::Phone => Act::Command(Command::ControlRemotely),
        Side::Split | Side::Palette | Side::Colour | Side::History => Act::Side(side),
    }
}

/// Where the mouse opens the side list of the menu that has this line, when the sheet does not show the line yet.
pub fn way_to(sheet: &Sheet, act: &Act) -> Option<[f32; 2]> {
    let has = sheet
        .pieces
        .iter()
        .any(|piece| piece.act.as_ref() == Some(act));
    let side = side_of(act).filter(|_| !has)?;
    Some(place_of(sheet, &line_of(side)))
}

/// Where a click does this: in the middle of its piece, or left of what else stands there.
pub fn place_of(sheet: &Sheet, act: &Act) -> [f32; 2] {
    let mut pieces = sheet.pieces.iter();
    let piece = pieces.find(|piece| piece.act.as_ref() == Some(act));
    let [left, top, wide, high] = piece.unwrap_or_else(|| panic!("no {act:?}")).place;
    let places = [0.5, 0.1].map(|share| [left + wide * share, top + high / 2.0]);
    let place = places.into_iter().find(|at| sheet.at(*at) == Some(act));
    place.unwrap_or_else(|| panic!("{act:?} is covered"))
}

/// These settings in a window without an edge, for a test that counts pixels, unless they say how wide the edge is.
pub fn with_edge(settings: &str) -> String {
    if settings.contains("edge_points") {
        settings.to_owned()
    } else {
        format!("{settings}\nedge_points = 0.0")
    }
}

/// The screen of the test, without the menu bar and the Dock, in points.
pub const SCREEN: [f32; 4] = [0.0, 30.0, 2_560.0, 1_700.0];
/// Another one, right of it.
pub const OTHER_SCREEN: [f32; 4] = [2_560.0, 30.0, 1_920.0, 1_000.0];
/// Where the window opens on it, and how large it is.
pub const PLACE: [f32; 4] = [860.0, 600.0, 824.0, 532.0];

pub struct Table {
    pub desk: Desk,
    pub world: Arc<World>,
    pub shown: Arc<Mutex<Shown>>,
    pub now: Instant,
    pub orders: Vec<Order>,
    /// The left top and the size of the window in points, as the Mac has them.
    pub frame: [f32; 4],
    /// Every frame the desk has ordered.
    pub frames_ordered: Vec<[f32; 4]>,
    /// Where the window over the screen stands, in points, while there is one.
    pub over: Option<[f32; 4]>,
    /// What that shows; none before it was there for the first time.
    pub over_shown: Option<Arc<Mutex<Shown>>>,
    woken: Receiver<()>,
}

impl Table {
    /// A desk whose first terminal runs, with these settings.
    pub fn new(settings: &str) -> Self {
        let world = World::default();
        world.edit(&with_edge(settings));
        let mut table = Self::in_world(Arc::new(world));
        table.open();
        table.settle();
        table
    }

    /// A desk that has only just begun.
    pub fn in_world(world: Arc<World>) -> Self {
        let (wake, woken) = sync_channel(1);
        let now = Instant::now();
        let ways = Ways {
            outside: Arc::clone(&world) as Arc<dyn Outside>,
            wake: Arc::new(move || {
                assert!(wake.try_send(()) != Err(TrySendError::Disconnected(())))
            }),
            chance: chance(),
            new_session: sessions(),
            is_calm: Rc::new(|| false),
        };
        let desk = Desk::new(ways, now);
        Self {
            desk,
            world,
            shown: Arc::default(),
            now,
            orders: Vec::new(),
            frame: PLACE,
            frames_ordered: Vec::new(),
            over: None,
            over_shown: None,
            woken,
        }
    }

    /// Waits until the desk orders its window, and gives it.
    pub fn open(&mut self) {
        self.wait_for(|table| {
            table
                .orders
                .iter()
                .any(|order| matches!(order, Order::Open(_)))
        });
        self.give_window();
    }

    /// Gives it a window of 80 x 24 cells and its fonts.
    pub fn give_window(&mut self) {
        let canvas = Box::new(Paper(Arc::clone(&self.shown)));
        let names = ["Andale Mono", "Menlo", "Monaco"]
            .map(str::to_owned)
            .to_vec();
        self.desk.stands_on(SCREEN);
        self.desk.moved([PLACE[0], PLACE[1]]);
        self.desk
            .take_canvas(canvas, [PLACE[2], PLACE[3]], 1.0, self.now);
        self.desk.take_fonts(Box::new(Blocks(names)), self.now);
    }

    /// One turn at this moment.
    pub fn turn(&mut self) {
        self.desk.turn(self.now);
        for order in self.desk.take_orders() {
            // The Mac gives the window what is asked for.
            if let Order::Frame(frame) = order {
                self.frame = frame;
                self.frames_ordered.push(frame);
                self.desk.framed(frame, self.now);
            } else if let Order::Over(over) = order {
                self.stand_over(over);
            } else {
                self.orders.push(order);
            }
        }
    }

    /// The window over the screen stands where it is wanted, or goes.
    fn stand_over(&mut self, wanted: Option<[f32; 4]>) {
        self.over = wanted;
        if wanted.is_some() && self.over_shown.is_none() {
            let shown = Arc::default();
            self.desk.take_over(Box::new(Paper(Arc::clone(&shown))));
            self.over_shown = Some(shown);
        }
        if let Some([_, _, wide, high]) = wanted {
            self.desk.over_framed([wide, high], self.now);
        }
    }

    /// Turns, without moving the clock, until this is so.
    pub fn wait_for(&mut self, so: impl Fn(&Self) -> bool) {
        for _ in 0..1_000 {
            self.turn();
            if so(self) {
                return;
            }
            // Helpers are real threads: they get real time, and the turn after a wake finds what they did.
            self.rest(Duration::from_millis(10));
        }
        panic!("it never came: {:?}", self.notice());
    }

    /// Gives the helpers real time, until one wakes the desk.
    fn rest(&self, limit: Duration) {
        assert_ne!(
            self.woken.recv_timeout(limit),
            Err(RecvTimeoutError::Disconnected)
        );
    }

    /// Turns until every helper has answered and every shell has started.
    pub fn settle(&mut self) {
        self.wait_for(|table| table.desk.settled());
        self.turn();
    }

    /// Lets time pass, turning whenever the desk asks for it, as the window does. Answers how many turns it took.
    pub fn pass(&mut self, time: Duration) -> usize {
        let end = self.now + time;
        let mut turns = 0;
        self.turn();
        while let Some(next) = self.desk.next(self.now).filter(|next| *next <= end) {
            self.now = next.max(self.now);
            self.turn();
            if !self.desk.settled() {
                self.rest(Duration::from_millis(1));
            }
            turns += 1;
            assert!(turns < 200_000, "it turns without end");
        }
        self.now = end;
        turns
    }

    pub fn frames(&self) -> usize {
        self.shown.lock().unwrap().frames
    }

    pub fn tries(&self) -> usize {
        self.shown.lock().unwrap().tries
    }

    /// The line Draken shows of its own, if any.
    pub fn notice(&self) -> Option<String> {
        self.desk.notice().map(str::to_owned)
    }

    pub fn shell(&self, index: usize) -> Strings {
        self.world.shell(index)
    }

    /// Lets a shell show these lines.
    pub fn show(&mut self, index: usize, lines: &[&str]) {
        let shell = self.shell(index);
        let mut puppet = shell.lock().unwrap();
        let size = puppet.size.unwrap();
        let modes = puppet.screen.modes;
        puppet.screen = screen(size.columns, size.rows, lines);
        puppet.screen.modes = modes;
        puppet.output = true;
    }

    /// What was sent to a shell since this was last asked.
    pub fn sent(&self, index: usize) -> String {
        String::from_utf8(std::mem::take(&mut self.shell(index).lock().unwrap().sent)).unwrap()
    }

    pub fn press(&mut self, key: Key, typed: &str, mods: Mods) {
        self.desk.key(
            &Press {
                key,
                typed: typed.to_owned(),
                mods,
            },
            self.now,
        );
        self.turn();
    }

    /// A shell or an agent in a terminal says this.
    pub fn says(&mut self, index: usize, word: &str) {
        let shell = self.shell(index);
        let mut puppet = shell.lock().unwrap();
        let token = puppet.order.as_ref().unwrap().token.clone();
        puppet
            .events
            .push_back(ShellEvent::Title(format!("draken:{token}:{word}")));
        drop(puppet);
        self.settle();
    }

    /// The program of a terminal ends.
    pub fn ends(&mut self, index: usize, code: Option<i32>) {
        let ended = ShellEvent::Ended(code);
        self.shell(index).lock().unwrap().events.push_back(ended);
        self.settle();
    }

    /// The mouse goes there.
    pub fn point(&mut self, at: [f32; 2]) {
        self.desk.mouse_moved(at, Mods::NONE, self.now);
    }

    /// The left button goes down and comes up there.
    pub fn click(&mut self, at: [f32; 2]) {
        self.click_with(Button::Left, at, Mods::NONE);
    }

    /// The right button goes down and comes up there.
    pub fn right_click(&mut self, at: [f32; 2]) {
        self.click_with(Button::Right, at, Mods::NONE);
    }

    /// A button goes down and comes up there while these keys are held.
    pub fn click_with(&mut self, button: Button, at: [f32; 2], mods: Mods) {
        self.desk.mouse_moved(at, mods, self.now);
        self.desk.mouse_pressed(button, mods, self.now);
        self.desk.mouse_released(button, mods, self.now);
        self.turn();
    }

    /// Clicks what the topmost sheet has for this. To a line of a side list of the menu the mouse goes over the line
    /// that opens the list.
    pub fn choose(&mut self, act: &Act) {
        let sheets = self.desk.sheets();
        if let Some(at) = way_to(sheets.last().expect("a sheet"), act) {
            self.point(at);
        }
        let sheets = self.desk.sheets();
        self.click(place_of(sheets.last().expect("a sheet"), act));
    }

    /// Splits the window again and waits for the new shell.
    pub fn split(&mut self) {
        self.cmd('d');
        self.settle();
    }

    /// What a frame drawn now shows.
    pub fn frame(&mut self) -> Frame {
        self.desk.spoiled();
        self.pass(Duration::from_millis(200)); // constant: longer than a frame takes, in front or behind
        self.shown.lock().unwrap().last.clone()
    }

    /// The place of each terminal the frame shows, by its background.
    pub fn places(&mut self) -> Vec<[f32; 4]> {
        let frame = self.frame();
        let ground = |quad: &&Quad| quad.paint == Paint::Background as u32;
        let grounds = frame.quads.iter().filter(ground);
        grounds.map(|quad| quad.place).collect()
    }

    /// The terminals that are seen in the cluster in front, the main one first and then as they were made.
    pub fn seen(&self) -> Vec<u8> {
        let places = self.desk.cluster().unwrap().places().iter();
        places.filter_map(|place| place.number()).collect()
    }

    /// What the last frame of the window over the screen shows.
    pub fn over_frame(&self) -> Frame {
        let shown = self.over_shown.as_ref().expect("a window over the screen");
        shown.lock().unwrap().last.clone()
    }

    /// How many frames the window over the screen has shown.
    pub fn over_frames(&self) -> usize {
        let shown = self.over_shown.as_ref().expect("a window over the screen");
        shown.lock().unwrap().frames
    }

    /// Clicks what the topmost sheet has for this, in the window over the screen.
    pub fn choose_over(&mut self, act: &Act) {
        let sheets = self.desk.sheets();
        if let Some(at) = way_to(sheets.last().expect("a sheet"), act) {
            self.desk.over_moved(at, self.now);
        }
        let sheets = self.desk.sheets();
        let at = place_of(sheets.last().expect("a sheet"), act);
        self.desk.over_moved(at, self.now);
        self.desk.over_pressed(at, Button::Left, self.now);
        self.desk.over_released(Button::Left, self.now);
        self.turn();
    }

    /// The wheel turns by so many points with Cmd held, over a point of the window.
    pub fn cmd_wheel(&mut self, at: [f32; 2], points: f32) {
        self.point(at);
        self.desk.wheel(points, Mods::CMD, self.now);
        self.turn();
    }

    /// Cmd is let go.
    pub fn let_go(&mut self) {
        self.desk.let_go_of_cmd();
        self.turn();
    }

    /// A click of the left button in the window over the screen.
    pub fn click_over(&mut self, at: [f32; 2]) {
        self.desk.over_pressed(at, Button::Left, self.now);
        self.turn();
    }

    /// A Command key.
    pub fn cmd(&mut self, char: char) {
        self.press(Key::Char(char), &char.to_string(), Mods::CMD);
    }

    pub fn type_text(&mut self, text: &str) {
        for char in text.chars() {
            self.press(Key::Char(char), &char.to_string(), Mods::NONE);
        }
    }
}
