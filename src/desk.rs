//! The desk: every terminal of one window, and every decision about them. It knows no window: it is told what happens,
//! asked when it wants its next turn, and its orders are carried out.

mod answers;
mod asking;
mod bar_pull;
mod commands;
mod dropping;
mod edging;
mod ending;
mod grabbing;
mod keyboard;
mod orders;
mod painting;
mod pointer;
mod remembering;
mod rolling;
mod rooms;
mod sheets;
mod shells;
mod strip;
mod through;
mod timing;
mod wheel;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::warn;
use uuid::Uuid;

use crate::compose::Pictured;
use crate::config::{Config, FALLBACK_FONT};
use crate::frame::{Canvas, Frame};
use crate::lanes::{Job, Known, Lanes, Limits};
use crate::layout::Layout;
use crate::look::{Print, Theme};
use crate::mood::Mood;
use crate::outside::{Outside, Shell, Wake};
use crate::pace::{Motion, Seen};
use crate::parts::Parts;
use crate::rain::Clock;
use crate::roll::Card;
use crate::settings::Settings;
use crate::shape::OneOf;
use crate::stack::{Number, Stack};
use crate::stock::Stock;
use crate::store::{Cut, Fonts};
use crate::terminal::{Call, Life, Terminal};
use asking::{Closes, Closing};
pub use orders::Order;
use pointer::Pointer;
use rolling::Preview;
use sheets::Sheets;
pub use through::Showing;

/// So long after its last change the size of a window has settled.
const SETTLED: Duration = Duration::from_millis(200); // constant: longer than a hand rests while it pulls

/// Where random numbers come from; a test gives its own.
pub type Chance = Rc<dyn Fn() -> u64>;

/// Where the uuid of a new session comes from, never the same twice; a test gives its own.
pub type NewSession = Rc<dyn Fn() -> Uuid>;

/// What a desk reaches everything else through.
#[derive(Clone)]
pub struct Ways {
    /// Everything outside of Draken.
    pub outside: Arc<dyn Outside>,
    /// Asks for a turn, from any thread.
    pub wake: Wake,
    /// Random numbers.
    pub chance: Chance,
    /// The uuid of each new session.
    pub new_session: NewSession,
}

/// A program that was hung up on, and until when it is waited for.
struct Leaving {
    shell: Box<dyn Shell>,
    until: Instant,
}

/// What the pace of the frames depends on.
#[derive(Default)]
struct Pacing {
    last: Option<Instant>,
    failures: u32,
    /// Something changed that no frame shows yet.
    changed: bool,
    /// Something was on its way in the last frame; where it arrives is drawn too.
    under_way: bool,
    /// The moods in the last frame.
    moods: Vec<(Number, Mood)>,
    /// Whether a picture was shown yet, and whether it had letters.
    shown: Option<bool>,
    /// Whether the window throws a shadow.
    shadow: Option<bool>,
    /// Whether the strip said in the last frame who calls.
    lit: bool,
}

/// Moments at which something is due.
#[derive(Default)]
struct Due {
    /// The settings file is looked at.
    check: Option<Instant>,
    /// The look is written.
    save: Option<Instant>,
    /// Draken ends whatever still runs.
    exit: Option<Instant>,
    /// The frame of a key that its program has not answered.
    key: Option<Instant>,
    /// The terminals that are not drawn get the size the window has by now.
    fit: Option<Instant>,
}

