//! The lines of the menu as plain values, with no window at hand: what each says, its key and what it does, which have
//! a side list and what stands in that, which are grey at the place the menu was opened on, where the arrows of the
//! keyboard lead.

use crate::cluster::Toward;
use crate::commands::Command;
use crate::control::{OFF, ON};
use crate::menu_place::{Lists, Rows, Stand};
use crate::palettes::{colour_name, palette_name};
use crate::phone::face::{Listed, Phones};
use crate::phone::order::AirOrder;
use crate::shape::OneOf;
use crate::sheet::{Act, Side, shortened};
use crate::stack::Number;
use crate::theme::{Colour, Palette};

/// How many lines the menu has. constant: the list of the clickable sample 5.
pub const COUNT: usize = 16;
/// After so many lines of the menu a thin line ends a group. constant: the six groups of the clickable sample 5.
pub const SEAMS: [usize; 5] = [4, 7, 9, 10, 14];

/// The room between what a line says and what stands at its right end, in letters. constant: the look of the menu.
pub const BETWEEN: usize = 3;
/// So many letters of the path of the folder stay before its key goes. constant: the last two names of most paths.
const PATH: usize = 12;

/// The line of the phone.
const CONTROL_REMOTELY: &str = "Control remotely";

/// Where the menu was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// On a terminal.
    Terminal,
    /// On the picture that the drum shows of a terminal.
    Picture,
    /// On no terminal: on the front of the drum, or on an outline.
    Nothing,
}

/// What there is to close, and whether the place of the menu has something to make virtual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminals {
    /// No terminal at all.
    None,
    /// Terminals, and at the place of the menu none that is not out of sight already.
    Hidden,
    /// Terminals, and at the place of the menu one that is displayed.
    Displayed,
}

/// What the terminal of the menu is in its cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// A split.
    Split,
    /// The main terminal, which has splits.
    Main,
    /// A terminal without splits.
    Alone,
}

/// One line of the menu or of a side list.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// What it says.
    pub says: String,
    /// What stands at its right end: the key that does the same, on or off, or what a day holds.
    pub key: String,
    /// What it does. A grey line does nothing.
    pub act: Option<Act>,
    /// The side list it has, also while it is grey and opens none.
    pub side: Option<Side>,
    /// Whether it is the one in use, in a list that marks that: then a check mark stands before its name.
    pub in_use: Option<bool>,
    /// The colour of the dot before its name, in the list of the colours.
    pub dot: Option<Colour>,
}

impl Line {
    /// A line that does something.
    #[must_use]
    pub fn does(says: &str, act: Act) -> Self {
        Self {
            says: says.to_owned(),
            key: String::new(),
            act: Some(act),
            side: None,
            in_use: None,
            dot: None,
        }
    }

    /// The same with this at its right end.
    #[must_use]
    pub fn keyed(mut self, key: &str) -> Self {
        key.clone_into(&mut self.key);
        self
    }

    /// The same, grey where it cannot work: there it does nothing.
    #[must_use]
    pub fn only_where(mut self, works: bool) -> Self {
        if !works {
            self.act = None;
        }
        self
    }

    /// A grey line that only says something.
    #[must_use]
    pub fn grey(says: &str) -> Self {
        Self {
            says: says.to_owned(),
            key: String::new(),
            act: None,
            side: None,
            in_use: None,
            dot: None,
        }
    }

    /// What it says and what stands at its right end, in so many letters. Where there is no room for both, the second
    /// part of what stands at the right end goes, then all of it, and then the end of what it says. Of the path of the
    /// folder the front goes first: its end tells which one it is.
    #[must_use]
    pub fn in_letters(&self, most: usize) -> (String, String) {
        let long = self.says.chars().count();
        let is_path = self.act == Some(Act::Folder(None));
        let needs = if is_path { long.min(PATH) } else { long };
        let whole = self.key.as_str();
        let first = whole.split_once(" · ").map_or(whole, |(first, _)| first);
        for key in [whole, first] {
            let taken = match key.chars().count() {
                0 => 0,
                letters => letters + BETWEEN,
            };
            if needs + taken <= most {
                let room = most - taken;
                let says = if is_path {
                    cut_at_front(&self.says, room)
                } else {
                    self.says.clone()
                };
                return (says, key.to_owned());
            }
        }
        let says = if is_path {
            cut_at_front(&self.says, most)
        } else {
            shortened(self.says.clone(), most)
        };
        (says, String::new())
    }

    fn with_side(says: &str, side: Side) -> Self {
        Self {
            side: Some(side),
            ..Self::does(says, Act::Side(side))
        }
    }
}

