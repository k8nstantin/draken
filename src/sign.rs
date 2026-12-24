//! The sign after the monster at the prompt: three letters of the rain that never stand still.

use std::time::Duration;

use crate::decode::katakana;
use crate::mood::Mood;
use crate::prompt::ARROWS;
use crate::theme::Colour;
use crate::units::{beat, cycle};

/// How long each letter stays when nothing hurries it. constant: as in the preview, each at its own pace
const CALM_MS: [f64; ARROWS] = [900.0, 1_230.0, 1_560.0];
/// How long a letter stays while the operator types. constant: as in the preview
const TYPING_MS: f64 = 90.0;
/// How long a letter stays while an agent waits for the operator. constant: as in the preview
const CALLING_MS: f64 = 160.0;
/// How much later each letter turns than the one before it. constant: as in the preview
const LATER: Duration = Duration::from_millis(410); // constant: no two of them turn together
/// The share of its stay in which a letter is new, and bright. constant: as in the preview
const NEW: f32 = 0.25;
/// What the letters read after a failure: "dame", Japanese for no good.
const NO_GOOD: [char; ARROWS] = ['ﾀ', 'ﾞ', 'ﾒ'];

/// One letter of the sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rune {
    /// The letter.
    pub char: char,
    /// Its colour.
    pub ink: Colour,
    /// Whether it is mirrored, as the letters of the rain are.
    pub mirrored: bool,
}

/// The letters of the sign, from the monster to the cursor. The same time gives the same letters.
#[must_use]
pub fn runes(mood: Mood, time: Duration, own: Colour) -> [Rune; ARROWS] {
    if mood == Mood::Failed {
        return NO_GOOD.map(|char| Rune {
            char,
            ink: Colour::ALARM,
            mirrored: false,
        });
    }
    let mut place = 0;
    CALM_MS.map(|calm| {
        let stay = match mood {
            Mood::Typing => TYPING_MS,
            Mood::NeedsYou => CALLING_MS,
            Mood::Ready | Mood::Working | Mood::Done | Mood::Failed | Mood::Asleep => calm,
        };
        let time = time + LATER * place;
        // Any odd number keeps the three from going through the same letters one after another.
        let char = katakana(beat(time, stay).wrapping_add(place * 1_017));
        place += 1;
        let white = if cycle(time, stay) < NEW { 1.0 } else { 0.25 };
        Rune {
            char,
            ink: own.toward(Colour::WHITE, white),
            mirrored: true,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: Colour = Colour::hex(0x00_ff_41);

    fn letters(mood: Mood, ms: u64) -> [char; ARROWS] {
        runes(mood, Duration::from_millis(ms), GREEN).map(|rune| rune.char)
    }

    /// How often one of the letters turned within ten seconds.
    fn turns(mood: Mood) -> usize {
        let seen: Vec<_> = (0..1_000).map(|step| letters(mood, step * 10)).collect();
        seen.windows(2)
            .map(|two| (0..ARROWS).filter(|at| two[0][*at] != two[1][*at]).count())
            .sum()
    }

    #[test]
    fn the_letters_turn_more_often_when_something_is_up() {
        let (ready, calling, typing) = (
            turns(Mood::Ready),
            turns(Mood::NeedsYou),
            turns(Mood::Typing),
        );
        assert!(ready > 15, "they never stand still: {ready}");
        assert!(
            ready * 2 < calling && calling * 3 < typing * 2,
            "{ready} {calling} {typing}"
        );
        for quiet in [Mood::Done, Mood::Asleep] {
            assert_eq!(turns(quiet), ready, "{quiet:?}");
        }
    }

    #[test]
    fn the_letters_are_of_the_rain_and_mirrored() {
        for step in 0..500 {
            for rune in runes(Mood::Typing, Duration::from_millis(step * 37), GREEN) {
                assert!(rune.mirrored);
                assert!(
                    ('ｦ'..='ﾝ').contains(&rune.char) || rune.char.is_ascii_digit(),
                    "{}",
                    rune.char
                );
            }
        }
    }

    #[test]
    fn the_same_time_gives_the_same_letters() {
        let at = Duration::from_millis(12_345);
        assert_eq!(runes(Mood::Ready, at, GREEN), runes(Mood::Ready, at, GREEN));
    }

    #[test]
    fn after_a_failure_they_stand_still_and_say_so() {
        for step in 0..100 {
            let runes = runes(Mood::Failed, Duration::from_millis(step * 97), GREEN);
            assert_eq!(runes.map(|rune| rune.char), ['ﾀ', 'ﾞ', 'ﾒ']);
            assert!(
                runes
                    .iter()
                    .all(|rune| rune.ink == Colour::ALARM && !rune.mirrored)
            );
        }
    }

    #[test]
    fn a_new_letter_is_bright_for_a_moment() {
        let ink = |ms| runes(Mood::Ready, Duration::from_millis(ms), GREEN)[0].ink;
        assert_eq!(ink(10), Colour::WHITE);
        assert_eq!(ink(500), GREEN.toward(Colour::WHITE, 0.25));
    }
}
