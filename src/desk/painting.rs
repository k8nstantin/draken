//! Drawing one frame.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::{Desk, Order};
use crate::compose::{Scene, Site, Streak, View, compose};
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
    /// The terminals that are drawn: the splits in view, or all from the back to the front. Behind a solid one nothing
    /// is.
    pub(super) fn drawn(&self, now: Instant) -> Vec<Place> {
        if self.is_split() {
            let place = |number| Place {
                number,
                depth: 0.0,
                melt: 0.0,
                presence: 1.0,
            };
            return self.in_view().into_iter().map(place).collect();
        }
        let melt = self.stack.melt(now, self.config.dissolve_settle_ms);
        let visible = self.config.stack_visible.min(self.count_behind());
        let mut places = self.stack.places(melt, visible);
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

    /// What stands beside a terminal in the picture, and what of its bar follows from that.
    fn site(&self, number: Number, room: &Room) -> Site {
        let cluster = self.cluster().filter(|_| self.is_split() && !self.filled);
        let at = cluster.and_then(|one| Some(one.place_of(number)?.at));
        let stands = |by: crate::cluster::At| {
            let both = cluster.zip(at);
            both.is_some_and(|(one, at)| one.stands_from(at, by))
        };
        Site {
            grounds: self.layout.grounds(room.place, stands),
            lines: self.layout.lines(room.place, stands),
            count: self.count(number),
            has_lights: self.has_lights(number),
            is_split: !self.clusters.contains_key(&number),
        }
    }

    /// Which one is seen at the place of a terminal and how many there are; for a main one, all of Draken.
    pub(super) fn count(&self, number: Number) -> Option<String> {
        let (at, all) = if self.clusters.contains_key(&number) {
            let all = self.all_in_order();
            (
                all.iter().filter(|other| **other < number).count(),
                all.len(),
            )
        } else {
            let place = self.cluster()?.place_of(number)?;
            (place.count_of(number)?, place.ring().len())
        };
        (all > 1).then(|| format!("{} of {all}", at + 1))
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
        if self.is_away() {
            self.paint_nothing();
        } else {
            self.throw_shadow(&places, now);
            self.compose(places, now);
        }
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

    fn compose(&mut self, places: Vec<Place>, now: Instant) {
        let still = self.seen != Seen::InFront;
        let time = self.time(now);
        // While a drum is open the sheets stand on its window, over the drum.
        let sheets = if self.over.drum.is_some() {
            Vec::new()
        } else {
            self.sheets()
        };
        let (split, current) = (self.is_split(), self.current());
        let seen: Vec<(Number, Room, Site)> = places
            .iter()
            .filter_map(|place| {
                let room = self.room(place.number)?;
                Some((place.number, room, self.site(place.number, &room)))
            })
            .collect();
        let calling = self.calling();
        let Some(fonts) = &mut self.fonts else {
            self.frame = opening(self.layout, self.own, &self.config);
            return;
        };
        let config = &self.config;
        let views = views(seen, &self.terminals, config, now, still);
        let selected = if split {
            current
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
            notice: said.or_else(|| front.and_then(how_it_ended)),
            sheets: &sheets,
            near: self.pointer.near,
            calling,
        };
        let frame = &mut self.frame;
        self.stock
            .hold(|stock| compose(&scene, stock, &mut **fonts, frame));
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
        tilt: None,
    };
    Frame {
        quads,
        layers: vec![layer],
        ..Frame::default()
    }
}

/// How the program of a terminal ended, when it has.
fn how_it_ended(one: &Terminal) -> Option<&str> {
    match &one.life {
        Life::Ended { how, .. } => Some(how),
        Life::Starting | Life::Running(_) => None,
    }
}

/// The terminals as the frame shows them, each once: one that dissolves is there twice, as it goes, and as it comes back
/// behind the others.
fn views<'a>(
    seen: Vec<(Number, Room, Site)>,
    terminals: &'a BTreeMap<Number, Terminal>,
    config: &'a Config,
    now: Instant,
    still: bool,
) -> Vec<View<'a>> {
    let mut views: Vec<View<'a>> = Vec::with_capacity(seen.len());
    for (number, room, site) in seen {
        if views.iter().all(|view| view.number != number)
            && let Some(one) = terminals.get(&number)
        {
            views.push(view((number, room, site), one, config, now, still));
        }
    }
    views
}

/// A terminal as the frame shows it. While Draken is not the app in front nothing is caught half-way.
pub(super) fn view<'a>(
    (number, room, site): (Number, Room, Site),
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
        site,
        print: one.print,
        calls: one.call != Call::None && mood == Mood::NeedsYou,
        screen: &one.screen,
        edition: Some(one.edition()),
        decode: (!still).then_some(&one.decode),
        letters: one.look.letters,
        background: one.look.background,
        palette: one.look.palette,
        letters_level: level(one.look.letters_level),
        background_level: level(one.look.background_level),
        kind: one.look.monster,
        mood,
        since_key: one.since_key(now),
        before: one.shifted(now).filter(|_| !still),
        title: one.title.as_deref().unwrap_or(NAME),
    }
}
