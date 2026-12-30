//! Who is let in: the one place where a phone that nobody knows yet becomes one of the phones of the operator.

use std::time::Instant;

use crate::phone::code::Code;
use crate::phone::proof::{PhoneKey, Purpose, Seal, signed};
use crate::phone::told::Told;
use crate::phone::words::FromPhone;

/// The most letters the name of a phone has. constant: more has no room on its card.
const NAME: usize = 40;

/// The number of a phone, which it keeps while it is paired.
pub type PhoneId = u32;

/// A phone or a tablet of the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// Its number.
    pub id: PhoneId,
    /// What it calls itself; no two have the same.
    pub name: String,
    /// How it is known.
    pub key: PhoneKey,
}

/// A phone that has the code and is not written down yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPhone {
    /// What it calls itself.
    pub name: String,
    /// How it is known.
    pub key: PhoneKey,
}

impl NewPhone {
    /// The phone as it is written down beside these: with a number after all of theirs, and a name that none has.
    #[must_use]
    pub fn beside(self, others: &[Paired]) -> Paired {
        let highest = others.iter().map(|other| other.id).max().unwrap_or(0);
        let is_free = |name: &String| others.iter().all(|other| other.name != *name);
        // Each of them takes one name at most, so one of these is free.
        let numbered = (2..others.len() + 2).map(|number| format!("{} {number}", self.name));
        let mut names = std::iter::once(self.name.clone()).chain(numbered);
        let free = names.find(is_free);
        Paired {
            id: highest.saturating_add(1),
            name: free.unwrap_or(self.name),
            key: self.key,
        }
    }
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
    /// They are a phone that is paired.
    In(Paired),
    /// They are one too, and have scanned the code that is shown: it is used now.
    Scanned(Paired),
    /// They have the code: they are one as soon as they are written down.
    Pairs(NewPhone),
}

/// What the gate knows.
#[derive(Debug)]
pub struct Gate {
    seal: Seal,
    code: Option<Code>,
}

impl Gate {
    /// The gate of a Mac with this certificate.
    #[must_use]
    pub const fn new(seal: Seal) -> Self {
        Self { seal, code: None }
    }

    /// Shows a code, or none any more.
    pub fn show(&mut self, code: Option<Code>) {
        self.code = code;
    }

    /// Whether a code is there to be used.
    #[must_use]
    pub const fn has_code(&self) -> bool {
        self.code.is_some()
    }

    /// Hears somebody who has proved nothing yet, on a connection with these random bytes, while these are paired.
    ///
    /// # Errors
    /// When they are not let in.
    pub fn hear(
        &mut self,
        said: &FromPhone,
        phones: &[Paired],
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
                if phones.is_empty() {
                    return Err(Why::Nobody);
                }
                let bytes = signed(Purpose::Login, random, &self.seal);
                // It does not say which one it is: the key that fits tells.
                let mut all = phones.iter();
                let paired = all.find(|phone| phone.key.has_signed(&bytes, sign));
                let paired = paired.cloned().ok_or(Why::Key)?;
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
        Ok(Entry::Pairs(NewPhone { name, key }))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Entry, Gate, NewPhone, Paired, Why};
    use crate::phone::code::Code;
    use crate::phone::letters64;
    use crate::phone::proof::tests::Signer;
    use crate::phone::proof::{PhoneKey, Purpose, Seal};
    use crate::phone::told::Told;
    use crate::phone::words::FromPhone;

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

    fn new_phone(phone: &Signer) -> NewPhone {
        NewPhone {
            name: "My phone".to_owned(),
            key: PhoneKey::read(&phone.key()).unwrap(),
        }
    }

    fn paired(phone: &Signer) -> Paired {
        new_phone(phone).beside(&[])
    }

    fn with_code(now: Instant) -> Gate {
        let mut gate = Gate::new(SEAL);
        gate.show(Some(Code::new(CODE, now, secs(120))));
        gate
    }

    #[test]
    fn a_phone_with_the_code_is_paired_and_comes_in_later_with_its_key() {
        let (phone, now) = (Signer::made(), Instant::now());
        let mut gate = with_code(now);
        let said = pair(&phone, CODE, phone.sign(Purpose::Pair, &RANDOM, &SEAL));
        let entry = gate.hear(&said, &[], &RANDOM, now);
        assert_eq!(entry, Ok(Entry::Pairs(new_phone(&phone))));
        // Until it is written down it is none.
        assert_eq!(
            gate.hear(&login(&phone), &[], &RANDOM, now),
            Err(Why::Nobody)
        );
        let phones = [paired(&phone)];
        assert_eq!(
            gate.hear(&login(&phone), &phones, &RANDOM, now),
            Ok(Entry::In(paired(&phone)))
        );
        let other = login(&Signer::made());
        for (said, random) in [(login(&phone), [8; 32]), (other, RANDOM)] {
            assert_eq!(gate.hear(&said, &phones, &random, now), Err(Why::Key));
        }
    }

