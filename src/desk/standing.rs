//! How the cluster in front lies in its window, and where that stands on the screen.

use std::time::Instant;

use super::moving::Stood;
use super::{Desk, Order};
use crate::cluster::{At, Cluster, Reach};
use crate::grab::LEAST;
use crate::layout::{Ground, holds, places};
use crate::stack::Number;
use crate::turn::{Drum, Zoom};

/// The fewest columns and rows that a pulled edge leaves a terminal. constant: with fewer nothing can be read.
const FEWEST: [usize; 2] = [10, 3];

/// A terminal with its splits, and how far it stands from where the main one of a new cluster would.
pub(super) struct Kept {
    pub(super) cluster: Cluster,
    /// In points: above zero where the screen had no room on the right or below, and the view slid.
    slid: [f32; 2],
    /// How large the drum is that is opened from here.
    zoom: Zoom,
    /// How large its places are, in pixels. It keeps that wherever it goes; none before its window has a size.
    pub(super) place: Option<[f32; 2]>,
    /// Where the main one stood when it was hidden, in points.
    pub(super) stood: Option<[f32; 2]>,
}

impl Kept {
    pub(super) const fn new(cluster: Cluster, zoom: Zoom) -> Self {
        Self {
            cluster,
            slid: [0.0, 0.0],
            zoom,
            place: None,
            stood: None,
        }
    }

    /// Goes to another window: it has not slid there yet. `place` is what it has when it never got a size of its own.
    pub(super) fn stay_on_the_way(&mut self, place: [f32; 2]) {
        self.slid = [0.0, 0.0];
        self.place = self.place.or(Some(place));
    }

    /// A point has so many times as many pixels from now on.
    pub(super) fn scale_by(&mut self, by: f32) {
        self.place = self
            .place
            .map(|place| place.map(|long| (long * by).round().max(1.0)));
    }
}

/// How large the places are, and which of them the window shows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Standing {
    /// The width and the height of every place in pixels, whole ones.
    pub(super) place: [f32; 2],
    /// Where the main one lies, from the left top inside of the edge, in places.
    origin: [f32; 2],
    /// How many places the window shows, across and down.
    shown: [f32; 2],
    /// The left top of the window on the screens of the Mac, in points.
    corner: [f32; 2],
    /// Where the main terminal of a cluster stands that has not slid, in points.
    home: [f32; 2],
    /// The room of the screen, in points, once the Mac has told it.
    pub(super) screen: Option<[f32; 4]>,
    /// The window waits for the frame that was ordered; until then nothing is drawn.
    pub(super) waits: bool,
    /// The window has just stopped filling the screen, or opens for a cluster that has its size already.
    shrinks: bool,
    /// The cluster in front has other places than the one before it.
    is_new: bool,
    /// Where the cluster of a window that is still to open shall stand, and on which screen: where it stood. None:
    /// where the Mac opens the window.
    pub(super) comes: Option<Stood>,
}

impl Standing {
    /// The window takes the shape of its cluster as soon as it has its first size.
    pub(super) const fn takes_shape(&mut self) {
        self.shrinks = true;
    }
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            place: [1.0, 1.0],
            origin: [0.0, 0.0],
            shown: [1.0, 1.0],
            corner: [0.0, 0.0],
            home: [0.0, 0.0],
            screen: None,
            waits: false,
            shrinks: false,
            is_new: false,
            comes: None,
        }
    }
}

/// Does something with both sides of two pairs.
fn both(one: [f32; 2], other: [f32; 2], does: impl Fn(f32, f32) -> f32) -> [f32; 2] {
    [does(one[0], other[0]), does(one[1], other[1])]
}

impl Desk {
    /// The cluster in front, with how far it has slid.
    fn kept(&self) -> Option<&Kept> {
        self.clusters.get(&self.stack.front()?)
    }

    fn kept_mut(&mut self) -> Option<&mut Kept> {
        self.clusters.get_mut(&self.stack.front()?)
    }

    /// The cluster in front.
    #[must_use]
    pub fn cluster(&self) -> Option<&Cluster> {
        self.kept().map(|kept| &kept.cluster)
    }

    pub(super) fn cluster_mut(&mut self) -> Option<&mut Cluster> {
        self.kept_mut().map(|kept| &mut kept.cluster)
    }

