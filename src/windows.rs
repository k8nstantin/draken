//! All windows of Draken: which there are, their order, and what goes from one to another. It knows no window of the Mac:
//! the app tells it what happens in which one, and carries out the orders.

use std::time::Instant;

use tracing::info;

use crate::config::{NAME, NewLook};
use crate::desk::{Cargo, Comes, Desk, Order, Showing, Stood, Ways};
use crate::layout::Layout;
use crate::look::Theme;
use crate::pace::{Seen, sooner};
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
    /// The terminals that stand in the pictures of another window.
    lends: Vec<Number>,
}

/// So many rounds of orders are carried out in one turn. constant: a trade takes two, and one more never hurts.
const ROUNDS: usize = 3;

impl Windows {
    /// The first window. It is ordered as soon as the settings are known.
    #[must_use]
    pub fn new(ways: Ways, now: Instant) -> Self {
        let desk = Desk::new(ways, now);
        Self {
            order: vec![window(1, desk)],
            ages: vec![1],
            fonts: None,
            lends: Vec::new(),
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
            window.desk.moved(place);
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
        }
        let mut left = Vec::new();
        // What one window orders may let another one order something: a trade gives both a new frame.
        for _ in 0..ROUNDS {
            for number in self.order() {
                let orders = self.desk_mut(number).map(Desk::take_orders);
                for order in orders.into_iter().flatten() {
                    self.carry_out(number, order, &mut left, now);
                }
            }
            self.tell_of_each_other();
        }
        left
    }

    /// The turn of one window. It looks at the terminals of the others while that lasts.
    fn turn_one(&mut self, number: WindowNumber, now: Instant) {
        let Some(at) = self.order.iter().position(|one| one.number == number) else {
            return;
        };
        let mut own = self.order.remove(at);
        let others: Vec<&Desk> = self.order.iter().map(|one| &one.desk).collect();
        own.desk.turn_among(&others, now);
        let (borrowed, is_awaited) = own.desk.borrows(&others, now);
        let shared = own.desk.take_shared();
        for one in &mut self.order {
            if let Some(shared) = &shared {
                one.desk.follow(shared, now);
            }
        }
        if own.desk.drum().is_some() || !self.lends.is_empty() {
            for one in &mut self.order {
                one.desk.lend((&borrowed, is_awaited), now);
                if one.desk.take_news() {
                    own.desk.has_news();
                }
            }
            self.lends = borrowed;
        }
        self.order.insert(at, own);
    }

    /// Tells each window which terminals the others have, and whether it has the lowest one: then what its keys change is
    /// remembered. As long as there is no terminal that is the oldest window.
    fn tell_of_each_other(&mut self) {
        let lowest = |one: &Window| Some((one.desk.roots().min()?, one.number));
        let first = self.order.iter().filter_map(lowest).min();
        let first = first
            .map(|(_, number)| number)
            .or_else(|| self.ages.first().copied());
        let all: Vec<(WindowNumber, Vec<Number>)> = self
            .order
            .iter()
            .map(|one| (one.number, one.desk.roots().collect()))
            .collect();
        for one in &mut self.order {
            let others = all.iter().filter(|(number, _)| *number != one.number);
            let elsewhere = others.flat_map(|(_, roots)| roots.iter().copied());
            one.desk.know_of(elsewhere.collect());
            one.desk.set_first(Some(one.number) == first);
        }
    }

    /// Brings a main terminal to a window from the one that has it. When that shows it, the two trade places: it gets the
    /// one that this window showed.
    fn fetch(&mut self, to: WindowNumber, root: Number, now: Instant) {
        let from = self.order.iter().find(|one| one.desk.has(root));
        let Some((from, is_shown)) =
            from.map(|one| (one.number, one.desk.shows_root() == Some(root)))
        else {
            return;
        };
        let Some(coming) = self.hand_over(from, root) else {
            self.say(to, "It starts or closes just now: try again", now);
            return;
        };
        if is_shown {
            let shown = self.desk(to).and_then(Desk::shows_root);
            let Some(going) = shown.and_then(|shown| self.hand_over(to, shown)) else {
                self.receive(from, coming, Comes::InFront);
                self.say(to, "The one here starts or closes just now: try again", now);
                return;
            };
            self.receive(from, going, Comes::InFront);
        }
        info!(
            from,
            to, root, is_shown, "a terminal comes to another window"
        );
        self.receive(to, coming, Comes::InFront);
    }

