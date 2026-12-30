//! What the talk with a phone needs of the Mac, one call each: a test counts them, fails them and holds them.

use std::any::Any;
use std::net::Ipv4Addr;
use std::time::Duration;

use crate::air::identity::Identity;
use crate::error::Error;
use crate::phone::gate::Paired;

/// What is remembered over a restart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// The phones that are paired, in the order they were.
    pub phones: Vec<Paired>,
    /// Whether wireless is on.
    pub is_on: bool,
}

/// The calls. Each may fail, and any may take long, so they are made by the threads of the talk alone.
pub trait Ground: Send + Sync {
    /// The address of an interface of this Mac.
    ///
    /// # Errors
    /// When it has none, or the Mac does not tell inside the limit.
    fn address(&self, interface: &str, limit: Duration) -> Result<Ipv4Addr, Error>;
    /// The name of this Mac on its network, with its ending.
    ///
    /// # Errors
    /// When the Mac does not tell it inside the limit.
    fn name(&self, limit: Duration) -> Result<String, Error>;
    /// What was kept; nothing paired when there is none.
    ///
    /// # Errors
    /// When it cannot be read, or is not what was written.
    fn kept(&self) -> Result<Kept, Error>;
    /// Keeps this.
    ///
    /// # Errors
    /// When it cannot be written whole; then what was there stays.
    fn keep(&self, kept: &Kept) -> Result<(), Error>;
    /// What this Mac is known by; `None` when it has not made one.
    ///
    /// # Errors
    /// When it cannot be read, or is damaged.
    fn identity(&self) -> Result<Option<Identity>, Error>;
    /// Keeps what this Mac is known by.
    ///
    /// # Errors
    /// When it cannot be written whole.
    fn keep_identity(&self, identity: &Identity) -> Result<(), Error>;
    /// Deletes the phones and what this Mac was known by.
    ///
    /// # Errors
    /// When something of it is left.
    fn forget(&self) -> Result<(), Error>;
    /// Fills this with random bytes that nobody can foresee.
    ///
    /// # Errors
    /// When the Mac has none.
    fn random(&self, into: &mut [u8]) -> Result<(), Error>;
    /// Keeps the Mac from slowing Draken down while it is out of sight, until the answer is dropped. The Mac itself
    /// sleeps as before.
    fn stays_quick(&self) -> Box<dyn Any>;
}
