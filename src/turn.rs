//! The drum: pictures of terminals on a cylinder that is seen from the front. It knows what it goes through, which picture
//! is in the middle and where each of them stands, but no window and no desk.

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use crate::cluster::At;
use crate::config::{DRUM_LARGEST, DRUM_SMALLEST};
use crate::flight::{Begins, FLIES, Flight, Flown, Rests, SPINS};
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
/// How high the picture in the middle is before the operator sizes it, as a share of the screen: the same whatever the
/// drum goes through.
const HIGH: f32 = 0.36; // constant: see `STEP`
/// How much larger one step makes the pictures. constant: small enough to stop where it is right.
const LARGER: f32 = 1.1;
/// The least height of the picture in the middle, as a share of the screen. constant: the operator's own number, half
/// of the smallest before issue 34.
const LEAST: f32 = 0.135;
/// The places behind the front of the called drum, at least. constant: tried by the operator in the clickable sample 5.
const PLACES: usize = 6;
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

/// What a picture of the drum shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// Draken itself: the front of the drum that the operator calls for.
    Front,
    /// The phone: a code for one, or the one that is paired.
    Phone,
    /// A terminal, with its splits or alone.
    Terminal(Number),
    /// An outline: an empty place of the called drum, the so-manieth of them. Taking it makes a terminal.
    Empty(usize),
}

impl Shows {
    /// The terminal, when it is one.
    #[must_use]
    pub const fn number(self) -> Option<Number> {
        match self {
            Self::Front | Self::Phone | Self::Empty(_) => None,
            Self::Terminal(number) => Some(number),
        }
    }
}

/// All that the called drum goes through: the front, its card of the phone when it has one, every terminal of the list,
/// and an outline for each place that is left of those behind the front; one at least, so that a new terminal is always
/// on the drum.
#[must_use]
pub fn called_ring(terminals: &[Number], phone: Option<Shows>) -> Vec<Shows> {
    let empty = PLACES.saturating_sub(terminals.len()).max(1);
    let terminals = terminals.iter().copied().map(Shows::Terminal);
    let front = std::iter::once(Shows::Front);
    front
        .chain(phone)
        .chain(terminals)
        .chain((0..empty).map(Shows::Empty))
        .collect()
}

/// Whether a ring has something to turn to: more than one picture, or the front, which stands alone too.
fn turns(ring: &[Shows]) -> bool {
    ring.len() > 1 || ring.contains(&Shows::Front)
}

/// How large the operator wants the drum: so many steps from the size it has at first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Zoom(i32);

impl Zoom {
    /// So many steps from the first size, held between the smallest and the largest.
    #[must_use]
    pub fn of(steps: i32) -> Self {
        Self(steps.clamp(DRUM_SMALLEST, DRUM_LARGEST))
    }

    /// The steps from the first size.
    #[must_use]
    pub const fn steps(self) -> i32 {
        self.0
    }

    /// One step larger. At the largest it stays as it is.
    #[must_use]
    pub fn larger(self) -> Self {
        Self::of(self.0.saturating_add(1))
    }

    /// One step smaller. At the smallest it stays as it is.
    #[must_use]
    pub fn smaller(self) -> Self {
        Self::of(self.0.saturating_sub(1))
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
    /// It did when another app took the keys: whether it is let go is not heard there, so nothing is taken until Cmd
    /// is pressed on the drum again.
    Left,
}

/// A picture on the drum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    /// What it shows.
    pub shows: Shows,
    /// How far it is from the middle, in pictures; above zero is below it.
    pub away: f32,
    /// How solid it is: one more at each end comes and goes while the drum turns.
    pub solid: f32,
    /// How it is tilted where the drum rests.
    pub tilt: Tilt,
    /// How it is seen as a whole while the drum flies; none when it rests.
    pub flown: Option<Flown>,
}

