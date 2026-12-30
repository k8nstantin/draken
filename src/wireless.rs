//! Wireless over all windows: whether it is off, shows a code or listens, what the card on the drum says of it, and what
//! the phone is shown. It decides nothing about who is let in.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::info;

use crate::config::Config;
use crate::outside::{Air, AirLimits, AirNews, AirOrder, Outside, Wake};
use crate::phone::face::{Face, Qr, Stands};
use crate::phone::words::{Drum, Told};

/// The code that pairs a phone, as the card shows it.
#[derive(Debug, Default)]
enum Code {
    #[default]
    None,
    Asked,
    /// Since when it is shown.
    Shown(Arc<Qr>, Instant),
    Over,
}

/// A phone that has used the code.
#[derive(Debug, Default)]
struct Newest {
    /// The name of the one whose place it took.
    before: Option<String>,
    /// Since when it is in.
    came: Option<Instant>,
}

/// The talk with the phone, as the windows see it.
pub(crate) struct Wireless {
    outside: Arc<dyn Outside>,
    wake: Wake,
    air: Option<Box<dyn Air>>,
    /// Whether what was kept was looked at once.
    has_begun: bool,
    /// An order that the talk has not answered: one that ended meanwhile did not carry it out.
    owed: Option<AirOrder>,
    /// The name of the phone that is paired, and whether wireless is on.
    paired: Option<(String, bool)>,
    is_in: bool,
    /// The phone that has used the code, until the drum with it closes.
    newest: Option<Newest>,
    code: Code,
    /// Why it does not listen.
    fails: Option<String>,
    /// What could not be written or deleted.
    trouble: Option<String>,
    /// When the drum of the phone was put together last.
    shown: Option<Instant>,
    /// Whether something may have changed since.
    owes_drum: bool,
}

/// The limits of the talk, from the settings.
fn limits(config: &Config) -> AirLimits {
    AirLimits {
        // safe-because: the settings take no larger one
        port: u16::try_from(config.phone_port).unwrap_or(u16::MAX),
        interface: config.phone_interface.clone(),
        address: config.phone_address.clone(),
        page: config.phone_page.clone(),
        code: config.phone_code_secs,
        finger: config.phone_finger_secs,
        alive: config.phone_alive_secs,
        quiet: config.phone_quiet_secs,
        send: config.phone_send_secs,
        doors: config.phone_doors,
        message_max_bytes: config.phone_message_max_bytes,
        look: config.phone_look_secs,
        look_max: config.phone_look_max_secs,
        refuse_max: config.phone_refuse_max_secs,
    }
}

impl Wireless {
    pub(crate) fn new(outside: Arc<dyn Outside>, wake: Wake) -> Self {
        Self {
            outside,
            wake,
            air: None,
            has_begun: false,
            owed: None,
            paired: None,
            is_in: false,
            newest: None,
            code: Code::None,
            fails: None,
            trouble: None,
            shown: None,
            owes_drum: false,
        }
    }

    /// The settings are known: it listens again when it did as Draken ended.
    pub(crate) fn begin(&mut self, config: &Config) {
        if !std::mem::replace(&mut self.has_begun, true) {
            self.start(AirOrder::AsKept, config);
        }
    }

    fn start(&mut self, first: AirOrder, config: &Config) {
        let wake = Arc::clone(&self.wake);
        self.air = Some(self.outside.start_air(limits(config), first, wake));
        self.owed = None;
    }

    /// Carries out what the operator wants.
    pub(crate) fn order(&mut self, order: AirOrder, config: &Config) {
        match order {
            AirOrder::Code => {
                (self.code, self.newest) = (Code::Asked, None);
                (self.fails, self.trouble) = (None, None);
            }
            AirOrder::NoCode | AirOrder::Off | AirOrder::Remove => {
                (self.code, self.newest, self.trouble) = (Code::None, None, None);
            }
            AirOrder::AsKept | AirOrder::On => self.trouble = None,
        }
        match &mut self.air {
            Some(air) => {
                air.order(order);
                self.owed = (order != AirOrder::NoCode).then_some(order);
            }
            None if order == AirOrder::NoCode => {}
            None => self.start(order, config),
        }
    }

    /// Hears what happened.
    pub(crate) fn hear(&mut self, config: &Config, now: Instant) {
        while let Some(news) = self.air.as_mut().and_then(|air| air.next()) {
            self.take(news, now);
        }
        if self.air.as_ref().is_some_and(|air| air.stopped()) {
            self.air = None;
            (self.is_in, self.fails) = (false, None);
            if let Some(owed) = self.owed.take() {
                self.start(owed, config);
            }
        }
    }

