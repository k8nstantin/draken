//! The thread that carries out the orders: it makes the identity of the Mac, listens as long as there is a reason to,
//! and goes on listening where the Mac is when its address changes.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::air::book::Book;
use crate::air::ground::Ground;
use crate::air::hall::{Hall, Made, knock};
use crate::air::identity::Identity;
use crate::air::{Call, Newest, Teller, lock};
use crate::error::Error;
use crate::outside::{AirLimits, AirNews};
use crate::phone::code::{Code, Place};
use crate::phone::gate::PhoneId;
use crate::phone::order::AirOrder;
use crate::phone::proof::Seal;
use crate::phone::told::Told;
use crate::phone::waits::{grown, spread};

/// The least wait before it is tried again to listen. constant: the least of the code rules.
const LEAST: Duration = Duration::from_secs(1); // constant: see above
/// How often it is looked whether the threads have ended, at the end. constant: a stop is not felt.
const LOOKS: Duration = Duration::from_millis(5); // constant: see above

/// A port that is listened at.
struct Listening {
    at: SocketAddr,
    closed: Arc<AtomicBool>,
}

/// Where the hall is put for the windows, and what the phones see.
type Shared = (Arc<Mutex<Option<Arc<Hall>>>>, Arc<Mutex<Newest>>);

pub(crate) struct Tower {
    ground: Arc<dyn Ground>,
    limits: AirLimits,
    calls: SyncSender<Call>,
    called: Receiver<Call>,
    tells: Teller,
    hall: Arc<Mutex<Option<Arc<Hall>>>>,
    newest: Arc<Mutex<Newest>>,
    stops: Arc<AtomicBool>,
    book: Arc<Book>,
    seal: Option<Seal>,
    /// A code that is shown.
    code: Option<Code>,
    /// Whether the letters of that code are still to be told.
    owes_code: bool,
    listening: Option<Listening>,
    /// How often it could not listen, in a row.
    failures: u32,
    /// When it is tried again, or looked again where the Mac is.
    again: Option<Instant>,
}

impl Tower {
    pub(crate) fn new(
        (ground, limits): (Arc<dyn Ground>, AirLimits),
        (calls, called): (SyncSender<Call>, Receiver<Call>),
        tells: Teller,
        (hall, newest): Shared,
        stops: Arc<AtomicBool>,
    ) -> Self {
        let (book, error) = Book::open(Arc::clone(&ground));
        if let Some(error) = error {
            tells.tell(AirNews::Trouble(error.to_string()));
        }
        Self {
            ground,
            limits,
            calls,
            called,
            tells,
            hall,
            newest,
            stops,
            book: Arc::new(book),
            seal: None,
            code: None,
            owes_code: false,
            listening: None,
            failures: 0,
            again: None,
        }
    }

