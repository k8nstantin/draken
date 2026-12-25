//! The menu of a terminal, and the question before something closes: a head, and lines to click.

use crate::commands::Command;
use crate::config::Kind;
use crate::control::{OFF, ON};
use crate::look::Theme;
use crate::parts::Side;
use crate::shape::OneOf;
use crate::sheet::{
    Act, Piece, Reply, Sheet, Shows, chosen, letters_in, middle, width_of, wrapped,
};
use crate::theme::Colour;
use crate::units::measure;

/// The height of a line in points. constant: the look of the menu, as of all measures below.
const LINE: f32 = 34.0;
/// The room of the colours and of the monsters on top of the menu, in points.
const COLOURS: f32 = 42.0; // constant: see `LINE`
/// The room of the monsters under the colours, in points.
const MONSTERS: f32 = 46.0; // constant: see `LINE`
/// The room of one theme beside a line that splits, in points.
const THEME: f32 = 26.0; // constant: see `LINE`
/// The room left and right of the letters, in points.
const SIDE: f32 = 16.0; // constant: see `LINE`
/// The room between the lines and the edge, in points.
const EDGE: f32 = 6.0; // constant: see `LINE`
/// The side of the square of a colour, in points.
const PATCH: f32 = 18.0; // constant: see `LINE`

/// One line: what it says, the key that does the same, and what it does. One that does nothing now is faint.
struct Line {
    says: &'static str,
    key: &'static str,
    act: Option<Act>,
}

impl Line {
    /// The side it splits on, if it does: the themes stand beside it.
    const fn side(&self) -> Option<Side> {
        match self.act {
            Some(Act::Command(Command::Split(side))) => Some(side),
            _ => None,
        }
    }
}

/// The lines of the menu.
const LINES: [(&str, &str, Command); 13] = [
    ("Copy", "⌘C", Command::Copy),
    ("Paste", "⌘V", Command::Paste),
    ("Split left  ←", "⌘⇧←", Command::Split(Side::Left)),
    ("Split right →", "⌘D", Command::Split(Side::Right)),
    ("Split up    ↑", "⌘⇧↑", Command::Split(Side::Up)),
    ("Split down  ↓", "⌘⇧↓", Command::Split(Side::Down)),
    ("Make this split virtual", "⌘B", Command::MakeVirtual),
    ("New window", "⌘N", Command::NewWindow),
    ("New terminal", "⌘T", Command::NewTerminal),
    ("Save the text", "⌘S", Command::Save),
    ("Click through", ON, Command::FlipClickThrough),
    ("Settings", "⌘,", Command::Settings),
    ("Close this split", "⌘W", Command::Close),
];
/// What the last line says in the terminal itself.
const ALONE: &str = "Close this terminal"; // constant: see `LINES`

/// The answers to the question.
static ANSWERS: [Line; 3] = [
    Line {
        says: "Yes, save it",
        key: "Y",
        act: Some(Act::Answer(Reply::Yes)),
    },
    Line {
        says: "No, throw it away",
        key: "N",
        act: Some(Act::Answer(Reply::No)),
    },
    Line {
        says: "Keep it open",
        key: "Esc",
        act: Some(Act::Answer(Reply::Stay)),
    },
];

/// Where the menu opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Menu {
    /// Under a monster, whose left bottom is there.
    Under([f32; 2]),
    /// At the mouse, which is there.
    Mouse([f32; 2]),
}

/// What the menu offers.
#[derive(Debug, Clone)]
pub struct Offer<'a> {
    /// The colours on top.
    pub colours: &'a [Colour],
    /// The themes a split can begin with.
    pub themes: Vec<Theme>,
    /// Whether text is selected, so that there is something to copy.
    pub has_text: bool,
    /// Whether it is the menu of a split, and not of the terminal itself.
    pub is_split: bool,
    /// Whether a click with Cmd goes through the glass.
    pub click_through: bool,
}

/// What a sheet is drawn with, and what it stands in.
#[derive(Debug, Clone, Copy)]
pub struct Ground {
    /// The window without its edge: left, top, width and height in pixels.
    pub inside: [f32; 4],
    /// Where the strip at the top ends, which stays free where there is room.
    pub strip: f32,
    /// How many pixels a point has.
    pub scale: f32,
    /// A cell of Draken's own letters in pixels.
    pub cell: [f32; 2],
    /// The colour of its lines and letters.
    pub ink: Colour,
}

