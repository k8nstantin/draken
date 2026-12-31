//! Who is paired and whether wireless is on, in memory and as it is written down. Every change goes through here,
//! under one lock, so that a pairing, a removal and Turn off never write over each other.

use std::sync::{Arc, Mutex};

use tracing::warn;

use crate::air::ground::{Ground, Kept};
use crate::air::lock;
use crate::error::Error;
use crate::phone::gate::{NewPhone, Paired, PhoneId};

/// What is kept of the phones.
pub struct Book {
    ground: Arc<dyn Ground>,
    kept: Mutex<Kept>,
}

impl Book {
    /// Opens it. What cannot be read is told, and then nobody is paired and wireless is off.
    pub(crate) fn open(ground: Arc<dyn Ground>) -> (Self, Option<Error>) {
        let (kept, error) = match ground.kept() {
            Ok(kept) => (kept, None),
            Err(error) => {
                warn!(%error, next = "no phone is paired, and wireless is off", "what was kept of the phones is not read");
                (Kept::default(), Some(error))
            }
        };
        let kept = Mutex::new(kept);
        (Self { ground, kept }, error)
    }

    /// What is kept by now.
    pub(crate) fn kept(&self) -> Kept {
        lock(&self.kept).clone()
    }

    /// The phones that are paired.
    pub(crate) fn phones(&self) -> Vec<Paired> {
        lock(&self.kept).phones.clone()
    }

    /// Whether this phone is paired still.
    pub(crate) fn has(&self, id: PhoneId) -> bool {
        lock(&self.kept).phones.iter().any(|phone| phone.id == id)
    }

    /// Whether there is a phone to listen for.
    pub(crate) fn has_reason(&self) -> bool {
        let kept = lock(&self.kept);
        kept.is_on && !kept.phones.is_empty()
    }

    /// Writes a phone down that has the code; wireless is on from then on. When it cannot be written nothing changes.
    pub(crate) fn add(&self, new: NewPhone) -> Result<Paired, Error> {
        let mut kept = lock(&self.kept);
        let paired = new.beside(&kept.phones);
        let mut phones = kept.phones.clone();
        phones.push(paired.clone());
        let after = Kept {
            phones,
            is_on: true,
        };
        self.ground.keep(&after)?;
        *kept = after;
        Ok(paired)
    }

    /// Wireless goes on or off. It does so also when that could not be written.
    pub(crate) fn turn(&self, is_on: bool) -> Result<(), Error> {
        let mut kept = lock(&self.kept);
        if kept.is_on == is_on || kept.phones.is_empty() {
            return Ok(());
        }
        kept.is_on = is_on;
        self.ground.keep(&kept)
    }

    /// Takes a phone out. It is out also when that could not be written. Answers whether one is left.
    pub(crate) fn remove(&self, id: PhoneId) -> (bool, Result<(), Error>) {
        let mut kept = lock(&self.kept);
        let before = kept.phones.len();
        kept.phones.retain(|phone| phone.id != id);
        if kept.phones.is_empty() || kept.phones.len() == before {
            return (!kept.phones.is_empty(), Ok(()));
        }
        (true, self.ground.keep(&kept))
    }

    /// Takes all of them out, and what this Mac was known by.
    pub(crate) fn forget(&self) -> Result<(), Error> {
        let mut kept = lock(&self.kept);
        *kept = Kept::default();
        self.ground.forget()
    }
}
