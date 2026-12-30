//! The drum on the desk: what opens it, the wheel, the keys and the clicks while it is open, and what is taken in the end.
//! While it is open no key and no wheel reaches a program.

use std::time::Instant;

use super::called::Pressed;
use super::pointer::Holding;
use super::wheel::REST;
use super::{Desk, Order};
use crate::cluster::{At, Cluster, Place};
use crate::commands::{Command, command};
use crate::keys::{Key, Mods, Press};
use crate::mouse::Button;
use crate::settings::short;
use crate::stack::Number;
use crate::turn::{Drum, Hold, STEP, Shows, Stage, Through, Zoom, called_ring};

/// The drum while it is open.
pub(super) struct Open {
    pub(super) drum: Drum,
    /// Where its middle is wanted on the screen, in points. It stays there while it turns.
    pub(super) middle: [f32; 2],
    /// Whether Cmd was let go since the last turn of the desk.
    let_go: bool,
    /// How many small screens had no text in the last frame.
    pub(super) empty: usize,
    /// The mouse, while its button is down on a picture of the called drum.
    pub(super) pressed: Option<Pressed>,
    /// Whether it spins to the card of the phone once it has flown in.
    pub(super) to_phone: bool,
    /// Whether it has asked for a code: that goes when this drum closes.
    pub(super) asked: bool,
    /// When it closes by itself: a while after the phone has come.
    pub(super) closes: Option<Instant>,
}

impl Open {
    /// A drum that has just opened, with its middle there.
    pub(super) const fn new(drum: Drum, middle: [f32; 2]) -> Self {
        Self {
            drum,
            middle,
            let_go: false,
            empty: 0,
            pressed: None,
            to_phone: false,
            asked: false,
            closes: None,
        }
    }
}

impl Desk {
    /// The drum, while it is open.
    #[must_use]
    pub fn drum(&self) -> Option<&Drum> {
        self.over.drum.as_ref().map(|open| &open.drum)
    }

    /// All that a drum of the terminals goes through, as it is now.
    pub(super) fn ring(&self, through: Through) -> Vec<Shows> {
        let numbers = match through {
            Through::Terminals => self.all_in_order(),
            Through::Place(at) => {
                let place = self.cluster().and_then(|one| one.place(at));
                place.map_or_else(Vec::new, |place| place.ring().to_vec())
            }
        };
        numbers.into_iter().map(Shows::Terminal).collect()
    }

    /// All that the called drum goes through, as it is now: the front, every terminal of the list after it, and
    /// outlines for the places that are left.
    pub(super) fn ring_with_front(&self) -> Vec<Shows> {
        called_ring(
            &self.all_in_order(),
            self.phone.has_card().then_some(Shows::Phone),
        )
    }

    /// Opens the drum at a place of the cluster in front, and turns it by so many: with all terminals at the main place,
    /// else with all that run at that place.
    fn open_drum(&mut self, through: Through, how: (Hold, i32), now: Instant) {
        self.close_menu();
        if !self.covered() && self.pointer.holding == Holding::Nothing {
            self.start_drum(through, how, now);
        }
    }

    fn start_drum(&mut self, through: Through, (hold, by): (Hold, i32), now: Instant) {
        let on = match through {
            Through::Terminals => self.stack.front(),
            Through::Place(at) => self
                .cluster()
                .and_then(|one| one.place(at))
                .and_then(Place::number),
        };
        let ring = self.ring(through);
        let on = on.map(Shows::Terminal);
        let Some(mut drum) = on.and_then(|on| Drum::open((through, ring), on, hold, now)) else {
            let nothing = match through {
                Through::Terminals => "This is the only terminal: Cmd T makes another one",
                Through::Place(_) => "Nothing runs behind this split: Cmd B adds a virtual one",
            };
            self.say(nothing, now);
            return;
        };
        drum.step(by, now);
        self.mouse_left();
        self.over.changed = true;
        let open = Open::new(drum, self.middle_of(through));
        self.over.open(open);
    }

    /// Where the middle of the drum is wanted: at the place it goes through, and with terminals halfway down the screen.
    /// While nothing is shown it is the middle of the screen.
    fn middle_of(&self, through: Through) -> [f32; 2] {
        let [left, top, wide, high] = self.screen();
        if self.is_away() {
            return self.middle_of_screen();
        }
        let at = match through {
            Through::Terminals => At::ROOT,
            Through::Place(at) => at,
        };
        let of_window = self.layout.window.map(|side| side / 2.0);
        let [x, y] = if self.filled {
            of_window
        } else {
            let [x, y, w, h] = self.place_at(at);
            [x + w / 2.0, y + h / 2.0]
        };
        let [x, y] = self.on_screen([x, y]);
        match through {
            Through::Terminals => [x.clamp(left, left + wide), top + high / 2.0],
            Through::Place(_) => [x, y],
        }
    }

