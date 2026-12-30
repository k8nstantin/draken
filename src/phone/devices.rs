//! The phones and tablets that are paired, as the windows see them: which are in, what each has open and wants, and
//! what all of them together want of the terminals.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::phone::does::{Does, Said};
use crate::phone::face::Listed;
use crate::phone::gate::PhoneId;
use crate::phone::hand::{Hand, Opened, Want};
use crate::phone::turns::Turns;
use crate::stack::Number;

/// Something that is shown no more often than a while apart.
#[derive(Debug, Default)]
pub struct Pace {
    /// When it was shown last.
    last: Option<Instant>,
    /// Whether something may have changed since.
    owes: bool,
}

impl Pace {
    /// Whether it is to be shown now.
    pub fn is_due(&mut self, least: Duration, now: Instant) -> bool {
        let is_due = self.last.is_none_or(|last| now >= last + least);
        self.owes = !is_due;
        is_due
    }

    /// It is shown now.
    pub const fn shown(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// When it is to be shown, if it is owed.
    #[must_use]
    pub fn next(&self, least: Duration) -> Option<Instant> {
        self.last.filter(|_| self.owes).map(|last| last + least)
    }
}

/// One phone or tablet.
#[derive(Debug)]
struct Device {
    id: PhoneId,
    name: String,
    is_in: bool,
    /// What it has open and wants.
    hand: Hand,
    /// How often it is shown the screen of the terminal that it has open.
    screen: Pace,
}

/// All of them.
#[derive(Debug, Default)]
pub struct Devices {
    all: Vec<Device>,
    /// What waits to be typed for them. They have one order for each terminal, so that a line of one and its Return
    /// are not parted by what another one types.
    pub turns: Turns,
}

impl Devices {
    fn of(&mut self, id: PhoneId) -> Option<&mut Device> {
        self.all.iter_mut().find(|one| one.id == id)
    }

    /// These are paired, and no others: what one that is gone had open and wanted goes with it.
    pub fn are(&mut self, phones: Vec<(PhoneId, String)>) {
        self.all
            .retain(|one| phones.iter().any(|(id, _)| *id == one.id));
        for (id, name) in phones {
            self.is_paired(id, name);
        }
        let all = &self.all;
        self.turns
            .only_of(|who| all.iter().any(|one| one.id == who));
    }

    /// This one is paired.
    pub fn is_paired(&mut self, id: PhoneId, name: String) {
        if let Some(one) = self.of(id) {
            one.name = name;
        } else {
            self.all.push(Device {
                id,
                name,
                is_in: false,
                hand: Hand::default(),
                screen: Pace::default(),
            });
        }
    }

    /// This one is in.
    pub fn came(&mut self, id: PhoneId) {
        if let Some(one) = self.of(id) {
            (one.is_in, one.screen) = (true, Pace::default());
        }
    }

    /// This one has left.
    pub fn left(&mut self, id: PhoneId, now: Instant) {
        if let Some(one) = self.of(id).filter(|one| one.is_in) {
            one.is_in = false;
            one.hand.is_lost(now);
        }
    }

    /// None is in any more.
    pub fn all_left(&mut self, now: Instant) {
        for one in self.all.iter_mut().filter(|one| one.is_in) {
            one.is_in = false;
            one.hand.is_lost(now);
        }
    }

    /// Hears what one wants. Answers what it is told at once, when there is no room for it.
    pub fn hear(&mut self, id: PhoneId, does: Does, now: Instant) -> Option<Said> {
        let (terminal, input) = self.of(id)?.hand.hear(does)?;
        let has_room = self.turns.add((id, terminal), input, now);
        (!has_room).then_some(Said::Busy(terminal))
    }

    /// Whether one is in.
    #[must_use]
    pub fn is_any_in(&self) -> bool {
        self.all.iter().any(|one| one.is_in)
    }

    /// Each with its name, and whether it is in, in the order they were paired.
    #[must_use]
    pub fn listed(&self) -> Vec<Listed> {
        let listed = |one: &Device| Listed {
            id: one.id,
            name: one.name.clone(),
            is_in: one.is_in,
        };
        self.all.iter().map(listed).collect()
    }

