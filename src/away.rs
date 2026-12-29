//! The splits of a cluster that are virtual and have no place in it: where each one stood, and who stepped in for it.
//! It knows no place that is there now: the cluster does.

use crate::at::{At, Toward};
use crate::stack::Number;

/// A terminal that stepped in when the place before it was given up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stepped {
    /// The one that was seen of those that moved.
    pub number: Number,
    /// The place it came from.
    pub from: At,
    /// The direction in which that place was split.
    pub toward: Toward,
}

/// A split that has no place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    /// Its number.
    pub number: Number,
    /// Where it stood.
    pub at: At,
    /// The direction in which it was split.
    pub toward: Toward,
    /// The terminal that was seen where it was split from.
    pub from: Number,
    /// Who stepped in for it, the nearest first.
    pub stepped: Vec<Stepped>,
}

/// All of a cluster that have none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Away {
    gone: Vec<Gone>,
}

impl Away {
    /// One more.
    pub fn put(&mut self, gone: Gone) {
        self.gone.push(gone);
    }

    /// Takes one out: it gets a place again, or it has ended.
    pub fn take(&mut self, number: Number) -> Option<Gone> {
        let at = self.gone.iter().position(|one| one.number == number)?;
        Some(self.gone.remove(at))
    }

    /// Whether it is one of them.
    #[must_use]
    pub fn holds(&self, number: Number) -> bool {
        self.gone.iter().any(|one| one.number == number)
    }

    /// All of them, the one that went first at the front.
    pub fn numbers(&self) -> impl Iterator<Item = Number> + '_ {
        self.gone.iter().map(|one| one.number)
    }
}