/// Which way an arrow leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// To the line above.
    Up,
    /// To the line below.
    Down,
}

/// The lines as they are now.
fn lines_of(offer: &Offer<'_>) -> [Line; 13] {
    LINES.map(|(says, key, command)| {
        let is_faint = (command == Command::Copy && !offer.has_text)
            || (command == Command::MakeVirtual && !offer.is_split);
        let is_alone = command == Command::Close && !offer.is_split;
        let is_off = command == Command::FlipClickThrough && !offer.click_through;
        Line {
            says: if is_alone { ALONE } else { says },
            key: if is_off { OFF } else { key },
            act: (!is_faint).then_some(Act::Command(command)),
        }
    })
}

/// What the arrows lead to, from nothing or from what is lit. They pass over a line that is faint, and go from a theme
/// as from the line it stands beside.
#[must_use]
pub fn step(lit: Option<&Act>, way: Way, offer: &Offer<'_>) -> Option<Act> {
    let acts = lines_of(offer).into_iter().filter_map(|line| line.act);
    let mut acts: Vec<Act> = acts.collect();
    if way == Way::Up {
        acts.reverse();
    }
    let line = lit.map(|lit| {
        if let Act::Split(side, _) = lit {
            Act::Command(Command::Split(*side))
        } else {
            lit.clone()
        }
    });
    let at = line.and_then(|line| acts.iter().position(|act| *act == line));
    let next = at.and_then(|at| acts.get(at + 1));
    next.or(acts.first()).cloned()
}

/// Whether this lights up under the mouse: a line does, and a theme beside one.
#[must_use]
pub const fn lights_up(act: &Act) -> bool {
    matches!(act, Act::Command(_) | Act::Split(..) | Act::Answer(_))
}

/// The menu: the colours, the monsters, and the lines. In a low window all of it is lower.
#[must_use]
pub fn menu(menu: Menu, ground: Ground, offer: &Offer<'_>, lit: Option<&Act>) -> Sheet {
    let Ground {
        inside: [_, _, most_wide, most_high],
        scale,
        cell,
        ink,
        ..
    } = ground;
    let lines = lines_of(offer);
    let whole = (COLOURS + MONSTERS + LINE * measure(lines.len()) + EDGE) * scale;
    let unit = scale * (most_high / whole).min(1.0);
    // A key has three letters at most, and there is room for two more before it.
    let widest = lines.iter().map(|line| {
        let themes = line.side().map_or(0, |_| offer.themes.len());
        width_of(line.says, cell[0]) + THEME * scale * measure(themes)
    });
    let widest = widest.fold(0.0, f32::max) + 5.0 * cell[0];
    let wide = (widest + 2.0 * SIDE * scale).min(most_wide);
    // As high as its lines, and in a lower window as high as that: said so, that no rounding makes it higher.
    let mut sheet = Sheet::new(menu.place([wide, whole.min(most_high)], ground), ink);
    let [left, top, ..] = sheet.place;
    let (left, inner) = (left + SIDE * scale, wide - 2.0 * SIDE * scale);
    colours(&mut sheet, [left, top, inner], unit, (offer.colours, ink));
    let kinds = Kind::ALL.iter();
    let kinds: Vec<_> = kinds
        .map(|(_, kind)| (*kind, ink, Act::Monster(*kind)))
        .collect();
    let place = [left, top + COLOURS * unit, inner, (MONSTERS - EDGE) * unit];
    monsters(&mut sheet, place, &kinds, lit);
    let below = top + (COLOURS + MONSTERS) * unit;
    let high = LINE * unit;
    put_lines(&mut sheet, &lines, (below, high), ground, lit);
    for (at, line) in lines.iter().enumerate() {
        let Some(side) = line.side() else { continue };
        let from = left + width_of(line.says, cell[0]) + cell[0];
        let to = left + inner - 4.0 * cell[0];
        let place = [from, below + measure(at) * high, (to - from).max(0.0), high];
        let themes = offer.themes.iter();
        let themes: Vec<_> = themes
            .map(|theme| (theme.monster, theme.letters, Act::Split(side, *theme)))
            .collect();
        monsters(&mut sheet, place, &themes, lit);
    }
    sheet
}

