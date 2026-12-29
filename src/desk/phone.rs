//! The phone on a desk: Go wireless and the card of the phone on the called drum, and what the phone is shown of the
//! terminals here.

use std::time::Instant;

use super::{Desk, Order};
use crate::cluster::Place;
use crate::outside::AirOrder;
use crate::phone::card::{Card, Part, State, above_box, name, rows, says, speaks};
use crate::phone::face::{Face, Stands};
use crate::stack::Number;
use crate::terminal::Life;
use crate::turn::Drum;

impl Desk {
    /// How the phone stands, as the windows know it.
    pub fn phone_stands(&mut self, stands: &Stands) {
        if self.phone != *stands {
            self.phone = stands.clone();
            self.over.changed = true;
        }
    }

    /// What the card of the phone shows.
    pub const fn phone(&self) -> &Face {
        &self.phone.face
    }

    /// "Go wireless", and "Show the phone": the called drum turns to the card of the phone. One that is open stays, and
    /// else it opens, as its key opens it. Without a phone the card gets a code.
    pub(super) fn go_wireless(&mut self, now: Instant) {
        self.close_menu();
        let wants_code = self.phone.paired.is_none()
            && !matches!(self.phone.face, Face::Code(_) | Face::Hint(_));
        if wants_code {
            // The card is on the ring before the drum opens, so that it does not change while it flies.
            self.phone.face = Face::Coming;
        }
        if !self.drum().is_some_and(Drum::is_called) {
            self.close_drum(now);
            self.call_drum_by_key(now);
        }
        let Some(open) = &mut self.over.drum else {
            self.phone.face = Face::None;
            return;
        };
        open.to_phone = true;
        self.over.changed = true;
        if wants_code {
            self.orders.push(Order::Wireless(AirOrder::Code));
        }
    }

    /// The card of the phone was taken: where the time of its code is over it gets a new one.
    pub(super) fn take_phone(&mut self) {
        if self.phone.face == Face::Over {
            self.orders.push(Order::Wireless(AirOrder::Code));
        }
    }

    /// The drum has closed: a code goes with it.
    pub(super) fn leave_phone(&mut self) {
        if self.phone.paired.is_none() && self.phone.has_card() {
            self.phone.face = Face::None;
            self.orders.push(Order::Wireless(AirOrder::NoCode));
        }
    }

    /// The cards of the terminals here, as a phone shows them. Their times are counted from when Draken began.
    pub fn phone_cards(&mut self, began: Instant, now: Instant) -> Vec<Card> {
        for one in self.terminals.values_mut() {
            one.refresh(now, &self.config);
        }
        let all = self.clusters.keys();
        all.filter_map(|root| self.phone_card(*root, began))
            .collect()
    }

    fn phone_card(&self, root: Number, began: Instant) -> Option<Card> {
        let cluster = &self.clusters.get(&root)?.cluster;
        let is_shown = self.shows_root() == Some(root);
        let seen: Vec<Number> = cluster.places().iter().filter_map(Place::number).collect();
        let part = |id: Number| {
            let one = self.terminals.get(&id)?;
            let state = match one.life {
                Life::Ended { .. } => State::Ended,
                Life::Starting | Life::Running(_) => one.moods.state(),
            };
            let since = one.moods.since().saturating_duration_since(began);
            Some(Part {
                id,
                name: name(one.title.as_deref(), one.folder.as_deref(), id),
                state,
                since_ms: u64::try_from(since.as_millis()).unwrap_or(u64::MAX),
                is_virtual: !is_shown || !seen.contains(&id),
            })
        };
        let parts: Vec<Part> = cluster.numbers().filter_map(part).collect();
        let screen = &self.terminals.get(&speaks(&parts)?.id)?.screen;
        let rows = rows(screen);
        let cursor = screen.cursor.map(|cursor| cursor.row);
        let (said, last) = says(above_box(&rows, cursor));
        Some(Card {
            id: root,
            name: parts.iter().find(|part| part.id == root)?.name.clone(),
            parts,
            said,
            last,
        })
    }
}
