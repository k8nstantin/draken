//! The desk: every terminal of one window, and every decision about them. It knows no window: it is told what happens,
//! asked when it wants its next turn, and its orders are carried out.

mod aimed;
mod answers;
mod asking;
mod bar_pull;
mod called;
mod calling;
mod commands;
mod dropping;
mod edging;
mod ending;
mod far;
mod grabbing;
mod history;
mod keyboard;
mod menus;
mod moving;
mod orders;
mod over;
mod painting;
mod panel;
mod phone;
mod pictures;
mod pointer;
mod remembering;
mod remote;
mod rooms;
mod sheets;
mod shells;
mod standing;
mod through;
mod timing;
mod turning;
mod wheel;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::warn;
use uuid::Uuid;

use crate::config::{Config, FALLBACK_FONT};
use crate::frame::{Canvas, Frame};
use crate::lanes::{Job, Known, Lanes, Limits};
use crate::layout::Layout;
use crate::look::{LETTERS, Print, Theme};
use crate::mood::Mood;
use crate::outside::{Outside, Shell, Wake};
use crate::pace::{Motion, Seen};
use crate::phone::face::Stands;
use crate::rain::Clock;
use crate::settings::Settings;
use crate::stack::{Number, Stack};
use crate::stock::Stock;
use crate::store::{Cut, Fonts};
use crate::terminal::{Life, Terminal};
use asking::{Closes, Closing};
pub use far::Far;
use moving::Among;
pub use moving::{Cargo, Comes, FILLING, Others, Stood};
pub use orders::{ForOne, Order, SaveFirst};
use over::Over;
use pointer::Pointer;
pub use remote::Did;
use sheets::Sheets;
use standing::{Kept, Standing};
pub use through::Showing;

/// Where random numbers come from; a test gives its own.
pub type Chance = Rc<dyn Fn() -> u64>;

/// Where the uuid of a new session comes from, never the same twice; a test gives its own.
pub type NewSession = Rc<dyn Fn() -> Uuid>;

/// Whether the animations of the Mac are switched off; a test gives its own.
pub type Calm = Rc<dyn Fn() -> bool>;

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
    /// Whether the animations of the Mac are switched off.
    pub is_calm: Calm,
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
    /// The saved text is looked through.
    prune: Option<Instant>,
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
    /// The main terminals from the front to the back.
    stack: Stack,
    /// Each main terminal with its splits.
    clusters: BTreeMap<Number, Kept>,
    standing: Standing,
    /// Whether the selected split fills the window.
    filled: bool,
    leaving: Vec<Leaving>,
    among: Among,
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
    /// What is under way and due for the saved text.
    texts: history::Texts,
    pointer: Pointer,
    /// The window over the screen, with the drum or the map.
    over: Over,
    /// Where the cursor was when the window last asked.
    cursor: Option<[f32; 4]>,
    /// How the phone stands, as the windows told it last.
    phone: Stands,
}

impl Desk {
    /// A desk without a terminal. It reads the settings first; the window is ordered when they are known.
    #[must_use]
    pub fn new(ways: Ways, now: Instant) -> Self {
        let mut desk = Self::with(ways, Settings::default(), Config::default(), now);
        desk.texts.pruning = history::Pruning::AtStart;
        desk.look_at_settings(now);
        desk
    }

    /// The desk of a further window. It starts from the settings this one has read, so it reads no file; with
    /// `theme` it has letters of another colour.
    #[must_use]
    pub fn another(&self, theme: Option<Theme>, now: Instant) -> Self {
        let mut settings = self.settings.for_another();
        if let Some(Theme { letters }) = theme {
            settings.change(LETTERS, letters.code());
        }
        // What takes effect with the next start only stays as it is in the others.
        let mut config = self.config.clone();
        config.adopt(&settings.config().0);
        let mut desk = Self::with(self.ways.clone(), settings, config, now);
        desk.known = self.known;
        desk.among.numbers = self.among.numbers.clone();
        desk.among.began = moving::Began::Further;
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
            clusters: BTreeMap::new(),
            standing: Standing::default(),
            filled: false,
            leaving: Vec::new(),
            among: Among::default(),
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
            texts: history::Texts::default(),
            pointer: Pointer::default(),
            over: Over::new(config.letter_store_max, config.drum_opacity),
            cursor: None,
            phone: Stands::default(),
            config,
        }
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

    /// Whether its window was ordered, so that the settings are known.
    #[must_use]
    pub const fn has_settings(&self) -> bool {
        self.opened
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
        self.do_as_displayed(now);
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
        self.scale_places_by(scale / self.layout.scale);
        self.layout.scale = scale;
        self.set_window(size);
        if !same_letters {
            self.set_letters();
        }
        self.lay_edge();
        self.after_full_screen();
        self.open_first(now);
    }

    /// Notes the size of the window, and gives its picture the same.
    fn set_window(&mut self, size: [f32; 2]) {
        self.layout.window = size;
        if let Some(canvas) = &mut self.canvas {
            let [width, height] = size.map(crate::units::whole);
            canvas.resize(width, height);
        }
        self.close_menu_out_of_place();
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

    /// One turn beside other windows, whose terminals the drum shows too.
    pub fn turn_among(&mut self, others: Others<'_>, now: Instant) {
        self.refused = 0;
        self.take_answers(now);
        self.hear_shells(now);
        self.do_what_is_due(now);
        self.keep_light();
        self.mind_away(now);
        self.mind_over(now);
        if !self.standing.waits && self.frame_at(now).is_some_and(|at| at <= now) {
            self.paint(now);
        }
        if self.over_at(now).is_some_and(|at| at <= now) {
            self.paint_over(others, now);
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
            self.arrange();
            self.front_changed();
        }
        if is_due(self.due.key) {
            // The frame may come much later, when the window has just lost the keys.
            self.due.key = None;
            self.pacing.changed = true;
        }
        if is_due(self.due.check) {
            self.look_at_settings(now);
        }
        if is_due(self.due.save) {
            self.save_look(now);
        }
        self.mind_saved(now);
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

    fn front_mut(&mut self) -> Option<&mut Terminal> {
        let current = self.current()?;
        self.terminals.get_mut(&current)
    }

    /// Where the cursor is in the window, if it moved since this was last asked: left, top, width and height.
    pub fn cursor_moved(&mut self) -> Option<[f32; 4]> {
        let front = self.current()?;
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

    /// The main terminals of this window from the front to the back.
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
