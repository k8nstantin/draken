//! The mouse: selecting, the bars of the splits, and what a button holds.

use std::time::Instant;

use super::{Desk, Order};
use crate::arrows::Way;
use crate::cluster::Cluster;
use crate::grab::Near;
use crate::keys::Mods;
use crate::layout::holds;
use crate::lights::{self, Light};
use crate::mouse::{self, Act, Asked, Button, Event};
use crate::outside::{Grain, Scroll, Select, Spot};
use crate::stack::Number;
use crate::terminal::Terminal;
use crate::theme::Colour;

/// What a button that is down is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) enum Holding {
    /// None is down.
    #[default]
    Nothing,
    /// It selects.
    Selecting,
    /// It was reported to the program, as this button.
    Reported(Button),
    /// It went down on this cell of a terminal, whose program does not know of it yet.
    Withheld(Number, Spot),
    /// It moves or resizes the window.
    Grabbed,
    /// It pulls the bar of the selected terminal, held so many pixels below its top.
    Bar(f32),
}

/// What the mouse points at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Target {
    /// One of the three buttons in the bar of the main terminal.
    Light(Light),
    /// The bar at the top of a terminal.
    Head(Number),
    /// The bar of the selected terminal, lit for this one that calls from elsewhere.
    Caller(Number),
    /// The count in the bar of a terminal, which opens the drum.
    Count(Number),
    /// The bar of a terminal that is scrolled back.
    Bar(Number),
    /// A cell of a terminal.
    Cell(Number, Spot),
    /// Nothing: no terminal stands there.
    Nothing,
}

/// What the mouse did last.
#[derive(Debug, Default)]
pub(super) struct Pointer {
    pub(super) at: [f32; 2],
    pub(super) holding: Holding,
    /// When the window is grabbed, if the mouse rests until then.
    pub(super) rests: Option<Instant>,
    /// Whether the window fills the screen, where it cannot be grabbed.
    pub(super) filling: bool,
    /// The side or the line that is lit, because the mouse is there.
    pub(super) near: Option<Near>,
    /// The arrows the window was told to show.
    pub(super) shown: Option<(Way, Colour)>,
    /// Whether the left button went down with Control held: then it is the right one until it comes up.
    turned: bool,
    /// Where the button went down last on a cell.
    pub(super) pressed: [f32; 2],
    /// The last press on a cell, and how many came before it on the same one.
    pub(super) click: Option<(Instant, Spot, usize)>,
    /// The part of a row the wheel has turned so far.
    pub(super) wheel: f32,
    /// The way the wheel turned when it began to dissolve.
    pub(super) way: f32,
    /// Since when the wheel turns without being heard, after a dissolve was let go.
    pub(super) ignored: Option<Instant>,
}

impl Desk {
    pub(super) fn target(&self) -> Target {
        let point = self.flat();
        let number = self.at_point(point);
        let Some((number, room)) = number.and_then(|number| Some((number, self.room(number)?)))
        else {
            return Target::Nothing;
        };
        // Beside a bar its edge belongs to it.
        let head = self.layout.head(room.place);
        if point[1] >= head[1] + head[3] {
            return self.in_room(number, point);
        }
        let light = lights::at(head, self.layout.scale, point);
        match light.filter(|_| self.has_lights(number)) {
            Some(light) => Target::Light(light),
            None if self.is_on_count(number, head, point) => Target::Count(number),
            None => {
                let caller = self.caller().filter(|_| self.current() == Some(number));
                caller.map_or(Target::Head(number), Target::Caller)
            }
        }
    }

    /// Whether the three buttons stand in the bar of a terminal: in that of the main one, and not on a full screen.
    pub(super) fn has_lights(&self, number: Number) -> bool {
        !self.pointer.filling && self.cluster().and_then(Cluster::root) == Some(number)
    }

    fn is_on_count(&self, number: Number, head: [f32; 4], point: [f32; 2]) -> bool {
        self.count(number).is_some_and(|count| {
            let letters = count.chars().count();
            holds(self.layout.at_end(head, letters, self.own.cell[0]), point)
        })
    }

    /// What of a terminal is at a place: its bar, or a cell.
    fn in_room(&self, number: Number, place: [f32; 2]) -> Target {
        let is_back = |one: &Terminal| one.screen.scrolled_back > 0;
        let has_bar = self.terminals.get(&number).is_some_and(is_back);
        let room = self.room(number).filter(|_| has_bar);
        if room.is_some_and(|room| self.layout.on_bar(&room, place[0])) {
            return Target::Bar(number);
        }
        self.cell_of(number, place)
    }

