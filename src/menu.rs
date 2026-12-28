//! The menu of a terminal, and the question before something closes: a head, and lines to click.

use crate::cluster::Toward;
use crate::commands::Command;
use crate::control::{OFF, ON};
use crate::layout::grown;
use crate::sheet::{
    Act, Piece, Reply, Sheet, Shows, chosen, letters_in, middle, width_of, wrapped,
};
use crate::theme::Colour;
use crate::units::measure;

/// The height of a line in points. constant: the look of the menu, as of all measures below.
const LINE: f32 = 34.0;
/// The room of the colours on top of the menu, in points.
const COLOURS: f32 = 42.0; // constant: see `LINE`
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

/// The lines of the menu.
const LINES: [(&str, &str, Command); 13] = [
    ("Copy", "⌘C", Command::Copy),
    ("Paste", "⌘V", Command::Paste),
    ("Split up", "⌘⇧↑", Command::Split(Toward::Up)),
    ("Split down", "⌘⇧↓", Command::Split(Toward::Down)),
    ("Split left", "⌘⇧←", Command::Split(Toward::Left)),
    ("Split right", "⌘⇧→", Command::Split(Toward::Right)),
    ("New virtual split", "⌘B", Command::NewVirtual),
    ("New window", "⌘N", Command::NewWindow),
    ("New terminal", "⌘T", Command::NewTerminal),
    ("Save the text", "⌘S", Command::Save),
    ("Click through", ON, Command::FlipClickThrough),
    ("Settings", "⌘,", Command::Settings),
    ("Close this split", "⌘W", Command::Close),
];
/// What the last line says in a terminal without splits.
const ALONE: &str = "Close this terminal"; // constant: see `LINES`
/// What the last line says in the main terminal of a cluster.
const WHOLE: &str = "Close with all its splits"; // constant: see `LINES`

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

/// What the menu offers.
#[derive(Debug, Clone)]
pub struct Offer<'a> {
    /// The colours on top.
    pub colours: &'a [Colour],
    /// Whether text is selected, so that there is something to copy.
    pub has_text: bool,
    /// What its terminal is.
    pub whose: Whose,
    /// The directions in which a split stands already.
    pub taken: Vec<Toward>,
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
        let is_taken = |toward: &Toward| command == Command::Split(*toward);
        let is_faint = (command == Command::Copy && !offer.has_text)
            || (command == Command::NewVirtual && offer.whose != Whose::Split)
            || offer.taken.iter().any(is_taken);
        let closes = match offer.whose {
            Whose::Split => says,
            Whose::Main => WHOLE,
            Whose::Alone => ALONE,
        };
        let is_off = command == Command::FlipClickThrough && !offer.click_through;
        Line {
            says: if command == Command::Close {
                closes
            } else {
                says
            },
            key: if is_off { OFF } else { key },
            act: (!is_faint).then_some(Act::Command(command)),
        }
    })
}

/// What the arrows lead to, from nothing or from what is lit. They pass over a line that is faint.
#[must_use]
pub fn step(lit: Option<&Act>, way: Way, offer: &Offer<'_>) -> Option<Act> {
    let acts = lines_of(offer).into_iter().filter_map(|line| line.act);
    let mut acts: Vec<Act> = acts.collect();
    if way == Way::Up {
        acts.reverse();
    }
    let at = lit.and_then(|lit| acts.iter().position(|act| act == lit));
    let next = at.and_then(|at| acts.get(at + 1));
    next.or(acts.first()).cloned()
}

/// Whether this lights up under the mouse: a line does.
#[must_use]
pub const fn lights_up(act: &Act) -> bool {
    matches!(act, Act::Command(_) | Act::Answer(_))
}

