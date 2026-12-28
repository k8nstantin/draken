//! What lies over the terminals: the question, the menu and the settings panel, their keys and their clicks.

use std::time::Instant;

use toml::Value;

use super::{Desk, Order};
use crate::cluster::Toward;
use crate::commands::{Command, command};
use crate::config::Config;
use crate::control::typed;
use crate::keys::{Key, Mods, Press};
use crate::lanes::{Job, Ticket};
use crate::menu::{Ground, Offer, Way, Whose, lights_up, menu, question, step};
use crate::mouse::Button;
use crate::pace::Seen;
use crate::panel::{Facts, Panel};
use crate::sheet::{Act, Sheet};
use crate::stack::Number;
use crate::terminal::Terminal;
use crate::turn::Shows;
use crate::units::floor;

/// Stands for the panel where the clipboard is asked for. constant: no shell has it, they are counted from 1.
pub(super) const FIELD: Ticket = 0;

/// Where the menu was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Aim {
    /// On a terminal, which is the selected one.
    Terminal(Number),
    /// On the picture that the drum shows of a terminal.
    Picture(Number),
    /// On no terminal: on the front of the drum, or on an outline.
    Nothing,
}

/// The menu while it is open.
#[derive(Clone, Copy)]
struct Opened {
    /// Where it opened.
    of: Aim,
    /// The point at which it opened.
    at: [f32; 2],
    /// Whether text of that terminal was selected then.
    has_text: bool,
}

/// The open sheets, but for the question, which stands in `asked`.
#[derive(Default)]
pub(super) struct Sheets {
    menu: Option<Opened>,
    panel: Option<Panel>,
    /// What is lit of the question or the menu.
    lit: Option<Act>,
    /// The part of a strip the wheel has turned the panel so far.
    turned: f32,
}

impl Desk {
    /// Whether something lies over the terminals: then they get no key and no click.
    pub(super) fn covered(&self) -> bool {
        !self.asked.is_empty() || self.sheets.menu.is_some() || self.sheets.panel.is_some()
    }

    /// What the sheets stand in: the window, or the screen while a drum is open, whose window they stand on then.
    /// They have the colour of the terminal that the menu is for, of the selected one without a menu, and that of
    /// Draken where there is none.
    fn ground(&self) -> Ground {
        let of = match self.sheets.menu.map(|open| open.of) {
            Some(Aim::Terminal(number) | Aim::Picture(number)) => Some(number),
            Some(Aim::Nothing) => None,
            None => self.current(),
        };
        let of = of.and_then(|number| self.terminals.get(&number));
        let ink = of.map_or(self.config.letters, |one| one.look.letters);
        let (scale, cell) = (self.layout.scale, self.own.cell);
        if let (Some(_), Some([wide, high])) = (&self.over.drum, self.over.size) {
            return Ground {
                inside: [0.0, 0.0, wide, high],
                strip: 0.0,
                scale,
                cell,
                ink,
            };
        }
        Ground {
            inside: self.layout.inside(),
            strip: self.layout.edge + self.layout.strip(),
            scale,
            cell,
            ink,
        }
    }

    /// The parameters with the look of the selected terminal, as the panel shows them.
    fn in_front(&self) -> Config {
        let (mut config, _) = self.settings.config();
        let front = self.current().and_then(|front| self.terminals.get(&front));
        if let Some(front) = front {
            config.letters = front.look.letters;
            config.background = front.look.background;
            config.monster = front.look.monster;
            config.letters_opacity = front.look.letters_level.target();
            config.background_opacity = front.look.background_level.target();
            config.font_size = front.print.points;
        }
        config
    }

