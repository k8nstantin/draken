//! Drawing one frame.

use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::rolling::SCREENS;
use super::{Desk, Order};
use crate::compose::{Pictured, Scene, Shot, Streak, View, compose};
use crate::config::Config;
use crate::error::Error;
use crate::frame::{Frame, Layer, Paint, Quad};
use crate::layout::{Layout, Room};
use crate::look::Print;
use crate::mood::Mood;
use crate::pace::{Motion, Seen};
use crate::parts::Parts;
use crate::roll::{Card, Spot, Through};
use crate::sheet::Sheet;
use crate::stack::{Number, Place};
use crate::stock::Stock;
use crate::terminal::{Call, Life, Terminal};
use crate::units::share;

/// How long the rain takes to take over.
const TAKE_OVER: Duration = Duration::from_millis(1_500); // constant: the look of the effect

impl Desk {
    /// What is drawn: a terminal with its splits, or those without any from the back to the front, one behind the other.
    /// Behind a solid one nothing is.
    pub(super) fn drawn(&self, now: Instant) -> Vec<Place> {
        let numbers = |parts: &Parts| -> Vec<Number> {
            let drawn = parts.drawn(&self.layout).into_iter();
            drawn.map(|(number, _)| number).collect()
        };
        if let Some(parts) = self.parts().filter(|parts| parts.has_splits()) {
            let place = |number| Place {
                number,
                depth: 0.0,
                melt: 0.0,
                presence: 1.0,
            };
            return numbers(parts).into_iter().map(place).collect();
        }
        let melt = self.stack.melt(now, self.config.dissolve_settle_ms);
        let mut places = self.stack.places(melt, self.config.stack_visible);
        // One with splits comes up from behind with all of them, as they stand in the window.
        let with_splits = |place: &Place| -> Vec<Place> {
            let parts = self.parts.get(&place.number);
            let numbers = parts.map_or_else(Vec::new, numbers).into_iter();
            numbers.map(|number| Place { number, ..*place }).collect()
        };
        let solid = |place: &Place| {
            let fade = self.config.glass_fade_ms;
            let is_solid = |one: &Place| {
                let look = self.terminals.get(&one.number).map(|one| one.look);
                look.is_some_and(|look| look.background_level.now(now, fade) >= 1.0)
            };
            place.melt <= 0.0 && place.presence >= 1.0 && with_splits(place).iter().all(is_solid)
        };
        if let Some(cover) = places.iter().rposition(solid) {
            places.drain(..cover);
        }
        places.iter().flat_map(with_splits).collect()
    }