/// What is known where the menu is open.
#[derive(Debug, Clone)]
pub struct Known<'a> {
    /// Where it was opened.
    pub place: Place,
    /// Whether text is selected in its terminal, so that there is something to copy.
    pub has_text: bool,
    /// What its terminal is.
    pub whose: Whose,
    /// The directions in which a split stands next to it already.
    pub taken: Vec<Toward>,
    /// Whether a click with Cmd goes through the glass.
    pub click_through: bool,
    /// The colours that letters can have.
    pub colours: &'a [Colour],
    /// The colour of the letters of its terminal.
    pub letters: Option<Colour>,
    /// The palette of its terminal.
    pub palette: Option<Palette>,
    /// Whether there is a terminal to close, and at this place one to make virtual.
    pub terminals: Terminals,
    /// Whether a terminal is displayed in any window, so that all can be made virtual at once.
    pub any_displayed: bool,
    /// The virtual splits of its terminal, each with its name, the lowest number first.
    pub virtuals: Vec<(Number, String)>,
    /// The lines of the saved text: the folder first, then its days.
    pub history: &'a [Line],
    /// The phones that are paired.
    pub phones: &'a Phones,
    /// Where the side lists of the menu stand.
    pub lists: Lists,
}

/// What the closing line says.
const fn closes(whose: Whose) -> &'static str {
    match whose {
        Whose::Split => "Close this split",
        Whose::Main => "Close with all its splits",
        Whose::Alone => "Close this terminal",
    }
}

/// The sixteen lines of the menu, in their six groups. It is the same list at every place; what cannot work there is
/// grey.
#[must_use]
pub fn lines(known: &Known<'_>) -> Vec<Line> {
    let on_one = known.place != Place::Nothing;
    let command = |says: &str, command: Command| Line::does(says, Act::Command(command));
    // On a picture a window of its own is for a main terminal; on the front and on an outline it is a new one.
    let window = known.place != Place::Picture || known.whose != Whose::Split;
    let (goes, closes_all) = match known.terminals {
        Terminals::None => (false, false),
        Terminals::Hidden => (false, true),
        Terminals::Displayed => (true, true),
    };
    let through = if known.click_through { ON } else { OFF };
    let (copy, close) = (Command::Copy, Command::Close);
    vec![
        command("New window", Command::NewWindow)
            .keyed("⌘N")
            .only_where(window),
        Line::with_side("Split", Side::Split).only_where(on_one),
        command("Make virtual", Command::MakeVirtual)
            .keyed("⌘⇧M")
            .only_where(goes),
        command("Click through", Command::FlipClickThrough)
            .keyed(through)
            .only_where(on_one),
        command("Copy", copy)
            .keyed("⌘C")
            .only_where(on_one && known.has_text),
        command("Paste", Command::Paste)
            .keyed("⌘V")
            .only_where(on_one),
        command("Save the text", Command::Save)
            .keyed("⌘S")
            .only_where(on_one),
        Line::with_side("Palette", Side::Palette).only_where(on_one),
        Line::with_side("Color", Side::Colour).only_where(on_one),
        command("New tab", Command::NewTerminal).keyed("⌘T"),
        command("Settings", Command::Settings).keyed("⌘,"),
        command(closes(known.whose), close)
            .keyed("⌘W")
            .only_where(on_one),
        command("Make virtual all", Command::MakeVirtualAll).only_where(known.any_displayed),
        command("Close all", Command::CloseAll).only_where(closes_all),
        Line::with_side("See history", Side::History),
        remotely(known),
    ]
}

/// The line of the phone. It brings a code by a click, and with a phone paired it has a list too. Where a list takes
/// the place of the menu a click can only open that, and its first line brings the code.
fn remotely(known: &Known<'_>) -> Line {
    let line = Line::does(CONTROL_REMOTELY, Act::Command(Command::ControlRemotely));
    match (known.phones.all.is_empty(), known.lists) {
        (true, _) => line,
        (false, Lists::Beside) => Line {
            side: Some(Side::Phone),
            ..line
        },
        (false, Lists::InPlace) => Line::with_side(CONTROL_REMOTELY, Side::Phone),
    }
}

/// The side list of the line of the menu that does this.
#[must_use]
pub fn side_of(act: &Act, known: &Known<'_>) -> Option<Side> {
    let mut all = lines(known).into_iter();
    all.find(|line| line.act.as_ref() == Some(act))?.side
}

/// What the line of the menu does that has this side list.
fn line_of(side: Side, known: &Known<'_>) -> Act {
    let mut all = lines(known).into_iter();
    let line = all.find(|line| line.side == Some(side));
    line.and_then(|line| line.act).unwrap_or(Act::Side(side))
}

/// A path in so many letters at most: the front of a longer one goes, and says so.
fn cut_at_front(path: &str, most: usize) -> String {
    let long = path.chars().count();
    if long <= most {
        return path.to_owned();
    }
    let kept = path.chars().skip(long + 1 - most.max(1));
    std::iter::once('…').chain(kept).collect()
}

