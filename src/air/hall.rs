//! Where the doors are: who is heard, who is in, and what becomes of what they say.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use rustls::ServerConfig;
use tracing::{debug, info, warn};

use crate::air::book::Book;
use crate::air::door::{Door, End, Turned};
use crate::air::ground::Ground;
use crate::air::{Call, Newest, Teller, lock};
use crate::outside::{AirLimits, AirNews};
use crate::phone::code::Code;
use crate::phone::gate::{Entry, Gate, NewPhone, Paired, PhoneId};
use crate::phone::proof::Seal;
use crate::phone::waits::{Refusals, grown};
use crate::phone::words::{FromPhone, STRANGER_MAX_BYTES, ToPhone, VERSION};

/// The wait after the first time that nobody could be let in by the Mac itself. constant: the least of the code rules.
const ACCEPT_AGAIN: Duration = Duration::from_secs(1); // constant: see above

/// What a hall is made of.
pub(crate) struct Made {
    pub(crate) ground: Arc<dyn Ground>,
    pub(crate) limits: AirLimits,
    pub(crate) seal: Seal,
    pub(crate) book: Arc<Book>,
    pub(crate) speaks: Arc<ServerConfig>,
    pub(crate) tells: Teller,
    pub(crate) calls: SyncSender<Call>,
    pub(crate) newest: Arc<Mutex<Newest>>,
}

/// All doors of one identity of this Mac.
pub struct Hall {
    ground: Arc<dyn Ground>,
    limits: AirLimits,
    speaks: Arc<ServerConfig>,
    tells: Teller,
    calls: SyncSender<Call>,
    gate: Mutex<Gate>,
    book: Arc<Book>,
    refusals: Mutex<Refusals>,
    /// How many doors have not proved anything yet.
    strangers: AtomicUsize,
    /// How many threads there are.
    threads: AtomicUsize,
    /// The doors that are in, one for each phone at most.
    inside: Mutex<HashMap<PhoneId, Arc<Door>>>,
    /// Held while one comes or goes and that is told, so that it is told in the order it happened. The windows never
    /// take it: they may be who the telling waits for.
    comings: Mutex<()>,
    /// Every door, so that all can be shut.
    doors: Mutex<Vec<Weak<Door>>>,
    newest: Arc<Mutex<Newest>>,
}

