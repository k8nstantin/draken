//! The phones on a desk: Control remotely and their card on the called drum, and what a phone is shown of the
//! terminals here.

use std::time::{Duration, Instant};

use super::{Desk, Order};
use crate::cluster::Place;
use crate::phone::ask::{Ask, read};
use crate::phone::card::{Card, Part, State, What, name, says, says_of, speaks};
use crate::phone::face::{Face, Stands};
use crate::phone::order::AirOrder;
use crate::phone::plain::{above_box, rows};
use crate::stack::Number;
use crate::terminal::{Life, Terminal};
use crate::turn::{Drum, Shows};

/// So long the card says that the phone has come, and then the drum closes. constant: the spec of issue 41.
const SAYS: Duration = Duration::from_secs(2); // constant: see above

impl Desk {
    /// How the phone stands, as the windows know it.
    pub fn phone_stands(&mut self, stands: &Stands) {
        if self.phone != *stands {
            self.phone = stands.clone();
            self.over.changed = true;
            if let Some(open) = &mut self.over.drum {
                open.closes = stands.came.filter(|_| open.asked).map(|came| came + SAYS);
            }
        }
    }

    /// What the card of the phone shows.
    pub const fn phone(&self) -> &Face {
        &self.phone.face
    }

    /// "Control remotely", and "New code": the called drum spins to the card of the phone, which gets a new code. One
    /// that is open stays, and else it opens, as its key opens it.
    pub(super) fn control_remotely(&mut self, now: Instant) {
        self.close_menu();
        if !self.drum().is_some_and(Drum::is_called) {
            self.close_drum(now);
        }
        // The card is on the ring before the drum opens, so that it does not change while it flies.
        let before = std::mem::replace(&mut self.phone.face, Face::Coming);
        if self.over.drum.is_none() {
            self.call_drum_by_key(now);
        }
        let is_calm = (self.ways.is_calm)();
        let ring = self.ring_with_front();
        let Some(open) = &mut self.over.drum else {
            self.phone.face = before;
            return;
        };
        (open.asked, open.closes, open.to_phone) = (true, None, !is_calm);
        if is_calm && open.drum.go_on_with(&ring, now) {
            open.drum.stand_on(Shows::Phone);
        }
        self.over.changed = true;
        self.orders.push(Order::Wireless(AirOrder::Code));
    }

    /// Whether the drum stays where it is whatever is clicked beside it: its card in the middle has a code, or it is
    /// on its way there.
    pub(super) fn keeps_drum(&self) -> bool {
        let open = self.over.drum.as_ref().filter(|open| open.asked);
        let is_there = |shows| shows == Some(Shows::Phone);
        self.phone.has_code()
            && open.is_some_and(|open| open.to_phone || is_there(open.drum.chosen()))
    }

    /// The card of the phone was taken: where the time of its code is over it gets a new one.
    pub(super) fn take_phone(&mut self) {
        if self.phone.face == Face::Over {
            if let Some(open) = &mut self.over.drum {
                open.asked = true;
            }
            self.orders.push(Order::Wireless(AirOrder::Code));
        }
    }

    /// The drum has closed that had asked for a code: that goes with it.
    pub(super) fn leave_phone(&mut self) {
        if self.phone.phones.all.is_empty() {
            self.phone.face = Face::None;
        }
        self.orders.push(Order::Wireless(AirOrder::NoCode));
    }

    /// What is due for the card in a turn: the drum spins to it once it has flown in, and closes a while after the
    /// phone has come, when nobody has turned it away from the card.
    pub(super) fn mind_card(&mut self, now: Instant) {
        let Some(open) = &mut self.over.drum else {
            return;
        };
        if open.to_phone && !open.drum.flies(now) {
            open.to_phone = false;
            open.drum.spin_to(Shows::Phone, now);
            self.over.changed = true;
        }
        if open.closes.is_some_and(|closes| closes <= now) {
            open.closes = None;
            if open.drum.chosen() == Some(Shows::Phone) {
                self.close_drum(now);
            }
        }
    }

    /// The cards of the terminals here, as a phone shows them. Their times are counted from when Draken began.
    pub fn phone_cards(&mut self, began: Instant, now: Instant) -> Vec<Card> {
        for one in self.terminals.values_mut() {
            one.refresh(now, &self.config);
            look_at(one, now);
        }
        let all = self.clusters.keys();
        all.filter_map(|root| self.phone_card(*root, began, now))
            .collect()
    }

    fn phone_card(&self, root: Number, began: Instant, now: Instant) -> Option<Card> {
        let cluster = &self.clusters.get(&root)?.cluster;
        let is_shown = self.shows_root() == Some(root);
        let seen: Vec<Number> = cluster.places().iter().filter_map(Place::number).collect();
        let part = |id: Number| {
            let one = self.terminals.get(&id)?;
            let Stance {
                state,
                what,
                since,
                ask,
            } = stance(one, now);
            let since = since.saturating_duration_since(began);
            Some(Part {
                id,
                name: name(one.title.as_deref(), one.folder.as_deref(), id),
                state,
                since_ms: u64::try_from(since.as_millis()).unwrap_or(u64::MAX),
                is_virtual: !is_shown || !seen.contains(&id),
                what,
                is_whole: one.modes().full_screen,
                ask,
            })
        };
        let parts: Vec<Part> = cluster.numbers().filter_map(part).collect();
        let speaks = speaks(&parts)?;
        let screen = &self.terminals.get(&speaks.id)?.screen;
        let rows = rows(screen);
        let cursor = screen.cursor.map(|cursor| cursor.row);
        let (said, last) = speaks
            .ask
            .as_ref()
            .map_or_else(|| says(above_box(&rows, cursor)), |ask| says_of(ask, &rows));
        Some(Card {
            id: root,
            name: parts.iter().find(|part| part.id == root)?.name.clone(),
            parts,
            said,
            last,
        })
    }
}

/// How a terminal stands for a phone.
struct Stance {
    state: State,
    what: What,
    since: Instant,
    ask: Option<Ask>,
}

/// Looks whether a question stands on the screen of a terminal. A view that is scrolled back shows what was before.
fn look_at(one: &mut Terminal, now: Instant) {
    if one.screen.scrolled_back > 0 {
        return;
    }
    one.standing.look(asked_on(one), now);
}

/// The question on the screen of a terminal at this moment. A shell at its prompt asks nothing, and a list with a mark
/// that others draw too is one only when the agent has told that it asks.
pub(super) fn asked_on(one: &Terminal) -> Option<Ask> {
    let has_told = one.moods.state() == State::Asks;
    let screen = Some(&one.screen).filter(|_| one.moods.what() != What::Shell)?;
    read(&rows(screen)).filter(|ask| ask.has_own_mark || has_told)
}

/// A question on the screen says more than the marks of an agent, which may have none.
fn stance(one: &Terminal, now: Instant) -> Stance {
    let of_marks = |state| Stance {
        state,
        what: one.moods.what(),
        since: one.moods.since(),
        ask: (state == State::Asks)
            .then(|| read(&rows(&one.screen)))
            .flatten(),
    };
    match (&one.life, one.standing.asks(now)) {
        (Life::Ended { .. }, _) => of_marks(State::Ended),
        (Life::Starting | Life::Running(_), Some((ask, since))) => Stance {
            state: State::Asks,
            what: What::Agent,
            since,
            ask: Some(ask.clone()),
        },
        (Life::Starting | Life::Running(_), None) => of_marks(one.moods.state()),
    }
}