    /// Does something with the panel, if it is open, and with what it shows.
    fn with_panel<T>(&mut self, does: impl FnOnce(&mut Panel, &Facts<'_>) -> T) -> Option<T> {
        let (now, start) = (self.in_front(), self.settings.of_file());
        let facts = Facts {
            ground: self.ground(),
            now: &now,
            start: &start,
        };
        let panel = self.sheets.panel.as_mut()?;
        self.pacing.changed = true;
        Some(does(panel, &facts))
    }

    /// What lies over the terminals now, the topmost last.
    #[must_use]
    pub fn sheets(&self) -> Vec<Sheet> {
        let ground = self.ground();
        let mut sheets = Vec::new();
        if let Some(panel) = &self.sheets.panel {
            sheets.push(panel.sheet(&Facts {
                ground,
                now: &self.in_front(),
                start: &self.settings.of_file(),
            }));
        }
        let lit = self.sheets.lit.as_ref();
        if let Some(open) = self.sheets.menu {
            sheets.push(menu(open.at, ground, &self.offer(open), lit));
        }
        if let Some(text) = self.question() {
            sheets.push(question(&text, ground, lit));
        }
        sheets
    }

    /// The directions in which a split stands next to the selected one.
    fn taken(&self) -> Vec<Toward> {
        let all = Toward::ALL.into_iter();
        all.filter(|toward| self.cluster().is_some_and(|one| one.is_taken(*toward)))
            .collect()
    }

    /// What the selected one is in its cluster.
    fn whose(&self) -> Whose {
        match self.cluster() {
            Some(cluster) if cluster.selected() != cluster.root() => Whose::Split,
            Some(cluster) if cluster.count() > 1 => Whose::Main,
            Some(_) | None => Whose::Alone,
        }
    }

    /// What the open menu offers.
    fn offer(&self, open: Opened) -> Offer<'_> {
        let colours = &self.config.letter_colours;
        let on_terminal = matches!(open.of, Aim::Terminal(_));
        Offer {
            colours,
            has_text: open.has_text,
            whose: if on_terminal {
                self.whose()
            } else {
                Whose::Alone
            },
            taken: if on_terminal {
                self.taken()
            } else {
                Toward::ALL.to_vec()
            },
            click_through: self.config.click_through,
        }
    }

    /// Selects a terminal and opens its menu. A window behind comes to the front, as with every other click: only
    /// there the keys reach the menu.
    pub(super) fn open_menu(&mut self, number: Number, at: [f32; 2]) {
        self.select(number);
        let shell = self.front_mut().and_then(Terminal::shell);
        let has_text = shell.is_some_and(|shell| shell.selected().is_some());
        self.sheets.menu = Some(Opened {
            of: Aim::Terminal(number),
            at,
            has_text,
        });
        self.sheets.lit = None;
        self.pacing.changed = true;
        if self.seen != Seen::InFront {
            self.orders.push(Order::Front);
        }
    }

    /// Opens the menu on the drum, at a point of its window in pixels: for the terminal of a picture, and for none on
    /// the front and on an outline. The drum stays open under it.
    pub(super) fn open_menu_on_drum(&mut self, shows: Shows, at: [f32; 2]) {
        self.sheets.menu = Some(Opened {
            of: shows.number().map_or(Aim::Nothing, Aim::Picture),
            at,
            has_text: false,
        });
        self.sheets.lit = None;
        self.pacing.changed = true;
    }

    /// The drum closed, or what it goes through changed: a menu that was opened on it for something that is gone
    /// closes with it.
    pub(super) fn close_menu_of_drum(&mut self, ring: Option<&[Shows]>) {
        let stays = match self.sheets.menu.map(|open| open.of) {
            Some(Aim::Picture(number)) => {
                ring.is_some_and(|ring| ring.contains(&Shows::Terminal(number)))
            }
            Some(Aim::Nothing) => ring.is_some(),
            Some(Aim::Terminal(_)) | None => true,
        };
        if !stays {
            self.close_menu();
        }
    }

    /// Whether the menu is open.
    pub(super) const fn has_menu(&self) -> bool {
        self.sheets.menu.is_some()
    }

    pub(super) fn close_menu(&mut self) {
        self.sheets.menu = None;
        self.sheets.lit = None;
        self.pacing.changed = true;
    }

    /// The menu of a terminal that is not the selected one any more closes: no line of it may reach another one.
    pub(super) fn close_menu_of_another(&mut self) {
        let front = self.current();
        let of_another = |open: Opened| match open.of {
            Aim::Terminal(of) => Some(of) != front,
            Aim::Picture(_) | Aim::Nothing => false,
        };
        if self.sheets.menu.is_some_and(of_another) {
            self.close_menu();
        }
    }

    /// Opens the settings panel, or closes it.
    pub(super) fn flip_panel(&mut self) {
        self.sheets.panel = match self.sheets.panel {
            Some(_) => None,
            None => Some(Panel::new()),
        };
        self.pacing.changed = true;
    }

