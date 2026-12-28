//! Draws the monster in its mood, pixel by pixel, as the preview page does. There is one: the octopus, which the code
//! names squid.

use std::time::Duration;

use crate::frame::{Paint, Quad};
use crate::mood::Mood;
use crate::sprites::{BODY, Body, HIGH, WIDE};
use crate::theme::Colour;
use crate::units::{cycle, measure, wave};

const LAMP: Colour = Colour::hex(0xff_51_46);

/// What the monster looks like at a moment.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    /// How it feels.
    pub mood: Mood,
    /// Its colour.
    pub ink: Colour,
    /// The time its moves follow; one that stands still is given the same time each frame.
    pub time: Duration,
}

/// Where and how large the monster is drawn.
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    /// Its left top.
    pub at: [f32; 2],
    /// The size of one of its pixels.
    pub pixel: f32,
    /// How solid it is.
    pub alpha: u8,
    /// Which of the terminal's levels it follows.
    pub paint: Paint,
}

/// Draws the monster.
pub fn draw(pose: &Pose, spot: Spot, quads: &mut Vec<Quad>) {
    Brush { pose, spot, quads }.whole();
}

struct Brush<'a> {
    pose: &'a Pose,
    spot: Spot,
    quads: &'a mut Vec<Quad>,
}

/// The colours of one monster.
#[derive(Clone, Copy)]
struct Tones {
    ink: Colour,
    light: Colour,
    dark: Colour,
}

