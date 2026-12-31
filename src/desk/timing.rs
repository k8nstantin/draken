//! When the desk wants its next turn, and when the next frame is due.

use std::time::Instant;

use super::Desk;
use crate::mood::Mood;
use crate::pace::{Motion, Seen, State, sooner, wait};
use crate::stack::Number;

impl Desk {
    /// When the desk wants its next turn, if nothing happens before.
    #[must_use]
    pub fn next(&self, now: Instant) -> Option<Instant> {
        let moods = self
            .terminals
            .values()
            .filter_map(|one| one.moods.changes_at(now, &self.config));
        let leaving = self.leaving.iter().map(|one| one.until);
        [
            self.frame_at(now),
            self.over_at(now),
            self.drum().and_then(crate::turn::Drum::takes_at),
            self.over.drum.as_ref().and_then(|open| open.closes),
            self.notice.as_ref().map(|(_, until)| *until),
            self.lanes.late_at(),
            self.due.check,
            self.due.save,
            self.due.prune,
            self.due.exit,
            self.due.key,
            self.pointer.rests,
            self.idle_at(),
            moods.min(),
            leaving.min(),
        ]
        .into_iter()
        .fold(None, sooner)
    }

    /// When the rain takes over, if no key comes before.
    pub(super) fn idle_at(&self) -> Option<Instant> {
        let after = self.config.idle_rain_secs;
        let may = self.seen == Seen::InFront
            && self.idle.is_none()
            && !after.is_zero()
            && !self.terminals.is_empty();
        may.then(|| self.last_input + after)
    }

    pub(super) fn moods(&self, now: Instant) -> Vec<(Number, Mood)> {
        self.terminals
            .iter()
            .map(|(number, one)| (*number, one.mood(now, &self.config)))
            .collect()
    }

    /// When the next frame is due.
    pub(super) fn frame_at(&self, now: Instant) -> Option<Instant> {
        self.canvas.as_ref()?;
        let state = State {
            seen: self.seen,
            failures: self.pacing.failures,
            changed: self.pacing.changed,
            motion: self.motion(now),
        };
        let after = wait(state, &self.config)?;
        Some(self.pacing.last.map_or(now, |last| last + after))
    }

    pub(super) fn motion(&self, now: Instant) -> Motion {
        if self.seen != Seen::InFront || !self.ready() {
            return Motion::Still;
        }
        let jolted = self
            .jolt
            .is_some_and(|since| now.saturating_duration_since(since) < self.config.glitch_ms);
        let settling = self.stack.settling() || jolted;
        let quick = settling
            || self.drawn(now).iter().any(|place| {
                self.terminals
                    .get(&place.number)
                    .is_some_and(|one| one.moves(now, &self.config))
            });
        if quick {
            Motion::Quick
        } else if self.idle.is_some() || self.config.rain > 0.0 || self.config.monster_moves {
            Motion::Slow
        } else {
            Motion::Still
        }
    }
}