    /// Shows a main terminal that was taken from the called drum, and hides no other: one that is displayed comes to
    /// the front, a hidden one gets a window of its own where it stood.
    fn show(
        &mut self,
        number: WindowNumber,
        root: Number,
        left: &mut Vec<(WindowNumber, Order)>,
        now: Instant,
    ) {
        let shows = |one: &&Window| one.desk.shows_root() == Some(root);
        if let Some(window) = self.order.iter().find(shows).map(|one| one.number) {
            self.bring(window);
            left.push((window, Order::Front));
        } else {
            let keeps = self.order.iter().find(|one| one.desk.has(root));
            let stood = keeps.and_then(|one| one.desk.stood(root));
            self.show_beside(number, (root, stood), left, now);
        }
    }

    /// Shows a hidden main terminal in a window of its own: where it stood, when that is given, else beside this one.
    fn show_beside(
        &mut self,
        number: WindowNumber,
        (root, stood): (Number, Option<Stood>),
        left: &mut Vec<(WindowNumber, Order)>,
        now: Instant,
    ) {
        let from = self.order.iter().find(|one| one.desk.has(root));
        let Some((from, is_shown)) =
            from.map(|one| (one.number, one.desk.shows_root() == Some(root)))
        else {
            return;
        };
        let shown = self.desk(from).filter(|_| is_shown);
        if let Some(place) = shown.map(|desk| desk.place_in_words(root)) {
            self.say(number, &format!("It is displayed already, on {place}"), now);
            return;
        }
        let Some(cargo) = self.hand_over(from, root) else {
            self.say(number, "It starts or closes just now: try again", now);
            return;
        };
        let Some((new, mut desk)) = self.another(number, now) else {
            self.receive(from, cargo, Comes::Hidden);
            return;
        };
        desk.receive_at(cargo, Comes::InFront, stood);
        self.add(new, desk, left);
    }

    /// Hides what a window shows. Another window keeps all its terminals, and this one goes; the last one stays, empty.
    fn put_away(&mut self, number: WindowNumber, now: Instant) {
        let other = self.order.iter().find(|one| one.number != number);
        let Some(other) = other.map(|one| one.number) else {
            if let Some(desk) = self.desk_mut(number) {
                desk.go_away(now);
            }
            return;
        };
        let roots: Vec<Number> = self
            .desk(number)
            .map_or_else(Vec::new, |desk| desk.order().to_vec());
        for root in roots {
            if let Some(cargo) = self.hand_over(number, root) {
                self.receive(other, cargo, Comes::Hidden);
            }
        }
        let is_empty = self
            .desk(number)
            .is_some_and(|desk| desk.order().is_empty());
        if is_empty {
            if let Some(desk) = self.desk_mut(number) {
                desk.quit(now);
            }
        } else {
            self.say(number, "One starts or closes just now: try again", now);
        }
    }

    fn hand_over(&mut self, number: WindowNumber, root: Number) -> Option<Cargo> {
        self.desk_mut(number)?.hand_over(root)
    }

    fn receive(&mut self, number: WindowNumber, cargo: Cargo, comes: Comes) {
        if let Some(desk) = self.desk_mut(number) {
            desk.receive(cargo, comes);
        }
    }

    fn say(&mut self, number: WindowNumber, text: &str, now: Instant) {
        if let Some(desk) = self.desk_mut(number) {
            desk.say(text, now);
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
            Order::NewWindow => {
                if let Some((new, desk)) = self.another(number, now) {
                    self.add(new, desk, left);
                }
            }
            Order::Fetch(root) => self.fetch(number, root, now),
            Order::Beside(root) => self.show_beside(number, (root, None), left, now),
            Order::Show(root) => self.show(number, root, left, now),
            Order::PutAway => self.put_away(number, now),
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
                self.tell_of_each_other();
                left.push((number, Order::Exit));
            }
            Order::Open(_)
            | Order::Blur(_)
            | Order::Shadow(_)
            | Order::Frame(_)
            | Order::Over(_)
            | Order::Away
            | Order::FullScreen
            | Order::Hide
            | Order::Drag
            | Order::Grab(..)
            | Order::LetGo
            | Order::Point(_)
            | Order::Attention
            | Order::Front => left.push((number, order)),
        }
    }

    /// What is in another window, as `new_look` says: like the start, or with the next colour and monster. None, and said
    /// so, when there are as many as there may be.
    fn another(&mut self, from: WindowNumber, now: Instant) -> Option<(WindowNumber, Desk)> {
        let number = (1..).find(|number| !self.ages.contains(number))?;
        let count = self.order.len();
        let desk = self.desk_mut(from)?;
        let config = desk.config();
        if count >= config.windows_max {
            desk.say(format!("{count} windows are the most"), now);
            return None;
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
        Some((number, desk))
    }

    /// Adds a window in front of all others.
    fn add(&mut self, number: WindowNumber, mut desk: Desk, left: &mut Vec<(WindowNumber, Order)>) {
        info!(number, "new window");
        left.extend(desk.take_orders().into_iter().map(|order| (number, order)));
        self.order.insert(0, window(number, desk));
        self.ages.push(number);
        self.tell_of_each_other();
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
