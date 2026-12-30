//! Several windows in a world the test controls, on a clock the test turns.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use draken::desk::{Desk, Order, Ways};
use draken::frame::Frame;
use draken::keys::{Key, Mods, Press};
use draken::mouse::Button;
use draken::outside::Outside;
use draken::pace::Seen;
use draken::sheet::Act;
use draken::windows::{WindowNumber, Windows};

use super::table::{
    Blocks, OTHER_SCREEN, PLACE, Paper, SCREEN, Shown, chance, place_of, sessions, way_to,
    with_edge,
};
use super::text::screen;
use super::world::{Strings, World};

pub struct Several {
    pub windows: Windows,
    pub world: Arc<World>,
    /// What each window shows.
    pub shown: BTreeMap<WindowNumber, Arc<Mutex<Shown>>>,
    pub now: Instant,
    /// What the app was told to do since this was last asked, but for opening and closing.
    pub orders: Vec<(WindowNumber, Order)>,
    /// The last frame each window was given on the screen, in points.
    pub places: BTreeMap<WindowNumber, [f32; 4]>,
    /// What the window over the screen of each window shows, once it was there.
    pub over: BTreeMap<WindowNumber, Arc<Mutex<Shown>>>,
    /// Whether the last window has closed.
    pub ended: bool,
    /// How many pixels a point has on the screen.
    pub scale: f32,
    woken: Receiver<()>,
}

impl Several {
    /// Draken with its first window open.
    pub fn new(settings: &str) -> Self {
        Self::on_screen(settings, 1.0)
    }

    /// The same on a screen with so many pixels for a point.
    pub fn on_screen(settings: &str, scale: f32) -> Self {
        let world = Arc::new(World::default());
        world.edit(&with_edge(settings));
        let (wake, woken) = sync_channel(1);
        let mac = Arc::clone(&world);
        let ways = Ways {
            outside: Arc::clone(&world) as Arc<dyn Outside>,
            wake: Arc::new(move || {
                assert!(wake.try_send(()) != Err(TrySendError::Disconnected(())));
            }),
            chance: chance(),
            new_session: sessions(),
            is_calm: Rc::new(move || mac.state.lock().unwrap().is_calm),
        };
        let now = Instant::now();
        let mut several = Self {
            windows: Windows::new(ways, now),
            world,
            shown: BTreeMap::new(),
            now,
            orders: Vec::new(),
            places: BTreeMap::new(),
            over: BTreeMap::new(),
            ended: false,
            scale,
            woken,
        };
        let fonts = Blocks(vec!["Menlo".to_owned()]);
        several.windows.take_fonts(Box::new(fonts), now);
        several.wait_for(|several| several.shown.len() == 1);
        several.settle();
        several
    }

    pub fn desk(&mut self, number: WindowNumber) -> &mut Desk {
        self.windows.desk_mut(number).expect("an open window")
    }

    /// One turn, as the app does it: windows open with 80 x 24 cells and take the keys, and close.
    pub fn turn(&mut self) {
        for (number, order) in self.windows.turn(self.now) {
            if let Order::Open(size) = order {
                let shown = Arc::new(Mutex::new(Shown::default()));
                self.shown.insert(number, Arc::clone(&shown));
                let now = self.now;
                let scale = self.scale;
                let desk = self.desk(number);
                desk.stands_on(SCREEN);
                desk.know_screens(vec![SCREEN, OTHER_SCREEN]);
                // One that opens for a terminal that runs already has the size of that.
                let [left, top, wide, high] = PLACE;
                let size = desk.roots().next().map_or([wide, high], |_| size);
                // As the app does it: the desk learns where its window stands before it has its size.
                self.places.insert(number, [left, top, size[0], size[1]]);
                self.windows.moved(number, [left, top]);
                let desk = self.desk(number);
                desk.take_canvas(
                    Box::new(Paper(shown)),
                    size.map(|side| side * scale),
                    scale,
                    now,
                );
                self.keys_go_to(number);
            } else if let Order::Frame(frame) = order {
                // The Mac gives the window what is asked for.
                let now = self.now;
                self.places.insert(number, frame);
                self.windows.moved(number, [frame[0], frame[1]]);
                self.desk(number).framed(frame, now);
            } else if let Order::Over(over) = order {
                self.stand_over(number, over);
            } else if order == Order::Exit {
                self.shown.remove(&number);
                self.ended = self.windows.order().is_empty();
                if let Some(next) = self.windows.order().first() {
                    self.keys_go_to(*next);
                }
            } else {
                if order == Order::Front {
                    self.keys_go_to(number);
                }
                self.orders.push((number, order));
            }
        }
    }

    /// The window over the screen of a window stands where it is wanted, or goes.
    fn stand_over(&mut self, number: WindowNumber, wanted: Option<[f32; 4]>) {
        let Some([_, _, wide, high]) = wanted else {
            return;
        };
        let now = self.now;
        if !self.over.contains_key(&number) {
            let shown = Arc::default();
            let paper = Box::new(Paper(Arc::clone(&shown)));
            self.desk(number).take_over(paper);
            self.over.insert(number, shown);
        }
        self.desk(number).over_framed([wide, high], now);
    }

    /// The Mac gives the keys to a window: the others hear that they do not have them.
    pub fn keys_go_to(&mut self, number: WindowNumber) {
        for other in self.windows.order() {
            if other != number {
                self.windows.seen(other, Seen::Behind, self.now);
            }
        }
        self.windows.seen(number, Seen::InFront, self.now);
    }

    pub fn wait_for(&mut self, so: impl Fn(&Self) -> bool) {
        for _ in 0..1_000 {
            self.turn();
            if so(self) {
                return;
            }
            // Helpers are real threads: they get real time, and the turn after a wake finds what they did.
            if self.woken.recv_timeout(Duration::from_millis(10)).is_err() {}
        }
        panic!("it never came");
    }