    #[test]
    fn a_code_pairs_once_in_its_time_and_not_after_it_is_gone() {
        let (phone, now) = (Signer::made(), Instant::now());
        let said = pair(&phone, CODE, phone.sign(Purpose::Pair, &RANDOM, &SEAL));
        let mut gate = with_code(now);
        assert_eq!(
            gate.hear(&said, &[], &RANDOM, now + secs(120)),
            Err(Why::Code)
        );
        assert!(gate.hear(&said, &[], &RANDOM, now + secs(119)).is_ok());
        assert_eq!(
            gate.hear(&said, &[], &RANDOM, now),
            Err(Why::Code),
            "it was used"
        );
        let mut gate = with_code(now);
        gate.show(None);
        assert_eq!(
            gate.hear(&said, &[], &RANDOM, now),
            Err(Why::Code),
            "it is gone"
        );
        let mut gate = with_code(now);
        let wrong = pair(&phone, [4; 16], phone.sign(Purpose::Pair, &RANDOM, &SEAL));
        assert_eq!(gate.hear(&wrong, &[], &RANDOM, now), Err(Why::Code));
        assert!(
            gate.hear(&said, &[], &RANDOM, now).is_ok(),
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
            assert_eq!(with_code(now).hear(&said, &[], &RANDOM, now), Err(Why::Key));
        }
    }

    #[test]
    fn each_of_many_phones_is_known_by_its_own_key() {
        let (phone, other, now) = (Signer::made(), Signer::made(), Instant::now());
        let mut phones = vec![paired(&phone)];
        let mut gate = Gate::new(SEAL);
        let said = pair(&other, CODE, other.sign(Purpose::Pair, &RANDOM, &SEAL));
        let entry = gate.hear(&said, &phones, &RANDOM, now);
        assert_eq!(entry, Err(Why::Code), "no code");
        gate.show(Some(Code::new(CODE, now, secs(120))));
        let Ok(Entry::Pairs(new)) = gate.hear(&said, &phones, &RANDOM, now) else {
            panic!("the code is good");
        };
        phones.push(new.beside(&phones));
        for (at, signer) in [&phone, &other].into_iter().enumerate() {
            let entry = gate.hear(&login(signer), &phones, &RANDOM, now);
            assert_eq!(entry, Ok(Entry::In(phones[at].clone())));
        }
        let names: Vec<(u32, &str)> = phones
            .iter()
            .map(|one| (one.id, one.name.as_str()))
            .collect();
        assert_eq!(names, [(1, "My phone"), (2, "My phone 2")]);
        // One that is removed gets nothing, and its number goes to no other while a later one is there.
        phones.remove(0);
        let entry = gate.hear(&login(&phone), &phones, &RANDOM, now);
        assert_eq!(entry, Err(Why::Key));
        let third = new_phone(&Signer::made()).beside(&phones);
        assert_eq!((third.id, third.name.as_str()), (3, "My phone"));
    }

    #[test]
    fn the_paired_phone_uses_the_code_up_that_it_has_scanned() {
        let (phone, now) = (Signer::made(), Instant::now());
        let with = |code: [u8; 16]| FromPhone::Login {
            sign: phone.sign(Purpose::Login, &RANDOM, &SEAL),
            code: Some(Told(letters64::written(&code))),
        };
        let mut gate = Gate::new(SEAL);
        let phones = [paired(&phone)];
        gate.show(Some(Code::new(CODE, now, secs(120))));
        // One of before, or none: it is the phone all the same, and the code stays.
        for said in [with([4; 16]), login(&phone)] {
            let entry = gate.hear(&said, &phones, &RANDOM, now);
            assert_eq!(entry, Ok(Entry::In(paired(&phone))));
        }
        let entry = gate.hear(&with(CODE), &phones, &RANDOM, now);
        assert_eq!(entry, Ok(Entry::Scanned(paired(&phone))));
        let entry = gate.hear(&with(CODE), &phones, &RANDOM, now);
        assert_eq!(entry, Ok(Entry::In(paired(&phone))), "it was used");
        // The right code does not make up for a wrong key.
        let mut gate = Gate::new(SEAL);
        let phones = [paired(&Signer::made())];
        gate.show(Some(Code::new(CODE, now, secs(120))));
        assert_eq!(gate.hear(&with(CODE), &phones, &RANDOM, now), Err(Why::Key));
    }

    #[test]
    fn who_proves_nothing_gets_nothing() {
        let (phone, now) = (Signer::made(), Instant::now());
        let mut gate = Gate::new(SEAL);
        for phones in [vec![], vec![paired(&phone)]] {
            assert_eq!(
                gate.hear(&FromPhone::Alive, &phones, &RANDOM, now),
                Err(Why::NoProof)
            );
        }
    }
}
