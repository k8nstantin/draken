//! Drawing one frame.

use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::{Desk, Order};
use crate::compose::{Scene, Streak, View, compose};
use crate::config::{Config, NAME};
use crate::error::Error;
use crate::frame::{Frame, Layer, Paint, Quad};
use crate::layout::{Layout, Room};
use crate::look::Print;
use crate::mood::Mood;
use crate::pace::{Motion, Seen};
use crate::stack::{Number, Place};
use crate::terminal::{Call, Life, Terminal};
use crate::units::share;

/// How long the rain takes to take over.
const TAKE_OVER: Duration = Duration::from_millis(1_500); // constant: the look of the effect

impl Desk {
    /// The terminals that are drawn: the splits from left to right, or all from the back to the front. Behind a solid
    /// one nothing is.
    pub(super) fn drawn(&self, now: Instant) -> Vec<Place> {
        if self.parts.split() {
            let place = |(number, _)| Place {
                number,
                depth: 0.0,
                melt: 0.0,
                presence: 1.0,
            };
            return self.rooms().into_iter().map(place).collect();
        }
        let melt = self.stack.melt(now, self.config.dissolve_settle_ms);
        let mut places = self.stack.places(melt, self.config.stack_visible);
        let solid = |place: &Place| {
            let level = self
                .terminals
                .get(&place.number)
                .map(|one| one.look.background_level);
            let fade = self.config.glass_fade_ms;
            place.melt <= 0.0
                && place.presence >= 1.0
                && level.is_some_and(|level| level.now(now, fade) >= 1.0)
        };
        if let Some(cover) = places.iter().rposition(solid) {
            places.drain(..cover);
        }
        places
    }

    /// Draws a frame, or notes that it failed; the next try comes later each time.
    pub(super) fn paint(&mut self, now: Instant) {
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
        self.rain.advance(passed, fresh);
        self.throw_shadow(&places, now);
        self.compose(places, now);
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
        let front = if self.parts.split() {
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

    fn compose(&mut self, places: Vec<Place>, now: Instant) {
        let still = self.seen != Seen::InFront;
        let time = self.time(now);
        let (split, rooms, sheets) = (self.parts.split(), self.rooms(), self.sheets());
        let Some(fonts) = &mut self.fonts else {
            self.frame = opening(self.layout, self.own, &self.config);
            return;
        };
        let config = &self.config;
        let whole = |one: &Terminal| self.layout.whole(one.print.cell);
        let all = self.terminals.iter().map(|(number, one)| {
            let own = rooms.iter().find(|(other, _)| other == number);
            // One that has no room shows its small monster only.
            let room = own.map_or_else(|| whole(one), |(_, room)| *room);
            view((*number, room), one, config, now, still)
        });
        let views = all.collect();
        let selected = if split {
            self.stack.front()
        } else {
            // One that has melted away wholly has left the front to the next.
            places.last().map(|place| place.number)
        };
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
        let scene = Scene {
            config,
            layout: self.layout,
            now,
            time,
            views,
            places,
            selected,
            split,
            own: self.own,
            streak: streak.map(|(from, faded)| Streak { from, faded }),
            rain: self.rain,
            idle: self.idle.map_or(0.0, |then| share(since(then), TAKE_OVER)),
            glitch: (if still { 0.0 } else { 1.0 - jolt }, self.jolts),
            in_front: !still,
            notice: said.or(ended),
            sheets: &sheets,
            near: self.pointer.near,
        };
        // A full store is emptied, and then it holds what this frame needs, and no more.
        if compose(&scene, &mut self.stock, &mut **fonts, &mut self.frame).is_err() {
            self.stock.empty();
            if compose(&scene, &mut self.stock, &mut **fonts, &mut self.frame).is_err() {
                warn!(
                    next = "letters are missing",
                    "more different letters than letter_store_max"
                );
            }
        }
    }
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
fn view<'a>(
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
        title: one.title.as_deref().unwrap_or(NAME),
    }
}
