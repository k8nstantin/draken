//! The code that pairs a phone: a secret that is good once and not for long, and the letters of the QR code.

use std::time::{Duration, Instant};

use crate::phone::letters64;
use crate::phone::proof::{Seal, Secret};

/// What stands between the page and the letters, with the number of these words: a browser does not send it, nor what
/// comes after it. constant: the app and the page look for it.
const BEGINS: &str = "#1";

/// A secret that pairs one phone.
#[derive(Debug, Clone)]
pub struct Code {
    secret: Secret<16>,
    until: Instant,
}

impl Code {
    /// A code of these random bytes, good for so long from now.
    #[must_use]
    pub fn new(random: [u8; 16], now: Instant, lasts: Duration) -> Self {
        Self {
            secret: Secret::new(random),
            until: now + lasts,
        }
    }

    /// Whether these letters are the code, and its time is not over.
    #[must_use]
    pub fn takes(&self, told: &str, now: Instant) -> bool {
        self.is_good(now) && self.secret.is(told)
    }

    /// Whether its time is not over.
    #[must_use]
    pub fn is_good(&self, now: Instant) -> bool {
        now < self.until
    }

    /// When its time is over.
    #[must_use]
    pub const fn until(&self) -> Instant {
        self.until
    }

    /// The letters of the QR code: the page that installs the app, where this Mac is, by its address and by its name, and how the phone knows it.
    #[must_use]
    pub fn letters(&self, page: &str, place: &Place, seal: &Seal) -> String {
        let Place {
            address,
            port,
            name,
        } = place;
        let (seal, code) = (letters64::written(seal), self.secret.told());
        format!("{page}{BEGINS}:{address}:{port}:{name}:{seal}:{code}")
    }
}

/// Where this Mac is on its network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The address it listens on.
    pub address: std::net::Ipv4Addr,
    /// The port.
    pub port: u16,
    /// Its name there, for the day when the address is another one.
    pub name: String,
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Code, Place};
    use crate::phone::letters64;

    #[test]
    fn a_code_is_good_until_its_time_is_over() {
        let now = Instant::now();
        let code = Code::new([1; 16], now, Duration::from_secs(120));
        let told = letters64::written(&[1; 16]);
        assert!(code.takes(&told, now));
        assert!(code.takes(&told, now + Duration::from_secs(119)));
        assert!(!code.takes(&told, now + Duration::from_secs(120)));
        assert!(!code.takes(&letters64::written(&[2; 16]), now));
        assert!(!code.takes("", now));
    }

    #[test]
    fn the_letters_say_where_the_mac_is_and_how_to_know_it() {
        let code = Code::new([0; 16], Instant::now(), Duration::from_secs(1));
        let place = Place {
            address: [10, 0, 0, 7].into(),
            port: 47_365,
            name: "mac.local".to_owned(),
        };
        assert_eq!(
            code.letters("https://example.com/phone/", &place, &[255; 32]),
            "https://example.com/phone/#1:10.0.0.7:47365:mac.local:__________________________________________8:AAAAAAAAAAAAAAAAAAAAAA"
        );
    }
}
