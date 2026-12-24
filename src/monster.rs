//! Draws a monster in its mood, pixel by pixel, as the preview page does.

use std::time::Duration;

use crate::config::Kind;
use crate::frame::{Paint, Quad};
use crate::mood::Mood;
use crate::sprites::{Body, Eyes, HIGH, WIDE, body};
use crate::theme::Colour;
use crate::units::{beat, cycle, measure, scatter, wave};

const YELLOW: Colour = Colour::hex(0xff_e4_5c);
const LAMP: Colour = Colour::hex(0xff_51_46);
/// The colours of the fire the Dragon breathes, from hot to cold.
const FIRE: [Colour; 4] = [
    YELLOW,
    Colour::hex(0xff_9a_2e),
    Colour::hex(0xff_5a_2a),
    Colour::hex(0xff_3a_1a),
];
/// How long a shape-shift takes. constant: the look of the effect.
const SHIFT: Duration = Duration::from_millis(450); // constant: as in the preview
/// How long a bite lasts after a key.
const BITE: Duration = Duration::from_millis(110); // constant: as in the preview

/// What a monster looks like at a moment.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    /// Who it is.
    pub kind: Kind,
    /// How it feels.
    pub mood: Mood,
    /// Its colour.
    pub ink: Colour,
    /// The time its moves follow; one that stands still is given the same time each frame.
    pub time: Duration,
    /// How long ago the last key was pressed in its terminal.
    pub since_key: Duration,
    /// Who it was before and for how long it has been someone else.
    pub before: Option<(Kind, Duration)>,
}

/// Where and how large a monster is drawn.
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

/// Whether a monster is turning into another one.
#[must_use]
pub fn shifting(before: Option<(Kind, Duration)>) -> bool {
    before.is_some_and(|(_, since)| since < SHIFT)
}

/// Draws a monster.
pub fn draw(pose: &Pose, spot: Spot, quads: &mut Vec<Quad>) {
    let Some((old, since)) = pose.before.filter(|_| shifting(pose.before)) else {
        Brush { pose, spot, quads }.whole();
        return;
    };
    // Row by row the old one gives way to the new, and every row jitters.
    let from = quads.len();
    Brush {
        pose,
        spot,
        quads: &mut *quads,
    }
    .whole();
    let half = quads.len();
    Brush {
        pose: &Pose { kind: old, ..*pose },
        spot,
        quads: &mut *quads,
    }
    .whole();
    let (turned, jitter) = (
        since.as_secs_f32() / SHIFT.as_secs_f32(),
        beat(pose.time, 45.0),
    );
    let mut index = 0;
    quads.retain_mut(|quad| {
        let (place, is_new) = (index, index < half);
        index += 1;
        if place < from {
            return true;
        }
        let row = crate::units::whole((quad.place[1] - spot.at[1]) / spot.pixel + 8.0);
        quad.place[0] += (scatter(row, jitter) - 0.5) * 7.0 * spot.pixel;
        is_new == (scatter(row, 3) < turned)
    });
}

