//! The menu: a plain list of lines, and a list beside a line that has more. Both are laid out as one sheet, inside
//! the ground it is given.

use crate::cluster::Toward;
use crate::lines::{BETWEEN, Cursor, Known, Line, lines, listed, menu_rows, rows};
use crate::menu_place::{EDGE, Laid, Lists, Rows, Stand};
pub use crate::menu_place::{Ground, held};
use crate::sheet::{Act, Piece, Plate, Sheet, Shows, Side, middle, width_of};
use crate::theme::Colour;
use crate::units::{floor, measure};

/// The room left and right of the letters, in points. constant: the look of the menu, as of all measures below.
const SIDE: f32 = 16.0;
/// How many letters a line of a side list has at most, with what stands before them and at its right end. constant: so
/// that the menu knows when it opens how much room its lists need beside it.
const WIDEST: usize = 36;
/// The room of a key right of what a line says, in letters: a key has three, and two are free before it.
const KEY: f32 = 5.0; // constant: see `SIDE`
/// The room of a mark or of a dot before a name, in letters.
const BEFORE: usize = 2; // constant: see `SIDE`
/// The width and the height of an arrow head, in widths of a letter.
const HEAD: [f32; 2] = [0.5, 1.0]; // constant: see `SIDE`

/// What the menu and its side lists lie on, the same wherever the menu opens and never the colour of a terminal.
/// constant: the grey of the clickable sample 5, by the operator's word of 2026-12-28, as of all colours below.
pub const PLATE: Plate = Plate {
    ground: Colour::hex(0x0b_12_1c),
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
            | Act::Back
            | Act::Folder(_)
    )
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
    fn letters(self) -> usize {
        BEFORE * (usize::from(self.marks) + usize::from(self.dots))
    }
}

/// Where the menu stands that opens at a point. No line of a side list has more letters than `WIDEST`, so that the
/// room it needs is known before any list is open.
#[must_use]
pub fn stand(at: [f32; 2], ground: Ground, known: &Known<'_>) -> Stand {
    let sides = 2.0 * SIDE * ground.scale;
    let all = lines(known);
    let longest = all.iter().map(|line| width_of(&line.says, ground.cell[0]));
    let widest = longest.fold(0.0, f32::max) + KEY * ground.cell[0];
    let list = measure(WIDEST) * ground.cell[0];
    Stand::new(at, ground, &menu_rows(), [widest + sides, list + sides])
}

/// The menu: its lines with a thin line between the groups, and the side list that is open, beside it or in its place.
#[must_use]
pub fn menu(stand: &Stand, known: &Known<'_>, cursor: &Cursor) -> Sheet {
    let all = lines(known);
    let works = |of: &Side| {
        let line = all.iter().find(|line| line.side == Some(*of));
        line.is_some_and(|line| line.act.is_some())
    };
    let open = cursor.side.filter(works);
    if let Some(of) = open.filter(|_| stand.lists == Lists::InPlace) {
        let (list, laid, place) = side_list(stand, (of, stand.place[1]), known, cursor);
        let mut sheet = Sheet::on(place, PLATE);
        put_lines(&mut sheet, place, (&list, &laid), stand, |line| {
            line.act == cursor.lit
        });
        return sheet;
    }
    let laid = stand.laid(&menu_rows(), cursor.menu);
    let mut sheet = Sheet::on(stand.place, PLATE);
    put_lines(&mut sheet, stand.place, (&all, &laid), stand, |line| {
        line.act == cursor.lit || (open.is_some() && line.side == open)
    });
    let row = laid.lines.iter().find(|(at, _)| {
        let line = all.get(*at);
        open.is_some() && line.is_some_and(|line| line.side == open)
    });
    if let (Some(of), Some((_, y))) = (open, row) {
        let at = stand.place[1] + y;
        let (list, laid, place) = side_list(stand, (of, at), known, cursor);
        sheet.lay_beside(place, PLATE);
        put_lines(&mut sheet, place, (&list, &laid), stand, |line| {
            line.act == cursor.lit
        });
    }
    sheet
}