    /// The cell of one terminal that is nearest to a place.
    fn cell_of(&self, number: Number, place: [f32; 2]) -> Target {
        self.room(number).map_or(Target::Nothing, |room| {
            Target::Cell(number, room.spot(place))
        })
    }

    /// The terminal under the mouse; none where none stands.
    pub(super) fn pointed(&self) -> Option<Number> {
        match self.target() {
            Target::Cell(number, _)
            | Target::Bar(number)
            | Target::Head(number)
            | Target::Count(number) => Some(number),
            Target::Light(_) => self.stack.front(),
            Target::Caller(_) => self.current(),
            Target::Nothing => None,
        }
    }

    /// The mouse is at another place, in pixels.
    pub fn mouse_moved(&mut self, at: [f32; 2], mods: Mods, now: Instant) {
        self.pointer.at = at;
        if self.over.drum.is_some() {
            return;
        }
        if self.is_kept(now) || self.moved_on_edge() || self.moved_on_sheet(self.flat(), now) {
            return;
        }
        let Some(front) = self.current() else {
            return;
        };
        let held = self.pointer.holding;
        if let Holding::Bar(grip) = held {
            self.pull_bar(front, self.flat()[1] - grip);
            return;
        }
        // Whatever a button holds stays in the terminal it began in.
        let target = if held == Holding::Nothing {
            self.target()
        } else {
            self.cell_of(front, self.flat())
        };
        let Target::Cell(number, spot) = target else {
            return;
        };
        let button = match held {
            Holding::Selecting => {
                self.mark_text(Select::To(spot));
                self.scroll_past_edge();
                return;
            }
            Holding::Reported(button) => button,
            Holding::Nothing | Holding::Bar(_) | Holding::Withheld(..) | Holding::Grabbed => {
                Button::None
            }
        };
        if number == front {
            self.report(front, (button, Act::Drag), spot, mods, now);
        }
    }

    /// A selection that is pulled above or below the letters scrolls.
    fn scroll_past_edge(&mut self) {
        let Some(room) = self.current().and_then(|front| self.room(front)) else {
            return;
        };
        let y = self.flat()[1];
        let lines = if y < room.grid.origin[1] {
            1
        } else if y > room.end() {
            -1
        } else {
            return;
        };
        if let Some(shell) = self.front_mut().and_then(Terminal::shell) {
            shell.scroll(Scroll::Lines(lines));
        }
    }

    /// The button this one stands for.
    fn turned(&self, button: Button) -> Button {
        if self.pointer.turned && button == Button::Left {
            Button::Right
        } else {
            button
        }
    }

    /// A button of the mouse went down.
    pub fn mouse_pressed(&mut self, button: Button, mods: Mods, now: Instant) {
        if self.pointer.holding == Holding::Grabbed {
            if button != Button::Left {
                return;
            }
            // Its button came up without a word.
            self.let_go_of_window();
        }
        self.stop_resting(now);
        if self.over.drum.is_some() {
            // Beside the pictures, as they stand in a window of their own.
            self.close_drum(now);
            return;
        }
        self.pointer.turned = button == Button::Left && mods.has(Mods::CTRL);
        let button = self.turned(button);
        if self.wake_from_rain(now)
            || self.pressed_on_edge(button, mods)
            || self.pressed_on_sheet(button, self.flat(), now)
        {
            return;
        }
        if button == Button::Right {
            self.press_right(mods, now);
            return;
        }
        if self.bring_back(self.flat()) {
            return;
        }
        match self.target() {
            Target::Light(light) if button == Button::Left => self.press_light(light, now),
            Target::Count(number) => self.turn_by_click(number, now),
            Target::Caller(number) if button == Button::Left => self.select(number),
            Target::Head(number) => {
                self.select(number);
                self.orders.push(Order::Drag);
            }
            Target::Bar(number) => {
                self.select(number);
                if button == Button::Left {
                    self.take_bar(number);
                }
            }
            Target::Cell(number, spot) => self.press_cell(number, spot, (button, mods), now),
            Target::Light(_) | Target::Caller(_) | Target::Nothing => {}
        }
    }

    fn press_light(&mut self, light: Light, now: Instant) {
        match light {
            Light::Close => self.close_front(now),
            Light::PutAway => self.put_away(now),
            Light::Fill => self.orders.push(Order::FullScreen),
        }
    }

