//! A window as the Mac itself has it: for what winit has no words for. Its frame changes in one step together with what
//! it shows, its own buttons are hidden, and it lets go of the mouse.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSEvent, NSScreen, NSWindow, NSWindowAnimationBehavior, NSWindowButton,
    NSWindowCollectionBehavior,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::CAMetalLayer;
use tracing::warn;

use crate::units::narrow;

/// The Mac's own buttons at the corner of a window.
const BUTTONS: [NSWindowButton; 3] = [
    NSWindowButton::CloseButton,
    NSWindowButton::MiniaturizeButton,
    NSWindowButton::ZoomButton,
];

/// Whether the Mac's own buttons are there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buttons {
    /// They are, on a full screen: the bar that comes down from the top has them.
    Shown,
    /// They are not: Draken paints its own.
    Hidden,
}

/// Who gets the mouse over a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    /// The window.
    Taken,
    /// What is behind it, the wheel too.
    LetThrough,
}

/// A window of the Mac with the layer that its picture is shown on.
pub struct Native {
    window: Retained<NSWindow>,
    layer: Retained<CAMetalLayer>,
    mouse: Mouse,
    buttons: Buttons,
}

impl Native {
    /// Finds the window that has this title, which no other one of Draken has, and gives it a layer. That is done before
    /// anything is drawn on it. None when the Mac does not list it.
    #[must_use]
    pub fn of(title: &str, scale: f64) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        let windows = NSApplication::sharedApplication(main).windows();
        let window = windows.iter().find(|one| one.title().to_string() == title);
        let parts = window.and_then(|window| Some((window.contentView()?, window)));
        let Some((view, window)) = parts else {
            warn!(
                next = "it changes its place and its size in two steps",
                "a window the Mac does not list"
            );
            return None;
        };
        let layer = CAMetalLayer::new();
        layer.setContentsScale(scale);
        layer.setOpaque(false);
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        let mut native = Self {
            window,
            layer,
            mouse: Mouse::Taken,
            buttons: Buttons::Shown,
        };
        native.set_buttons(Buttons::Hidden);
        Some(native)
    }

    /// Shows or hides the Mac's own buttons.
    pub fn set_buttons(&mut self, wanted: Buttons) {
        if self.buttons == wanted {
            return;
        }
        self.buttons = wanted;
        for button in BUTTONS {
            if let Some(button) = self.window.standardWindowButton(button) {
                button.setHidden(wanted == Buttons::Hidden);
            }
        }
    }

    /// The part of its screen that windows may take, without the menu bar and the Dock: left, top, width and height.
    #[must_use]
    pub fn room(&self) -> Option<[f32; 4]> {
        let room = self.window.screen()?.visibleFrame();
        from_top(room, main_height()?)
    }

    /// Gives it a place and a size in one step, and shows what `paints` draws at the same moment. It is given the frame
    /// the window has then.
    pub fn frame(&self, wanted: [f32; 4], paints: impl FnOnce([f32; 4])) {
        self.layer.setPresentsWithTransaction(true);
        self.pull(wanted);
        let got = main_height().and_then(|high| from_top(self.window.frame(), high));
        paints(got.unwrap_or(wanted));
        self.layer.setPresentsWithTransaction(false);
        // The Mac keeps the shadow of the shape before.
        self.window.invalidateShadow();
    }

    /// Gives it a place and a size in one step: left, top, width and height.
    pub fn pull(&self, frame: [f32; 4]) {
        let [left, top, wide, tall] = frame.map(f64::from);
        if let Some(high) = main_height() {
            let place = NSPoint::new(left, high - top - tall);
            let frame = NSRect::new(place, NSSize::new(wide, tall));
            self.window.setFrame_display(frame, false);
        }
    }

    /// Makes it one that is there for a moment only: it comes and goes without a show, and stands over a full screen too.
    pub fn comes_and_goes(&self) {
        let over_all = NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle;
        self.window.setCollectionBehavior(over_all);
        self.window
            .setAnimationBehavior(NSWindowAnimationBehavior::None);
    }

    /// Shows it, and leaves the keys where they are.
    pub fn show(&self) {
        self.window.orderFrontRegardless();
    }

    /// It is on a screen with so many pixels to a point.
    pub fn scaled(&self, scale: f64) {
        self.layer.setContentsScale(scale);
    }

    /// Lets the mouse through to what is behind, or takes it again.
    pub fn set_mouse(&mut self, wanted: Mouse) {
        if self.mouse != wanted {
            self.mouse = wanted;
            self.window
                .setIgnoresMouseEvents(wanted == Mouse::LetThrough);
        }
    }
}

/// Whether the Mac has Draken hidden now.
#[must_use]
pub fn is_hidden() -> bool {
    MainThreadMarker::new().is_some_and(|main| NSApplication::sharedApplication(main).isHidden())
}

/// Brings Draken back in front of the other apps.
pub fn come_forward() {
    if let Some(main) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(main);
        app.unhide(None);
        #[expect(
            deprecated,
            reason = "the newer call waits for the other app to give way, and none does here"
        )]
        app.activateIgnoringOtherApps(true);
    }
}

/// The rooms of all screens that windows may take, in the order in which the Mac counts them, and which of them the mouse
/// is on.
#[must_use]
pub fn rooms() -> (Vec<[f32; 4]>, Option<usize>) {
    let (Some(main), Some(high)) = (MainThreadMarker::new(), main_height()) else {
        return (Vec::new(), None);
    };
    let mouse = NSEvent::mouseLocation();
    let all: Vec<(NSRect, NSRect)> = NSScreen::screens(main)
        .iter()
        .map(|screen| (screen.frame(), screen.visibleFrame()))
        .collect();
    let has_mouse = |(NSRect { origin, size }, _): &(NSRect, NSRect)| {
        (origin.x..=origin.x + size.width).contains(&mouse.x)
            && (origin.y..=origin.y + size.height).contains(&mouse.y)
    };
    let at = all.iter().position(has_mouse);
    let rooms = all.iter().filter_map(|(_, room)| from_top(*room, high));
    (rooms.collect(), at)
}

/// How high the main screen is, from whose bottom the Mac counts.
fn main_height() -> Option<f64> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    screens.firstObject().map(|main| main.frame().size.height)
}

/// A frame of the Mac counted from the top of the main screen.
fn from_top(frame: NSRect, high: f64) -> Option<[f32; 4]> {
    let NSRect { origin, size } = frame;
    let all = [
        origin.x,
        high - origin.y - size.height,
        size.width,
        size.height,
    ];
    all.iter()
        .all(|side| side.is_finite())
        .then(|| all.map(narrow))
}