impl Card {
    /// Where the left top of its layer is, how large the layer is, and how it is tilted: at rest as it was laid out, and
    /// in flight shrunk about the middle of the drum and moved with it.
    #[must_use]
    pub fn seen(&self) -> ([f32; 2], f32, Tilt) {
        let Some(Flown { scale, middle }) = self.flown else {
            return ([0.0, 0.0], 1.0, self.tilt);
        };
        let [x, y] = self.tilt.middle;
        let tilt = Tilt {
            middle,
            angle: self.tilt.angle,
            deep: self.tilt.deep * scale,
            eye: self.tilt.eye * scale,
        };
        ([middle[0] - x * scale, middle[1] - y * scale], scale, tilt)
    }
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
    ring: Vec<Shows>,
    /// The one in the middle, counted without an end in both directions.
    at: i32,
    /// Whether the pictures went up last. With an even number the farthest one is as far above as below: it stands where it
    /// went, and below at first.
    is_up: bool,
    /// From where it turns there, and since when.
    from: f32,
    since: Instant,
    /// How long that turn takes.
    takes: Duration,
    /// Whether that turn is a spin all the way round, which ends as slowly as a flight.
    is_spin: bool,
    /// Its flight, when the operator called for it.
    flight: Option<Flight>,
    /// What the wheel has turned towards the next one, in points.
    turned: f32,
    /// How often it turned since it opened. Its flight is no turn.
    times: u32,
    hold: Hold,
}

impl Drum {
    /// Opens it on one of these. None where there is nothing to turn to.
    #[must_use]
    pub fn open(
        (through, ring): (Through, Vec<Shows>),
        on: Shows,
        hold: Hold,
        now: Instant,
    ) -> Option<Self> {
        let at = ring.iter().position(|one| *one == on)?;
        let at = i32::try_from(at).ok().filter(|_| turns(&ring))?; // safe-because: a ring has 256 at most
        Some(Self {
            through,
            ring,
            at,
            is_up: false,
            from: places(at),
            since: now,
            takes: TURNS,
            is_spin: false,
            flight: None,
            turned: 0.0,
            times: 0,
            hold,
        })
    }

    /// Lets it fly in from there: it spins through all its pictures, six at least, and ends on the one in the middle.
    pub fn fly(&mut self, begins: Begins, now: Instant) {
        let spins = i32::try_from(self.ring.len()).unwrap_or(SPINS).max(SPINS);
        self.from = places(self.at.saturating_sub(spins));
        self.since = now;
        self.takes = FLIES;
        self.flight = Some(Flight::new(begins, now));
    }

    /// How far it has come on its flight, from 0 to 1; 1 for one that does not fly.
    #[must_use]
    pub fn come(&self, now: Instant) -> f32 {
        self.flight.map_or(1.0, |flight| flight.come(now))
    }

    /// Whether it is still flying in.
    #[must_use]
    pub fn flies(&self, now: Instant) -> bool {
        self.flight.is_some_and(|flight| flight.flies(now))
    }

    /// Whether the operator called for it: nothing holds it open, and nothing is taken by itself.
    #[must_use]
    pub const fn is_called(&self) -> bool {
        matches!(self.hold, Hold::Open)
    }

    /// How many pictures it has.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.ring.len()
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
    pub fn chosen(&self) -> Option<Shows> {
        self.ring.get(self.index(self.at)).copied()
    }

    /// Goes so many pictures further down, or up when it is below zero. Every turn of the drum goes through here, and
    /// each is counted once, be it of one picture or of several.
    pub fn step(&mut self, by: i32, now: Instant) {
        // The way there begins where the drum is now, also in the middle of another one.
        self.from = self.stands(now);
        self.at = self.at.saturating_add(by);
        self.is_up = by > 0;
        self.since = now;
        (self.takes, self.is_spin) = (TURNS, false);
        self.turned = 0.0;
        self.times = self.times.wrapping_add(u32::from(by != 0));
    }

    /// Spins once all the way round, by every picture of the ring, and on to this one. Without it there the drum stays.
    pub fn spin_to(&mut self, shows: Shows, now: Instant) {
        let place = self.ring.iter().position(|one| *one == shows);
        let count = i32::try_from(self.ring.len()).unwrap_or(i32::MAX).max(1); // safe-because: 257 at most
        if let Some(place) = place.and_then(|place| i32::try_from(place).ok()) {
            self.step((place - self.at).rem_euclid(count) + count, now);
            (self.takes, self.is_spin) = (FLIES, true);
        }
    }

