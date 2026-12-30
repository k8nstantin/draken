//! Where the doors are: who is heard, who is in, and what becomes of what they say.

use std::io;
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use rustls::ServerConfig;
use tracing::{debug, info, warn};

use crate::air::door::{Door, End, Turned};
use crate::air::ground::{Ground, Kept};
use crate::air::{Call, Newest, Teller, lock};
use crate::outside::{AirLimits, AirNews};
use crate::phone::code::Code;
use crate::phone::gate::{Entry, Gate, Paired};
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
    pub(crate) paired: Option<Paired>,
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
    refusals: Mutex<Refusals>,
    /// How many doors have not proved anything yet.
    strangers: AtomicUsize,
    /// How many threads there are.
    threads: AtomicUsize,
    /// The door that is in.
    inside: Mutex<Option<Arc<Door>>>,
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
}

impl Hall {
    pub(crate) fn new(made: Made) -> Self {
        Self {
            gate: Mutex::new(Gate::new(made.seal, made.paired)),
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
            doors: Mutex::default(),
        }
    }

    /// Shows a code, or none any more.
    pub(crate) fn show_code(&self, code: Option<Code>) {
        lock(&self.gate).show(code);
    }

    /// The phone that is paired.
    pub(crate) fn paired(&self) -> Option<Paired> {
        lock(&self.gate).paired().cloned()
    }

    /// How many threads there are.
    pub(crate) fn threads(&self) -> usize {
        self.threads.load(Ordering::Acquire)
    }

    /// The drum or the screen may be another one.
    pub(crate) fn has_news(&self) {
        let inside = lock(&self.inside).clone();
        if let Some(door) = inside {
            door.has_news();
        }
    }

    /// Says something to the phone, when it is there.
    pub(crate) fn say(&self, message: ToPhone) {
        let inside = lock(&self.inside).clone();
        if let Some(door) = inside {
            door.say(message);
        }
    }

    /// Nobody is the phone any more, and whoever is there goes.
    pub(crate) fn forget(&self) {
        lock(&self.gate).forget();
        self.shut();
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
            let newest = || {
                let newest = lock(&hall.newest);
                (Arc::clone(&newest.drum), newest.screen.clone())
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
            let is_in = heard.borrow().is_in.is_some();
            if !is_in {
                self.prove(door, &message, &heard.borrow().random)?;
                stranger = None;
            }
            heard.borrow_mut().is_in = Some(Instant::now());
            if is_in {
                self.take(door, message);
            }
            Ok(self.limits.message_max_bytes)
        };
        let patience = || self.patience(door, &mut heard.borrow_mut());
        let end = door.read(STRANGER_MAX_BYTES, hears, patience);
        let was_in = heard.borrow().is_in.is_some();
        self.leaves(door, (was_in, came), &end);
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
    fn prove(&self, door: &Arc<Door>, said: &FromPhone, random: &[u8; 32]) -> Result<(), End> {
        let now = Instant::now();
        let entry = lock(&self.gate).hear(said, random, now);
        let who = match entry {
            Ok(Entry::In(paired)) => Ok(paired),
            Ok(Entry::Scanned(paired) | Entry::Pairs(paired)) => self.pair(paired),
            Err(why) => {
                let wait = lock(&self.refusals).note(door.from(), self.limits.refuse_max, now);
                info!(from = %door.from(), ?why, wait_secs = wait.as_secs(), "somebody is refused");
                Err(End::Turned(Turned::NoProof))
            }
        };
        let came = who.and_then(|who| self.comes_in(door, &who));
        match came {
            Ok(()) => lock(&self.refusals).forget(door.from()),
            Err(_) => door.say_last(ToPhone::No),
        }
        came
    }

    /// Writes a phone down that has the code, and then it is the phone: one that is new, or the one that is paired and
    /// has scanned the code. Wireless is on from then on.
    fn pair(&self, paired: Paired) -> Result<Paired, End> {
        let kept = Kept {
            paired: Some(paired.clone()),
            is_on: true,
        };
        if let Err(error) = self.ground.keep(&kept) {
            warn!(%error, next = "the phone is not paired", "the phone could not be written down");
            self.tells.tell(AirNews::Trouble(error.to_string()));
            return Err(End::Turned(Turned::NotKept));
        }
        let before = lock(&self.gate).is_paired(paired.clone());
        let before = before.filter(|before| before.key != paired.key);
        info!(takes_a_place = before.is_some(), "a phone is paired");
        self.tells.tell(AirNews::Paired {
            name: paired.name.clone(),
            before: before.map(|before| before.name),
        });
        // One that has no room for it asks the gate all the same before it stops to listen.
        // safe-because: the tower looks at who is paired with each call
        self.calls.try_send(Call::Paired).unwrap_or_default();
        Ok(paired)
    }

    /// Lets a phone in that has proved itself. Another one may have taken its place since, or it was removed: then it
    /// is refused.
    fn comes_in(&self, door: &Arc<Door>, who: &Paired) -> Result<(), End> {
        let mut inside = lock(&self.inside);
        if lock(&self.gate).paired() != Some(who) {
            info!(from = %door.from(), "a phone is refused that is the phone no more");
            return Err(End::Turned(Turned::NoProof));
        }
        let before = inside.replace(Arc::clone(door));
        drop(inside);
        if let Some(before) = before {
            before.shut();
        }
        info!(from = %door.from(), "the phone is in");
        door.say(ToPhone::In {
            alive_secs: self.limits.alive.as_secs(),
        });
        door.shows_all();
        self.tells.tell(AirNews::In);
        Ok(())
    }

    /// Does what the phone says once it is in.
    fn take(&self, door: &Arc<Door>, said: FromPhone) {
        match said {
            FromPhone::Alive => door.say(ToPhone::Alive),
            FromPhone::Does(does) => {
                // One that was removed, or whose place was taken, has no hand in the terminals any more.
                let inside = lock(&self.inside).clone();
                if inside.is_some_and(|one| Arc::ptr_eq(&one, door)) {
                    self.tells.tell(AirNews::Does(does));
                }
            }
            FromPhone::Pair { .. } | FromPhone::Login { .. } => {
                debug!("the phone proves once more what it has proved");
            }
        }
    }

    fn leaves(&self, door: &Arc<Door>, (was_in, came): (bool, Instant), end: &End) {
        let now = Instant::now();
        let long = now.saturating_duration_since(came).as_secs();
        info!(from = %door.from(), was_in, ?end, long_secs = long, "a door ends");
        // One that is refused is told so by the thread that writes, which shuts the door then.
        if !matches!(end, End::Turned(_)) {
            door.shut();
        }
        let mut inside = lock(&self.inside);
        if inside.as_ref().is_some_and(|one| Arc::ptr_eq(one, door)) {
            *inside = None;
            drop(inside);
            self.tells.tell(AirNews::Out);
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
