//! Terminals with their splits that go from one window to another, or out of sight and back. Nothing in them changes by
//! it: no program is told anything.

use std::time::Instant;

use tracing::info;

use super::far::{Due, Far};
use super::standing::Kept;
use super::{Desk, Order};
use crate::cluster::Reach;
use crate::frame::Frame;
use crate::lanes::Ticket;
use crate::layout::{holds, places};
use crate::list::{Numbers, order};
use crate::pace::Seen;
use crate::stack::Number;
use crate::terminal::{Life, Terminal};
use crate::turn::{Drum, Shows, Through};

/// What is said of what cannot be done while a window fills the screen. constant: the words of the notice.
pub const FILLING: &str = "Leave the full screen first";

/// The other windows, to look at what they have.
pub type Others<'a> = &'a [&'a Desk];

/// Whether the window shows something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Away {
    /// It does.
    #[default]
    No,
    /// All terminals are hidden, and Draken is too.
    Hidden,
    /// All terminals are hidden, and the operator has called for the drum.
    Called,
}

/// Where a main terminal stood, in points of the screens, and the screen that holds that place: left, top, width, height.
pub type Stood = ([f32; 2], [f32; 4]);

/// How far a window has come since it opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Began {
    /// It is the first window of Draken, and nothing was in it yet.
    #[default]
    First,
    /// It is a further window, and nothing was in it yet.
    Further,
    /// A terminal was here, or the called drum.
    Yes,
}

/// What a window has in common with the others, and what it knows of them.
#[derive(Default)]
pub(super) struct Among {
    pub(super) numbers: Numbers,
    /// Whether something was ever here, and which window it is until then.
    pub(super) began: Began,
    /// The main terminals that were in front here, the last one first.
    before: Vec<Number>,
    /// The main terminals of the other windows, and what is known of each.
    pub(super) elsewhere: Vec<Far>,
    /// The shells whose text is saved for a line that another window ordered.
    pub(super) for_other: Vec<Ticket>,
    /// What was said of such a line, for the window that ordered it.
    pub(super) word: Option<String>,
    /// What was ordered for a main terminal before its window had opened: a split, or that a virtual one comes back.
    pub(super) due: Option<(Number, Due)>,
    /// Those of this window that stand in the pictures of another one, and whether that waits for something new.
    lent: (Vec<Number>, bool),
    /// Whether one of those has changed.
    news: bool,
    pub(super) away: Away,
    /// Whether the operator has called since all were hidden. That the window has the keys says nothing: it has them for
    /// a moment more after it was hidden.
    is_called: bool,
    /// The room of every screen, in points, in the order in which the Mac counts them.
    screens: Vec<[f32; 4]>,
}

/// A main terminal with all its splits, on its way to another window.
pub struct Cargo {
    root: Number,
    kept: Kept,
    terminals: Vec<(Number, Terminal)>,
    /// How many pixels a point had where it comes from.
    scale: f32,
}

/// Where what comes to a window goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comes {
    /// It is shown.
    InFront,
    /// It stays hidden, behind all others.
    Hidden,
}

impl Desk {
    /// Every main terminal of Draken in the order in which this window turns through them.
    pub(super) fn all_in_order(&self) -> Vec<Number> {
        let far = self.among.elsewhere.iter().map(|far| far.root);
        let all: Vec<Number> = self.clusters.keys().copied().chain(far).collect();
        order(self.stack.front(), &self.among.before, &all)
    }