    /// Draws a frame, or notes that it failed; the next try comes later each time.
    pub(super) fn paint(&mut self, others: &[(Card, Pictured<'_>)], now: Instant) {
        let passed = self
            .pacing
            .last
            .map_or(Duration::ZERO, |last| now.saturating_duration_since(last));
        self.pacing.last = Some(now);
        self.pacing.changed = false;
        self.due.key = None;
        self.pacing.under_way = self.motion(now) == Motion::Quick;
        self.pacing.moods = self.moods(now);
        let places = self.drawn(now);
        let mut fresh = 0.0;
        for place in &places {
            if let Some(terminal) = self.terminals.get_mut(&place.number) {
                fresh = terminal.refresh(now, &self.config).max(fresh);
            }
        }
        for number in self.pictured_here() {
            if let Some(terminal) = self.terminals.get_mut(&number) {
                terminal.refresh(now, &self.config);
            }
        }
        self.rain.advance(passed, fresh);
        self.throw_shadow(&places, now);
        self.compose(others, places, now);
        let Some(canvas) = &mut self.canvas else {
            return;
        };
        let shown = canvas.begin().and_then(|()| {
            canvas.keep(&self.stock.letters.take_uploads());
            canvas.show(&self.frame)
        });
        self.note(shown);
    }

    fn note(&mut self, shown: Result<(), Error>) {
        match shown {
            Ok(()) => {
                if self.pacing.failures > 0 {
                    info!(failures = self.pacing.failures, "frames are shown again");
                }
                self.pacing.failures = 0;
                let letters = !self.stock.letters.is_empty();
                if self.pacing.shown != Some(true) && self.pacing.shown != Some(letters) {
                    let ms = Instant::now()
                        .saturating_duration_since(self.started)
                        .as_millis();
                    info!(ms, letters, "first picture");
                    self.pacing.shown = Some(letters);
                }
            }
            Err(error) => {
                self.pacing.failures = self.pacing.failures.saturating_add(1);
                self.pacing.changed = true;
                // Whatever was on the graphics chip may be gone with it.
                self.stock.empty();
                warn!(%error, failures = self.pacing.failures, next = "tried again", "frame not shown");
            }
        }
    }

    /// The shadow is off while the background is clear: it would be the shadow of the letters.
    fn throw_shadow(&mut self, places: &[Place], now: Instant) {
        let fade = self.config.glass_fade_ms;
        let level = |place: &Place| {
            self.terminals
                .get(&place.number)
                .map(|one| one.look.background_level)
        };
        let solid = |place: &Place| level(place).is_some_and(|level| level.now(now, fade) >= 1.0);
        // One behind another is not asked: what is in front of it decides. Splits have nothing in front of them.
        let front = if self.is_split() {
            places
        } else {
            places.last().map(std::slice::from_ref).unwrap_or(&[])
        };
        let solid = !front.is_empty() && front.iter().all(solid);
        if self.pacing.shadow != Some(solid) {
            self.pacing.shadow = Some(solid);
            self.orders.push(Order::Shadow(solid));
        }
    }

    fn compose(&mut self, others: &[(Card, Pictured<'_>)], places: Vec<Place>, now: Instant) {
        let Some(mut fonts) = self.fonts.take() else {
            self.frame = opening(self.layout, self.own, &self.config);
            return;
        };
        // They are set aside while the frame is put together of everything else.
        let mut stock = std::mem::replace(&mut self.stock, Stock::new(0));
        let mut frame = std::mem::take(&mut self.frame);
        let spots = self.spots();
        let own = self.pictures(&spots, now);
        let shots = shots(&spots, &own, others);
        let empty = shots.iter().map(|shot| shot.shows.views.len() - shot.texts);
        let empty = empty.sum();
        let roll = self.roll.is_some().then_some(shots.as_slice());
        let sheets = self.sheets();
        let scene = self.scene((places, roll, &sheets), now);
        let lit = scene.strip.call.is_some();
        // A full store is emptied, and then it holds what this frame needs, and no more.
        if compose(&scene, &mut stock, &mut *fonts, &mut frame).is_err() {
            stock.empty();
            if compose(&scene, &mut stock, &mut *fonts, &mut frame).is_err() {
                warn!(
                    next = "letters are missing",
                    "more different letters than letter_store_max"
                );
            }
        }
        (self.fonts, self.stock, self.frame) = (Some(fonts), stock, frame);
        self.pacing.lit = lit;
        self.note_empty(empty);
    }

    /// The pictures of this window that the preview shows.
    fn pictures(&self, spots: &[(Card, Spot)], now: Instant) -> Vec<(Card, Pictured<'_>)> {
        let is_side = self
            .roll
            .as_ref()
            .is_some_and(|preview| matches!(preview.roll.through(), Through::Side { .. }));
        let here = spots.iter().filter(|(card, _)| card.window.is_none());
        let pictured = |(card, _): &(Card, Spot)| {
            let pictured = if is_side {
                self.pictured_split(card.number, now)
            } else {
                self.pictured(card.number, now)
            };
            Some((*card, pictured?))
        };
        here.filter_map(pictured).collect()
    }

    /// Everything the frame shows.
    fn scene<'a>(
        &'a self,
        (places, roll, sheets): (Vec<Place>, Option<&'a [Shot<'a>]>, &'a [Sheet]),
        now: Instant,
    ) -> Scene<'a> {
        let still = self.seen != Seen::InFront;
        let config = &self.config;
        // One that has melted away wholly has left the front to the next.
        let is_there = |number: &Number| {
            let mut all = places.iter();
            all.any(|place| place.number == *number && place.depth <= 0.0)
        };
        let next = || places.last().map(|place| place.number);
        let selected = self.selected().filter(is_there).or_else(next);
        let shown = selected.and_then(|number| self.owner(number));
        let rooms = self.rooms();
        let all = self.terminals.iter().map(|(number, one)| {
            let own = rooms.iter().find(|(other, _)| other == number);
            // One that has no room shows its small monster only.
            let room = own.map_or_else(|| self.layout.whole(one.print.cell), |(_, room)| *room);
            view((*number, room), one, config, now, still)
        });
        let front = selected.and_then(|number| self.terminals.get(&number));
        let streak = front.filter(|_| !still);
        let streak = streak.and_then(|front| front.streak(now, config.streak_ms));
        let since = |then: Instant| now.saturating_duration_since(then);
        let jolt = self
            .jolt
            .map_or(1.0, |then| share(since(then), config.glitch_ms));
        let ended = front.and_then(|front| match &front.life {
            Life::Ended { how, .. } => Some(how.as_str()),
            Life::Starting | Life::Running(_) => None,
        });
        let said = self.notice.as_ref().map(|(text, _)| text.as_str());
        Scene {
            config,
            layout: self.layout,
            now,
            time: self.time(now),
            views: all.collect(),
            places,
            selected,
            split: shown.is_some_and(Parts::split),
            lines: shown.map_or_else(Vec::new, |parts| parts.lines(&self.layout)),
            strip: self.strip(shown, now),
            badges: self.badges(),
            roll,
            own: self.own,
            streak: streak.map(|(from, faded)| Streak { from, faded }),
            rain: self.rain,
            idle: self.idle.map_or(0.0, |then| share(since(then), TAKE_OVER)),
            glitch: (if still { 0.0 } else { 1.0 - jolt }, self.jolts),
            in_front: !still,
            notice: said.or(ended),
            sheets,
            near: self.pointer.near,
        }
    }
}

/// The pictures where they stand, from the back to the front. The chosen one and those next to it get their text first.
fn shots<'a>(
    spots: &[(Card, Spot)],
    own: &'a [(Card, Pictured<'a>)],
    others: &'a [(Card, Pictured<'a>)],
) -> Vec<Shot<'a>> {
    let mut left = SCREENS;
    let mut shots = Vec::with_capacity(spots.len());
    for (card, spot) in spots.iter().rev() {
        let mut all = own.iter().chain(others);
        // One of another window that just came is there in the next frame.
        let Some((_, shows)) = all.find(|(one, _)| one == card) else {
            continue;
        };
        let texts = shows.views.len().min(left);
        left -= texts;
        shots.push(Shot {
            place: spot.place,
            away: spot.away,
            shows,
            texts,
        });
    }
    shots.reverse();
    shots
}