/// Counts one while it lives.
struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    fn new(count: &'a AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::AcqRel);
        Self(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A door while it is heard: what it has proved, and until when something has to come.
struct Heard {
    random: [u8; 32],
    came: Instant,
    /// Since when the handshake is over.
    shook: Option<Instant>,
    /// When something came last, once it is in.
    is_in: Option<Instant>,
    /// The phone that it is, once it is in.
    who: Option<PhoneId>,
}

impl Hall {
    pub(crate) fn new(made: Made) -> Self {
        Self {
            gate: Mutex::new(Gate::new(made.seal)),
            book: made.book,
            ground: made.ground,
            limits: made.limits,
            speaks: made.speaks,
            tells: made.tells,
            calls: made.calls,
            newest: made.newest,
            refusals: Mutex::default(),
            strangers: AtomicUsize::new(0),
            threads: AtomicUsize::new(0),
            inside: Mutex::default(),
            comings: Mutex::default(),
            doors: Mutex::default(),
        }
    }

    /// Shows a code, or none any more.
    pub(crate) fn show_code(&self, code: Option<Code>) {
        lock(&self.gate).show(code);
    }

    /// Whether a code is there to be used.
    pub(crate) fn has_code(&self) -> bool {
        lock(&self.gate).has_code()
    }

    /// How many threads there are.
    pub(crate) fn threads(&self) -> usize {
        self.threads.load(Ordering::Acquire)
    }

    fn door_of(&self, who: PhoneId) -> Option<Arc<Door>> {
        lock(&self.inside).get(&who).cloned()
    }

    /// The drum may be another one.
    pub(crate) fn has_news(&self) {
        for door in lock(&self.inside).values() {
            door.has_news();
        }
    }

    /// The screen of this phone may be another one.
    pub(crate) fn has_screen(&self, who: PhoneId) {
        if let Some(door) = self.door_of(who) {
            door.has_news();
        }
    }

    /// Says something to a phone, when it is there.
    pub(crate) fn say(&self, who: PhoneId, message: ToPhone) {
        if let Some(door) = self.door_of(who) {
            door.say(message);
        }
    }

    /// A phone that is in the book no more goes, when it is there. One that proves itself at this moment is refused,
    /// since the book is looked at under the same lock.
    pub(crate) fn turn_out(&self, who: PhoneId) {
        if let Some(door) = self.door_of(who) {
            door.shut();
        }
    }

    /// Shuts every door.
    pub(crate) fn shut(&self) {
        let doors: Vec<Arc<Door>> = lock(&self.doors).iter().filter_map(Weak::upgrade).collect();
        for door in doors {
            door.shut();
        }
    }

    /// Accepts until `closed`, on a thread of its own. Whoever closes it knocks once, so that it looks.
    pub(crate) fn accept(self: &Arc<Self>, listener: TcpListener, closed: Arc<AtomicBool>) {
        let hall = Arc::clone(self);
        thread::spawn(move || {
            let _counted = Counted::new(&hall.threads);
            let mut failures = 0;
            // bounded-by: `closed`, which every knock looks at
            loop {
                let came = listener.accept();
                if closed.load(Ordering::Acquire) {
                    return;
                }
                match came {
                    Ok((socket, from)) => {
                        failures = 0;
                        hall.open(socket, from.ip());
                    }
                    Err(error) => {
                        failures += 1;
                        let wait = grown(ACCEPT_AGAIN, hall.limits.look_max, failures);
                        warn!(%error, failures, wait_secs = wait.as_secs(), next = "it is tried again", "no connection accepted");
                        // sync-context: the thread that accepts is its own and does nothing else
                        thread::sleep(wait);
                    }
                }
            }
        });
    }

    /// Opens a door to somebody, when they are heard now and there is room.
    fn open(self: &Arc<Self>, socket: TcpStream, from: IpAddr) {
        let now = Instant::now();
        let is_heard = lock(&self.refusals).hears(from, now);
        let has_room = self.strangers.load(Ordering::Acquire) < self.limits.doors;
        if !is_heard || !has_room {
            debug!(%from, is_heard, has_room, "somebody is not heard");
            return;
        }
        let speaks = Arc::clone(&self.speaks);
        let (door, woken) = match Door::new(socket, from, speaks, self.limits.send) {
            Ok(made) => made,
            Err(error) => {
                warn!(%error, %from, next = "the phone tries again", "no door opened");
                return;
            }
        };
        let mut doors = lock(&self.doors);
        doors.retain(|door| door.strong_count() > 0);
        doors.push(Arc::downgrade(&door));
        drop(doors);
        self.write(&door, woken);
        let hall = Arc::clone(self);
        // Counted here, so that no other door is opened before this one counts.
        self.strangers.fetch_add(1, Ordering::AcqRel);
        thread::spawn(move || hall.hear(&door, now));
    }

    fn write(self: &Arc<Self>, door: &Arc<Door>, woken: Receiver<()>) {
        let (hall, door) = (Arc::clone(self), Arc::clone(door));
        thread::spawn(move || {
            let _counted = Counted::new(&hall.threads);
            let newest = |who| {
                let newest = lock(&hall.newest);
                (Arc::clone(&newest.drum), newest.screens.get(&who).cloned())
            };
            if let Err(error) = door.write(&woken, newest) {
                debug!(%error, from = %door.from(), next = "the door is shut", "nothing more can be said");
            }
            door.shut();
        });
    }

    /// Hears a door to its end.
    fn hear(self: Arc<Self>, door: &Arc<Door>, came: Instant) {
        let _counted = Counted::new(&self.threads);
        // Whether it still counts as a stranger, which it did from the moment it was opened.
        let mut stranger = Some(Stranger(&self.strangers));
        let mut heard = Heard {
            random: [0; 32],
            came,
            shook: None,
            is_in: None,
            who: None,
        };
        if let Err(error) = self.ground.random(&mut heard.random) {
            warn!(%error, next = "the door is shut", "no random numbers");
            door.shut();
            return;
        }
        door.say(ToPhone::Hello {
            version: VERSION,
            random: crate::phone::letters64::written(&heard.random),
        });
        let heard = std::cell::RefCell::new(heard);
        let hears = |message| {
            let who = heard.borrow().who;
            if let Some(who) = who {
                self.take((who, door), message);
            } else {
                let who = self.prove(door, &message, &heard.borrow().random)?;
                heard.borrow_mut().who = Some(who);
                stranger = None;
            }
            heard.borrow_mut().is_in = Some(Instant::now());
            Ok(self.limits.message_max_bytes)
        };
        let patience = || self.patience(door, &mut heard.borrow_mut());
        let end = door.read(STRANGER_MAX_BYTES, hears, patience);
        let who = heard.borrow().who;
        self.leaves(door, (who, came), &end);
    }

    /// Until when something has to come through a door.
    fn patience(&self, door: &Door, heard: &mut Heard) -> Instant {
        if let Some(last) = heard.is_in {
            return last + self.limits.quiet;
        }
        if heard.shook.is_none() && !door.shakes_hands() {
            heard.shook = Some(Instant::now());
        }
        match heard.shook {
            Some(shook) => shook + self.limits.finger,
            None => heard.came + self.limits.send,
        }
    }

    /// Hears what somebody has for a proof, and lets them in.
    fn prove(&self, door: &Arc<Door>, said: &FromPhone, random: &[u8; 32]) -> Result<PhoneId, End> {
        let now = Instant::now();
        let phones = self.book.phones();
        let entry = lock(&self.gate).hear(said, &phones, random, now);
        let who = match entry {
            Ok(Entry::In(paired)) => Ok(paired.id),
            Ok(Entry::Scanned(paired)) => Ok(self.scanned(&paired)),
            Ok(Entry::Pairs(new)) => self.pair(new),
            Err(why) => {
                let wait = lock(&self.refusals).note(door.from(), self.limits.refuse_max, now);
                info!(from = %door.from(), ?why, wait_secs = wait.as_secs(), "somebody is refused");
                Err(End::Turned(Turned::NoProof))
            }
        };
        let came = who.and_then(|who| self.comes_in(door, who).map(|()| who));
        match came {
            Ok(_) => lock(&self.refusals).forget(door.from()),
            Err(_) => door.say_last(ToPhone::No),
        }
        came
    }

    /// Writes a phone down that has the code, and then it is one of the phones. Wireless is on from then on.
    fn pair(&self, new: NewPhone) -> Result<PhoneId, End> {
        let paired = self.book.add(new).map_err(|error| {
            warn!(%error, next = "the phone is not let in", "a phone could not be written down");
            self.tells.tell(AirNews::Trouble(error.to_string()));
            End::Turned(Turned::NotKept)
        })?;
        info!(phone = paired.id, "a phone is paired");
        Ok(self.is_used(&paired))
    }

    /// A phone that is paired has scanned the code: wireless is on from then on.
    fn scanned(&self, paired: &Paired) -> PhoneId {
        if let Err(error) = self.book.turn(true) {
            warn!(%error, next = "wireless is on until Draken ends", "whether wireless is on could not be written");
            self.tells.tell(AirNews::Trouble(error.to_string()));
        }
        self.is_used(paired)
    }

    /// The code is used now, by this phone.
    fn is_used(&self, paired: &Paired) -> PhoneId {
        self.tells.tell(AirNews::Paired {
            id: paired.id,
            name: paired.name.clone(),
        });
        // safe-because: with no room for it the port stays open until the time of the code is over, and the code is used all the same
        self.calls.try_send(Call::Used).unwrap_or_default();
        paired.id
    }

    /// Lets a phone in that has proved itself. It may have been removed since: then it is refused.
    fn comes_in(&self, door: &Arc<Door>, who: PhoneId) -> Result<(), End> {
        let comings = lock(&self.comings);
        let mut inside = lock(&self.inside);
        if !self.book.has(who) {
            info!(from = %door.from(), phone = who, "a phone is refused that was removed");
            return Err(End::Turned(Turned::NoProof));
        }
        let before = inside.insert(who, Arc::clone(door));
        drop(inside);
        self.tells.tell(AirNews::In(who));
        drop(comings);
        if let Some(before) = before {
            before.shut();
        }
        info!(from = %door.from(), phone = who, "a phone is in");
        door.say(ToPhone::In {
            alive_secs: self.limits.alive.as_secs(),
        });
        door.belongs_to(who);
        Ok(())
    }

    /// Does what the phone says once it is in.
    fn take(&self, (who, door): (PhoneId, &Arc<Door>), said: FromPhone) {
        match said {
            FromPhone::Alive => door.say(ToPhone::Alive),
            FromPhone::Does(does) => {
                // One that was removed, or that is in by a newer door, has no hand in the terminals any more.
                let inside = self.door_of(who);
                if self.book.has(who) && inside.is_some_and(|one| Arc::ptr_eq(&one, door)) {
                    self.tells.tell(AirNews::Does(who, does));
                }
            }
            FromPhone::Pair { .. } | FromPhone::Login { .. } => {
                debug!("the phone proves once more what it has proved");
            }
        }
    }

    fn leaves(&self, door: &Arc<Door>, (who, came): (Option<PhoneId>, Instant), end: &End) {
        let now = Instant::now();
        let long = now.saturating_duration_since(came).as_secs();
        info!(from = %door.from(), phone = who, ?end, long_secs = long, "a door ends");
        // One that is refused is told so by the thread that writes, which shuts the door then.
        if !matches!(end, End::Turned(_)) {
            door.shut();
        }
        let Some(who) = who else {
            return;
        };
        let _comings = lock(&self.comings);
        let mut inside = lock(&self.inside);
        if inside.get(&who).is_some_and(|one| Arc::ptr_eq(one, door)) {
            inside.remove(&who);
            drop(inside);
            self.tells.tell(AirNews::Out(who));
        }
    }
}

/// Somebody who has proved nothing yet. It was counted when its door was opened.
struct Stranger<'a>(&'a AtomicUsize);

impl Drop for Stranger<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Lets a listener look whether it is closed, by one connection of its own.
pub(crate) fn knock(listener: &std::net::SocketAddr, limit: Duration) -> io::Result<()> {
    TcpStream::connect_timeout(listener, limit).map(drop)
}
