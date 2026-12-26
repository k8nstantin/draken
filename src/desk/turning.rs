//! The drum on the desk: what opens it, the wheel, the keys and the clicks while it is open, and what is taken in the end.
//! While it is open no key and no wheel reaches a program.

use std::time::Instant;

use tracing::info;

use super::pointer::Holding;
use super::wheel::REST;
use super::{Desk, Order, Others};
use crate::cluster::{At, Cluster, Place};
use crate::commands::{Command, command};
use crate::compose::{Pictured, Shape, Shot, View, called};
use crate::config::NAME;
use crate::keys::{Key, Mods, Press};
use crate::layout::{Room, places};
use crate::mouse::Button;
use crate::stack::Number;
use crate::turn::{Drum, Hold, STEP, Stage, Through, Zoom};

/// The most small screens that are drawn with their text. constant: five pictures with five each, and so many stay
/// inside the budget of a frame.
const SCREENS: usize = 25;

/// The drum while it is open.
pub(super) struct Open {
    pub(super) drum: Drum,
    /// Where its middle is wanted on the screen, in points. It stays there while it turns.
    middle: [f32; 2],
    /// Whether Cmd was let go since the last turn of the desk.
    let_go: bool,
    /// How many small screens had no text in the last frame.
    empty: usize,
}

impl Desk {
    /// The drum, while it is open.
    #[must_use]
    pub fn drum(&self) -> Option<&Drum> {
        self.over.drum.as_ref().map(|open| &open.drum)
    }

    /// All that a drum goes through, as it is now.
    fn ring(&self, through: Through) -> Vec<Number> {
        match through {
            Through::Terminals => self.all_in_order(),
            Through::Place(at) => {
                let place = self.cluster().and_then(|one| one.place(at));
                place.map_or_else(Vec::new, |place| place.ring().to_vec())
            }
        }
    }

    /// Opens the drum with all terminals in the middle of the screen, for an operator who called for it. False when there
    /// is only one.
    pub(super) fn open_drum_of_all(&mut self, now: Instant) -> bool {
        self.start_drum(Through::Terminals, (Hold::Open, 0), now);
        self.over.drum.is_some()
    }

    /// Opens the drum at a place of the cluster in front, and turns it by so many: with all terminals at the main place,
    /// else with all that run at that place.
    fn open_drum(&mut self, through: Through, how: (Hold, i32), now: Instant) {
        self.close_menu();
        if !self.covered() && self.pointer.holding == Holding::Nothing {
            self.start_drum(through, how, now);
        }
    }

    fn start_drum(&mut self, through: Through, (hold, by): (Hold, i32), now: Instant) {
        let on = match through {
            Through::Terminals => self.stack.front(),
            Through::Place(at) => self
                .cluster()
                .and_then(|one| one.place(at))
                .and_then(Place::number),
        };
        let ring = self.ring(through);
        let Some(mut drum) = on.and_then(|on| Drum::open((through, ring), on, hold, now)) else {
            let nothing = match through {
                Through::Terminals => "This is the only terminal: Cmd T makes another one",
                Through::Place(_) => "Nothing runs behind this split: Cmd B adds a virtual one",
            };
            self.say(nothing, now);
            return;
        };
        drum.step(by, now);
        self.mouse_left();
        self.over.changed = true;
        self.over.drum = Some(Open {
            drum,
            middle: self.middle_of(through),
            let_go: false,
            empty: 0,
        });
    }

    /// Where the middle of the drum is wanted: at the place it goes through, and with terminals halfway down the screen.
    /// While nothing is shown it is the middle of the screen.
    fn middle_of(&self, through: Through) -> [f32; 2] {
        let [left, top, wide, high] = self.screen();
        if self.is_away() {
            return [left + wide / 2.0, top + high / 2.0];
        }
        let at = match through {
            Through::Terminals => At::ROOT,
            Through::Place(at) => at,
        };
        let of_window = self.layout.window.map(|side| side / 2.0);
        let [x, y] = if self.filled {
            of_window
        } else {
            let [x, y, w, h] = self.place_at(at);
            [x + w / 2.0, y + h / 2.0]
        };
        let [x, y] = self.on_screen([x, y]);
        match through {
            Through::Terminals => [x.clamp(left, left + wide), top + high / 2.0],
            Through::Place(_) => [x, y],
        }
    }