    /// How large the drum is: the called one has a size of its own, another one that of the cluster in front, and as
    /// at first while there is none.
    pub(super) fn zoom(&self) -> Zoom {
        if self.drum().is_some_and(Drum::is_called) {
            self.over.zoom
        } else {
            self.kept().map_or_else(Zoom::default, |kept| kept.zoom)
        }
    }

    /// Keeps that: with Draken for the called drum, else with the cluster in front.
    pub(super) fn keep_zoom(&mut self, zoom: Zoom) {
        if self.drum().is_some_and(Drum::is_called) {
            self.over.zoom = zoom;
        } else if let Some(kept) = self.kept_mut() {
            kept.zoom = zoom;
        }
    }

    /// Whether the terminal in front has splits.
    pub(super) fn is_split(&self) -> bool {
        self.cluster().is_some_and(|one| one.places().len() > 1)
    }

    /// The left top of the main place in the window, in pixels.
    #[must_use]
    pub fn place_of_root(&self) -> [f32; 2] {
        let [left, top, ..] = self.place_at(At::ROOT);
        [left, top]
    }

    /// Where a place lies in the window: left, top, width and height in pixels, without the edge.
    pub(super) fn place_at(&self, at: At) -> [f32; 4] {
        let Standing { place, origin, .. } = self.standing;
        let steps = both(
            [places(at.across), places(at.down)],
            origin,
            |at, origin| at + origin,
        );
        let [left, top] = both(steps, place, |steps, long| {
            self.layout.edge + (steps * long).round()
        });
        [left, top, place[0], place[1]]
    }

    /// Whether a place lies wholly in the window.
    pub(super) fn is_in_view(&self, at: At) -> bool {
        let [left, top, wide, high] = self.place_at(at);
        let [width, height] = self.layout.window;
        left >= 0.0 && top >= 0.0 && left + wide <= width && top + high <= height
    }

    /// Works out the edge and the places from the size of the window, which shows as many as before.
    pub(super) fn lay_places(&mut self) {
        if self.standing.waits {
            // Until the ordered frame is there this is the size of the one before: the places stay as they are, and
            // `framed` lays them into the window that comes.
            return;
        }
        let shown = self.standing.shown;
        let wanted = if self.pointer.filling {
            0.0
        } else {
            self.config.edge_points
        };
        let about = both(self.layout.window, shown, |long, shown| long / shown);
        self.layout.edge = self.layout.edge_of(wanted, about);
        let edges = 2.0 * self.layout.edge;
        // A hundredth of a pixel more, that a place is not one smaller for the way numbers are kept.
        let place = both(self.layout.window, shown, |long, shown| {
            ((long - edges) / shown + 0.01).floor().max(1.0)
        });
        let own = self.place_of_front().filter(|_| self.standing.shrinks);
        self.standing.is_new |= own.is_some();
        self.standing.place = own.unwrap_or(place);
        if !self.pointer.filling {
            let place = self.standing.place;
            if let Some(kept) = self.kept_mut() {
                kept.place = Some(place);
            }
        }
        match (self.standing.comes.take(), self.stack.front()) {
            (Some((at, screen)), Some(front)) => {
                self.standing.screen = Some(screen);
                self.stand_at(front, at);
            }
            (Some(_) | None, _) => self.find_home(),
        }
        self.pacing.changed = true;
        self.fit();
    }

    /// How large the places of the cluster in front are when it does not fill the screen.
    pub(super) fn place_of_front(&self) -> Option<[f32; 2]> {
        self.kept()?.place
    }

    /// How large the places of a cluster are now: the one in front fills a full screen.
    pub(super) fn place_of(&self, root: Number) -> [f32; 2] {
        let own = self.clusters.get(&root).and_then(|kept| kept.place);
        let is_front = self.stack.front() == Some(root);
        own.filter(|_| !is_front).unwrap_or(self.standing.place)
    }

    /// The window has the places of the cluster that is in front now. On a full screen that takes those of the screen.
    fn take_up_places(&mut self) {
        if self.pointer.filling {
            return;
        }
        let now = self.standing.place;
        let Some(kept) = self.kept_mut() else {
            return;
        };
        let own = *kept.place.get_or_insert(now);
        let is_other = own.iter().zip(&now).any(|(own, now)| own != now);
        self.standing.is_new |= is_other;
        self.standing.place = own;
    }

