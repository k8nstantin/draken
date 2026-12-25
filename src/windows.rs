//! All windows of Draken: which there are, their order, and what goes from one to another. It knows no window of the Mac:
//! the app tells it what happens in which one, and carries out the orders.

use std::time::Instant;

use tracing::info;

use crate::config::{NAME, NewLook};
use crate::desk::{Desk, Order, Showing, Ways};
use crate::layout::Layout;
use crate::look::Theme;
use crate::pace::{Seen, sooner};
use crate::roll::Card;
use crate::stack::Number;
use crate::store::Fonts;

/// A window, by the number it keeps as long as it is open, counted from 1.
pub type WindowNumber = usize;

/// What a window is called where the Mac lists them: the first one bears the name alone.
#[must_use]
pub fn title(number: WindowNumber) -> String {
    match number {
        1 => NAME.to_owned(),
        _ => format!("{NAME} {number}"),
    }
}

struct Window {
    number: WindowNumber,
    desk: Desk,
    /// Where its left top is on the screens of the Mac, in points.
    place: [f32; 2],
}

/// The windows of Draken.
pub struct Windows {
    /// From the front to the back, in the order in which they last had the keys.
    order: Vec<Window>,
    /// The numbers in the order in which the windows opened.
    ages: Vec<WindowNumber>,
    fonts: Option<Box<dyn Fonts>>,
}

impl Windows {
    /// The first window. It is ordered as soon as the settings are known.
    #[must_use]
    pub fn new(ways: Ways, now: Instant) -> Self {
        let desk = Desk::new(ways, now);
        Self {
            order: vec![window(1, desk)],
            ages: vec![1],
            fonts: None,
        }
    }

    /// What is in one window.
    #[must_use]
    pub fn desk(&self, number: WindowNumber) -> Option<&Desk> {
        let mut all = self.order.iter();
        all.find(|one| one.number == number).map(|one| &one.desk)
    }

    /// What is in one window, to tell it what happens there.
    pub fn desk_mut(&mut self, number: WindowNumber) -> Option<&mut Desk> {
        let mut all = self.order.iter_mut();
        all.find(|one| one.number == number)
            .map(|one| &mut one.desk)
    }

    /// The numbers of the windows from the front to the back.
    #[must_use]
    pub fn order(&self) -> Vec<WindowNumber> {
        self.order.iter().map(|one| one.number).collect()
    }

    /// Takes the fonts, which take a while to find.
    pub fn take_fonts(&mut self, fonts: Box<dyn Fonts>, now: Instant) {
        for one in &mut self.order {
            one.desk.take_fonts(fonts.another(), now);
        }
        self.fonts = Some(fonts);
    }

    /// The operator sees more or less of a window than before. The one with the keys is the one in front.
    pub fn seen(&mut self, number: WindowNumber, seen: Seen, now: Instant) {
        if seen == Seen::InFront {
            self.bring(number);
        }
        if let Some(desk) = self.desk_mut(number) {
            desk.seen(seen, now);
        }
    }

    /// The mouse moves in a window: it is in no other, also when the Mac did not say that it left one.
    pub fn mouse_in(&mut self, number: WindowNumber) {
        for other in self.order.iter_mut().filter(|one| one.number != number) {
            other.desk.mouse_left();
        }
    }

    /// A window is at another place: its left top in points.
    pub fn moved(&mut self, number: WindowNumber, place: [f32; 2]) {
        let mut all = self.order.iter_mut();
        if let Some(window) = all.find(|one| one.number == number) {
            window.place = place;
        }
    }

    /// What a click through a window brings, at a place of it in pixels: a window behind and a terminal of it. With
    /// Cmd that is the nearest window that lies there, with the terminal there; one that is closing is passed over.
    /// Without, the nearest letter that shows there.
    fn behind(
        &self,
        number: WindowNumber,
        at: [f32; 2],
        with_cmd: bool,
        now: Instant,
    ) -> Option<(WindowNumber, Number)> {
        let mut windows = self.order.iter().skip_while(|one| one.number != number);
        let front = windows.next()?;
        let scale = front.desk.layout().scale;
        let point = [
            front.place[0] + at[0] / scale,
            front.place[1] + at[1] / scale,
        ];
        for one in windows.filter(|one| one.desk.is_seen() != Seen::Not) {
            let Layout { window, scale, .. } = one.desk.layout();
            let inside = [
                (point[0] - one.place[0]) * scale,
                (point[1] - one.place[1]) * scale,
            ];
            if !(0.0..window[0]).contains(&inside[0]) || !(0.0..window[1]).contains(&inside[1]) {
                continue;
            }
            if with_cmd {
                match one.desk.lies(inside) {
                    Some(terminal) => return Some((one.number, terminal)),
                    // It is closing.
                    None => continue,
                }
            }
            match one.desk.shows(inside, now) {
                Showing::Letter(terminal) => return Some((one.number, terminal)),
                Showing::Solid => return None,
                Showing::Behind => {}
            }
        }
        None
    }

