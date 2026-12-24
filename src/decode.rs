//! New letters flicker as katakana before they settle. Only the picture flickers: the text is the real one all along.

use std::time::{Duration, Instant};

use crate::units::{floor, scatter};

/// The half-width katakana and digits of the rain and of letters that have not settled.
const KATAKANA: [char; 66] = [
    'ｦ', 'ｱ', 'ｲ', 'ｳ', 'ｴ', 'ｵ', 'ｶ', 'ｷ', 'ｸ', 'ｹ', 'ｺ', 'ｻ', 'ｼ', 'ｽ', 'ｾ', 'ｿ', 'ﾀ', 'ﾁ', 'ﾂ',
    'ﾃ', 'ﾄ', 'ﾅ', 'ﾆ', 'ﾇ', 'ﾈ', 'ﾉ', 'ﾊ', 'ﾋ', 'ﾌ', 'ﾍ', 'ﾎ', 'ﾏ', 'ﾐ', 'ﾑ', 'ﾒ', 'ﾓ', 'ﾔ', 'ﾕ',
    'ﾖ', 'ﾗ', 'ﾘ', 'ﾙ', 'ﾚ', 'ﾛ', 'ﾜ', 'ﾝ', 'ｧ', 'ｨ', 'ｩ', 'ｪ', 'ｫ', 'ｬ', 'ｭ', 'ｮ', 'ｯ', 'ｰ', '0',
    '1', '2', '3', '4', '5', '6', '7', '8', '9',
];

/// How often a flickering letter changes: this many times while it settles. constant: the look of the effect.
const CHANGES: f32 = 4.0;

/// One of the letters of the rain.
#[must_use]
pub fn katakana(seed: u32) -> char {
    KATAKANA
        .get(floor(scatter(seed, 77) * 66.0))
        .copied()
        .unwrap_or('0')
}

/// What decides whether new letters flicker.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    /// How long they flicker.
    pub lasts: Duration,
    /// Above this many at once none does.
    pub most: usize,
    /// Whether they may at all: not in a full-screen program and not just after a key.
    pub allowed: bool,
}

/// The letters of one screen that have not settled.
#[derive(Debug, Clone, Default)]
pub struct Decode {
    born: Vec<Option<Instant>>,
    last: Option<Instant>,
}

impl Decode {
    /// Takes note of a new screen: `fresh` are the places of its new letters, `up` how many places the rest moved.
    pub fn note(&mut self, size: usize, up: usize, fresh: &[usize], now: Instant, rules: Rules) {
        if up > 0 && self.born.len() == size {
            self.born.drain(..up.min(size));
        } else if self.born.len() != size {
            self.born.clear();
        }
        self.born.resize(size, None);
        let flickers = rules.allowed && fresh.len() <= rules.most && !rules.lasts.is_zero();
        for place in fresh {
            if let Some(born) = self.born.get_mut(*place) {
                *born = flickers.then_some(now);
            }
        }
        if flickers && !fresh.is_empty() {
            self.last = Some(now);
        }
    }

    /// Whether any letter still flickers.
    #[must_use]
    pub fn moves(&self, now: Instant, lasts: Duration) -> bool {
        self.last
            .is_some_and(|last| now.saturating_duration_since(last) < lasts)
    }

    /// What is shown at a place instead of its letter, while it flickers.
    #[must_use]
    pub fn shown(&self, place: usize, now: Instant, lasts: Duration) -> Option<char> {
        let age = now.saturating_duration_since((*self.born.get(place)?)?);
        let seed = u32::try_from(place).unwrap_or(0);
        // Each letter settles at its own moment, the last of them at the end.
        if age >= lasts.mul_f32(0.4 + 0.6 * scatter(seed, 5)) {
            return None;
        }
        let change = floor(age.as_secs_f32() / lasts.as_secs_f32() * CHANGES);
        Some(katakana(
            seed.wrapping_mul(31)
                .wrapping_add(u32::try_from(change).unwrap_or(0)),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LASTS: Duration = Duration::from_millis(120);
    const RULES: Rules = Rules {
        lasts: LASTS,
        most: 3,
        allowed: true,
    };

    #[test]
    fn new_letters_flicker_and_then_settle() {
        let now = Instant::now();
        let mut decode = Decode::default();
        decode.note(10, 0, &[4, 5], now, RULES);
        assert!(decode.shown(4, now, LASTS).is_some());
        assert_eq!(decode.shown(6, now, LASTS), None);
        assert!(decode.moves(now, LASTS));
        assert_eq!(decode.shown(4, now + LASTS, LASTS), None);
        assert!(!decode.moves(now + LASTS, LASTS));
    }

    #[test]
    fn a_flood_a_full_screen_program_and_typing_do_not_flicker() {
        let now = Instant::now();
        let mut decode = Decode::default();
        decode.note(10, 0, &[1, 2, 3, 4], now, RULES);
        assert_eq!(decode.shown(1, now, LASTS), None);
        decode.note(
            10,
            0,
            &[1],
            now,
            Rules {
                allowed: false,
                ..RULES
            },
        );
        assert_eq!(decode.shown(1, now, LASTS), None);
        assert!(!decode.moves(now, LASTS));
        decode.note(10, 0, &[1, 2, 3], now, RULES);
        assert!(
            decode.shown(1, now, LASTS).is_some(),
            "as many as the limit do"
        );
    }

    #[test]
    fn what_flickers_moves_with_its_row() {
        let now = Instant::now();
        let mut decode = Decode::default();
        decode.note(10, 0, &[7], now, RULES);
        decode.note(10, 5, &[], now, RULES);
        assert!(decode.shown(2, now, LASTS).is_some());
        assert_eq!(decode.shown(7, now, LASTS), None);
        decode.note(20, 0, &[], now, RULES);
        assert_eq!(
            decode.shown(2, now, LASTS),
            None,
            "another size starts anew"
        );
    }

    #[test]
    fn the_letters_of_the_rain_are_all_reached() {
        let seen: std::collections::BTreeSet<char> = (0..5_000).map(katakana).collect();
        assert_eq!(seen.len(), 66);
    }
}
