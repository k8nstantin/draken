//! What a test needs to lay out a frame without a desk.

use draken::compose::Site;
use draken::layout::{Layout, Room};
use draken::look::Print;
use draken::store::Cut;

/// Letters of 15 pixels, for which `Blocks` has cells of 10 x 20.
pub const PRINT: Print = Print {
    points: 15.0,
    cut: Cut(150),
    cell: [10.0, 20.0],
};

/// A window of 40 x 12 of these cells.
pub const LAYOUT: Layout = Layout {
    window: [424.0, 292.0],
    scale: 1.0,
    edge: 0.0,
};

/// The room of a terminal that has all of it.
pub fn room() -> Room {
    LAYOUT.room(LAYOUT.inside(), PRINT.cell)
}

/// It stands alone.
pub fn site() -> Site {
    Site {
        grounds: vec![LAYOUT.inside()],
        ..Site::default()
    }
}
