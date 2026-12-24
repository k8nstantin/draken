//! What the pointer looks like in a window of the Mac: its own arrow, or the arrows drawn by Draken.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSCursor, NSImage};
use objc2_foundation::{NSData, NSPoint};
use tracing::info;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Cursor, CustomCursor, Window};

use crate::arrows::{SIDE, Way, picture, tiff};
use crate::theme::Colour;

/// A look of the pointer.
pub struct Pointer {
    /// For the window: the Mac takes it from there when the pointer comes to it.
    of_window: Cursor,
    /// The same, to be shown without waiting for that.
    at_once: Retained<NSCursor>,
}

impl Pointer {
    /// The arrow of the Mac.
    pub fn usual() -> Self {
        Self {
            of_window: Cursor::default(),
            at_once: NSCursor::arrowCursor(),
        }
    }

    /// Arrows along a way in a colour, or with none the usual one. Where the Mac makes no pointer of the picture it is
    /// the usual one too.
    pub fn of(shown: Option<(Way, Colour)>, events: &ActiveEventLoop) -> Self {
        let Some((way, ink)) = shown else {
            return Self::usual();
        };
        let (picture, middle) = (picture(way, ink), SIDE / 2);
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&tiff(&picture)));
        let source = CustomCursor::from_rgba(picture, SIDE, SIDE, middle, middle);
        let (Some(image), Ok(source)) = (image, source) else {
            info!(next = "the arrow of the Mac", "no pointer from the picture");
            return Self::usual();
        };
        let middle = NSPoint::new(middle.into(), middle.into());
        Self {
            of_window: events.create_custom_cursor(source).into(),
            at_once: NSCursor::initWithImage_hotSpot(NSCursor::alloc(), &image, middle),
        }
    }

    /// Gives it to a window, and shows it at once.
    pub fn give(&self, window: &Window) {
        window.set_cursor(self.of_window.clone());
        self.show();
    }

    /// Shows it at once.
    pub fn show(&self) {
        self.at_once.set();
    }

    fn is_usual(&self) -> bool {
        self.of_window == Cursor::default()
    }
}

/// Says whether the Mac may drag the windows of Draken by the title bar, which lies over their top: not while one of
/// these pointers, one for each window, shows arrows. Then the mouse is on an edge, where a press resizes.
pub fn give_title_bar<'a>(pointers: impl IntoIterator<Item = &'a Pointer>) {
    let Some(main) = MainThreadMarker::new() else {
        info!(
            next = "the Mac drags them as before",
            "windows asked for on another thread"
        );
        return;
    };
    let is_free = pointers.into_iter().all(Pointer::is_usual);
    for window in NSApplication::sharedApplication(main).windows() {
        window.setMovable(is_free);
    }
}
