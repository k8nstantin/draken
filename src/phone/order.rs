//! What the talk with the phones is ordered to do: by a key, by the menu, by the code on the drum.

use super::gate::PhoneId;

/// What the talk with a phone is to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirOrder {
    /// What was kept: listen when phones are paired and wireless is on, and else end.
    AsKept,
    /// Show a code; the one before is thrown away.
    Code,
    /// Throw the code away.
    NoCode,
    /// Listen for the phones that are paired, and remember that.
    On,
    /// Listen no more, and remember that.
    Off,
    /// Forget this phone.
    Remove(PhoneId),
    /// Forget every phone.
    RemoveAll,
}
