//! Wireless over all windows: whether it is off, shows a code or listens, what the card on the drum says of it, and what
//! the phones are shown. It decides nothing about who is let in.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::info;

use crate::config::Config;
use crate::outside::{Air, AirLimits, AirNews, Outside, Wake};
use crate::phone::devices::{Devices, Pace};
use crate::phone::does::Said;
use crate::phone::face::{Face, Listed, Phones, Qr, Stands};
use crate::phone::gate::PhoneId;
use crate::phone::order::AirOrder;
use crate::phone::rows::Shown;
use crate::phone::told::Told;
use crate::phone::words::Drum;

/// The code that pairs a phone, as the card shows it.
#[derive(Debug, Default)]
enum Code {
    #[default]
    None,
    Asked,
    /// Since when it is shown.
    Shown(Arc<Qr>, Instant),
    Over,
    /// There is none: so many phones are paired, and no more may be.
    Full(usize),
}

/// A phone that has used the code.
#[derive(Debug)]
struct Newest {
    id: PhoneId,
    /// Since when it is in.
    came: Option<Instant>,
}

/// How soon each thing may be shown again, and how long a size is held, from the settings.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Times {
    pub(crate) drum: Duration,
    pub(crate) screen: Duration,
    pub(crate) hold: Duration,
}

impl Times {
    pub(crate) const fn of(config: &Config) -> Self {
        Self {
            drum: config.phone_drum_ms,
            screen: config.phone_screen_ms,
            hold: config.phone_hold_secs,
        }
    }
}