    /// Turns until every helper has answered and every shell has started.
    pub fn settle(&mut self) {
        self.wait_for(|several| {
            let order = several.windows.order();
            let settled = |number: &usize| several.windows.desk(*number).unwrap().settled();
            order.iter().all(settled)
        });
        self.turn();
    }

    /// Lets time pass, turning whenever a window asks for it.
    pub fn pass(&mut self, time: Duration) {
        let end = self.now + time;
        self.turn();
        while let Some(next) = self.windows.next(self.now).filter(|next| *next <= end) {
            self.now = next.max(self.now);
            self.turn();
        }
        self.now = end;
        self.settle();
    }

    /// What the last frame of the window over the screen of a window shows.
    pub fn over_frame(&self, number: WindowNumber) -> Frame {
        self.over[&number].lock().unwrap().last.clone()
    }

    /// The window in front.
    pub fn front(&self) -> WindowNumber {
        self.windows.order()[0]
    }

    /// A key in the window with the keys.
    pub fn press(&mut self, key: Key, typed: &str, mods: Mods) {
        let press = Press {
            key,
            typed: typed.to_owned(),
            mods,
        };
        let now = self.now;
        let front = self.front();
        self.desk(front).key(&press, now);
        self.settle();
    }

    pub fn cmd(&mut self, char: char) {
        self.press(Key::Char(char), &char.to_string(), Mods::CMD);
    }

    /// The left button goes down at one place of the window with the keys and comes up at another.
    pub fn drag(&mut self, from: [f32; 2], to: [f32; 2], mods: Mods) {
        let now = self.now;
        let front = self.front();
        let desk = self.desk(front);
        desk.mouse_moved(from, mods, now);
        desk.mouse_pressed(Button::Left, mods, now);
        if from != to {
            desk.mouse_moved(to, mods, now);
        }
        desk.mouse_released(Button::Left, mods, now);
        self.settle();
    }

    pub fn click(&mut self, at: [f32; 2]) {
        self.drag(at, at, Mods::NONE);
    }

    /// The right button goes down and comes up at a place of the window with the keys.
    pub fn right_click(&mut self, at: [f32; 2]) {
        let now = self.now;
        let front = self.front();
        let desk = self.desk(front);
        desk.mouse_moved(at, Mods::NONE, now);
        desk.mouse_pressed(Button::Right, Mods::NONE, now);
        desk.mouse_released(Button::Right, Mods::NONE, now);
        self.settle();
    }

    /// Clicks what the topmost sheet of the window with the keys has for this.
    pub fn choose(&mut self, act: &Act) {
        let (front, now) = (self.front(), self.now);
        let sheets = self.desk(front).sheets();
        if let Some(at) = way_to(sheets.last().expect("a sheet"), act) {
            self.desk(front).mouse_moved(at, Mods::NONE, now);
        }
        let sheets = self.desk(front).sheets();
        self.click(place_of(sheets.last().expect("a sheet"), act));
    }

    /// The right button goes down at a point of the window over the screen of the window with the keys.
    pub fn over_right(&mut self, at: [f32; 2]) {
        let (front, now) = (self.front(), self.now);
        self.desk(front).over_pressed(at, Button::Right, now);
        self.settle();
    }

    /// The left button goes down at a point of the window over the screen, and comes up again.
    pub fn over_press(&mut self, at: [f32; 2]) {
        let (front, now) = (self.front(), self.now);
        self.desk(front).over_pressed(at, Button::Left, now);
        self.desk(front).over_released(Button::Left, now);
        self.settle();
    }

    /// Clicks what the topmost sheet of the window with the keys has for this, in its window over the screen.
    pub fn choose_over(&mut self, act: &Act) {
        let (front, now) = (self.front(), self.now);
        let sheets = self.desk(front).sheets();
        if let Some(at) = way_to(sheets.last().expect("a sheet"), act) {
            self.desk(front).over_moved(at, now);
        }
        let sheets = self.desk(front).sheets();
        let at = place_of(sheets.last().expect("a sheet"), act);
        let desk = self.desk(front);
        desk.over_moved(at, now);
        desk.over_pressed(at, Button::Left, now);
        desk.over_released(Button::Left, now);
        self.settle();
    }

    /// The wheel turns by so many pixels over the window with the keys.
    pub fn wheel(&mut self, pixels: f32) {
        let (front, now) = (self.front(), self.now);
        self.desk(front).wheel(pixels, Mods::NONE, now);
        self.settle();
    }

    /// Lets a shell show these lines, and has them drawn.
    pub fn show(&mut self, index: usize, lines: &[&str]) {
        let shell = self.shell(index);
        let mut puppet = shell.lock().unwrap();
        let size = puppet.size.unwrap();
        let modes = puppet.screen.modes;
        puppet.screen = screen(size.columns, size.rows, lines);
        puppet.screen.modes = modes;
        puppet.output = true;
        drop(puppet);
        self.pass(Duration::from_secs(1)); // constant: longer than a frame takes, in front or behind
    }

    pub fn shell(&self, index: usize) -> Strings {
        self.world.shell(index)
    }

    /// What was sent to each shell since this was last asked, in the order in which they started.
    pub fn sent(&self) -> Vec<String> {
        let count = self.world.state.lock().unwrap().shells.len();
        let sent = |index| std::mem::take(&mut self.shell(index).lock().unwrap().sent);
        let sent = (0..count).map(sent);
        sent.map(|bytes| String::from_utf8(bytes).unwrap())
            .collect()
    }

    pub fn frames(&self, number: WindowNumber) -> usize {
        self.shown[&number].lock().unwrap().frames
    }
}