/// The lines of a side list.
#[must_use]
pub fn side(side: Side, known: &Known<'_>) -> Vec<Line> {
    match side {
        Side::Split => {
            let free = |toward: Toward| !known.taken.contains(&toward);
            let split = |says: &str, toward: Toward| {
                let act = Act::Command(Command::Split(toward));
                Line::does(says, act).only_where(free(toward))
            };
            let is_split = known.whose == Whose::Split;
            let virtual_one = Line::does("Virtual", Act::Command(Command::NewVirtual));
            let four = [
                split("Up", Toward::Up).keyed("⌘⇧↑"),
                split("Down", Toward::Down).keyed("⌘⇧↓"),
                split("Left", Toward::Left).keyed("⌘⇧←"),
                split("Right", Toward::Right).keyed("⌘⇧→"),
            ];
            let brings = |(number, name): &(Number, String)| Line::does(name, Act::Bring(*number));
            let virtual_one = virtual_one.keyed("⌘B").only_where(is_split);
            four.into_iter()
                .chain([virtual_one])
                .chain(known.virtuals.iter().map(brings))
                .collect()
        }
        Side::Palette => {
            let mut all: Vec<Palette> = Vec::new();
            for (_, palette) in Palette::ALL {
                // A palette with two names in the settings stands here once.
                if !all.contains(palette) {
                    all.push(*palette);
                }
            }
            let line = |palette: Palette| Line {
                in_use: Some(known.palette == Some(palette)),
                ..Line::does(&palette_name(palette), Act::Palette(palette))
            };
            all.into_iter().map(line).collect()
        }
        Side::Colour => {
            let line = |colour: &Colour| Line {
                in_use: Some(known.letters == Some(*colour)),
                dot: Some(*colour),
                ..Line::does(&colour_name(*colour), Act::Letters(*colour))
            };
            known.colours.iter().map(line).collect()
        }
        Side::Phone => of_phones(known.phones),
        Side::History => known.history.to_vec(),
    }
}

/// The list beside the line of the phones: a new code, on or off, and each of them to be removed.
fn of_phones(phones: &Phones) -> Vec<Line> {
    let line = |says: &str, command: Command| Line::does(says, Act::Command(command));
    let turns = if phones.is_on {
        line("Turn off", Command::Wireless(AirOrder::Off))
    } else {
        line("Turn on", Command::Wireless(AirOrder::On))
    };
    let all = &phones.all;
    let removes = |phone: &Listed| {
        let line = line(
            &format!("Remove {}", phone.name),
            Command::Wireless(AirOrder::Remove(phone.id)),
        );
        line.keyed(if phone.is_in { "connected" } else { "" })
    };
    let every = (all.len() > 1).then(|| line("Remove all", Command::Wireless(AirOrder::RemoveAll)));
    [line("New code", Command::ControlRemotely), turns]
        .into_iter()
        .chain(all.iter().map(removes))
        .chain(every)
        .collect()
}

/// The line of the menu that a side list belongs to.
const fn name_of(side: Side) -> &'static str {
    match side {
        Side::Split => "Split",
        Side::Palette => "Palette",
        Side::Colour => "Color",
        Side::Phone => CONTROL_REMOTELY,
        Side::History => "See history",
    }
}

/// The lines of a side list as it stands: one that took the place of the menu begins with the line that leads back.
#[must_use]
pub fn listed(of: Side, known: &Known<'_>) -> Vec<Line> {
    let back = (known.lists == Lists::InPlace).then(|| Line::does(name_of(of), Act::Back));
    back.into_iter().chain(side(of, known)).collect()
}

/// How a side list with so many lines is divided. While it is turned the line that leads back stays in its place, the
/// folder of the saved text and the four directions of Split; under these and under Virtual is a thin line, and one
/// before the phones that can be removed.
#[must_use]
pub fn rows(of: Side, known: &Known<'_>, count: usize) -> Rows {
    let back = usize::from(known.lists == Lists::InPlace);
    let (fixed, seams): (usize, &[usize]) = match of {
        Side::History => (1, &[1]),
        Side::Split => (4, &[4, 5]),
        Side::Phone => (0, &[2]),
        Side::Palette | Side::Colour => (0, &[]),
    };
    let leads_back = (back > 0).then_some(back);
    let seams = seams.iter().map(|seam| seam + back);
    Rows {
        count,
        fixed: (fixed + back).min(count),
        seams: leads_back
            .into_iter()
            .chain(seams)
            .filter(|seam| *seam < count)
            .collect(),
    }
}

/// How the menu itself is divided.
#[must_use]
pub fn menu_rows() -> Rows {
    Rows {
        count: COUNT,
        fixed: 0,
        seams: SEAMS.to_vec(),
    }
}

/// What is lit, which side list is open, and how far that is turned.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cursor {
    /// The line that is lit.
    pub lit: Option<Act>,
    /// The side list that is open.
    pub side: Option<Side>,
    /// How many lines the side list is turned.
    pub turned: usize,
    /// How many lines the menu itself is turned, in a window that is too low for it.
    pub menu: usize,
}

impl Cursor {
    /// The menu with no side list open, and this line lit. It stays turned as it is.
    #[must_use]
    pub const fn on_menu(&self, lit: Option<Act>) -> Self {
        Self {
            lit,
            side: None,
            turned: 0,
            menu: self.menu,
        }
    }
}

/// A key that the menu takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    /// To the line above.
    Up,
    /// To the line below.
    Down,
    /// Into the side list.
    Right,
    /// Out of the side list.
    Left,
    /// Do the lit line.
    Return,
    /// Close the side list, or the menu.
    Escape,
}

