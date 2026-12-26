//! What is kept from one frame to the next: the letters that were drawn, and the screens that were laid out of them.
//! Measured on three full screens of 298 x 82: laying them out took 7 ms of each frame, though two had not changed.

use std::collections::HashMap;

use tracing::warn;

use crate::cells::{Cells, Colours, Grid};
use crate::prompt::Apart;
use crate::screen::Edition;
use crate::stack::Number;
use crate::store::{Cut, Full, Store};

/// Everything that the quads of a screen follow from.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    /// Which screen it is.
    pub edition: Edition,
    /// How many of its rows are left out at the top, and how many are laid out.
    pub rows: (usize, usize),
    /// Where its cells are.
    pub grid: Grid,
    /// The size of its letters.
    pub cut: Cut,
    /// Its colours.
    pub colours: Colours,
    /// Whether the keys go to it.
    pub has_keys: bool,
    /// The arrows that are drawn apart.
    pub left_out: Apart,
}

/// A screen that was laid out.
#[derive(Debug, Default)]
pub struct Laid {
    /// What it was laid out from; `None` is right for one frame only.
    pub source: Option<Source>,
    /// Its cells.
    pub cells: Cells,
}

impl Laid {
    /// Whether this is what comes from that source now. When only its place is another one, by whole pixels, it is moved
    /// there: a view that slides moves every terminal, and laying them all out anew took longer than a frame may.
    pub fn follows(&mut self, source: Option<&Source>) -> bool {
        let (Some(old), Some(new)) = (&self.source, source) else {
            return false;
        };
        let ([left, top], [x, y]) = (old.grid.origin, new.grid.origin);
        let by = [x - left, y - top];
        let there = Source {
            grid: Grid {
                origin: new.grid.origin,
                ..old.grid
            },
            ..old.clone()
        };
        if there != *new || by.iter().any(|side| side.fract() != 0.0) {
            return false;
        }
        if by != [0.0, 0.0] {
            let all = self.cells.quads.iter_mut().chain(&mut self.cells.halos);
            for quad in all {
                let [left, top, wide, high] = quad.place;
                quad.place = [left + by[0], top + by[1], wide, high];
            }
            self.source = Some(there);
        }
        true
    }
}

/// What is kept. The screens point at the letters, so they go when the letters go: that happens here only.
#[derive(Debug)]
pub struct Stock {
    /// The letters.
    pub letters: Store,
    /// The screens, one for each terminal at most.
    pub laid: HashMap<Number, Laid>,
}

impl Stock {
    /// Nothing yet, with room for so many letters.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            letters: Store::new(most),
            laid: HashMap::new(),
        }
    }

    /// Composes a frame with what is kept. When it is full it is emptied, and then it holds what this frame needs, and
    /// no more.
    pub fn hold(&mut self, mut composes: impl FnMut(&mut Self) -> Result<(), Full>) {
        if composes(self).is_ok() {
            return;
        }
        self.empty();
        if composes(self).is_err() {
            warn!(
                next = "letters are missing",
                "more different letters than letter_store_max"
            );
        }
    }

    /// Forgets everything: the letters are full or lost, or have another font.
    pub fn empty(&mut self) {
        self.letters.empty();
        self.laid.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_one_is_emptied_once_and_then_composes_again() {
        for (fulls, wanted) in [(0, vec![1]), (1, vec![1, 0]), (2, vec![1, 0])] {
            let mut stock = Stock::new(4);
            stock.laid.insert(1, Laid::default());
            let mut kept = Vec::new();
            stock.hold(|stock| {
                kept.push(stock.laid.len());
                if kept.len() > fulls {
                    Ok(())
                } else {
                    Err(Full)
                }
            });
            assert_eq!(kept, wanted, "{fulls} times full");
        }
    }
}
