//! One connection. One thread reads and one writes, and the TLS state between them is locked only while bytes go in
//! or out of it, never while the network is waited for.

use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rustls::{ServerConfig, ServerConnection};

use crate::air::lock;
use crate::phone::gate::PhoneId;
use crate::phone::rows::Shown;
use crate::phone::words::{Broken, Drum, FromPhone, ToPhone, next, written};

/// How many bytes are read at a time. constant: a TLS record is at most as long.
const PIECE: usize = 16_384;
/// So many messages wait for a phone at most, beside the newest drum. constant: what is said besides pictures is
/// little; one that takes none of it is gone.
const WAITING: usize = 16;

/// What goes to the phone next.
#[derive(Default)]
struct Mail {
    queue: VecDeque<ToPhone>,
    /// The phone that it belongs to, which sees the terminals; none before that has proved itself.
    who: Option<PhoneId>,
    /// The drum that it saw last.
    drum: Option<Arc<Drum>>,
    /// The screen that it saw last.
    screen: Option<Arc<Shown>>,
    /// Whether the connection ends when all is written.
    is_last: bool,
}

/// The newest drum, none before the windows have shown one, and the newest screen of the terminal that is open on one phone.
type Now = (Option<Arc<Drum>>, Option<Arc<Shown>>);

/// One connection, as both of its threads and the hall hold it.
pub struct Door {
    socket: TcpStream,
    from: IpAddr,
    tls: Mutex<ServerConnection>,
    mail: Mutex<Mail>,
    writes: SyncSender<()>,
    is_shut: AtomicBool,
}

/// Why somebody was not let in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turned {
    /// It proved nothing.
    NoProof,
    /// The phone could not be written down.
    NotKept,
}

/// Why a door ended.
#[derive(Debug)]
pub enum End {
    /// The other side ended it, or this one.
    Closed,
    /// Nothing came for too long.
    Silent,
    /// What came was no message, or not allowed.
    Refused(Broken),
    /// It was not let in, and is told so.
    Turned(Turned),
    /// The network or the encryption failed.
    Failed(io::Error),
}

impl Door {
    /// A door on a socket. The other value goes to `write`.
    ///
    /// # Errors
    /// When the socket takes no time limit, or TLS cannot begin.
    pub fn new(
        socket: TcpStream,
        from: IpAddr,
        speaks: Arc<ServerConfig>,
        send: Duration,
    ) -> io::Result<(Arc<Self>, Receiver<()>)> {
        socket.set_write_timeout(Some(send))?;
        socket.set_nodelay(true)?;
        let mut tls = ServerConnection::new(speaks).map_err(io::Error::other)?;
        // What waits is held small by the mail; one message may be longer than the usual limit.
        tls.set_buffer_limit(None);
        let (writes, written) = sync_channel(1);
        let door = Self {
            socket,
            from,
            tls: Mutex::new(tls),
            mail: Mutex::default(),
            writes,
            is_shut: AtomicBool::new(false),
        };
        Ok((Arc::new(door), written))
    }

    /// Who is there.
    #[must_use]
    pub const fn from(&self) -> IpAddr {
        self.from
    }

    fn wake_writer(&self) {
        // safe-because: while the last wake waits for the writer, one more says nothing new
        self.writes.try_send(()).unwrap_or_default();
    }

    /// Says something. A phone for which too much waits already is gone.
    pub fn say(&self, message: ToPhone) {
        let mut mail = lock(&self.mail);
        if mail.queue.len() >= WAITING {
            drop(mail);
            self.shut();
            return;
        }
        mail.queue.push_back(message);
        drop(mail);
        self.wake_writer();
    }

    /// Says a last thing, and ends when that is written.
    pub fn say_last(&self, message: ToPhone) {
        lock(&self.mail).is_last = true;
        self.say(message);
    }

    /// From now on it belongs to this phone, which sees the terminals.
    pub fn belongs_to(&self, who: PhoneId) {
        lock(&self.mail).who = Some(who);
        self.wake_writer();
    }

    /// The drum or the screen may be another one.
    pub fn has_news(&self) {
        self.wake_writer();
    }

    /// Ends the connection at once. Both threads hear of it.
    pub fn shut(&self) {
        self.is_shut.store(true, Ordering::Release);
        // safe-because: a socket that the other side has shut is shut
        self.socket.shutdown(Shutdown::Both).unwrap_or_default();
        self.wake_writer();
    }

    /// Whether the handshake is not over yet.
    #[must_use]
    pub fn shakes_hands(&self) -> bool {
        lock(&self.tls).is_handshaking()
    }