    /// A point has so many times as many pixels from now on: the window is on another screen. The one in front follows
    /// the window.
    pub(super) fn scale_places_by(&mut self, by: f32) {
        for kept in self.clusters.values_mut() {
            kept.scale_by(by);
        }
    }

    /// Notes where the main one of the cluster in front stands, for when it comes back. Those hidden behind it come back
    /// there too, unless they stood elsewhere last.
    pub(super) fn note_where_it_stood(&mut self) {
        let root = self.on_screen(self.place_of_root());
        for kept in self.clusters.values_mut() {
            kept.stood.get_or_insert(root);
        }
        if let Some(kept) = self.kept_mut() {
            kept.stood = Some(root);
        }
    }

    /// Lets the main one of a cluster stand at a point of the screen.
    pub(super) fn stand_at(&mut self, root: Number, at: [f32; 2]) {
        self.standing.home = at;
        self.standing.is_new = true;
        if let Some(kept) = self.clusters.get_mut(&root) {
            kept.slid = [0.0, 0.0];
        }
    }

    /// Lets the main one of a cluster stand in the middle of the screen.
    pub(super) fn stand_in_the_middle(&mut self, root: Number) {
        let [left, top, wide, high] = self.screen();
        let place = self.place_of(root).map(|side| side / self.layout.scale);
        let at = [
            left + (wide - place[0]) / 2.0,
            top + (high - place[1]) / 2.0,
        ];
        self.stand_at(root, at.map(f32::round));
    }

    /// Where a point of the window in pixels is on the screen, in points.
    pub(super) fn on_screen(&self, point: [f32; 2]) -> [f32; 2] {
        both(self.standing.corner, point, |corner, at| {
            corner + at / self.layout.scale
        })
    }

    /// Notes where a cluster that has not slid stands, from where the one in front does.
    fn find_home(&mut self) {
        let slid = self.kept().map_or([0.0, 0.0], |kept| kept.slid);
        self.standing.home = both(self.on_screen(self.place_of_root()), slid, |root, slid| {
            root - slid
        });
    }

    /// The window is at another place of the screens: its left top in points.
    pub fn moved(&mut self, corner: [f32; 2]) {
        // Until the ordered frame is there this is news of the one before.
        if !self.standing.waits {
            self.standing.corner = corner;
            self.find_home();
        }
    }

    /// The part of the screen that windows may take: left, top, width and height in points.
    pub const fn stands_on(&mut self, screen: [f32; 4]) {
        self.standing.screen = Some(screen);
    }

    /// The window has just begun to fill the screen, or stopped doing so. Then it takes the shape of its cluster again,
    /// as soon as it has its size.
    pub(super) const fn note_filling(&mut self, filling: bool) {
        self.standing.shrinks = !filling;
    }

    /// The window has the size it goes back to from the full screen.
    pub(super) fn after_full_screen(&mut self) {
        if std::mem::take(&mut self.standing.shrinks) {
            self.arrange();
        }
    }

    /// Works out where the window of the cluster in front goes, and orders that when it is elsewhere. Without splits it
    /// stays wherever the operator has put it.
    pub(super) fn arrange(&mut self) {
        let Some(front) = self.stack.front() else {
            return;
        };
        self.take_up_places();
        if self.canvas.is_none() {
            // A window that is still to open knows neither its place nor its screen: it is arranged with its first
            // size.
            return;
        }
        let is_new = std::mem::take(&mut self.standing.is_new);
        let is_alone = !self.is_split() && self.standing.shown == [1.0, 1.0] && !is_new;
        let (corner, scale) = (self.standing.corner, self.layout.scale);
        let [wide, high] = self.layout.window.map(|side| side / scale);
        let now = [corner[0], corner[1], wide, high];
        let filling = self.pointer.filling;
        let screen = self.standing.screen.filter(|_| !filling).unwrap_or(now);
        let ground = Ground {
            screen,
            place: self.standing.place.map(|side| side / scale),
            edge: self.layout.edge / scale,
        };
        let home = self.standing.home;
        let Some(kept) = self.clusters.get_mut(&front).filter(|_| !is_alone) else {
            return;
        };
        let root = both(home, kept.slid, |home, slid| home + slid);
        let stand = ground.stand(&kept.cluster, root);
        kept.slid = both(stand.root, home, |root, home| root - home);
        self.pacing.changed = true;
        let same = |(one, other): (&f32, &f32)| (one - other).abs() < 0.25; // constant: half a pixel of a fine screen
        if filling || stand.window.iter().zip(&now).all(same) {
            self.look_through(corner, [wide, high]);
        } else {
            self.standing.waits = true;
            self.orders.push(Order::Frame(stand.window));
        }
    }