/// A side list whose line in the menu begins at this height: its lines, how they are laid out, and where it stands.
fn side_list(
    stand: &Stand,
    (of, at): (Side, f32),
    known: &Known<'_>,
    cursor: &Cursor,
) -> (Vec<Line>, Laid, [f32; 4]) {
    let list = listed(of, known);
    let rows: Rows = rows(of, known, list.len());
    let laid = stand.laid(&rows, cursor.turned);
    let Ground {
        inside,
        scale,
        cell,
        ..
    } = stand.ground;
    // See history has all of its width from the start: what it holds is read after it has opened.
    let letters = if of == Side::History {
        WIDEST
    } else {
        letters_of(&list).min(WIDEST)
    };
    let wide = (measure(letters) * cell[0] + 2.0 * SIDE * scale).min(inside[2]);
    let place = stand.list(at, [wide, laid.high]);
    (list, laid, place)
}

/// The lines that show, in their places on the ground of their sheet, with the thin lines, and with an arrow head where
/// more lines are.
fn put_lines(
    sheet: &mut Sheet,
    [left, top, wide, _]: [f32; 4],
    (list, laid): (&[Line], &Laid),
    stand: &Stand,
    is_lit: impl Fn(&Line) -> bool,
) {
    let ground = stand.ground;
    let before = Before::of(list);
    for (at, y) in &laid.lines {
        if let Some(line) = list.get(*at) {
            let row = [left, top + y, wide, stand.line()];
            let is_lit = line.act.is_some() && is_lit(line);
            put_line(sheet, line, row, ground, (is_lit, before));
        }
    }
    for y in &laid.seams {
        put_seam(sheet, [left, top + y, wide, stand.seam()], ground);
    }
    for (strip, toward) in [(laid.above, Toward::Up), (laid.below, Toward::Down)] {
        if let Some([y, high]) = strip {
            put_more(sheet, [left, top + y, wide, high], ground, toward);
        }
    }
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
/// says, and at its right end its key or the arrow head of its side list, as far as there is room. A grey line does
/// nothing. The line that leads back to the menu has its arrow head before its name.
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
    let step = measure(BEFORE) * cell[0];
    let head = HEAD.map(|part| (part * cell[0]).round());
    if line.act == Some(Act::Back) {
        let place = [x, middle(y, high, head[1]), head[0], head[1]];
        sheet.put(place, Shows::Head(Toward::Left, faint));
        x += step;
    } else if before.marks {
        if line.in_use == Some(true) {
            sheet.put([x, small[1], cell[0], cell[0]], Shows::Mark(ink));
        }
        x += step;
    }
    if before.dots && line.act != Some(Act::Back) {
        if let Some(dot) = line.dot {
            sheet.put([x, small[1], cell[0], cell[0]], Shows::Dot(dot));
        }
        x += step;
    }
    let at = middle(y, high, cell[1]);
    let end = left + wide - SIDE * scale;
    // A row that is just wide enough loses no letter to a rounding.
    let (says, key) = line.in_letters(floor((end - x) / cell[0] + 0.01));
    let right = (end - width_of(&key, cell[0])).round();
    for (x, text, ink) in [(x, &says, ink), (right, &key, faint)] {
        if !text.is_empty() {
            let place = [x, at, width_of(text, cell[0]), cell[1]];
            sheet.put(place, Shows::Text(text.clone(), ink));
        }
    }
    if line.side.is_some() {
        let place = [
            (end - head[0]).round(),
            middle(y, high, head[1]),
            head[0],
            head[1],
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

/// How many letters the lines of a side list take: what stands before the names, the longest name, and the longest of
/// what stands at the right end with some room before it.
fn letters_of(list: &[Line]) -> usize {
    let longest = |of: fn(&Line) -> &String| {
        let all = list.iter().map(|line| of(line).chars().count());
        all.max().unwrap_or(0)
    };
    let (says, key) = (longest(|line| &line.says), longest(|line| &line.key));
    let between = if key > 0 { BETWEEN } else { 0 };
    // The arrow head that leads back stands where the marks do.
    let back = list.iter().find(|line| line.act == Some(Act::Back));
    let back = back.map_or(0, |line| BEFORE + line.says.chars().count());
    (Before::of(list).letters() + says + between + key).max(back)
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;
    use crate::commands::Command;
    use crate::lines::{Place, Terminals, Whose};
    use crate::phone::face::{Listed, Phones};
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
    /// One phone, which is connected. set-once: a constant holds no list.
    static PHONES: LazyLock<Phones> = LazyLock::new(|| Phones {
        is_on: true,
        all: vec![Listed {
            id: 1,
            name: "Galaxy S24".to_owned(),
            is_in: true,
        }],
    });
    const SIDES: [Side; 5] = [
        Side::Split,
        Side::Palette,
        Side::Colour,
        Side::Phone,
        Side::History,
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
            phones: &PHONES,
            lists: Lists::Beside,
        }
    }

    /// The menu that opened at a point, with this lit and open.
    fn menu(at: [f32; 2], ground: Ground, known: &Known<'_>, cursor: &Cursor) -> Sheet {
        let stand = stand(at, ground, known);
        let known = Known {
            lists: stand.lists,
            ..known.clone()
        };
        super::menu(&stand, &known, cursor)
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
            ..Cursor::default()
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
            .filter(|piece| piece.act.is_some() && matches!(piece.shows, Shows::Fill(LIT, _)));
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
    fn it_opens_at_the_mouse_and_leaves_room_for_its_widest_list_to_the_right() {
        let ground = ground([2_000.0, 1_800.0]);
        let place = |at| menu(at, ground, &known(), &Cursor::default()).place;
        let [.., wide, high] = place([100.0, 200.0]);
        // 550 points of lines; the widest has 16 letters, and with 5 more and the sides that are 200 points.
        assert_eq!([wide, high], [400.0, 1_100.0]);
        // A list has 36 letters and its sides at most: 320 points. So the menu begins 520 before the edge at the latest.
        for (at, left_top) in [
            ([100.0, 200.0], [100.0, 200.0]),
            ([960.0, 200.0], [960.0, 200.0]),
            ([1_000.0, 200.0], [960.0, 200.0]),
            ([1_900.0, 200.0], [960.0, 200.0]),
            ([100.0, 1_700.0], [100.0, 600.0]),
            ([1_900.0, 1_700.0], [960.0, 600.0]),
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
        let plate = [Shows::Plate(PLATE)];
        assert_eq!(sheet.pieces[0].shows, plate[0]);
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
            .filter(|piece| matches!(piece.shows, Shows::Fill(THIN, 255)));
        let thin: Vec<Shows> = thin.map(|piece| piece.shows.clone()).collect();
        assert_eq!(thin, vec![Shows::Fill(THIN, 255); 6]);
        // The line whose side list is open is lit: white on its ground, and its arrow head too.
        let lit = sheet.pieces.iter().filter(|piece| piece.act.is_some());
        let lit: Vec<&Piece> = lit
            .filter(|piece| matches!(piece.shows, Shows::Fill(LIT, 255)))
            .collect();
        assert_eq!(lit.len(), 1);
        assert_eq!(lit[0].shows, Shows::Fill(LIT, 255));
        let heads: Vec<Colour> = sheet
            .pieces
            .iter()
            .filter_map(|piece| match piece.shows {
                Shows::Head(_, ink) => Some(ink),
                Shows::Plate(_)
                | Shows::Fill(..)
                | Shows::Patch(_)
                | Shows::Frame(_)
                | Shows::Text(..)
                | Shows::Face(..)
                | Shows::Mark(_)
                | Shows::Dot(_) => None,
            })
            .collect();
        assert_eq!(heads, [Colour::WHITE, FAINT, FAINT, FAINT, FAINT]);
        // The question before something closes keeps the colour of the terminal.
        let asked = crate::question::question("Save the text?", pink, None);
        assert_eq!(asked.pieces[0].shows, Shows::Plate(Plate::of(pink.ink)));
    }

    #[test]
    fn it_has_sixteen_lines_with_a_thin_line_after_five_of_them_and_five_arrow_heads() {
        let sheet = menu(
            [100.0, 200.0],
            ground([2_000.0, 1_800.0]),
            &known(),
            &Cursor::default(),
        );
        let rows = rows(&sheet);
        assert_eq!(rows.len(), 16);
        // Each line is 30 points high, and after the 4th, 7th, 9th, 10th and 14th the next one begins 12 lower.
        let tops: Vec<f32> = rows.iter().map(|row| row[1] - 200.0).collect();
        let gaps: Vec<f32> = tops.windows(2).map(|two| two[1] - two[0]).collect();
        let wanted = [
            60.0, 60.0, 60.0, 84.0, 60.0, 60.0, 84.0, 60.0, 84.0, 84.0, 60.0, 60.0, 60.0, 84.0,
            60.0,
        ];
        assert_eq!((tops[0], gaps), (10.0, wanted.to_vec()));
        let thin = sheet
            .pieces
            .iter()
            .filter(|piece| matches!(piece.shows, Shows::Fill(THIN, 255)));
        let thin: Vec<[f32; 4]> = thin.map(|piece| piece.place).collect();
        assert_eq!(thin.len(), 5);
        assert!(thin.iter().all(|line| line[3] == 2.0 && line[2] == 368.0));
        assert_eq!(
            thin[0][1] - 200.0,
            10.0 + 240.0 + 11.0,
            "in the middle of its room"
        );
        // An arrow head stands at the right end of the five lines that have a side list, and no colour on top.
        let heads = heads(&sheet);
        let at: Vec<usize> = heads
            .iter()
            .map(|(_, head)| {
                rows.iter()
                    .position(|row| row[1] < head[1] && head[1] < row[1] + row[3])
            })
            .map(Option::unwrap)
            .collect();
        assert_eq!(at, [1, 7, 8, 14, 15]);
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
                | Shows::Plate(_)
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
            .filter(|piece| piece.act.is_some() && matches!(piece.shows, Shows::Fill(LIT, 255)));
        assert_eq!(filled.count(), 0);
    }

    #[test]
    fn a_side_list_stands_right_of_its_line() {
        let ground = ground([2_000.0, 1_800.0]);
        let sheet = menu([100.0, 200.0], ground, &known(), &open(Side::Split));
        let line = rows(&sheet)[1];
        let also = sheet.also.unwrap();
        // Its longest line has 7 letters and a key of 3, with 3 between them, and the sides: 13 x 16 + 64. It is as
        // high as its five lines, the thin line before Virtual and its two edges: 300 + 24 + 20.
        assert_eq!(also, [500.0, line[1] - 10.0, 272.0, 344.0]);
        assert_eq!(rows(&sheet).len(), 16 + 5);
        assert_eq!(
            rows(&sheet)[16][1],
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
        assert_eq!(texts(&sheet)[25..], wanted);
        // The line that has it open is filled as a lit one.
        let filled: Vec<&Piece> = sheet
            .pieces
            .iter()
            .filter(|piece| piece.act.is_some() && matches!(piece.shows, Shows::Fill(LIT, 255)))
            .collect();
        assert_eq!(filled.len(), 1);
        assert_eq!(filled[0].act, Some(Act::Side(Side::Split)));
        // Near the lower edge it is moved up as far as it must be, and near the right one the menu made room for it.
        let history = days(400);
        let with = Known {
            history: &history,
            ..known()
        };
        let sheet = menu([1_900.0, 1_700.0], ground, &with, &open(Side::History));
        let [left, top, _, high] = sheet.also.unwrap();
        assert_eq!((left, top + high), (960.0 + 400.0, 1_800.0));
    }

    /// The names of what is lit up by a click anywhere on a sheet, once each.
    fn reached(sheet: &Sheet) -> Vec<Act> {
        let acts = sheet.pieces.iter().filter(|piece| {
            let [x, y, wide, high] = piece.place;
            sheet.at([x + wide / 2.0, y + high / 2.0]) == piece.act.as_ref()
        });
        acts.filter_map(|piece| piece.act.clone()).collect()
    }

    #[test]
    fn every_list_stands_right_of_the_menu_and_covers_none_of_it_and_neither_moves() {
        let history = days(400);
        for window in [1_040.0, 1_280.0, 1_720.0, 2_200.0] {
            let ground = ground([window, 1_800.0]);
            for click in [0.0, 0.2, 0.5, 0.8, 1.0] {
                let at = [window * click, 300.0];
                for history in [&[][..], &[Line::grey("Reading the folder")], &history] {
                    let with = Known { history, ..known() };
                    lists_stand_right_of_the_menu(at, ground, &with);
                }
            }
        }
    }

    fn lists_stand_right_of_the_menu(at: [f32; 2], ground: Ground, known: &Known<'_>) {
        let closed = menu(at, ground, known, &Cursor::default()).place;
        let [_, _, window, low] = ground.inside;
        for of in SIDES {
            let sheet = menu(at, ground, known, &open(of));
            assert_eq!(sheet.place, closed, "{at:?} {of:?}");
            let [left, top, wide, high] = sheet.also.unwrap();
            assert_eq!(left, closed[0] + closed[2], "{at:?} {of:?}");
            assert!(left + wide <= window && top >= 0.0 && top + high <= low);
            let long = if of == Side::History { 640.0 } else { wide };
            assert_eq!(wide, long, "See history has its width from the start");
        }
    }

    #[test]
    fn in_a_narrow_window_a_list_takes_the_place_of_the_menu_and_its_first_line_leads_back() {
        let history = days(3);
        for window in [480.0, 600.0, 840.0, 1_038.0] {
            let ground = ground([window, 1_800.0]);
            let with = Known {
                history: &history,
                ..known()
            };
            let closed = menu([200.0, 300.0], ground, &with, &Cursor::default());
            assert_eq!(rows(&closed).len(), 16, "every line can be reached");
            assert_eq!(reached(&closed).len(), 16);
            for (of, name, count) in [
                (Side::Split, "Split", 5),
                (Side::Palette, "Palette", 9),
                (Side::Colour, "Color", 6),
                (Side::Phone, "Control remotely", 3),
                (Side::History, "See history", 4),
            ] {
                let sheet = menu([200.0, 300.0], ground, &with, &open(of));
                assert_eq!(sheet.also, None, "{window} {of:?}: it is the only sheet");
                assert_inside(&sheet, [window, 1_800.0]);
                assert_eq!(texts(&sheet)[0], name);
                assert_eq!(reached(&sheet).len(), count + 1, "{window} {of:?}");
                assert_eq!(reached(&sheet)[0], Act::Back);
                let heads = heads(&sheet);
                assert_eq!((heads.len(), heads[0].0), (1, Toward::Left));
                assert_eq!(heads[0].1[0], sheet.place[0] + 32.0, "before its name");
            }
        }
    }

    #[test]
    fn a_line_has_no_more_letters_than_its_list_has_room_for() {
        let long = "split 3  a name of sixty letters that a program gave its own window";
        let folder = Line::does("~/work/2026/december/saved/draken", Act::Folder(None));
        let name = "2026-12-28";
        let day = Line::does(name, Act::Folder(Some(name.to_owned())));
        let history = [
            folder.keyed("400 days · 1.5 GiB"),
            day.keyed("123456789 files · 1023.9 MiB"),
        ];
        let with = Known {
            virtuals: vec![(3, long.to_owned())],
            history: &history,
            ..known()
        };
        let said = |window: f32, of: Side| {
            let sheet = menu([0.0, 300.0], ground([window, 1_800.0]), &with, &open(of));
            assert_inside(&sheet, [window, 1_800.0]);
            let last = texts(&sheet)
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>();
            last[last.len() - 4..].to_vec()
        };
        let split = said(2_000.0, Side::Split);
        assert_eq!(split[3], "split 3  a name of sixty letters th…");
        assert_eq!(split[3].chars().count(), 36);
        assert_eq!(
            said(2_000.0, Side::History),
            [
                "…r/saved/draken",
                "400 days · 1.5 GiB",
                "2026-12-28",
                "123456789 files"
            ],
            "the size of the day has no room"
        );
        // 240 points: 26 letters.
        assert_eq!(
            said(480.0, Side::History),
            ["See history", "…r/saved/draken", "400 days", "2026-12-28"],
            "neither the size nor the count of the day has"
        );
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
        assert_eq!(texts(&sheet)[25..], names);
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
        assert_eq!(texts(&sheet)[25..], ["#123456"]);
        assert_eq!(sheet.also.unwrap()[3], 80.0, "one line and its edges");
        // Thirty colours in a window of 400 points: the lines are closer together there, so that eighteen of the
        // list have room, as where the menu is as high as the window.
        let thirty: Vec<Colour> = (0..30).map(|at| Colour::hex(0x10_00_00 + at)).collect();
        let with = Known {
            colours: &thirty,
            ..known()
        };
        let low = ground([2_000.0, 800.0]);
        let names = |turned: usize| {
            let cursor = Cursor {
                turned,
                ..open(Side::Colour)
            };
            let sheet = menu([100.0, 0.0], low, &with, &cursor);
            assert_inside(&sheet, [2_000.0, 800.0]);
            assert_eq!(sheet.also.unwrap()[3], 800.0, "as high as the window");
            let shown: Vec<String> = texts(&sheet)[25..]
                .iter()
                .map(|text| (*text).to_owned())
                .collect();
            let more: Vec<Toward> = heads(&sheet)[5..]
                .iter()
                .map(|(toward, _)| *toward)
                .collect();
            (shown, more)
        };
        let code = |at: u32| Colour::hex(0x10_00_00 + at).code();
        let (first, more) = names(0);
        assert_eq!(first, (0..18).map(code).collect::<Vec<_>>());
        assert_eq!(more, [Toward::Down], "more are below");
        let (middle, more) = names(7);
        assert_eq!(middle, (7..25).map(code).collect::<Vec<_>>());
        assert_eq!(more, [Toward::Up, Toward::Down]);
        let (last, more) = names(12);
        assert_eq!(last, (12..30).map(code).collect::<Vec<_>>());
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
        // 850 points: the folder, the thin line under it, and 26 days.
        let shown = |turned: usize| {
            let cursor = Cursor {
                turned,
                ..open(Side::History)
            };
            let sheet = menu([100.0, 200.0], screen, &with, &cursor);
            assert_eq!(sheet.also.unwrap()[1..], [0.0, 640.0, 1_700.0]);
            assert!(sheet.pieces.len() < 200, "only what shows is laid out");
            let days: Vec<String> = texts(&sheet)[25..]
                .iter()
                .map(|text| (*text).to_owned())
                .collect();
            let more: Vec<(Toward, f32)> = heads(&sheet)[5..]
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
        assert_eq!(texts(&sheet)[25..], ["Reading the folder"]);
        assert_eq!(sheet.also.unwrap()[3], 80.0);
    }

    #[test]
    fn in_a_low_window_the_lines_come_closer_and_no_closer_than_sixteen_points() {
        // Its height in points, that of a line, and how many lines show.
        for (high, line, count) in [
            (600.0, 30.0, 16),
            (550.0, 30.0, 16),
            (420.0, 22.778, 16),
            (300.0, 16.111, 16),
            (298.0, 16.0, 16),
            (296.0, 16.0, 15),
            (200.0, 16.0, 10),
            (120.0, 16.0, 5),
            (88.0, 16.0, 4),
        ] {
            let low = ground([1_200.0, high * 2.0]);
            let sheet = menu([100.0, 0.0], low, &known(), &Cursor::default());
            assert_inside(&sheet, [1_200.0, high * 2.0]);
            let rows = rows(&sheet);
            assert_eq!(rows.len(), count, "{high}");
            assert!(
                (rows[0][3] - line * 2.0).abs() < 0.01,
                "{high}: {:?}",
                rows[0]
            );
            for two in rows.windows(2) {
                assert!(two[1][1] - two[0][1] >= 31.99, "{high}: {two:?}");
            }
            let more = heads(&sheet)
                .iter()
                .any(|(toward, _)| *toward == Toward::Down);
            assert_eq!(
                more,
                count < 16,
                "{high}: an arrow head where more lines are"
            );
            let tall = (high * 2.0).min(1_100.0);
            assert!((sheet.place[3] - tall).abs() < 0.01, "{high}");
        }
        assert!(lights_up(&Act::Side(Side::Split)) && !lights_up(&Act::Nothing));
    }

    #[test]
    fn a_menu_that_is_turned_shows_every_line_and_a_list_stands_at_its_line() {
        for high in [88.0, 120.0, 200.0, 280.0] {
            let low = ground([1_200.0, high * 2.0]);
            let mut seen = std::collections::BTreeSet::new();
            for turned in 0..15 {
                let cursor = Cursor {
                    menu: turned,
                    ..Cursor::default()
                };
                let sheet = menu([100.0, 0.0], low, &known(), &cursor);
                assert_inside(&sheet, [1_200.0, high * 2.0]);
                seen.extend(reached(&sheet).iter().map(|act| format!("{act:?}")));
                for of in SIDES {
                    let sheet = menu(
                        [100.0, 0.0],
                        low,
                        &known(),
                        &Cursor {
                            menu: turned,
                            ..open(of)
                        },
                    );
                    // The line of the phone brings a code by a click, and has its list beside that.
                    let act = match of {
                        Side::Phone => Act::Command(Command::ControlRemotely),
                        Side::Split | Side::Palette | Side::Colour | Side::History => Act::Side(of),
                    };
                    let line = sheet.pieces.iter().any(|one| one.act == Some(act.clone()));
                    assert_eq!(sheet.also.is_some(), line, "{high} {turned} {of:?}");
                    assert_inside(&sheet, [1_200.0, high * 2.0]);
                }
            }
            assert_eq!(seen.len(), 16, "{high}");
        }
    }

    #[test]
    fn the_virtual_splits_stand_below_virtual_after_a_thin_line() {
        let with = Known {
            virtuals: vec![
                (2, "split 2  vim".to_owned()),
                (5, "split 5  top".to_owned()),
            ],
            ..known()
        };
        let sheet = menu(
            [100.0, 200.0],
            ground([2_000.0, 1_800.0]),
            &with,
            &open(Side::Split),
        );
        assert_eq!(texts(&sheet)[34..], ["⌘B", "split 2  vim", "split 5  top"]);
        let list = &rows(&sheet)[16..];
        let gaps: Vec<f32> = list.windows(2).map(|two| two[1][1] - two[0][1]).collect();
        assert_eq!(gaps, [60.0, 60.0, 60.0, 84.0, 84.0, 60.0]);
    }
}