/// The colours side by side, each with the same share of the width; the one in use has a white frame.
fn colours(
    sheet: &mut Sheet,
    [left, top, wide]: [f32; 3],
    unit: f32,
    (all, ink): (&[Colour], Colour),
) {
    let each = wide / measure(all.len().max(1));
    let small = (PATCH * unit).min(each * 0.8);
    for (place, colour) in all.iter().enumerate() {
        let x = left + each * measure(place);
        let at = [
            x + (each - small) / 2.0,
            middle(top + EDGE * unit, COLOURS * unit - EDGE * unit, small),
        ];
        let patch = [at[0], at[1], small, small];
        sheet.put(patch, Shows::Patch(*colour));
        if *colour == ink {
            sheet.put(grown(patch, 3.0 * unit), Shows::Frame(Colour::WHITE));
        }
        sheet.pieces.push(Piece {
            place: [x, top, each, COLOURS * unit],
            shows: Shows::Fill(*colour, 0),
            act: Some(Act::Letters(*colour)),
        });
    }
}

/// Monsters side by side, each with the same share of the width; the lit one has a white frame.
fn monsters(
    sheet: &mut Sheet,
    [left, top, wide, high]: [f32; 4],
    all: &[(Kind, Colour, Act)],
    lit: Option<&Act>,
) {
    let each = wide / measure(all.len().max(1));
    for (at, (kind, ink, act)) in all.iter().enumerate() {
        let place = [left + each * measure(at), top, each, high];
        sheet.pieces.push(Piece {
            place,
            shows: Shows::Face(*kind, *ink),
            act: Some(act.clone()),
        });
        if lit == Some(act) {
            sheet.put(place, Shows::Frame(Colour::WHITE));
        }
    }
}

/// The question in the middle of the window, with its answers.
#[must_use]
pub fn question(text: &str, ground: Ground, lit: Option<&Act>) -> Sheet {
    let Ground {
        inside: [from, above, most_wide, most_high],
        scale,
        cell,
        ink,
        ..
    } = ground;
    let sides = 2.0 * SIDE * scale;
    let wide = (width_of(text, cell[0]) + sides).min(most_wide);
    let rows = wrapped(text, letters_in(wide - sides, cell[0]));
    let head = measure(rows.len()) * cell[1] + 2.0 * EDGE * scale;
    let room = (most_high - head - EDGE * scale) / measure(ANSWERS.len());
    let each = (LINE * scale).min(room.max(1.0));
    let high = head + each * measure(ANSWERS.len()) + EDGE * scale;
    let at = [
        from + (most_wide - wide) / 2.0,
        above + (most_high - high) / 2.0,
    ];
    let mut sheet = Sheet::new(held(at, [wide, high], ground), ink);
    let [left, top, ..] = sheet.place;
    for (place, row) in rows.into_iter().enumerate() {
        let y = top + EDGE * scale + measure(place) * cell[1];
        let place = [left + SIDE * scale, y, width_of(&row, cell[0]), cell[1]];
        sheet.put(place, Shows::Text(row, Colour::WHITE));
    }
    put_lines(&mut sheet, &ANSWERS, (top + head, each), ground, lit);
    sheet
}

/// Lines to click, from a height on, each so high. The lit one is filled.
fn put_lines(
    sheet: &mut Sheet,
    all: &[Line],
    (from, high): (f32, f32),
    ground: Ground,
    lit: Option<&Act>,
) {
    let [left, _, wide, _] = sheet.place;
    let Ground {
        scale, cell, ink, ..
    } = ground;
    let edge = EDGE * scale;
    for (place, Line { says, key, act }) in all.iter().enumerate() {
        let is_lit = act.as_ref().is_some_and(|act| lit == Some(act));
        let y = from + measure(place) * high;
        sheet.pieces.push(Piece {
            place: [left + edge, y, wide - 2.0 * edge, high],
            shows: Shows::Fill(chosen(ink), if is_lit { 255 } else { 0 }),
            act: act.clone(),
        });
        let ink = match act {
            Some(_) if is_lit => Colour::WHITE,
            Some(_) => ink,
            None => chosen(ink),
        };
        let at = middle(y, high, cell[1]);
        let from = left + SIDE * scale;
        let to = left + wide - SIDE * scale - width_of(key, cell[0]);
        for (x, text) in [(from, *says), (to, *key)] {
            let place = [x.round(), at, width_of(text, cell[0]), cell[1]];
            sheet.put(place, Shows::Text(text.to_owned(), ink));
        }
    }
}