/// Everything Draken is, but its window.
pub struct Desk {
    config: Config,
    settings: Settings,
    /// What is known of the settings file.
    known: Known,
    /// Whether the window was ordered.
    opened: bool,
    /// What was last said to be wrong with the settings file.
    trouble: Option<String>,
    /// Whether the other windows have to hear of the settings.
    shares: bool,
    /// The number of the window, while there are others.
    named: Option<usize>,
    ways: Ways,
    lanes: Lanes,
    canvas: Option<Box<dyn Canvas>>,
    fonts: Option<Box<dyn Fonts>>,
    stock: Stock,
    frame: Frame,
    layout: Layout,
    /// The letters of Draken itself.
    own: Print,
    terminals: BTreeMap<Number, Terminal>,
    /// The terminals from the front to the back, without their splits.
    stack: Stack,
    /// Each terminal with its splits, by the number of the terminal.
    parts: BTreeMap<Number, Parts>,
    /// Those that called for the operator, the one that did so first at the front.
    called: Vec<Number>,
    /// The preview while it is open.
    roll: Option<Preview>,
    /// Since when the wheel turns without being heard, after the preview closed.
    spent: Option<Instant>,
    /// The terminals of the other windows, for the preview.
    neighbours: Vec<Card>,
    /// Those that another window draws in its preview.
    watched: Vec<Number>,
    /// Whether something new came for that window.
    news: bool,
    leaving: Vec<Leaving>,
    tickets: u64,
    seen: Seen,
    orders: Vec<Order>,
    notice: Option<(String, Instant)>,
    /// How many dropped files were refused for their names since the last turn, which is in one drop.
    refused: usize,
    pacing: Pacing,
    due: Due,
    started: Instant,
    rain: Clock,
    last_input: Instant,
    /// Since when the rain has taken over.
    idle: Option<Instant>,
    /// The last jolt, and which one it was.
    jolt: Option<Instant>,
    jolts: u32,
    /// What the operator is asked about before it closes, the first one now.
    asked: Vec<Closes>,
    /// What closes as soon as its text is saved.
    closing: Option<Closing>,
    sheets: Sheets,
    pointer: Pointer,
    /// Where the cursor was when the window last asked.
    cursor: Option<[f32; 4]>,
}

impl Desk {
    /// A desk without a terminal. It reads the settings first; the window is ordered when they are known.
    #[must_use]
    pub fn new(ways: Ways, now: Instant) -> Self {
        let mut desk = Self::with(ways, Settings::default(), Config::default(), now);
        desk.look_at_settings(now);
        desk
    }

    /// The desk of a further window. It starts from the settings this one has read, so it reads no file; with
    /// `theme` it has other colours and another monster.
    #[must_use]
    pub fn another(&self, theme: Option<Theme>, now: Instant) -> Self {
        let mut settings = self.settings.for_another();
        if let Some(Theme { letters, monster }) = theme {
            settings.change("letters", letters.code());
            settings.change("monster", monster.name());
        }
        // What takes effect with the next start only stays as it is in the others.
        let mut config = self.config.clone();
        config.adopt(&settings.config().0);
        let mut desk = Self::with(self.ways.clone(), settings, config, now);
        desk.known = self.known;
        desk.due.check = Some(now + desk.config.config_check_secs);
        desk.order_window();
        desk
    }

    fn with(ways: Ways, settings: Settings, config: Config, now: Instant) -> Self {
        Self {
            settings,
            known: Known::Nothing,
            opened: false,
            trouble: None,
            shares: false,
            named: None,
            lanes: start_lanes(&ways, &config),
            ways,
            canvas: None,
            fonts: None,
            stock: Stock::new(config.letter_store_max),
            frame: Frame::default(),
            layout: Layout {
                window: [1.0, 1.0],
                scale: 1.0,
                edge: 0.0,
            },
            own: Print {
                points: 1.0,
                cut: Cut(10),
                cell: [1.0, 1.0],
            },
            terminals: BTreeMap::new(),
            stack: Stack::new(),
            parts: BTreeMap::new(),
            called: Vec::new(),
            roll: None,
            spent: None,
            neighbours: Vec::new(),
            watched: Vec::new(),
            news: false,
            leaving: Vec::new(),
            tickets: 0,
            seen: Seen::InFront,
            orders: Vec::new(),
            notice: None,
            pacing: Pacing::default(),
            due: Due::default(),
            started: now,
            rain: Clock::default(),
            last_input: now,
            idle: None,
            jolt: None,
            jolts: 0,
            refused: 0,
            asked: Vec::new(),
            closing: None,
            sheets: Sheets::default(),
            pointer: Pointer::default(),
            cursor: None,
            config,
        }
    }