    /// The drum by key at the selected place.
    pub(super) fn turn_place(&mut self, now: Instant) {
        if let Some(at) = self.cluster().map(Cluster::selected_at) {
            self.open_drum(through(at), (Hold::Held, 1), now);
        }
    }

    /// The drum with all terminals by key, from any split.
    pub(super) fn turn_terminals(&mut self, now: Instant) {
        self.open_drum(Through::Terminals, (Hold::Held, 1), now);
    }

    /// The drum by a click on the count of a terminal. Nothing holds it open.
    pub(super) fn turn_by_click(&mut self, number: Number, now: Instant) {
        if let Some(at) = self.at_of(number) {
            self.open_drum(through(at), (Hold::Free, 1), now);
        }
    }

    /// Where a terminal of the cluster in front stands.
    fn at_of(&self, number: Number) -> Option<At> {
        Some(self.cluster()?.place_of(number)?.at)
    }

    /// The wheel turned with Cmd alone over a terminal: the drum of its place opens, one step further. Answers whether
    /// it was for that.
    pub(super) fn wheel_opens_drum(&mut self, pixels: f32, mods: Mods, now: Instant) -> bool {
        if mods != Mods::CMD {
            return false;
        }
        let at = self.pointed().and_then(|number| self.at_of(number));
        if let Some(at) = at {
            let by = if pixels > 0.0 { -1 } else { 1 };
            self.open_drum(through(at), (Hold::Held, by), now);
        }
        true
    }

    /// The wheel turned. Answers whether the drum took it, or has just closed: a wheel goes on turning by itself for a
    /// while, and the text would run away under the mouse.
    pub(super) fn wheel_on_drum(&mut self, pixels: f32, mods: Mods, now: Instant) -> bool {
        self.take_let_go(now);
        let points = pixels / self.layout.scale;
        if let Some(open) = &mut self.over.drum {
            self.last_input = now;
            self.over.changed = true;
            // The rest of the push that ended a spin does not turn the drum away from where that led to.
            let is_spent = self.over.spent.is_some_and(|since| is_one_push(since, now));
            if open.drum.end_spin(now) || is_spent {
                self.over.spent = Some(now);
                return true;
            }
            if mods.has(Mods::CMD) {
                open.drum.hold(Hold::Held);
            }
            open.drum.turn(points, now);
            return true;
        }
        let spent = self.over.spent.take();
        self.over.spent = spent.filter(|since| is_one_push(*since, now)).map(|_| now);
        self.over.spent.is_some()
    }

    /// How far the wheel turns by one line, in pixels: a row under the mouse, and one picture of the drum.
    #[must_use]
    pub fn wheel_line(&self, mods: Mods) -> f32 {
        if self.over.drum.is_some() || mods == Mods::CMD {
            STEP * self.layout.scale
        } else {
            self.row_height()
        }
    }

    /// A key was pressed. Answers whether the drum took it: while it is open it takes all of them.
    pub(super) fn key_on_drum(&mut self, press: &Press, now: Instant) -> bool {
        self.take_let_go(now);
        let Some(open) = &mut self.over.drum else {
            return false;
        };
        self.last_input = now;
        let command = command(press);
        if open.drum.end_spin(now) && command.is_none() {
            self.over.changed = true;
            return true;
        }
        if press.mods.has(Mods::CMD) {
            open.drum.hold(Hold::Held);
        }
        let is_j = matches!(press.key, Key::Char('j' | 'J'));
        if press.key == Key::Down || is_j {
            open.drum.step(1, now);
        } else if press.key == Key::Up {
            open.drum.step(-1, now);
        } else if press.key == Key::Return {
            self.take_chosen(now);
        } else if press.key == Key::Escape {
            self.close_drum(now);
        } else if let Some(command) = command {
            self.command_on_drum(command, now);
        }
        self.over.changed = true;
        true
    }

