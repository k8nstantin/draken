//! Secrets, and how a phone proves that it is the one: a signature that its fingerprint has opened the key for.

use std::fmt;

use ring::hmac;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};

use crate::phone::letters64;

/// How many bytes a public key of the curve P-256 has when none is left out: a mark and two numbers of 32. constant:
/// SEC 1, 2.3.3.
const POINT: usize = 65;
/// The mark at its beginning. constant: see `POINT`.
const WHOLE: u8 = 4;
/// The largest signature that is looked at, in bytes. constant: the longest that the curve P-256 has, by DER.
const SIGNATURE: usize = 72;

/// Random bytes that nobody else knows. They are never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret<const COUNT: usize>([u8; COUNT]);

impl<const COUNT: usize> Secret<COUNT> {
    /// These bytes.
    #[must_use]
    pub const fn new(bytes: [u8; COUNT]) -> Self {
        Self(bytes)
    }

    /// As letters, for the one who is to have it.
    #[must_use]
    pub fn told(&self) -> String {
        letters64::written(&self.0)
    }

    /// Whether these letters are it. How long this takes tells nothing about where they differ.
    #[must_use]
    pub fn is(&self, told: &str) -> bool {
        let Some(told) = letters64::read_as::<COUNT>(told) else {
            return false;
        };
        let key = hmac::Key::new(hmac::HMAC_SHA256, &self.0);
        hmac::verify(&key, &told, hmac::sign(&key, &self.0).as_ref()).is_ok()
    }
}

impl<const COUNT: usize> fmt::Debug for Secret<COUNT> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("hidden")
    }
}

/// The SHA-256 of the certificate of this Mac.
pub type Seal = [u8; 32];

/// What a phone signs for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// To be paired.
    Pair,
    /// To be let in.
    Login,
}

/// The bytes a phone signs: what for, the random bytes of this connection, and the certificate of this Mac. So a
/// signature is good for one purpose, one connection and one Mac.
#[must_use]
pub fn signed(purpose: Purpose, random: &[u8; 32], seal: &Seal) -> Vec<u8> {
    let begins: &[u8] = match purpose {
        Purpose::Pair => b"draken-1 pair\n",
        Purpose::Login => b"draken-1 login\n",
    };
    [begins, random, seal].concat()
}

/// The public key of a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneKey([u8; POINT]);

impl PhoneKey {
    /// The key of these letters; none when they cannot be one.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let point = letters64::read_as::<POINT>(text)?;
        (point.first() == Some(&WHOLE)).then_some(Self(point))
    }

    /// As letters.
    #[must_use]
    pub fn written(&self) -> String {
        letters64::written(&self.0)
    }

    /// Whether the phone with this key has signed these bytes.
    #[must_use]
    pub fn has_signed(&self, bytes: &[u8], signature: &str) -> bool {
        if signature.len() > (SIGNATURE * 4).div_ceil(3) {
            return false;
        }
        let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &self.0);
        letters64::read(signature).is_some_and(|signature| key.verify(bytes, &signature).is_ok())
    }
}

/// Its tests, and the key of a phone that others use in theirs.
#[cfg(test)]
pub mod tests {
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    use super::{PhoneKey, Purpose, Seal, Secret, signed};
    use crate::phone::letters64;

    /// A phone of the tests: it signs without a finger.
    pub struct Signer(EcdsaKeyPair);

    impl Signer {
        /// A phone with a new key.
        pub fn made() -> Self {
            let random = SystemRandom::new();
            let made = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random);
            let made = made.unwrap();
            let pair =
                EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, made.as_ref(), &random);
            Self(pair.unwrap())
        }

        /// Its public key.
        pub fn key(&self) -> String {
            letters64::written(self.0.public_key().as_ref())
        }

        /// Its signature.
        pub fn sign(&self, purpose: Purpose, random: &[u8; 32], seal: &Seal) -> String {
            let signed = signed(purpose, random, seal);
            let made = self.0.sign(&SystemRandom::new(), &signed).unwrap();
            letters64::written(made.as_ref())
        }
    }

    const RANDOM: [u8; 32] = [7; 32];
    const SEAL: Seal = [9; 32];

    #[test]
    fn a_signature_is_good_for_one_purpose_one_connection_one_mac_and_one_key() {
        let phone = Signer::made();
        let key = PhoneKey::read(&phone.key()).unwrap();
        let sign = phone.sign(Purpose::Login, &RANDOM, &SEAL);
        assert!(key.has_signed(&signed(Purpose::Login, &RANDOM, &SEAL), &sign));
        assert!(!key.has_signed(&signed(Purpose::Pair, &RANDOM, &SEAL), &sign));
        assert!(!key.has_signed(&signed(Purpose::Login, &[8; 32], &SEAL), &sign));
        assert!(!key.has_signed(&signed(Purpose::Login, &RANDOM, &[8; 32]), &sign));
        let other = PhoneKey::read(&Signer::made().key()).unwrap();
        assert!(!other.has_signed(&signed(Purpose::Login, &RANDOM, &SEAL), &sign));
        assert!(!key.has_signed(&signed(Purpose::Login, &RANDOM, &SEAL), ""));
        assert!(!key.has_signed(&signed(Purpose::Login, &RANDOM, &SEAL), &"A".repeat(400)));
    }

    #[test]
    fn what_is_signed_begins_with_its_purpose() {
        let pair = signed(Purpose::Pair, &RANDOM, &SEAL);
        assert_eq!(pair.len(), 14 + 64);
        assert!(pair.starts_with(b"draken-1 pair\n\x07"));
        assert!(signed(Purpose::Login, &RANDOM, &SEAL).starts_with(b"draken-1 login\n\x07"));
    }

    #[test]
    fn a_key_of_another_length_or_without_its_mark_is_none() {
        assert_eq!(PhoneKey::read(""), None);
        assert_eq!(PhoneKey::read(&letters64::written(&[4; 64])), None);
        assert_eq!(PhoneKey::read(&letters64::written(&[2; 65])), None);
        // It has the length and the mark and is no point of the curve: nothing it signs is good.
        let none = PhoneKey::read(&letters64::written(&[4; 65])).unwrap();
        let sign = Signer::made().sign(Purpose::Login, &RANDOM, &SEAL);
        assert!(!none.has_signed(&signed(Purpose::Login, &RANDOM, &SEAL), &sign));
    }

    #[test]
    fn a_secret_is_itself_alone_and_is_never_printed() {
        let secret = Secret::new([5; 16]);
        assert!(secret.is(&secret.told()));
        assert!(!secret.is(&Secret::new([6; 16]).told()));
        assert!(!secret.is(""));
        assert!(!secret.is(&letters64::written(&[5; 15])));
        assert_eq!(format!("{secret:?}"), "hidden");
    }
}