    /// Runs until there is nothing to listen for, or it is stopped.
    pub(crate) fn run(mut self, first: AirOrder) {
        self.tell_kept();
        self.carry_out(first);
        let _quick = self.has_reason().then(|| self.ground.stays_quick());
        // bounded-by: a stop, or the end of all reasons to listen; each turn waits for a call or a time
        while !self.stops.load(Ordering::Acquire) && self.has_reason() {
            self.listen();
            match self.wait() {
                Ok(Call::Order(order)) => self.carry_out(order),
                Ok(Call::Used) => self.is_used(),
                Ok(Call::Stop) => {}
                Err(RecvTimeoutError::Timeout) => self.time_is_over(),
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.end();
    }

    fn tell_kept(&self) {
        let kept = self.book.kept();
        let known = kept.phones.into_iter().map(|phone| (phone.id, phone.name));
        self.tells.tell(AirNews::Kept {
            phones: known.collect(),
            is_on: kept.is_on,
        });
    }

    /// Whether there is somebody to listen for.
    fn has_reason(&self) -> bool {
        self.code.is_some() || self.book.has_reason()
    }

    /// Waits for a call, and no longer than until something is due.
    fn wait(&self) -> Result<Call, RecvTimeoutError> {
        let code = self.code.as_ref().map(Code::until);
        let due = [code, self.again].into_iter().flatten().min();
        match due {
            Some(due) => {
                let left = due.saturating_duration_since(Instant::now());
                self.called.recv_timeout(left)
            }
            None => self
                .called
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected),
        }
    }

    fn time_is_over(&mut self) {
        let now = Instant::now();
        if self.code.as_ref().is_some_and(|code| !code.is_good(now)) {
            self.no_code();
            info!("the time of a code is over");
            self.tells.tell(AirNews::CodeOver);
        }
        if self.again.is_some_and(|again| now >= again) {
            self.again = None;
        }
    }

    fn carry_out(&mut self, order: AirOrder) {
        info!(?order, "wireless is ordered");
        match order {
            AirOrder::AsKept => {}
            AirOrder::Code => self.new_code(),
            AirOrder::NoCode => self.no_code(),
            AirOrder::On => self.turn(true),
            AirOrder::Off => {
                self.no_code();
                self.turn(false);
            }
            AirOrder::Remove(who) => self.remove(who),
            AirOrder::RemoveAll => self.remove_all(),
        }
        // What the operator orders is tried at once.
        self.again = None;
        self.failures = 0;
    }

    fn new_code(&mut self) {
        let count = self.book.phones().len();
        if count >= self.limits.most {
            info!(
                count,
                "no code is shown, since no more phones may be paired"
            );
            self.no_code();
            self.tells.tell(AirNews::Full(count));
            return;
        }
        let mut random = [0; 16];
        if let Err(error) = self.ground.random(&mut random) {
            warn!(%error, next = "no code is shown", "no random numbers");
            self.tells.tell(AirNews::Trouble(error.to_string()));
            return;
        }
        self.code = Some(Code::new(random, Instant::now(), self.limits.code));
        self.owes_code = true;
    }

    fn no_code(&mut self) {
        self.code = None;
        self.owes_code = false;
        if let Some(hall) = lock(&self.hall).as_ref() {
            hall.show_code(None);
        }
    }

    /// Wireless goes on or off, and that is remembered.
    fn turn(&mut self, is_on: bool) {
        if let Err(error) = self.book.turn(is_on) {
            warn!(%error, next = "it is as ordered until Draken ends", "whether wireless is on could not be written");
            self.tells.tell(AirNews::Trouble(error.to_string()));
        }
        self.tell_kept();
    }

    /// Forgets one phone, and the others stay in. With the last one goes what this Mac was known by.
    fn remove(&mut self, who: PhoneId) {
        let (is_one_left, written) = self.book.remove(who);
        if !is_one_left {
            self.remove_all();
            return;
        }
        if let Some(hall) = lock(&self.hall).as_ref() {
            hall.turn_out(who);
        }
        if let Err(error) = written {
            warn!(%error, phone = who, next = "it is let in no more until Draken ends, and may be after that", "a phone could not be deleted");
            self.tells.tell(AirNews::Trouble(error.to_string()));
        }
        info!(phone = who, "a phone is removed");
        self.tell_kept();
    }

    /// Forgets every phone, and what this Mac was known by.
    fn remove_all(&mut self) {
        let forgotten = self.book.forget();
        let hall = lock(&self.hall).take();
        if let Some(hall) = hall {
            hall.show_code(None);
            hall.shut();
        }
        self.close();
        self.seal = None;
        self.no_code();
        if let Err(error) = forgotten {
            warn!(%error, next = "it is of no use any more", "something of the phones is left");
            self.tells.tell(AirNews::Trouble(error.to_string()));
        }
        info!("no phone is paired any more");
        self.tell_kept();
    }

    /// A phone has used the code.
    fn is_used(&mut self) {
        // One that was ordered meanwhile and is not with the hall yet stays.
        let hall = lock(&self.hall).clone();
        if !self.owes_code && hall.is_some_and(|hall| !hall.has_code()) {
            self.code = None;
        }
    }

    /// Listens where the Mac is, when it does not yet or its address is another one, and tells the letters of a code.
    fn listen(&mut self) {
        let is_due = self.again.is_none();
        if is_due && let Err(error) = self.try_to_listen() {
            self.close();
            self.failures = self.failures.saturating_add(1);
            let mut chance = [0; 8];
            // Without random numbers it waits the whole time.
            let chance = match self.ground.random(&mut chance) {
                Ok(()) => u64::from_le_bytes(chance),
                Err(_) => u64::MAX,
            };
            let whole = grown(self.limits.look, self.limits.look_max, self.failures);
            let wait = spread(whole, LEAST, chance);
            warn!(%error, failures = self.failures, wait_ms = wait.as_millis(), next = "it is tried again", "nobody is listened to");
            self.tells.tell(AirNews::Fails(error.to_string()));
            // clock-edge: the wait was decided by `grown` and `spread`
            self.again = Some(Instant::now() + wait);
        }
    }

    fn try_to_listen(&mut self) -> Result<(), Error> {
        let address = self.address().map_err(|error| {
            info!(%error, "this Mac has no address");
            Error::NoWifi
        })?;
        let is_there = self
            .listening
            .as_ref()
            .is_some_and(|one| one.at.ip() == address);
        if !is_there {
            self.close();
            let hall = self.the_hall()?;
            let listener = TcpListener::bind((address, self.limits.port));
            let listener = listener.and_then(|listener| Ok((listener.local_addr()?, listener)));
            let (at, listener) = listener.map_err(|cause| Error::Listening {
                port: self.limits.port,
                cause,
            })?;
            let closed = Arc::new(AtomicBool::new(false));
            hall.accept(listener, Arc::clone(&closed));
            info!(%at, "the phone is listened for");
            self.listening = Some(Listening { at, closed });
            self.tells.tell(AirNews::Listens);
        }
        self.failures = 0;
        // clock-edge: the thread that waits; nothing is decided here
        self.again = Some(Instant::now() + self.limits.look);
        self.tell_code()
    }

    fn address(&self) -> Result<Ipv4Addr, Error> {
        if self.limits.address.is_empty() {
            return self
                .ground
                .address(&self.limits.interface, self.limits.send);
        }
        self.limits.address.parse().map_err(|_| Error::Said {
            program: "phone_address",
            wrong: "it is no address",
        })
    }

    /// The hall, which begins with the identity of this Mac.
    fn the_hall(&mut self) -> Result<Arc<Hall>, Error> {
        if let Some(hall) = lock(&self.hall).as_ref() {
            return Ok(Arc::clone(hall));
        }
        let identity = match self.ground.identity()? {
            Some(identity) => identity,
            None => {
                let made = Identity::make()?;
                self.ground.keep_identity(&made)?;
                made
            }
        };
        let seal = identity.seal();
        let hall = Arc::new(Hall::new(Made {
            ground: Arc::clone(&self.ground),
            limits: self.limits.clone(),
            seal,
            book: Arc::clone(&self.book),
            speaks: identity.speaks()?,
            tells: self.tells.clone(),
            calls: self.calls.clone(),
            newest: Arc::clone(&self.newest),
        }));
        self.seal = Some(seal);
        *lock(&self.hall) = Some(Arc::clone(&hall));
        Ok(hall)
    }

    /// Gives a new code to the hall, and its letters to the windows.
    fn tell_code(&mut self) -> Result<(), Error> {
        let (Some(code), Some(seal), Some(listening)) = (&self.code, self.seal, &self.listening)
        else {
            return Ok(());
        };
        if !self.owes_code {
            return Ok(());
        }
        let std::net::IpAddr::V4(address) = listening.at.ip() else {
            return Ok(());
        };
        let place = Place {
            address,
            port: listening.at.port(),
            name: self.ground.name(self.limits.send)?,
        };
        if let Some(hall) = lock(&self.hall).as_ref() {
            hall.show_code(Some(code.clone()));
        }
        self.tells.tell(AirNews::Code(Told(code.letters(
            &self.limits.page,
            &place,
            &seal,
        ))));
        self.owes_code = false;
        Ok(())
    }

    /// Listens no more. Who is in stays in.
    fn close(&mut self) {
        let Some(Listening { at, closed }) = self.listening.take() else {
            return;
        };
        closed.store(true, Ordering::Release);
        if let Err(error) = knock(&at, self.limits.send) {
            // An address the Mac has no more cannot be knocked at, and accepts nobody either.
            warn!(%error, %at, next = "its thread ends with the next connection", "a closed port is not told");
        }
        info!(%at, "the phone is listened for no more");
    }

    fn end(&mut self) {
        self.close();
        let hall = lock(&self.hall).take();
        let Some(hall) = hall else {
            return;
        };
        hall.shut();
        // clock-edge: the thread that waits; nothing is decided here
        let until = Instant::now() + self.limits.send;
        // bounded-by: the time a write may take
        while hall.threads() > 0 && Instant::now().le(&until) {
            // sync-context: the tower is a thread of its own and has nothing else to do any more
            thread::sleep(LOOKS);
        }
        info!(left = hall.threads(), "the talk with the phone has ended");
    }
}