/// The talk with the phones, as the windows see it.
pub(crate) struct Wireless {
    outside: Arc<dyn Outside>,
    wake: Wake,
    air: Option<Box<dyn Air>>,
    /// Whether what was kept was looked at once.
    has_begun: bool,
    /// An order that the talk has not answered: one that ended meanwhile did not carry it out.
    owed: Option<AirOrder>,
    /// Whether the phones that are paired are listened for.
    is_on: bool,
    /// The phone that has used the code, until the drum with it closes.
    newest: Option<Newest>,
    code: Code,
    /// Why it does not listen.
    fails: Option<String>,
    /// What could not be written or deleted.
    trouble: Option<String>,
    /// How often they are shown the drum.
    drum: Pace,
    /// The phones that are paired, and what they have open and want.
    pub(crate) devices: Devices,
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
        most: config.phone_most,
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
            is_on: false,
            newest: None,
            code: Code::None,
            fails: None,
            trouble: None,
            drum: Pace::default(),
            devices: Devices::default(),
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
            AirOrder::NoCode | AirOrder::Off | AirOrder::Remove(_) | AirOrder::RemoveAll => {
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
            self.devices.all_left(now);
            self.fails = None;
            if let Some(owed) = self.owed.take() {
                self.start(owed, config);
            }
        }
    }

    fn take(&mut self, news: AirNews, now: Instant) {
        match news {
            AirNews::Kept { phones, is_on } => {
                self.devices.are(phones);
                self.is_on = is_on;
                self.owed = None;
            }
            AirNews::Paired { id, name } => {
                self.devices.is_paired(id, name);
                (self.is_on, self.code) = (true, Code::None);
                self.newest = Some(Newest { id, came: None });
                self.owed = None;
            }
            AirNews::Full(count) => (self.code, self.owed) = (Code::Full(count), None),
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
            AirNews::In(id) => {
                self.devices.came(id);
                self.drum = Pace::default();
                if let Some(newest) = self.newest.as_mut().filter(|newest| newest.id == id) {
                    newest.came.get_or_insert(now);
                }
            }
            AirNews::Out(id) => self.devices.left(id, now),
            AirNews::Does(id, does) => {
                if let Some(said) = self.devices.hear(id, does, now) {
                    self.say(id, said);
                }
            }
        }
    }

    /// Tells a phone what came of something it wanted.
    pub(crate) fn say(&mut self, id: PhoneId, said: Said) {
        if let Some(air) = &mut self.air {
            air.say(id, said);
        }
    }

    /// How the phones stand, for the drums and the menus. A code that is shown goes before the phones that are paired.
    pub(crate) fn stands(&self, now: Instant) -> Stands {
        let why = self.trouble.as_ref().or(self.fails.as_ref()).cloned();
        let phones = Phones {
            is_on: self.is_on,
            all: self.devices.listed(),
        };
        let face = match (&self.code, why) {
            (Code::Asked, None) => Face::Coming,
            (Code::Asked, Some(why)) => Face::Trouble(why),
            (Code::Shown(qr, since), _) if now >= *since + HINTS => Face::Hint(Arc::clone(qr)),
            (Code::Shown(qr, _), _) => Face::Code(Arc::clone(qr)),
            (Code::Over, _) => Face::Over,
            (Code::Full(count), _) => Face::Paired {
                first: format!("{count} are paired, which is the most"),
                says: "Remove one in the menu first".to_owned(),
            },
            (Code::None, why) => without_code(&phones, self.newest.as_ref(), why),
        };
        Stands {
            face,
            phones,
            came: self.newest.as_ref().and_then(|newest| newest.came),
        }
    }

    /// Whether the drum of the phones is to be put together now: one is there, and the last time is long enough ago.
    pub(crate) fn wants_drum(&mut self, least: Duration, now: Instant) -> bool {
        self.devices.is_any_in() && self.drum.is_due(least, now)
    }

    /// Shows a phone this screen of the terminal that it has open.
    pub(crate) fn show_screen(&mut self, id: PhoneId, screen: Option<Shown>) {
        if let Some(air) = &mut self.air {
            air.show_screen(id, screen);
        }
    }

    /// Shows the phones this drum.
    pub(crate) fn show(&mut self, drum: Drum, now: Instant) {
        self.drum.shown(now);
        if let Some(air) = &mut self.air {
            air.show(drum);
        }
    }

    /// When it wants the next turn, if nothing happens before.
    pub(crate) fn next(&self, times: Times, now: Instant) -> Option<Instant> {
        let drum = self.drum.next(times.drum);
        let drum = drum.filter(|_| self.devices.is_any_in());
        let hint = match self.code {
            Code::Shown(_, since) => Some(since + HINTS).filter(|hint| *hint > now),
            Code::None | Code::Asked | Code::Over | Code::Full(_) => None,
        };
        let devices = self.devices.next(times.screen, times.hold);
        drum.into_iter().chain(hint).chain(devices).min()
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

/// What the card shows without a code: the phone that has just come, the one that is paired, or how many are and who of
/// them is connected; and why there is none.
fn without_code(phones: &Phones, newest: Option<&Newest>, why: Option<String>) -> Face {
    let is_newest = |one: &&Listed| newest.is_some_and(|newest| newest.id == one.id);
    let of_one = phones.all.iter().find(is_newest).or(match &phones.all[..] {
        [one] => Some(one),
        _ => None,
    });
    let (first, stands) = match of_one {
        _ if phones.all.is_empty() => return why.map_or(Face::None, Face::Trouble),
        Some(one) if one.is_in => (one.name.clone(), "Connected".to_owned()),
        Some(one) => (one.name.clone(), "Not here now".to_owned()),
        None => several(&phones.all),
    };
    let says = if phones.is_on {
        why.unwrap_or(stands)
    } else {
        why.unwrap_or_else(|| "Wireless is off".to_owned())
    };
    Face::Paired { first, says }
}

/// How many of several phones are connected, and their names.
fn several(all: &[Listed]) -> (String, String) {
    let names = all.iter().filter(|one| one.is_in);
    let names: Vec<&str> = names.map(|one| one.name.as_str()).collect();
    let count = all.len();
    match names.len() {
        0 => (format!("{count} devices"), "None here now".to_owned()),
        here => (format!("{here} of {count} connected"), names.join(", ")),
    }
}
