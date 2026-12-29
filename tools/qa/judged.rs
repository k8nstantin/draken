//! What the operator rejected on 2026-12-28, tried in real windows: a virtual split is gone and comes back from its
//! terminal alone, nothing shows through a sheet, and the side lists of a menu stand on one side, beside it. The part
//! of specs/qa.xml that was appended with the rejection. It asks whether the thing is right for the one who uses it, and
//! not whether it is as a spec says. script.rs runs it.

use super::clusters::{WATCHED, spot_of};
use super::drum_menu_look::{READ, WAYS_RIGHT, window_of_its_own};
use super::*;
use crate::sheet::{Act, Shows as Drawn, Side};

/// The widths of the window in points, and where in it the right button goes down, as a part of its width.
const WIDTHS: [f64; 3] = [420.0, 640.0, 900.0];
/// constant: from this width on a window has room for the menu and a list beside it.
const NARROW: f64 = 576.0;
/// The arrow to the left, as the Mac names it.
const WAYS_LEFT: char = '\u{f702}';
const WAYS_DOWN: (char, &str) = ('\u{f701}', "");
const RETURN: (char, &str) = ('\r', "\r");
const CLICKS: [f64; 3] = [0.1, 0.5, 0.9];
/// Longer than a side list takes to open, in seconds.
const OPENS: f64 = 1.0;
const LISTS: [Side; 4] = [Side::Split, Side::Palette, Side::Colour, Side::History];

/// Where the side list of the open menu stands against the menu.
fn stands_at(app: &App, w: usize) -> &'static str {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let Some(sheet) = sheets.last() else {
        return "no menu";
    };
    let [left, _, wide, _] = sheet.place;
    if sheet.pieces.iter().any(|piece| piece.act == Some(Act::Back)) {
        return "in its place";
    }
    match sheet.also {
        None => "no list",
        Some([x, ..]) if x >= left + wide - 1.0 => "right",
        Some([x, _, long, _]) if x + long <= left + 1.0 => "left",
        Some(_) => "over the menu",
    }
}

/// How solid the ground of the topmost sheet is, of 255.
fn solid(app: &App, w: usize) -> Option<u8> {
    let sheets = app.windows.desk(w).unwrap().sheets();
    match sheets.last()?.pieces.first()?.shows {
        // The ground of a sheet lets nothing through: it is always as solid as it can be.
        Drawn::Plate(_) => Some(255),
        Drawn::Fill(_, solid) => Some(solid),
        _ => None,
    }
}

/// Whether a text of the topmost sheet has these words in it.
fn names(app: &App, w: usize, words: &str) -> bool {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let mut pieces = sheets.iter().flat_map(|sheet| &sheet.pieces);
    pieces.any(|piece| matches!(&piece.shows, Drawn::Text(text, _) if text.contains(words)))
}

/// Whether a line of the topmost sheet is the lit one.
fn is_lit(app: &App, w: usize, wanted: &Act) -> bool {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let mut pieces = sheets.iter().flat_map(|sheet| &sheet.pieces);
    pieces.any(|piece| piece.act.as_ref() == Some(wanted) && matches!(piece.shows, Drawn::Fill(_, 255)))
}

impl Qa {
    /// A right click at a point of a window. Answers whether the menu is open.
    fn opens_menu_at(&mut self, w: usize, at: Point) -> bool {
        self.go(w, at);
        self.button(w, Kind::RightMouseDown, NONE);
        self.button(w, Kind::RightMouseUp, NONE);
        self.until(COMES, move |app| sheets(app, w) == 1)
    }

    /// The arrow down, until this line is lit. Answers whether it is.
    fn goes_to_line(&self, w: usize, wanted: Act) -> bool {
        // constant: more lines than the menu has
        for _ in 0..20 {
            let asked = wanted.clone();
            if self.ask(move |app, _| is_lit(app, w, &asked)) {
                return true;
            }
            self.keys(&[WAYS_DOWN], NONE);
            nap(WATCHED);
        }
        false
    }

    /// Esc, until no sheet is open.
    pub(super) fn leaves_sheets(&self, w: usize) {
        for _ in 0..4 {
            if self.ask(move |app, _| sheets(app, w)) == 0 {
                return;
            }
            self.keys(&[('\u{1b}', "\u{1b}")], NONE);
            nap(WATCHED);
        }
    }

    /// Opens a side list by a click on its line. Answers where it stands as soon as it is there, and where it
    /// stands a moment later, when a folder that it shows is read.
    fn list_stands(&mut self, w: usize, list: Side) -> [&'static str; 2] {
        let line = self.ask(move |app, _| spot_of(app, w, &|act| *act == Act::Side(list)));
        let Some(line) = line else {
            return ["no line"; 2];
        };
        // A move of the script reaches a window only while a button is down: a click on the line opens its list too.
        self.click(w, line, NONE);
        self.until(OPENS, move |app| stands_at(app, w) != "no list");
        let first = self.ask(move |app, _| stands_at(app, w));
        nap(if list == Side::History {
            4 * WATCHED
        } else {
            WATCHED
        });
        let then = self.ask(move |app, _| stands_at(app, w));
        if then == "in its place" {
            // The arrow to the left leads back to the menu, for the next list.
            self.keys(&[(WAYS_LEFT, "")], NONE);
            nap(WATCHED);
        }
        [first, then]
    }
}

