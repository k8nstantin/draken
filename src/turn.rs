//! The drum: pictures of terminals on a cylinder that is seen from the front. It knows what it goes through, which picture
//! is in the middle and where each of them stands, but no window and no desk.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use crate::cluster::At;
use crate::frame::Tilt;
use crate::layout::places;
use crate::stack::Number;
use crate::units::{measure, share};

/// So many points of the wheel go one picture further, and no sooner than this after the last one. constant: tried by
/// the operator in the clickable sample, as all that follows.
pub const STEP: f32 = 40.0;
const PAUSE: Duration = Duration::from_millis(110); // constant: see `STEP`
/// How long the drum takes from one picture to the next.
const TURNS: Duration = Duration::from_millis(220); // constant: see `STEP`
/// When it takes the one in the middle by itself, where no key holds it open.
const RESTS: Duration = Duration::from_millis(900); // constant: see `STEP`
/// The angle between two pictures: 34 degrees.
const ANGLE: f32 = 34.0 * PI / 180.0; // constant: see `STEP`
/// The most pictures above and below the one in the middle.
const MOST: usize = 3; // constant: see `STEP`
/// How high the picture in the middle is before the operator sizes it, as a share of the screen: that of a terminal with
/// its splits, and of one split.
const HIGH: [f32; 2] = [0.36, 0.27]; // constant: see `STEP`
/// How much larger one step makes the pictures. constant: small enough to stop where it is right.
const LARGER: f32 = 1.1;
/// So many steps those two get smaller: both end at the height of one split in the sample. constant: a drum that cannot
/// be read is of no use.
const SMALLEST: [i32; 2] = [-3, 0];
/// So many steps they get larger. constant: those above and below are still seen on the screen.
const LARGEST: i32 = 7;
/// How wide a picture is, for its height.
const WIDE: f32 = 1.75; // constant: see `STEP`
/// How far the eye is from the picture in the middle, in heights of it.
const EYE: f32 = 5.0; // constant: see `STEP`
/// How far the picture in the middle stays from the ends of the screen, in heights of it, for those above and below.
const ASIDE: f32 = 1.25; // constant: see `STEP`

/// What a drum goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    /// All terminals of Draken, each with its splits.
    Terminals,
    /// Those at one place of the terminal in front.
    Place(At),
}

impl Through {
    /// Which of the two is meant, of the terminals and of the splits.
    const fn of<T: Copy>(self, [terminals, splits]: [T; 2]) -> T {
        match self {
            Self::Terminals => terminals,
            Self::Place(_) => splits,
        }
    }
}

/// How large the operator wants the drum: so many steps from the size it has at first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Zoom(i32);

impl Zoom {
    /// The steps that count for a drum: that of the splits does not get as much smaller.
    fn steps(self, through: Through) -> i32 {
        self.0.clamp(through.of(SMALLEST), LARGEST)
    }

    /// One step larger, up to the largest.
    #[must_use]
    pub fn larger(self, through: Through) -> Self {
        Self((self.steps(through) + 1).min(LARGEST))
    }

    /// One step smaller. At the smallest it stays as it is.
    #[must_use]
    pub fn smaller(self, through: Through) -> Self {
        let steps = self.steps(through);
        if steps == through.of(SMALLEST) {
            self
        } else {
            Self(steps - 1)
        }
    }
}

/// Whether Cmd holds the drum open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// It does: the one in the middle is taken when it is let go.
    Held,
    /// It does not: that one is taken when the drum has rested for a while.
    Free,
    /// Nothing does, and nothing is taken by itself: the operator called for the drum, and may look around.
    Open,
}

/// A picture on the drum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    /// The terminal it shows.
    pub number: Number,
    /// How far it is from the middle, in pictures; above zero is below it.
    pub away: f32,
    /// How solid it is: one more at each end comes and goes while the drum turns.
    pub solid: f32,
    /// How it is tilted.
    pub tilt: Tilt,
}

/// Where the drum stands on the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// The width and height of the screen in pixels.
    pub screen: [f32; 2],
    /// How large the operator wants it.
    pub zoom: Zoom,
    /// Where the middle of the drum is wanted, in pixels.
    pub middle: [f32; 2],
}

/// The drum while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct Drum {
    through: Through,
    ring: Vec<Number>,
    /// The one in the middle, counted without an end in both directions.
    at: i32,
    /// Whether the pictures went up last. With an even number the farthest one is as far above as below: it stands where it
    /// went, and below at first.
    is_up: bool,
    /// From where it turns there, and since when.
    from: f32,
    since: Instant,
    /// What the wheel has turned towards the next one, in points.
    turned: f32,
    hold: Hold,
}