    /// The drum by key at the selected place.
    pub(super) fn turn_place(&mut self, now: Instant) {
        if let Some(at) = self.cluster().map(Cluster::selected_at) {
            self.open_drum(through(at), (Hold::Held, 1), now);
        }
    }

    /// The drum with all terminals by key, from any split.
    pub(super) fn turn_terminals(&mut self, now: Instant) {
        self.open_drum(Through::Terminals, (Hold::Held, 1), now);
    }

    /// The drum by a click on the count of a terminal. Nothing holds it open.
    pub(super) fn turn_by_click(&mut self, number: Number, now: Instant) {
        if let Some(at) = self.at_of(number) {
            self.open_drum(through(at), (Hold::Free, 1), now);
        }
    }

    /// Where a terminal of the cluster in front stands.
    fn at_of(&self, number: Number) -> Option<At> {
        Some(self.cluster()?.place_of(number)?.at)
    }

    /// The wheel turned with Cmd alone over a terminal: the drum of its place opens, one step further. Answers whether
    /// it was for that.
    pub(super) fn wheel_opens_drum(&mut self, pixels: f32, mods: Mods, now: Instant) -> bool {
        if mods != Mods::CMD {
            return false;
        }
        let at = self.pointed().and_then(|number| self.at_of(number));
        if let Some(at) = at {
            let by = if pixels > 0.0 { -1 } else { 1 };
            self.open_drum(through(at), (Hold::Held, by), now);
        }
        true
    }

    /// The wheel turned. Answers whether the drum took it, or has just closed: a wheel goes on turning by itself for a
    /// while, and the text would run away under the mouse.
    pub(super) fn wheel_on_drum(&mut self, pixels: f32, mods: Mods, now: Instant) -> bool {
        self.take_let_go(now);
        let points = pixels / self.layout.scale;
        if let Some(open) = &mut self.over.drum {
            self.last_input = now;
            if mods.has(Mods::CMD) {
                open.drum.hold(Hold::Held);
            }
            open.drum.turn(points, now);
            self.over.changed = true;
            return true;
        }
        let spent = self.over.spent.take();
        self.over.spent = spent
            .filter(|since| now.saturating_duration_since(*since) < REST)
            .map(|_| now);
        self.over.spent.is_some()
    }

    /// How far the wheel turns by one line, in pixels: a row under the mouse, and one picture of the drum.
    #[must_use]
    pub fn wheel_line(&self, mods: Mods) -> f32 {
        if self.over.drum.is_some() || mods == Mods::CMD {
            STEP * self.layout.scale
        } else {
            self.row_height()
        }
    }

    /// A key was pressed. Answers whether the drum took it: while it is open it takes all of them.
    pub(super) fn key_on_drum(&mut self, press: &Press, now: Instant) -> bool {
        self.take_let_go(now);
        let Some(open) = &mut self.over.drum else {
            return false;
        };
        self.last_input = now;
        if press.mods.has(Mods::CMD) {
            open.drum.hold(Hold::Held);
        }
        let is_j = matches!(press.key, Key::Char('j' | 'J'));
        if press.key == Key::Down || is_j {
            open.drum.step(1, now);
        } else if press.key == Key::Up {
            open.drum.step(-1, now);
        } else if press.key == Key::Return {
            self.take_chosen(now);
        } else if press.key == Key::Escape {
            self.close_drum(now);
        } else {
            let through = open.drum.through();
            match command(press) {
                Some(Command::NewWindow) => self.take_beside(now),
                Some(Command::NewTerminal) if self.is_away() => self.open_after_away(now),
                Some(_) | None => self.size_drum(through, press),
            }
        }
        self.over.changed = true;
        true
    }

    /// The keys that size the letters size the drum while it is open, and the cluster in front keeps it so.
    fn size_drum(&mut self, through: Through, press: &Press) {
        let zoom = match command(press) {
            Some(Command::Larger) => self.zoom().larger(through),
            Some(Command::Smaller) => self.zoom().smaller(through),
            Some(Command::ResetLook) => Zoom::default(),
            Some(_) | None => return,
        };
        self.keep_zoom(zoom);
    }

