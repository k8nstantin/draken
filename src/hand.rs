//! The hand of the operator on a window of the Mac: the window follows the mouse, and the pointer shows what is held.

use objc2_app_kit::{
    NSCursor, NSCursorFrameResizeDirections, NSCursorFrameResizePosition, NSEvent,
};
use tracing::info;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::{CursorIcon, Window};

use crate::grab::{End, LEAST, Outline, Pull};

/// A window that is held.
pub struct Hand {
    pull: Pull,
    /// The window when it was taken.
    from: Outline,
    /// The mouse on the screen when it was taken.
    mouse: [f64; 2],
}

impl Hand {
    /// Takes hold of a window. `None` when the Mac does not say where it is.
    pub fn take(window: &Window, pull: Pull) -> Option<Self> {
        let place = match window.outer_position() {
            Ok(place) => place.to_logical::<f64>(window.scale_factor()),
            Err(error) => {
                info!(%error, next = "it stays where it is", "window not grabbed");
                return None;
            }
        };
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        window.set_cursor(icon(pull));
        point(pull);
        Some(Self {
            pull,
            from: Outline {
                place: [place.x, place.y],
                size: [size.width, size.height],
            },
            mouse: mouse_on_screen(),
        })
    }

    /// The mouse has moved: the window comes along.
    pub fn follow(&self, window: &Window) {
        let mouse = mouse_on_screen();
        let by = [mouse[0] - self.mouse[0], mouse[1] - self.mouse[1]];
        let Outline { place, size } = self.pull.moves(self.from, by, LEAST);
        if self.pull != Pull::WHOLE {
            // On the Mac the answer is always that the size comes later, as an event.
            let _later = window.request_inner_size(LogicalSize::new(size[0], size[1]));
        }
        window.set_outer_position(LogicalPosition::new(place[0], place[1]));
        // An edge that moves under the mouse can make the Mac show the arrow again.
        point(self.pull);
    }

    /// Lets go of the window.
    pub fn let_go(self, window: &Window) {
        window.set_cursor(CursorIcon::Default);
        NSCursor::arrowCursor().set();
    }
}

/// Where the mouse is on the screens of the Mac, in points, further down being more. The place in a window will not do
/// for a window that moves: it is measured from there.
fn mouse_on_screen() -> [f64; 2] {
    let at = NSEvent::mouseLocation();
    // The Mac counts from the bottom. Only how far the mouse goes is ever asked.
    [at.x, -at.y]
}

/// What the pointer looks like while this is held.
const fn icon(pull: Pull) -> CursorIcon {
    match (pull.across, pull.down) {
        (End::Neither, End::Neither) => CursorIcon::Grabbing,
        (End::First | End::Last, End::Neither) => CursorIcon::EwResize,
        (End::Neither, End::First | End::Last) => CursorIcon::NsResize,
        (End::First, End::First) | (End::Last, End::Last) => CursorIcon::NwseResize,
        (End::First, End::Last) | (End::Last, End::First) => CursorIcon::NeswResize,
    }
}

/// Shows at once what is held: the Mac takes the look that a window has set only after the button came up.
fn point(pull: Pull) {
    use NSCursorFrameResizePosition as At;
    let at = match (pull.across, pull.down) {
        (End::Neither, End::Neither) => {
            NSCursor::closedHandCursor().set();
            return;
        }
        (End::First, End::First) => At::TopLeft,
        (End::Neither, End::First) => At::Top,
        (End::Last, End::First) => At::TopRight,
        (End::First, End::Neither) => At::Left,
        (End::Last, End::Neither) => At::Right,
        (End::First, End::Last) => At::BottomLeft,
        (End::Neither, End::Last) => At::Bottom,
        (End::Last, End::Last) => At::BottomRight,
    };
    let both_ways = NSCursorFrameResizeDirections::All;
    NSCursor::frameResizeCursorFromPosition_inDirections(at, both_ways).set();
}
