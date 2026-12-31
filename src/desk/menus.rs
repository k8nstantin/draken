//! The menu on a desk: where it is open and what is known there, its keys, the mouse and the wheel on it.

use std::time::Instant;

use super::sheets::{Aim, Opened};
use super::{Desk, Order};
use crate::cluster::Toward;
use crate::keys::{Key, Mods, Press};
use crate::lines::{
    Cursor, Known, Nav, Outcome, Place, Terminals, Whose, listed, menu_rows, rows, side_of, step,
};
use crate::menu::{lights_up, stand};
use crate::menu_place::{Lists, TurnedList};
use crate::pace::Seen;
use crate::sheet::{Act, Sheet, Side};
use crate::stack::Number;
use crate::terminal::Terminal;
use crate::turn::Shows;

/// The keys that the menu takes.
const KEYS: [(Key, Nav); 6] = [
    (Key::Down, Nav::Down),
    (Key::Up, Nav::Up),
    (Key::Right, Nav::Right),
    (Key::Left, Nav::Left),
    (Key::Return, Nav::Return),
    (Key::Escape, Nav::Escape),
];

impl Desk {
    /// What a terminal of this window is in its cluster, and the directions in which a split stands next to it. Of
    /// one that another window has, nothing is known here.
    pub(super) fn in_its_cluster(&self, number: Number) -> Option<(Whose, Vec<Toward>)> {
        let root = self.root_of(number)?;
        let cluster = &self.clusters.get(&root)?.cluster;
        let at = cluster.place_of(number)?.at;
        let is_taken = |toward: &Toward| cluster.place(at.next(*toward)).is_some();
        let taken = Toward::ALL.into_iter().filter(is_taken).collect();
        let whose = if root != number {
            Whose::Split
        } else if cluster.count() > 1 {
            Whose::Main
        } else {
            Whose::Alone
        };
        Some((whose, taken))
    }