/// The part as it runs: in a window of its own.
pub fn all(qa: &mut Qa) {
    let Some((w, main)) = window_of_its_own(qa) else {
        return;
    };
    one_side(qa, w);
    nothing_through(qa, w, main);
    gone_and_back(qa, w, main);
}

/// Every side list, in three widths of the window and at three places of the click.
fn one_side(qa: &mut Qa, w: usize) {
    let (corner, size) = qa.outline(w);
    let first = qa.save(w, None);
    for wide in WIDTHS {
        qa.place(w, (corner, [wide, 640.0]));
        for part in CLICKS {
            let opens = qa.opens_menu_at(w, [wide * part, 200.0]);
            let all: Vec<_> = LISTS.map(|list| (list, qa.list_stands(w, list))).into();
            qa.leaves_sheets(w);
            let sides: Vec<&str> = all.iter().flat_map(|(_, both)| *both).collect();
            // Item 47 of issue 34: a window of less than 576 points is too narrow for both.
            let (wanted, says) = if wide < NARROW {
                ("in its place", "stand in the place of the menu, each leads back to it,")
            } else {
                ("right", "stand on the right side of the menu, beside it,")
            };
            qa.check(
                format!("window {w}, {wide} wide, right click at {part} of it: the four side lists {says} and stay there"),
                opens && sides.iter().all(|side| *side == wanted),
                &all,
            );
        }
    }
    qa.check(
        format!("window {w}: text was saved for See history"),
        first.is_some(),
        (),
    );
    qa.place(w, (corner, size));
}

/// The ground of the menu, of the question and of the settings.
fn nothing_through(qa: &mut Qa, w: usize, t: u8) {
    let middle = qa.center(w, t);
    let mut opened = vec![("menu", qa.opens_menu_at(w, middle))];
    let mut found = vec![qa.ask(move |app, _| solid(app, w))];
    qa.leaves_sheets(w);
    qa.command('w');
    opened.push(("question", qa.until(COMES, move |app| asks(app, w))));
    found.push(qa.ask(move |app, _| solid(app, w)));
    qa.leaves_sheets(w);
    qa.command(',');
    opened.push((
        "settings panel",
        qa.until(COMES, move |app| sheets(app, w) == 1),
    ));
    found.push(qa.ask(move |app, _| solid(app, w)));
    qa.leaves_sheets(w);
    qa.lets_go(w);
    for ((name, opens), solid) in opened.into_iter().zip(found) {
        qa.check(
            format!("window {w}: the {name} is solid, and no text shows through it"),
            opens && solid == Some(255),
            (opens, solid),
        );
    }
}

/// A split alone at its place is made virtual: nothing of it is left, and its terminal brings it back.
fn gone_and_back(qa: &mut Qa, w: usize, main: u8) {
    let alone = qa.outline(w);
    qa.click_on(w, main);
    qa.keys(&[(WAYS_RIGHT, "")], CMD | Held::Shift);
    qa.lets_go(w);
    if !qa.ready(w, 2) {
        qa.check(format!("window {w}: a split comes to the right"), false, ());
        return;
    }
    let split = qa.top(w);
    // Draken saves the text of a terminal only when it was used, and the end of a whole run counts all of them.
    qa.types(
        &format!("window {w}: typing goes to {split}"),
        w,
        split,
        &format!("w{w}t{split}e"),
    );
    qa.line("sleep 3; echo q$((40+2))ranon");
    qa.keys(&[('M', "M")], CMD);
    qa.lets_go(w);
    let went = qa.until(COMES, move |app| row(app, w) == [main]);
    nap(2 * WATCHED);
    let left = qa.ask(move |app, _| app.windows.desk(w).unwrap().cluster().unwrap().places().len());
    qa.check(
        format!(
            "window {w}: {split} made virtual is gone: no outline and no word stands where it was"
        ),
        went && left == 1,
        (went, left),
    );
    let now = qa.outline(w);
    qa.check(
        format!("window {w}: and the window is as large as what is left in it"),
        near((now.0, now.1), (now.0, alone.1)),
        (alone, now),
    );
    let middle = qa.center(w, main);
    let opens = qa.opens_menu_at(w, middle);
    let own: &'static str = Box::leak(format!("split {split}").into_boxed_str());
    // The list of Split stays open for this: in a narrow window it stands in the place of the menu.
    let line = qa.ask(move |app, _| spot_of(app, w, &|act| *act == Act::Side(Side::Split)));
    if let Some(line) = line {
        qa.click(w, line, NONE);
        nap(WATCHED);
    }
    let named = qa.ask(move |app, _| names(app, w, own));
    qa.leaves_sheets(w);
    qa.check(
        format!("window {w}: the menu of {main} names its virtual split {split}, to bring it back"),
        opens && named,
        (opens, named),
    );
    let chose = qa.choose(w, main, move |act| *act == Act::Bring(split));
    let came = qa.until(COMES, move |app| {
        row(app, w) == [main, split] && app.windows.desk(w).unwrap().current() == Some(split)
    });
    qa.check(
        format!("window {w}: a click on its line brings {split} back, seen and selected"),
        chose && came,
        (chose, came),
    );
    // Whatever Draken does, the split is seen again in the end, for the parts after this one.
    qa.ask(move |app, _| app.windows.desk_mut(w).unwrap().select(split));
    let back = qa.until(READ, move |app| row(app, w) == [main, split]);
    let ran = qa.until(COMES, move |app| {
        text(app, w, split).iter().any(|line| line == "q42ranon")
    });
    qa.check(
        format!("window {w}: {split} ran on while it was virtual"),
        back && ran,
        (back, ran),
    );
    back_in_other_ways(qa, w, (main, split));
}