    /// The left button went down at a point of the screen, in pixels: a picture there is taken, and beside them the
    /// drum closes. What letting go of Cmd takes is not taken first: the press is where the keys go away from the window.
    pub(super) fn press_on_drum(&mut self, at: [f32; 2], button: Button, now: Instant) {
        let stage = self.stage();
        let Some(open) = &self.over.drum else {
            return;
        };
        let (number, through) = (open.drum.at(at, &stage, now), open.drum.through());
        match number {
            Some(_) if button != Button::Left => {}
            Some(number) => {
                self.close_drum(now);
                self.take(through, number, now);
            }
            None => self.close_drum(now),
        }
    }

    /// The operator let go of Cmd: the one in the middle is taken, in the next turn or before the next key or wheel.
    ///
    /// The Mac says the same when the window loses the keys, and that it lost them only after it. Then the drum has
    /// closed before the turn, and nothing is taken.
    pub const fn let_go_of_cmd(&mut self) {
        if let Some(open) = &mut self.over.drum {
            open.let_go = open.drum.is_held();
        }
    }

    fn take_let_go(&mut self, now: Instant) {
        if self.over.drum.as_ref().is_some_and(|open| open.let_go) {
            self.take_chosen(now);
        }
    }

    fn take_chosen(&mut self, now: Instant) {
        let Some(open) = &self.over.drum else {
            return;
        };
        let (number, through) = (open.drum.chosen(), open.drum.through());
        self.close_drum(now);
        if let Some(number) = number {
            self.take(through, number, now);
        }
    }

    /// Brings one: a terminal with its cluster as that was left, wherever it is, or a split that is seen at its place from
    /// now on.
    fn take(&mut self, through: Through, number: Number, now: Instant) {
        self.last_input = now;
        match through {
            Through::Terminals => self.take_root(number),
            Through::Place(_) => self.select(number),
        }
    }

    /// Closes the drum, and changes nothing more.
    pub(super) fn close_drum(&mut self, now: Instant) {
        if self.over.drum.take().is_some() {
            self.over.spent = Some(now);
            self.pacing.changed = true;
        }
    }

    /// What is due for the drum in a turn: it takes the one in the middle, and what has closed leaves it. It closes when
    /// nothing is left to turn to, and when a question opens.
    pub(super) fn mind_drum(&mut self, now: Instant) {
        self.take_let_go(now);
        let Some(drum) = self.drum() else {
            return;
        };
        if drum.takes_at().is_some_and(|at| at <= now) {
            self.take_chosen(now);
            return;
        }
        let ring = self.ring(drum.through());
        // While nothing is shown no question is seen: it comes with the terminal.
        let is_asked = !self.asked.is_empty() && !self.is_away();
        if let Some(open) = &mut self.over.drum
            && (!open.drum.go_on_with(&ring, now) || is_asked)
        {
            self.close_drum(now);
        }
    }

    /// The room the pictures have, in pixels of the window over the screen.
    pub(super) fn stage(&self) -> Stage {
        let scale = self.layout.scale;
        let [left, top, wide, high] = self.screen();
        let middle = self.over.drum.as_ref();
        let [x, y] = middle.map_or([left, top], |open| open.middle);
        Stage {
            screen: [wide * scale, high * scale],
            zoom: self.zoom(),
            middle: [(x - left) * scale, (y - top) * scale],
        }
    }

    /// Every terminal in the pictures that are seen now, those of the other windows too.
    pub(super) fn pictured(&self, others: Others<'_>, now: Instant) -> Vec<Number> {
        let Some(drum) = self.drum() else {
            return Vec::new();
        };
        let through = drum.through();
        let cards = drum.cards(&self.stage(), now).into_iter();
        let shown = cards.flat_map(|card| match through {
            Through::Terminals => self
                .owner_of(card.number, others)
                .map_or_else(Vec::new, |desk| desk.seen_of(card.number)),
            Through::Place(_) => vec![card.number],
        });
        shown.collect()
    }

    /// The window that has a main terminal: this one, or another one.
    fn owner_of<'a>(&'a self, root: Number, others: Others<'a>) -> Option<&'a Self> {
        let mut all = others.iter().copied();
        if self.has(root) {
            Some(self)
        } else {
            all.find(|desk| desk.has(root))
        }
    }

    /// The ones that are seen at the places of a cluster.
    fn seen_of(&self, root: Number) -> Vec<Number> {
        let kept = self.clusters.get(&root);
        kept.map_or_else(Vec::new, |kept| {
            let all = kept.cluster.places().iter();
            all.filter_map(Place::number).collect()
        })
    }