    /// The mouse moved. Answers whether a sheet took it.
    pub(super) fn moved_on_sheet(&mut self, at: [f32; 2], now: Instant) -> bool {
        if !self.covered() {
            return false;
        }
        if let Some(slide) = self.sheets.panel.as_ref().and_then(|panel| panel.held) {
            self.set(slide.name, slide.value(at[0]), now);
            return true;
        }
        if self.asked.is_empty() && self.sheets.menu.is_none() {
            return true;
        }
        let sheets = self.sheets();
        let lit = sheets.last().and_then(|sheet| sheet.at(at));
        let lit = lit.filter(|act| lights_up(act));
        if lit.is_some() && lit != self.sheets.lit.as_ref() {
            self.sheets.lit = lit.cloned();
            self.pacing.changed = true;
        }
        true
    }

    /// A button of the mouse went down. Answers whether a sheet took it.
    pub(super) fn pressed_on_sheet(&mut self, button: Button, at: [f32; 2], now: Instant) -> bool {
        let sheets = self.sheets();
        let Some(top) = sheets.last() else {
            return false;
        };
        let act = top.at(at).filter(|_| button == Button::Left).cloned();
        let held = top.holds(at);
        if button == Button::Right {
            // It does nothing but beside an open menu, which goes to where the mouse is.
            let moves = !held && self.asked.is_empty() && self.sheets.panel.is_none();
            if moves {
                self.close_menu();
            }
            return !moves;
        }
        if !self.asked.is_empty() {
            if let Some(Act::Answer(reply)) = act {
                self.reply(reply, now);
            }
            return true;
        }
        let in_strip = self.over.drum.is_none() && at[1] < self.layout.edge + self.layout.strip();
        if self.sheets.menu.is_some() {
            if !held {
                self.close_menu();
            }
        } else if !held && in_strip {
            // Beside the panel the strip stays in use: the window can be moved, and another terminal selected.
            return false;
        } else {
            self.end_typing(now);
        }
        if let Some(act) = act {
            self.act(act, at, now);
        }
        true
    }

    /// The button came up: the slider is let go.
    pub(super) fn let_go_of_slider(&mut self) {
        if let Some(panel) = &mut self.sheets.panel {
            panel.held = None;
        }
    }

    /// The wheel turned over something that is not a terminal. Answers whether that is so.
    pub(super) fn wheel_on_sheet(&mut self, pixels: f32) -> bool {
        if !self.covered() {
            return false;
        }
        if self.asked.is_empty() && self.sheets.menu.is_none() {
            self.sheets.turned += pixels / self.own.cell[1];
            let strips = self.sheets.turned.trunc();
            self.sheets.turned -= strips;
            let count = isize::try_from(floor(strips.abs())).unwrap_or(isize::MAX);
            let by = if strips > 0.0 { -count } else { count };
            if by != 0 {
                self.with_panel(|panel, facts| panel.scroll(by, facts));
            }
        }
        true
    }

    /// A key was pressed. Answers whether a sheet took it.
    pub(super) fn key_on_sheet(&mut self, press: &Press, now: Instant) -> bool {
        if self.answered(press, now) {
            return true;
        }
        if self.sheets.menu.is_some() {
            return self.key_on_menu(press, now);
        }
        self.sheets.panel.is_some() && self.key_on_panel(press, now)
    }

    /// The arrows and Return go through the lines; Escape closes; any other key closes and goes where it always goes.
    fn key_on_menu(&mut self, press: &Press, now: Instant) -> bool {
        let bare = press.mods == Mods::NONE;
        let ways = [(Key::Down, Way::Down), (Key::Up, Way::Up)];
        let way = ways.iter().find(|(key, _)| bare && *key == press.key);
        if let (Some((_, way)), Some(open)) = (way, self.sheets.menu) {
            let lit = self.sheets.lit.as_ref();
            self.sheets.lit = step(lit, *way, &self.offer(open));
            self.pacing.changed = true;
            return true;
        }
        let lit = self.sheets.lit.take();
        self.close_menu();
        if let Some(act) = lit.filter(|_| bare && press.key == Key::Return) {
            self.act(act, [0.0, 0.0], now);
            return true;
        }
        press.key == Key::Escape
    }