/// Item 53 of issue 34: the split is made virtual again and again, and comes back with the keys alone, from the picture
/// of its terminal on the drum, and from the drum of another window.
fn back_in_other_ways(qa: &mut Qa, w: usize, (main, split): (u8, u8)) {
    let gone = goes(qa, w, (main, split));
    let middle = qa.center(w, main);
    let opens = qa.opens_menu_at(w, middle);
    // Down to Split, into its list, and down there to the virtual split, as one who looks at what is lit.
    let finds = qa.goes_to_line(w, Act::Side(Side::Split));
    qa.keys(&[(WAYS_RIGHT, "")], NONE);
    nap(WATCHED);
    let finds = finds && qa.goes_to_line(w, Act::Bring(split));
    qa.keys(&[RETURN], NONE);
    let came = comes_back(qa, w, (main, split));
    qa.check(
        format!("window {w}: with the keys alone the menu of {main} brings {split} back, seen and selected"),
        gone && opens && finds && came,
        (gone, opens, finds, came),
    );
    qa.leaves_sheets(w);
    let other = qa.ask(move |app, _| app.windows.order().into_iter().find(|one| *one != w && app.shown.contains_key(one)));
    let froms = [(Some(w), "of its own window"), (other, "of another window")];
    for (from, whose) in froms {
        let gone = goes(qa, w, (main, split));
        let brought = from.map_or(Err("no other window"), |from| brings_on_drum(qa, from, (main, split)));
        let came = comes_back(qa, w, (main, split));
        qa.check(
            format!("on the drum {whose} the menu on the picture of {main} brings {split} back in window {w}"),
            gone && brought.is_ok() && came,
            (from, gone, brought, came),
        );
        if let Some(from) = from {
            qa.leaves_sheets(from);
            qa.leaves(from);
        }
    }
    qa.bring(w);
}

/// Makes a split virtual with the keys. Answers whether nothing of it is seen.
fn goes(qa: &mut Qa, w: usize, (main, split): (u8, u8)) -> bool {
    qa.bring(w);
    qa.ask(move |app, _| app.windows.desk_mut(w).unwrap().select(split));
    qa.until(READ, move |app| app.windows.desk(w).unwrap().current() == Some(split));
    qa.keys(&[('M', "M")], CMD);
    qa.lets_go(w);
    let gone = qa.until(COMES, move |app| row(app, w) == [main]);
    nap(WATCHED);
    gone
}

/// Whether a split is seen again and selected. Whatever Draken did, it is seen in the end, for what comes after this.
fn comes_back(qa: &mut Qa, w: usize, (main, split): (u8, u8)) -> bool {
    let came = qa.until(COMES, move |app| {
        row(app, w) == [main, split] && app.windows.desk(w).unwrap().current() == Some(split)
    });
    qa.ask(move |app, _| app.windows.desk_mut(w).unwrap().select(split));
    qa.until(READ, move |app| row(app, w) == [main, split]);
    came
}

/// Calls the drum of a window, turns it to a terminal, and brings a virtual split of it by the menu on its picture.
/// Answers what did not go, if anything.
fn brings_on_drum(qa: &mut Qa, w: usize, (main, split): (u8, u8)) -> Result<(), &'static str> {
    let went = |did: bool, what: &'static str| if did { Ok(()) } else { Err(what) };
    went(qa.calls(w), "the drum does not come")?;
    went(qa.turns_to(w, crate::turn::Shows::Terminal(main)), "it does not turn to the terminal")?;
    // A click takes what is under the mouse, also while the drum turns: it has to rest first.
    let rests = move |app: &mut App| {
        let drum = app.windows.desk(w).and_then(|desk| desk.drum());
        drum.is_some_and(|drum| !drum.moves(Instant::now()))
    };
    went(qa.until(COMES, rests), "it does not come to rest")?;
    went(qa.opens_menu_on_drum(w), "no menu opens on the picture")?;
    went(qa.clicks_line_on_drum(w, Act::Side(Side::Split)), "the menu has no line Split")?;
    went(qa.clicks_line_on_drum(w, Act::Bring(split)), "the list does not name the split")
}
