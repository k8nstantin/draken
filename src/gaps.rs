//! Gaps of a cluster, where nothing stands: the mouse belongs to what is behind there. A window that lets go of it hears
//! no more of it, so the Mac is asked to tell of its moves over the windows of others too.

use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask};
use tracing::warn;

use crate::outside::Wake;

/// Hears of the mouse while it is over the windows of others.
pub struct Watch {
    wake: Wake,
    /// Whether a window has a gap; else nobody is woken.
    wanted: Arc<AtomicBool>,
    /// Asked for once, when the first gap is there; it lasts as long as it is kept.
    asked: Option<Option<Retained<AnyObject>>>,
}

impl Watch {
    /// One that hears of nothing yet; `wake` is called for each move while a window has a gap.
    #[must_use]
    pub fn new(wake: Wake) -> Self {
        Self {
            wake,
            wanted: Arc::new(AtomicBool::new(false)),
            asked: None,
        }
    }

    /// Notes whether a window has a gap now. Answers whether the moves of the mouse are heard of then: without that a
    /// window that has let go of the mouse would never take it again.
    pub fn want(&mut self, wanted: bool) -> bool {
        self.wanted.store(wanted, Ordering::Relaxed);
        if wanted && self.asked.is_none() {
            self.asked = Some(self.ask());
        }
        self.asked.as_ref().is_some_and(Option::is_some)
    }

    fn ask(&self) -> Option<Retained<AnyObject>> {
        let (wake, wanted) = (Arc::clone(&self.wake), Arc::clone(&self.wanted));
        let moved = RcBlock::new(move |_: NonNull<NSEvent>| {
            if wanted.load(Ordering::Relaxed) {
                wake();
            }
        });
        let which = NSEventMask::MouseMoved | NSEventMask::LeftMouseDragged;
        let heard = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(which, &moved);
        if heard.is_none() {
            warn!(
                next = "a cluster keeps the mouse over its gaps",
                "the Mac does not tell of the mouse"
            );
        }
        heard
    }
}
