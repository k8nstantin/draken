//! The hand of the operator on a window of the Mac: the window follows the mouse, and the pointer shows what is held.

use objc2_app_kit::{NSCursor, NSEvent};
use tracing::info;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::{CursorIcon, Window};

use crate::grab::{LEAST, Outline, Pull};
use crate::pointer::Pointer;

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
    pub fn take(window: &Window, pull: Pull, pointer: &Pointer) -> Option<Self> {
        let place = match window.outer_position() {
            Ok(place) => place.to_logical::<f64>(window.scale_factor()),
            Err(error) => {
                info!(%error, next = "it stays where it is", "window not grabbed");
                return None;
            }
        };
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        if pull == Pull::WHOLE {
            window.set_cursor(CursorIcon::Grabbing);
        }
        let hand = Self {
            pull,
            from: Outline {
                place: [place.x, place.y],
                size: [size.width, size.height],
            },
            mouse: mouse_on_screen(),
        };
        hand.show(pointer);
        Some(hand)
    }

    /// The mouse has moved: the window comes along.
    pub fn follow(&self, window: &Window, pointer: &Pointer) {
        let mouse = mouse_on_screen();
        let by = [mouse[0] - self.mouse[0], mouse[1] - self.mouse[1]];
        let Outline { place, size } = self.pull.moves(self.from, by, LEAST);
        if self.pull != Pull::WHOLE {
            // On the Mac the answer is always that the size comes later, as an event.
            let _later = window.request_inner_size(LogicalSize::new(size[0], size[1]));
        }
        window.set_outer_position(LogicalPosition::new(place[0], place[1]));
        // A side that moves under the mouse can make the Mac show its own arrow again.
        self.show(pointer);
    }

    /// Shows at once what is held, a side with the arrows of the window: while a button is down the Mac does not look at
    /// what a window has set.
    fn show(&self, pointer: &Pointer) {
        if self.pull == Pull::WHOLE {
            NSCursor::closedHandCursor().set();
        } else {
            pointer.show();
        }
    }
}

/// Where the mouse is on the screens of the Mac, in points, further down being more. The place in a window will not do
/// for a window that moves: it is measured from there.
fn mouse_on_screen() -> [f64; 2] {
    let at = NSEvent::mouseLocation();
    // The Mac counts from the bottom. Only how far the mouse goes is ever asked.
    [at.x, -at.y]
}
