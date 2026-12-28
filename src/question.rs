//! The question before something closes: its text, and three answers to click.

use crate::menu::{Ground, held};
use crate::sheet::{
    Act, Piece, Reply, Sheet, Shows, chosen, letters_in, middle, width_of, wrapped,
};
use crate::theme::Colour;
use crate::units::measure;

/// The height of an answer in points. constant: the look of the question, as of all measures below.
const LINE: f32 = 34.0;
/// The room left and right of the letters, in points.
const SIDE: f32 = 16.0; // constant: see `LINE`
/// The room between the answers and the edge, in points.
const EDGE: f32 = 6.0; // constant: see `LINE`

/// One answer: what it says, the key that gives it, and what it does.
struct Answer {
    says: &'static str,
    key: &'static str,
    act: Act,
}

/// The answers to the question.
static ANSWERS: [Answer; 3] = [
    Answer {
        says: "Yes, save it",
        key: "Y",
        act: Act::Answer(Reply::Yes),
    },
    Answer {
        says: "No, throw it away",
        key: "N",
        act: Act::Answer(Reply::No),
    },
    Answer {
        says: "Keep it open",
        key: "Esc",
        act: Act::Answer(Reply::Stay),
    },
];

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
    put_answers(&mut sheet, (top + head, each), ground, lit);
    sheet
}

/// The answers to click, from a height on, each so high. The lit one is filled.
fn put_answers(sheet: &mut Sheet, (from, high): (f32, f32), ground: Ground, lit: Option<&Act>) {
    let [left, _, wide, _] = sheet.place;
    let Ground {
        scale, cell, ink, ..
    } = ground;
    let edge = EDGE * scale;
    for (place, Answer { says, key, act }) in ANSWERS.iter().enumerate() {
        let is_lit = lit == Some(act);
        let y = from + measure(place) * high;
        sheet.pieces.push(Piece {
            place: [left + edge, y, wide - 2.0 * edge, high],
            shows: Shows::Fill(chosen(ink), if is_lit { 255 } else { 0 }),
            act: Some(act.clone()),
        });
        let ink = if is_lit { Colour::WHITE } else { ink };
        let at = middle(y, high, cell[1]);
        let from = left + SIDE * scale;
        let to = left + wide - SIDE * scale - width_of(key, cell[0]);
        for (x, text) in [(from, *says), (to, *key)] {
            let place = [x.round(), at, width_of(text, cell[0]), cell[1]];
            sheet.put(place, Shows::Text(text.to_owned(), ink));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground([width, height]: [f32; 2]) -> Ground {
        Ground {
            inside: [0.0, 0.0, width, height],
            strip: 56.0,
            scale: 2.0,
            cell: [16.0, 32.0],
            ink: Colour::hex(0x4f_d8_ff),
        }
    }

    #[test]
    fn it_is_whole_inside_the_window_and_in_its_middle() {
        let text = "Save the text before it closes?";
        for window in [[480.0, 240.0], [1_600.0, 1_000.0]] {
            let sheet = question(text, ground(window), None);
            for piece in &sheet.pieces {
                let [left, top, wide, high] = piece.place;
                // Letters may stand over the edge of an answer that is lower than they are; nothing else leaves it.
                let is_text = matches!(piece.shows, Shows::Text(..));
                let more = if is_text { 16.0 } else { 0.5 };
                assert!(left >= -0.5 && top >= -0.5, "{window:?} {piece:?}");
                assert!(left + wide <= window[0] + more, "{window:?} {piece:?}");
                assert!(top + high <= window[1] + more, "{window:?} {piece:?}");
            }
            let [left, _, wide, _] = sheet.place;
            assert!(
                (left + wide / 2.0 - window[0] / 2.0).abs() <= 1.0,
                "{window:?}"
            );
        }
    }

    #[test]
    fn it_has_three_answers_with_their_keys_and_the_lit_one_is_filled() {
        let lit = Act::Answer(Reply::No);
        let sheet = question("Save the text?", ground([1_600.0, 1_000.0]), Some(&lit));
        let acts: Vec<&Act> = sheet
            .pieces
            .iter()
            .filter_map(|one| one.act.as_ref())
            .collect();
        let wanted = [Reply::Yes, Reply::No, Reply::Stay].map(Act::Answer);
        assert_eq!(acts, wanted.iter().collect::<Vec<_>>());
        let filled = sheet
            .pieces
            .iter()
            .filter(|one| matches!(one.shows, Shows::Fill(_, 255)) && one.act.is_some());
        let filled: Vec<&Act> = filled.filter_map(|one| one.act.as_ref()).collect();
        assert_eq!(filled, [&lit]);
        let texts = sheet.pieces.iter().filter_map(|one| {
            if let Shows::Text(text, _) = &one.shows {
                Some(text.as_str())
            } else {
                None
            }
        });
        let texts: Vec<&str> = texts.collect();
        let wanted = [
            "Save the text?",
            "Yes, save it",
            "Y",
            "No, throw it away",
            "N",
            "Keep it open",
            "Esc",
        ];
        assert_eq!(texts, wanted);
    }
}
