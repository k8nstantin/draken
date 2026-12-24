//! The digital rain: where every drop is at a moment, and which letters it is made of.

use std::time::Duration;

use crate::units::{floor, measure, scatter, turns, whole};

/// The rows a drop falls in a second: the slowest, and what the fastest has on top. constant: the look of the rain.
const FALL: (f32, f32) = (3.3, 6.0);
/// The letters of a drop: the shortest, and what the longest has on top. constant: the look of the rain.
const LENGTH: (f32, f32) = (6.0, 12.0);
/// How often in a second a letter of the rain turns into another. constant: the look of the rain.
const TURNS: f64 = 2.5;
/// How much quicker the rain is at most while much output arrives. constant: the look of the rain.
const QUICKEST: f32 = 4.0;

/// The rain's own time: it runs faster while much output arrives.
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    seconds: f64,
    quickness: f32,
}

impl Clock {
    /// Moves on by the time since the last frame, in which this share of the screen became new.
    pub fn advance(&mut self, passed: Duration, fresh: f32) {
        // A window that was hidden for an hour does not jump an hour.
        let passed = passed.min(Duration::from_millis(250)).as_secs_f32(); // constant: a jump the eye does not see
        let wanted = fresh.clamp(0.0, 1.0).sqrt();
        self.quickness += (wanted - self.quickness) * (passed * 4.0).min(1.0);
        self.seconds += f64::from(passed * (1.0 + (QUICKEST - 1.0) * self.quickness));
    }

    /// How many times as fast as usual the rain falls.
    #[must_use]
    pub fn speed(&self) -> f32 {
        1.0 + (QUICKEST - 1.0) * self.quickness
    }
}

/// One letter of the rain.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letter {
    /// Its column.
    pub column: usize,
    /// Its row.
    pub row: usize,
    /// How bright it is; above 1 it is the head of a drop.
    pub light: f32,
    /// Which letter it is.
    pub seed: u32,
}

/// Every letter of the rain over so many columns and rows. `amount` from 0 to 1 is how many columns have a drop.
pub fn letters(
    clock: Clock,
    columns: usize,
    rows: usize,
    amount: f32,
    seed: u32,
) -> impl Iterator<Item = Letter> {
    let dense = 0.35 + 0.65 * amount;
    (0..if amount > 0.0 { columns } else { 0 }).flat_map(move |column| {
        let id = whole(measure(column)).wrapping_add(seed.wrapping_mul(977));
        let length = LENGTH.0 + (scatter(id, 9) * LENGTH.1).floor();
        let head = if scatter(id, 5) <= dense {
            head(clock, id, measure(rows), length)
        } else {
            -1.0
        };
        let turn = turn(clock, id);
        (0..floor(length)).filter_map(move |behind| {
            let row = head.floor() - measure(behind);
            if row < 0.0 || row >= measure(rows) || head < 0.0 {
                return None;
            }
            let light = if behind == 0 {
                1.4
            } else {
                (1.0 - measure(behind) / length) * 0.75
            };
            let letter = whole(row)
                .wrapping_mul(7)
                .wrapping_add(id.wrapping_mul(31))
                .wrapping_add(turn);
            Some(Letter {
                column,
                row: floor(row),
                light,
                seed: letter,
            })
        })
    })
}

/// The row the head of a column's drop is on; it runs past the last row until its tail has gone too.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the remainder of a division by a small number"
)]
fn head(clock: Clock, id: u32, rows: f32, length: f32) -> f32 {
    let fall = FALL.0 + FALL.1 * scatter(id, 1);
    let span = rows + length + scatter(id, 4) * rows;
    let start = scatter(id, 2) * span;
    ((clock.seconds * f64::from(fall) + f64::from(start)) % f64::from(span)) as f32
}

/// How many times the letters of a column have turned.
fn turn(clock: Clock, id: u32) -> u32 {
    turns(clock.seconds * TURNS + f64::from(scatter(id, 6)) * 9.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: f64, amount: f32) -> Vec<Letter> {
        letters(
            Clock {
                seconds,
                quickness: 0.0,
            },
            80,
            24,
            amount,
            1,
        )
        .collect()
    }

    #[test]
    fn the_rain_is_the_same_for_the_same_time_and_seed() {
        assert_eq!(at(12.5, 0.45), at(12.5, 0.45));
        assert_ne!(at(12.5, 0.45), at(13.5, 0.45));
        let other: Vec<_> = letters(
            Clock {
                seconds: 12.5,
                quickness: 0.0,
            },
            80,
            24,
            0.45,
            2,
        )
        .collect();
        assert_ne!(at(12.5, 0.45), other);
    }

    #[test]
    fn every_letter_is_on_the_screen() {
        for second in 0..200 {
            for letter in at(f64::from(second) * 3.7, 1.0) {
                assert!(
                    letter.column < 80
                        && letter.row < 24
                        && letter.light > 0.0
                        && letter.light < 1.5
                );
            }
        }
    }

    #[test]
    fn more_rain_is_more_letters_and_none_is_none() {
        let count = |amount| {
            (0..50)
                .map(|second| at(f64::from(second), amount).len())
                .sum::<usize>()
        };
        assert_eq!(count(0.0), 0);
        assert!(count(0.2) < count(0.6) && count(0.6) < count(1.0));
    }

    #[test]
    fn output_quickens_the_rain_and_quiet_calms_it() {
        let mut clock = Clock::default();
        for _ in 0..120 {
            clock.advance(Duration::from_millis(16), 1.0);
        }
        assert!(
            clock.speed() > 3.9 && clock.speed() <= 4.0,
            "{}",
            clock.speed()
        );
        for _ in 0..300 {
            clock.advance(Duration::from_millis(16), 0.0);
        }
        assert!(clock.speed() < 1.01);
    }

    #[test]
    fn a_long_pause_is_not_caught_up() {
        let mut clock = Clock::default();
        clock.advance(Duration::from_secs(3600), 0.0);
        assert!(clock.seconds < 0.3);
        clock.advance(Duration::ZERO, 1.0);
        assert!(clock.seconds < 0.3);
    }

    #[test]
    fn a_month_of_rain_still_falls() {
        let (one, other) = (at(2_600_000.0, 1.0), at(2_600_000.5, 1.0));
        assert!(!one.is_empty());
        assert_ne!(one, other);
    }
}
