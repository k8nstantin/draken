//! The menu: a plain list of lines, and a list beside a line that has more. Both are laid out as one sheet, inside
//! the ground it is given.

use crate::cluster::Toward;
use crate::lines::{COUNT, Cursor, Known, Line, SEAMS, Shown, TurnedList, fixed, lines, side};
use crate::sheet::{Act, Piece, Plate, Sheet, Shows, Side, middle, width_of};
use crate::theme::Colour;
use crate::units::{floor, measure};

/// The height of a line in points. constant: the look of the menu, as of all measures below.
const LINE: f32 = 30.0;
/// The room of the thin line between two groups, in points.
const SEAM: f32 = 12.0; // constant: see `LINE`
/// The room left and right of the letters, in points.
const SIDE: f32 = 16.0; // constant: see `LINE`
/// The room between the lines and the edge, in points.
const EDGE: f32 = 5.0; // constant: see `LINE`
/// The room of a key right of what a line says, in letters: a key has three, and two are free before it.
const KEY: f32 = 5.0; // constant: see `LINE`
/// The room between what a line of a side list says and what stands at its right end, in letters.
const BETWEEN: f32 = 3.0; // constant: see `LINE`
/// The room of a mark or of a dot before a name, in letters.
const BEFORE: f32 = 2.0; // constant: see `LINE`
/// The width and the height of an arrow head, in widths of a letter.
const HEAD: [f32; 2] = [0.5, 1.0]; // constant: see `LINE`

/// What the menu and its side lists lie on, the same wherever the menu opens and never the colour of a terminal.
/// constant: the grey of the clickable sample 5, by the operator's word of 2026-12-28, as of all colours below.
pub const PLATE: Plate = Plate {
    ground: Colour::hex(0x0b_12_1c),
    solid: 245,
    line: Colour::hex(0x46_60_8a),
};
/// The colour of what a line says. constant: see `PLATE`.
pub const LETTERS: Colour = Colour::hex(0xdf_e9_f2);
/// The colour of a key, of an arrow head and of what stands at the right end of a line. constant: see `PLATE`.
pub const FAINT: Colour = Colour::hex(0xa9_b9_ca);
/// The ground of the lit line, whose letters are white. constant: see `PLATE`.
pub const LIT: Colour = Colour::hex(0x002d_4064);
/// The colour of the thin line between two groups. constant: see `PLATE`.
pub const THIN: Colour = Colour::hex(0x33_41_5a);
/// The colour of a grey line: a third of the way from the ground to a line that works. constant: see `PLATE`.
pub const GREY: Colour = Colour::hex(0x51_59_63);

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

/// Whether this lights up under the mouse: a line of the menu or of a side list does, and an answer.
#[must_use]
pub const fn lights_up(act: &Act) -> bool {
    matches!(
        act,
        Act::Command(_)
            | Act::Answer(_)
            | Act::Letters(_)
            | Act::Palette(_)
            | Act::Bring(_)
            | Act::Side(_)
            | Act::Folder(_)
    )
}

/// A point of the menu in pixels. In a window that is lower than the menu all of it is smaller.
fn unit(ground: Ground) -> f32 {
    let whole = LINE * measure(COUNT) + SEAM * measure(SEAMS.len()) + 2.0 * EDGE;
    ground.scale * (ground.inside[3] / (whole * ground.scale)).min(1.0)
}

/// How many lines of a side list the ground has room for. A list with more is as high as the window, and is turned.
#[must_use]
pub fn room(ground: Ground, of: Side) -> usize {
    let unit = unit(ground);
    let seam = if fixed(of) > 0 { SEAM } else { 0.0 };
    let free = ground.inside[3] - (2.0 * EDGE + seam) * unit;
    // A window that is lower than the menu has room for 17 lines exactly: no rounding may take one of them.
    floor(free / (LINE * unit) + 0.001).max(1)
}

/// What stands before the names of a list.
#[derive(Clone, Copy)]
struct Before {
    marks: bool,
    dots: bool,
}

impl Before {
    fn of(list: &[Line]) -> Self {
        Self {
            marks: list.iter().any(|line| line.in_use.is_some()),
            dots: list.iter().any(|line| line.dot.is_some()),
        }
    }

    /// The room of both in letters.
    fn letters(self) -> f32 {
        BEFORE * (f32::from(u8::from(self.marks)) + f32::from(u8::from(self.dots)))
    }
}