    fn bring(&mut self, number: WindowNumber) {
        // The others keep their order.
        self.order.sort_by_key(|one| one.number != number);
    }

    /// One turn of every window. Answers what the app has to do, and in which window.
    pub fn turn(&mut self, now: Instant) -> Vec<(WindowNumber, Order)> {
        for number in self.order() {
            self.turn_one(number, now);
            let shared = self.desk_mut(number).and_then(Desk::take_shared);
            if let Some(shared) = shared {
                let others = self.order.iter_mut().filter(|one| one.number != number);
                others.for_each(|one| one.desk.follow(&shared, now));
            }
        }
        let mut left = Vec::new();
        for number in self.order() {
            let orders = self.desk_mut(number).map(Desk::take_orders);
            for order in orders.into_iter().flatten() {
                self.carry_out(number, order, &mut left, now);
            }
        }
        self.tell_neighbours();
        self.tell_news();
        left
    }

    /// One turn of a window. While its preview is open it gets the terminals of the others to draw: no desk knows
    /// another one.
    fn turn_one(&mut self, number: WindowNumber, now: Instant) {
        let watched = self.desk(number).map_or_else(Vec::new, Desk::watches);
        let Some(at) = self.order.iter().position(|one| one.number == number) else {
            return;
        };
        let (before, rest) = self.order.split_at_mut(at);
        let Some((own, after)) = rest.split_first_mut() else {
            return;
        };
        for card in &watched {
            let mut others = before.iter_mut().chain(after.iter_mut());
            if let Some(other) = others.find(|one| Some(one.number) == card.window) {
                other.desk.refresh_for_another(card.number, now);
            }
        }
        let picture = |card: &Card| {
            let mut others = before.iter().chain(after.iter());
            let other = others.find(|one| Some(one.number) == card.window)?;
            let mut picture = other.desk.pictured(card.number, now)?;
            picture.name = format!("{}, window {}", picture.name, other.number);
            Some((*card, picture))
        };
        let pictures: Vec<_> = watched.iter().filter_map(picture).collect();
        own.desk.turn_among(&pictures, now);
    }

    /// Tells each window which terminals the others have, in the order in which the windows opened.
    fn tell_neighbours(&mut self) {
        let mut all: Vec<Card> = Vec::new();
        for age in &self.ages {
            let numbers = self.desk(*age).map_or_else(Vec::new, Desk::all_terminals);
            all.extend(numbers.into_iter().map(|number| Card {
                window: Some(*age),
                number,
            }));
        }
        for one in &mut self.order {
            let others = all.iter().filter(|card| card.window != Some(one.number));
            one.desk.know(others.copied().collect());
        }
    }

    /// Tells each window which of its terminals the preview of another one draws, and that one whether anything new came.
    fn tell_news(&mut self) {
        let of = |one: &Window| (one.number, one.desk.watches());
        let watching: Vec<_> = self.order.iter().map(of).collect();
        let mut fresh = Vec::new();
        for one in &mut self.order {
            let all = watching.iter().flat_map(|(_, cards)| cards);
            let own = all.filter(|card| card.window == Some(one.number));
            let own: Vec<Number> = own.map(|card| card.number).collect();
            one.desk.show_to_another(&own);
            if one.desk.take_news() {
                fresh.push(one.number);
            }
        }
        for (number, cards) in watching {
            let is_new = |card: &Card| card.window.is_some_and(|window| fresh.contains(&window));
            if cards.iter().any(is_new)
                && let Some(desk) = self.desk_mut(number)
            {
                desk.spoiled();
            }
        }
    }

