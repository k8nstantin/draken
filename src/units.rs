//! From measures to whole numbers: the only place where a fraction is cut to a pixel or a place in a list.

use std::time::Duration;

/// The largest whole number an `f32` holds exactly. constant: a property of the type.
const EXACT_MOST: f32 = 16_777_216.0;

/// The nearest whole number; below zero, or not a number, is 0.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is held between 0 and a number that fits"
)]
pub fn whole(value: f32) -> u32 {
    value.round().clamp(0.0, EXACT_MOST) as u32
}

/// The whole number below; below zero, or not a number, is 0.
#[must_use]
pub fn floor(value: f32) -> usize {
    whole(value.floor()) as usize
}

/// A count as a measure.
#[must_use]
pub fn measure(count: usize) -> f32 {
    count as f32
}

/// A wave between -1 and 1; `turns_ms` is what one radian takes. Right after a month as after a second.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a sine lies between -1 and 1"
)]
pub fn wave(time: Duration, turns_ms: f64) -> f32 {
    (time.as_secs_f64() * 1_000.0 / turns_ms).sin() as f32
}

/// How far a stretch that begins again and again is through, from 0 up to 1.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "a remainder below 1")]
pub fn cycle(time: Duration, length_ms: f64) -> f32 {
    (time.as_secs_f64() * 1_000.0 / length_ms).fract() as f32
}

/// How many times a stretch has begun again, for picking something at random each time.
#[must_use]
pub fn beat(time: Duration, length_ms: f64) -> u32 {
    turns(time.as_secs_f64() * 1_000.0 / length_ms)
}

/// How many whole turns these are, beginning again after a million.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a remainder that fits and is not negative"
)]
pub fn turns(so_far: f64) -> u32 {
    (so_far % 1_000_000.0) as u32
}

/// How far a stretch of time is through, from 0 to 1; a stretch of no length is through at once.
#[must_use]
pub fn share(passed: Duration, whole: Duration) -> f32 {
    if whole.is_zero() {
        1.0
    } else {
        (passed.as_secs_f32() / whole.as_secs_f32()).clamp(0.0, 1.0)
    }
}

/// A number from 0 up to 1 that looks like chance and is the same for the same two inputs.
#[must_use]
pub fn scatter(first: u32, second: u32) -> f32 {
    let mut mixed = first.wrapping_mul(0x9e37_79b1) ^ second.wrapping_mul(0x85eb_ca77);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297a_2d39);
    ((mixed ^ (mixed >> 15)) >> 8) as f32 / EXACT_MOST
}

/// A number of the window's in Draken's own width.
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "a place in a window has far fewer digits than either holds"
)]
pub const fn narrow(value: f64) -> f32 {
    value as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_numbers_never_wrap() {
        assert_eq!(whole(2.5), 3);
        assert_eq!(whole(-7.0), 0);
        assert_eq!(whole(f32::NAN), 0);
        assert_eq!(whole(f32::INFINITY), 16_777_216);
        assert_eq!(floor(2.99), 2);
    }

    #[test]
    fn a_share_stays_between_none_and_all() {
        let ms = Duration::from_millis;
        assert!((share(ms(50), ms(200)) - 0.25).abs() < 1e-6);
        assert!((share(ms(900), ms(200)) - 1.0).abs() < 1e-6);
        assert!((share(ms(0), ms(0)) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn scatter_is_even_and_repeatable() {
        let values: Vec<f32> = (0..1000).map(|n| scatter(n, 3)).collect();
        assert!(values.iter().all(|value| (0.0..1.0).contains(value)));
        let mean = values.iter().sum::<f32>() / 1000.0;
        assert!((0.45..0.55).contains(&mean), "{mean}");
        assert_eq!(scatter(5, 9).to_bits(), scatter(5, 9).to_bits());
    }
}