impl Drum {
    /// Opens it on one of these. None where there is nothing to turn to.
    #[must_use]
    pub fn open(
        (through, ring): (Through, Vec<Number>),
        on: Number,
        hold: Hold,
        now: Instant,
    ) -> Option<Self> {
        let at = ring.iter().position(|one| *one == on)?;
        let at = i32::try_from(at).ok().filter(|_| ring.len() > 1)?; // safe-because: a ring has 255 at most
        Some(Self {
            through,
            ring,
            at,
            is_up: false,
            from: places(at),
            since: now,
            turned: 0.0,
            hold,
        })
    }

    /// What it goes through.
    #[must_use]
    pub const fn through(&self) -> Through {
        self.through
    }

    /// Which one of the ring stands so many counts from the first one.
    fn index(&self, at: i32) -> usize {
        let count = i32::try_from(self.ring.len()).unwrap_or(1).max(1);
        usize::try_from(at.rem_euclid(count)).unwrap_or(0)
    }

    /// The one in the middle, which is taken when the operator lets go.
    #[must_use]
    pub fn chosen(&self) -> Option<Number> {
        self.ring.get(self.index(self.at)).copied()
    }

    /// Goes so many pictures further down, or up when it is below zero.
    pub fn step(&mut self, by: i32, now: Instant) {
        // The way there begins where the drum is now, also in the middle of another one.
        self.from = self.stands(now);
        self.at = self.at.saturating_add(by);
        self.is_up = by > 0;
        self.since = now;
        self.turned = 0.0;
    }

    /// The wheel turned by so many points; above zero is away from the operator, to the picture above.
    pub fn turn(&mut self, points: f32, now: Instant) {
        self.turned -= points;
        if self.turned.abs() >= STEP && now.saturating_duration_since(self.since) >= PAUSE {
            self.step(if self.turned > 0.0 { 1 } else { -1 }, now);
        }
    }

    /// Cmd is held from now on, or not.
    pub const fn hold(&mut self, hold: Hold) {
        if !matches!(self.hold, Hold::Open) {
            self.hold = hold;
        }
    }

    /// Whether letting go of Cmd takes the one in the middle.
    #[must_use]
    pub const fn is_held(&self) -> bool {
        matches!(self.hold, Hold::Held)
    }

    /// When it takes the one in the middle by itself.
    #[must_use]
    pub fn takes_at(&self) -> Option<Instant> {
        (self.hold == Hold::Free).then(|| self.since + RESTS)
    }

    /// Whether it is still on its way.
    #[must_use]
    pub fn moves(&self, now: Instant) -> bool {
        (self.from - places(self.at)).abs() > f32::EPSILON
            && now.saturating_duration_since(self.since) < TURNS
    }

    /// Where it is now, in pictures.
    fn stands(&self, now: Instant) -> f32 {
        let part = share(now.saturating_duration_since(self.since), TURNS);
        self.from + (places(self.at) - self.from) * part * (2.0 - part)
    }

    /// Goes on with what is still there, with the next one in the middle when that one is gone. Answers whether there is
    /// something to turn to.
    pub fn go_on_with(&mut self, ring: &[Number], now: Instant) -> bool {
        if self.ring != ring {
            let at = self.index(self.at);
            let from_it = self.ring.iter().cycle().skip(at).take(self.ring.len());
            let still = from_it.filter_map(|one| ring.iter().position(|other| other == one));
            let Some(at) = still.take(1).next() else {
                return false;
            };
            self.at = i32::try_from(at).unwrap_or(0);
            (self.from, self.since) = (places(self.at), now);
            self.ring = ring.to_vec();
        }
        self.ring.len() > 1
    }

    /// The width and the height of a picture that is not tilted, in pixels.
    #[must_use]
    pub fn size(&self, stage: &Stage) -> [f32; 2] {
        let part = self.through.of(HIGH) * LARGER.powi(stage.zoom.steps(self.through));
        let high = (stage.screen[1] * part).min(stage.screen[0] / WIDE);
        [(high * WIDE).round(), high.round()]
    }

