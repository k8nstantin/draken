//! What a test needs to lay out a frame without a desk.

use draken::layout::Layout;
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
    window: [424.0, 280.0],
    scale: 1.0,
    edge: 0.0,
};