    /// Reads until the end. `hears` gets each message and answers how large the next one may be; `patience` says until
    /// when something has to come.
    pub fn read(
        &self,
        first_max_bytes: usize,
        mut hears: impl FnMut(FromPhone) -> Result<usize, End>,
        mut patience: impl FnMut() -> Instant,
    ) -> End {
        let mut most_bytes = first_max_bytes;
        let (mut piece, mut came) = (vec![0; PIECE], Vec::new());
        // bounded-by: the end of the connection, or the time that `patience` gives
        loop {
            let left = patience().saturating_duration_since(Instant::now());
            if left.is_zero() {
                return End::Silent;
            }
            if let Err(error) = self.socket.set_read_timeout(Some(left)) {
                return End::Failed(error);
            }
            let read = match (&self.socket).read(&mut piece) {
                Ok(0) => return End::Closed,
                Ok(read) => read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return End::Silent;
                }
                Err(_) if self.is_shut.load(Ordering::Acquire) => return End::Closed,
                Err(error) => return End::Failed(error),
            };
            let new = piece.get(..read).unwrap_or(&[]);
            // What it may say at once is limited before it is opened: one message more than it is allowed.
            if let Err(error) = self.open(new, &mut came) {
                return End::Failed(error);
            }
            // bounded-by: what came, as each turn takes a message of it away
            loop {
                match next(&mut came, most_bytes) {
                    Ok(None) => break,
                    Ok(Some(message)) => match hears(message) {
                        Ok(most) => most_bytes = most,
                        Err(end) => return end,
                    },
                    Err(broken) => return End::Refused(broken),
                }
            }
        }
    }

    /// Gives what came to TLS, and takes out what it holds.
    fn open(&self, mut new: &[u8], came: &mut Vec<u8>) -> io::Result<()> {
        let mut tls = lock(&self.tls);
        // bounded-by: what came in one piece
        while !new.is_empty() {
            tls.read_tls(&mut new)?;
            let state = tls.process_new_packets().map_err(io::Error::other)?;
            let ready = state.plaintext_bytes_to_read();
            let held = came.len();
            came.resize(held + ready, 0);
            if let Some(room) = came.get_mut(held..) {
                tls.reader().read_exact(room)?;
            }
        }
        let has_answer = tls.wants_write();
        drop(tls);
        if has_answer {
            self.wake_writer();
        }
        Ok(())
    }

    /// Writes until the end: whenever it is woken, all there is. `now` gives the newest drum and the screen of a phone.
    ///
    /// # Errors
    /// What the connection says when it is gone, or when a write takes too long.
    pub fn write(&self, woken: &Receiver<()>, now: impl Fn(PhoneId) -> Now) -> io::Result<()> {
        let mut bytes = Vec::new();
        while woken.recv().is_ok() && !self.is_shut.load(Ordering::Acquire) {
            // bounded-by: what there is to say, as each turn takes some of it away
            while self.sealed(&now, &mut bytes)? {
                (&self.socket).write_all(&bytes)?;
            }
            let mail = lock(&self.mail);
            if mail.is_last && mail.queue.is_empty() && !lock(&self.tls).is_handshaking() {
                drop(mail);
                self.shut();
                return Ok(());
            }
        }
        Ok(())
    }

    /// The bytes that go out next. Answers whether there are any.
    fn sealed(&self, now: impl Fn(PhoneId) -> Now, into: &mut Vec<u8>) -> io::Result<bool> {
        into.clear();
        let message = self.next_said(now);
        let mut tls = lock(&self.tls);
        if let Some(message) = message {
            let plain = written(&message).map_err(io::Error::other)?;
            tls.writer().write_all(&plain)?;
        }
        // bounded-by: what TLS holds
        while tls.wants_write() {
            tls.write_tls(into)?;
        }
        Ok(!into.is_empty())
    }

    /// The next message: what waits first, then what is new on the screen that is open, and then on the drum.
    fn next_said(&self, now: impl Fn(PhoneId) -> Now) -> Option<ToPhone> {
        let mut mail = lock(&self.mail);
        if let Some(message) = mail.queue.pop_front() {
            return Some(message);
        }
        let (drum, screen) = now(mail.who?);
        let news = screen
            .as_ref()
            .and_then(|screen| screen.news(mail.screen.as_deref()));
        mail.screen = screen;
        if let Some(news) = news {
            return Some(ToPhone::Screen(news));
        }
        let drum = drum?;
        let news = drum.news(mail.drum.as_deref())?;
        mail.drum = Some(drum);
        Some(ToPhone::Drum(news))
    }
}