    /// How far one of the ring is from where the drum stands, in pictures, the shorter way around: so each is there once.
    fn away(&self, index: usize, stands: f32) -> f32 {
        let count = measure(self.ring.len());
        let away = (measure(index) - stands).rem_euclid(count);
        let is_halfway = (away - count / 2.0).abs() < 0.001; // constant: far less than a pixel
        if away > count / 2.0 + 0.001 || (is_halfway && self.is_up) {
            away - count
        } else {
            away
        }
    }

    /// The pictures that can be seen, the one in the middle last: it is the nearest.
    #[must_use]
    pub fn cards(&self, stage: &Stage, now: Instant) -> Vec<Card> {
        let [wide, high] = self.size(stage);
        let [x, y] = stage.middle;
        let [across, down] = stage.screen;
        let aside = (high * ASIDE).min(down / 2.0);
        let middle = [
            x.clamp(wide / 2.0, (across - wide / 2.0).max(wide / 2.0)),
            y.clamp(aside, down - aside),
        ]
        .map(f32::round);
        let beside = (self.ring.len() / 2).min(MOST);
        let stands = self.stands(now);
        let card = |(index, number): (usize, &Number)| {
            let away = self.away(index, stands);
            let solid = (measure(beside) + 1.0 - away.abs()).clamp(0.0, 1.0);
            let tilt = Tilt {
                middle,
                angle: away * ANGLE,
                deep: high / 2.0 / (ANGLE / 2.0).tan() * 1.03,
                eye: high * EYE,
            };
            (solid > 0.0 && tilt.is_facing()).then_some(Card {
                number: *number,
                away,
                solid,
                tilt,
            })
        };
        let mut cards: Vec<Card> = self.ring.iter().enumerate().filter_map(card).collect();
        cards.sort_by(|one, other| {
            let nearer = other.away.abs().total_cmp(&one.away.abs());
            nearer.then(one.away.total_cmp(&other.away))
        });
        cards
    }

    /// The picture at a point of the screen, the nearest where several lie there.
    #[must_use]
    pub fn at(&self, point: [f32; 2], stage: &Stage, now: Instant) -> Option<Number> {
        let half = self.size(stage).map(|side| side / 2.0);
        let is_on = |card: &&Card| {
            let flat = card.tilt.flat(point);
            flat.is_some_and(|[x, y]| x.abs() <= half[0] && y.abs() <= half[1])
        };
        let cards = self.cards(stage, now);
        cards.iter().rev().find(is_on).map(|card| card.number)
    }
}

/// How much a picture is darkened that is so far from the middle, from 0 to 1.
#[must_use]
pub fn dark(away: f32) -> f32 {
    (0.3 * away.abs()).min(0.7) // constant: see `STEP`
}

#[cfg(test)]
mod tests {
    use super::*;

    const STAGE: Stage = Stage {
        screen: [2_000.0, 1_000.0],
        zoom: Zoom(0),
        middle: [1_000.0, 500.0],
    };
    const LATER: Duration = Duration::from_secs(1);

    fn drum(ring: &[Number], on: Number) -> Option<(Drum, Instant)> {
        let now = Instant::now();
        let drum = Drum::open((Through::Terminals, ring.to_vec()), on, Hold::Held, now)?;
        Some((drum, now))
    }

    /// The numbers that are seen when it rests, from the top to the bottom.
    fn seen(drum: &Drum, now: Instant) -> Vec<Number> {
        let mut cards = drum.cards(&STAGE, now + LATER);
        cards.sort_by(|one, other| one.away.total_cmp(&other.away));
        cards.iter().map(|card| card.number).collect()
    }

    #[test]
    fn each_step_makes_it_a_tenth_larger_or_smaller_between_two_ends() {
        let place = Through::Place(At::ROOT);
        let high = |through: Through, steps: i32| {
            let drum = Drum::open((through, vec![1, 2, 3]), 1, Hold::Held, Instant::now()).unwrap();
            let mut zoom = Zoom::default();
            for _ in 0..steps.abs() {
                zoom = if steps > 0 {
                    zoom.larger(through)
                } else {
                    zoom.smaller(through)
                };
            }
            drum.size(&Stage { zoom, ..STAGE })[1]
        };
        let of = |through: Through, steps: &[i32]| -> Vec<f32> {
            steps.iter().map(|steps| high(through, *steps)).collect()
        };
        let terminals = of(Through::Terminals, &[-9, -3, -1, 0, 1, 2, 7, 9]);
        assert_eq!(
            terminals,
            [270.0, 270.0, 327.0, 360.0, 396.0, 436.0, 702.0, 702.0]
        );
        assert_eq!(
            of(place, &[-9, 0, 1, 7, 9]),
            [270.0, 270.0, 297.0, 526.0, 526.0]
        );
    }

