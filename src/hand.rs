//! The hand of the operator on a window of the Mac: the window follows the mouse, and the pointer shows what is held.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSCursor, NSEvent};
use tracing::info;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Cursor, CursorIcon, CustomCursor, Window};

use crate::arrows::{SIDE, Way, picture};
use crate::grab::{LEAST, Outline, Pull};
use crate::theme::Colour;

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
        if pull == Pull::WHOLE {
            window.set_cursor(CursorIcon::Grabbing);
            // The Mac takes the look that a window has set only after the button came up.
            NSCursor::closedHandCursor().set();
        }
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
    }

    /// Lets go of the window, where the pointer looks like this again.
    pub fn let_go(self, window: &Window, usual: Cursor) {
        window.set_cursor(usual);
        if self.pull == Pull::WHOLE {
            NSCursor::arrowCursor().set();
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

/// What the pointer looks like in a window: arrows drawn by Draken, or the arrow of the Mac.
pub fn pointer(shown: Option<(Way, Colour)>, events: &ActiveEventLoop) -> Cursor {
    let Some((way, ink)) = shown else {
        return Cursor::default();
    };
    let middle = SIDE / 2;
    match CustomCursor::from_rgba(picture(way, ink), SIDE, SIDE, middle, middle) {
        Ok(source) => events.create_custom_cursor(source).into(),
        Err(error) => {
            info!(%error, next = "the arrows of the Mac", "no pointer from the picture");
            icon(way).into()
        }
    }
}

/// Says whether the Mac may drag the windows of Draken by the title bar, which lies over their top: not while one of
/// these pointers, one for each window, shows arrows. Then the mouse is on an edge, where a press resizes.
pub fn give_title_bar<'a>(pointers: impl IntoIterator<Item = &'a Cursor>) {
    let Some(main) = MainThreadMarker::new() else {
        info!(
            next = "the Mac drags them as before",
            "windows asked for on another thread"
        );
        return;
    };
    let usual = Cursor::default();
    let is_free = pointers.into_iter().all(|pointer| *pointer == usual);
    for window in NSApplication::sharedApplication(main).windows() {
        window.setMovable(is_free);
    }
}

/// The Mac's own arrows for a way.
const fn icon(way: Way) -> CursorIcon {
    match way {
        Way::Across => CursorIcon::EwResize,
        Way::UpDown => CursorIcon::NsResize,
        Way::Falling => CursorIcon::NwseResize,
        Way::Rising => CursorIcon::NeswResize,
    }
}
