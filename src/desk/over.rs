//! The clear window over the screen, in which the drum and the map of a cluster stand. It is there only while one of them
//! is.

use std::time::Instant;

use tracing::warn;

use super::turning::Open;
use super::{Desk, Others};
use crate::compose::{Dot, Map, Scene, compose_over};
use crate::config::{Config, DRUM_OPACITY};
use crate::frame::{Canvas, Frame};
use crate::layout::Layout;
use crate::look::Level;
use crate::mouse::Button;
use crate::pace::{Motion, Seen, State, wait};
use crate::rain::Clock;
use crate::stock::Stock;

/// How far the map stays from the corner of the screen, in points. constant: the look of the map.
const FROM_CORNER: f32 = 14.0;
/// Two darknesses of the drum that are no further apart are the same. constant: half of the last digit that is
/// remembered.
const NEAR: f32 = 0.000_5;

/// The window over the screen, and what stands in it.
pub(super) struct Over {
    /// The drum, while it is open.
    pub(super) drum: Option<Open>,
    /// How often the drums turned that were open here and are closed. The phrase of the front goes on from there.
    turned: u32,
    /// How solid the dark behind the drum is, on its way from one value to the next. The keys of the transparency move
    /// it while a drum is open, and its goal is remembered for every window.
    pub(super) level: Level,
    /// Since when the wheel turns without being heard, after the drum closed.
    pub(super) spent: Option<Instant>,
    /// Something changed that its last frame does not show.
    pub(super) changed: bool,
    /// The frame that was ordered for it, in points; none when it is not wanted.
    pub(super) ordered: Option<[f32; 4]>,
    /// Its size in pixels, once it has the frame that was ordered.
    pub(super) size: Option<[f32; 2]>,
    /// The map in its last frame.
    map: Option<Map>,
    canvas: Option<Box<dyn Canvas>>,
    /// Its letters: another window cannot show those of the first one.
    pub(super) stock: Stock,
    frame: Frame,
    last: Option<Instant>,
    failures: u32,
    /// The drum was on its way in the last frame; where it arrives is drawn too.
    under_way: bool,
}

impl Over {
    /// None, with room for so many letters, and a drum that is so solid when it comes.
    pub(super) fn new(most: usize, solid: f32) -> Self {
        Self {
            drum: None,
            turned: 0,
            level: Level::at(solid, DRUM_OPACITY),
            spent: None,
            changed: false,
            ordered: None,
            size: None,
            map: None,
            canvas: None,
            stock: Stock::new(most),
            frame: Frame::default(),
            last: None,
            failures: 0,
            under_way: false,
        }
    }

    /// Puts a drum here. One that is open goes first, and its turns are kept.
    pub(super) fn open(&mut self, open: Open) {
        self.shut();
        (self.drum, self.spent) = (Some(open), None);
    }

    /// Takes the drum away and keeps how often it turned. Answers whether one was open.
    pub(super) fn shut(&mut self) -> bool {
        let Some(open) = self.drum.take() else {
            return false;
        };
        self.turned = self.turned.wrapping_add(open.drum.times_turned());
        true
    }

    /// How often the drum has turned in this window since Draken started, the open one counted.
    pub(super) fn times_turned(&self) -> u32 {
        let open = self.drum.as_ref();
        let open = open.map_or(0, |open| open.drum.times_turned());
        self.turned.wrapping_add(open)
    }
}

impl Over {
    /// The settings were read at the start: the drum rests at their darkness.
    pub(super) fn begin(&mut self, config: &Config) {
        self.level = Level::at(config.drum_opacity, DRUM_OPACITY);
    }

    /// The drum goes to the darkness of the settings, when a key here or another window gave another one.
    pub(super) fn follow(&mut self, config: &Config, now: Instant) {
        let apart = (self.level.target() - config.drum_opacity).abs();
        if apart > NEAR {
            self.level
                .go(config.drum_opacity, now, config.glass_fade_ms);
        }
        self.changed = true;
    }
}

