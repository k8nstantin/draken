//! What all windows of Draken do together: they end, they close every terminal and one of them stays, they hide every
//! terminal into one of them, and one does a line of the menu that another one ordered for its terminal.

use std::time::Instant;

use tracing::info;

use crate::desk::{Cargo, Comes, Desk, Did, FILLING, ForOne, SaveFirst};
use crate::phone::card::Card;
use crate::phone::does::Said;
use crate::phone::gate::PhoneId;
use crate::phone::hand::Want;
use crate::phone::words::Drum;
use crate::stack::Number;
use crate::windows::{BUSY, WindowNumber, Windows};
use crate::wireless::Times;

/// What is said when not every terminal could change its window. constant: the words of the notice.
const ONE_BUSY: &str = "One starts or closes just now: try again";

/// From which window the terminals go, and to which.
#[derive(Clone, Copy)]
struct Hands {
    from: WindowNumber,
    to: WindowNumber,
}

impl Windows {
    /// Cmd Q: where something would be lost the operator is asked once for all, and else every window closes and
    /// Draken ends.
    pub(crate) fn quit(&mut self, number: WindowNumber, now: Instant) {
        if self.order.iter().any(|one| one.desk.worth_asking()) {
            if let Some(desk) = self.desk_mut(number) {
                desk.ask_about_all(now);
            }
        } else {
            self.close_all(SaveFirst::No, now);
        }
    }

    /// Every window closes with its terminals, and Draken ends.
    pub(crate) fn close_all(&mut self, save: SaveFirst, now: Instant) {
        for one in &mut self.order {
            one.desk.close_all(save, now);
        }
    }

    /// "Close all": every terminal of every window closes, and every window but this one is done with. This one stays
    /// with nothing in it and opens the called drum. A window whose text cannot be saved stays as it is, and says why.
    pub(crate) fn close_and_stay(&mut self, number: WindowNumber, save: SaveFirst, now: Instant) {
        info!(
            number,
            windows = self.order.len(),
            ?save,
            "every terminal closes, and one window stays"
        );
        for one in &mut self.order {
            if one.number == number {
                one.desk.close_all_and_stay(save, now);
            } else {
                one.desk.close_all(save, now);
            }
        }
    }

    /// "Make virtual all": every terminal of every window goes out of sight and runs on. This
    /// window keeps them all and opens the called drum; the others are done with. Not while a window fills the screen.
    pub(crate) fn hide_all(&mut self, number: WindowNumber, now: Instant) {
        if self.order.iter().any(|one| one.desk.is_filling()) {
            self.say(number, FILLING, now);
            return;
        }
        let others = self.order.iter().filter(|one| one.number != number);
        let others: Vec<WindowNumber> = others.map(|one| one.number).collect();
        let mut all_came = true;
        for from in &others {
            all_came &= self.empty(
                Hands {
                    from: *from,
                    to: number,
                },
                now,
            );
        }
        info!(
            number,
            windows = others.len() + 1,
            all_came,
            "every terminal goes out of sight, into one window"
        );
        if let Some(desk) = self.desk_mut(number) {
            desk.note_for_hiding();
            desk.stay_with_drum(now);
        }
        if !all_came {
            self.say(number, ONE_BUSY, now);
        }
    }

    /// Hides what a window shows. Another window keeps all its terminals, and this one goes; the last one stays, empty.
    pub(crate) fn put_away(&mut self, number: WindowNumber, now: Instant) {
        let other = self.order.iter().find(|one| one.number != number);
        let Some(other) = other.map(|one| one.number) else {
            if let Some(desk) = self.desk_mut(number) {
                desk.go_away(now);
            }
            return;
        };
        let hands = Hands {
            from: number,
            to: other,
        };
        if !self.empty(hands, now) {
            self.say(number, ONE_BUSY, now);
        }
    }

    /// Hands every main terminal of one window to another, which keeps them hidden; the window that is empty then is
    /// done with. Answers whether all of them could go: one that starts or closes just now stays where it is.
    fn empty(&mut self, Hands { from, to }: Hands, now: Instant) -> bool {
        let roots = self.desk_mut(from).map_or_else(Vec::new, |desk| {
            desk.note_for_hiding();
            desk.order().to_vec()
        });
        for root in roots {
            if let Some(cargo) = self.hand_over(from, root) {
                self.receive(to, cargo, Comes::Hidden);
            }
        }
        let is_empty = self.desk(from).is_some_and(|desk| desk.order().is_empty());
        if is_empty && let Some(desk) = self.desk_mut(from) {
            desk.quit(now);
        }
        is_empty
    }