    fn take(&mut self, news: AirNews, now: Instant) {
        match news {
            AirNews::Kept { paired, is_on } => {
                self.paired = paired.map(|name| (name, is_on));
                self.owed = None;
            }
            AirNews::Paired { name, before } => {
                (self.paired, self.code) = (Some((name, true)), Code::None);
                self.newest = Some(Newest { before, came: None });
                self.owed = None;
            }
            AirNews::Code(Told(letters)) => {
                self.owed = None;
                if let Some(qr) = Qr::of(&letters) {
                    self.code = Code::Shown(Arc::new(qr), now);
                } else {
                    self.trouble = Some("The name of this Mac is too long for a code".to_owned());
                    self.code = Code::None;
                }
            }
            AirNews::CodeOver => self.code = Code::Over,
            AirNews::Listens => self.fails = None,
            AirNews::Fails(why) => (self.fails, self.owed) = (Some(why), None),
            AirNews::Trouble(why) => self.trouble = Some(why),
            AirNews::In => {
                (self.is_in, self.shown) = (true, None);
                if let Some(newest) = &mut self.newest {
                    newest.came.get_or_insert(now);
                }
            }
            AirNews::Out => self.is_in = false,
        }
    }

    /// How the phone stands, for the drums. A code that is shown goes before the phone that is paired.
    pub(crate) fn stands(&self, now: Instant) -> Stands {
        let why = self.trouble.as_ref().or(self.fails.as_ref()).cloned();
        let name = || self.paired.as_ref().map(|(name, _)| name.clone());
        let face = match (&self.code, why) {
            (Code::Asked, None) => Face::Coming,
            (Code::Asked, Some(why)) => Face::Trouble(why),
            (Code::Shown(qr, since), _) if now >= *since + HINTS => Face::Hint(Arc::clone(qr)),
            (Code::Shown(qr, _), _) => Face::Code {
                qr: Arc::clone(qr),
                instead_of: name(),
            },
            (Code::Over, _) => Face::Over,
            (Code::None, why) => self.without_code(why),
        };
        Stands {
            face,
            paired: self.paired.as_ref().map(|(_, is_on)| *is_on),
            came: self.newest.as_ref().and_then(|newest| newest.came),
        }
    }

    /// What the card shows without a code: the phone that is paired, or why there is none.
    fn without_code(&self, why: Option<String>) -> Face {
        let Some((name, is_on)) = &self.paired else {
            return why.map_or(Face::None, Face::Trouble);
        };
        let before = self.newest.as_ref();
        let before = before.and_then(|newest| newest.before.as_ref());
        let stands = match (is_on, self.is_in, before) {
            (false, _, _) => "Wireless is off".to_owned(),
            (true, false, _) => "Not here now".to_owned(),
            (true, true, Some(before)) => format!("took the place of {before}"),
            (true, true, None) => "Connected".to_owned(),
        };
        Face::Paired {
            name: name.clone(),
            says: why.unwrap_or(stands),
        }
    }

    /// Whether the drum of the phone is to be put together now: it is there, and the last time is long enough ago.
    pub(crate) fn wants_drum(&mut self, least: Duration, now: Instant) -> bool {
        let is_due = self.shown.is_none_or(|shown| now >= shown + least);
        self.owes_drum = self.is_in && !is_due;
        self.is_in && is_due
    }

    /// Shows the phone this drum.
    pub(crate) fn show(&mut self, drum: Drum, now: Instant) {
        self.shown = Some(now);
        if let Some(air) = &mut self.air {
            air.show(drum);
        }
    }

    /// When it wants the next turn, if nothing happens before.
    pub(crate) fn next(&self, least: Duration, now: Instant) -> Option<Instant> {
        let shown = self.shown.filter(|_| self.owes_drum && self.is_in);
        let drum = shown.map(|shown| shown + least);
        let hint = match self.code {
            Code::Shown(_, since) => Some(since + HINTS).filter(|hint| *hint > now),
            Code::None | Code::Asked | Code::Over => None,
        };
        drum.into_iter().chain(hint).min()
    }

    /// Ends the talk, and waits for it until then.
    pub(crate) fn finish(&mut self, until: Instant) {
        let Some(mut air) = self.air.take() else {
            return;
        };
        air.stop();
        // bounded-by: the time a stop may take
        while !air.stopped() {
            // clock-edge: Draken ends here, and waits for its threads
            if Instant::now() >= until {
                info!(
                    next = "Draken ends without it",
                    "the talk with the phone takes too long to end"
                );
                return;
            }
            std::thread::sleep(LOOKS); // sync-context: the last thing that the thread of the windows does
        }
    }
}

/// After so long the card tells what else may be in the way. constant: the spec of issue 41.
const HINTS: Duration = Duration::from_secs(20); // constant: see above
/// How often it is looked whether the talk has ended, at the end. constant: a stop is not felt.
const LOOKS: Duration = Duration::from_millis(2); // constant: see above