    /// The main terminals of this window, whether they are shown or not.
    pub fn roots(&self) -> impl Iterator<Item = Number> + '_ {
        self.clusters.keys().copied()
    }

    /// Whether this window has that main terminal.
    #[must_use]
    pub fn has(&self, root: Number) -> bool {
        self.clusters.contains_key(&root)
    }

    /// The main terminal that this window shows.
    #[must_use]
    pub fn shows_root(&self) -> Option<Number> {
        self.stack.front().filter(|_| self.among.away == Away::No)
    }

    /// Notes which one came to the front.
    pub(super) fn note_front(&mut self) {
        if let Some(front) = self.stack.front() {
            self.among.before.retain(|other| *other != front);
            self.among.before.insert(0, front);
        }
    }

    /// How many of those behind the one in front were shown here: only those are seen through the glass.
    pub(super) fn count_behind(&self) -> usize {
        let was_here = |number: &&Number| self.among.before.contains(number);
        self.stack.order().iter().take_while(was_here).count()
    }

    /// Something in the pictures of the drum has changed in another window.
    pub const fn has_news(&mut self) {
        self.over.changed = true;
    }

    /// Notes the rooms of all screens, in points.
    pub fn know_screens(&mut self, screens: Vec<[f32; 4]>) {
        self.among.screens = screens;
    }

    /// Where a main terminal of this window is, in words.
    #[must_use]
    pub fn place_in_words(&self, root: Number) -> String {
        if self.shows_root() != Some(root) {
            return "virtual".to_owned();
        }
        let own = self.standing.screen;
        let at = own.and_then(|own| self.among.screens.iter().position(|one| *one == own));
        format!("screen {}", at.unwrap_or(0) + 1)
    }

    /// The terminals of other windows that stand in the pictures of the drum here, and whether a new picture of them is
    /// waited for.
    #[must_use]
    pub fn borrows(&self, others: Others<'_>, now: Instant) -> (Vec<Number>, bool) {
        let all = self.pictured(others, now).into_iter();
        let far = all.filter(|number| !self.terminals.contains_key(number));
        (far.collect(), !self.over.changed)
    }

    /// Notes which terminals stand in the pictures of another window. What is new among them is copied at once.
    pub fn lend(&mut self, (numbers, is_awaited): (&[Number], bool), now: Instant) {
        let own = numbers.iter().copied();
        let own: Vec<Number> = own.filter(|one| self.terminals.contains_key(one)).collect();
        for number in own.iter().filter(|one| !self.among.lent.0.contains(one)) {
            if let Some(terminal) = self.terminals.get_mut(number) {
                terminal.refresh(now, &self.config);
                self.among.news = true;
            }
        }
        self.among.lent = (own, is_awaited);
    }

    /// Whether another window waits for something new of a terminal.
    pub(super) fn is_lent(&self, number: Number) -> bool {
        self.among.lent.1 && self.among.lent.0.contains(&number)
    }

    /// A terminal in the pictures of another window wrote something.
    pub(super) fn copy_lent(&mut self, number: Number, now: Instant) {
        if let Some(terminal) = self.terminals.get_mut(&number) {
            terminal.refresh(now, &self.config);
            self.among.news = true;
        }
    }

    /// Whether a terminal has changed that another window shows in its pictures.
    pub fn take_news(&mut self) -> bool {
        std::mem::take(&mut self.among.news)
    }

    /// Hands out a main terminal with all its splits. None while one of them starts or is about to close: whoever is to
    /// hear of that looks for it here.
    pub fn hand_over(&mut self, root: Number) -> Option<Cargo> {
        let all: Vec<Number> = self.clusters.get(&root)?.cluster.numbers().collect();
        let is_busy = |number: &Number| {
            let one = self.terminals.get(number);
            one.is_none_or(|one| matches!(one.life, Life::Starting) || self.is_closing(one.ticket))
        };
        if all.iter().any(is_busy) {
            return None;
        }
        if self.stack.front() == Some(root) {
            self.close_menu();
            self.filled = false;
        }
        self.stack.remove(root);
        let mut kept = self.clusters.remove(&root)?;
        kept.stay_on_the_way(self.standing.place);
        let take = |number: Number| Some((number, self.terminals.remove(&number)?));
        Some(Cargo {
            root,
            kept,
            terminals: all.into_iter().filter_map(take).collect(),
            scale: self.layout.scale,
        })
    }

    /// Where a hidden main terminal of this window stood, and the screen that holds that place, when one still does.
    #[must_use]
    pub fn stood(&self, root: Number) -> Option<Stood> {
        let at = self.clusters.get(&root)?.stood?;
        let mut screens = self.among.screens.iter();
        let screen = screens.find(|screen| holds(**screen, at))?;
        Some((at, *screen))
    }

    /// Takes in a main terminal with all its splits, as it was.
    pub fn receive(&mut self, cargo: Cargo, comes: Comes) {
        self.receive_at(cargo, comes, None);
    }

    /// Takes in a main terminal with all its splits, as it was. One that is shown stands where it stood, when that is
    /// given.
    pub fn receive_at(&mut self, cargo: Cargo, comes: Comes, stood: Option<Stood>) {
        let Cargo {
            root,
            mut kept,
            terminals,
            scale,
        } = cargo;
        if self.canvas.is_none() {
            // The window is still to open, on the same screen.
            self.layout.scale = scale;
            // Its fonts came first, and made the letters of its menu for another scale.
            self.set_letters();
            self.standing.takes_shape();
        }
        kept.scale_by(self.layout.scale / scale);
        if comes == Comes::InFront {
            kept.stood = None;
        }
        self.among.began = Began::Yes;
        self.clusters.insert(root, kept);
        for (number, mut terminal) in terminals {
            if (self.layout.scale - scale).abs() > f32::EPSILON {
                terminal.print = self.print(terminal.print.points);
            }
            self.terminals.insert(number, terminal);
        }
        if comes == Comes::Hidden {
            self.stack.put_last(root);
            return;
        }
        self.filled = false;
        self.stack.bring(root);
        self.open_as_large();
        match stood {
            // A window that is still to open stands there as soon as it has its first size.
            Some(stood) if self.canvas.is_none() => self.standing.comes = Some(stood),
            Some((at, screen)) => {
                self.standing.screen = Some(screen);
                self.stand_at(root, at);
            }
            None => {}
        }
        self.arrange();
        self.fit();
        self.front_changed();
    }

    /// Lets a window that is still to open have the size of what it shows.
    fn open_as_large(&mut self) {
        let Some((cluster, place)) = self.cluster().zip(self.place_of_front()) else {
            return;
        };
        let Reach { first, last } = cluster.reach();
        let sides = [last.across - first.across + 1, last.down - first.down + 1];
        let edges = 2.0 * self.config.edge_points;
        let mut long = sides
            .iter()
            .zip(place)
            .map(|(count, long)| places(*count) * long / self.layout.scale + edges);
        let size = [long.next(), long.next()].map(|side| side.unwrap_or(1.0));
        for order in &mut self.orders {
            if let Order::Open(wanted) = order {
                *wanted = size;
            }
        }
    }

    /// Hides the terminal in front with all its splits; everything in them runs on.
    pub(super) fn put_away(&mut self, now: Instant) {
        if self.pointer.filling {
            self.say(FILLING, now);
            return;
        }
        self.note_where_it_stood();
        self.orders.push(Order::PutAway);
    }

    /// Hides everything: the window stays, with nothing in it, and Draken goes out of sight until it is called.
    pub fn go_away(&mut self, now: Instant) {
        info!("all terminals are hidden");
        self.close_menu();
        self.close_drum(now);
        self.mouse_left();
        self.among.away = Away::Hidden;
        self.among.is_called = false;
        self.paint(now);
        self.orders.push(Order::Away);
    }

    /// The operator calls for the hidden terminals.
    pub const fn called(&mut self) {
        self.among.is_called = true;
    }

    /// Whether all terminals are hidden.
    #[must_use]
    pub fn is_away(&self) -> bool {
        self.among.away != Away::No
    }

    /// The picture of a window that shows nothing.
    pub(super) fn paint_nothing(&mut self) {
        self.frame = Frame::default();
        if self.pacing.shadow != Some(false) {
            self.pacing.shadow = Some(false);
            self.orders.push(Order::Shadow(false));
        }
    }

    /// What is due while all are hidden: the called drum when Draken is called, and out of sight again when none was
    /// taken.
    pub(super) fn mind_away(&mut self, now: Instant) {
        let is_called = self.among.is_called && self.seen == Seen::InFront;
        match self.among.away {
            Away::Hidden if is_called && self.ready() => {
                self.among.away = Away::Called;
                self.call_drum(now);
            }
            // Another window displays something: this one is of no use any more, and what it keeps goes there.
            Away::Called if self.over.drum.is_none() && self.any_displayed() => {
                self.orders.push(Order::PutAway);
            }
            Away::Called if self.over.drum.is_none() => {
                info!(
                    "the called drum was left with none taken: Draken goes out of sight until it is called"
                );
                self.among.away = Away::Hidden;
                self.among.is_called = false;
                self.orders.push(Order::Away);
            }
            Away::No | Away::Hidden | Away::Called => {}
        }
    }

    /// Shows a terminal again after all were hidden: where it stood, or in the middle of the screen of the mouse when
    /// that place is on none any more.
    pub(super) fn come_back(&mut self, root: Number) {
        self.among.away = Away::No;
        let still = self.stood(root);
        let Some(kept) = self.clusters.get_mut(&root) else {
            return;
        };
        kept.stood = None;
        let selected = kept.cluster.selected();
        if let Some((at, screen)) = still {
            self.standing.screen = Some(screen);
            self.stand_at(root, at);
        } else {
            self.stand_in_the_middle(root);
        }
        if let Some(selected) = selected {
            self.select(selected);
        }
        self.arrange();
        self.fit();
        self.front_changed();
    }

    /// A new terminal from the drum, also while all are hidden: it is shown, where the last one stood, and the drum
    /// closes. With no number left Draken says so, and the drum stays.
    pub(super) fn open_after_away(&mut self, now: Instant) {
        if self.free_number(now).is_none() {
            return;
        }
        self.close_drum(now);
        self.among.away = Away::No;
        self.open_terminal(now);
    }

    /// Takes a main terminal, wherever it is. One of another window is fetched.
    pub(super) fn take_root(&mut self, root: Number) {
        if self.is_away() && self.has(root) {
            self.come_back(root);
        } else if let Some(kept) = self.clusters.get(&root) {
            if let Some(number) = kept.cluster.selected() {
                self.select(number);
            }
        } else if self.far_one(root).is_some() {
            self.orders.push(Order::Fetch(root));
        }
    }

    /// Cmd N on a drum: the terminal in the middle is displayed in a window of its own. With the front or an outline
    /// in the middle there is none, and a new one comes.
    pub(super) fn new_window_on_drum(&mut self, now: Instant) {
        match self.drum().and_then(|drum| drum.chosen()) {
            Some(Shows::Terminal(root)) => self.show_beside(root, now),
            Some(Shows::Front | Shows::Phone | Shows::Empty(_)) => self.new_window_for_none(now),
            None => {}
        }
    }

    /// A new window where the drum shows no terminal: with a new terminal while one is displayed, and as a new tab
    /// does it while none is.
    pub(super) fn new_window_for_none(&mut self, now: Instant) {
        if self.any_displayed() {
            self.close_drum(now);
            self.orders.push(Order::NewWindow);
        } else {
            self.open_after_away(now);
        }
    }

    /// Displays a main terminal that the drum shows in a window of its own, and closes the drum. A split that the
    /// drum of a place shows stays where it is.
    pub(super) fn show_beside(&mut self, root: Number, now: Instant) {
        let through = self.drum().map(Drum::through);
        if through != Some(Through::Terminals) {
            return;
        }
        self.close_drum(now);
        if self.is_away() && self.has(root) {
            self.come_back(root);
        } else {
            self.orders.push(Order::Beside(root));
        }
    }

    /// After the one in front has closed: the one that was here before comes up. Answers false when there was none, and
    /// other windows show something: then this one is of no use any more.
    pub(super) fn has_next(&mut self) -> bool {
        let mut before = self.among.before.iter();
        if let Some(next) = before.find(|root| self.clusters.contains_key(root)) {
            self.stack.bring(*next);
            return true;
        }
        self.is_alone()
    }
}