/// The menu: the colours, and the lines. It opens right of a point and below it; where there is no room for that it lies
/// left of the point, or above it. In a low window all of it is lower.
#[must_use]
pub fn menu(at: [f32; 2], ground: Ground, offer: &Offer<'_>, lit: Option<&Act>) -> Sheet {
    let Ground {
        inside: [_, _, most_wide, most_high],
        scale,
        cell,
        ink,
        ..
    } = ground;
    let lines = lines_of(offer);
    let whole = (COLOURS + LINE * measure(lines.len()) + EDGE) * scale;
    let unit = scale * (most_high / whole).min(1.0);
    // A key has three letters, and there is room for two more before it.
    let longest = lines.iter().map(|line| width_of(line.says, cell[0]));
    let widest = longest.fold(0.0, f32::max) + 5.0 * cell[0];
    let wide = (widest + 2.0 * SIDE * scale).min(most_wide);
    // As high as its lines, and in a lower window as high as that: said so, that no rounding makes it higher.
    let place = beside(at, [wide, whole.min(most_high)], ground);
    let mut sheet = Sheet::new(place, ink);
    let [left, top, ..] = sheet.place;
    let (left, inner) = (left + SIDE * scale, wide - 2.0 * SIDE * scale);
    colours(&mut sheet, [left, top, inner], unit, (offer.colours, ink));
    let below = top + COLOURS * unit;
    put_lines(&mut sheet, &lines, (below, LINE * unit), ground, lit);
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

/// Where a sheet of this size lies that opens at the mouse.
fn beside([x, y]: [f32; 2], size: [f32; 2], ground: Ground) -> [f32; 4] {
    let [left, top, most_wide, most_high] = ground.inside;
    let on_a_side = |at: f32, long: f32, end: f32| {
        if at + long > end { at - long } else { at }
    };
    let [wide, high] = size;
    let at = [
        on_a_side(x, wide, left + most_wide),
        on_a_side(y, high, top + most_high),
    ];
    held(at, size, ground)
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

    /// What the menu offers in a split while text is selected.
    fn offer() -> Offer<'static> {
        Offer {
            colours: &COLOURS,
            has_text: true,
            whose: Whose::Split,
            taken: Vec::new(),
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
                let lit = Act::Command(Command::Save);
                let sheet = menu(at, ground, &offer(), Some(&lit));
                assert_inside(&sheet, window);
            }
            let text = "Save the text before it closes?";
            assert_inside(&question(text, ground, None), window);
        }
    }

    #[test]
    fn at_the_mouse_it_goes_to_the_other_side_where_there_is_no_room() {
        let ground = ground([2_000.0, 1_800.0]);
        let place = |at| menu(at, ground, &offer(), None).place;
        let [.., wide, high] = place([100.0, 200.0]);
        // 490 points of rows; the widest line has 17 letters, and with 5 more and the sides that are 208 points.
        assert_eq!([wide, high], [416.0, 980.0]);
        for (at, left_top) in [
            ([100.0, 200.0], [100.0, 200.0]),
            ([1_900.0, 200.0], [1_484.0, 200.0]),
            ([100.0, 1_700.0], [100.0, 720.0]),
            ([1_900.0, 1_700.0], [1_484.0, 720.0]),
            ([100.0, 10.0], [100.0, 56.0]),
        ] {
            assert_eq!(place(at)[..2], left_top, "{at:?}");
        }
    }

    #[test]
    fn the_arrows_go_around_and_pass_over_what_is_faint() {
        let mut wanted = vec![
            Command::Copy,
            Command::Paste,
            Command::Split(Toward::Up),
            Command::Split(Toward::Down),
            Command::Split(Toward::Left),
            Command::Split(Toward::Right),
            Command::NewVirtual,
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
        assert_eq!(without[..2], [Command::Paste, Command::Split(Toward::Up)]);
        assert_eq!(without[12], Command::Paste, "around, past Copy");
    }

    #[test]
    fn a_direction_that_is_taken_and_a_virtual_one_without_a_split_are_faint() {
        let faint = |offer: &Offer<'_>| -> Vec<&str> {
            let lines = lines_of(offer).into_iter();
            let faint = lines.filter(|line| line.act.is_none());
            faint.map(|line| line.says).collect()
        };
        assert!(faint(&offer()).is_empty());
        let taken = Offer {
            taken: vec![Toward::Down, Toward::Right],
            whose: Whose::Main,
            ..offer()
        };
        assert_eq!(
            faint(&taken),
            ["Split down", "Split right", "New virtual split"]
        );
    }

    #[test]
    fn the_last_line_says_what_closes() {
        for (whose, says) in [
            (Whose::Split, "Close this split"),
            (Whose::Main, "Close with all its splits"),
            (Whose::Alone, "Close this terminal"),
        ] {
            let lines = lines_of(&Offer { whose, ..offer() });
            assert_eq!(lines[12].says, says);
        }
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
