//! The small map of a cluster that the screen has no room for: all its places, and which one is selected.

use super::Composer;
use crate::cluster::{At, Reach};
use crate::fire::outline;
use crate::frame::{Layer, Paint, Quad};
use crate::layout::{Layout, grown, holds, places};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::measure;

/// The width and the height of a place on the map, in points, and the room between two. constant: the look of the map.
const PLACE: [f32; 2] = [26.0, 17.0];
const BETWEEN: f32 = 4.0; // constant: see `PLACE`
/// The room around everything, in points.
const AROUND: f32 = 10.0; // constant: see `PLACE`

/// One place on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dot {
    /// Where it is.
    pub at: At,
    /// The colour of the terminal that is seen there.
    pub ink: Colour,
    /// Whether the screen shows all of it.
    pub in_view: bool,
}

/// What the map shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    /// Every place of the cluster.
    pub dots: Vec<Dot>,
    /// How far they reach.
    pub reach: Reach,
    /// The place that is selected.
    pub selected: At,
}

impl Map {
    /// What it says: how many places are out of view.
    #[must_use]
    pub fn says(&self) -> String {
        let count = self.dots.iter().filter(|dot| !dot.in_view).count();
        format!("{count} out of view")
    }

    /// Its width and height in pixels, for letters of this size and so many pixels to a point.
    #[must_use]
    pub fn size(&self, cell: [f32; 2], scale: f32) -> [f32; 2] {
        let Reach { first, last } = self.reach;
        let long = |count: i32, one: f32| {
            places(count) * (one + BETWEEN) - BETWEEN + 2.0 * AROUND // a gap less than places
        };
        let across = long(last.across - first.across + 1, PLACE[0]) * scale;
        let down = long(last.down - first.down + 1, PLACE[1]) * scale;
        let text = measure(self.says().chars().count()) * cell[0] + 2.0 * AROUND * scale;
        [across.max(text).ceil(), (down + cell[1] * 1.3).ceil()]
    }

    /// Where a place is on it, in pixels: in the middle of its width.
    fn place(&self, at: At, Layout { window, scale, .. }: Layout) -> [f32; 4] {
        let Reach { first, last } = self.reach;
        let [one, high] = PLACE;
        let all = places(last.across - first.across + 1) * (one + BETWEEN) - BETWEEN;
        let left = window[0] / scale / 2.0 - all / 2.0;
        [
            left + places(at.across - first.across) * (one + BETWEEN),
            AROUND + places(at.down - first.down) * (high + BETWEEN),
            one,
            high,
        ]
        .map(|side| (side * scale).round())
    }

    /// The place at a point of it, in pixels.
    #[must_use]
    pub fn at(&self, point: [f32; 2], layout: Layout) -> Option<At> {
        let near = |at| grown(self.place(at, layout), BETWEEN / 2.0 * layout.scale);
        let mut all = self.dots.iter().map(|dot| dot.at);
        all.find(|at| holds(near(*at), point))
    }
}

impl Composer<'_> {
    /// The map, over all of its window.
    pub(super) fn map(&mut self, map: &Map, layers: &mut Vec<Layer>) -> Result<(), Full> {
        let from = self.quads.len();
        let (layout, cell) = (self.scene.layout, self.scene.own.cell);
        let (scale, [wide, high]) = (layout.scale, layout.window);
        let whole = [0.0, 0.0, wide, high];
        let main = map.dots.first().map_or(Colour::WHITE, |dot| dot.ink);
        let ground = Quad::plain(whole, main.hollow(), 235, Paint::Always).dull();
        self.quads.push(ground);
        outline(whole, scale, main, 140, &mut self.quads);
        for dot in &map.dots {
            let place = map.place(dot.at, layout);
            // One that is in view is filled a little, the selected one wholly; one out of view is a line alone.
            let is_selected = dot.at == map.selected;
            let solid = match (is_selected, dot.in_view) {
                (true, _) => 255,
                (false, true) => 70,
                (false, false) => 0,
            };
            self.quads
                .push(Quad::plain(place, dot.ink, solid, Paint::Always));
            outline(place, scale, dot.ink, 255, &mut self.quads);
        }
        let says = map.says();
        let long = measure(says.chars().count()) * cell[0];
        let at = [
            ((wide - long) / 2.0).round(),
            (high - cell[1] * 1.35).round(),
        ];
        self.line(&says, at, (main, 0.9, Paint::Notice))?;
        layers.push(self.flat(from));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> Map {
        let dot = |across, down, in_view| Dot {
            at: At { across, down },
            ink: Colour::WHITE,
            in_view,
        };
        Map {
            dots: vec![dot(0, 0, false), dot(-1, 0, false), dot(1, 1, true)],
            reach: Reach {
                first: At {
                    across: -1,
                    down: 0,
                },
                last: At { across: 1, down: 1 },
            },
            selected: At { across: 1, down: 1 },
        }
    }

    #[test]
    fn it_is_as_large_as_its_places_or_as_its_words() {
        assert_eq!(map().says(), "2 out of view");
        // Three places of 26 with two gaps of 4 and twice 10 around; 13 letters of 7 are narrower. Two rows of 17.
        assert_eq!(map().size([5.0, 10.0], 1.0), [106.0, 71.0]);
        assert_eq!(map().size([10.0, 20.0], 1.0), [150.0, 84.0]);
        assert_eq!(map().size([10.0, 20.0], 2.0), [212.0, 142.0]);
    }

    #[test]
    fn a_point_leads_to_the_place_there_and_to_none_beside_them() {
        let layout = Layout {
            window: [106.0, 71.0],
            scale: 1.0,
            edge: 0.0,
        };
        let at = |point| map().at(point, layout);
        assert_eq!(
            at([15.0, 15.0]),
            Some(At {
                across: -1,
                down: 0
            })
        );
        assert_eq!(at([53.0, 20.0]), Some(At::ROOT));
        assert_eq!(at([90.0, 40.0]), Some(At { across: 1, down: 1 }));
        assert_eq!(at([15.0, 40.0]), None, "nothing stands there");
        assert_eq!(at([53.0, 68.0]), None, "the words");
    }
}
