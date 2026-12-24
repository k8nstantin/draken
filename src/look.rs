//! How one terminal looks: its colours, how solid they are, and how they fade from one value to the next.

use std::time::{Duration, Instant};

use crate::config::Kind;
use crate::store::Cut;
use crate::theme::Colour;
use crate::units::share;

/// The parameters each terminal has its own value of. constant: what `Look` and `Print` hold.
pub const WORN: [&str; 6] = [
    "letters",
    "background",
    "monster",
    "letters_opacity",
    "background_opacity",
    "font_size",
];

/// How solid something is, from 0 to 1, on its way from one value to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    from: f32,
    to: f32,
    since: Option<Instant>,
    /// The last value that was not solid: where a flip goes.
    clear: f32,
}

impl Level {
    /// A level that rests at a value; a flip from solid goes to `clear`.
    #[must_use]
    pub fn at(value: f32, clear: f32) -> Self {
        let value = value.clamp(0.0, 1.0);
        let clear = if value < 1.0 {
            value
        } else {
            clear.clamp(0.0, 1.0)
        };
        Self {
            from: value,
            to: value,
            since: None,
            clear,
        }
    }

    /// Where it is going.
    #[must_use]
    pub const fn target(&self) -> f32 {
        self.to
    }

    /// Where it is now.
    #[must_use]
    pub fn now(&self, now: Instant, fade: Duration) -> f32 {
        let Some(since) = self.since else {
            return self.to;
        };
        let part = share(now.saturating_duration_since(since), fade);
        self.from + (self.to - self.from) * part * (2.0 - part)
    }

    /// Whether it still moves.
    #[must_use]
    pub fn moves(&self, now: Instant, fade: Duration) -> bool {
        self.since
            .is_some_and(|since| now.saturating_duration_since(since) < fade)
    }

    /// Solid, or back to the last value that was not.
    pub fn flip(&mut self, now: Instant, fade: Duration) {
        self.go(if self.to < 1.0 { 1.0 } else { self.clear }, now, fade);
    }

    /// One step, held between nothing and solid.
    pub fn step(&mut self, by: f32, now: Instant, fade: Duration) {
        self.go(self.to + by, now, fade);
    }

    /// Goes to a value from wherever it is.
    pub fn go(&mut self, to: f32, now: Instant, fade: Duration) {
        // Steps of a tenth do not add up exactly: a value this close to an end is the end.
        let to = (to.clamp(0.0, 1.0) * 1_000.0).round() / 1_000.0;
        self.from = self.now(now, fade);
        self.to = to;
        self.since = Some(now);
        if to < 1.0 {
            self.clear = to;
        }
    }
}

/// How one terminal looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The colour of its letters, its rain and its monster.
    pub letters: Colour,
    /// The colour of its background.
    pub background: Colour,
    /// How solid the letters are.
    pub letters_level: Level,
    /// How solid the background is.
    pub background_level: Level,
    /// Who lives at its prompt.
    pub monster: Kind,
}

/// What tells one terminal from another at a glance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// The colour of its letters.
    pub letters: Colour,
    /// Its monster.
    pub monster: Kind,
}

/// The themes a split can begin with: one for each colour. The last monster goes with the first colour, and from the
/// second colour on the monsters begin with the first one.
#[must_use]
pub fn themes(colours: &[Colour], monsters: &[Kind]) -> Vec<Theme> {
    let monsters = monsters.last().into_iter().chain(monsters.iter().cycle());
    let pairs = colours.iter().zip(monsters);
    pairs
        .map(|(letters, monster)| Theme {
            letters: *letters,
            monster: *monster,
        })
        .collect()
}

impl Look {
    /// This look with the colour and the monster of a theme.
    #[must_use]
    pub const fn with(self, theme: Theme) -> Self {
        Self {
            letters: theme.letters,
            monster: theme.monster,
            ..self
        }
    }
}