/// The first picture, while the fonts are still looked for: the background alone.
fn opening(layout: Layout, own: Print, config: &Config) -> Frame {
    let [width, height] = layout.window;
    let quads = vec![Quad::plain(
        [0.0, 0.0, width, height],
        config.background,
        255,
        Paint::Background,
    )];
    let layer = Layer {
        quads: 0..1,
        halos: 0..0,
        at: [0.0, 0.0],
        scale: 1.0,
        background: config.background_opacity,
        letters: 1.0,
        presence: 1.0,
        cursor_floor: 0.0,
        melt: 0.0,
        cell: own.cell,
    };
    Frame {
        quads,
        layers: vec![layer],
        ..Frame::default()
    }
}

/// A terminal as the frame shows it. While Draken is not the app in front nothing is caught half-way.
pub(super) fn view<'a>(
    (number, room): (Number, Room),
    one: &'a Terminal,
    config: &'a Config,
    now: Instant,
    still: bool,
) -> View<'a> {
    let level = |level: crate::look::Level| {
        if still {
            level.target()
        } else {
            level.now(now, config.glass_fade_ms)
        }
    };
    let mood = one.mood(now, config);
    View {
        number,
        room,
        print: one.print,
        calls: one.call != Call::None && mood == Mood::NeedsYou,
        screen: &one.screen,
        edition: Some(one.edition()),
        decode: (!still).then_some(&one.decode),
        letters: one.look.letters,
        background: one.look.background,
        letters_level: level(one.look.letters_level),
        background_level: level(one.look.background_level),
        kind: one.look.monster,
        mood,
        since_key: one.since_key(now),
        before: one.shifted(now).filter(|_| !still),
    }
}