    /// A line of the menu for a main terminal, done in the window that has it. What that window says of it is said in
    /// the window that ordered it too, also when it comes later.
    pub(crate) fn for_one(
        &mut self,
        number: WindowNumber,
        (root, line): (Number, ForOne),
        now: Instant,
    ) {
        let mut all = self.order.iter_mut();
        let Some(owner) = all.find(|one| one.desk.has(root)) else {
            self.say(number, BUSY, now);
            return;
        };
        owner.desk.do_for(root, line, now);
        if owner.number != number {
            self.speaks_to = Some(number);
        }
        self.pass_words(now);
    }

    /// What a window said of a line that another one ordered goes to that one.
    pub(crate) fn pass_words(&mut self, now: Instant) {
        let Some(to) = self.speaks_to else {
            return;
        };
        let words = self.order.iter_mut().filter(|one| one.number != to);
        let words: Vec<String> = words.filter_map(|one| one.desk.take_word()).collect();
        for word in words {
            self.say(to, &word, now);
        }
    }

    /// Hears the phones, tells every window how they stand, and shows them what is new.
    pub(crate) fn mind_phone(&mut self, now: Instant) {
        let first = self.order.iter().find(|one| one.desk.has_settings());
        let Some(config) = first.map(|one| one.desk.config()) else {
            return;
        };
        let times = Times::of(config);
        self.wireless.begin(config);
        self.wireless.hear(config, now);
        let stands = self.wireless.stands(now);
        self.do_for_phone(now);
        let order = &self.order;
        let is_there = |id| order.iter().any(|one| one.desk.holds(id));
        let held = self.wireless.devices.held((times.hold, now), is_there);
        for one in &mut self.order {
            one.desk.phone_stands(&stands);
            one.desk.hold(&held);
        }
        for phone in self.wireless.devices.want_screens(times.screen, now) {
            let open = self.wireless.devices.opened(phone, times.hold, now);
            let holder = open.and_then(|open| self.holder(open.id).zip(Some(open.id)));
            let screen = holder.and_then(|(desk, id)| desk.phone_screen(id, now));
            self.wireless.show_screen(phone, screen);
        }
        if self.wireless.wants_drum(times.drum, now) {
            let drum = self.phone_drum(now);
            self.wireless.show(drum, now);
        }
    }

    /// The window that has a terminal or a split.
    fn holder(&mut self, id: Number) -> Option<&mut Desk> {
        let mut all = self.order.iter_mut().map(|one| &mut one.desk);
        all.find(|desk| desk.holds(id))
    }

    /// Does what the phones want of the terminals and what is due by now.
    fn do_for_phone(&mut self, now: Instant) {
        for (phone, want) in self.wireless.devices.take_wants() {
            match want {
                Want::Scroll(id, rows) => {
                    if let Some(desk) = self.holder(id) {
                        desk.phone_scrolls(id, rows, now);
                    }
                }
                Want::New(size) => self.new_for_phone(phone, size, now),
            }
        }
        // bounded-by: what waits, since what follows a turn is due later
        while let Some(turn) = self.wireless.devices.turns.take(now) {
            let did = self
                .holder(turn.id)
                .map_or_else(|| Did::nothing(&turn), |desk| desk.phone_turn(&turn, now));
            if let Some((input, due)) = did.next {
                self.wireless.devices.turns.follow(&turn, input, due);
            }
            if let Some(said) = did.said {
                self.wireless.say(turn.who, said);
            }
        }
    }

    /// Makes a terminal that is on the drum and in no window, and is open on this phone.
    fn new_for_phone(&mut self, phone: PhoneId, size: [usize; 2], now: Instant) {
        let Some(one) = self.order.first_mut() else {
            return;
        };
        let said = match one.desk.open_hidden(now) {
            Ok(id) => {
                self.wireless.devices.opens(phone, id, size);
                Said::New(id)
            }
            Err(why) => Said::NotNew(why),
        };
        self.wireless.say(phone, said);
    }

    /// What the drum of the phones shows: every terminal of every window, and the phrase of the front.
    fn phone_drum(&mut self, now: Instant) -> Drum {
        let began = self.began;
        let all = self.order.iter_mut();
        let mut cards: Vec<Card> = all
            .flat_map(|one| one.desk.phone_cards(began, now))
            .collect();
        cards.sort_by_key(|card| card.id);
        let since = now.saturating_duration_since(began);
        Drum {
            now_ms: u64::try_from(since.as_millis()).unwrap_or(u64::MAX),
            phrase: self.order.first().map_or("", |one| one.desk.phrase()),
            cards,
        }
    }

    pub(crate) fn hand_over(&mut self, number: WindowNumber, root: Number) -> Option<Cargo> {
        self.desk_mut(number)?.hand_over(root)
    }

    pub(crate) fn receive(&mut self, number: WindowNumber, cargo: Cargo, comes: Comes) {
        if let Some(desk) = self.desk_mut(number) {
            desk.receive(cargo, comes);
        }
    }

    pub(crate) fn say(&mut self, number: WindowNumber, text: &str, now: Instant) {
        if let Some(desk) = self.desk_mut(number) {
            desk.say(text, now);
        }
    }
}