impl Desk {
    /// The part of the screen that windows may take, in points; the window itself until the Mac has told it.
    pub(super) fn screen(&self) -> [f32; 4] {
        let scale = self.layout.scale;
        self.standing.screen.unwrap_or_else(|| {
            let [left, top] = self.on_screen([0.0, 0.0]);
            let [wide, high] = self.layout.window.map(|side| side / scale);
            [left, top, wide, high]
        })
    }

    /// The map, when a place of the cluster in front is out of view.
    fn map(&self) -> Option<Map> {
        let cluster = self.cluster().filter(|_| self.is_split() && !self.filled)?;
        let dot = |place: &crate::cluster::Place| {
            let one = self.terminals.get(&place.number()?)?;
            Some(Dot {
                at: place.at,
                ink: one.look.letters,
                in_view: self.is_in_view(place.at),
            })
        };
        let dots: Vec<Dot> = cluster.places().iter().filter_map(dot).collect();
        let is_out = dots.iter().any(|dot| !dot.in_view);
        is_out.then(|| Map {
            dots,
            reach: cluster.reach(),
            selected: cluster.selected_at(),
        })
    }

    /// Orders the window for what has to stand in it now: the drum over all of the screen, or the map in its corner.
    pub(super) fn mind_over(&mut self, now: Instant) {
        self.mind_drum(now);
        let is_seen = self.seen == Seen::InFront && self.ready() && !self.standing.waits;
        let is_open = self.over.drum.is_some();
        let map = self.map().filter(|_| is_seen && !is_open);
        let screen = self.screen();
        let wanted = if is_open {
            Some(screen)
        } else {
            map.as_ref().map(|map| {
                let scale = self.layout.scale;
                let [wide, high] = map.size(self.own.cell, scale).map(|side| side / scale);
                let [left, top, across, _] = screen;
                let left = left + across - wide - FROM_CORNER;
                [left, top + FROM_CORNER, wide, high]
            })
        };
        if wanted.is_none() && self.over.ordered.is_some() {
            // It goes with nothing on it, or it would come back with the old picture.
            self.over.stock.laid.clear();
            self.show_over(&Frame::default());
        }
        self.order_over(wanted);
        self.over.changed |= self.pacing.changed && is_open;
        self.over.changed |= self.over.map != map;
        self.over.map = map;
        let arrived = self.over.under_way && !self.drum_moves(now);
        self.over.changed |= arrived;
    }

    /// Takes the picture of the window over the screen, when it is there for the first time.
    pub fn take_over(&mut self, canvas: Box<dyn Canvas>) {
        self.over.canvas = Some(canvas);
        self.over.stock = Stock::new(self.config.letter_store_max);
    }

    /// The window over the screen has the frame that was ordered, with this size in pixels.
    pub fn over_framed(&mut self, size: [f32; 2], now: Instant) {
        if self.over.ordered.is_none() {
            return;
        }
        self.over.size = Some(size);
        if let Some(canvas) = &mut self.over.canvas {
            let [width, height] = size.map(crate::units::whole);
            canvas.resize(width, height);
        }
        self.close_menu_out_of_place();
        // Without the other windows at hand their pictures would be missing: then the next turn draws it.
        if self.is_alone() {
            self.paint_over(&[], now);
        } else {
            self.over.changed = true;
        }
    }

    /// The window over the screen is seen again, or has to be drawn again.
    pub const fn over_spoiled(&mut self) {
        self.over.changed = true;
        self.over.failures = 0;
    }

    /// A button of the mouse went down in the window over the screen, at a place in pixels.
    pub fn over_pressed(&mut self, at: [f32; 2], button: Button, now: Instant) {
        if self.over.drum.is_some() {
            // What lies over the drum takes the press first, as it does before a terminal. A right press beside the
            // menu has closed the menu alone: on a picture it opens there again, and elsewhere the drum stays.
            let had_menu = self.has_menu();
            let stage = self.stage();
            let on_picture = self
                .drum()
                .is_some_and(|drum| drum.at(at, &stage, now).is_some());
            if !self.pressed_on_sheet(button, at, now) && (on_picture || !had_menu) {
                self.press_on_drum(at, button, now);
            }
            self.over.changed = true;
            return;
        }
        let (Some(map), Some(size)) = (&self.over.map, self.over.size) else {
            return;
        };
        let place = map.at(at, self.layout_over(size));
        let cluster = self.cluster();
        let one = place.and_then(|at| cluster?.place(at)?.number());
        if let Some(number) = one.filter(|_| button == Button::Left) {
            self.last_input = now;
            self.select(number);
        }
    }