    /// Does what concerns more than one window; the rest is left to the app.
    fn carry_out(
        &mut self,
        number: WindowNumber,
        order: Order,
        left: &mut Vec<(WindowNumber, Order)>,
        now: Instant,
    ) {
        match order {
            Order::NewWindow => self.open(number, left, now),
            Order::NextWindow => {
                // The one that was in front the longest time ago, so that all of them come in turn.
                if let Some(last) = self.order.last().map(|one| one.number)
                    && last != number
                {
                    self.bring(last);
                    left.push((last, Order::Front));
                }
            }
            Order::Through(click) => {
                if let Some((window, terminal)) = self.behind(number, click.at, click.with_cmd, now)
                {
                    if let Some(desk) = self.desk_mut(window) {
                        desk.select(terminal);
                    }
                    self.bring(window);
                    left.push((window, Order::Front));
                }
            }
            Order::Take { window, terminal } => {
                if let Some(desk) = self.desk_mut(window) {
                    desk.taken(terminal);
                    self.bring(window);
                    left.push((window, Order::Front));
                }
            }
            Order::Quit if self.order.iter().any(|one| one.desk.worth_asking()) => {
                if let Some(desk) = self.desk_mut(number) {
                    desk.ask_about_all(now);
                }
            }
            Order::Quit => self.close_all(false, now),
            Order::CloseAll(save) => self.close_all(save, now),
            Order::Exit => {
                info!(number, "window closed");
                self.order.retain(|one| one.number != number);
                self.ages.retain(|other| *other != number);
                self.tell_places();
                left.push((number, Order::Exit));
            }
            Order::Open(_)
            | Order::Blur(_)
            | Order::Shadow(_)
            | Order::FullScreen
            | Order::Hide
            | Order::Drag
            | Order::Grab(_)
            | Order::LetGo
            | Order::Point(_)
            | Order::Attention
            | Order::Front => left.push((number, order)),
        }
    }

    /// Opens another window, as `new_look` says: like the start, or with the next colour and monster.
    fn open(&mut self, from: WindowNumber, left: &mut Vec<(WindowNumber, Order)>, now: Instant) {
        let free = (1..).find(|number| !self.ages.contains(number));
        let count = self.order.len();
        let (Some(desk), Some(number)) = (self.desk_mut(from), free) else {
            return;
        };
        let config = desk.config();
        if count >= config.windows_max {
            desk.say(format!("{count} windows are the most"), now);
            return;
        }
        let (colours, monsters) = (&config.stack_colours, &config.stack_monsters);
        // The first window has the start theme, so the second one has the first of the lists.
        let place = number
            .checked_sub(2)
            .filter(|_| config.new_look == NewLook::Next);
        let theme = place.and_then(|place| {
            let colour = colours.iter().cycle().nth(place)?;
            Some(Theme {
                letters: *colour,
                monster: *monsters.iter().cycle().nth(place)?,
            })
        });
        let mut desk = desk.another(theme, now);
        if let Some(fonts) = &self.fonts {
            desk.take_fonts(fonts.another(), now);
        }
        info!(number, "new window");
        left.extend(desk.take_orders().into_iter().map(|order| (number, order)));
        self.order.insert(0, window(number, desk));
        self.ages.push(number);
        self.tell_places();
    }

    /// Tells each window whether it is the oldest one, and its number when there are others.
    fn tell_places(&mut self) {
        let first = self.ages.first().copied();
        let several = self.order.len() > 1;
        for one in &mut self.order {
            one.desk.set_first(Some(one.number) == first);
            one.desk.name(several.then_some(one.number));
        }
    }

    fn close_all(&mut self, save: bool, now: Instant) {
        for one in &mut self.order {
            one.desk.close_all(save, now);
        }
    }

    /// When the windows want their next turn, if nothing happens before.
    #[must_use]
    pub fn next(&self, now: Instant) -> Option<Instant> {
        let wants = self.order.iter().map(|one| one.desk.next(now));
        wants.fold(None, sooner)
    }

    /// Ends every window here and now, for when the Mac ends Draken. They wait for their programs at the same time.
    pub fn finish(&mut self) {
        let now = Instant::now();
        for one in &mut self.order {
            one.desk.quit(now);
        }
        for one in &mut self.order {
            one.desk.finish();
        }
    }
}

const fn window(number: WindowNumber, desk: Desk) -> Window {
    Window {
        number,
        desk,
        place: [0.0, 0.0],
    }
}