/// What a key leads to.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The menu stays, with this lit and open.
    Stays(Cursor),
    /// The menu closes, and this is done.
    Does(Act),
    /// The menu closes.
    Closes,
    /// The menu closes, and the key goes where it always goes.
    Passes,
}

/// The next line that is not grey, from the lit one on, around the end; the first one when none of them is lit. With
/// the arrow up it is the one before, and the last one.
fn next(list: &[Line], lit: Option<&Act>, toward: Nav) -> Option<(usize, Act)> {
    let mut acts: Vec<(usize, &Act)> = list
        .iter()
        .enumerate()
        .filter_map(|(at, line)| Some((at, line.act.as_ref()?)))
        .collect();
    if toward == Nav::Up {
        acts.reverse();
    }
    let at = lit.and_then(|lit| acts.iter().position(|(_, act)| *act == lit));
    let next = at.and_then(|at| acts.get(at + 1)).or(acts.first());
    next.map(|(at, act)| (*at, (*act).clone()))
}

/// Opens a side list by a key: its first line that is not grey is lit, and where it has none its own line, or the one
/// that leads back.
fn opened(cursor: &Cursor, of: Side, known: &Known<'_>) -> Cursor {
    let first = next(&side(of, known), None, Nav::Down).map(|(_, act)| act);
    let own = match known.lists {
        Lists::Beside => Act::Side(of),
        Lists::InPlace => Act::Back,
    };
    Cursor {
        side: Some(of),
        ..cursor.on_menu(first.or(Some(own)))
    }
}