    /// Ends a spin where it leads to. Answers whether there was one.
    pub fn end_spin(&mut self, now: Instant) -> bool {
        let spins = self.is_spin && self.moves(now);
        if spins {
            (self.from, self.is_spin) = (places(self.at), false);
        }
        spins
    }

    /// Stands there at once, with no flight and no turn. Without it there the drum stays as it is.
    pub fn stand_on(&mut self, shows: Shows) {
        let place = self.ring.iter().position(|one| *one == shows);
        if let Some(place) = place.and_then(|place| i32::try_from(place).ok()) {
            (self.at, self.from) = (place, places(place));
            (self.flight, self.is_spin) = (None, false);
        }
    }

    /// How often it turned since it opened.
    #[must_use]
    pub const fn times_turned(&self) -> u32 {
        self.times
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

    /// Another app took the keys: a drum that Cmd holds waits for the operator from now on.
    pub const fn leave(&mut self) {
        if matches!(self.hold, Hold::Held) {
            self.hold = Hold::Left;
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
        let turns = (self.from - places(self.at)).abs() > f32::EPSILON
            && now.saturating_duration_since(self.since) < self.takes;
        turns || self.flies(now)
    }

    /// Where it is now, in pictures.
    fn stands(&self, now: Instant) -> f32 {
        let part = share(now.saturating_duration_since(self.since), self.takes);
        let left = 1.0 - part;
        let come = if self.is_spin {
            1.0 - left * left * left
        } else {
            part * (2.0 - part)
        };
        self.from + (places(self.at) - self.from) * come
    }

    /// Goes on with what is still there, with the next one in the middle when that one is gone. Answers whether there is
    /// something to turn to.
    pub fn go_on_with(&mut self, ring: &[Shows], now: Instant) -> bool {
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
        turns(&self.ring)
    }

    /// The width and the height of a picture that is not tilted, in pixels.
    #[must_use]
    pub fn size(&self, stage: &Stage) -> [f32; 2] {
        let part = (HIGH * LARGER.powi(stage.zoom.steps())).max(LEAST);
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

    /// Where its middle rests on the screen, in pixels: where it is wanted, as far as the screen has room for it.
    #[must_use]
    pub fn rests(&self, stage: &Stage) -> [f32; 2] {
        let [wide, high] = self.size(stage);
        let [x, y] = stage.middle;
        let [across, down] = stage.screen;
        let aside = (high * ASIDE).min(down / 2.0);
        [
            x.clamp(wide / 2.0, (across - wide / 2.0).max(wide / 2.0)),
            y.clamp(aside, down - aside),
        ]
        .map(f32::round)
    }

    /// The pictures that can be seen, the one in the middle last: it is the nearest.
    #[must_use]
    pub fn cards(&self, stage: &Stage, now: Instant) -> Vec<Card> {
        let [_, high] = self.size(stage);
        let middle = self.rests(stage);
        let beside = (self.ring.len() / 2).min(MOST);
        let stands = self.stands(now);
        let flown = self.flight.filter(|flight| flight.flies(now));
        let rests = Rests {
            middle,
            screen: stage.screen,
        };
        let flown = flown.map(|flight| flight.flown(rests, now));
        let card = |(index, shows): (usize, &Shows)| {
            let away = self.away(index, stands);
            let solid = (measure(beside) + 1.0 - away.abs()).clamp(0.0, 1.0);
            let tilt = Tilt {
                middle,
                angle: away * ANGLE,
                deep: high / 2.0 / (ANGLE / 2.0).tan() * 1.03,
                eye: high * EYE,
            };
            (solid > 0.0 && tilt.is_facing()).then_some(Card {
                shows: *shows,
                away,
                solid,
                tilt,
                flown,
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
    pub fn at(&self, point: [f32; 2], stage: &Stage, now: Instant) -> Option<Shows> {
        let half = self.size(stage).map(|side| side / 2.0);
        let is_on = |card: &&Card| {
            let flat = card.tilt.flat(point);
            flat.is_some_and(|[x, y]| x.abs() <= half[0] && y.abs() <= half[1])
        };
        let cards = self.cards(stage, now);
        cards.iter().rev().find(is_on).map(|card| card.shows)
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
        let on = Shows::Terminal(on);
        let drum = Drum::open((Through::Terminals, of(ring)), on, Hold::Held, now)?;
        Some((drum, now))
    }

    fn of(numbers: &[Number]) -> Vec<Shows> {
        numbers.iter().copied().map(Shows::Terminal).collect()
    }

    /// The terminal in the middle.
    fn chosen(drum: &Drum) -> Option<Number> {
        drum.chosen().and_then(Shows::number)
    }

    /// The drum that the operator calls for, with the front and so many terminals, as it flies in from the left top.
    fn called(terminals: Number) -> (Drum, Instant) {
        let now = Instant::now();
        let mut ring = vec![Shows::Front];
        ring.extend((1..=terminals).map(Shows::Terminal));
        let mut drum =
            Drum::open((Through::Terminals, ring), Shows::Front, Hold::Open, now).unwrap();
        drum.fly(Begins::LeftTop, now);
        (drum, now)
    }

    /// What stands in the middle at a moment.
    fn in_the_middle(drum: &Drum, now: Instant) -> Option<Shows> {
        let cards = drum.cards(&STAGE, now);
        let middle = cards.iter().find(|card| card.away.abs() < 0.01);
        middle.map(|card| card.shows)
    }

    /// The numbers that are seen when it rests, from the top to the bottom.
    fn seen(drum: &Drum, now: Instant) -> Vec<Number> {
        let mut cards = drum.cards(&STAGE, now + LATER);
        cards.sort_by(|one, other| one.away.total_cmp(&other.away));
        cards
            .iter()
            .filter_map(|card| card.shows.number())
            .collect()
    }

    #[test]
    fn each_step_makes_it_a_tenth_larger_or_smaller_between_two_ends() {
        let high = |through: Through, steps: i32| {
            let drum = Drum::open(
                (through, of(&[1, 2, 3])),
                Shows::Terminal(1),
                Hold::Held,
                Instant::now(),
            )
            .unwrap();
            let mut zoom = Zoom::default();
            for _ in 0..steps.abs() {
                zoom = if steps > 0 {
                    zoom.larger()
                } else {
                    zoom.smaller()
                };
            }
            drum.size(&Stage { zoom, ..STAGE })[1]
        };
        let of = |through: Through| -> Vec<f32> {
            let steps = [-13, -11, -10, -3, -1, 0, 1, 2, 7, 9];
            steps.iter().map(|steps| high(through, *steps)).collect()
        };
        // Half of the smallest of before, 0.135 of the screen, is the eleventh step down; the tenth is 0.1388.
        let wanted = [
            135.0, 135.0, 139.0, 270.0, 327.0, 360.0, 396.0, 436.0, 702.0, 702.0,
        ];
        assert_eq!(of(Through::Terminals), wanted);
        let place = Through::Place(At::ROOT);
        assert_eq!(of(place), wanted, "one size, whatever it goes through");
    }

    #[test]
    fn the_size_is_held_between_its_two_ends_and_a_step_beyond_changes_nothing() {
        assert_eq!(Zoom::of(-40), Zoom::of(DRUM_SMALLEST));
        assert_eq!(Zoom::of(40), Zoom::of(DRUM_LARGEST));
        assert_eq!(Zoom::of(DRUM_SMALLEST).smaller().steps(), -11);
        assert_eq!(Zoom::of(DRUM_LARGEST).larger().steps(), 7);
        assert_eq!(Zoom::of(-1).smaller().steps(), -2);
        assert_eq!(Zoom::default().steps(), 0);
    }

    #[test]
    fn the_called_drum_has_six_places_behind_its_front_and_one_outline_at_least() {
        for (count, empty) in [(0, 6), (1, 5), (5, 1), (6, 1), (9, 1)] {
            let terminals: Vec<Number> = (1..=count).collect();
            let mut wanted = vec![Shows::Front];
            wanted.extend(of(&terminals));
            wanted.extend((0..empty).map(Shows::Empty));
            assert_eq!(called_ring(&terminals, None), wanted, "{count} terminals");
        }
    }

    #[test]
    fn an_outline_gives_way_to_a_terminal_that_comes_and_the_drum_goes_on() {
        let now = Instant::now();
        let ring = called_ring(&[1], None);
        let mut drum =
            Drum::open((Through::Terminals, ring), Shows::Empty(4), Hold::Open, now).unwrap();
        assert_eq!(drum.chosen(), Some(Shows::Empty(4)));
        // A second terminal takes the place of the last outline: the next one that is still there comes to the middle.
        assert!(drum.go_on_with(&called_ring(&[1, 2], None), now));
        assert_eq!(drum.chosen(), Some(Shows::Front));
        assert_eq!(drum.count(), 7);
        assert_eq!(Shows::Empty(0).number(), None);
    }

    #[test]
    fn it_opens_only_where_there_is_another_one() {
        assert!(drum(&[1], 1).is_none());
        assert!(drum(&[], 1).is_none());
        assert!(drum(&[1, 2], 3).is_none());
        let (drum, now) = drum(&[1, 2, 3], 2).unwrap();
        assert_eq!((chosen(&drum), drum.moves(now)), (Some(2), false));
    }

    #[test]
    fn it_goes_around_without_an_end_in_both_directions() {
        let (mut drum, now) = drum(&[4, 7, 9], 4).unwrap();
        let mut chosen = |by| {
            drum.step(by, now);
            chosen(&drum).unwrap()
        };
        assert_eq!([1, 1, 1, 1].map(&mut chosen), [7, 9, 4, 7]);
        assert_eq!([-1, -1, -1, -300].map(&mut chosen), [4, 9, 7, 7]);
    }

    #[test]
    fn a_picture_needs_40_points_of_the_wheel_and_110_ms() {
        let (mut drum, now) = drum(&[1, 2, 3, 4], 1).unwrap();
        let ms = |ms| now + Duration::from_millis(ms);
        for (points, at, wanted) in [
            (-39.0, 200, 1),
            (-1.0, 201, 2),
            (-500.0, 250, 2), // too soon after the last one
            (-1.0, 311, 3),
            (-39.0, 500, 3), // of the 500 nothing is left
            (39.0, 510, 3),
            (40.0, 520, 2), // away from the operator is up
        ] {
            drum.turn(points, ms(at));
            assert_eq!(chosen(&drum), Some(wanted), "{points} {at}");
        }
        // Three turns of the wheel were far enough and late enough: the others are no turn.
        assert_eq!(drum.times_turned(), 3);
    }

    #[test]
    fn it_counts_each_turn_once_down_up_or_over_several_pictures_and_none_for_its_flight() {
        let (mut flown, now) = called(3);
        assert_eq!(flown.times_turned(), 0, "opened and flying");
        for (by, times) in [(1, 1), (-1, 2), (3, 3), (0, 3), (-2, 4)] {
            flown.step(by, now + LATER);
            assert_eq!(flown.times_turned(), times, "a step of {by}");
        }
        // The step back up brought the picture of before, and was a turn all the same.
        let (mut drum, now) = drum(&[1, 2, 3], 1).unwrap();
        drum.step(1, now);
        drum.step(-1, now);
        assert_eq!((chosen(&drum), drum.times_turned()), (Some(1), 2));
    }

    #[test]
    fn a_held_drum_that_the_keys_left_takes_nothing_until_cmd_is_pressed_on_it_again() {
        let (mut drum, _) = drum(&[1, 2], 1).unwrap();
        assert!(drum.is_held());
        drum.leave();
        assert!(!drum.is_held(), "letting go of Cmd takes nothing");
        assert_eq!(drum.takes_at(), None, "and nothing is taken by itself");
        assert!(!drum.is_called(), "it is no called drum for that");
        drum.hold(Hold::Held);
        assert!(drum.is_held(), "Cmd holds it again");
        // One that takes by itself, and the called one, are as they were.
        drum.hold(Hold::Free);
        drum.leave();
        assert!(drum.takes_at().is_some());
        let now = Instant::now();
        let ring = called_ring(&[1], None);
        let mut called =
            Drum::open((Through::Terminals, ring), Shows::Front, Hold::Open, now).unwrap();
        called.leave();
        assert!(called.is_called());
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
                    let mut numbers: Vec<Number> = cards
                        .iter()
                        .filter_map(|card| card.shows.number())
                        .collect();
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
        assert_eq!(chosen(&drum), Some(2));
        drum.step(-1, now);
        assert_eq!(seen(&drum, now), [1, 2], "and comes down again");
        assert_eq!(chosen(&drum), Some(1));
    }

    #[test]
    fn the_middle_one_is_flat_and_large_and_the_others_lie_on_the_cylinder() {
        let (mut drum, now) = drum(&[1, 2, 3, 4, 5], 2).unwrap();
        assert_eq!(drum.size(&STAGE), [630.0, 360.0]);
        let cards = drum.cards(&STAGE, now);
        let last = cards.last().unwrap();
        assert_eq!((last.shows, last.tilt.angle), (Shows::Terminal(2), 0.0));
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
        let at = |x, y| drum.at([x, y], &STAGE, now).and_then(Shows::number);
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
        assert!(drum.go_on_with(&of(&[1, 3, 4]), now));
        assert_eq!(chosen(&drum), Some(3), "the one in the middle stays");
        assert!(drum.go_on_with(&of(&[1, 4, 9]), now));
        assert_eq!(chosen(&drum), Some(4), "the next one");
        assert!(drum.go_on_with(&of(&[1, 9]), now));
        assert_eq!(chosen(&drum), Some(9));
        assert!(!drum.go_on_with(&of(&[9]), now), "one alone is no drum");
        assert!(!drum.go_on_with(&of(&[5, 6]), now), "nothing of it is left");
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

    #[test]
    fn a_ring_with_the_front_may_have_one_picture_and_goes_on_alone() {
        let now = Instant::now();
        let open =
            |ring: Vec<Shows>, on| Drum::open((Through::Terminals, ring), on, Hold::Open, now);
        let alone = open(vec![Shows::Front], Shows::Front).unwrap();
        assert_eq!(alone.chosen(), Some(Shows::Front));
        let cards = alone.cards(&STAGE, now);
        assert_eq!(cards.len(), 1);
        assert_eq!(
            (cards[0].shows, cards[0].solid, cards[0].flown),
            (Shows::Front, 1.0, None)
        );
        assert!(open(vec![Shows::Terminal(1)], Shows::Terminal(1)).is_none());
        let mut drum = open(vec![Shows::Front, Shows::Terminal(4)], Shows::Terminal(4)).unwrap();
        assert!(
            drum.go_on_with(&[Shows::Front], now),
            "the last terminal closed"
        );
        assert_eq!(drum.chosen(), Some(Shows::Front));
    }

    #[test]
    fn only_the_drum_that_nothing_holds_and_nothing_takes_from_is_the_called_one() {
        let now = Instant::now();
        let is_called = |hold| {
            let ring = (Through::Terminals, of(&[1, 2]));
            Drum::open(ring, Shows::Terminal(1), hold, now)
                .unwrap()
                .is_called()
        };
        assert_eq!(
            [Hold::Open, Hold::Held, Hold::Free].map(is_called),
            [true, false, false]
        );
    }

    #[test]
    fn it_flies_in_small_from_its_corner_and_rests_whole_with_the_front_in_the_middle() {
        let (drum, now) = called(3);
        let ms = |ms| now + Duration::from_millis(ms);
        assert_eq!(
            (drum.flies(now), drum.moves(now), drum.come(now)),
            (true, true, 0.0)
        );
        for card in drum.cards(&STAGE, now) {
            let flown = card.flown.unwrap();
            assert_eq!((flown.scale, flown.middle), (0.03, [0.0, 0.0]));
        }
        let halfway = drum.cards(&STAGE, ms(625));
        assert_eq!(halfway[0].flown.unwrap().middle, [875.0, 437.5]);
        assert_eq!(drum.come(ms(625)), 0.875);
        for late in [1_250, 5_000] {
            assert_eq!(
                (
                    drum.flies(ms(late)),
                    drum.moves(ms(late)),
                    drum.come(ms(late))
                ),
                (false, false, 1.0)
            );
            assert!(
                drum.cards(&STAGE, ms(late))
                    .iter()
                    .all(|card| card.flown.is_none())
            );
            assert_eq!(in_the_middle(&drum, ms(late)), Some(Shows::Front), "{late}");
        }
        assert_eq!(drum.chosen(), Some(Shows::Front));
    }

    #[test]
    fn on_its_way_it_spins_through_all_its_pictures_and_six_at_least() {
        // Four pictures: it begins six before the front, which is the third of them.
        let (few, now) = called(3);
        assert_eq!(in_the_middle(&few, now), Some(Shows::Terminal(2)));
        // Twelve pictures spin twelve: it begins on the front, and three quarters of the way are nine pictures.
        let (many, now) = called(11);
        assert_eq!(in_the_middle(&many, now), Some(Shows::Front));
        let halfway = now + Duration::from_millis(625);
        assert_eq!(in_the_middle(&many, halfway), Some(Shows::Terminal(9)));
        // Alone the front rolls by six times: after three quarters of the way it is half a picture from the middle.
        let (alone, now) = called(0);
        assert_eq!(in_the_middle(&alone, now), Some(Shows::Front));
        let rolling = alone.cards(&STAGE, now + Duration::from_millis(625));
        assert_eq!((rolling.len(), rolling[0].away.abs()), (1, 0.5));
    }

    #[test]
    fn a_turn_during_the_flight_is_taken_and_the_flight_goes_on() {
        let (mut drum, now) = called(3);
        let ms = |ms| now + Duration::from_millis(ms);
        drum.step(1, ms(400));
        assert_eq!(drum.chosen(), Some(Shows::Terminal(1)));
        assert!(drum.flies(ms(700)) && drum.moves(ms(700)));
        assert!(
            drum.cards(&STAGE, ms(700))
                .iter()
                .all(|card| card.flown.is_some())
        );
        assert_eq!(
            in_the_middle(&drum, ms(700)),
            Some(Shows::Terminal(1)),
            "220 ms after the key"
        );
        assert!(!drum.moves(ms(1_250)));
    }

    #[test]
    fn a_drum_that_was_not_called_does_not_fly() {
        let (drum, now) = drum(&[1, 2, 3], 2).unwrap();
        assert_eq!(
            (drum.flies(now), drum.come(now), drum.is_called()),
            (false, 1.0, false)
        );
        assert!(
            drum.cards(&STAGE, now)
                .iter()
                .all(|card| card.flown.is_none())
        );
    }

    #[test]
    fn a_picture_in_flight_is_shrunk_about_the_middle_of_the_drum_and_moved_with_it() {
        let tilt = Tilt {
            middle: [1_000.0, 500.0],
            angle: 0.5,
            deep: 600.0,
            eye: 2_000.0,
        };
        let card = |flown| Card {
            shows: Shows::Front,
            away: 0.0,
            solid: 1.0,
            tilt,
            flown,
        };
        assert_eq!(card(None).seen(), ([0.0, 0.0], 1.0, tilt));
        let flown = Flown {
            scale: 0.5,
            middle: [100.0, 50.0],
        };
        let small = Tilt {
            middle: [100.0, 50.0],
            angle: 0.5,
            deep: 300.0,
            eye: 1_000.0,
        };
        assert_eq!(card(Some(flown)).seen(), ([-400.0, -200.0], 0.5, small));
        // A point of the picture is seen half as far from the middle of the drum, wherever that is.
        let (at, scale, seen) = card(Some(flown)).seen();
        let point = [1_200.0, 700.0];
        let rests = tilt.seen([point[0] - 1_000.0, point[1] - 500.0]);
        let layer = [at[0] + point[0] * scale, at[1] + point[1] * scale];
        let flies = seen.seen([layer[0] - 100.0, layer[1] - 50.0]);
        assert!((flies[0] - (100.0 + (rests[0] - 1_000.0) / 2.0)).abs() < 0.01);
        assert!((flies[1] - (50.0 + (rests[1] - 500.0) / 2.0)).abs() < 0.01);
    }
}