/// The menu: its lines with a thin line between the groups, and the side list that is open. It opens right of a point
/// and below it; where there is no room for that it lies left of the point, or above it.
#[must_use]
pub fn menu(at: [f32; 2], ground: Ground, known: &Known<'_>, cursor: &Cursor) -> Sheet {
    let Ground {
        inside: [_, _, most_wide, most_high],
        scale,
        cell,
        ..
    } = ground;
    let all = lines(known);
    let unit = unit(ground);
    let longest = all.iter().map(|line| width_of(&line.says, cell[0]));
    let widest = longest.fold(0.0, f32::max) + KEY * cell[0];
    let wide = (widest + 2.0 * SIDE * scale).min(most_wide);
    let seams = SEAM * measure(SEAMS.len());
    let whole = (LINE * measure(all.len()) + seams + 2.0 * EDGE) * scale;
    // As high as its lines, and in a lower window as high as that: said so, that no rounding makes it higher.
    let place = beside(at, [wide, whole.min(most_high)], ground);
    let mut sheet = Sheet::on(place, PLATE);
    let [left, top, ..] = place;
    let mut y = top + EDGE * unit;
    let mut open = None;
    let before = Before::of(&all);
    for (at, line) in all.iter().enumerate() {
        let row = [left, y, wide, LINE * unit];
        let is_open = line.act.is_some() && line.side.is_some() && line.side == cursor.side;
        let is_lit = is_open || (line.act.is_some() && line.act == cursor.lit);
        put_line(&mut sheet, line, row, ground, (is_lit, before));
        if is_open {
            open = line.side.map(|side| (side, row));
        }
        y += LINE * unit;
        if SEAMS.contains(&(at + 1)) {
            put_seam(&mut sheet, [left, y, wide, SEAM * unit], ground);
            y += SEAM * unit;
        }
    }
    if let Some((side, row)) = open {
        put_side(&mut sheet, (side, row), (ground, unit), known, cursor);
    }
    sheet
}

/// The colour of what a line says and of what stands at its right end: white while it is lit, and both grey on a line
/// that does nothing.
const fn inks(line: &Line, is_lit: bool) -> [Colour; 2] {
    match (&line.act, is_lit) {
        (Some(_), true) => [Colour::WHITE; 2],
        (Some(_), false) => [LETTERS, FAINT],
        (None, _) => [GREY; 2],
    }
}

/// One line in its row: its ground, which is filled while it is lit, the mark and the dot before its name, what it
/// says, and at its right end its key or the arrow head of its side list. A grey line does nothing.
fn put_line(
    sheet: &mut Sheet,
    line: &Line,
    [left, y, wide, high]: [f32; 4],
    ground: Ground,
    (is_lit, before): (bool, Before),
) {
    let Ground { scale, cell, .. } = ground;
    let edge = EDGE * scale;
    sheet.pieces.push(Piece {
        place: [left + edge, y, wide - 2.0 * edge, high],
        shows: Shows::Fill(LIT, if is_lit { 255 } else { 0 }),
        act: Some(line.act.clone().unwrap_or(Act::Nothing)),
    });
    let [ink, faint] = inks(line, is_lit);
    let small = [(left + SIDE * scale).round(), middle(y, high, cell[0])];
    let mut x = small[0];
    if before.marks {
        if line.in_use == Some(true) {
            sheet.put([x, small[1], cell[0], cell[0]], Shows::Mark(ink));
        }
        x += BEFORE * cell[0];
    }
    if before.dots {
        if let Some(dot) = line.dot {
            sheet.put([x, small[1], cell[0], cell[0]], Shows::Dot(dot));
        }
        x += BEFORE * cell[0];
    }
    let at = middle(y, high, cell[1]);
    let end = left + wide - SIDE * scale;
    let key = (end - width_of(&line.key, cell[0])).round();
    for (x, text, ink) in [(x, &line.says, ink), (key, &line.key, faint)] {
        if !text.is_empty() {
            let place = [x, at, width_of(text, cell[0]), cell[1]];
            sheet.put(place, Shows::Text(text.clone(), ink));
        }
    }
    if line.side.is_some() {
        let [head_wide, head_high] = HEAD.map(|part| (part * cell[0]).round());
        let place = [
            (end - head_wide).round(),
            middle(y, high, head_high),
            head_wide,
            head_high,
        ];
        sheet.put(place, Shows::Head(Toward::Right, faint));
    }
}

/// The thin line between two groups, in the middle of its room.
fn put_seam(sheet: &mut Sheet, [left, y, wide, high]: [f32; 4], ground: Ground) {
    let scale = ground.scale;
    let inset = SIDE * scale / 2.0;
    let place = [
        left + inset,
        middle(y, high, scale),
        wide - 2.0 * inset,
        scale,
    ];
    sheet.put(place, Shows::Fill(THIN, 255));
}