/// The colours of the `>>>` while a command runs: fire for the Dragon, its own colour for the others.
#[must_use]
pub fn chomp_colour(kind: Kind, place: usize, time: Duration, own: Colour) -> Colour {
    if kind != Kind::Dragon {
        return own;
    }
    let turn = usize::try_from(beat(time, 70.0)).unwrap_or(0);
    FIRE.get((place + turn) % FIRE.len())
        .copied()
        .unwrap_or(own)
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
        let body = body(self.pose.kind);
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
        self.body(body, tones, sway);
        self.eyes(body, tones, sway);
        self.mouth(body, sway);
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

    /// How one pixel of the body moves by itself: arms, ears, a jaw.
    fn twitch(&self, column: f32, row: f32) -> [f32; 2] {
        let busy = self.pose.mood == Mood::Working;
        let speed = |quick: f64, slow: f64| if busy { quick } else { slow };
        let along = |turns_ms: f64, phase: f32| {
            let time = self.pose.time
                + Duration::from_secs_f64(f64::from(phase.max(0.0)) * turns_ms / 1_000.0);
            wave(time, turns_ms)
        };
        match self.pose.kind {
            Kind::Skull if row > 10.0 && busy => [0.0, self.wave(110.0).abs() * 2.0],
            Kind::Squid if row > 7.0 => {
                [along(speed(80.0, 320.0), row * 0.8 + column).round(), 0.0]
            }
            Kind::Fang => {
                let out = (5.0 - column).max(column - 12.0).max(0.0);
                [0.0, (self.wave(speed(65.0, 260.0)) * out * 0.55).round()]
            }
            Kind::Slime => {
                let slow = speed(90.0, 420.0);
                [
                    along(slow, row * 0.45) * 0.45,
                    self.wave(slow) * 0.6 * (14.0 - row) / 14.0,
                ]
            }
            Kind::Dragon | Kind::Shades | Kind::Skull | Kind::Squid => [0.0, 0.0],
        }
    }

    fn body(&mut self, body: &Body, tones: Tones, sway: [f32; 2]) {
        for (column, row, what) in body.pixels() {
            let empty_above = row == 0 || body.at(column, row - 1) == '.';
            let empty_below = row + 1 == HIGH || body.at(column, row + 1) == '.';
            let right_edge =
                row > 1 && column > 9 && (column + 1 == WIDE || body.at(column + 1, row) == '.');
            let colour = match what {
                'x' => self.pose.ink.hollow(),
                '+' => tones.light,
                '-' => tones.dark,
                _ if empty_above => tones.light,
                _ if empty_below || right_edge => tones.dark,
                _ => tones.ink,
            };
            let (x, y) = (measure(column), measure(row));
            let [dx, dy] = self.twitch(x, y);
            self.dot([x + dx + sway[0], y + dy + sway[1]], [1.0, 1.0], colour);
        }
    }

    fn eyes(&mut self, body: &Body, tones: Tones, sway: [f32; 2]) {
        let mood = self.pose.mood;
        let shut =
            mood == Mood::Asleep || (mood == Mood::Ready && cycle(self.pose.time, 3_600.0) < 0.036);
        let side = if matches!(mood, Mood::Typing | Mood::Working) {
            1.0
        } else {
            (self.wave(900.0) + 1.0) / 2.0
        };
        for (index, [x, y, width, height]) in body.eye_places.iter().copied().enumerate() {
            let at = [x + sway[0], y + sway[1]];
            let size = [width, height];
            match body.eyes {
                Eyes::Glasses => self.glasses(at, size, tones, shut),
                Eyes::Lamps => self.lamp(at, size, index, shut),
                Eyes::Slit | Eyes::Hollow | Eyes::Ball if shut => {
                    self.dot(
                        [at[0], at[1] + (height / 2.0).floor()],
                        [width, 0.9],
                        self.pose.ink.hollow(),
                    );
                }
                Eyes::Slit | Eyes::Hollow | Eyes::Ball if mood == Mood::Done => {
                    self.smiling(at, width);
                }
                Eyes::Slit | Eyes::Hollow | Eyes::Ball => {
                    self.looking(body.eyes, at, size, side, tones);
                }
            }
            if mood == Mood::Failed && !matches!(body.eyes, Eyes::Glasses | Eyes::Lamps) {
                self.frown(at, width, index, tones);
            }
        }
    }

    fn frown(&mut self, [x, y]: [f32; 2], width: f32, index: usize, tones: Tones) {
        let out = if index == 0 { 0.3 } else { 0.0 };
        self.dot([x - out, y - 0.2], [width + 0.3, 0.9], tones.dark);
    }

    fn glasses(&mut self, [x, y]: [f32; 2], [width, _]: [f32; 2], tones: Tones, shut: bool) {
        match self.pose.mood {
            Mood::Failed => self.dot([x + 1.5, y + 0.4], [2.0, 1.2], Colour::hex(0xff_2a_1a)),
            Mood::NeedsYou => self.dot([x + 1.0, y + 0.3], [3.0, 1.3], Colour::WHITE),
            Mood::Ready | Mood::Typing | Mood::Working | Mood::Done | Mood::Asleep => {
                let slow = if self.pose.mood == Mood::Working {
                    260.0
                } else {
                    1_100.0
                };
                let glint = cycle(self.pose.time, slow * 2.4) * 2.4;
                if glint < 1.0 && !shut {
                    self.dot(
                        [x + glint * (width - 1.0), y + 0.2],
                        [0.9, 1.6],
                        tones.light,
                    );
                }
            }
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

    fn smiling(&mut self, [x, y]: [f32; 2], width: f32) {
        self.dot([x, y + 1.0], [0.9, 1.0], self.pose.ink.hollow());
        self.dot(
            [x + 0.8, y + 0.3],
            [width - 1.6, 0.9],
            self.pose.ink.hollow(),
        );
        self.dot(
            [x + width - 0.9, y + 1.0],
            [0.9, 1.0],
            self.pose.ink.hollow(),
        );
    }

    fn looking(
        &mut self,
        eyes: Eyes,
        [x, y]: [f32; 2],
        [width, height]: [f32; 2],
        side: f32,
        tones: Tones,
    ) {
        let mood = self.pose.mood;
        match eyes {
            Eyes::Slit => {
                self.dot([x, y], [width, height], YELLOW);
                self.dot(
                    [x + 0.6 + side * (width - 2.2), y],
                    [1.0, height],
                    self.pose.ink.hollow(),
                );
            }
            Eyes::Hollow => {
                self.dot([x, y], [width, height], self.pose.ink.hollow());
                let size = if mood == Mood::NeedsYou { 2.6 } else { 1.7 };
                let colour = if mood == Mood::Failed {
                    Colour::WHITE
                } else {
                    tones.light
                };
                let at = [
                    x + 0.5 + side * (width - 1.0 - size),
                    y + (height - size) / 2.0,
                ];
                self.dot(at, [size, size], colour);
            }
            Eyes::Ball | Eyes::Glasses | Eyes::Lamps => {
                self.dot([x, y], [width, height], Colour::WHITE);
                let size = if width > 2.0 { 1.7 } else { 1.1 };
                let lift = if mood == Mood::Ready { 0.2 } else { 0.0 };
                self.dot(
                    [x + side * (width - size), y + height - size - lift],
                    [size, size],
                    self.pose.ink.hollow(),
                );
            }
        }
    }

    fn mouth(&mut self, body: &Body, sway: [f32; 2]) {
        let Some([x, y, width]) = body.mouth else {
            return;
        };
        let (x, y) = (x + sway[0], y + sway[1]);
        let fangs = body.eyes != Eyes::Glasses;
        match self.pose.mood {
            Mood::Working => {
                let open = 0.7 + self.wave(110.0).abs() * 2.4;
                self.dot([x, y], [width, open], self.pose.ink.hollow());
                if fangs {
                    self.teeth([x, y], width, (open * 0.5).min(1.0));
                }
            }
            Mood::NeedsYou => self.dot(
                [x + width / 2.0 - 1.2, y - 0.2],
                [2.4, 2.2],
                self.pose.ink.hollow(),
            ),
            Mood::Typing => {
                let open = if self.pose.since_key < BITE { 1.7 } else { 0.7 };
                self.dot([x, y], [width, open], self.pose.ink.hollow());
            }
            Mood::Done => {
                self.dot([x, y], [width, 1.3], self.pose.ink.hollow());
                self.dot([x - 0.8, y - 0.7], [1.0, 1.0], self.pose.ink.hollow());
                self.dot(
                    [x + width - 0.2, y - 0.7],
                    [1.0, 1.0],
                    self.pose.ink.hollow(),
                );
                if fangs {
                    self.teeth([x, y], width, 0.6);
                }
            }
            Mood::Failed => {
                let mut step = 0.0;
                while step < width {
                    let low = if step % 2.0 > 0.5 { 0.7 } else { 0.0 };
                    self.dot([x + step, y + low], [1.0, 0.8], self.pose.ink.hollow());
                    step += 1.0;
                }
            }
            Mood::Asleep => self.dot(
                [x + width / 2.0 - 0.7, y],
                [1.4, 0.9],
                self.pose.ink.hollow(),
            ),
            Mood::Ready => {
                self.dot([x, y], [width, 0.8], self.pose.ink.hollow());
                if fangs {
                    self.dot([x + 0.4, y], [1.0, 1.7], Colour::WHITE);
                    self.dot([x + width - 1.4, y], [1.0, 1.7], Colour::WHITE);
                }
            }
        }
    }

    fn teeth(&mut self, [x, y]: [f32; 2], width: f32, long: f32) {
        let mut step = 0.0;
        while step < width {
            self.dot([x + step + 0.2, y], [1.0, long], Colour::WHITE);
            step += 2.0;
        }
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
    use crate::shape::OneOf;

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

    fn drawn(kind: Kind, mood: Mood, ms: u64, before: Option<(Kind, Duration)>) -> Vec<Quad> {
        let time = Duration::from_millis(ms);
        let pose = Pose {
            kind,
            mood,
            ink: GREEN,
            time,
            since_key: Duration::from_secs(9),
            before,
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
    fn every_monster_shows_every_mood() {
        for (name, kind) in Kind::ALL {
            let faces: Vec<Vec<Quad>> = MOODS
                .iter()
                .map(|mood| drawn(*kind, *mood, 5_000, None))
                .collect();
            for (one, face) in faces.iter().enumerate() {
                assert!(
                    faces.iter().skip(one + 1).all(|other| other != face),
                    "{name} {:?}",
                    MOODS[one]
                );
            }
        }
    }

    #[test]
    fn a_monster_stays_near_its_spot_in_every_mood() {
        for (name, kind) in Kind::ALL {
            for (mood, ms) in MOODS
                .iter()
                .flat_map(|mood| (0..40).map(move |step| (*mood, step * 97)))
            {
                for quad in drawn(*kind, mood, ms, None) {
                    let [x, y, width, height] = quad.place;
                    let inside =
                        x >= 90.0 && y >= 82.0 && x + width <= 148.0 && y + height <= 136.0;
                    assert!(inside, "{name} {mood:?} {:?}", quad.place);
                }
            }
        }
    }

    #[test]
    fn a_failure_is_red() {
        let red = |mood| {
            let quads = drawn(Kind::Slime, mood, 0, None);
            quads
                .iter()
                .filter(|quad| quad.ink == [255, 74, 61, 255])
                .count()
        };
        assert!(red(Mood::Failed) > 50);
        assert_eq!(red(Mood::Ready), 0);
    }

    #[test]
    fn a_monster_given_the_same_time_stands_still() {
        assert_eq!(
            drawn(Kind::Squid, Mood::Working, 700, None),
            drawn(Kind::Squid, Mood::Working, 700, None)
        );
        assert_ne!(
            drawn(Kind::Squid, Mood::Working, 700, None),
            drawn(Kind::Squid, Mood::Working, 900, None)
        );
    }

    #[test]
    fn a_shape_shift_is_part_of_both_and_ends() {
        let whole = drawn(Kind::Skull, Mood::Ready, 5_000, None);
        let middle = drawn(
            Kind::Skull,
            Mood::Ready,
            5_000,
            Some((Kind::Fang, SHIFT / 2)),
        );
        assert_ne!(middle, whole);
        assert!(middle.len() > 60);
        assert_eq!(
            drawn(Kind::Skull, Mood::Ready, 5_000, Some((Kind::Fang, SHIFT))),
            whole
        );
    }

    #[test]
    fn only_the_dragon_breathes_fire() {
        assert_eq!(chomp_colour(Kind::Slime, 1, Duration::ZERO, GREEN), GREEN);
        assert_eq!(chomp_colour(Kind::Dragon, 0, Duration::ZERO, GREEN), YELLOW);
        assert_eq!(
            chomp_colour(Kind::Dragon, 1, Duration::ZERO, GREEN),
            FIRE[1]
        );
    }
}