    /// Takes the number of its window, or `None` while there is no other.
    pub const fn name(&mut self, number: Option<usize>) {
        self.named = number;
    }

    /// The measures of the window.
    #[must_use]
    pub const fn layout(&self) -> Layout {
        self.layout
    }

    /// How much the operator sees of the window.
    #[must_use]
    pub const fn is_seen(&self) -> Seen {
        self.seen
    }

    /// The parameters in force.
    #[must_use]
    pub const fn config(&self) -> &Config {
        &self.config
    }

    /// Takes the window's picture, its size in pixels and how many pixels a point has.
    pub fn take_canvas(
        &mut self,
        canvas: Box<dyn Canvas>,
        size: [f32; 2],
        scale: f32,
        now: Instant,
    ) {
        self.canvas = Some(canvas);
        self.resized(size, scale, now);
    }

    /// Takes the fonts, which take a while to find.
    pub fn take_fonts(&mut self, fonts: Box<dyn Fonts>, now: Instant) {
        self.fonts = Some(fonts);
        self.check_font(FALLBACK_FONT, now);
        self.set_letters();
        self.fit();
        self.open_first(now);
    }

    /// The window has another size.
    pub fn resized(&mut self, size: [f32; 2], scale: f32, now: Instant) {
        let same_letters = (self.layout.scale - scale).abs() < f32::EPSILON;
        self.layout.window = size;
        self.layout.scale = scale;
        if let Some(canvas) = &mut self.canvas {
            let [width, height] = size.map(crate::units::whole);
            canvas.resize(width, height);
        }
        if !same_letters {
            self.set_letters();
        }
        self.measure_edge();
        self.fit_drawn(now);
        self.due.fit = Some(now + SETTLED);
        self.open_first(now);
    }

    /// The operator sees more or less of the window than before.
    pub fn seen(&mut self, seen: Seen, now: Instant) {
        if self.seen == seen {
            return;
        }
        let in_front = seen == Seen::InFront;
        if in_front != (self.seen == Seen::InFront) {
            self.tell_focus(in_front, now);
        }
        if in_front {
            self.last_input = now;
        } else {
            self.idle = None;
            self.stack.let_go(now);
            // Whether Cmd is let go now is not heard any more.
            self.close_roll();
        }
        self.seen = seen;
        self.pacing.changed = true;
        self.looked_at();
        // Files may have changed while another app was in front.
        self.due.check = in_front.then_some(now);
    }

    /// Something of the window has to be drawn again.
    pub const fn spoiled(&mut self) {
        self.pacing.changed = true;
    }

    /// Whether there is something to draw on and to draw with.
    fn ready(&self) -> bool {
        self.canvas.is_some() && self.fonts.is_some()
    }

    /// One turn: takes what came, does what is due, and draws if it is time.
    pub fn turn(&mut self, now: Instant) {
        self.turn_among(&[], now);
    }

