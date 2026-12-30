//! Who is let in: the one place where a phone that nobody knows yet becomes the phone of the operator.

use std::time::Instant;

use crate::phone::code::Code;
use crate::phone::proof::{PhoneKey, Purpose, Seal, signed};
use crate::phone::words::{FromPhone, Told};

/// The most letters the name of a phone has. constant: more has no room on its card.
const NAME: usize = 40;

/// The phone of the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// What it calls itself.
    pub name: String,
    /// How it is known.
    pub key: PhoneKey,
}

/// Why somebody is not let in. It is said in the log, and never to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The code is wrong, was used, or its time is over.
    Code,
    /// The key or the signature is wrong.
    Key,
    /// No phone is paired.
    Nobody,
    /// What they said proves nothing.
    NoProof,
}

/// What somebody who is heard may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// They are the phone that is paired.
    In(Paired),
    /// They are that phone too, and have scanned the code that is shown: it is used now.
    Scanned(Paired),
    /// They have the code: they are the phone as soon as they are written down.
    Pairs(Paired),
}

/// What the gate knows.
#[derive(Debug)]
pub struct Gate {
    seal: Seal,
    code: Option<Code>,
    paired: Option<Paired>,
}

impl Gate {
    /// The gate of a Mac with this certificate, and the phone that is paired with it.
    #[must_use]
    pub const fn new(seal: Seal, paired: Option<Paired>) -> Self {
        Self {
            seal,
            code: None,
            paired,
        }
    }

    /// Shows a code, or none any more. One that is shown while a phone is paired lets another one take its place.
    pub fn show(&mut self, code: Option<Code>) {
        self.code = code;
    }

    /// The phone that is paired.
    #[must_use]
    pub const fn paired(&self) -> Option<&Paired> {
        self.paired.as_ref()
    }

    /// Hears somebody who has proved nothing yet, on a connection with these random bytes.
    ///
    /// # Errors
    /// When they are not let in.
    pub fn hear(
        &mut self,
        said: &FromPhone,
        random: &[u8; 32],
        now: Instant,
    ) -> Result<Entry, Why> {
        match said {
            FromPhone::Pair {
                code,
                key,
                name,
                sign,
            } => self.pair((code, key, name), (random, sign), now),
            FromPhone::Login { sign, code } => {
                let paired = self.paired.clone().ok_or(Why::Nobody)?;
                let bytes = signed(Purpose::Login, random, &self.seal);
                if !paired.key.has_signed(&bytes, sign) {
                    return Err(Why::Key);
                }
                let shown = self.code.as_ref().zip(code.as_ref());
                if shown.is_some_and(|(shown, code)| shown.takes(&code.0, now)) {
                    self.code = None;
                    return Ok(Entry::Scanned(paired));
                }
                Ok(Entry::In(paired))
            }
            FromPhone::Alive | FromPhone::Does(_) => Err(Why::NoProof),
        }
    }

    fn pair(
        &mut self,
        (code, key, name): (&Told, &str, &str),
        (random, sign): (&[u8; 32], &str),
        now: Instant,
    ) -> Result<Entry, Why> {
        let shown = self.code.as_ref();
        if !shown.is_some_and(|shown| shown.takes(&code.0, now)) {
            return Err(Why::Code);
        }
        let key = PhoneKey::read(key).ok_or(Why::Key)?;
        if !key.has_signed(&signed(Purpose::Pair, random, &self.seal), sign) {
            return Err(Why::Key);
        }
        // It was right, so it is used, whatever comes of it.
        self.code = None;
        let name = name.chars().filter(|letter| !letter.is_control());
        let name: String = name.take(NAME).collect();
        let name = match name.trim() {
            "" => "A phone".to_owned(),
            name => name.to_owned(),
        };
        Ok(Entry::Pairs(Paired { name, key }))
    }

    /// From now on this is the phone. It was written down. Answers the one whose place it took.
    pub fn is_paired(&mut self, paired: Paired) -> Option<Paired> {
        self.paired.replace(paired)
    }

    /// Nobody is the phone any more.
    pub fn forget(&mut self) {
        (self.code, self.paired) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Entry, Gate, Paired, Why};
    use crate::phone::code::Code;
    use crate::phone::letters64;
    use crate::phone::proof::tests::Signer;
    use crate::phone::proof::{PhoneKey, Purpose, Seal};
    use crate::phone::words::{FromPhone, Told};

    const SEAL: Seal = [9; 32];
    const RANDOM: [u8; 32] = [7; 32];
    const CODE: [u8; 16] = [3; 16];

    const fn secs(count: u64) -> Duration {
        Duration::from_secs(count)
    }

    fn pair(phone: &Signer, code: [u8; 16], sign: String) -> FromPhone {
        FromPhone::Pair {
            code: Told(letters64::written(&code)),
            key: phone.key(),
            name: "My\u{7} phone ".to_owned(),
            sign,
        }
    }

    fn login(phone: &Signer) -> FromPhone {
        let sign = phone.sign(Purpose::Login, &RANDOM, &SEAL);
        FromPhone::Login { sign, code: None }
    }

    fn paired(phone: &Signer) -> Paired {
        Paired {
            name: "My phone".to_owned(),
            key: PhoneKey::read(&phone.key()).unwrap(),
        }
    }

    fn with_code(now: Instant) -> Gate {
        let mut gate = Gate::new(SEAL, None);
        gate.show(Some(Code::new(CODE, now, secs(120))));
        gate
    }