impl Brush<'_> {
    /// One rectangle, in the monster's own pixels.
    fn dot(&mut self, at: [f32; 2], size: [f32; 2], colour: Colour) {
        self.dot_faint(at, size, colour, 1.0);
    }

    fn dot_faint(
        &mut self,
        [x, y]: [f32; 2],
        [width, height]: [f32; 2],
        colour: Colour,
        share: f32,
    ) {
        let Spot {
            at,
            pixel,
            alpha,
            paint,
        } = self.spot;
        // On whole pixels, so that neither a gap nor a seam shows between two of them.
        let edge = |start: f32, steps: f32| (start + steps * pixel).round();
        let (left, top) = (edge(at[0], x), edge(at[1], y));
        let place = [
            left,
            top,
            edge(at[0], x + width) - left,
            edge(at[1], y + height) - top,
        ];
        let alpha = u8::try_from(crate::units::whole(f32::from(alpha) * share)).unwrap_or(alpha);
        self.quads.push(Quad::plain(place, colour, alpha, paint));
    }

    fn wave(&self, turns_ms: f64) -> f32 {
        wave(self.pose.time, turns_ms)
    }

    fn whole(&mut self) {
        let ink = if self.pose.mood == Mood::Failed {
            Colour::ALARM
        } else {
            self.pose.ink
        };
        let tones = Tones {
            ink,
            light: ink.toward(Colour::WHITE, 0.5),
            dark: ink.toward(Colour::BLACK, 0.42),
        };
        let sway = self.sway();
        self.body(&BODY, tones, sway);
        self.eyes(&BODY, sway);
        if self.pose.mood == Mood::NeedsYou {
            self.dot([19.0, -3.5], [1.9, 5.2], tones.light);
            self.dot([19.0, 2.7], [1.9, 1.9], tones.light);
        }
        if self.pose.mood == Mood::Asleep {
            self.snore(ink);
        }
    }

    /// How the whole monster moves: it hops, jumps, shakes or breathes.
    fn sway(&self) -> [f32; 2] {
        match self.pose.mood {
            Mood::Done => [0.0, -self.wave(120.0).abs() * 2.6],
            Mood::NeedsYou => [0.0, -self.wave(170.0).max(0.0) * 1.8],
            Mood::Asleep => [0.0, self.wave(700.0) * 0.4],
            Mood::Failed => [self.wave(26.0) * 0.6, 0.0],
            Mood::Ready | Mood::Typing | Mood::Working => [0.0, 0.0],
        }
    }

    /// How one pixel of the body moves by itself: the arms wave, faster while a command runs.
    fn twitch(&self, column: f32, row: f32) -> [f32; 2] {
        if row <= 7.0 {
            return [0.0, 0.0];
        }
        let turns_ms = if self.pose.mood == Mood::Working {
            80.0
        } else {
            320.0
        };
        let phase = (row * 0.8 + column).max(0.0);
        let time = self.pose.time + Duration::from_secs_f64(f64::from(phase) * turns_ms / 1_000.0);
        [wave(time, turns_ms).round(), 0.0]
    }

    fn body(&mut self, body: &Body, tones: Tones, sway: [f32; 2]) {
        for (column, row) in body.pixels() {
            let empty_above = row == 0 || !body.at(column, row - 1);
            let empty_below = row + 1 == HIGH || !body.at(column, row + 1);
            let right_edge =
                row > 1 && column > 9 && (column + 1 == WIDE || !body.at(column + 1, row));
            let colour = if empty_above {
                tones.light
            } else if empty_below || right_edge {
                tones.dark
            } else {
                tones.ink
            };
            let (x, y) = (measure(column), measure(row));
            let [dx, dy] = self.twitch(x, y);
            self.dot([x + dx + sway[0], y + dy + sway[1]], [1.0, 1.0], colour);
        }
    }

    /// Its eyes are red lamps: they are dim while it sleeps and while it blinks.
    fn eyes(&mut self, body: &Body, sway: [f32; 2]) {
        let mood = self.pose.mood;
        let shut =
            mood == Mood::Asleep || (mood == Mood::Ready && cycle(self.pose.time, 3_600.0) < 0.036);
        for (index, [x, y, width, height]) in body.eye_places.iter().copied().enumerate() {
            let at = [x + sway[0], y + sway[1]];
            self.lamp(at, [width, height], index, shut);
        }
    }

    fn lamp(&mut self, [x, y]: [f32; 2], [width, height]: [f32; 2], index: usize, shut: bool) {
        self.dot(
            [x - 0.3, y - 0.3],
            [width + 0.6, height + 0.6],
            self.pose.ink.hollow(),
        );
        let turns_ms = match self.pose.mood {
            Mood::Working => 70.0,
            Mood::Typing => 140.0,
            Mood::Ready | Mood::Done | Mood::Failed | Mood::NeedsYou | Mood::Asleep => 260.0,
        };
        let phase =
            Duration::from_secs_f64(turns_ms * 1.3 / 1_000.0) * u32::try_from(index).unwrap_or(0);
        let light = if shut {
            0.2
        } else {
            0.65 + 0.35 * wave(self.pose.time + phase, turns_ms)
        };
        let colour = if self.pose.mood == Mood::Failed {
            Colour::WHITE
        } else {
            LAMP
        };
        self.dot_faint([x, y], [width, height], colour, light);
    }

    /// A z that rises and fades.
    fn snore(&mut self, ink: Colour) {
        let part = cycle(self.pose.time, 900.0);
        let (x, y) = (18.0 + part * 3.0, -2.0 - part * 5.0);
        for (dx, dy, width) in [(0.0, 0.0, 3.0), (1.0, 1.0, 1.0), (0.0, 2.0, 3.0)] {
            self.dot_faint(
                [x + dx * 0.8, y + dy * 0.8],
                [width * 0.8, 0.8],
                ink,
                1.0 - part,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Colour = Colour::hex(0x00_ff_41);
    const MOODS: [Mood; 7] = [
        Mood::Ready,
        Mood::Typing,
        Mood::Working,
        Mood::Done,
        Mood::Failed,
        Mood::NeedsYou,
        Mood::Asleep,
    ];

    fn drawn(mood: Mood, ms: u64) -> Vec<Quad> {
        let pose = Pose {
            mood,
            ink: GREEN,
            time: Duration::from_millis(ms),
        };
        let mut quads = Vec::new();
        draw(
            &pose,
            Spot {
                at: [100.0, 100.0],
                pixel: 2.0,
                alpha: 255,
                paint: Paint::Solid,
            },
            &mut quads,
        );
        quads
    }

    #[test]
    fn the_monster_shows_every_mood() {
        let faces: Vec<Vec<Quad>> = MOODS.iter().map(|mood| drawn(*mood, 5_000)).collect();
        for (one, face) in faces.iter().enumerate() {
            let mut others = faces.iter().skip(one + 1);
            assert!(others.all(|other| other != face), "{:?}", MOODS.get(one));
        }
    }

    #[test]
    fn the_monster_stays_near_its_spot_in_every_mood() {
        let moments = MOODS
            .iter()
            .flat_map(|mood| (0..40).map(move |step| (*mood, step * 97)));
        for (mood, ms) in moments {
            for quad in drawn(mood, ms) {
                let [x, y, width, height] = quad.place;
                let inside = x >= 90.0 && y >= 82.0 && x + width <= 148.0 && y + height <= 136.0;
                assert!(inside, "{mood:?} {:?}", quad.place);
            }
        }
    }

    #[test]
    fn a_failure_is_red() {
        let red = |mood| {
            let quads = drawn(mood, 0);
            quads
                .iter()
                .filter(|quad| quad.ink == [255, 74, 61, 255])
                .count()
        };
        assert!(red(Mood::Failed) > 50);
        assert_eq!(red(Mood::Ready), 0);
    }

    #[test]
    fn the_monster_given_the_same_time_stands_still() {
        assert_eq!(drawn(Mood::Working, 700), drawn(Mood::Working, 700));
        assert_ne!(drawn(Mood::Working, 700), drawn(Mood::Working, 900));
    }
}