/// An arrow head in the middle of a strip: more lines are there, above or below.
fn put_more(sheet: &mut Sheet, [left, y, wide, high]: [f32; 4], ground: Ground, toward: Toward) {
    let cell = ground.cell;
    // It lies on its side here: as wide as the other one is high, and no higher than its strip.
    let head_wide = (HEAD[1] * cell[0]).round();
    let head_high = (HEAD[0] * cell[0]).round().min(high);
    let place = [
        (left + (wide - head_wide) / 2.0).round(),
        middle(y, high, head_high),
        head_wide,
        head_high,
    ];
    sheet.put(place, Shows::Head(toward, FAINT));
}

/// How wide the letters of a side list are: what stands before the names, the longest name, and the longest of what
/// stands at the right end with some room before it.
fn wide_of(list: &[Line], letter: f32) -> f32 {
    let longest = |of: fn(&Line) -> &String| {
        let all = list.iter().map(|line| width_of(of(line), letter));
        all.fold(0.0, f32::max)
    };
    let (says, key) = (longest(|line| &line.says), longest(|line| &line.key));
    let between = if key > 0.0 { BETWEEN * letter } else { 0.0 };
    Before::of(list).letters() * letter + says + between + key
}

/// Which lines of a side list of so many show on this ground.
fn in_sight(count: usize, open: Side, ground: Ground, cursor: &Cursor) -> Shown {
    let turned = TurnedList {
        count,
        fixed: fixed(open).min(count),
        room: room(ground, open),
        turned: cursor.turned,
    };
    turned.shown()
}

/// Where a side list of this size stands: right of the row of its line, left of it where there is no room, and all
/// of it inside the window.
fn beside_row(row: [f32; 4], [wide, high]: [f32; 2], ground: Ground) -> [f32; 4] {
    let [from, _, most_wide, _] = ground.inside;
    let right = row[0] + row[2];
    let x = if right + wide > from + most_wide {
        row[0] - wide
    } else {
        right
    };
    held([x, row[1] - EDGE * unit(ground)], [wide, high], ground)
}

