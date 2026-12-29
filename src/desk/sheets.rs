//! What lies over the terminals: the question, the menu and the settings panel, their keys and their clicks.

use std::time::Instant;

use super::Desk;
use crate::keys::Press;
use crate::lanes::Ticket;
use crate::lines::{Cursor, Line};
use crate::menu::{Ground, lights_up, menu};
use crate::menu_place::Stand;
use crate::mouse::Button;
use crate::panel::{Facts, Panel};
use crate::question::question;
use crate::sheet::{Act, Sheet};
use crate::stack::Number;

/// Stands for the panel where the clipboard is asked for. constant: no shell has it, they are counted from 1.
pub(super) const FIELD: Ticket = 0;

/// Where the menu was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Aim {
    /// On a terminal, which is the selected one.
    Terminal(Number),
    /// On the picture that the drum shows of a terminal.
    Picture(Number),
    /// On the front of the drum, which stands for Draken with all its terminals.
    Front,
    /// On an outline of the drum, where nothing is.
    Outline,
}

impl Aim {
    /// The terminal it is for.
    pub(super) const fn number(self) -> Option<Number> {
        match self {
            Self::Terminal(number) | Self::Picture(number) => Some(number),
            Self::Front | Self::Outline => None,
        }
    }
}

/// The menu while it is open.
#[derive(Clone, Copy)]
pub(super) struct Opened {
    /// Where it opened.
    pub(super) of: Aim,
    /// Whether text of that terminal was selected then.
    pub(super) has_text: bool,
    /// Where it stands, for as long as it is open.
    pub(super) stand: Stand,
    /// Where the mouse was last.
    pub(super) mouse: [f32; 2],
}

/// The open sheets, but for the question, which stands in `asked`.
#[derive(Default)]
pub(super) struct Sheets {
    pub(super) menu: Option<Opened>,
    pub(super) panel: Option<Panel>,
    /// What is lit of the question or the menu, the side list of the menu that is open, and how far that is turned.
    pub(super) cursor: Cursor,
    /// The part of a line the wheel has turned the panel or a side list so far.
    pub(super) turned: f32,
    /// The lines of the saved text, as the menu shows them.
    pub(super) history: Vec<Line>,
}

impl Desk {
    /// Whether something lies over the terminals: then they get no key and no click.
    pub(super) fn covered(&self) -> bool {
        !self.asked.is_empty() || self.sheets.menu.is_some() || self.sheets.panel.is_some()
    }

    /// What the sheets stand in: the window, or the screen while a drum is open, whose window they stand on then.
    /// The question and the settings have the colour of the terminal that the menu is for, of the selected one without
    /// a menu, and that of Draken where there is none. The menu wears its own grey, whatever this colour is.
    pub(super) fn ground(&self) -> Ground {
        self.ground_of(match self.sheets.menu.map(|open| open.of) {
            Some(aim) => aim.number(),
            None => self.current(),
        })
    }

    /// The same in the colour of this terminal.
    pub(super) fn ground_of(&self, of: Option<Number>) -> Ground {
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
        let cursor = &self.sheets.cursor;
        if let Some(open) = self.sheets.menu {
            sheets.push(menu(&open.stand, &self.known(open), cursor));
        }
        if let Some(text) = self.question() {
            sheets.push(question(&text, ground, cursor.lit.as_ref()));
        }
        sheets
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
        let Some(top) = sheets.last() else {
            return true;
        };
        if self.asked.is_empty() {
            self.moved_on_menu(top, at);
            return true;
        }
        let lit = top.at(at).filter(|act| lights_up(act));
        if lit.is_some() && lit != self.sheets.cursor.lit.as_ref() {
            self.sheets.cursor.lit = lit.cloned();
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

    /// The wheel turned over something that is not a terminal. Answers whether that is so. It turns the panel, and the
    /// side list of the menu that is open.
    pub(super) fn wheel_on_sheet(&mut self, pixels: f32) -> bool {
        if !self.covered() {
            return false;
        }
        if !self.asked.is_empty() {
            return true;
        }
        if self.sheets.menu.is_some() {
            if let Some(top) = self.sheets().last() {
                self.wheel_on_menu(top, pixels);
            }
        } else {
            self.turn_panel(pixels);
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

    /// Does what a click on a piece asks for. A line of the menu that orders something closes the menu; after a
    /// palette or a colour it stays, with its mark at the new one. The button of the panel does what its key does.
    fn act(&mut self, act: Act, at: [f32; 2], now: Instant) {
        let of = self.sheets.menu.map(|open| open.of);
        match (act, of) {
            (act @ (Act::Command(_) | Act::Bring(_) | Act::Folder(_)), Some(of)) => {
                self.close_menu();
                self.line(of, &act, now);
            }
            (act @ (Act::Letters(_) | Act::Palette(_)), Some(of)) => self.line(of, &act, now),
            (act, _) => self.act_on_sheet(act, at, now),
        }
    }

    /// What a click does that is no order of a line of the menu.
    fn act_on_sheet(&mut self, act: Act, at: [f32; 2], now: Instant) {
        match act {
            Act::Command(command) => self.command(command, now),
            Act::Letters(_) | Act::Palette(_) | Act::Bring(_) | Act::Folder(_) => {}
            Act::Side(side) => self.open_side(side),
            Act::Back => self.leave_side(),
            Act::Nothing => {}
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
}