    /// What a command does while a drum is open, by its key or by its line of the menu: a new tab comes where the
    /// drum is, the one in the middle gets a window of its own, the settings panel opens over the drum, and the keys
    /// of the size and of the transparency change the drum itself.
    pub(super) fn command_on_drum(&mut self, command: Command, now: Instant) {
        if command == Command::NewWindow {
            self.new_window_on_drum(now);
        } else if command == Command::NewTerminal {
            self.open_after_away(now);
        } else if command == Command::Settings {
            self.flip_panel();
        } else if is_for_all(command) {
            self.command(command, now);
        } else if command == Command::MakeVirtual {
            self.virtual_in_middle(now);
        } else {
            self.dress_drum(command, now);
        }
        self.over.changed = true;
    }

    /// Cmd Shift M on a drum does what "Make virtual" does on the picture in the middle: on a terminal that one goes
    /// out of sight, and on the front and on an outline nothing.
    fn virtual_in_middle(&mut self, now: Instant) {
        match self.drum().and_then(|drum| drum.chosen()) {
            Some(Shows::Terminal(number)) => self.virtual_on_picture(number, now),
            Some(Shows::Front | Shows::Phone | Shows::Empty(_)) | None => {}
        }
    }

    /// How large the drum is: one size, wherever it comes and whatever it goes through.
    pub(super) fn zoom(&self) -> Zoom {
        Zoom::of(self.config.drum_steps)
    }

    /// While the drum is open, the keys that size the letters size the drum, and those of the transparency make the
    /// drum itself darker or clearer. Both are remembered for every window and for the next start.
    fn dress_drum(&mut self, command: Command, now: Instant) {
        let old = self.zoom();
        let zoom = if command == Command::Larger {
            old.larger()
        } else if command == Command::Smaller {
            old.smaller()
        } else if command == Command::ResetLook {
            Zoom::default()
        } else {
            self.shade_drum(command, now);
            return;
        };
        if zoom != old {
            self.remember("drum_steps", i64::from(zoom.steps()), now);
        }
    }

    /// Cmd [ makes the drum darker and Cmd ] clearer, by a step of the opacity keys; Cmd G makes it solid, and then
    /// brings back the last value that was not.
    fn shade_drum(&mut self, command: Command, now: Instant) {
        let (step, fade) = (self.config.opacity_step, self.config.glass_fade_ms);
        let level = &mut self.over.level;
        if command == Command::FlipBackground {
            level.flip(now, fade);
        } else if command == Command::BackgroundDarker {
            level.step(step, now, fade);
        } else if command == Command::BackgroundClearer {
            level.step(-step, now, fade);
        } else {
            return;
        }
        let solid = short(level.target());
        self.remember("drum_opacity", solid, now);
    }

    /// Whether the drum is on its way: it turns or flies, or gets darker or clearer.
    pub(super) fn drum_moves(&self, now: Instant) -> bool {
        let fades = self.over.level.moves(now, self.config.glass_fade_ms);
        self.drum().is_some_and(|drum| drum.moves(now) || fades)
    }

    /// A button went down at a point of the screen, in pixels: the left one takes a picture there, the right one opens
    /// the menu on it, and beside the pictures the drum closes. What letting go of Cmd takes is not taken first: the
    /// press is where the keys go away from the window.
    pub(super) fn press_on_drum(&mut self, at: [f32; 2], button: Button, now: Instant) {
        let stage = self.stage();
        let Some(open) = &self.over.drum else {
            return;
        };
        if open.drum.is_called() {
            self.press_on_called(at, button, now);
            return;
        }
        let (shows, through) = (open.drum.at(at, &stage, now), open.drum.through());
        match (shows, shows.and_then(Shows::number)) {
            (Some(shows), _) if button == Button::Right => self.open_menu_on_drum(shows, at),
            (Some(_), _) if button != Button::Left => {}
            (_, Some(number)) => {
                self.close_drum(now);
                self.take(through, number, now);
            }
            (_, None) => self.close_drum(now),
        }
    }

    /// The operator let go of Cmd: the one in the middle is taken, in the next turn or before the next key or wheel.
    ///
    /// The Mac says the same when the window loses the keys, and that it lost them only after it. Then
    /// `keys_left_drum` has taken that back before the turn, and nothing is taken.
    pub const fn let_go_of_cmd(&mut self) {
        if let Some(open) = &mut self.over.drum {
            open.let_go = open.drum.is_held();
        }
    }

