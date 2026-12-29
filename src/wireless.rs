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
        away: config.phone_away_secs,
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
            AirOrder::Code => (self.code, self.fails, self.trouble) = (Code::Asked, None, None),
            AirOrder::NoCode => (self.code, self.trouble) = (Code::None, None),
            AirOrder::AsKept | AirOrder::On | AirOrder::Off | AirOrder::Remove => {
                self.trouble = None;
            }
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
                if paired.is_some() {
                    self.code = Code::None;
                }
                self.paired = paired.map(|name| (name, is_on));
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
            AirNews::In => (self.is_in, self.shown) = (true, None),
            AirNews::Out => self.is_in = false,
        }
    }

    /// How the phone stands, for the drums.
    pub(crate) fn stands(&self, now: Instant) -> Stands {
        let why = self.trouble.as_ref().or(self.fails.as_ref()).cloned();
        let Some((name, is_on)) = &self.paired else {
            let face = match (&self.code, why) {
                (Code::None, None) => Face::None,
                (Code::None | Code::Asked, Some(why)) => Face::Trouble(why),
                (Code::Asked, None) => Face::Coming,
                (Code::Shown(qr, since), _) if now >= *since + HINTS => Face::Hint(Arc::clone(qr)),
                (Code::Shown(qr, _), _) => Face::Code(Arc::clone(qr)),
                (Code::Over, _) => Face::Over,
            };
            return Stands { face, paired: None };
        };
        let stands = if !is_on {
            "Wireless is off"
        } else if self.is_in {
            "Connected"
        } else {
            "Not here now"
        };
        let face = Face::Paired {
            name: name.clone(),
            says: why.unwrap_or_else(|| stands.to_owned()),
        };
        Stands {
            face,
            paired: Some(*is_on),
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
