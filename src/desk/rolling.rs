//! The preview on the desk: what opens it, the wheel, the keys and the clicks while it is open, and what is taken in the
//! end. While it is open no key and no wheel reaches a program.

use std::time::Instant;

use tracing::info;

use super::pointer::Holding;
use super::rooms::Crowded;
use super::strip::name;
use super::wheel::REST;
use super::{Desk, Order};
use crate::compose::{HEAD, Pictured, Shape};
use crate::keys::{Key, Mods, Press};
use crate::layout::Room;
use crate::mouse::Button;
use crate::parts::{Parts, Side};
use crate::roll::{Card, Hold, Roll, Spot, Stage, Through};
use crate::stack::Number;

/// How wide the picture of a split is, for each pixel of its height. constant: the look of the preview.
const SIDEWAYS: f32 = 1.3;
/// The most small screens that are drawn with their text. constant: five pictures with five each, and so many stay
/// inside the budget of a frame.
pub(super) const SCREENS: usize = 25;

/// The preview while it is open.
pub(super) struct Preview {
    pub(super) roll: Roll,
    /// Where the middle of the pictures is wanted. It stays there while places move.
    middle: f32,
    /// How many small screens had no room among those with text in the last frame.
    pub(super) empty: usize,
    /// Whether Cmd was let go since the last turn.
    let_go: bool,
}

impl Desk {
    /// Whether something other than the terminals has the mouse.
    pub(super) fn is_busy(&self) -> bool {
        self.covered() || self.roll.is_some()
    }

    /// Every terminal there is: those of this window as the strip has them, then those of the others.
    fn all_cards(&self) -> Vec<Card> {
        let here = self.parts.keys().copied().map(Card::here);
        here.chain(self.neighbours.iter().copied()).collect()
    }

    /// Opens the preview of all terminals, so many pictures after the one that shows.
    pub(super) fn open_terminals(&mut self, hold: Hold, step: isize, now: Instant) -> bool {
        let Some(front) = self.stack.front() else {
            return false;
        };
        let cards = self.all_cards();
        let roll = Roll::open(Through::Terminals, cards, Card::here(front), hold);
        let middle = self.layout.window[0] / 2.0;
        self.open_roll(
            (roll, step),
            middle,
            "This is the only terminal: ⌘T makes another one",
            now,
        )
    }

    /// Opens the preview of the virtual splits of a side, on a split that stands there or on none.
    pub(super) fn open_side(
        &mut self,
        side: Side,
        from: Option<Number>,
        hold: Hold,
        now: Instant,
    ) -> bool {
        let Some(parts) = self.parts() else {
            return false;
        };
        let virtuals = parts.virtuals(side).iter().copied();
        let cards: Vec<Card> = from.into_iter().chain(virtuals).map(Card::here).collect();
        let width = self.layout.window[0];
        let middle = match (from.and_then(|number| self.room(number)), side) {
            (Some(room), _) => room.place[0] + room.place[2] / 2.0,
            (None, Side::Left) => 0.0,
            (None, Side::Right) => width,
            (None, Side::Up | Side::Down) => width / 2.0,
        };
        let first = cards.first().copied();
        let through = Through::Side { side, from };
        let roll = first.and_then(|first| Roll::open(through, cards, first, hold));
        self.open_roll(
            (roll, 0),
            middle,
            "Nothing is virtual on this side: ⌘B makes a split virtual",
            now,
        )
    }

    fn open_roll(
        &mut self,
        (roll, step): (Option<Roll>, isize),
        middle: f32,
        nothing: &str,
        now: Instant,
    ) -> bool {
        if self.is_busy() || self.pointer.holding != Holding::Nothing {
            return false;
        }
        let Some(mut roll) = roll else {
            self.say(nothing, now);
            return false;
        };
        roll.step(step);
        self.mouse_left();
        self.roll = Some(Preview {
            roll,
            middle,
            empty: 0,
            let_go: false,
        });
        self.pacing.changed = true;
        true
    }

