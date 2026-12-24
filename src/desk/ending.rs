//! How Draken ends: it hangs up on its programs, waits for them a while, and is gone.

use std::time::{Duration, Instant};

use tracing::{info, warn};

use super::{Desk, Order};

impl Desk {
    /// Ends Draken: hangs up on every program and waits for them, but not longer than `stop_secs`.
    pub fn quit(&mut self, now: Instant) {
        if self.due.exit.is_some() {
            return;
        }
        info!("ending");
        if self.due.save.is_some() {
            self.save_look(now);
        }
        for number in self.stack.order().to_vec() {
            self.let_go_of(number, now);
        }
        self.due.exit = Some(now + self.config.stop_secs);
    }

    /// Ends Draken here and now, for when the window is gone already: waits for the programs, at most `stop_secs`.
    pub fn finish(&mut self) {
        let start = Instant::now();
        self.quit(start);
        let until = start + self.config.stop_secs;
        while self.due.exit.is_some() {
            // An answer ends the wait at once; the programs that end are looked for in between.
            let step = Duration::from_millis(10); // constant: short enough not to be felt
            if self.lanes.take_within(step).is_err() && self.lanes.idle() {
                std::thread::sleep(step); // sync-context: the window is gone, and nothing else is left to do
            }
            self.see_off(Instant::now().min(until));
        }
    }

    /// Lets go of programs that have ended, or that ignored the hang-up for too long.
    pub(super) fn see_off(&mut self, now: Instant) {
        self.leaving.retain(|one| {
            let over = one.until <= now;
            if over && !one.shell.stopped() {
                warn!(
                    next = "it is left to the system",
                    "a program ignored the hang-up"
                );
            }
            !over && !one.shell.stopped()
        });
        let done = self.leaving.is_empty() && self.lanes.idle();
        if self.due.exit.is_some_and(|until| done || until <= now) {
            self.due.exit = None;
            self.orders.push(Order::Exit);
        }
    }
}