    /// The same with the pictures of terminals of other windows, which its preview draws.
    pub fn turn_among(&mut self, others: &[(Card, Pictured<'_>)], now: Instant) {
        self.refused = 0;
        self.take_let_go(now);
        self.take_answers(now);
        self.hear_shells(now);
        self.do_what_is_due(now);
        self.keep_roll();
        self.keep_light();
        if self.frame_at(now).is_some_and(|at| at <= now) {
            self.paint(others, now);
        }
    }

    /// What the window has to do.
    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }

    fn do_what_is_due(&mut self, now: Instant) {
        let is_due = |at: Option<Instant>| at.is_some_and(|at| at <= now);
        if self.notice.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.notice = None;
            self.pacing.changed = true;
        }
        if self.stack.arrive(now, self.config.dissolve_settle_ms) {
            self.front_changed();
        }
        if is_due(self.due.key) {
            // The frame may come much later, when the window has just lost the keys.
            self.due.key = None;
            self.pacing.changed = true;
        }
        if is_due(self.due.fit) {
            self.fit();
        }
        if is_due(self.due.check) {
            self.look_at_settings(now);
        }
        if is_due(self.due.save) {
            self.save_look(now);
        }
        if is_due(self.pointer.rests) {
            self.grab(now);
        }
        if is_due(self.idle_at()) {
            self.idle = Some(now);
        }
        for (name, error) in self.lanes.late(now) {
            warn!(%error, next = "no more work for it until it answers", "helper late");
            self.lane_is_late(name, &error, now);
        }
        self.see_off(now);
        let arrived = self.pacing.under_way && self.motion(now) != Motion::Quick;
        // The monster reacts to a key in the same frame that shows its letter.
        let felt = self.due.key.is_none() && self.moods(now) != self.pacing.moods;
        if arrived || felt {
            self.pacing.changed = true;
        }
    }

    /// Says something to the operator, on the screen for a while.
    pub fn say(&mut self, text: impl Into<String>, now: Instant) {
        self.notice = Some((text.into(), now + self.config.notice_secs));
        self.pacing.changed = true;
    }

    /// Gives a job to a helper; says so when it takes none.
    fn give(&mut self, job: Job, now: Instant) -> bool {
        match self.lanes.give(job, now) {
            Ok(()) => true,
            Err(error) => {
                warn!(%error, next = "the operator may try again", "job refused");
                self.say(error.to_string(), now);
                false
            }
        }
    }

    /// Another terminal or split is selected.
    fn front_changed(&mut self) {
        self.pacing.changed = true;
        self.close_menu_of_another();
        self.looked_at();
    }

    /// The operator sees the selected one: whatever it asked for is no news any more.
    fn looked_at(&mut self) {
        if self.seen == Seen::InFront
            && let Some(front) = self.front_mut()
        {
            front.call = Call::None;
        }
    }

    fn front_mut(&mut self) -> Option<&mut Terminal> {
        self.terminals.get_mut(&self.selected()?)
    }

    /// Where the cursor is in the window, if it moved since this was last asked: left, top, width and height.
    pub fn cursor_moved(&mut self) -> Option<[f32; 4]> {
        let front = self.selected()?;
        let cursor = self.terminals.get(&front)?.screen.cursor?;
        let grid = self.room(front)?.grid;
        let [x, y] = grid.at(cursor.column, cursor.row);
        let [width, height] = grid.cell;
        let place = [x, y, width, height];
        (self.cursor.replace(place) != Some(place)).then_some(place)
    }

    /// The line Draken says to the operator at this moment.
    #[must_use]
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_ref().map(|(text, _)| text.as_str())
    }

    /// The terminals from the front to the back, without their splits.
    #[must_use]
    pub fn order(&self) -> &[Number] {
        self.stack.order()
    }

    /// One terminal.
    #[must_use]
    pub fn terminal(&self, number: Number) -> Option<&Terminal> {
        self.terminals.get(&number)
    }

    /// Whether nothing is waited for: no helper works and no program is starting or leaving.
    #[must_use]
    pub fn settled(&self) -> bool {
        let starting = self
            .terminals
            .values()
            .any(|one| matches!(one.life, Life::Starting));
        self.lanes.idle() && self.leaving.is_empty() && !starting
    }

    /// Since Draken started.
    fn time(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.started)
    }
}

/// The helpers of one window.
fn start_lanes(ways: &Ways, config: &Config) -> Lanes {
    let limits = Limits {
        save: config.save_timeout_secs,
        usual: config.helper_timeout_secs,
    };
    Lanes::start(&ways.outside, &ways.wake, config.helper_queue, limits)
}