    /// Escape closes the panel, or first the field that is typed in. A key with Command does what it always does, but
    /// for those that change what a program has.
    fn key_on_panel(&mut self, press: &Press, now: Instant) -> bool {
        if press.mods.has(Mods::CMD) {
            let what = command(press);
            if what == Some(Command::Paste) && self.typing() {
                self.give(Job::ReadClipboard(FIELD), now);
            }
            return matches!(what, Some(Command::Paste | Command::ClearScrollback) | None);
        }
        if !self.typing() {
            if press.key == Key::Escape {
                self.flip_panel();
            } else {
                self.with_panel(|panel, facts| panel.key(&press.key, facts));
            }
            return true;
        }
        if press.key == Key::Return {
            self.end_typing(now);
        } else if press.key == Key::Escape {
            self.with_panel(|panel, _| (panel.typing, panel.refused) = (None, None));
        } else if press.key == Key::Backspace {
            self.with_panel(|panel, _| panel.typing.as_mut().and_then(|one| one.text.pop()));
        } else if matches!(press.key, Key::Char(_)) && !press.mods.has(Mods::CTRL) {
            self.with_panel(|panel, _| panel.type_text(&press.typed));
        }
        true
    }

    fn typing(&self) -> bool {
        self.sheets
            .panel
            .as_ref()
            .is_some_and(|panel| panel.typing.is_some())
    }

    /// Typed text that no single key stands for, or a paste. Answers whether a sheet took it.
    pub(super) fn text_on_sheet(&mut self, text: &str) -> bool {
        if !self.asked.is_empty() {
            return true;
        }
        if self.sheets.menu.is_some() {
            self.close_menu();
        }
        self.with_panel(|panel, _| panel.type_text(text)).is_some()
    }

    /// Takes what was typed in a field as the new value. What is wrong stays there to be corrected.
    fn end_typing(&mut self, now: Instant) {
        let Some(panel) = &self.sheets.panel else {
            return;
        };
        let Some(typing) = panel.typing.clone() else {
            return;
        };
        let control = panel.about(typing.name).map(|about| &about.control);
        let Some(value) = control.map(|control| typed(control, &typing.text)) else {
            return;
        };
        if self.set(typing.name, value, now) {
            self.with_panel(|panel, _| panel.typing = None);
        }
    }

    /// Does what a click on a piece asks for.
    fn act(&mut self, act: Act, at: [f32; 2], now: Instant) {
        match act {
            Act::Command(command) => {
                self.close_menu();
                if self.over.drum.is_some() {
                    self.command_on_drum(command, now);
                } else {
                    self.command(command, now);
                }
            }
            Act::Letters(colour) => self.dress(|look| look.letters = colour, now),
            Act::Answer(reply) => self.reply(reply, now),
            Act::Tab(tab) => {
                self.with_panel(|panel, _| panel.show(tab));
            }
            Act::Set(name, value) => {
                self.set(name, value, now);
            }
            Act::Slide(slide) => {
                self.with_panel(|panel, _| panel.held = Some(slide));
                self.set(slide.name, slide.value(at[0]), now);
            }
            Act::Edit(name) => {
                self.with_panel(|panel, facts| panel.begin_typing(name, facts.now));
            }
            Act::Reset(name) => self.unset(name, now),
            Act::ClosePanel => self.flip_panel(),
        }
    }

    /// Gives a parameter a new value, if it is one it may have. Else the panel says what is allowed.
    fn set(&mut self, name: &'static str, value: Value, now: Instant) -> bool {
        let wants = Config::refusal(name, &value).or_else(|| self.no_font(name, &value));
        let good = wants.is_none();
        self.with_panel(|panel, _| panel.refused = wants.map(|wants| (name, wants)));
        if good {
            self.remember(name, value, now);
            self.wear_in_front(name, now);
        }
        good
    }

    /// Gives a parameter back the value it has without what was changed in Draken.
    fn unset(&mut self, name: &'static str, now: Instant) {
        self.settings.forget_one(name);
        self.take_changed(now);
        self.wear_in_front(name, now);
        self.with_panel(|panel, _| (panel.refused, panel.typing) = (None, None));
    }

    /// Why a font cannot be taken: this Mac does not have it.
    fn no_font(&self, name: &str, value: &Value) -> Option<String> {
        let wanted = value.as_str().filter(|_| name == "font")?;
        let names = self.fonts.as_ref()?.names();
        let found = names.iter().any(|name| name.eq_ignore_ascii_case(wanted));
        (!found).then(|| "a font this Mac has, with letters of equal width".to_owned())
    }
}
