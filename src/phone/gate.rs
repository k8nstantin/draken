//! Who is let in: the one place where a phone that nobody knows yet becomes the phone of the operator.

use std::time::{Duration, Instant};

use crate::phone::code::Code;
use crate::phone::proof::{PhoneKey, Purpose, Seal, Secret, signed};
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
    /// A phone is paired already.
    Taken,
    /// The key or the signature is wrong.
    Key,
    /// No phone is paired.
    Nobody,
    /// The ticket is wrong, was used, or its time is over.
    Ticket,
    /// What they said proves nothing.
    NoProof,
}

/// What somebody who is heard may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// They are the phone that is paired.
    In,
    /// They have the code: they are the phone as soon as they are written down.
    Pairs(Paired),
}

#[derive(Debug)]
struct Ticket {
    secret: Secret<32>,
    /// Until when it is good; none while the phone that has it is still here.
    until: Option<Instant>,
}

/// What the gate knows.
#[derive(Debug)]
pub struct Gate {
    seal: Seal,
    code: Option<Code>,
    paired: Option<Paired>,
    ticket: Option<Ticket>,
}

impl Gate {
    /// The gate of a Mac with this certificate, and the phone that is paired with it.
    #[must_use]
    pub const fn new(seal: Seal, paired: Option<Paired>) -> Self {
        Self {
            seal,
            code: None,
            paired,
            ticket: None,
        }
    }

    /// Shows a code, or none any more. While a phone is paired there is none.
    pub fn show(&mut self, code: Option<Code>) {
        self.code = code.filter(|_| self.paired.is_none());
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
            FromPhone::Login { sign } => {
                let paired = self.paired.as_ref().ok_or(Why::Nobody)?;
                let bytes = signed(Purpose::Login, random, &self.seal);
                let is_it = paired.key.has_signed(&bytes, sign);
                is_it.then_some(Entry::In).ok_or(Why::Key)
            }
            FromPhone::Back { ticket } => self.back(ticket, now),
            FromPhone::Alive => Err(Why::NoProof),
        }
    }

    fn pair(
        &mut self,
        (code, key, name): (&Told, &str, &str),
        (random, sign): (&[u8; 32], &str),
        now: Instant,
    ) -> Result<Entry, Why> {
        if self.paired.is_some() {
            return Err(Why::Taken);
        }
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

    fn back(&mut self, told: &Told, now: Instant) -> Result<Entry, Why> {
        let is_it = self.ticket.as_ref().is_some_and(|ticket| {
            ticket.until.is_none_or(|until| now < until) && ticket.secret.is(&told.0)
        });
        if !is_it {
            return Err(Why::Ticket);
        }
        self.ticket = None;
        Ok(Entry::In)
    }

    /// From now on this is the phone. It was written down.
    pub fn is_paired(&mut self, paired: Paired) {
        self.paired = Some(paired);
    }

    /// The phone is in: this lets it back in later. Answers it as letters.
    pub fn let_in(&mut self, random: [u8; 32]) -> String {
        let secret = Secret::new(random);
        let told = secret.told();
        self.ticket = Some(Ticket {
            secret,
            until: None,
        });
        told
    }

    /// The phone has left: it may come back without the finger for so long.
    pub fn left(&mut self, now: Instant, away: Duration) {
        if let Some(ticket) = &mut self.ticket {
            ticket.until = Some(now + away);
        }
    }

    /// Nobody is the phone any more.
    pub fn forget(&mut self) {
        (self.code, self.paired, self.ticket) = (None, None, None);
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
        FromPhone::Login { sign }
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
        gate.is_paired(paired(&phone));
        assert_eq!(gate.hear(&login(&phone), &RANDOM, now), Ok(Entry::In));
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
    fn while_a_phone_is_paired_no_other_one_can_be() {
        let (phone, other, now) = (Signer::made(), Signer::made(), Instant::now());
        let mut gate = Gate::new(SEAL, Some(paired(&phone)));
        gate.show(Some(Code::new(CODE, now, secs(120))));
        let said = pair(&other, CODE, other.sign(Purpose::Pair, &RANDOM, &SEAL));
        assert_eq!(gate.hear(&said, &RANDOM, now), Err(Why::Taken));
        assert_eq!(gate.hear(&login(&phone), &RANDOM, now), Ok(Entry::In));
    }

    #[test]
    fn a_ticket_is_good_once_and_for_as_long_as_the_phone_may_be_away() {
        let (phone, now) = (Signer::made(), Instant::now());
        let mut gate = Gate::new(SEAL, Some(paired(&phone)));
        let back = |ticket: &str| FromPhone::Back {
            ticket: Told(ticket.to_owned()),
        };
        assert_eq!(gate.hear(&back(""), &RANDOM, now), Err(Why::Ticket));
        let ticket = back(&gate.let_in([1; 32]));
        gate.left(now, secs(300));
        assert_eq!(
            gate.hear(&ticket, &RANDOM, now + secs(300)),
            Err(Why::Ticket)
        );
        assert_eq!(gate.hear(&ticket, &RANDOM, now + secs(299)), Ok(Entry::In));
        assert_eq!(
            gate.hear(&ticket, &RANDOM, now + secs(299)),
            Err(Why::Ticket)
        );
        // The phone comes again before this Mac has seen that it is gone.
        let ticket = back(&gate.let_in([2; 32]));
        assert_eq!(gate.hear(&ticket, &RANDOM, now + secs(900)), Ok(Entry::In));
    }

    #[test]
    fn a_phone_that_was_removed_gets_nothing() {
        let (phone, now) = (Signer::made(), Instant::now());
        let mut gate = Gate::new(SEAL, Some(paired(&phone)));
        let ticket = Told(gate.let_in([1; 32]));
        gate.forget();
        assert_eq!(gate.hear(&login(&phone), &RANDOM, now), Err(Why::Nobody));
        assert_eq!(
            gate.hear(&FromPhone::Back { ticket }, &RANDOM, now),
            Err(Why::Ticket)
        );
        assert_eq!(
            gate.hear(&FromPhone::Alive, &RANDOM, now),
            Err(Why::NoProof)
        );
    }
}
