//! The talk with the phones over the Wi-Fi: it listens, lets the phones in that are paired, and hands on what is said.
//! It is the edge: who may come in is decided by `phone::gate`.
//!
//! One thread, the tower, carries out the orders and looks after the address. One accepts. Each door has two: one reads
//! and one writes.

mod book;
pub mod door;
pub mod ground;
pub mod hall;
pub mod identity;
pub mod mac_ground;
mod tower;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::air::ground::Ground;
use crate::air::hall::Hall;
use crate::air::tower::Tower;
use crate::outside::{Air, AirLimits, AirNews, Wake};
use crate::phone::does::Said;
use crate::phone::gate::PhoneId;
use crate::phone::order::AirOrder;
use crate::phone::rows::Shown;
use crate::phone::words::{Drum, ToPhone};

/// So many orders and so many news may wait. constant: more than the operator and a few phones cause in one turn of
/// the windows; the one who has more waits.
const WAITING: usize = 64;

/// What the tower hears.
pub(crate) enum Call {
    /// An order of the operator.
    Order(AirOrder),
    /// A phone has used the code.
    Used,
    /// Look whether it is to end.
    Stop,
}

/// What the phones see from now on.
#[derive(Default)]
pub struct Newest {
    /// The drum.
    pub drum: Option<Arc<Drum>>,
    /// The screens of the terminals that are open, one for each phone that has one open.
    pub screens: HashMap<PhoneId, Arc<Shown>>,
}

/// Tells what happened, and wakes the windows.
#[derive(Clone)]
pub(crate) struct Teller {
    news: SyncSender<AirNews>,
    wake: Wake,
}

impl Teller {
    pub(crate) fn tell(&self, news: AirNews) {
        if self.news.send(news).is_ok() {
            (self.wake)();
        }
    }
}

/// Takes a lock, also after a thread that held it has panicked: each value under one is whole at any time.
pub(crate) fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The talk with a phone, as the windows hold it.
pub struct Talk {
    calls: SyncSender<Call>,
    news: Receiver<AirNews>,
    /// The hall, once there is one: before that nobody is in.
    hall: Arc<Mutex<Option<Arc<Hall>>>>,
    newest: Arc<Mutex<Newest>>,
    /// Whether it is to end.
    stops: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
}

impl Talk {
    /// Starts it on this ground, with a first order.
    #[must_use]
    pub fn start(ground: Arc<dyn Ground>, limits: AirLimits, first: AirOrder, wake: Wake) -> Self {
        let (calls, called) = sync_channel(WAITING);
        let (news, heard) = sync_channel(WAITING);
        let hall = Arc::new(Mutex::new(None));
        let newest = Arc::<Mutex<Newest>>::default();
        let (stops, ended) = (Arc::default(), Arc::<AtomicBool>::default());
        let tower = Tower::new(
            (ground, limits),
            (calls.clone(), called),
            Teller {
                news,
                wake: Arc::clone(&wake),
            },
            (Arc::clone(&hall), Arc::clone(&newest)),
            Arc::clone(&stops),
        );
        let has_ended = Arc::clone(&ended);
        // Its end is seen by the flag, which it sets as the last thing also when it panics.
        thread::spawn(move || {
            let _ended = Ended(has_ended, wake);
            tower.run(first);
        });
        Self {
            calls,
            news: heard,
            hall,
            newest,
            stops,
            ended,
        }
    }
}

impl Talk {
    fn with_hall(&self, does: impl FnOnce(&Hall)) {
        let hall = lock(&self.hall).clone();
        if let Some(hall) = hall {
            does(&hall);
        }
    }
}

/// Says that the tower has ended, however it did.
struct Ended(Arc<AtomicBool>, Wake);

impl Drop for Ended {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
        (self.1)();
    }
}

impl Air for Talk {
    fn order(&mut self, order: AirOrder) {
        if self.calls.try_send(Call::Order(order)).is_err() {
            tracing::warn!(
                ?order,
                next = "it is not carried out",
                "the talk with the phone is busy or over"
            );
        }
    }

    fn next(&mut self) -> Option<AirNews> {
        self.news.try_recv().ok() // safe-because: nothing there and nobody left are both no news
    }

    fn show(&mut self, drum: Drum) {
        lock(&self.newest).drum = Some(Arc::new(drum));
        self.with_hall(Hall::has_news);
    }

    fn show_screen(&mut self, who: PhoneId, screen: Option<Shown>) {
        let screens = &mut lock(&self.newest).screens;
        match screen {
            Some(screen) => screens.insert(who, Arc::new(screen)),
            None => screens.remove(&who),
        };
        self.with_hall(|hall| hall.has_screen(who));
    }

    fn say(&mut self, who: PhoneId, said: Said) {
        self.with_hall(|hall| hall.say(who, ToPhone::Said(said)));
    }

    fn stop(&mut self) {
        self.stops.store(true, Ordering::Release);
        // One that has no room for the call has others to go through, and looks after each.
        // safe-because: the flag says the same
        self.calls.try_send(Call::Stop).unwrap_or_default();
    }

    fn stopped(&self) -> bool {
        self.ended.load(Ordering::Acquire)
    }
}

impl Drop for Talk {
    fn drop(&mut self) {
        self.stop();
    }
}