/// The letters of a terminal, or those of Draken itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Print {
    /// Their size in points.
    pub points: f32,
    /// Their size as the letter store knows it.
    pub cut: Cut,
    /// The size of a cell in pixels.
    pub cell: [f32; 2],
}

/// The one after `current` in a list, the first after the last or when it is not in the list.
#[must_use]
pub fn after<T: Copy + PartialEq>(list: &[T], current: T) -> T {
    let next = list
        .iter()
        .position(|item| *item == current)
        .and_then(|at| list.get(at + 1));
    next.or(list.first()).copied().unwrap_or(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FADE: Duration = Duration::from_millis(100);

    fn near(value: f32, wanted: f32) {
        assert!((value - wanted).abs() < 1e-3, "{value} is not {wanted}");
    }

    #[test]
    fn a_flip_goes_to_solid_and_back_to_the_last_clear_value() {
        let now = Instant::now();
        let mut level = Level::at(0.38, 0.0);
        level.flip(now, FADE);
        near(level.target(), 1.0);
        level.flip(now, FADE);
        near(level.target(), 0.38);
        let mut solid = Level::at(1.0, 0.0);
        solid.flip(now, FADE);
        near(solid.target(), 0.0);
        solid.flip(now, FADE);
        near(solid.target(), 1.0);
    }

    #[test]
    fn steps_end_at_nothing_and_at_solid() {
        let now = Instant::now();
        let mut level = Level::at(0.35, 0.0);
        for _ in 0..20 {
            level.step(-0.1, now, FADE);
            assert!((0.0..=1.0).contains(&level.target()));
        }
        near(level.target(), 0.0);
        for _ in 0..20 {
            level.step(0.1, now, FADE);
        }
        assert_eq!(level.target().to_bits(), 1.0_f32.to_bits());
        level.flip(now, FADE);
        near(level.target(), 0.9);
    }

    #[test]
    fn a_fade_takes_its_time_and_ends() {
        let start = Instant::now();
        let mut level = Level::at(0.0, 0.0);
        level.go(1.0, start, FADE);
        near(level.now(start, FADE), 0.0);
        near(level.now(start + FADE / 2, FADE), 0.75);
        near(level.now(start + FADE, FADE), 1.0);
        assert!(level.moves(start + FADE / 2, FADE));
        assert!(!level.moves(start + FADE, FADE));
        near(level.now(start, Duration::ZERO), 1.0);
    }

    #[test]
    fn a_fade_turned_around_starts_from_where_it_is() {
        let start = Instant::now();
        let mut level = Level::at(0.0, 0.0);
        level.go(1.0, start, FADE);
        level.go(0.0, start + FADE / 2, FADE);
        near(level.now(start + FADE / 2, FADE), 0.75);
        near(level.now(start + FADE * 2, FADE), 0.0);
    }

    #[test]
    fn a_list_is_gone_through_and_begins_again() {
        assert_eq!(after(&[1, 2, 3], 2), 3);
        assert_eq!(after(&[1, 2, 3], 3), 1);
        assert_eq!(after(&[1, 2, 3], 9), 1);
        assert_eq!(after(&[], 9), 9);
    }

    #[test]
    fn each_colour_makes_a_theme_and_the_last_monster_goes_with_the_first() {
        let colours = [1, 2, 3, 4].map(Colour::hex);
        let monsters = [Kind::Slime, Kind::Fang, Kind::Squid];
        let pairs = |monsters: &[Kind]| {
            let all = themes(&colours, monsters).into_iter();
            all.map(|theme| (theme.letters, theme.monster))
                .collect::<Vec<_>>()
        };
        let [one, two, three, four] = colours;
        assert_eq!(
            pairs(&monsters),
            [
                (one, Kind::Squid),
                (two, Kind::Slime),
                (three, Kind::Fang),
                (four, Kind::Squid)
            ]
        );
        assert_eq!(pairs(&[]), []);
    }
}
