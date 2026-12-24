//! What the pointer looks like in a window of the Mac: its own arrow, or the arrows drawn by Draken.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSCursor, NSImage};
use objc2_foundation::{NSData, NSPoint};
use tracing::info;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Cursor, CursorIcon, CustomCursor, Window};

use crate::arrows::{SIDE, Way, picture, tiff};
use crate::theme::Colour;

/// A look of the pointer.
pub struct Pointer {
    /// For the window: the Mac takes it from there when the pointer comes to it.
    of_window: Cursor,
    /// The same, to be shown without waiting for that; none where the Mac made nothing of the picture.
    at_once: Option<Retained<NSCursor>>,
}

impl Pointer {
    /// The arrow of the Mac.
    pub fn usual() -> Self {
        Self {
            of_window: Cursor::default(),
            at_once: Some(NSCursor::arrowCursor()),
        }
    }

    /// Arrows along a way in a colour, or with none the usual one. Where the Mac makes no pointer of the picture they are
    /// its own arrows.
    pub fn of(shown: Option<(Way, Colour)>, events: &ActiveEventLoop) -> Self {
        let Some((way, ink)) = shown else {
            return Self::usual();
        };
        let (picture, middle) = (picture(way, ink), SIDE / 2);
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&tiff(&picture)));
        if image.is_none() {
            info!(
                next = "the pointer of the window is shown when the Mac looks at it",
                "no picture from the bytes of the arrows"
            );
        }
        let of_window = match CustomCursor::from_rgba(picture, SIDE, SIDE, middle, middle) {
            Ok(source) => events.create_custom_cursor(source).into(),
            Err(error) => {
                info!(%error, next = "the arrows of the Mac", "no pointer from the picture");
                icon(way).into()
            }
        };
        let middle = NSPoint::new(middle.into(), middle.into());
        let at_once =
            image.map(|image| NSCursor::initWithImage_hotSpot(NSCursor::alloc(), &image, middle));
        Self { of_window, at_once }
    }

    /// Gives it to a window, and shows it at once.
    pub fn give(&self, window: &Window) {
        window.set_cursor(self.of_window.clone());
        self.show();
    }

    /// Shows it at once.
    pub fn show(&self) {
        if let Some(at_once) = &self.at_once {
            at_once.set();
        }
    }

    fn is_usual(&self) -> bool {
        self.of_window == Cursor::default()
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

/// Settles what the pointers of all windows come to, one for each. Where one shows arrows the mouse is on an edge: they
/// are shown whichever window was told last, and the Mac may not drag a window by the title bar, which lies over its top,
/// because a press there resizes.
pub fn settle<'a>(pointers: impl IntoIterator<Item = &'a Pointer>) {
    let arrows = pointers.into_iter().find(|one| !one.is_usual());
    if let Some(arrows) = arrows {
        arrows.show();
    }
    let Some(main) = MainThreadMarker::new() else {
        info!(
            next = "the Mac drags them as before",
            "windows asked for on another thread"
        );
        return;
    };
    for window in NSApplication::sharedApplication(main).windows() {
        window.setMovable(arrows.is_none());
    }
}