    /// Lays the cluster in front into a window with this corner and size in points. No place changes its size.
    fn look_through(&mut self, corner: [f32; 2], size: [f32; 2]) {
        let slid = self.kept().map_or([0.0, 0.0], |kept| kept.slid);
        let root = both(self.standing.home, slid, |home, slid| home + slid);
        let (scale, edge, place) = (self.layout.scale, self.layout.edge, self.standing.place);
        let inside = both(root, corner, |root, corner| (root - corner) * scale - edge);
        self.standing.corner = corner;
        self.standing.origin = both(inside, place, |inside, place| inside / place);
        self.standing.shown = both(size, place, |long, place| {
            ((long * scale - 2.0 * edge) / place).max(f32::EPSILON)
        });
    }

    /// The window has the frame that was ordered, or what the Mac made of it: left, top, width and height in points. The
    /// picture of it is drawn at once, so that both change together.
    pub fn framed(&mut self, [left, top, wide, high]: [f32; 4], now: Instant) {
        self.standing.waits = false;
        let scale = self.layout.scale;
        self.look_through([left, top], [wide, high]);
        self.set_window([wide, high].map(|side| (side * scale).round()));
        if self.pointer.near.is_some() {
            self.look_at_edge();
        }
        self.paint(now);
    }

    /// The least size of the window in points: every place keeps a few columns and rows of its letters.
    #[must_use]
    pub fn least(&self) -> [f64; 2] {
        let mut least = [1.0, 1.0];
        let own = self.cluster().into_iter().flat_map(Cluster::numbers);
        for one in own.filter_map(|number| self.terminals.get(&number)) {
            let [columns, rows] = FEWEST;
            least = both(
                least,
                self.layout.least(columns, rows, one.print.cell),
                f32::max,
            );
        }
        let edges = 2.0 * self.layout.edge;
        let [wide, high] = both(least, self.standing.shown, |least, shown| {
            ((least * shown + edges) / self.layout.scale).ceil()
        });
        [f64::from(wide).max(LEAST[0]), f64::from(high).max(LEAST[1])]
    }

    /// The place at which a point of the window lies, in pixels and seen flat: the one there, or the one whose edge is
    /// there. None in a gap.
    pub(super) fn stands_at(&self, point: [f32; 2]) -> Option<At> {
        let cluster = self.cluster()?;
        if self.filled || !self.is_split() {
            return Some(cluster.selected_at());
        }
        let on = |by: f32| {
            let mut all = cluster.places().iter().map(|place| place.at);
            all.find(|at| holds(crate::layout::grown(self.place_at(*at), by), point))
        };
        on(0.0).or_else(|| on(self.layout.edge))
    }

    /// Whether there is a place in the window where no terminal stands.
    #[must_use]
    pub fn has_gaps(&self) -> bool {
        self.cluster().is_some_and(|cluster| {
            let Reach { first, last } = cluster.reach();
            let sides = (last.across - first.across + 1, last.down - first.down + 1);
            usize::try_from(sides.0 * sides.1) != Ok(cluster.places().len())
        }) && !self.filled
    }

    /// Whether the window takes the mouse at a point in pixels: not where no terminal stands, unless something of
    /// Draken lies over all of it.
    #[must_use]
    pub fn takes(&self, at: [f32; 2]) -> bool {
        let is_held = self.pointer.holding != super::pointer::Holding::Nothing;
        let flat = self.layout.seen(at, self.bulge());
        is_held || self.covered() || self.cluster().is_none() || self.stands_at(flat).is_some()
    }
}