    /// The terminal that this one has open.
    pub fn opened(&mut self, id: PhoneId, hold: Duration, now: Instant) -> Option<Opened> {
        self.of(id)?.hand.opened(hold, now)
    }

    /// This one has a terminal open now that was made for it.
    pub fn opens(&mut self, id: PhoneId, terminal: Number, size: [usize; 2]) {
        if let Some(one) = self.of(id) {
            one.hand.opens(terminal, size);
        }
    }

    /// The terminals that are open, each with the size it is held at: one that several have open is as small as the
    /// smallest of them shows it, so that all of them see all of it. One that is not there any more is open no more:
    /// its number may stand for another one soon, which nobody has opened.
    pub fn held(
        &mut self,
        (hold, now): (Duration, Instant),
        mut is_there: impl FnMut(Number) -> bool,
    ) -> BTreeMap<Number, [usize; 2]> {
        let mut held: BTreeMap<Number, [usize; 2]> = BTreeMap::new();
        for one in &mut self.all {
            let Some(open) = one.hand.opened(hold, now) else {
                continue;
            };
            if !is_there(open.id) {
                one.hand.leaves();
                continue;
            }
            let [columns, rows] = open.size;
            let size = held.entry(open.id).or_insert(open.size);
            *size = [size[0].min(columns), size[1].min(rows)];
        }
        held
    }

    /// Those whose open screen is to be shown to them now. It counts as shown.
    pub fn want_screens(&mut self, least: Duration, now: Instant) -> Vec<PhoneId> {
        let mut due = Vec::new();
        for one in self.all.iter_mut().filter(|one| one.is_in) {
            if one.screen.is_due(least, now) {
                one.screen.shown(now);
                due.push(one.id);
            }
        }
        due
    }

    /// Takes what they want beside input.
    pub fn take_wants(&mut self) -> Vec<(PhoneId, Want)> {
        let mut wants = Vec::new();
        for one in &mut self.all {
            let of_one = one.hand.take_wants().into_iter();
            wants.extend(of_one.map(|want| (one.id, want)));
        }
        wants
    }