/// A place grown on all sides.
#[must_use]
pub fn grown([left, top, wide, high]: [f32; 4], by: f32) -> [f32; 4] {
    [left - by, top - by, wide + 2.0 * by, high + 2.0 * by]
}

impl Menu {
    /// Where the menu lies when it has this size: under the monster, or right of the mouse and below it. Where there is
    /// no room for that it lies left of the mouse, or above it.
    fn place(self, size: [f32; 2], ground: Ground) -> [f32; 4] {
        let [left, top, most_wide, most_high] = ground.inside;
        let beside = |at: f32, long: f32, end: f32| {
            if at + long > end { at - long } else { at }
        };
        let [wide, high] = size;
        let at = match self {
            Self::Under(at) => at,
            Self::Mouse([x, y]) => [
                beside(x, wide, left + most_wide),
                beside(y, high, top + most_high),
            ],
        };
        held(at, size, ground)
    }
}

/// A sheet of this size at a place, moved so that all of it is inside the edge of the window, and below the strip if it can be.
fn held([x, y]: [f32; 2], [wide, high]: [f32; 2], ground: Ground) -> [f32; 4] {
    let [left, top, most_wide, most_high] = ground.inside;
    let hold =
        |at: f32, long: f32, [from, room]: [f32; 2]| at.min(from + room - long).max(from).round();
    [
        hold(x, wide, [left, most_wide]),
        hold(y.max(ground.strip), high, [top, most_high]),
        wide,
        high,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::themes;

    const COLOURS: [Colour; 6] = [
        Colour::hex(0x4f_d8_ff),
        Colour::hex(0x00_ff_41),
        Colour::hex(0xff_b0_00),
        Colour::hex(0xff_4f_a3),
        Colour::hex(0xb9_ff_00),
        Colour::WHITE,
    ];

    fn ground([width, height]: [f32; 2]) -> Ground {
        Ground {
            inside: [0.0, 0.0, width, height],
            strip: 56.0,
            scale: 2.0,
            cell: [16.0, 32.0],
            ink: Colour::hex(0x4f_d8_ff),
        }
    }

    /// What the menu of a split offers while text is selected.
    fn offer() -> Offer<'static> {
        Offer {
            colours: &COLOURS,
            themes: themes(&COLOURS, &[Kind::Slime, Kind::Squid]),
            has_text: true,
            is_split: true,
            click_through: true,
        }
    }

    /// The lines fourteen arrows lead to, one after the other.
    fn through(offer: &Offer<'_>, way: Way) -> Vec<Command> {
        let mut lit = None;
        let all = (0..14).map(|_| {
            lit = step(lit.as_ref(), way, offer);
            let Some(Act::Command(command)) = &lit else {
                panic!("no line is lit");
            };
            *command
        });
        all.collect()
    }

    /// Letters may stand over the edge of a line that is lower than they are; nothing else leaves the window.
    fn assert_inside(sheet: &Sheet, window: [f32; 2]) {
        for piece in &sheet.pieces {
            let [left, top, wide, high] = piece.place;
            let is_text = matches!(piece.shows, Shows::Text(..));
            let more = if is_text { 16.0 } else { 0.5 };
            assert!(left >= -0.5 && top >= -0.5, "{window:?} {piece:?}");
            assert!(left + wide <= window[0] + more, "{window:?} {piece:?}");
            assert!(top + high <= window[1] + more, "{window:?} {piece:?}");
        }
    }

    #[test]
    fn it_is_whole_inside_the_window_wherever_it_opens() {
        for window in [[480.0, 240.0], [1_600.0, 1_000.0]] {
            let ground = ground(window);
            for at in [[0.0, 0.0], [window[0], 0.0], window, [-50.0, 9e9]] {
                for opens in [Menu::Under(at), Menu::Mouse(at)] {
                    let lit = Act::Command(Command::Save);
                    let sheet = menu(opens, ground, &offer(), Some(&lit));
                    assert_inside(&sheet, window);
                }
            }
            let text = "Save the text before it closes?";
            assert_inside(&question(text, ground, None), window);
        }
    }

    #[test]
    fn at_the_mouse_it_goes_to_the_other_side_where_there_is_no_room() {
        let ground = ground([2_000.0, 1_800.0]);
        let place = |opens| menu(opens, ground, &offer(), None).place;
        let [.., wide, high] = place(Menu::Mouse([100.0, 200.0]));
        // 536 points of rows; the lines with the themes are the widest: 18 letters, 6 monsters and the sides.
        assert_eq!([wide, high], [664.0, 1_072.0]);
        for (at, left_top) in [
            ([100.0, 200.0], [100.0, 200.0]),
            ([1_900.0, 200.0], [1_236.0, 200.0]),
            ([100.0, 1_700.0], [100.0, 628.0]),
            ([1_900.0, 1_700.0], [1_236.0, 628.0]),
            ([100.0, 10.0], [100.0, 56.0]),
        ] {
            assert_eq!(place(Menu::Mouse(at))[..2], left_top, "{at:?}");
        }
        // Under a monster it is only moved, so that it stays there.
        assert_eq!(place(Menu::Under([1_900.0, 56.0]))[..2], [1_336.0, 56.0]);
    }

    #[test]
    fn the_arrows_go_around_and_pass_over_what_is_faint() {
        let mut wanted = vec![
            Command::Copy,
            Command::Paste,
            Command::Split(Side::Left),
            Command::Split(Side::Right),
            Command::Split(Side::Up),
            Command::Split(Side::Down),
            Command::MakeVirtual,
            Command::NewWindow,
            Command::NewTerminal,
            Command::Save,
            Command::FlipClickThrough,
            Command::Settings,
            Command::Close,
            Command::Copy,
        ];
        assert_eq!(through(&offer(), Way::Down), wanted);
        wanted.reverse();
        assert_eq!(through(&offer(), Way::Up)[..13], wanted[1..]);
        let without = Offer {
            has_text: false,
            ..offer()
        };
        let without = through(&without, Way::Down);
        assert_eq!(without[..2], [Command::Paste, Command::Split(Side::Left)]);
        assert_eq!(without[12], Command::Paste, "around, past Copy");
        let terminal = Offer {
            is_split: false,
            ..offer()
        };
        let lines = through(&terminal, Way::Down);
        assert_eq!(lines[6], Command::NewWindow, "past what only a split can");
        let last = |offer: &Offer<'_>| lines_of(offer)[12].says;
        assert_eq!(last(&offer()), "Close this split");
        assert_eq!(last(&terminal), "Close this terminal");
    }

    #[test]
    fn from_a_theme_the_arrows_go_on_from_its_line() {
        let offer = offer();
        let to = |side, way| step(Some(&Act::Split(side, offer.themes[3])), way, &offer);
        let line = |command| Some(Act::Command(command));
        assert_eq!(to(Side::Left, Way::Up), line(Command::Paste));
        assert_eq!(to(Side::Left, Way::Down), line(Command::Split(Side::Right)));
        assert_eq!(to(Side::Down, Way::Up), line(Command::Split(Side::Up)));
        assert_eq!(to(Side::Down, Way::Down), line(Command::MakeVirtual));
    }

    #[test]
    fn the_line_of_the_switch_says_whether_it_is_on() {
        let key = |offer: &Offer<'_>| {
            let lines = lines_of(offer);
            let says: Vec<_> = lines.iter().map(|line| line.says).collect();
            assert_eq!(says[9..12], ["Save the text", "Click through", "Settings"]);
            assert_eq!(lines.len(), 13);
            lines[10].key
        };
        assert_eq!(key(&offer()), "on");
        let off = Offer {
            click_through: false,
            ..offer()
        };
        assert_eq!(key(&off), "off");
    }
}