    /// The preview by key: of all terminals in a terminal, and in a split of the virtual ones of its side.
    pub(super) fn open_preview(&mut self, now: Instant) {
        self.close_menu();
        let Some((front, side)) = self.selected_with_side() else {
            return;
        };
        match side {
            None => self.preview_terminals(now),
            Some(side) => {
                if self.open_side(side, Some(front), Hold::Held, now) {
                    self.step_roll(1);
                }
            }
        }
    }

    /// The preview of all terminals by key, also in a split.
    pub(super) fn preview_terminals(&mut self, now: Instant) {
        self.close_menu();
        self.open_terminals(Hold::Held, 1, now);
    }

    fn selected_with_side(&self) -> Option<(Number, Option<Side>)> {
        let parts = self.parts()?;
        Some((parts.selected(), parts.side_of(parts.selected())))
    }

    /// Closes the preview, and changes nothing more.
    pub(super) fn close_roll(&mut self) {
        if self.roll.take().is_some() {
            self.pacing.changed = true;
            self.look_at_edge();
        }
    }

    fn step_roll(&mut self, by: isize) {
        if let Some(preview) = &mut self.roll {
            preview.roll.step(by);
            self.pacing.changed = true;
        }
    }

    /// The wheel turned with Cmd alone over a terminal or a split: the preview opens. Answers whether it was for that.
    pub(super) fn opens_roll(&mut self, pixels: f32, mods: Mods, now: Instant) -> bool {
        if mods != Mods::CMD {
            return false;
        }
        let side = self
            .pointed()
            .and_then(|number| Some((number, self.parts()?.side_of(number))));
        let is_open = match side {
            Some((number, Some(side))) => self.open_side(side, Some(number), Hold::Held, now),
            Some((_, None)) => self.open_terminals(Hold::Held, 0, now),
            None => false,
        };
        if is_open {
            self.wheel_on_roll(pixels, mods, now);
        }
        true
    }

    /// The wheel turned. Answers whether the preview took it, or just closed: a wheel goes on turning by itself for a
    /// while, and the text would run away under the mouse.
    pub(super) fn wheel_on_roll(&mut self, pixels: f32, mods: Mods, now: Instant) -> bool {
        self.take_let_go(now);
        let points = pixels / self.layout.scale;
        if let Some(preview) = &mut self.roll {
            self.last_input = now;
            if mods.has(Mods::CMD) {
                preview.roll.hold();
            }
            preview.roll.turn(points);
            self.pacing.changed = true;
            return true;
        }
        let spent = self.spent.take();
        self.spent = spent
            .filter(|since| now.saturating_duration_since(*since) < REST)
            .map(|_| now);
        self.spent.is_some()
    }

    /// A key was pressed. Answers whether the preview took it: it takes all of them.
    pub(super) fn key_on_roll(&mut self, press: &Press, now: Instant) -> bool {
        self.take_let_go(now);
        let Some(preview) = &mut self.roll else {
            return false;
        };
        let cmd = press.mods.has(Mods::CMD);
        if cmd {
            preview.roll.hold();
        }
        let is_next = cmd && matches!(press.key, Key::Char('j' | 'J'));
        if press.key == Key::Down || is_next {
            self.step_roll(1);
        } else if press.key == Key::Up {
            self.step_roll(-1);
        } else if press.key == Key::Return {
            self.take_chosen(now);
        } else if press.key == Key::Escape {
            self.close_roll();
        }
        true
    }

    /// A button went down. Answers whether the preview took it: it takes every press. One on a picture takes that, or
    /// brings it to the front when it is a virtual split; one beside them closes the preview.
    pub(super) fn pressed_on_roll(&mut self, button: Button, now: Instant) -> bool {
        self.take_let_go(now);
        let at = self.flat();
        let Some(preview) = &self.roll else {
            return false;
        };
        let card = preview.roll.at(at, &self.stage(preview));
        match (card, preview.roll.through()) {
            (None, _) => self.close_roll(),
            (Some(_), _) if button != Button::Left => {}
            (Some(card), Through::Terminals) => {
                self.close_roll();
                self.take(card, now);
            }
            (Some(card), Through::Side { .. }) => self.bring_clicked(card.number, now),
        }
        true
    }