    /// Another app took the keys: the drum stays open over it. What the Mac said of Cmd with that takes nothing, and a
    /// drum that Cmd held waits for the operator.
    pub(super) const fn keys_left_drum(&mut self) {
        if let Some(open) = &mut self.over.drum {
            open.let_go = false;
            open.drum.leave();
        }
    }

    fn take_let_go(&mut self, now: Instant) {
        if self.over.drum.as_ref().is_some_and(|open| open.let_go) {
            self.take_chosen(now);
        }
    }

    fn take_chosen(&mut self, now: Instant) {
        let Some(open) = &self.over.drum else {
            return;
        };
        let (shows, through) = (open.drum.chosen(), open.drum.through());
        if open.drum.is_called() {
            if let Some(shows) = shows {
                self.take_called(shows, now);
            }
            return;
        }
        self.close_drum(now);
        if let Some(number) = shows.and_then(Shows::number) {
            self.take(through, number, now);
        }
    }

    /// Brings one: a terminal with its cluster as that was left, wherever it is, or a split that is seen at its place from
    /// now on.
    fn take(&mut self, through: Through, number: Number, now: Instant) {
        self.last_input = now;
        match through {
            Through::Terminals => self.take_root(number),
            Through::Place(_) => self.select(number),
        }
    }

    /// Takes the terminal of a picture as a click on that picture does, and closes the drum. Answers whether this
    /// window displays it then.
    pub(super) fn take_picture(&mut self, number: Number, now: Instant) -> bool {
        let Some(open) = &self.over.drum else {
            return false;
        };
        let through = open.drum.through();
        if open.drum.is_called() {
            self.take_called(Shows::Terminal(number), now);
        } else {
            self.close_drum(now);
            self.take(through, number, now);
        }
        !self.is_away() && self.root_of(number) == self.stack.front()
    }

    /// Closes the drum, and changes nothing more.
    pub(super) fn close_drum(&mut self, now: Instant) {
        let asked = self.over.drum.as_ref().is_some_and(|open| open.asked);
        if self.over.shut() {
            self.over.spent = Some(now);
            self.pacing.changed = true;
            self.close_menu_of_drum(None);
            if asked {
                self.leave_phone();
            }
        }
    }

    /// What is due for the drum in a turn: it takes the one in the middle, and what has closed leaves it. It closes when
    /// nothing is left to turn to. A question that opens stands over it.
    pub(super) fn mind_drum(&mut self, now: Instant) {
        self.take_let_go(now);
        let Some(drum) = self.drum() else {
            return;
        };
        if drum.takes_at().is_some_and(|at| at <= now) {
            self.take_chosen(now);
            return;
        }
        let ring = if drum.is_called() {
            self.ring_with_front()
        } else {
            self.ring(drum.through())
        };
        if let Some(open) = &mut self.over.drum
            && !open.drum.go_on_with(&ring, now)
        {
            self.close_drum(now);
        }
        self.mind_card(now);
        self.close_menu_of_drum(self.over.drum.is_some().then_some(&ring));
    }

    /// The room the pictures have, in pixels of the window over the screen.
    pub(super) fn stage(&self) -> Stage {
        let scale = self.layout.scale;
        let [left, top, wide, high] = self.screen();
        let middle = self.over.drum.as_ref();
        let [x, y] = middle.map_or([left, top], |open| open.middle);
        Stage {
            screen: [wide * scale, high * scale],
            zoom: self.zoom(),
            middle: [(x - left) * scale, (y - top) * scale],
        }
    }

    /// Orders the window over the screen, or that it goes, when that is another one than before.
    pub(super) fn order_over(&mut self, wanted: Option<[f32; 4]>) {
        if self.over.ordered != wanted {
            self.over.ordered = wanted;
            self.over.size = None;
            self.orders.push(Order::Over(wanted));
        }
    }
}

/// Whether the wheel has not rested since: what it does then still belongs to the same push.
fn is_one_push(since: Instant, now: Instant) -> bool {
    now.saturating_duration_since(since) < REST
}

/// Whether a command is for all of Draken, and does the same wherever it is ordered.
fn is_for_all(command: Command) -> bool {
    matches!(
        command,
        Command::CloseAll
            | Command::MakeVirtualAll
            | Command::ControlRemotely
            | Command::WirelessOn
            | Command::WirelessOff
            | Command::RemovePhone
    )
}

/// What the drum of a place goes through: at the main one all terminals.
fn through(at: At) -> Through {
    if at == At::ROOT {
        Through::Terminals
    } else {
        Through::Place(at)
    }
}