    /// A press on a cell selects its terminal. What more it means may show only when the mouse moves, or rests.
    fn press_cell(
        &mut self,
        number: Number,
        spot: Spot,
        (button, mods): (Button, Mods),
        now: Instant,
    ) {
        self.select(number);
        self.pointer.pressed = self.pointer.at;
        let rests = self.may_grab(button, mods, now);
        let modes = self.terminals.get(&number).map(Terminal::modes);
        if rests.is_some() && modes.is_some_and(|modes| modes.mouse != Asked::Nothing) {
            self.pointer.holding = Holding::Withheld(number, spot);
            self.pointer.rests = rests;
            return;
        }
        // With Cmd a click is not the program's: it goes through the glass.
        let own = button == Button::Left && mods.has(Mods::CMD);
        if !own && self.report(number, (button, Act::Press), spot, mods, now) {
            self.pointer.holding = Holding::Reported(button);
        } else if button == Button::Left {
            let is_first = self.press_on(spot, now) == Grain::Letters;
            self.pointer.rests = rests.filter(|_| is_first);
        }
    }

    /// The right button opens the menu at the mouse, of the terminal there. With Shift held
    /// a program that asked for the mouse gets it.
    fn press_right(&mut self, mods: Mods, now: Instant) {
        let target = self.target();
        let Some(number) = self.pointed() else {
            return;
        };
        if let Target::Cell(_, spot) = target
            && mods.has(Mods::SHIFT)
            && self.report(number, (Button::Right, Act::Press), spot, mods, now)
        {
            self.select(number);
            self.pointer.holding = Holding::Reported(Button::Right);
        } else {
            self.open_menu(number, self.flat());
        }
    }

    /// A press that selects: once for letters, twice for words, three times for rows. Answers which of them.
    fn press_on(&mut self, spot: Spot, now: Instant) -> Grain {
        let quick = self.config.double_click_ms;
        let before = self.pointer.click.filter(|(at, last, _)| {
            now.saturating_duration_since(*at) < quick
                && (last.column, last.row) == (spot.column, spot.row)
        });
        let count = before.map_or(0, |(_, _, count)| (count + 1) % 3);
        self.pointer.click = Some((now, spot, count));
        self.pointer.holding = Holding::Selecting;
        let grain = match count {
            0 => Grain::Letters,
            1 => Grain::Words,
            _ => Grain::Rows,
        };
        self.mark_text(Select::From(spot, grain));
        grain
    }

    /// Changes which text of the selected terminal is marked.
    pub(super) fn mark_text(&mut self, change: Select) {
        if let Some(shell) = self.front_mut().and_then(Terminal::shell) {
            shell.select(change);
            self.front_is_stale();
        }
    }

    /// A button of the mouse came up.
    pub fn mouse_released(&mut self, button: Button, mods: Mods, now: Instant) {
        let button = self.turned(button);
        if button == Button::Left {
            self.let_go_of_slider();
            if self.pointer.holding == Holding::Grabbed {
                self.let_go_of_window();
                return;
            }
            self.stop_resting(now);
        }
        // Only the button that holds something lets go of it.
        let held = if let Holding::Reported(held) = self.pointer.holding {
            held
        } else {
            Button::Left
        };
        if button != held {
            return;
        }
        let holding = std::mem::take(&mut self.pointer.holding);
        self.look_at_edge();
        if holding == Holding::Selecting && !self.covered() {
            self.clicked(self.pointer.pressed, mods, now);
        }
        let front = self
            .current()
            .filter(|_| matches!(holding, Holding::Reported(_)));
        let target = front.map(|front| self.cell_of(front, self.flat()));
        if let Some(Target::Cell(number, spot)) = target {
            self.report(number, (button, Act::Release), spot, mods, now);
        }
    }

    /// Reports what the mouse did in a terminal to its program, if that asked for it. With Shift the mouse stays the
    /// operator's, but for the right button: that comes here only when Shift gave it to the program, which hears neither
    /// of Shift nor of the Control that made it out of the left one.
    pub(super) fn report(
        &mut self,
        number: Number,
        (button, act): (Button, Act),
        spot: Spot,
        mods: Mods,
        now: Instant,
    ) -> bool {
        let mods = if button == Button::Right {
            mods.without(Mods::SHIFT.with(Mods::CTRL))
        } else {
            mods
        };
        let terminal = self.terminals.get(&number);
        let Some(terminal) = terminal.filter(|_| !mods.has(Mods::SHIFT)) else {
            return false;
        };
        let modes = terminal.modes();
        let event = Event {
            button,
            act,
            column: spot.column,
            row: spot.row,
            mods,
        };
        let Some(bytes) = mouse::bytes(event, modes.mouse, modes.mouse_writing) else {
            return modes.mouse != Asked::Nothing;
        };
        self.send_to(number, bytes, now);
        true
    }
}