    /// One more virtual split comes to the front, and the preview stays open for the next.
    fn bring_clicked(&mut self, number: Number, now: Instant) {
        let shows = |desk: &Self| desk.parts().is_some_and(|parts| parts.shows(number));
        if shows(self) {
            return;
        }
        self.reach(number, Crowded::Stays, now);
        if shows(self)
            && let Some(preview) = &mut self.roll
        {
            preview.roll.note_click();
        }
    }

    /// The operator let go of Cmd: what is chosen is taken, in the next turn or before the next key, wheel or press.
    ///
    /// The Mac says the same when the window loses the keys, and that it lost them only after it. Then the preview has
    /// closed before the turn, and nothing is taken.
    pub const fn let_go_of_cmd(&mut self) {
        if let Some(preview) = &mut self.roll {
            preview.let_go = preview.roll.is_held();
        }
    }

    /// Takes what is chosen when Cmd was let go.
    pub(super) fn take_let_go(&mut self, now: Instant) {
        if self.roll.as_ref().is_some_and(|preview| preview.let_go) {
            self.take_chosen(now);
            self.spent = Some(now);
        }
    }

    fn take_chosen(&mut self, now: Instant) {
        let Some(preview) = &self.roll else {
            return;
        };
        let (card, through) = (preview.roll.takes(), preview.roll.through());
        self.close_roll();
        let Some(card) = card else {
            return;
        };
        match through {
            Through::Terminals => self.take(card, now),
            Through::Side {
                from: Some(from), ..
            } => self.change_places(from, card.number, now),
            Through::Side { from: None, .. } => self.reach(card.number, Crowded::Stays, now),
        }
    }

    /// A terminal comes to the front with its splits as they were left; the window of another one does that.
    fn take(&mut self, card: Card, now: Instant) {
        self.last_input = now;
        match card.window {
            None => self.bring_terminal(card.number),
            Some(window) => self.orders.push(Order::Take {
                window,
                terminal: card.number,
            }),
        }
    }

    /// Another window lets the operator take a terminal of this one.
    pub fn taken(&mut self, terminal: Number) {
        self.close_roll();
        self.bring_terminal(terminal);
    }

    /// What closed meanwhile leaves the preview. It closes when nothing is left to go to, and when a question opens.
    pub(super) fn keep_roll(&mut self) {
        let Some(preview) = &self.roll else {
            return;
        };
        let open = match preview.roll.through() {
            Through::Terminals => self.all_cards(),
            Through::Side { .. } => {
                let numbers = self.parts().map_or_else(Vec::new, Parts::numbers);
                numbers.into_iter().map(Card::here).collect()
            }
        };
        let is_asked = !self.asked.is_empty();
        let Some(preview) = &mut self.roll else {
            return;
        };
        let count = preview.roll.cards().len();
        if !preview.roll.go_on_with(&open) || is_asked {
            self.close_roll();
        } else if preview.roll.cards().len() != count {
            self.pacing.changed = true;
        }
    }

    /// The room the pictures have.
    fn stage(&self, preview: &Preview) -> Stage {
        let [left, _, wide, _] = self.layout.inside();
        let top = self.layout.strip();
        let high = (self.layout.window[1] - self.layout.edge - top).max(1.0);
        Stage {
            area: [left, top, wide, high],
            middle: preview.middle,
            head: (self.own.cell[1] * HEAD).round(),
            shape: match preview.roll.through() {
                Through::Terminals => self.layout.window[0] / high,
                Through::Side { .. } => SIDEWAYS,
            },
        }
    }

    /// The preview, while it is open.
    #[must_use]
    pub fn preview(&self) -> Option<&Roll> {
        self.roll.as_ref().map(|preview| &preview.roll)
    }

    /// The pictures of the open preview, from the back to the front.
    #[must_use]
    pub fn spots(&self) -> Vec<(Card, Spot)> {
        let Some(preview) = &self.roll else {
            return Vec::new();
        };
        let cards = preview.roll.cards();
        let spots = preview.roll.spots(&self.stage(preview)).into_iter();
        spots
            .filter_map(|spot| Some((*cards.get(spot.index)?, spot)))
            .collect()
    }

    /// The terminals of other windows whose pictures are drawn now.
    #[must_use]
    pub fn watches(&self) -> Vec<Card> {
        let all = self.spots().into_iter().map(|(card, _)| card);
        all.filter(|card| card.window.is_some()).collect()
    }

