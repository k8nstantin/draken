//! When the next frame is drawn: the wait after every way a turn can end, in one function.

use std::time::{Duration, Instant};

use crate::config::Config;

/// What the operator can see of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Nothing: hidden, minimised or covered.
    Not,
    /// It shows, but another app is in front.
    Behind,
    /// It is the app in front.
    InFront,
}

impl Seen {
    /// What counts for the window over the screen: an open drum lies over every other window, so it is paced as a
    /// window in front whichever app has the keys.
    #[must_use]
    pub const fn with_drum(self, is_open: bool) -> Self {
        if is_open { Self::InFront } else { self }
    }
}

/// What moves by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Nothing.
    Still,
    /// Rain, or a monster.
    Slow,
    /// A fade, a dissolve, a flicker, a streak or a jolt.
    Quick,
}

/// Everything the wait depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// What the operator can see.
    pub seen: Seen,
    /// How many frames failed in a row.
    pub failures: u32,
    /// Whether something changed that no frame shows yet: a key, a new size, output, a mood.
    pub changed: bool,
    /// What moves by itself.
    pub motion: Motion,
}

/// How long after the last frame the next one is due; `None` is not before something happens.
#[must_use]
pub fn wait(state: State, config: &Config) -> Option<Duration> {
    if state.seen == Seen::Not {
        return None;
    }
    if state.failures > 0 {
        return Some(after_failures(
            state.failures,
            config.frame_retry_secs,
            config.frame_retry_max_secs,
        ));
    }
    match (state.seen, state.changed, state.motion) {
        (Seen::Not, _, _) | (Seen::Behind, false, _) | (Seen::InFront, false, Motion::Still) => {
            None
        }
        (Seen::Behind, true, _) => Some(gap(config.unfocused_fps)),
        (Seen::InFront, true, _) | (Seen::InFront, false, Motion::Quick) => {
            Some(gap(config.fps_max))
        }
        (Seen::InFront, false, Motion::Slow) => Some(gap(config.effects_fps.min(config.fps_max))),
    }
}

/// The time between two frames at so many a second.
#[must_use]
pub fn gap(fps: u32) -> Duration {
    Duration::from_secs(1) / fps.max(1) // constant: a second, the unit of the parameter
}

/// The wait after so many failures in a row: the first wait, doubled each time, up to the longest.
#[must_use]
pub fn after_failures(failures: u32, first: Duration, longest: Duration) -> Duration {
    let doublings = failures.saturating_sub(1).min(31);
    first.saturating_mul(1 << doublings).min(longest)
}

/// The earlier of two moments, where `None` is never.
#[must_use]
pub fn sooner(one: Option<Instant>, other: Option<Instant>) -> Option<Instant> {
    match (one, other) {
        (Some(one), Some(other)) => Some(one.min(other)),
        (one, other) => one.or(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_SEEN: [Seen; 3] = [Seen::Not, Seen::Behind, Seen::InFront];
    const ALL_MOTION: [Motion; 3] = [Motion::Still, Motion::Slow, Motion::Quick];

    fn ms(state: State) -> Option<u128> {
        wait(state, &Config::default()).map(|wait| wait.as_millis())
    }

    #[test]
    fn every_line_of_the_table_of_waits() {
        let state = |seen, changed, motion| State {
            seen,
            failures: 0,
            changed,
            motion,
        };
        for motion in ALL_MOTION {
            for changed in [false, true] {
                assert_eq!(ms(state(Seen::Not, changed, motion)), None);
            }
            assert_eq!(ms(state(Seen::Behind, true, motion)), Some(100));
            assert_eq!(ms(state(Seen::Behind, false, motion)), None);
            assert_eq!(ms(state(Seen::InFront, true, motion)), Some(16));
        }
        assert_eq!(ms(state(Seen::InFront, false, Motion::Quick)), Some(16));
        assert_eq!(ms(state(Seen::InFront, false, Motion::Slow)), Some(33));
        assert_eq!(ms(state(Seen::InFront, false, Motion::Still)), None);
    }

    #[test]
    fn an_open_drum_is_paced_as_a_window_in_front_whoever_has_the_keys() {
        for seen in ALL_SEEN {
            assert_eq!(seen.with_drum(true), Seen::InFront);
            assert_eq!(seen.with_drum(false), seen, "the map alone changes nothing");
        }
        // The drum turns behind another app as fast as in front, and not at the pace of a window behind.
        let turning = |seen: Seen| State {
            seen,
            failures: 0,
            changed: false,
            motion: Motion::Quick,
        };
        assert_eq!(ms(turning(Seen::Behind)), None);
        assert_eq!(ms(turning(Seen::Behind.with_drum(true))), Some(16));
        assert_eq!(ms(turning(Seen::Not.with_drum(true))), Some(16));
    }

    #[test]
    fn no_combination_draws_without_a_wait() {
        for seen in ALL_SEEN {
            for motion in ALL_MOTION {
                for (changed, failures) in [(false, 0), (true, 0), (false, 1), (true, 9)] {
                    let wait = wait(
                        State {
                            seen,
                            failures,
                            changed,
                            motion,
                        },
                        &Config::default(),
                    );
                    assert!(
                        wait.is_none_or(|wait| wait >= Duration::from_millis(16)),
                        "{seen:?} {motion:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn what_keeps_failing_is_tried_ever_more_rarely() {
        let waits: Vec<u64> = (1..=7)
            .map(|failures| {
                let state = State {
                    seen: Seen::InFront,
                    failures,
                    changed: true,
                    motion: Motion::Quick,
                };
                wait(state, &Config::default()).unwrap().as_secs()
            })
            .collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30]);
        assert_eq!(
            after_failures(u32::MAX, Duration::from_secs(1), Duration::from_secs(30)).as_secs(),
            30
        );
    }

    #[test]
    fn a_failing_hidden_window_waits_for_an_event() {
        let state = State {
            seen: Seen::Not,
            failures: 3,
            changed: true,
            motion: Motion::Quick,
        };
        assert_eq!(ms(state), None);
    }

    #[test]
    fn rain_is_never_faster_than_the_most_frames() {
        let config = Config {
            fps_max: 10,
            ..Config::default()
        };
        let state = State {
            seen: Seen::InFront,
            failures: 0,
            changed: false,
            motion: Motion::Slow,
        };
        assert_eq!(wait(state, &config).unwrap().as_millis(), 100);
    }

    #[test]
    fn the_sooner_of_two_moments_where_none_is_never() {
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        assert_eq!(sooner(Some(later), Some(now)), Some(now));
        assert_eq!(sooner(None, Some(later)), Some(later));
        assert_eq!(sooner(None, None), None);
    }
}