    /// The pictures as they are drawn now, the nearest last. Only so many small screens have their text: beginning with
    /// the nearest picture.
    pub(super) fn shots<'a>(&'a self, others: Others<'a>, now: Instant) -> Vec<Shot<'a>> {
        let Some(drum) = self.drum() else {
            return Vec::new();
        };
        let stage = self.stage();
        let cards = drum.cards(&stage, now).into_iter();
        let shot = |card: crate::turn::Card| {
            let shows = match drum.through() {
                Through::Terminals => self
                    .owner_of(card.number, others)
                    .and_then(|desk| desk.picture_of(card.number, now)),
                Through::Place(at) => self.picture_at(at, card, now),
            };
            Some(Shot {
                card,
                size: drum.size(&stage),
                shows: shows?,
                texts: 0,
            })
        };
        let mut shots: Vec<Shot<'a>> = cards.filter_map(shot).collect();
        let mut left = SCREENS;
        for shot in shots.iter_mut().rev() {
            shot.texts = shot.shows.views.len().min(left);
            left -= shot.texts;
        }
        shots
    }

    fn small_view(&self, number: Number, place: [f32; 4], now: Instant) -> Option<View<'_>> {
        let one = self.terminals.get(&number)?;
        let room: Room = self.layout.room(place, one.print.cell);
        let seen = (number, room, crate::compose::Site::default());
        Some(super::painting::view(seen, one, &self.config, now, false))
    }

    /// The picture of a terminal: its whole cluster as it stands.
    fn picture_of(&self, root: Number, now: Instant) -> Option<Pictured<'_>> {
        let cluster = &self.clusters.get(&root)?.cluster;
        let [wide, high] = self.place_of(root);
        let view = |place: &Place| {
            let [left, top] = [places(place.at.across) * wide, places(place.at.down) * high];
            self.small_view(place.number()?, [left, top, wide, high], now)
        };
        let splits = cluster.count().saturating_sub(1);
        let hidden = cluster.count().saturating_sub(cluster.places().len());
        let says = match (splits, hidden) {
            (0, _) => "no splits".to_owned(),
            (1, 0) => "1 split".to_owned(),
            (_, 0) => format!("{splits} splits"),
            (1, _) => format!("1 split, {hidden} virtual"),
            (..) => format!("{splits} splits, {hidden} virtual"),
        };
        Some(Pictured {
            shape: Shape::Cluster(cluster.reach(), [wide, high]),
            views: cluster.places().iter().filter_map(view).collect(),
            name: self.name_of(root)?,
            says: format!("{says}, {}", self.place_in_words(root)),
            calls: cluster.numbers().any(|one| self.is_calling(one)),
        })
    }

    /// The picture of one split.
    fn picture_at(&self, at: At, card: crate::turn::Card, now: Instant) -> Option<Pictured<'_>> {
        let [wide, high] = self.standing.place;
        let place = self.cluster()?.place(at)?;
        let view = self.small_view(card.number, [0.0, 0.0, wide, high], now)?;
        Some(Pictured {
            shape: Shape::Alone,
            views: vec![view],
            name: self.name_of(card.number)?,
            says: format!(
                "{} of {}",
                place.count_of(card.number)? + 1,
                place.ring().len()
            ),
            calls: self.is_calling(card.number),
        })
    }

    fn name_of(&self, number: Number) -> Option<String> {
        let title = self.terminals.get(&number)?.title.as_deref();
        let called = called(!self.clusters.contains_key(&number), number);
        Some(format!("{called}  {}", title.unwrap_or(NAME)))
    }

    /// Notes how many small screens are left empty in a frame, and says so in the log when that changed.
    pub(super) fn note_empty(&mut self, count: usize) {
        if let Some(open) = &mut self.over.drum
            && open.empty != count
        {
            open.empty = count;
            info!(
                count,
                most = SCREENS,
                "small screens of the drum are drawn without text"
            );
        }
    }

    /// Orders the window over the screen, or that it goes, when that is another one than before.
    pub(super) fn order_over(&mut self, wanted: Option<[f32; 4]>) {
        if self.over.ordered != wanted {
            self.over.ordered = wanted;
            self.over.size = None;
            self.orders.push(Order::Over(wanted));
        }
    }
}

/// What the drum of a place goes through: at the main one all terminals.
fn through(at: At) -> Through {
    if at == At::ROOT {
        Through::Terminals
    } else {
        Through::Place(at)
    }
}