    /// When the next frame of the window over the screen is due.
    pub(super) fn over_at(&self, now: Instant) -> Option<Instant> {
        self.over.size?;
        self.over.canvas.as_ref()?;
        let motion = match self.drum() {
            Some(_) if self.drum_moves(now) => Motion::Quick,
            Some(_) if self.config.monster_moves => Motion::Slow,
            Some(_) | None => Motion::Still,
        };
        let state = State {
            seen: self.seen.with_drum(self.over.drum.is_some()),
            failures: self.over.failures,
            changed: self.over.changed,
            motion,
        };
        let after = wait(state, &self.config)?;
        Some(self.over.last.map_or(now, |last| last + after))
    }

    /// The measures of the window over the screen, when it has this size in pixels.
    const fn layout_over(&self, size: [f32; 2]) -> Layout {
        Layout {
            window: size,
            scale: self.layout.scale,
            edge: 0.0,
        }
    }

    /// Draws a frame of the window over the screen.
    pub(super) fn paint_over(&mut self, others: Others<'_>, now: Instant) {
        let Some(size) = self.over.size else {
            return;
        };
        self.over.last = Some(now);
        self.over.changed = false;
        self.over.under_way = self.drum_moves(now);
        for number in self.pictured(others, now) {
            if let Some(terminal) = self.terminals.get_mut(&number) {
                terminal.refresh(now, &self.config);
            }
        }
        let empty = self.compose_over(size, others, now);
        self.note_empty(empty);
        let frame = std::mem::take(&mut self.over.frame);
        self.show_over(&frame);
        self.over.frame = frame;
    }

    /// Lays out the frame. Answers how many small screens have no text in it.
    fn compose_over(&mut self, size: [f32; 2], others: Others<'_>, now: Instant) -> usize {
        // Both are given back below: the pictures point at the terminals meanwhile.
        let Some(mut fonts) = self.fonts.take() else {
            return 0;
        };
        let mut stock = std::mem::replace(&mut self.over.stock, Stock::new(0));
        let mut frame = std::mem::take(&mut self.over.frame);
        let turned = self.turned_drum(others, now);
        // While a drum is open the menu, the question and the panel stand on its window.
        let sheets = if self.over.drum.is_some() {
            self.sheets()
        } else {
            Vec::new()
        };
        let scene = Scene {
            config: &self.config,
            layout: self.layout_over(size),
            now,
            time: self.time(now),
            views: Vec::new(),
            places: Vec::new(),
            selected: None,
            split: false,
            own: self.own,
            streak: None,
            rain: Clock::default(),
            idle: 0.0,
            glitch: (0.0, 0),
            in_front: true,
            notice: None,
            sheets: &sheets,
            near: None,
            calling: None,
        };
        let shows = (&turned, self.over.map.as_ref());
        stock.hold(|stock| compose_over(&scene, shows, stock, &mut *fonts, &mut frame));
        let shots = turned.shots.iter();
        let empty = shots.map(|shot| shot.shows.views().len() - shot.texts);
        let empty = empty.sum();
        self.over.stock = stock;
        self.over.frame = frame;
        self.fonts = Some(fonts);
        empty
    }

    fn show_over(&mut self, frame: &Frame) {
        let over = &mut self.over;
        let Some(canvas) = &mut over.canvas else {
            return;
        };
        let shown = canvas.begin().and_then(|()| {
            canvas.keep(&over.stock.letters.take_uploads());
            canvas.show(frame)
        });
        if let Err(error) = shown {
            over.failures = over.failures.saturating_add(1);
            over.changed = true;
            over.stock.empty();
            warn!(%error, failures = over.failures, next = "tried again", "frame over the screen not shown");
        } else {
            over.failures = 0;
        }
    }
}
