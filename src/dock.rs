//! The click on the icon in the Dock, as the Mac tells it to an app that runs already.

use objc2::MainThreadMarker;
use objc2::rc::Retained;

/// What is done when the icon is clicked.
pub type Clicked = Box<dyn Fn()>;

/// The one who hears the click, for as long as this is kept.
pub struct Dock {
    heard: Retained<heard::Heard>,
}

impl Dock {
    /// One that will call this. None when this is not the thread of the windows: the Mac sends its events there.
    #[must_use]
    pub fn new(clicked: Clicked) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        Some(Self {
            heard: heard::Heard::new(main, clicked),
        })
    }

    /// Begins to listen, once the Mac has launched the app: while it launches the Mac sets up its own answer to the
    /// event, and the one set last is asked.
    pub fn listen(&self) {
        heard::listen(&self.heard);
    }
}

/// The one exception to the rule no-unsafe: the class of Objective-C that the Mac calls.
#[expect(
    unsafe_code,
    reason = "the Mac tells a click on the icon in the Dock by an event to an object of Objective-C, and such a class is declared with unsafe: allowed by the operator on 2026-12-27, issue 32"
)]
mod heard {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{
        DefinedClass, MainThreadMarker, MainThreadOnly, class, define_class, msg_send, sel,
    };

    use super::Clicked;

    /// The Mac's names of its core events and of the one that reopens an app that runs. constant: the Mac's own.
    const CORE: u32 = u32::from_be_bytes(*b"aevt");
    const REOPEN: u32 = u32::from_be_bytes(*b"rapp");

    define_class!(
        // SAFETY: NSObject asks nothing of a class that comes from it, and this one has no Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "DrakenDock"]
        #[ivars = Clicked]
        pub struct Heard;

        impl Heard {
            /// The icon was clicked, or the app was opened once more.
            // SAFETY: the Mac calls the function for an event with the event and its reply, two objects, and expects
            // nothing back.
            #[unsafe(method(reopened:reply:))]
            fn reopened(&self, _event: &AnyObject, _reply: &AnyObject) {
                (self.ivars())();
            }
        }
    );

    impl Heard {
        /// One that calls this when the Mac calls it.
        pub fn new(main: MainThreadMarker, clicked: Clicked) -> Retained<Self> {
            let this = Self::alloc(main).set_ivars(clicked);
            // SAFETY: init of NSObject takes nothing and gives back the object it was sent to, which has its values.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// Tells the Mac to ask this one when an app that runs is opened again.
    pub fn listen(heard: &Heard) {
        // SAFETY: the manager of the Mac's events is there in every app, and the message has the arguments its
        // documentation names: an object, a function of it for an event and its reply, and two names of four letters.
        unsafe {
            let manager: Retained<AnyObject> =
                msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
            let () = msg_send![
                &*manager,
                setEventHandler: heard,
                andSelector: sel!(reopened:reply:),
                forEventClass: CORE,
                andEventID: REOPEN,
            ];
        }
    }
}