    #[test]
    fn the_smallest_drum_of_splits_leaves_that_of_the_terminals_as_it_is() {
        let place = Through::Place(At::ROOT);
        let small = Zoom(-1).smaller(Through::Terminals);
        assert_eq!(small, Zoom(-2));
        assert_eq!(small.smaller(place), Zoom(-2), "smaller makes none larger");
        assert_eq!(small.larger(place), Zoom(1), "the first step is seen");
    }

    #[test]
    fn it_opens_only_where_there_is_another_one() {
        assert!(drum(&[1], 1).is_none());
        assert!(drum(&[], 1).is_none());
        assert!(drum(&[1, 2], 3).is_none());
        let (drum, now) = drum(&[1, 2, 3], 2).unwrap();
        assert_eq!((drum.chosen(), drum.moves(now)), (Some(2), false));
    }

    #[test]
    fn it_goes_around_without_an_end_in_both_directions() {
        let (mut drum, now) = drum(&[4, 7, 9], 4).unwrap();
        let mut chosen = |by| {
            drum.step(by, now);
            drum.chosen().unwrap()
        };
        assert_eq!([1, 1, 1, 1].map(&mut chosen), [7, 9, 4, 7]);
        assert_eq!([-1, -1, -1, -300].map(&mut chosen), [4, 9, 7, 7]);
    }

    #[test]
    fn a_picture_needs_40_points_of_the_wheel_and_110_ms() {
        let (mut drum, now) = drum(&[1, 2, 3, 4], 1).unwrap();
        let ms = |ms| now + Duration::from_millis(ms);
        for (points, at, chosen) in [
            (-39.0, 200, 1),
            (-1.0, 201, 2),
            (-500.0, 250, 2), // too soon after the last one
            (-1.0, 311, 3),
            (-39.0, 500, 3), // of the 500 nothing is left
            (39.0, 510, 3),
            (40.0, 520, 2), // away from the operator is up
        ] {
            drum.turn(points, ms(at));
            assert_eq!(drum.chosen(), Some(chosen), "{points} {at}");
        }
    }

    #[test]
    fn it_takes_by_itself_900_ms_after_the_last_turn_only_when_nothing_holds_it() {
        let (mut drum, now) = drum(&[1, 2], 1).unwrap();
        assert_eq!(drum.takes_at(), None);
        drum.hold(Hold::Free);
        assert_eq!(drum.takes_at(), Some(now + Duration::from_millis(900)));
        drum.step(1, now + LATER);
        assert_eq!(drum.takes_at(), Some(now + Duration::from_millis(1_900)));
    }

    #[test]
    fn half_of_the_others_stand_on_each_side_and_those_behind_are_not_seen() {
        for (count, wanted) in [
            (2, vec![2, 1]),
            (3, vec![1, 2, 3]),
            (4, vec![1, 2, 3, 4]),
            (5, vec![5, 1, 2, 3, 4]),
            (9, vec![9, 1, 2, 3, 4]),
        ] {
            let ring: Vec<Number> = (1..=count).collect();
            let (drum, now) = drum(&ring, 2).unwrap();
            assert_eq!(seen(&drum, now), wanted, "{count}");
        }
    }