    /// Everything of this window that the preview draws.
    pub(super) fn pictured_here(&self) -> Vec<Number> {
        let Some(preview) = &self.roll else {
            return Vec::new();
        };
        let through = preview.roll.through();
        let here = self.spots().into_iter().map(|(card, _)| card);
        let here = here.filter(|card| card.window.is_none());
        let shown = here.flat_map(|card| match through {
            Through::Terminals => self.in_sight_of(card.number),
            Through::Side { .. } => vec![card.number],
        });
        shown.collect()
    }

    fn in_sight_of(&self, terminal: Number) -> Vec<Number> {
        let parts = self.parts.get(&terminal);
        parts.map_or_else(Vec::new, Parts::in_sight)
    }

    /// Takes the terminals of the other windows, for the preview.
    pub fn know(&mut self, neighbours: Vec<Card>) {
        self.neighbours = neighbours;
    }

    /// Another window draws these terminals in its preview: what comes in them is news for it.
    pub fn show_to_another(&mut self, terminals: &[Number]) {
        let of = |terminal: &Number| self.in_sight_of(*terminal);
        self.watched = terminals.iter().flat_map(of).collect();
    }

    /// Keeps the screens of a terminal and its splits as they are now: another window is about to draw them.
    pub fn refresh_for_another(&mut self, terminal: Number, now: Instant) {
        for number in self.in_sight_of(terminal) {
            if let Some(terminal) = self.terminals.get_mut(&number) {
                terminal.refresh(now, &self.config);
            }
        }
    }

    /// Whether something new came for the preview of another window since this was last asked.
    pub fn take_news(&mut self) -> bool {
        std::mem::take(&mut self.news)
    }

    /// The numbers of all terminals, in the order of the strip.
    #[must_use]
    pub fn all_terminals(&self) -> Vec<Number> {
        self.parts.keys().copied().collect()
    }

    /// The picture of a terminal with its splits as they stand in the window.
    #[must_use]
    pub fn pictured(&self, terminal: Number, now: Instant) -> Option<Pictured<'_>> {
        let parts = self.parts.get(&terminal)?;
        let rooms = self.rooms_of(parts);
        let own = self.terminals.get(&terminal)?;
        let (all, shown) = (parts.numbers().len(), parts.in_sight().len());
        let says = match (all - 1, all - shown) {
            (0, _) => "no splits".to_owned(),
            (1, 0) => "1 split".to_owned(),
            (1, hidden) => format!("1 split, {hidden} virtual"),
            (splits, 0) => format!("{splits} splits"),
            (splits, hidden) => format!("{splits} splits, {hidden} virtual"),
        };
        let view = |(number, room): (Number, Room)| {
            let one = self.terminals.get(&number)?;
            Some(super::painting::view(
                (number, room),
                one,
                &self.config,
                now,
                false,
            ))
        };
        Some(Pictured {
            shape: Shape::Window(self.layout),
            views: rooms.into_iter().filter_map(view).collect(),
            name: name(own).to_owned(),
            head: view((terminal, self.layout.whole(own.print.cell)))?,
            says,
            calls: parts.numbers().iter().any(|one| self.is_calling(*one, now)),
        })
    }

    /// The picture of one split.
    pub(super) fn pictured_split(&self, number: Number, now: Instant) -> Option<Pictured<'_>> {
        let one = self.terminals.get(&number)?;
        let is_seen = self.owner(number)?.shows(number);
        let room = self.layout.whole(one.print.cell);
        let view = super::painting::view((number, room), one, &self.config, now, false);
        Some(Pictured {
            shape: Shape::Alone,
            views: vec![view],
            name: name(one).to_owned(),
            head: view,
            says: if is_seen { "in front" } else { "virtual" }.to_owned(),
            calls: self.is_calling(number, now),
        })
    }

    /// Notes how many small screens are left empty in this frame, and says so in the log when that changed.
    pub(super) fn note_empty(&mut self, count: usize) {
        if let Some(preview) = &mut self.roll
            && preview.empty != count
        {
            preview.empty = count;
            info!(
                count,
                most = SCREENS,
                "small screens of the preview are drawn without text"
            );
        }
    }
}