    /// What is known where the menu is open.
    pub(super) fn known(&self, open: Opened) -> Known<'_> {
        Known {
            lists: open.stand.lists,
            ..self.known_of(open.of, open.has_text)
        }
    }

    /// What is known of a terminal, or of a place without one, where the menu opens.
    fn known_of(&self, of: Aim, has_text: bool) -> Known<'_> {
        let number = of.number();
        let terminal = number.and_then(|number| self.terminals.get(&number));
        let of_one = number.and_then(|number| self.in_its_cluster(number));
        // A picture whose terminal another window has shows a main one, of which that window tells.
        let far = number.and_then(|number| self.far_one(number));
        let of_far = far.map(|far| {
            let whose = if far.count > 1 {
                Whose::Main
            } else {
                Whose::Alone
            };
            (whose, far.taken.clone())
        });
        let of_none = (Whose::Alone, Toward::ALL.to_vec());
        let (whose, taken) = of_one.or(of_far).unwrap_or(of_none);
        let letters = terminal.map(|one| one.look.letters);
        let root = number.and_then(|number| self.root_of(number));
        let virtuals = match (root, far) {
            (Some(root), _) => self.virtuals_of(root),
            (None, Some(far)) => far.virtuals.clone(),
            (None, None) => Vec::new(),
        };
        Known {
            place: match of {
                Aim::Terminal(_) => Place::Terminal,
                Aim::Picture(_) => Place::Picture,
                Aim::Front | Aim::Outline => Place::Nothing,
            },
            has_text,
            whose,
            taken,
            click_through: self.config.click_through,
            colours: &self.config.letter_colours,
            letters: letters.or_else(|| far.and_then(|far| far.letters)),
            palette: terminal
                .map(|one| one.look.palette)
                .or_else(|| far.and_then(|far| far.palette)),
            terminals: self.terminals_at(of),
            any_displayed: self.any_displayed(),
            virtuals,
            history: &self.sheets.history,
            phones: &self.phone.phones,
            lists: Lists::Beside,
        }
    }

    /// Whether there is a terminal at all, and whether what the menu was opened on can be made virtual: a terminal
    /// or a split that is displayed. The front and an outline have nothing to point at.
    fn terminals_at(&self, of: Aim) -> Terminals {
        let any = !self.terminals.is_empty() || !self.is_alone();
        let displayed = match of {
            Aim::Terminal(_) => true,
            Aim::Picture(number) => self.is_displayed(number),
            Aim::Front | Aim::Outline => false,
        };
        match (any, displayed) {
            (false, _) => Terminals::None,
            (true, false) => Terminals::Hidden,
            (true, true) => Terminals::Displayed,
        }
    }

    /// Whether the terminal of a picture is displayed: a main one or one without splits in this window or in another
    /// one, and a split of this window when it is the one that is seen at its place.
    fn is_displayed(&self, number: Number) -> bool {
        if let Some(far) = self.far_one(number) {
            return far.displayed;
        }
        let root = self.root_of(number);
        let cluster = root.and_then(|root| self.clusters.get(&root));
        let place = cluster.and_then(|kept| kept.cluster.place_of(number));
        root.is_some()
            && root == self.shows_root()
            && place.is_some_and(|place| place.number() == Some(number))
    }

    /// Whether text is selected in a terminal of this window.
    pub(super) fn has_text(&mut self, number: Number) -> bool {
        let shell = self.terminals.get_mut(&number).and_then(Terminal::shell);
        shell.is_some_and(|shell| shell.selected().is_some())
    }

    fn open_at(&mut self, of: Aim, at: [f32; 2]) {
        let far = of.number().and_then(|number| self.far_one(number));
        let has_text = far.is_some_and(|far| far.has_text)
            || of.number().is_some_and(|number| self.has_text(number));
        let ground = self.ground_of(of.number());
        let stand = stand(at, ground, &self.known_of(of, has_text));
        self.sheets.menu = Some(Opened {
            of,
            has_text,
            stand,
            mouse: at,
        });
        self.sheets.cursor = Cursor::default();
        self.texts.wanted = true;
        self.pacing.changed = true;
    }

    /// Selects a terminal and opens its menu. A window behind comes to the front, as with every other click: only
    /// there the keys reach the menu.
    pub(super) fn open_menu(&mut self, number: Number, at: [f32; 2]) {
        self.select(number);
        self.open_at(Aim::Terminal(number), at);
        if self.seen != Seen::InFront {
            self.orders.push(Order::Front);
        }
    }

    /// Opens the menu on the drum, at a point of its window in pixels: for the terminal of a picture, and for none on
    /// the front and on an outline. The drum stays open under it.
    pub(super) fn open_menu_on_drum(&mut self, shows: Shows, at: [f32; 2]) {
        let of = match shows {
            Shows::Terminal(number) => Aim::Picture(number),
            Shows::Front | Shows::Phone => Aim::Front,
            Shows::Empty(_) => Aim::Outline,
        };
        self.open_at(of, at);
    }

    /// The drum closed, or what it goes through changed: a menu that was opened on it for something that is gone
    /// closes with it.
    pub(super) fn close_menu_of_drum(&mut self, ring: Option<&[Shows]>) {
        let stays = match self.sheets.menu.map(|open| open.of) {
            Some(Aim::Picture(number)) => {
                ring.is_some_and(|ring| ring.contains(&Shows::Terminal(number)))
            }
            Some(Aim::Front | Aim::Outline) => ring.is_some(),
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
        self.sheets.cursor = Cursor::default();
        self.pacing.changed = true;
    }

    /// The menu of a terminal that is not the selected one any more closes: no line of it may reach another one.
    pub(super) fn close_menu_of_another(&mut self) {
        let front = self.current();
        let of_another = |open: Opened| match open.of {
            Aim::Terminal(of) => Some(of) != front,
            Aim::Picture(_) | Aim::Front | Aim::Outline => false,
        };
        if self.sheets.menu.is_some_and(of_another) {
            self.close_menu();
        }
    }

    /// The window has another size: when the place that the menu was given does not hold any more, it closes.
    pub(super) fn close_menu_out_of_place(&mut self) {
        let Some(open) = self.sheets.menu else {
            return;
        };
        if !open.stand.holds_in(self.ground().inside) {
            self.close_menu();
        }
    }

    /// A side list in the room it has, turned as far as it is now.
    pub(super) fn turned_list(&self, open: Opened, of: Side) -> TurnedList {
        let known = self.known(open);
        let rows = rows(of, &known, listed(of, &known).len());
        open.stand.turned(&rows, self.sheets.cursor.turned)
    }

    /// A click on a line with a side list opens that, as the mouse on it did before. In a window that is too narrow
    /// for both, the list takes the place of the menu.
    pub(super) fn open_side(&mut self, of: Side) {
        let cursor = &mut self.sheets.cursor;
        if cursor.side != Some(of) {
            cursor.turned = 0;
        }
        cursor.side = Some(of);
        cursor.lit = Some(Act::Side(of));
        self.menu_changed();
    }

    /// A click on the first line of a list that took the place of the menu leads back to it.
    pub(super) fn leave_side(&mut self) {
        let cursor = &mut self.sheets.cursor;
        *cursor = cursor.on_menu(cursor.side.map(Act::Side));
        self.menu_changed();
    }

    /// The menu looks different now: the window that shows it is drawn again. While a drum is open that is the window
    /// of the drum, and the terminals under it, which have nothing of the menu on them, are left as they are.
    fn menu_changed(&mut self) {
        if self.over.drum.is_some() {
            self.over.changed = true;
        } else {
            self.pacing.changed = true;
        }
    }

    /// The mouse moved over the open menu. A side list opens when the mouse comes onto its line, stays while the mouse
    /// is on that line or on the list, and closes when the mouse comes onto another line of the menu. Where a list
    /// takes the place of the menu it opens by a click alone. A grey line lights nothing.
    pub(super) fn moved_on_menu(&mut self, top: &Sheet, at: [f32; 2]) {
        let Some(open) = &mut self.sheets.menu else {
            return;
        };
        open.mouse = at;
        let open = *open;
        let beside = open.stand.lists == Lists::Beside;
        let old = self.sheets.cursor.clone();
        let on_list = top.holds_beside(at) || (!beside && old.side.is_some());
        let leads_to = |act| side_of(act, &self.known(open));
        let side = top.at(at).filter(|_| beside && !on_list).and_then(leads_to);
        match top.at(at) {
            Some(_) if let Some(of) = side => self.open_side(of),
            Some(act) if on_list && lights_up(act) => self.sheets.cursor.lit = Some(act.clone()),
            Some(_) if on_list => {}
            Some(act) => {
                let lit = lights_up(act).then(|| act.clone());
                self.sheets.cursor = old.on_menu(lit);
            }
            None => {}
        }
        if self.sheets.cursor != old {
            self.menu_changed();
        }
    }

    /// The wheel turns what the mouse is on, a line at a time: the menu, where it has more lines than the window, or
    /// the side list that is open. Each stops at its first and at its last line.
    pub(super) fn wheel_on_menu(&mut self, top: &Sheet, pixels: f32) {
        let by = self.wheel_lines(pixels);
        let Some(open) = self.sheets.menu else {
            return;
        };
        let cursor = &self.sheets.cursor;
        let list = cursor.side.map(|of| self.turned_list(open, of));
        let menu = open.stand.turned(&menu_rows(), cursor.menu);
        let in_place = open.stand.lists == Lists::InPlace && list.is_some();
        let on_menu = !in_place && !top.holds_beside(open.mouse) && menu.most() > 0;
        if on_menu {
            let further = menu.further(by);
            if further != self.sheets.cursor.menu {
                // Another line is under the mouse now: the list of the one before closes.
                self.sheets.cursor = Cursor {
                    menu: further,
                    ..Cursor::default()
                };
                self.menu_changed();
            }
        } else if let Some(list) = list {
            let further = list.further(by);
            if further != self.sheets.cursor.turned {
                self.sheets.cursor.turned = further;
                self.menu_changed();
            }
        }
    }

    /// The arrows go through the lines, into a side list and out of it; Return does the lit line, and the menu closes;
    /// Escape closes the side list, or the menu. Any other key closes the menu and goes where it always goes.
    pub(super) fn key_on_menu(&mut self, press: &Press, now: Instant) -> bool {
        let Some(open) = self.sheets.menu else {
            return false;
        };
        let bare = press.mods == Mods::NONE;
        let nav = KEYS.iter().find(|(key, _)| bare && *key == press.key);
        let Some((_, nav)) = nav else {
            self.close_menu();
            return false;
        };
        let known = self.known(open);
        let outcome = step(&self.sheets.cursor, *nav, &known, &open.stand);
        self.pacing.changed = true;
        match outcome {
            Outcome::Stays(cursor) => self.sheets.cursor = cursor,
            Outcome::Does(act) => {
                self.close_menu();
                self.line(open.of, &act, now);
            }
            Outcome::Closes => self.close_menu(),
            Outcome::Passes => {
                self.close_menu();
                return false;
            }
        }
        true
    }
}
