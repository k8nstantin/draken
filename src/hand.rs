//! The hand of the operator on a window of the Mac: the window follows the mouse, and the pointer shows what is held.

use objc2_app_kit::{NSCursor, NSEvent};
use tracing::info;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::window::{CursorIcon, Window};

use crate::grab::{Outline, Pull};
use crate::native::Native;
use crate::pointer::Pointer;
use crate::units::narrow;

/// A window that is held.
pub struct Hand {
    pull: Pull,
    /// The window when it was taken.
    from: Outline,
    /// The mouse on the screen when it was taken.
    mouse: [f64; 2],
    /// The window gets no smaller than this, in points.
    least: [f64; 2],
}

impl Hand {
    /// Takes hold of a window. `None` when the Mac does not say where it is.
    pub fn take(
        window: &Window,
        (pull, least): (Pull, [f64; 2]),
        pointer: &Pointer,
    ) -> Option<Self> {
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
            least,
        };
        hand.show(pointer);
        Some(hand)
    }

    /// The mouse has moved: the window comes along.
    pub fn follow(&self, window: &Window, native: Option<&Native>, pointer: &Pointer) {
        let mouse = mouse_on_screen();
        let by = [mouse[0] - self.mouse[0], mouse[1] - self.mouse[1]];
        let Outline { place, size } = self.pull.moves(self.from, by, self.least);
        let frame = [place[0], place[1], size[0], size[1]].map(narrow);
        match native.filter(|_| self.pull != Pull::WHOLE) {
            // The new size comes later, as an event, and the picture with it.
            Some(native) => native.pull(frame),
            None => put(window, frame, self.pull),
        }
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

/// Gives a window a place, and its size when a side of it is pulled, in two steps.
pub fn put(window: &Window, [left, top, wide, high]: [f32; 4], pull: Pull) {
    if pull != Pull::WHOLE {
        // On the Mac the answer is always that the size comes later, as an event.
        let _later = window.request_inner_size(LogicalSize::new(wide, high));
    }
    window.set_outer_position(LogicalPosition::new(left, top));
}

/// Where the mouse is in what a window shows, in pixels from its left top. None when it is outside, or when the Mac does
/// not say where one of them is.
pub fn mouse_in(window: &Window) -> Option<[f32; 2]> {
    let screen = window.primary_monitor()?;
    let high = screen
        .size()
        .to_logical::<f64>(screen.scale_factor())
        .height;
    let scale = window.scale_factor();
    let place = window.inner_position().ok()?.to_logical::<f64>(scale); // safe-because: only a phone has none
    let mouse = mouse_on_screen();
    let size = window.inner_size();
    inside(
        [mouse[0] - place.x, mouse[1] + high - place.y].map(|side| side * scale),
        [size.width, size.height].map(f64::from),
    )
}

/// A place in something of this size, or nothing when it is outside.
fn inside([x, y]: [f64; 2], [wide, high]: [f64; 2]) -> Option<[f32; 2]> {
    let is_in = (0.0..wide).contains(&x) && (0.0..high).contains(&y);
    is_in.then(|| [x, y].map(crate::units::narrow))
}

/// Where the mouse is on the screens of the Mac, in points, further down being more, from the bottom of the main screen.
/// The place in a window will not do for a window that moves: it is measured from there.
fn mouse_on_screen() -> [f64; 2] {
    let at = NSEvent::mouseLocation();
    // The Mac counts from the bottom.
    [at.x, -at.y]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_outside_of_the_window_is_none() {
        let size = [800.0, 500.0];
        assert_eq!(inside([0.0, 0.0], size), Some([0.0, 0.0]));
        assert_eq!(inside([799.0, 499.0], size), Some([799.0, 499.0]));
        for at in [[-1.0, 9.0], [9.0, -1.0], [800.0, 9.0], [9.0, 500.0]] {
            assert_eq!(inside(at, size), None, "{at:?}");
        }
    }
}