    #[test]
    fn each_one_is_there_exactly_once_while_it_turns() {
        for count in 1..=9 {
            let ring: Vec<Number> = (0..=count).collect();
            for by in [1, -1, 1, -4] {
                let (mut drum, now) = drum(&ring, 1).unwrap();
                drum.step(by, now);
                for ms in (0..300).step_by(7) {
                    let cards = drum.cards(&STAGE, now + Duration::from_millis(ms));
                    let mut numbers: Vec<Number> = cards.iter().map(|card| card.number).collect();
                    numbers.sort_unstable();
                    let all = numbers.len();
                    numbers.dedup();
                    assert_eq!(numbers.len(), all, "{count} {by} {ms}");
                    assert!(
                        ring.len() > 4 || all == ring.len(),
                        "{count} {by} {ms}: {numbers:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_farthest_of_an_even_number_stands_where_the_drum_was_turned_to() {
        let (mut drum, now) = drum(&[1, 2], 1).unwrap();
        assert_eq!(seen(&drum, now), [1, 2], "below at first");
        drum.step(1, now);
        assert_eq!(seen(&drum, now), [1, 2], "the one before has gone up");
        assert_eq!(drum.chosen(), Some(2));
        drum.step(-1, now);
        assert_eq!(seen(&drum, now), [1, 2], "and comes down again");
        assert_eq!(drum.chosen(), Some(1));
    }

    #[test]
    fn the_middle_one_is_flat_and_large_and_the_others_lie_on_the_cylinder() {
        let (mut drum, now) = drum(&[1, 2, 3, 4, 5], 2).unwrap();
        assert_eq!(drum.size(&STAGE), [630.0, 360.0]);
        let cards = drum.cards(&STAGE, now);
        let last = cards.last().unwrap();
        assert_eq!((last.number, last.tilt.angle), (2, 0.0));
        assert_eq!(last.tilt.seen([315.0, 180.0]), [1_315.0, 680.0]);
        let next = cards.iter().find(|card| card.away == 1.0).unwrap();
        let [near, far] = [-180.0, 180.0].map(|y| next.tilt.seen([315.0, y]));
        // It begins just below the one in the middle, is narrower further down and only two thirds as high.
        assert!(near[1] > 680.0 && near[1] < 710.0, "{near:?}");
        assert!(far[0] < near[0] && near[0] < 1_315.0, "{near:?} {far:?}");
        assert_eq!((far[1] - near[1]).round(), 249.0);
        // On its way everything is between.
        drum.step(1, now);
        assert!(drum.moves(now + Duration::from_millis(100)));
        let half = drum.cards(&STAGE, now + Duration::from_millis(100));
        assert!(half.iter().all(|card| card.away.fract() != 0.0));
        assert!(!drum.moves(now + Duration::from_millis(220)));
    }

    #[test]
    fn it_stays_whole_on_the_screen() {
        for middle in [[0.0, 0.0], [2_000.0, 1_000.0], [1_000.0, 20.0]] {
            let (drum, now) = drum(&[1, 2, 3], 2).unwrap();
            let stage = Stage { middle, ..STAGE };
            let size = drum.size(&stage).map(|side| side / 2.0);
            for card in drum.cards(&stage, now) {
                for [x, y] in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
                    let [x, y] = card.tilt.seen([x * size[0], y * size[1]]);
                    let is_on = (0.0..=2_000.0).contains(&x) && (-30.0..=1_030.0).contains(&y);
                    assert!(is_on, "{middle:?} {} {x} {y}", card.away);
                }
            }
        }
    }

    #[test]
    fn the_picture_under_the_mouse_is_the_nearest_one_there() {
        let (drum, now) = drum(&[1, 2, 3, 4, 5], 3).unwrap();
        let at = |x, y| drum.at([x, y], &STAGE, now);
        assert_eq!(at(1_000.0, 500.0), Some(3));
        assert_eq!([at(1_000.0, 750.0), at(1_000.0, 250.0)], [Some(4), Some(2)]);
        assert_eq!(at(1_314.0, 500.0), Some(3));
        assert_eq!(at(1_317.0, 500.0), None, "beside it");
        // Further down the next one is narrower than the one in the middle.
        assert_eq!(at(1_310.0, 860.0), None);
    }

    #[test]
    fn one_that_closes_leaves_it_and_the_next_one_comes_to_the_middle() {
        let (mut drum, now) = drum(&[1, 2, 3, 4], 3).unwrap();
        assert!(drum.go_on_with(&[1, 3, 4], now));
        assert_eq!(drum.chosen(), Some(3), "the one in the middle stays");
        assert!(drum.go_on_with(&[1, 4, 9], now));
        assert_eq!(drum.chosen(), Some(4), "the next one");
        assert!(drum.go_on_with(&[1, 9], now));
        assert_eq!(drum.chosen(), Some(9));
        assert!(!drum.go_on_with(&[9], now), "one alone is no drum");
        assert!(!drum.go_on_with(&[5, 6], now), "nothing of it is left");
    }

    #[test]
    fn a_point_of_a_tilted_picture_is_found_again() {
        let tilt = Tilt {
            middle: [300.0, 200.0],
            angle: 0.6,
            deep: 300.0,
            eye: 900.0,
        };
        for point in [[0.0, 0.0], [120.0, -80.0], [-60.0, 90.0]] {
            let found = tilt.flat(tilt.seen(point)).unwrap();
            let off = (found[0] - point[0]).abs() + (found[1] - point[1]).abs();
            assert!(off < 0.01, "{point:?} {found:?}");
        }
        assert!(tilt.is_facing());
        assert!(!Tilt { angle: 1.4, ..tilt }.is_facing());
    }
}