    #[test]
    fn a_phone_with_the_code_is_paired_and_comes_in_later_with_its_key() {
        let (phone, now) = (Signer::made(), Instant::now());
        let mut gate = with_code(now);
        let said = pair(&phone, CODE, phone.sign(Purpose::Pair, &RANDOM, &SEAL));
        let entry = gate.hear(&said, &RANDOM, now);
        assert_eq!(entry, Ok(Entry::Pairs(paired(&phone))));
        // Until it is written down it is not the phone.
        assert_eq!(gate.hear(&login(&phone), &RANDOM, now), Err(Why::Nobody));
        assert_eq!(gate.is_paired(paired(&phone)), None);
        assert_eq!(
            gate.hear(&login(&phone), &RANDOM, now),
            Ok(Entry::In(paired(&phone)))
        );
        assert_eq!(gate.hear(&login(&phone), &[8; 32], now), Err(Why::Key));
        assert_eq!(
            gate.hear(&login(&Signer::made()), &RANDOM, now),
            Err(Why::Key)
        );
    }

    #[test]
    fn a_code_pairs_once_in_its_time_and_not_after_it_is_gone() {
        let (phone, now) = (Signer::made(), Instant::now());
        let said = pair(&phone, CODE, phone.sign(Purpose::Pair, &RANDOM, &SEAL));
        let mut gate = with_code(now);
        assert_eq!(gate.hear(&said, &RANDOM, now + secs(120)), Err(Why::Code));
        assert!(gate.hear(&said, &RANDOM, now + secs(119)).is_ok());
        assert_eq!(
            gate.hear(&said, &RANDOM, now),
            Err(Why::Code),
            "it was used"
        );
        let mut gate = with_code(now);
        gate.show(None);
        assert_eq!(gate.hear(&said, &RANDOM, now), Err(Why::Code), "it is gone");
        let mut gate = with_code(now);
        let wrong = pair(&phone, [4; 16], phone.sign(Purpose::Pair, &RANDOM, &SEAL));
        assert_eq!(gate.hear(&wrong, &RANDOM, now), Err(Why::Code));
        assert!(
            gate.hear(&said, &RANDOM, now).is_ok(),
            "a wrong one uses nothing up"
        );
    }

    #[test]
    fn a_right_code_with_a_wrong_signature_pairs_nobody() {
        let (phone, now) = (Signer::made(), Instant::now());
        for sign in [
            phone.sign(Purpose::Login, &RANDOM, &SEAL),
            phone.sign(Purpose::Pair, &[8; 32], &SEAL),
            phone.sign(Purpose::Pair, &RANDOM, &[8; 32]),
            Signer::made().sign(Purpose::Pair, &RANDOM, &SEAL),
            String::new(),
        ] {
            let said = pair(&phone, CODE, sign);
            assert_eq!(with_code(now).hear(&said, &RANDOM, now), Err(Why::Key));
        }
    }

    #[test]
    fn a_phone_with_a_new_code_takes_the_place_of_the_one_before() {
        let (phone, other, now) = (Signer::made(), Signer::made(), Instant::now());
        let mut gate = Gate::new(SEAL, Some(paired(&phone)));
        let said = pair(&other, CODE, other.sign(Purpose::Pair, &RANDOM, &SEAL));
        assert_eq!(gate.hear(&said, &RANDOM, now), Err(Why::Code), "no code");
        gate.show(Some(Code::new(CODE, now, secs(120))));
        let wrong = pair(&other, [4; 16], other.sign(Purpose::Pair, &RANDOM, &SEAL));
        assert_eq!(gate.hear(&wrong, &RANDOM, now), Err(Why::Code));
        let entry = gate.hear(&said, &RANDOM, now);
        assert_eq!(entry, Ok(Entry::Pairs(paired(&other))));
        // Until the new one is written down the first one stays, and then its key is good no more.
        assert_eq!(
            gate.hear(&login(&phone), &RANDOM, now),
            Ok(Entry::In(paired(&phone)))
        );
        assert_eq!(gate.is_paired(paired(&other)), Some(paired(&phone)));
        assert_eq!(gate.hear(&login(&phone), &RANDOM, now), Err(Why::Key));
        assert_eq!(gate.paired(), Some(&paired(&other)));
    }

    #[test]
    fn the_paired_phone_uses_the_code_up_that_it_has_scanned() {
        let (phone, now) = (Signer::made(), Instant::now());
        let with = |code: [u8; 16]| FromPhone::Login {
            sign: phone.sign(Purpose::Login, &RANDOM, &SEAL),
            code: Some(Told(letters64::written(&code))),
        };
        let mut gate = Gate::new(SEAL, Some(paired(&phone)));
        gate.show(Some(Code::new(CODE, now, secs(120))));
        // One of before, or none: it is the phone all the same, and the code stays.
        for said in [with([4; 16]), login(&phone)] {
            let entry = gate.hear(&said, &RANDOM, now);
            assert_eq!(entry, Ok(Entry::In(paired(&phone))));
        }
        let entry = gate.hear(&with(CODE), &RANDOM, now);
        assert_eq!(entry, Ok(Entry::Scanned(paired(&phone))));
        let entry = gate.hear(&with(CODE), &RANDOM, now);
        assert_eq!(entry, Ok(Entry::In(paired(&phone))), "it was used");
        // The right code does not make up for a wrong key.
        let mut gate = Gate::new(SEAL, Some(paired(&Signer::made())));
        gate.show(Some(Code::new(CODE, now, secs(120))));
        assert_eq!(gate.hear(&with(CODE), &RANDOM, now), Err(Why::Key));
    }

    #[test]
    fn a_phone_that_was_removed_gets_nothing() {
        let (phone, now) = (Signer::made(), Instant::now());
        let mut gate = Gate::new(SEAL, Some(paired(&phone)));
        gate.forget();
        assert_eq!(gate.hear(&login(&phone), &RANDOM, now), Err(Why::Nobody));
        assert_eq!(
            gate.hear(&FromPhone::Alive, &RANDOM, now),
            Err(Why::NoProof)
        );
    }
}