    /// When something is due, if nothing happens before: a screen, the end of a held size, or something to type.
    #[must_use]
    pub fn next(&self, screen: Duration, hold: Duration) -> Option<Instant> {
        let of_one = |one: &Device| {
            let shows = one.screen.next(screen).filter(|_| one.is_in);
            shows.into_iter().chain(one.hand.next(hold)).min()
        };
        let all = self.all.iter().filter_map(of_one);
        all.chain(self.turns.next()).min()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::Devices;
    use crate::phone::does::{Does, PhoneKey, Said};
    use crate::phone::hand::Want;
    use crate::phone::turns::Input;
    use crate::phone::words::Told;

    const HOLD: Duration = Duration::from_secs(30); // constant: as in the settings
    const PACE: Duration = Duration::from_millis(100); // constant: as in the settings

    /// A phone and a tablet that are in.
    fn two(now: Instant) -> Devices {
        let mut devices = Devices::default();
        devices.are(vec![(1, "Phone".to_owned()), (2, "Tablet".to_owned())]);
        for id in [1, 2] {
            devices.came(id);
        }
        assert_eq!(devices.next(PACE, HOLD), None, "{now:?}");
        devices
    }

    fn open(id: u8, size: [usize; 2]) -> Does {
        Does::Open { id, size }
    }

    fn types(id: u8, text: &str) -> Does {
        let text = Told(text.to_owned());
        Does::Type { id, text }
    }

    #[test]
    fn each_has_its_own_terminal_open_and_two_share_the_smaller_size_of_one() {
        let now = Instant::now();
        let mut devices = two(now);
        devices.hear(1, open(3, [40, 30]), now);
        devices.hear(2, open(5, [100, 20]), now);
        let held = devices.held((HOLD, now), |_| true);
        assert_eq!(held, [(3, [40, 30]), (5, [100, 20])].into());
        devices.hear(1, open(5, [40, 30]), now);
        let held = devices.held((HOLD, now), |_| true);
        assert_eq!(held, [(5, [40, 20])].into());
        // The one that stays has its own size again.
        devices.hear(1, Does::Leave, now);
        let held = devices.held((HOLD, now), |_| true);
        assert_eq!(held, [(5, [100, 20])].into());
        // One that was lost holds it a while, and one that is closed is open no more.
        devices.left(2, now);
        assert_eq!(devices.next(PACE, HOLD), Some(now + HOLD));
        assert_eq!(devices.held((HOLD, now), |_| true).len(), 1);
        assert_eq!(devices.held((HOLD, now), |_| false).len(), 0);
        assert_eq!(devices.opened(2, HOLD, now), None);
    }

    #[test]
    fn what_two_type_into_one_terminal_does_not_mix() {
        let now = Instant::now();
        let mut devices = two(now);
        assert_eq!(devices.hear(1, types(3, "one"), now), None);
        assert_eq!(devices.hear(2, types(3, "two"), now), None);
        let first = devices.turns.take(now).unwrap();
        assert_eq!((first.who, first.id), (1, 3));
        let later = now + PACE;
        let enter = Input::Key(PhoneKey::Enter);
        devices.turns.follow(&first, enter.clone(), later);
        assert!(devices.turns.take(now).is_none(), "the Return comes first");
        assert_eq!(devices.next(PACE, HOLD), Some(later));
        let next = devices.turns.take(later).unwrap();
        assert_eq!((next.who, next.input), (1, enter));
        assert_eq!(devices.turns.take(later).unwrap().who, 2);
    }

    #[test]
    fn one_that_is_removed_leaves_nothing_and_the_other_one_all_of_its_own() {
        let now = Instant::now();
        let mut devices = two(now);
        for id in [1, 2] {
            devices.hear(id, open(id_of(id), [40, 30]), now);
            devices.hear(id, types(3, "x"), now);
        }
        devices.are(vec![(2, "Tablet".to_owned())]);
        let left: Vec<(u32, bool)> = devices
            .listed()
            .iter()
            .map(|one| (one.id, one.is_in))
            .collect();
        assert_eq!(left, [(2, true)]);
        assert_eq!(devices.held((HOLD, now), |_| true), [(2, [40, 30])].into());
        assert_eq!(devices.turns.take(now).unwrap().who, 2);
        assert!(devices.turns.take(now).is_none());
        // What of it was still on its way is not typed.
        assert_eq!(devices.hear(1, types(3, "x"), now), None);
        assert!(devices.turns.take(now).is_none());
        // One that types more than there is room for is told, and the terminal is not.
        let told = (0..65).filter_map(|_| devices.hear(2, types(3, "x"), now));
        assert_eq!(told.collect::<Vec<Said>>(), [Said::Busy(3)]);
    }

    fn id_of(phone: u32) -> u8 {
        u8::try_from(phone).unwrap()
    }

    #[test]
    fn each_is_shown_its_screen_no_faster_than_it_may() {
        let now = Instant::now();
        let mut devices = two(now);
        assert_eq!(devices.want_screens(PACE, now), [1, 2]);
        devices.came(2);
        let soon = now + PACE / 2;
        assert_eq!(devices.want_screens(PACE, soon), [2], "it is new");
        assert_eq!(devices.next(PACE, HOLD), Some(now + PACE));
        devices.all_left(soon);
        assert!(!devices.is_any_in());
        assert!(devices.want_screens(PACE, now + PACE).is_empty());
    }

    #[test]
    fn who_wants_something_is_known() {
        let now = Instant::now();
        let mut devices = two(now);
        devices.hear(2, Does::New([90, 40]), now);
        devices.hear(1, Does::Scroll { id: 3, rows: 2 }, now);
        let wants = devices.take_wants();
        assert_eq!(wants, [(1, Want::Scroll(3, 2)), (2, Want::New([90, 40]))]);
        assert_eq!(devices.take_wants(), []);
    }
}