/// What a key does in the open menu, which stands there.
#[must_use]
pub fn step(cursor: &Cursor, nav: Nav, known: &Known<'_>, stand: &Stand) -> Outcome {
    let on_side = match (&cursor.lit, cursor.side) {
        (Some(Act::Side(side)), _) => Some(*side),
        // In a list no line has one of its own.
        (Some(act), None) => side_of(act, known),
        (Some(_), Some(_)) | (None, _) => None,
    };
    let own = on_side.map(|side| line_of(side, known));
    if let (Nav::Return, Some(act)) = (nav, own.filter(|act| !matches!(act, Act::Side(_)))) {
        return Outcome::Does(act);
    }
    let leads_back = nav == Nav::Return && cursor.lit == Some(Act::Back);
    match (nav, cursor.side, on_side) {
        (Nav::Up | Nav::Down, open, _) => {
            let (list, rows) = match open {
                Some(open) => {
                    let list = listed(open, known);
                    let rows = rows(open, known, list.len());
                    (list, rows)
                }
                None => (lines(known), menu_rows()),
            };
            let Some((at, act)) = next(&list, cursor.lit.as_ref(), nav) else {
                return Outcome::Stays(cursor.clone());
            };
            let mut then = Cursor {
                lit: Some(act),
                ..cursor.clone()
            };
            let turned = if open.is_some() {
                &mut then.turned
            } else {
                &mut then.menu
            };
            *turned = stand.turned(&rows, *turned).to_show(at);
            Outcome::Stays(then)
        }
        (Nav::Right | Nav::Return, _, Some(side)) => Outcome::Stays(opened(cursor, side, known)),
        (Nav::Left | Nav::Escape, Some(open), _) => {
            Outcome::Stays(cursor.on_menu(Some(line_of(open, known))))
        }
        (Nav::Return, Some(open), None) if leads_back => {
            Outcome::Stays(cursor.on_menu(Some(line_of(open, known))))
        }
        (Nav::Return, _, None) => cursor.lit.clone().map_or(Outcome::Passes, Outcome::Does),
        (Nav::Escape, None, _) => Outcome::Closes,
        (Nav::Right, _, None) | (Nav::Left, None, _) => Outcome::Passes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_place::{Ground, TurnedList};

    const COLOURS: [Colour; 6] = [
        Colour::hex(0x4f_d8_ff),
        Colour::hex(0x00_ff_41),
        Colour::hex(0xff_b0_00),
        Colour::hex(0xff_4f_a3),
        Colour::hex(0xb9_ff_00),
        Colour::WHITE,
    ];

    /// What is known on a split while text is selected and terminals are displayed.
    static NONE: Phones = Phones {
        is_on: false,
        all: Vec::new(),
    };

    /// These phones, the first of them connected, with wireless on or off.
    fn phones(is_on: bool, names: &[&str]) -> Phones {
        let listed = |(id, name): (u32, &&str)| Listed {
            id,
            name: (*name).to_owned(),
            is_in: is_on && id == 1,
        };
        let all = (1..).zip(names).map(listed).collect();
        Phones { is_on, all }
    }

    fn known() -> Known<'static> {
        Known {
            place: Place::Terminal,
            has_text: true,
            whose: Whose::Split,
            taken: Vec::new(),
            click_through: true,
            colours: &COLOURS,
            letters: Some(COLOURS[0]),
            palette: Some(Palette::ALL[0].1),
            terminals: Terminals::Displayed,
            any_displayed: true,
            virtuals: Vec::new(),
            history: &[],
            phones: &NONE,
            lists: Lists::Beside,
        }
    }

    /// Where the menu stands in a window with room for ten lines of a list.
    fn low() -> Stand {
        let ground = Ground {
            inside: [0.0, 0.0, 2_000.0, 177.0],
            strip: 0.0,
            scale: 1.0,
            cell: [8.0, 16.0],
            ink: Colour::WHITE,
        };
        Stand::new([0.0; 2], ground, &menu_rows(), [224.0, 320.0])
    }

    fn says(list: &[Line]) -> Vec<&str> {
        list.iter().map(|line| line.says.as_str()).collect()
    }

    fn grey(list: &[Line]) -> Vec<&str> {
        let grey = list.iter().filter(|line| line.act.is_none());
        grey.map(|line| line.says.as_str()).collect()
    }

    fn days(count: usize) -> Vec<Line> {
        let folder = Line::does("~/draken", Act::Folder(None));
        let day = |day: usize| {
            let name = format!("day {day}");
            Line::does(&name, Act::Folder(Some(name.clone()))).keyed("1 file")
        };
        std::iter::once(folder).chain((0..count).map(day)).collect()
    }

    #[test]
    fn the_menu_has_sixteen_lines_in_six_groups_with_their_keys() {
        let list = lines(&known());
        let wanted = [
            ("New window", "⌘N"),
            ("Split", ""),
            ("Make virtual", "⌘⇧M"),
            ("Click through", "on"),
            ("Copy", "⌘C"),
            ("Paste", "⌘V"),
            ("Save the text", "⌘S"),
            ("Palette", ""),
            ("Color", ""),
            ("New tab", "⌘T"),
            ("Settings", "⌘,"),
            ("Close this split", "⌘W"),
            ("Make virtual all", ""),
            ("Close all", ""),
            ("See history", ""),
            ("Control remotely", ""),
        ];
        let found: Vec<(&str, &str)> = list
            .iter()
            .map(|line| (line.says.as_str(), line.key.as_str()))
            .collect();
        assert_eq!(found, wanted);
        assert_eq!(list.len(), COUNT);
        assert_eq!(SEAMS, [4, 7, 9, 10, 14], "a thin line after these");
        let sides: Vec<Option<Side>> = list.iter().map(|line| line.side).collect();
        let with: Vec<(usize, Side)> = sides
            .iter()
            .enumerate()
            .filter_map(|(at, side)| Some((at, (*side)?)))
            .collect();
        let four = [
            (1, Side::Split),
            (7, Side::Palette),
            (8, Side::Colour),
            (14, Side::History),
        ];
        assert_eq!(with, four);
        assert!(grey(&list).is_empty(), "all of them work here");
        assert!(
            list.iter()
                .all(|line| line.dot.is_none() && line.in_use.is_none())
        );
    }

    #[test]
    fn the_closing_line_says_what_closes_and_the_switch_whether_it_is_on() {
        for (whose, says) in [
            (Whose::Split, "Close this split"),
            (Whose::Main, "Close with all its splits"),
            (Whose::Alone, "Close this terminal"),
        ] {
            let list = lines(&Known { whose, ..known() });
            assert_eq!(list[11].says, says);
            assert_eq!(list[11].act, Some(Act::Command(Command::Close)));
        }
        let off = Known {
            click_through: false,
            ..known()
        };
        assert_eq!(lines(&off)[3].key, "off");
        assert_eq!(lines(&known())[3].key, "on");
    }

    #[test]
    fn the_side_list_of_split_has_five_lines_and_those_that_cannot_work_are_grey() {
        let list = side(Side::Split, &known());
        let found: Vec<(&str, &str)> = list
            .iter()
            .map(|line| (line.says.as_str(), line.key.as_str()))
            .collect();
        let wanted = [
            ("Up", "⌘⇧↑"),
            ("Down", "⌘⇧↓"),
            ("Left", "⌘⇧←"),
            ("Right", "⌘⇧→"),
            ("Virtual", "⌘B"),
        ];
        assert_eq!(found, wanted);
        assert!(grey(&list).is_empty());
        assert_eq!(list[0].act, Some(Act::Command(Command::Split(Toward::Up))));
        assert_eq!(list[4].act, Some(Act::Command(Command::NewVirtual)));
        // A direction where a split stands, and a virtual one on anything but a split.
        let taken = Known {
            taken: vec![Toward::Down, Toward::Right],
            whose: Whose::Main,
            ..known()
        };
        assert_eq!(
            grey(&side(Side::Split, &taken)),
            ["Down", "Right", "Virtual"]
        );
        assert!(grey(&lines(&taken)).is_empty(), "the line of Split works");
    }

    #[test]
    fn copy_is_grey_without_selected_text_and_make_virtual_and_close_all_without_a_terminal() {
        let without = Known {
            has_text: false,
            ..known()
        };
        assert_eq!(grey(&lines(&without)), ["Copy"]);
        let hidden = Known {
            place: Place::Nothing,
            terminals: Terminals::Hidden,
            ..known()
        };
        assert!(grey(&lines(&hidden)).contains(&"Make virtual"));
        assert!(!grey(&lines(&hidden)).contains(&"Close all"));
        let none = Known {
            terminals: Terminals::None,
            ..hidden
        };
        assert!(grey(&lines(&none)).contains(&"Close all"));
    }

    #[test]
    fn on_the_front_and_on_an_outline_what_needs_a_terminal_is_grey() {
        let front = Known {
            place: Place::Nothing,
            whose: Whose::Alone,
            has_text: false,
            ..known()
        };
        let list = lines(&front);
        let wanted = [
            "Split",
            "Click through",
            "Copy",
            "Paste",
            "Save the text",
            "Palette",
            "Color",
            "Close this terminal",
        ];
        assert_eq!(grey(&list), wanted);
        // A grey line with a side list still shows that it has one, and opens none.
        assert_eq!(list[1].side, Some(Side::Split));
        let cursor = Cursor::default();
        let Outcome::Stays(first) = step(&cursor, Nav::Down, &front, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(first.lit, Some(Act::Command(Command::NewWindow)));
        let Outcome::Stays(second) = step(&first, Nav::Down, &front, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(
            second.lit,
            Some(Act::Command(Command::MakeVirtual)),
            "past Split, which is grey here"
        );
        let Outcome::Stays(third) = step(&second, Nav::Down, &front, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(third.lit, Some(Act::Command(Command::NewTerminal)));
    }

    #[test]
    fn on_a_picture_every_line_is_there_and_a_window_of_its_own_is_for_a_main_terminal() {
        let main = Known {
            place: Place::Picture,
            whose: Whose::Main,
            has_text: false,
            taken: vec![Toward::Right],
            ..known()
        };
        assert_eq!(grey(&lines(&main)), ["Copy"]);
        assert_eq!(grey(&side(Side::Split, &main)), ["Right", "Virtual"]);
        let with_text = Known {
            has_text: true,
            ..main.clone()
        };
        assert!(grey(&lines(&with_text)).is_empty());
        // The picture of a split, in a drum that goes through the splits of a place.
        let split = Known {
            whose: Whose::Split,
            ..with_text
        };
        assert_eq!(grey(&lines(&split)), ["New window"]);
    }

    #[test]
    fn the_colours_have_their_names_a_dot_and_a_mark_at_the_one_in_use() {
        let list = side(Side::Colour, &known());
        assert_eq!(
            says(&list),
            ["Cyan", "Green", "Amber", "Pink", "Lime", "White"]
        );
        let dots: Vec<Option<Colour>> = list.iter().map(|line| line.dot).collect();
        assert_eq!(dots, COLOURS.map(Some));
        let marks: Vec<Option<bool>> = list.iter().map(|line| line.in_use).collect();
        let first = [true, false, false, false, false, false].map(Some);
        assert_eq!(marks, first);
        assert_eq!(list[2].act, Some(Act::Letters(COLOURS[2])));
        // The mark moves with a choice, and a colour of the settings that is none of the six shows its code.
        let own = [Colour::hex(0x12_34_56), COLOURS[3]];
        let other = Known {
            colours: &own,
            letters: Some(COLOURS[3]),
            ..known()
        };
        let list = side(Side::Colour, &other);
        assert_eq!(says(&list), ["#123456", "Pink"]);
        let marks: Vec<Option<bool>> = list.iter().map(|line| line.in_use).collect();
        assert_eq!(marks, [Some(false), Some(true)]);
        // A list of one colour has one line; the terminal of a picture in another colour has no mark.
        let one = Known {
            colours: &own[..1],
            letters: None,
            ..known()
        };
        let list = side(Side::Colour, &one);
        assert_eq!((list.len(), list[0].in_use), (1, Some(false)));
    }

    #[test]
    fn every_palette_stands_once_by_its_name_with_a_mark_at_the_one_in_use() {
        let list = side(Side::Palette, &known());
        let mut distinct: Vec<Palette> = Vec::new();
        for (_, palette) in Palette::ALL {
            if !distinct.contains(palette) {
                distinct.push(*palette);
            }
        }
        assert_eq!(list.len(), distinct.len());
        let acts: Vec<Option<Act>> = list.iter().map(|line| line.act.clone()).collect();
        let wanted: Vec<Option<Act>> = distinct
            .iter()
            .map(|palette| Some(Act::Palette(*palette)))
            .collect();
        assert_eq!(acts, wanted);
        let marked = list.iter().filter(|line| line.in_use == Some(true)).count();
        assert_eq!((marked, list[0].in_use), (1, Some(true)));
        assert!(list.iter().all(|line| line.dot.is_none()));
        // A name of the settings becomes words with capitals.
        let first = distinct[0];
        let name = palette_name(first);
        assert!(
            name.starts_with(|first: char| first.is_ascii_uppercase()),
            "{name}"
        );
        assert!(!name.contains('_'), "{name}");
        assert_eq!(name.to_lowercase().replace(' ', "_"), first.name());
    }

    #[test]
    fn four_hundred_days_are_all_reached_by_the_wheel_and_by_the_arrows() {
        let history = days(400);
        let with = Known {
            history: &history,
            ..known()
        };
        let all = |turned| TurnedList {
            count: 401,
            fixed: 1,
            room: 10,
            turned,
        };
        let mut turned = 0;
        let mut seen = vec![false; 401];
        // A line at a time: it is at its end after fewer turns than it has lines.
        for _ in 0..401 {
            let now = all(turned).shown();
            (now.first..now.first + now.count).for_each(|line| seen[line] = true);
            turned = all(turned).further(1);
        }
        assert_eq!(all(turned).further(1), turned, "it stops at its last line");
        assert_eq!(seen.iter().filter(|seen| **seen).count(), 400);
        // The arrow down goes through the folder and all days, and the list follows the lit line.
        let mut cursor = Cursor {
            lit: Some(Act::Side(Side::History)),
            ..Cursor::default()
        };
        let Outcome::Stays(opened) = step(&cursor, Nav::Right, &with, &low()) else {
            panic!("the side list opens");
        };
        assert_eq!(opened.side, Some(Side::History));
        assert_eq!(opened.lit, Some(Act::Folder(None)), "its first line is lit");
        cursor = opened;
        for day in 0..400 {
            let Outcome::Stays(next) = step(&cursor, Nav::Down, &with, &low()) else {
                panic!("the menu stays open");
            };
            assert_eq!(next.lit, Some(Act::Folder(Some(format!("day {day}")))));
            let now = all(next.turned).shown();
            let line = day + 1;
            assert!((now.first..now.first + now.count).contains(&line), "{day}");
            cursor = next;
        }
        assert_eq!(cursor.turned, 391, "at its last line");
        // One more goes around to the folder, which stays in its place, and up from there to the oldest day.
        let Outcome::Stays(around) = step(&cursor, Nav::Down, &with, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(around.lit, Some(Act::Folder(None)));
        let Outcome::Stays(back) = step(&around, Nav::Up, &with, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(back.lit, Some(Act::Folder(Some("day 399".to_owned()))));
        assert_eq!(back.turned, 391);
    }

    #[test]
    fn the_arrows_go_through_the_lines_and_pass_over_the_grey_ones() {
        let without = Known {
            has_text: false,
            ..known()
        };
        let mut cursor = Cursor::default();
        let mut lit = Vec::new();
        for _ in 0..16 {
            let Outcome::Stays(next) = step(&cursor, Nav::Down, &without, &low()) else {
                panic!("the menu stays open");
            };
            lit.push(next.lit.clone().unwrap());
            cursor = next;
        }
        let wanted = [
            Act::Command(Command::NewWindow),
            Act::Side(Side::Split),
            Act::Command(Command::MakeVirtual),
            Act::Command(Command::FlipClickThrough),
            Act::Command(Command::Paste),
            Act::Command(Command::Save),
            Act::Side(Side::Palette),
            Act::Side(Side::Colour),
            Act::Command(Command::NewTerminal),
            Act::Command(Command::Settings),
            Act::Command(Command::Close),
            Act::Command(Command::MakeVirtualAll),
            Act::Command(Command::CloseAll),
            Act::Side(Side::History),
            Act::Command(Command::ControlRemotely),
            Act::Command(Command::NewWindow),
        ];
        assert_eq!(lit, wanted, "around, past Copy");
        let Outcome::Stays(up) = step(&Cursor::default(), Nav::Up, &without, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(
            up.lit,
            Some(Act::Command(Command::ControlRemotely)),
            "from nothing, the last"
        );
    }

    #[test]
    fn control_remotely_brings_a_code_and_has_a_side_list_once_a_phone_is_paired() {
        let brings = Act::Command(Command::ControlRemotely);
        let line = &lines(&known())[15];
        assert_eq!((line.act.clone(), line.side), (Some(brings.clone()), None));
        for (is_on, turns) in [(true, "Turn off"), (false, "Turn on")] {
            let phones = phones(is_on, &["Galaxy S24"]);
            let with = Known {
                phones: &phones,
                ..known()
            };
            let line = &lines(&with)[15];
            assert_eq!(line.says, "Control remotely");
            assert_eq!(
                (line.act.clone(), line.side),
                (Some(brings.clone()), Some(Side::Phone))
            );
            assert_eq!(side_of(&brings, &with), Some(Side::Phone));
            let list = side(Side::Phone, &with);
            assert_eq!(says(&list), ["New code", turns, "Remove Galaxy S24"]);
            assert_eq!(list[0].act, Some(brings.clone()));
            // Where the list takes the place of the menu, a click can only open it.
            let narrow = Known {
                lists: Lists::InPlace,
                ..with
            };
            assert_eq!(lines(&narrow)[15].act, Some(Act::Side(Side::Phone)));
            let listed = listed(Side::Phone, &narrow);
            assert_eq!(says(&listed)[..2], ["Control remotely", "New code"]);
        }
    }

    #[test]
    fn each_of_many_phones_is_removed_by_its_name_and_all_at_once() {
        let phones = phones(true, &["Galaxy S24", "Tab S9"]);
        let with = Known {
            phones: &phones,
            ..known()
        };
        let list = side(Side::Phone, &with);
        let names = [
            "New code",
            "Turn off",
            "Remove Galaxy S24",
            "Remove Tab S9",
            "Remove all",
        ];
        assert_eq!(says(&list), names);
        let keys: Vec<&str> = list.iter().map(|line| line.key.as_str()).collect();
        assert_eq!(keys, ["", "", "connected", "", ""]);
        let acts: Vec<Option<Act>> = list[2..].iter().map(|line| line.act.clone()).collect();
        let command = |command| Some(Act::Command(command));
        assert_eq!(
            acts,
            [
                command(Command::Wireless(AirOrder::Remove(1))),
                command(Command::Wireless(AirOrder::Remove(2))),
                command(Command::Wireless(AirOrder::RemoveAll))
            ]
        );
        assert_eq!(rows(Side::Phone, &with, list.len()).seams, [2]);
    }

    #[test]
    fn on_control_remotely_return_brings_a_code_and_the_arrow_opens_its_list() {
        let brings = Act::Command(Command::ControlRemotely);
        let phones = phones(true, &["Galaxy S24"]);
        let with = Known {
            phones: &phones,
            ..known()
        };
        let on_line = Cursor {
            lit: Some(brings.clone()),
            ..Cursor::default()
        };
        // Lit by an arrow, and by the mouse, which has opened the list.
        let by_mouse = Cursor {
            lit: Some(Act::Side(Side::Phone)),
            side: Some(Side::Phone),
            ..Cursor::default()
        };
        for lit in [&on_line, &by_mouse] {
            assert_eq!(
                step(lit, Nav::Return, &with, &low()),
                Outcome::Does(brings.clone())
            );
        }
        let Outcome::Stays(open) = step(&on_line, Nav::Right, &with, &low()) else {
            panic!("the side list opens");
        };
        assert_eq!((open.side, &open.lit), (Some(Side::Phone), &on_line.lit));
        let Outcome::Stays(off) = step(&open, Nav::Down, &with, &low()) else {
            panic!("the menu stays open");
        };
        assert_eq!(
            off.lit,
            Some(Act::Command(Command::Wireless(AirOrder::Off)))
        );
        assert_eq!(
            step(&off, Nav::Left, &with, &low()),
            Outcome::Stays(on_line.clone())
        );
        // Without a phone there is no list to open.
        assert_eq!(
            step(&on_line, Nav::Right, &known(), &low()),
            Outcome::Passes
        );
    }

    #[test]
    fn right_and_return_open_a_side_list_and_left_and_escape_close_it() {
        let on_split = Cursor {
            lit: Some(Act::Side(Side::Split)),
            ..Cursor::default()
        };
        let taken = Known {
            taken: vec![Toward::Up],
            ..known()
        };
        for key in [Nav::Right, Nav::Return] {
            let Outcome::Stays(open) = step(&on_split, key, &taken, &low()) else {
                panic!("the side list opens");
            };
            assert_eq!(open.side, Some(Side::Split), "{key:?}");
            let down = Act::Command(Command::Split(Toward::Down));
            assert_eq!(open.lit, Some(down), "its first line that is not grey");
            // In it the arrows go through its lines.
            let Outcome::Stays(next) = step(&open, Nav::Down, &taken, &low()) else {
                panic!("the menu stays open");
            };
            assert_eq!(next.lit, Some(Act::Command(Command::Split(Toward::Left))));
            assert_eq!(next.side, Some(Side::Split));
            // Return does the lit line, and the menu closes.
            let does = step(&next, Nav::Return, &taken, &low());
            assert_eq!(
                does,
                Outcome::Does(Act::Command(Command::Split(Toward::Left)))
            );
            for back in [Nav::Left, Nav::Escape] {
                assert_eq!(
                    step(&next, back, &taken, &low()),
                    Outcome::Stays(on_split.clone())
                );
            }
        }
        // With no side list open: Esc closes the menu, Return does the lit line, and other keys go on.
        assert_eq!(
            step(&on_split, Nav::Escape, &taken, &low()),
            Outcome::Closes
        );
        assert_eq!(step(&on_split, Nav::Left, &taken, &low()), Outcome::Passes);
        let on_copy = Cursor {
            lit: Some(Act::Command(Command::Copy)),
            ..Cursor::default()
        };
        assert_eq!(step(&on_copy, Nav::Right, &taken, &low()), Outcome::Passes);
        let does = Outcome::Does(Act::Command(Command::Copy));
        assert_eq!(step(&on_copy, Nav::Return, &taken, &low()), does);
        assert_eq!(
            step(&Cursor::default(), Nav::Return, &taken, &low()),
            Outcome::Passes
        );
    }

    #[test]
    fn a_side_list_with_grey_lines_alone_opens_and_keeps_its_own_line_lit() {
        let reading = [Line::grey("Reading the folder")];
        let with = Known {
            history: &reading,
            ..known()
        };
        let on_history = Cursor {
            lit: Some(Act::Side(Side::History)),
            ..Cursor::default()
        };
        let Outcome::Stays(open) = step(&on_history, Nav::Right, &with, &low()) else {
            panic!("the side list opens");
        };
        assert_eq!(open.side, Some(Side::History));
        assert_eq!(open.lit, Some(Act::Side(Side::History)));
        assert_eq!(
            step(&open, Nav::Down, &with, &low()),
            Outcome::Stays(open.clone())
        );
        assert_eq!(side(Side::History, &with), reading);
    }
}
