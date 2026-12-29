//! The pictures of the drum on the desk: what each shows, of this window and of the others, and what the front says.

use std::time::Instant;

use tracing::info;

use super::{Desk, Others};
use crate::cluster::{At, Place};
use crate::compose::{Pictured, Shape, Shot, Side, Turned, View, called};
use crate::config::NAME;
use crate::front::{Counts, Says, phrase, report};
use crate::layout::{Room, places};
use crate::stack::Number;
use crate::turn::{Card, Shows, Through};

/// The most small screens that are drawn with their text. constant: five pictures with five each, and so many stay
/// inside the budget of a frame.
const SCREENS: usize = 25;

impl Desk {
    /// Every terminal in the pictures that are seen now, those of the other windows too.
    pub(super) fn pictured(&self, others: Others<'_>, now: Instant) -> Vec<Number> {
        let Some(drum) = self.drum() else {
            return Vec::new();
        };
        let through = drum.through();
        let cards = drum.cards(&self.stage(), now).into_iter();
        let shown = cards.flat_map(|card| match (through, card.shows) {
            (_, Shows::Front | Shows::Phone | Shows::Empty(_)) => Vec::new(),
            (Through::Terminals, Shows::Terminal(root)) => self
                .owner_of(root, others)
                .map_or_else(Vec::new, |desk| desk.seen_of(root)),
            (Through::Place(_), Shows::Terminal(number)) => vec![number],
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

    /// The drum as it is drawn now: its pictures, how far it has flown in, its arrows and its bar.
    pub(super) fn turned_drum<'a>(&'a self, others: Others<'a>, now: Instant) -> Turned<'a> {
        Turned {
            shots: self.shots(others, now),
            come: self.drum().map_or(1.0, |drum| drum.come(now)),
            solid: self.over.level.now(now, self.config.glass_fade_ms),
            arrows: self.arrows(now),
            bar: self.bar_of_drum(now),
        }
    }

    /// The pictures as they are drawn now, the nearest last. Only so many small screens have their text: beginning with
    /// the nearest picture.
    fn shots<'a>(&'a self, others: Others<'a>, now: Instant) -> Vec<Shot<'a>> {
        let Some(drum) = self.drum() else {
            return Vec::new();
        };
        let stage = self.stage();
        let cards = drum.cards(&stage, now).into_iter();
        let shot = |card: Card| {
            let shows = match (drum.through(), card.shows) {
                (Through::Terminals | Through::Place(_), Shows::Front) => {
                    Side::Front(self.says(others, drum.flies(now)))
                }
                (Through::Terminals | Through::Place(_), Shows::Phone) => {
                    Side::Phone(&self.phone.face)
                }
                (Through::Terminals | Through::Place(_), Shows::Empty(_)) => Side::Empty,
                (Through::Terminals, Shows::Terminal(root)) => Side::Terminal(
                    self.owner_of(root, others)
                        .and_then(|desk| desk.picture_of(root, now))?,
                ),
                (Through::Place(at), Shows::Terminal(number)) => {
                    Side::Terminal(self.picture_at(at, number, now)?)
                }
            };
            Some(Shot {
                card,
                size: drum.size(&stage),
                shows,
                texts: 0,
            })
        };
        let mut shots: Vec<Shot<'a>> = cards.filter_map(shot).collect();
        let mut left = SCREENS;
        for shot in shots.iter_mut().rev() {
            shot.texts = shot.shows.views().len().min(left);
            left -= shot.texts;
        }
        shots
    }

    /// The phrase of the front now: that of the day when Draken starts, and the next one with every turn of the drum
    /// in this window.
    #[must_use]
    pub fn phrase(&self) -> &'static str {
        phrase(self.ways.outside.day(), self.over.times_turned())
    }

    /// What the front says now: its phrase, and the report of the whole list.
    fn says(&self, others: Others<'_>, flies: bool) -> Says {
        Says {
            phrase: self.phrase(),
            report: report(self.counts(others)),
            flies,
        }
    }

    /// What the whole list holds: the terminals of this window and of the others.
    #[must_use]
    pub fn counts(&self, others: Others<'_>) -> Counts {
        let own = |desk: &Self| {
            let shown = desk.shows_root();
            let count = |all: Counts, (root, kept): (&Number, &super::standing::Kept)| {
                all.with(Counts {
                    terminals: 1,
                    splits: kept.cluster.count().saturating_sub(1),
                    virtuals: usize::from(shown != Some(*root)) + kept.cluster.virtuals().len(),
                })
            };
            desk.clusters.iter().fold(Counts::default(), count)
        };
        let others = others.iter().map(|desk| own(desk));
        others.fold(own(self), Counts::with)
    }

    fn small_view(&self, number: Number, place: [f32; 4], now: Instant) -> Option<View<'_>> {
        let one = self.terminals.get(&number)?;
        let room: Room = self.layout.room(place, one.print.cell);
        let seen = (number, room, crate::compose::Site::default());
        Some(super::painting::view(seen, one, &self.config, now, false))
    }

    /// The picture of a terminal: its whole cluster as it stands.
    pub(super) fn picture_of(&self, root: Number, now: Instant) -> Option<Pictured<'_>> {
        let cluster = &self.clusters.get(&root)?.cluster;
        let [wide, high] = self.place_of(root);
        let view = |place: &Place| {
            let [left, top] = [places(place.at.across) * wide, places(place.at.down) * high];
            self.small_view(place.number()?, [left, top, wide, high], now)
        };
        let splits = cluster.count().saturating_sub(1);
        let virtuals = cluster.virtuals().len();
        let says = match (splits, virtuals) {
            (0, _) => "no splits".to_owned(),
            (1, 0) => "1 split".to_owned(),
            (_, 0) => format!("{splits} splits"),
            (1, _) => format!("1 split, {virtuals} virtual"),
            (..) => format!("{splits} splits, {virtuals} virtual"),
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
    fn picture_at(&self, at: At, number: Number, now: Instant) -> Option<Pictured<'_>> {
        let [wide, high] = self.standing.place;
        let place = self.cluster()?.place(at)?;
        let view = self.small_view(number, [0.0, 0.0, wide, high], now)?;
        Some(Pictured {
            shape: Shape::Alone,
            views: vec![view],
            name: self.name_of(number)?,
            says: format!("{} of {}", place.count_of(number)? + 1, place.ring().len()),
            calls: self.is_calling(number),
        })
    }

    /// The virtual splits of a terminal, the lowest number first, each with its name as its bar has it.
    pub(super) fn virtuals_of(&self, root: Number) -> Vec<(Number, String)> {
        let kept = self.clusters.get(&root).into_iter();
        let all = kept.flat_map(|kept| kept.cluster.virtuals());
        all.filter_map(|number| Some((number, self.name_of(number)?)))
            .collect()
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
}
