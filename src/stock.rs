//! What is kept from one frame to the next: the letters that were drawn, and the screens that were laid out of them.
//! Measured on three full screens of 298 x 82: laying them out took 7 ms of each frame, though two had not changed.

use std::collections::HashMap;

use crate::cells::{Cells, Colours, Grid};
use crate::config::Kind;
use crate::prompt::Apart;
use crate::screen::Edition;
use crate::stack::Number;
use crate::store::{Cut, Store};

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
    /// Whose sleeping monsters are among its cells; none where they are drawn apart too.
    pub asleep: Option<Kind>,
}

/// A screen that was laid out.
#[derive(Debug, Default)]
pub struct Laid {
    /// What it was laid out from; `None` is right for one frame only.
    pub source: Option<Source>,
    /// Its cells.
    pub cells: Cells,
}

/// What is kept. The screens point at the letters, so they go when the letters go: that happens here only.
#[derive(Debug)]
pub struct Stock {
    /// The letters.
    pub letters: Store,
    /// The screens, one for each terminal at most.
    pub laid: HashMap<Number, Laid>,
    /// The small screens of the open preview, as they were laid out for the last frame.
    pub small: HashMap<Edition, Laid>,
}

impl Stock {
    /// Nothing yet, with room for so many letters.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            letters: Store::new(most),
            laid: HashMap::new(),
            small: HashMap::new(),
        }
    }

    /// Forgets everything: the letters are full or lost, or have another font.
    pub fn empty(&mut self) {
        self.letters.empty();
        self.laid.clear();
        self.small.clear();
    }
}