/// The side list beside the row of its line: right of it, left of it where there is no room, and all of it inside
/// the window. One with more lines than the window has room for is as high as the window; of its lines those show
/// that it is turned to, under the ones that stay in their place, and an arrow head tells where it goes on.
fn put_side(
    sheet: &mut Sheet,
    (open, row): (Side, [f32; 4]),
    (ground, unit): (Ground, f32),
    known: &Known<'_>,
    cursor: &Cursor,
) {
    let Ground {
        inside: [_, _, most_wide, most_high],
        scale,
        cell,
        ..
    } = ground;
    let list = side(open, known);
    let fixed = fixed(open).min(list.len());
    let room = room(ground, open);
    let now = in_sight(list.len(), open, ground, cursor);
    let has_seam = fixed > 0 && list.len() > fixed;
    let before = Before::of(&list);
    let wide = (wide_of(&list, cell[0]) + 2.0 * SIDE * scale).min(most_wide);
    let seam = if has_seam { SEAM * unit } else { 0.0 };
    let lines = LINE * unit * measure(fixed + now.count);
    let high = if list.len() > room {
        most_high
    } else {
        (lines + seam + 2.0 * EDGE * unit).min(most_high)
    };
    let place = beside_row(row, [wide, high], ground);
    sheet.lay_beside(place, PLATE);
    let [left, top, ..] = place;
    let mut y = top + EDGE * unit;
    if now.above && !has_seam {
        put_more(sheet, [left, top, wide, EDGE * unit], ground, Toward::Up);
    }
    let first = list.iter().take(fixed);
    let rest = list.iter().skip(now.first).take(now.count);
    for (at, line) in first.chain(rest).enumerate() {
        if at == fixed && has_seam {
            let strip = [left, y, wide, seam];
            if now.above {
                put_more(sheet, strip, ground, Toward::Up);
            } else {
                put_seam(sheet, strip, ground);
            }
            y += seam;
        }
        let is_lit = line.act.is_some() && line.act == cursor.lit;
        put_line(
            sheet,
            line,
            [left, y, wide, LINE * unit],
            ground,
            (is_lit, before),
        );
        y += LINE * unit;
    }
    if now.below {
        let strip = [left, top + high - EDGE * unit, wide, EDGE * unit];
        put_more(sheet, strip, ground, Toward::Down);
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
#[must_use]
pub fn held([x, y]: [f32; 2], [wide, high]: [f32; 2], ground: Ground) -> [f32; 4] {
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
    use crate::commands::Command;
    use crate::lines::{Place, Terminals, Whose};
    use crate::shape::OneOf;
    use crate::theme::Palette;

    const COLOURS: [Colour; 6] = [
        Colour::hex(0x4f_d8_ff),
        Colour::hex(0x00_ff_41),
        Colour::hex(0xff_b0_00),
        Colour::hex(0xff_4f_a3),
        Colour::hex(0xb9_ff_00),
        Colour::WHITE,
    ];
    /// A window of 600 x 400 points, and one of the usual size, in pixels.
    const WINDOWS: [[f32; 2]; 2] = [[1_200.0, 800.0], [2_000.0, 1_800.0]];
    const SIDES: [Side; 4] = [Side::Split, Side::Palette, Side::Colour, Side::History];

    fn ground([width, height]: [f32; 2]) -> Ground {
        Ground {
            inside: [0.0, 0.0, width, height],
            strip: 56.0,
            scale: 2.0,
            cell: [16.0, 32.0],
            ink: Colour::hex(0x4f_d8_ff),
        }
    }

    /// What is known on a split while text is selected.
    fn known() -> Known<'static> {
        Known {
            place: Place::Terminal,
            has_text: true,
            whose: Whose::Split,
            taken: Vec::new(),
            click_through: true,
            colours: &COLOURS,
            letters: Some(COLOURS[1]),
            palette: Some(Palette::ALL[0].1),
            terminals: Terminals::Displayed,
            any_displayed: true,
            virtuals: Vec::new(),
            history: &[],
        }
    }

    fn days(count: usize) -> Vec<Line> {
        let folder = Line::does("~/draken", Act::Folder(None)).keyed("400 days");
        let day = |day: usize| {
            let name = format!("2026-{day:04}");
            Line::does(&name, Act::Folder(Some(name.clone()))).keyed("18 files")
        };
        std::iter::once(folder).chain((0..count).map(day)).collect()
    }

    fn open(of: Side) -> Cursor {
        Cursor {
            lit: Some(Act::Side(of)),
            side: Some(of),
            turned: 0,
        }
    }

    fn texts(sheet: &Sheet) -> Vec<&str> {
        let texts = sheet.pieces.iter().filter_map(|piece| {
            if let Shows::Text(text, _) = &piece.shows {
                Some(text.as_str())
            } else {
                None
            }
        });
        texts.collect()
    }

    fn heads(sheet: &Sheet) -> Vec<(Toward, [f32; 4])> {
        let heads = sheet.pieces.iter().filter_map(|piece| {
            if let Shows::Head(toward, _) = piece.shows {
                Some((toward, piece.place))
            } else {
                None
            }
        });
        heads.collect()
    }

    /// The rows of the lines that can be clicked, the grey ones too, in their order.
    fn rows(sheet: &Sheet) -> Vec<[f32; 4]> {
        let rows = sheet
            .pieces
            .iter()
            .filter(|piece| piece.act.is_some() && matches!(piece.shows, Shows::Fill(_, 0 | 255)));
        rows.map(|piece| piece.place).collect()
    }

    /// Letters may stand over the edge of a line that is lower than they are; nothing else leaves the window, and
    /// every piece lies on one of the two grounds.
    fn assert_inside(sheet: &Sheet, window: [f32; 2]) {
        for piece in &sheet.pieces {
            let [left, top, wide, high] = piece.place;
            let is_text = matches!(piece.shows, Shows::Text(..));
            let more = if is_text { 16.0 } else { 0.5 };
            assert!(left >= -0.5 && top >= -0.5, "{window:?} {piece:?}");
            assert!(left + wide <= window[0] + more, "{window:?} {piece:?}");
            assert!(top + high <= window[1] + more, "{window:?} {piece:?}");
            let middle = [left + wide / 2.0, top + high / 2.0];
            assert!(sheet.holds(middle) || is_text, "{window:?} {piece:?}");
        }
    }

    #[test]
    fn the_menu_and_each_side_list_are_whole_inside_the_window_wherever_it_opens() {
        let history = days(400);
        let with = Known {
            history: &history,
            ..known()
        };
        for window in WINDOWS {
            let ground = ground(window);
            for at in [[0.0, 0.0], [window[0], 0.0], window, [-50.0, 9e9]] {
                assert_inside(&menu(at, ground, &with, &Cursor::default()), window);
                for of in SIDES {
                    let sheet = menu(at, ground, &with, &open(of));
                    assert!(sheet.also.is_some(), "{of:?}");
                    assert_inside(&sheet, window);
                }
            }
        }
    }

    #[test]
    fn at_the_mouse_it_goes_to_the_other_side_where_there_is_no_room() {
        let ground = ground([2_000.0, 1_800.0]);
        let place = |at| menu(at, ground, &known(), &Cursor::default()).place;
        let [.., wide, high] = place([100.0, 200.0]);
        // 520 points of lines; the widest has 16 letters, and with 5 more and the sides that are 200 points.
        assert_eq!([wide, high], [400.0, 1_040.0]);
        for (at, left_top) in [
            ([100.0, 200.0], [100.0, 200.0]),
            ([1_900.0, 200.0], [1_500.0, 200.0]),
            ([100.0, 1_700.0], [100.0, 660.0]),
            ([1_900.0, 1_700.0], [1_500.0, 660.0]),
            ([100.0, 10.0], [100.0, 56.0]),
        ] {
            assert_eq!(place(at)[..2], left_top, "{at:?}");
        }
    }

    #[test]
    fn it_wears_the_same_grey_whatever_the_colour_of_the_terminal_and_the_question_does_not() {
        let cyan = ground([2_000.0, 1_800.0]);
        let pink = Ground {
            ink: Colour::hex(0xff_4f_a3),
            ..cyan
        };
        for cursor in [Cursor::default(), open(Side::Split), open(Side::Colour)] {
            let sheet = menu([100.0, 200.0], pink, &known(), &cursor);
            assert_eq!(sheet, menu([100.0, 200.0], cyan, &known(), &cursor));
        }
        let sheet = menu([100.0, 200.0], pink, &known(), &open(Side::Split));
        let plate = [
            Shows::Fill(PLATE.ground, PLATE.solid),
            Shows::Frame(PLATE.line),
        ];
        assert_eq!(sheet.pieces[0].shows, plate[0]);
        assert_eq!(sheet.pieces[1].shows, plate[1]);
        // The side list lies on the same plate.
        let beside = sheet
            .pieces
            .iter()
            .filter(|one| Some(one.place) == sheet.also);
        let beside: Vec<Shows> = beside.map(|one| one.shows.clone()).collect();
        assert_eq!(beside, plate);
        // Six thin lines: five of the menu, and one before Virtual in the side list.
        let thin = sheet
            .pieces
            .iter()
            .filter(|piece| piece.act.is_none() && matches!(piece.shows, Shows::Fill(_, 255)));
        let thin: Vec<Shows> = thin.map(|piece| piece.shows.clone()).collect();
        assert_eq!(thin, vec![Shows::Fill(THIN, 255); 6]);
        // The line whose side list is open is lit: white on its ground, and its arrow head too.
        let lit = sheet.pieces.iter().filter(|piece| piece.act.is_some());
        let lit: Vec<&Piece> = lit
            .filter(|piece| matches!(piece.shows, Shows::Fill(_, 255)))
            .collect();
        assert_eq!(lit.len(), 1);
        assert_eq!(lit[0].shows, Shows::Fill(LIT, 255));
        let heads: Vec<Colour> = sheet
            .pieces
            .iter()
            .filter_map(|piece| match piece.shows {
                Shows::Head(_, ink) => Some(ink),
                Shows::Fill(..)
                | Shows::Patch(_)
                | Shows::Frame(_)
                | Shows::Text(..)
                | Shows::Face(..)
                | Shows::Mark(_)
                | Shows::Dot(_) => None,
            })
            .collect();
        assert_eq!(heads, [Colour::WHITE, FAINT, FAINT, FAINT]);
        // The question before something closes keeps the colour of the terminal.
        let asked = crate::question::question("Save the text?", pink, None);
        assert_eq!(asked.pieces[1].shows, Shows::Frame(pink.ink));
    }

    #[test]
    fn it_has_fifteen_lines_with_a_thin_line_after_five_of_them_and_four_arrow_heads() {
        let sheet = menu(
            [100.0, 200.0],
            ground([2_000.0, 1_800.0]),
            &known(),
            &Cursor::default(),
        );
        let rows = rows(&sheet);
        assert_eq!(rows.len(), 15);
        // Each line is 30 points high, and after the 4th, 7th, 9th, 10th and 13th the next one begins 12 lower.
        let tops: Vec<f32> = rows.iter().map(|row| row[1] - 200.0).collect();
        let gaps: Vec<f32> = tops.windows(2).map(|two| two[1] - two[0]).collect();
        let wanted = [
            60.0, 60.0, 60.0, 84.0, 60.0, 60.0, 84.0, 60.0, 84.0, 84.0, 60.0, 60.0, 60.0, 84.0,
        ];
        assert_eq!((tops[0], gaps), (10.0, wanted.to_vec()));
        let thin = sheet
            .pieces
            .iter()
            .filter(|piece| piece.act.is_none() && matches!(piece.shows, Shows::Fill(_, 255)));
        let thin: Vec<[f32; 4]> = thin.map(|piece| piece.place).collect();
        assert_eq!(thin.len(), 5);
        assert!(thin.iter().all(|line| line[3] == 2.0 && line[2] == 368.0));
        assert_eq!(
            thin[0][1] - 200.0,
            10.0 + 240.0 + 11.0,
            "in the middle of its room"
        );
        // An arrow head stands at the right end of the four lines that have a side list, and no colour on top.
        let heads = heads(&sheet);
        let at: Vec<usize> = heads
            .iter()
            .map(|(_, head)| {
                rows.iter()
                    .position(|row| row[1] < head[1] && head[1] < row[1] + row[3])
            })
            .map(Option::unwrap)
            .collect();
        assert_eq!(at, [1, 7, 8, 14]);
        assert!(heads.iter().all(|(toward, head)| {
            *toward == Toward::Right && head[0] + head[2] == 100.0 + 400.0 - 32.0
        }));
        let other = |piece: &Piece| {
            matches!(
                piece.shows,
                Shows::Patch(_) | Shows::Dot(_) | Shows::Mark(_)
            )
        };
        assert!(!sheet.pieces.iter().any(other));
        assert_eq!(sheet.also, None);
    }

    #[test]
    fn a_grey_line_is_fainter_and_a_click_on_it_reaches_nothing() {
        let front = Known {
            place: Place::Nothing,
            ..known()
        };
        let lit = Cursor {
            lit: Some(Act::Command(Command::Settings)),
            ..Cursor::default()
        };
        let sheet = menu([100.0, 200.0], ground([2_000.0, 1_800.0]), &front, &lit);
        let ink = |says: &str| {
            let mut all = sheet.pieces.iter().filter_map(|piece| match &piece.shows {
                Shows::Text(text, ink) if text == says => Some(*ink),
                Shows::Text(..)
                | Shows::Fill(..)
                | Shows::Patch(_)
                | Shows::Frame(_)
                | Shows::Face(..)
                | Shows::Head(..)
                | Shows::Mark(_)
                | Shows::Dot(_) => None,
            });
            all.next().unwrap()
        };
        assert_eq!(ink("New tab"), LETTERS);
        assert_eq!(ink("⌘T"), FAINT, "a key is fainter than its line");
        assert_eq!(ink("Settings"), Colour::WHITE, "the lit one");
        assert_eq!(ink("⌘,"), Colour::WHITE, "and its key");
        assert_eq!(ink("Paste"), GREY);
        assert_eq!(ink("Paste"), ink("⌘V"));
        let acts: Vec<Act> = sheet
            .pieces
            .iter()
            .filter_map(|piece| piece.act.clone())
            .collect();
        assert_eq!(acts.iter().filter(|act| **act == Act::Nothing).count(), 8);
        // A grey Split opens no list, also when it is said to be open.
        let sheet = menu(
            [100.0, 200.0],
            ground([2_000.0, 1_800.0]),
            &front,
            &open(Side::Split),
        );
        assert_eq!(sheet.also, None);
        assert!(!texts(&sheet).contains(&"Virtual"));
        let filled = sheet
            .pieces
            .iter()
            .filter(|piece| piece.act.is_some() && matches!(piece.shows, Shows::Fill(_, 255)));
        assert_eq!(filled.count(), 0);
    }

    #[test]
    fn a_side_list_stands_right_of_its_line_and_left_of_it_at_the_right_edge() {
        let ground = ground([2_000.0, 1_800.0]);
        let sheet = menu([100.0, 200.0], ground, &known(), &open(Side::Split));
        let line = rows(&sheet)[1];
        let also = sheet.also.unwrap();
        // Its longest line has 7 letters and a key of 3, with 3 between them, and the sides: 13 x 16 + 64. It is as
        // high as its five lines, the thin line before Virtual and its two edges: 300 + 24 + 20.
        assert_eq!(also, [500.0, line[1] - 10.0, 272.0, 344.0]);
        assert_eq!(rows(&sheet).len(), 15 + 5);
        assert_eq!(
            rows(&sheet)[15][1],
            line[1],
            "its first line beside the one that opens it"
        );
        let wanted = [
            "Up",
            "⌘⇧↑",
            "Down",
            "⌘⇧↓",
            "Left",
            "⌘⇧←",
            "Right",
            "⌘⇧→",
            "Virtual",
            "⌘B",
        ];
        assert_eq!(texts(&sheet)[24..], wanted);
        // The line that has it open is filled as a lit one.
        let filled: Vec<&Piece> = sheet
            .pieces
            .iter()
            .filter(|piece| piece.act.is_some() && matches!(piece.shows, Shows::Fill(_, 255)))
            .collect();
        assert_eq!(filled.len(), 1);
        assert_eq!(filled[0].act, Some(Act::Side(Side::Split)));
        // At the right edge there is no room for it: it stands left of the menu.
        let sheet = menu([1_900.0, 200.0], ground, &known(), &open(Side::Split));
        assert_eq!(sheet.place[0], 1_500.0);
        assert_eq!(sheet.also.unwrap()[..2], [1_500.0 - 272.0, line[1] - 10.0]);
        // Near the lower edge it is moved up as far as it must be.
        let sheet = menu([100.0, 1_700.0], ground, &known(), &open(Side::History));
        let [_, top, _, high] = sheet.also.unwrap();
        assert!(top + high <= 1_800.0);
        // The ground of the side list keeps a click from the menu below it.
        let sheet = menu(
            [0.0, 0.0],
            self::ground([420.0, 1_800.0]),
            &known(),
            &open(Side::Split),
        );
        let [left, top, ..] = sheet.also.unwrap();
        assert_eq!(sheet.at([left + 3.0, top + 3.0]), Some(&Act::Nothing));
    }

    #[test]
    fn the_colours_have_a_dot_each_and_a_mark_stands_before_the_one_in_use() {
        let ground = ground([2_000.0, 1_800.0]);
        let sheet = menu([100.0, 200.0], ground, &known(), &open(Side::Colour));
        let dots: Vec<(Colour, [f32; 4])> = sheet
            .pieces
            .iter()
            .filter_map(|piece| {
                if let Shows::Dot(colour) = piece.shows {
                    Some((colour, piece.place))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(
            dots.iter().map(|(colour, _)| *colour).collect::<Vec<_>>(),
            COLOURS
        );
        let marks: Vec<[f32; 4]> = sheet
            .pieces
            .iter()
            .filter(|piece| matches!(piece.shows, Shows::Mark(_)))
            .map(|piece| piece.place)
            .collect();
        // The mark stands in the row of the second colour, which is in use, left of its dot, and the name right of it.
        assert_eq!(marks.len(), 1);
        let [left, ..] = sheet.also.unwrap();
        assert_eq!(marks[0][0], left + 32.0);
        assert_eq!(marks[0][1], dots[1].1[1]);
        assert!(
            dots.iter()
                .all(|(_, dot)| dot[0] == left + 32.0 + 32.0 && dot[2] == 16.0)
        );
        let names = ["Cyan", "Green", "Amber", "Pink", "Lime", "White"];
        assert_eq!(texts(&sheet)[24..], names);
        let name = sheet
            .pieces
            .iter()
            .find(|piece| matches!(&piece.shows, Shows::Text(text, _) if text == "Green"));
        assert_eq!(name.unwrap().place[0], left + 32.0 + 64.0);
        // The palettes have a mark and no dot.
        let sheet = menu([100.0, 200.0], ground, &known(), &open(Side::Palette));
        let count =
            |is: fn(&Shows) -> bool| sheet.pieces.iter().filter(|one| is(&one.shows)).count();
        assert_eq!(count(|shows| matches!(shows, Shows::Mark(_))), 1);
        assert_eq!(count(|shows| matches!(shows, Shows::Dot(_))), 0);
    }

    #[test]
    fn a_list_of_one_colour_has_one_line_and_one_of_thirty_is_turned_in_a_low_window() {
        let one = [Colour::hex(0x12_34_56)];
        let with = Known {
            colours: &one,
            ..known()
        };
        let usual = ground([2_000.0, 1_800.0]);
        let sheet = menu([100.0, 200.0], usual, &with, &open(Side::Colour));
        assert_eq!(texts(&sheet)[24..], ["#123456"]);
        assert_eq!(sheet.also.unwrap()[3], 80.0, "one line and its edges");
        // Thirty colours in a window of 400 points: the menu is smaller there, and its lines with it, so that
        // seventeen lines of the list have room, as in every window that is lower than the menu.
        let thirty: Vec<Colour> = (0..30).map(|at| Colour::hex(0x10_00_00 + at)).collect();
        let with = Known {
            colours: &thirty,
            ..known()
        };
        let low = ground([2_000.0, 800.0]);
        assert_eq!(room(low, Side::Colour), 17);
        assert_eq!(room(ground([2_000.0, 300.0]), Side::Colour), 17);
        assert_eq!(
            room(ground([2_000.0, 300.0]), Side::History),
            16,
            "less the thin line"
        );
        let names = |turned: usize| {
            let cursor = Cursor {
                turned,
                ..open(Side::Colour)
            };
            let sheet = menu([100.0, 0.0], low, &with, &cursor);
            assert_inside(&sheet, [2_000.0, 800.0]);
            assert_eq!(sheet.also.unwrap()[3], 800.0, "as high as the window");
            let shown: Vec<String> = texts(&sheet)[24..]
                .iter()
                .map(|text| (*text).to_owned())
                .collect();
            let more: Vec<Toward> = heads(&sheet)[4..]
                .iter()
                .map(|(toward, _)| *toward)
                .collect();
            (shown, more)
        };
        let code = |at: u32| Colour::hex(0x10_00_00 + at).code();
        let (first, more) = names(0);
        assert_eq!(first, (0..17).map(code).collect::<Vec<_>>());
        assert_eq!(more, [Toward::Down], "more are below");
        let (middle, more) = names(7);
        assert_eq!(middle, (7..24).map(code).collect::<Vec<_>>());
        assert_eq!(more, [Toward::Up, Toward::Down]);
        let (last, more) = names(13);
        assert_eq!(last, (13..30).map(code).collect::<Vec<_>>());
        assert_eq!(more, [Toward::Up], "it stops at its last line");
        assert_eq!(names(99), (last, more));
    }

    #[test]
    fn the_folder_of_the_history_stays_in_its_place_while_its_days_are_turned() {
        let history = days(400);
        let with = Known {
            history: &history,
            ..known()
        };
        let screen = ground([2_560.0, 1_700.0]);
        // 850 points: the folder, the thin line under it, and 27 days.
        assert_eq!(room(screen, Side::History), 27);
        let shown = |turned: usize| {
            let cursor = Cursor {
                turned,
                ..open(Side::History)
            };
            let sheet = menu([100.0, 200.0], screen, &with, &cursor);
            // Nine letters of a day, eight of what it holds, three between them, and the sides.
            assert_eq!(sheet.also.unwrap()[1..], [0.0, 384.0, 1_700.0]);
            assert!(sheet.pieces.len() < 200, "only what shows is laid out");
            let days: Vec<String> = texts(&sheet)[24..]
                .iter()
                .map(|text| (*text).to_owned())
                .collect();
            let more: Vec<(Toward, f32)> = heads(&sheet)[4..]
                .iter()
                .map(|(toward, head)| (*toward, head[1]))
                .collect();
            (days, more)
        };
        let (first, more) = shown(0);
        assert_eq!(
            first[..4],
            ["~/draken", "400 days", "2026-0000", "18 files"]
        );
        assert_eq!(first.len(), 2 * 27);
        assert_eq!(first[52], "2026-0025");
        assert_eq!(more.len(), 1);
        assert_eq!(more[0].0, Toward::Down);
        assert!(more[0].1 > 1_680.0, "at its lower edge");
        let (turned, more) = shown(100);
        assert_eq!(
            turned[..4],
            ["~/draken", "400 days", "2026-0100", "18 files"]
        );
        assert_eq!(more.len(), 2);
        // The upper one stands in the room of the thin line, under the folder.
        assert_eq!(more[0].0, Toward::Up);
        assert!(more[0].1 > 70.0 && more[0].1 < 94.0, "{more:?}");
        let (last, more) = shown(374);
        assert_eq!(last[52], "2026-0399");
        assert_eq!(more.len(), 1);
        assert_eq!(more[0].0, Toward::Up);
    }

    #[test]
    fn what_is_read_first_of_the_history_is_one_grey_line() {
        let screen = ground([2_560.0, 1_700.0]);
        // No thin line stands under it.
        let reading = [Line::grey("Reading the folder")];
        let with = Known {
            history: &reading,
            ..known()
        };
        let sheet = menu([100.0, 200.0], screen, &with, &open(Side::History));
        assert_eq!(texts(&sheet)[24..], ["Reading the folder"]);
        assert_eq!(sheet.also.unwrap()[3], 80.0);
    }

    #[test]
    fn in_a_window_that_is_lower_all_of_it_is_smaller() {
        let low = ground([1_200.0, 520.0]);
        assert!((unit(low) - 1.0).abs() < 1e-6, "half as high as it is");
        let sheet = menu([100.0, 0.0], low, &known(), &Cursor::default());
        assert_eq!(sheet.place, [100.0, 0.0, 400.0, 520.0]);
        let rows = rows(&sheet);
        assert_eq!(rows.len(), 15);
        assert!((rows[0][3] - 30.0).abs() < 1e-3);
        let last = rows[14];
        assert!((last[1] + last[3] - 515.0).abs() < 0.01, "{last:?}");
        assert!(
            (unit(ground([1_200.0, 4_000.0])) - 2.0).abs() < 1e-6,
            "never larger"
        );
        assert!(lights_up(&Act::Side(Side::Split)) && !lights_up(&Act::Nothing));
    }
}
