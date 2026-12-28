//! Issue 34 in real windows: the one menu with its 15 lines, its grey and its side lists, on a terminal and on the drum; the
//! outlines of the drum; Make virtual; the one size and the darkness of the drum, which are remembered; a palette and a
//! colour by the menu; the saved text by its days. The part of specs/qa.xml that was appended with issue 34 on
//! 2026-12-28. script.rs runs it.

use super::called::{pictures, roots, shows};
use super::clusters::{ARROWS, RESTS, WATCHED, aimed, spot_of};
use super::features::{look_file, worn};
use super::*;
use crate::cluster::Toward;
use crate::commands::Command;
use crate::menu::{FAINT, GREY, LETTERS, PLATE, THIN};
use crate::shape::OneOf;
use crate::sheet::{Act, Reply, Shows as Drawn, Side};
use crate::theme::{Colour, Palette};
use crate::turn::Shows;

const ESCAPE: (char, &str) = ('\u{1b}', "\u{1b}");
const RETURN: (char, &str) = ('\r', "\r");
const UP: (char, &str) = (ARROWS[2].0, "");
const DOWN: (char, &str) = (ARROWS[3].0, "");
/// The lines that need a terminal: on the front and on an outline of the drum they are grey.
const FOR_ONE: [&str; 8] = [
    "Split",
    "Click through",
    "Copy",
    "Paste",
    "Save the text",
    "Palette",
    "Color",
    "Close this terminal",
];
/// How many texts the menu has before a side list: 15 names and 9 keys.
const TEXTS: usize = 24;
/// The two ends of the size of the drum, in steps.
const ENDS: [i32; 2] = [-11, 7];
/// More points of the wheel than one picture of a drum takes.
const PICTURE: f64 = 45.0;
/// Longer than a look at the folder of the saved text takes, in seconds.
const READ: f64 = 5.0;
/// Longer than the flight of the drum takes, in milliseconds.
const FLIGHT: u64 = 3_500;
/// How many steps larger the drum is left in the run of its own, for the start after it.
const LEFT: i32 = 3;

/// The texts of the menu from the top down, each name with its key after it; the line that closes says what it closes.
fn lines_with(closes: &str) -> Vec<String> {
    let all = [
        "New window",
        "⌘N",
        "Split",
        "Make virtual",
        "⌘⇧M",
        "Click through",
        "on",
        "Copy",
        "⌘C",
        "Paste",
        "⌘V",
        "Save the text",
        "⌘S",
        "Palette",
        "Color",
        "New tab",
        "⌘T",
        "Settings",
        "⌘,",
        closes,
        "⌘W",
        "Make virtual all",
        "Close all",
        "See history",
    ];
    all.map(str::to_owned).to_vec()
}

/// The texts of the menu that is open in a window, without those of a side list: the mouse may lie on a line that
/// has one when the menu opens, and then its list is open at once.
fn texts(app: &App, w: usize) -> Vec<String> {
    all_texts(app, w).into_iter().take(TEXTS).collect()
}

/// Every text of the sheet that is open in a window, from the first piece to the last.
fn all_texts(app: &App, w: usize) -> Vec<String> {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let Some(sheet) = sheets.last() else {
        return Vec::new();
    };
    let text = |piece: &crate::sheet::Piece| match &piece.shows {
        Drawn::Text(text, _) => Some(text.clone()),
        _ => None,
    };
    sheet.pieces.iter().filter_map(text).collect()
}

/// What the grey lines of the open sheet say: the names whose line does nothing, without their keys.
fn grey(app: &App, w: usize) -> Vec<String> {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let Some(sheet) = sheets.last() else {
        return Vec::new();
    };
    let said = |piece: &crate::sheet::Piece| {
        let Drawn::Text(text, _) = &piece.shows else {
            return None;
        };
        let [left, top, ..] = piece.place;
        let is_grey = sheet.at([left + 2.0, top + 2.0]) == Some(&Act::Nothing);
        let is_name = !text.starts_with('⌘') && text != "on" && text != "off";
        (is_grey && is_name).then(|| text.clone())
    };
    sheet.pieces.iter().filter_map(said).collect()
}

/// The texts of the side list that is open beside the menu.
fn beside(app: &App, w: usize) -> Vec<String> {
    all_texts(app, w).into_iter().skip(TEXTS).collect()
}

/// Whether the open menu wears its own grey, as sample 5 showed it: its ground, the line around it and around its side
/// list, and every letter, arrow head and mark in one of its own colours, of which white is that of the lit line.
fn is_grey(app: &App, w: usize) -> bool {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let Some(sheet) = sheets.last() else {
        return false;
    };
    let own = [LETTERS, FAINT, GREY, Colour::WHITE];
    let all = sheet.pieces.iter().all(|piece| match &piece.shows {
        Drawn::Text(_, ink) | Drawn::Head(_, ink) | Drawn::Mark(ink) => own.contains(ink),
        Drawn::Frame(line) => *line == PLATE.line,
        _ => true,
    });
    let ground = sheet.pieces.first().map(|piece| &piece.shows);
    all && ground == Some(&Drawn::Fill(PLATE.ground, PLATE.solid))
}

/// How many thin lines the open menu has, with its side list.
fn thin_lines(app: &App, w: usize) -> usize {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let Some(sheet) = sheets.last() else { return 0 };
    let thin = sheet.pieces.iter().filter(|piece| piece.act.is_none());
    thin.filter(|piece| piece.shows == Drawn::Fill(THIN, 255)).count()
}

/// The pieces of the open sheet whose act fits.
fn count_of(app: &App, w: usize, fits: impl Fn(&Act) -> bool) -> usize {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let Some(sheet) = sheets.last() else { return 0 };
    let acts = sheet.pieces.iter().filter_map(|piece| piece.act.as_ref());
    acts.filter(|act| fits(act)).count()
}

/// The palette and the colour of the letters that a terminal wears.
fn wears(app: &App, w: usize, t: u8) -> Option<(&'static str, String)> {
    let look = &app.windows.desk(w)?.terminal(t)?.look;
    Some((look.palette.name(), look.letters.code()))
}

/// The places of a window that stand empty, each with what it says.
fn empty(app: &App, w: usize) -> Vec<String> {
    let Some(desk) = app.windows.desk(w) else {
        return Vec::new();
    };
    desk.emptied().iter().map(|one| one.says()).collect()
}

/// How many pictures the drum of Draken has in a window and which one is in the middle; none while it is not called.
fn drum(app: &App, w: usize) -> Option<(usize, Option<Shows>)> {
    let drum = app.windows.desk(w)?.drum()?;
    drum.is_called().then(|| (drum.count(), drum.chosen()))
}

/// The phrase that the front of the drum says in a window now.
fn phrase(app: &App, w: usize) -> &'static str {
    app.windows.desk(w).map_or("", |desk| desk.phrase())
}

/// How high the picture in the middle of the open drum is, in pixels; 0 while none is open.
fn high(app: &App, w: usize) -> f32 {
    let desk = app.windows.desk(w).unwrap();
    desk.drum().map_or(0.0, |drum| drum.size(&desk.stage())[1])
}

/// The size of the drum in steps and its darkness, as the window has them.
fn kept(app: &App, w: usize) -> (i32, f32) {
    let config = app.windows.desk(w).unwrap().config();
    (config.drum_steps, config.drum_opacity)
}

/// The middle of the picture in the middle of the drum, in points of the window over the screen.
fn middle(app: &App, w: usize) -> Option<Point> {
    let desk = app.windows.desk(w)?;
    let (drum, stage, scale) = (desk.drum()?, desk.stage(), desk.layout().scale);
    Some(drum.rests(&stage).map(|pixels| f64::from(pixels / scale)))
}

/// Where a piece of the menu on the drum can be clicked, in points of the window over the screen.
fn spot_over(app: &App, w: usize, wanted: &Act) -> Option<Point> {
    let desk = app.windows.desk(w)?;
    let sheets = desk.sheets();
    let sheet = sheets.last()?;
    let mut pieces = sheet.pieces.iter();
    let piece = pieces.find(|piece| piece.act.as_ref() == Some(wanted))?;
    let [left, top, wide, high] = piece.place;
    let mut places = [0.5, 0.1]
        .map(|part| [left + wide * part, top + high / 2.0])
        .into_iter();
    let flat = places.find(|flat| sheet.at(*flat) == Some(wanted))?;
    Some(flat.map(|pixels| f64::from(pixels / desk.layout().scale)))
}

impl Qa {
    /// A right click in the middle of a terminal. Answers whether the menu is open.
    fn opens_menu(&mut self, w: usize, t: u8) -> bool {
        let middle = self.center(w, t);
        self.go(w, middle);
        self.button(w, Kind::RightMouseDown, NONE);
        self.button(w, Kind::RightMouseUp, NONE);
        let open = self.until(COMES, move |app| sheets(app, w) == 1);
        nap(WATCHED);
        open
    }

    /// Esc, until no sheet is open in the window: a side list may close before its menu.
    fn closes_menu(&self, w: usize) -> bool {
        for _ in 0..3 {
            if self.ask(move |app, _| sheets(app, w)) == 0 {
                break;
            }
            self.keys(&[ESCAPE], NONE);
            nap(WATCHED);
        }
        self.until(COMES, move |app| sheets(app, w) == 0)
    }

    /// Clicks a line of the open menu of a terminal. Answers whether it was there.
    fn clicks_line(&mut self, w: usize, wanted: Act) -> bool {
        let spot = self.ask(move |app, _| spot_of(app, w, &|act| *act == wanted));
        let Some(spot) = spot else { return false };
        self.click(w, spot, NONE);
        nap(WATCHED);
        true
    }

    /// A right click on the picture in the middle of the drum of Draken. Answers whether the menu is open over it.
    fn opens_menu_on_drum(&self, w: usize) -> bool {
        let Some(spot) = self.ask(move |app, _| middle(app, w)) else {
            return false;
        };
        self.over_mouse(w, Kind::RightMouseDown, spot);
        self.over_mouse(w, Kind::RightMouseUp, spot);
        let open = self.until(COMES, move |app| sheets(app, w) == 1);
        nap(WATCHED);
        open
    }

    /// Clicks a line of the menu that stands over the drum. Answers whether it was there.
    fn clicks_line_on_drum(&self, w: usize, wanted: Act) -> bool {
        let spot = self.ask(move |app, _| spot_over(app, w, &wanted));
        let Some(spot) = spot else { return false };
        self.click_over(w, spot);
        nap(WATCHED);
        true
    }

    /// Cmd-Shift-M in the window in front.
    fn makes_virtual(&self, w: usize) {
        self.keys(&[('M', "M")], CMD);
        self.lets_go(w);
        nap(WATCHED);
    }
}

/// The part as it runs in a whole QA, after the parts before it: in a window of its own, beside all the others.
pub fn all(qa: &mut Qa) {
    let Some((w, main)) = window_of_its_own(qa) else {
        return;
    };
    menu_on_a_terminal(qa, w, main);
    by_the_menu(qa, w, main);
    let Some(split) = split_by_the_menu(qa, w, main) else {
        return;
    };
    a_split_alone(qa, w, (main, split));
    one_behind_another(qa, w, (main, split));
    cmd_m_is_no_key(qa, w, main);
    history(qa, w, main);
    let Some(w) = with_all_its_splits(qa, w, main) else {
        return;
    };
    sizes(qa, w, split);
    darkness(qa, w);
    stays(qa, w);
    on_the_drum(qa, w, main);
}

/// A whole QA has as many windows as Draken allows when this part begins. Then the terminal of the last window is
/// made virtual with all its splits: its window goes, the terminal runs on in the list, and Cmd-N has room.
fn room_for_a_window(qa: &mut Qa) {
    let (windows, most) = qa.ask(|app, _| {
        let order = app.windows.order();
        let desk = order.first().and_then(|w| app.windows.desk(*w));
        let most = desk.map_or(usize::MAX, |desk| desk.config().windows_max);
        (order, most)
    });
    let Some(last) = windows.iter().copied().max().filter(|_| windows.len() >= most) else {
        return;
    };
    qa.bring(last);
    let main = qa.root(last);
    qa.click_on(last, main);
    qa.keys(&[('M', "M")], CMD);
    let gone = qa.until(COMES, move |app| {
        !app.shown.contains_key(&last) && shows(app, main).is_none()
    });
    let kept = qa.ask(|app, _| roots(app)).contains(&main);
    qa.check(
        format!("issue 34: Draken has its {most} windows, so {main} of window {last} is made virtual with all its splits: its window goes, the list keeps it, and Cmd-N has room"),
        gone && kept,
        (gone, kept),
    );
    let front = qa.front();
    qa.lets_go(front);
    nap(2 * WATCHED);
}

/// Cmd-N from the window in front. Answers the new window and its terminal.
fn window_of_its_own(qa: &mut Qa) -> Option<(usize, u8)> {
    room_for_a_window(qa);
    let from = qa.front();
    let had: &'static [usize] = qa.ask(|app, _| app.windows.order()).leak();
    qa.command('n');
    qa.lets_go(from);
    let new = move |app: &App| {
        let mut all = app.windows.order().into_iter();
        all.find(|one| !had.contains(one))
    };
    let came = qa.until(COMES, move |app| {
        new(app).is_some_and(|n| app.shown.contains_key(&n))
    });
    let w = qa.ask(move |app, _| new(app)).filter(|_| came);
    let Some(w) = w else {
        qa.check("issue 34: Cmd-N opens a window for this part", false, ());
        return None;
    };
    let opens = qa.ready(w, 1);
    let main = qa.top(w);
    let screen = qa.ask(|_, _| main_screen());
    qa.place(w, ([screen[0] * 0.25, screen[1] * 0.3], [460.0, 300.0]));
    qa.check(
        format!("issue 34: Cmd-N opens window {w} for this part"),
        opens,
        (),
    );
    qa.types(
        &format!("window {w}: {main} opens"),
        w,
        main,
        &format!("w{w}t{main}e"),
    );
    Some((w, main))
}

/// The 14 lines with their keys, what is grey, and the four side lists.
fn menu_on_a_terminal(qa: &mut Qa, w: usize, t: u8) {
    let opens = qa.opens_menu(w, t);
    let lines = qa.ask(move |app, _| texts(app, w));
    qa.check(
        format!("window {w}: a right click on a terminal opens the one menu: 15 lines with their keys, Make virtual before Click through and Make virtual all before Close all, and nothing else"),
        opens && lines == lines_with("Close this terminal"),
        &lines,
    );
    let greys = qa.ask(move |app, _| grey(app, w));
    qa.check(
        format!("window {w}: Copy is grey while no text is marked, and no other line"),
        greys == ["Copy"],
        &greys,
    );
    let worn = qa.ask(move |app, _| (is_grey(app, w), thin_lines(app, w), wears(app, w, t)));
    qa.check(
        format!("window {w}: the menu wears its own grey, with five thin lines between its six groups, and not the colour of the terminal"),
        worn.0 && worn.1 == 5 && worn.2.as_ref().is_some_and(|(_, letters)| *letters != LETTERS.code()),
        &worn,
    );
    let split = qa.clicks_line(w, Act::Side(Side::Split));
    let listed = qa.ask(move |app, _| beside(app, w));
    let five = ["Up", "⌘⇧↑", "Down", "⌘⇧↓", "Left", "⌘⇧←", "Right", "⌘⇧→", "Virtual", "⌘B"];
    qa.check(
        format!("window {w}: the line Split opens a side list with its five lines and their keys"),
        split && listed == five,
        &listed,
    );
    let worn = qa.ask(move |app, _| (is_grey(app, w), thin_lines(app, w)));
    qa.check(
        format!("window {w}: the side list is grey as the menu, and has a thin line between the four directions and Virtual"),
        worn == (true, 6),
        worn,
    );
    let palette = qa.clicks_line(w, Act::Side(Side::Palette));
    let nine = qa.ask(move |app, _| count_of(app, w, |act| matches!(act, Act::Palette(_))));
    qa.check(
        format!("window {w}: the line Palette opens a side list with nine palettes"),
        palette && nine == 9,
        nine,
    );
    let colour = qa.clicks_line(w, Act::Side(Side::Colour));
    let names = qa.ask(move |app, _| beside(app, w));
    let six = ["Cyan", "Green", "Amber", "Pink", "Lime", "White"];
    qa.check(
        format!("window {w}: the line Color opens a side list with the six colours of the settings, by their names"),
        colour && names == six,
        &names,
    );
    let closed = qa.closes_menu(w);
    qa.check(
        format!("window {w}: Esc closes the side list and the menu"),
        closed,
        (),
    );
}

/// A palette and a colour from the side lists change the terminal they were chosen on.
fn by_the_menu(qa: &mut Qa, w: usize, t: u8) {
    let before = qa.ask(move |app, _| wears(app, w, t));
    let chose = qa.choose(w, t, |act| *act == Act::Palette(Palette::Nord));
    let wanted = Palette::Nord.name();
    let worn = qa.until(COMES, move |app| {
        wears(app, w, t).is_some_and(|(palette, _)| palette == wanted)
    });
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: Nord from the side list of Palette is the palette of {t}"),
        chose && worn && before.as_ref().is_some_and(|(palette, _)| *palette != wanted),
        (chose, &before, qa.ask(move |app, _| wears(app, w, t))),
    );
    let letters = before.map(|(_, letters)| letters).unwrap_or_default();
    let was: &'static str = letters.leak();
    let chose = qa.choose(w, t, move |act| {
        matches!(act, Act::Letters(colour) if colour.code() != was)
    });
    let other = qa.until(COMES, move |app| {
        wears(app, w, t).is_some_and(|(_, letters)| letters != was)
    });
    let same = qa.ask(move |app, _| is_grey(app, w));
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: a colour from the side list of Color is the colour of the letters of {t}"),
        chose && other,
        (chose, was, qa.ask(move |app, _| wears(app, w, t))),
    );
    qa.check(
        format!("window {w}: and the menu, which stays open, wears the same grey with the other palette and the other colour"),
        same,
        (),
    );
    qa.types(
        &format!("window {w}: and {t} works after it"),
        w,
        t,
        &format!("worn{w}x{t}"),
    );
}

/// "Right" from the side list of Split. Answers the split, which takes the palette of the one it comes from.
fn split_by_the_menu(qa: &mut Qa, w: usize, main: u8) -> Option<u8> {
    let right = Act::Command(Command::Split(Toward::Right));
    let chose = qa.choose(w, main, move |act| *act == right);
    let opens = qa.ready(w, 2);
    let split = qa.top(w);
    let same = qa.ask(move |app, _| wears(app, w, split) == wears(app, w, main));
    qa.check(
        format!("window {w}: Right from the side list of Split opens {split} right of {main}, with its palette and its colour"),
        chose && opens && split != main && same,
        (chose, opens, split, same),
    );
    if !(chose && opens && split != main) {
        return None;
    }
    qa.types(
        &format!("window {w}: {split} opens"),
        w,
        split,
        &format!("w{w}t{split}e"),
    );
    // On the split the line that closes says so, and in the side list of Split the side that is taken is grey.
    let opens = qa.opens_menu(w, split);
    let lines = qa.ask(move |app, _| texts(app, w));
    let listed = qa.clicks_line(w, Act::Side(Side::Split));
    let greys = qa.ask(move |app, _| grey(app, w));
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: on a split the line says Close this split, and Left is grey in the side list, since {main} stands there"),
        opens && listed && lines == lines_with("Close this split") && greys == ["Copy", "Left"],
        (&lines, &greys),
    );
    Some(split)
}

/// A split that is alone at its place: by the line and by the key it leaves an outline, and a click on that and Cmd
/// with the wheel over it bring it back. It runs on meanwhile.
fn a_split_alone(qa: &mut Qa, w: usize, (main, split): (u8, u8)) {
    let home = qa.outline(w);
    qa.click_on(w, split);
    qa.line("sleep 2; echo q$((40+2))ranon");
    let state = move |app: &App| {
        let desk = app.windows.desk(w).unwrap();
        (
            row(app, w),
            desk.current(),
            empty(app, w),
            desk.numbers().len(),
        )
    };
    type State = (Vec<u8>, Option<u8>, Vec<String>, usize);
    let gone: &'static State =
        Box::leak(Box::new((vec![main], Some(main), vec!["1 virtual".to_owned()], 2)));
    let back: &'static State = Box::leak(Box::new((vec![main, split], Some(split), Vec::new(), 2)));
    let chose = qa.choose(w, split, |act| {
        *act == Act::Command(Command::MakeVirtual)
    });
    let went = qa.until(COMES, move |app| state(app) == *gone);
    qa.check(
        format!("window {w}: Make virtual on {split}, alone at its place, leaves an outline that says 1 virtual: {main} is selected, and the window stays as it is"),
        chose && went && near(qa.outline(w), home),
        (chose, qa.ask(move |app, _| state(app)), qa.outline(w), home),
    );
    let spot = qa.ask(move |app, _| {
        let [left, top, wide, high] = app.windows.desk(w)?.emptied().first()?.place;
        Some(aimed(app, w, [left + wide / 2.0, top + high / 2.0]))
    });
    let Some(spot) = spot else { return };
    qa.click(w, spot, NONE);
    let came = qa.until(COMES, move |app| state(app) == *back);
    let ran = qa.until(COMES, move |app| {
        text(app, w, split).iter().any(|line| line == "q42ranon")
    });
    qa.check(
        format!("window {w}: a click on the outline brings {split} back, selected, and it ran on meanwhile"),
        came && ran,
        (came, ran, qa.ask(move |app, _| state(app))),
    );
    qa.makes_virtual(w);
    let went = qa.until(COMES, move |app| state(app) == *gone);
    qa.check(
        format!("window {w}: Cmd-Shift-M with {split} selected makes that split virtual, and not the terminal"),
        went && qa.ask(move |app, _| app.shown.contains_key(&w)),
        qa.ask(move |app, _| state(app)),
    );
    // A split into the place that stands empty is refused, and an arrow passes over it to nothing.
    qa.keys(&[(WAYS_RIGHT, "")], CMD | Held::Shift);
    qa.lets_go(w);
    nap(WATCHED);
    let said = qa.notice(w);
    qa.check(
        format!("window {w}: no split can be made into the place that stands empty, and Draken says why"),
        said.as_deref() == Some("A split stands there: Cmd B adds a virtual one behind it")
            && qa.ask(move |app, _| state(app)) == *gone,
        (said, qa.ask(move |app, _| state(app))),
    );
    nap(RESTS);
    qa.wheel(w, spot, [0.0, -PICTURE], CMD);
    nap(WATCHED);
    qa.release(w);
    let came = qa.until(COMES, move |app| state(app) == *back);
    let no_drum = qa.ask(move |app, _| app.windows.desk(w).unwrap().drum().is_none());
    qa.check(
        format!("window {w}: Cmd with the wheel over the outline brings {split} back too, and opens no drum"),
        came && no_drum,
        (came, no_drum, qa.ask(move |app, _| state(app))),
    );
    qa.types(
        &format!("window {w}: and typing goes to {split}"),
        w,
        split,
        &format!("back{w}x{split}"),
    );
}

/// The arrow to the right, as the Mac names it.
const WAYS_RIGHT: char = '\u{f703}';

/// With a virtual one behind it a split goes behind, and that one is seen.
fn one_behind_another(qa: &mut Qa, w: usize, (main, split): (u8, u8)) {
    qa.click_on(w, split);
    qa.command('b');
    qa.lets_go(w);
    let opens = qa.ready(w, 3);
    let front = qa.top(w);
    // Its own mark, by which its saved text is known at the end of a whole QA.
    qa.types(
        &format!("window {w}: {front} opens in front of {split}"),
        w,
        front,
        &format!("w{w}t{front}e"),
    );
    let chose = qa.choose(w, front, |act| {
        *act == Act::Command(Command::MakeVirtual)
    });
    let stepped = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        row(app, w) == [main, split] && desk.current() == Some(split) && empty(app, w).is_empty()
    });
    let all = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers().len());
    qa.check(
        format!("window {w}: Make virtual on {front}, which has {split} behind it, puts it behind: {split} is seen and selected, no place stands empty, and all three run"),
        opens && chose && stepped && all == 3,
        (opens, chose, stepped, all, qa.row(w)),
    );
}

/// Cmd-M took the next monster before issue 34. It is no key now.
fn cmd_m_is_no_key(qa: &mut Qa, w: usize, t: u8) {
    qa.click_on(w, t);
    let before = qa.ask(move |app, _| (worn(app), text(app, w, t)));
    qa.command('m');
    qa.lets_go(w);
    nap(2 * WATCHED);
    let after = qa.ask(move |app, _| (worn(app), text(app, w, t), sheets(app, w)));
    qa.check(
        format!("window {w}: Cmd-M is no key any more: no look changes, nothing opens, and the program gets no letter"),
        after.0 == before.0 && after.1 == before.1 && after.2 == 0,
        after.2,
    );
}

/// The side list of See history: the folder with all it holds, then the days, the newest first.
fn history(qa: &mut Qa, w: usize, t: u8) {
    qa.click_on(w, t);
    let saved = qa.save(w, None);
    let opens = qa.opens_menu(w, t);
    let listed = qa.clicks_line(w, Act::Side(Side::History));
    let read = qa.until(READ, move |app| {
        count_of(app, w, |act| matches!(act, Act::Folder(Some(_)))) > 0
    });
    let said = qa.ask(move |app, _| beside(app, w));
    let days = qa.ask(move |app, _| {
        let sheets = app.windows.desk(w).unwrap().sheets();
        let Some(sheet) = sheets.last() else {
            return Vec::new();
        };
        let day = |piece: &crate::sheet::Piece| match &piece.act {
            Some(Act::Folder(Some(day))) => Some(day.clone()),
            _ => None,
        };
        let mut all: Vec<String> = sheet.pieces.iter().filter_map(day).collect();
        all.dedup();
        all
    });
    let newest_first = days.windows(2).all(|pair| pair[0] > pair[1]);
    let right = said.first().is_some_and(|folder| folder == "~/draken")
        && said.get(1).is_some_and(|all| all.contains("day"))
        && !days.is_empty()
        && days.iter().all(|day| crate::history::is_day(day))
        && said.iter().any(|one| one.contains("file"));
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: See history lists the folder with all it holds and each day with its files, the newest first"),
        saved.is_some() && opens && listed && read && right && newest_first,
        (saved.is_some(), read, &said, &days),
    );
}

/// With the main terminal selected Cmd-Shift-M hides the terminal with all its splits, as before issue 34. It is
/// taken again from the drum of Draken and answers the window that displays it then.
fn with_all_its_splits(qa: &mut Qa, w: usize, main: u8) -> Option<usize> {
    let before = qa.ask(move |app, _| (roots(app), clusters::stand(app, w)));
    qa.click_on(w, main);
    qa.makes_virtual(w);
    let hidden = qa.until(COMES, move |app| {
        !app.shown.contains_key(&w) && shows(app, main).is_none()
    });
    let kept = qa.ask(|app, _| roots(app)) == before.0;
    qa.check(
        format!("window {w}: Cmd-Shift-M with the main terminal {main} selected hides the terminal with all its splits: the window goes, and the list keeps it"),
        hidden && kept,
        (hidden, kept),
    );
    nap(2 * WATCHED);
    let from = qa.front();
    let rests = qa.calls(from);
    let turned = qa.turns_to(from, Shows::Terminal(main));
    nap(2 * WATCHED);
    qa.keys(&[RETURN], NONE);
    let comes = qa.until(COMES, move |app| shows(app, main).is_some());
    let now = qa.ask(move |app, _| shows(app, main))?;
    let ready = comes && qa.ready(now, 3);
    nap(2 * WATCHED);
    let stands = qa.ask(move |app, _| clusters::stand(app, now));
    let same: Vec<_> = stands.iter().map(|one| (one.0, one.1)).collect();
    let was: Vec<_> = before.1.iter().map(|one| (one.0, one.1)).collect();
    qa.check(
        format!("taken from the drum of Draken, {main} is displayed again with its splits where they stood"),
        rests && turned && ready && same == was,
        (rests, turned, ready, &stands, &before.1),
    );
    qa.bring(now);
    qa.types(
        &format!("window {now}: and typing goes to it"),
        now,
        qa.top(now),
        &format!("again{now}"),
    );
    Some(now)
}

/// A form of the drum: that of Draken, that of all terminals, and that of the place of a split.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Form {
    Called,
    List,
    Place,
}

impl Qa {
    /// Opens a drum in one of its forms. Answers how high its picture in the middle is.
    fn opens_drum(&self, w: usize, form: Form) -> f32 {
        match form {
            Form::Called => {
                self.calls(w);
            }
            Form::List | Form::Place => {
                self.bring(w);
                self.holds(w, true);
                let key = if form == Form::List { 'J' } else { 'j' };
                self.keys(&[(key, &key.to_string())], CMD);
                self.until(COMES, move |app| {
                    app.windows.desk(w).unwrap().drum().is_some()
                });
            }
        }
        nap(WATCHED);
        self.ask(move |app, _| high(app, w))
    }

    /// Closes the drum that was opened so, and takes nothing from it.
    fn closes_drum(&self, w: usize, form: Form) {
        if form == Form::Called {
            self.lets_go(w);
            self.leaves(w);
        } else {
            self.keys(&[ESCAPE], CMD);
            nap(WATCHED);
            self.release(w);
            self.lets_go(w);
        }
        self.until(COMES, move |app| {
            app.windows.desk(w).unwrap().drum().is_none()
        });
        nap(RESTS);
    }
}

/// The drum is resized again and again, in each of its forms and to both ends. After each time every form of it, here
/// and in another window, has the last size that was given, and the look file has it.
fn sizes(qa: &mut Qa, w: usize, split: u8) {
    let other = 2;
    // The drum of a place needs more than one at the place of the selected split.
    qa.bring(w);
    qa.click_on(w, split);
    let rounds: [(Form, char, usize, i32); 7] = [
        (Form::Called, '+', 3, 3),
        (Form::List, '-', 5, -2),
        (Form::Place, '+', 1, -1),
        (Form::Called, '-', 14, ENDS[0]),
        (Form::List, '+', 22, ENDS[1]),
        (Form::Place, '-', 4, 3),
        (Form::Called, '-', 9, -6),
    ];
    qa.opens_drum(w, Form::Called);
    qa.command('0');
    nap(WATCHED);
    let first = qa.ask(move |app, _| high(app, w));
    qa.closes_drum(w, Form::Called);
    let mut seen: Vec<(i32, f32)> = vec![(0, first)];
    let mut wrong = Vec::new();
    for (round, (form, key, times, wanted)) in rounds.into_iter().enumerate() {
        qa.opens_drum(w, form);
        for _ in 0..times {
            qa.command(key);
        }
        nap(WATCHED);
        let given = qa.ask(move |app, _| (high(app, w), kept(app, w).0));
        qa.closes_drum(w, form);
        // Every form of it in this window, and the drum of Draken in another one.
        let mut after = Vec::new();
        for (window, form) in [
            (w, Form::Called),
            (w, Form::List),
            (w, Form::Place),
            (other, Form::Called),
        ] {
            let high = qa.opens_drum(window, form);
            let steps = qa.ask(move |app, _| kept(app, window).0);
            qa.closes_drum(window, form);
            after.push((high, steps));
        }
        qa.bring(w);
        let written = look_file()
            .lines()
            .any(|line| line.replace(' ', "") == format!("drum_steps={wanted}"));
        let right = given.1 == wanted
            && given.0 > 0.0
            && after.iter().all(|one| *one == given)
            && written;
        if !right {
            wrong.push((round, form, wanted, given, after, written));
        }
        seen.push((wanted, given.0));
    }
    qa.check(
        format!("window {w}: the drum is resized seven times, in each of its three forms and to both ends: each time all three forms, and the drum of Draken in window {other}, have the last size given, and the look file has it"),
        wrong.is_empty(),
        &wrong,
    );
    let in_order = seen.iter().all(|(steps, high)| {
        seen.iter().all(|(others, other)| {
            (steps < others) == (high < other) && (steps == others) == (high == other)
        })
    });
    qa.check(
        format!("window {w}: a larger step is a larger drum and the same step the same drum, from {} to {}; beyond either end nothing changes", ENDS[0], ENDS[1]),
        in_order,
        &seen,
    );
    // Cmd 0 gives the first size back, in every form.
    qa.opens_drum(w, Form::List);
    qa.command('0');
    nap(WATCHED);
    let back = qa.ask(move |app, _| (high(app, w), kept(app, w).0));
    qa.closes_drum(w, Form::List);
    let called = qa.opens_drum(w, Form::Called);
    qa.closes_drum(w, Form::Called);
    qa.check(
        format!("window {w}: Cmd 0 gives the first size back, for every form of the drum"),
        back == (first, 0) && called == first,
        (back, called, first),
    );
}

/// With the drum open the keys of the transparency change the drum and no terminal, and the drum keeps it.
fn darkness(qa: &mut Qa, w: usize) {
    qa.calls(w);
    let look = qa.ask(|app, _| worn(app));
    let step = qa.ask(move |app, _| app.windows.desk(w).unwrap().config().opacity_step);
    let now = |qa: &Qa| {
        nap(WATCHED);
        qa.ask(move |app, _| kept(app, w).1)
    };
    let first = now(qa);
    let mut levels = Vec::new();
    for key in ['[', ']', ']', 'g', 'g', '['] {
        qa.command(key);
        levels.push(now(qa));
    }
    qa.lets_go(w);
    let near = |one: f32, other: f32| (one - other).abs() < 0.001;
    let [darker, back, clearer, solid, again, last] = levels[..] else {
        return;
    };
    let steps = near((darker - first).abs(), step)
        && near(back, first)
        && near((clearer - first).abs(), step)
        && !near(darker, clearer);
    qa.check(
        format!("window {w}: with the drum open Cmd [ and Cmd ] make the drum darker and clearer by one step, and Cmd G solid and as it was"),
        steps && near(solid, 1.0) && near(again, clearer) && near(last, first),
        (first, &levels, step),
    );
    let same = qa.ask(|app, _| worn(app)) == look;
    qa.check(
        format!("window {w}: and no terminal changes its look meanwhile"),
        same,
        (),
    );
    // Left darker by a step, it is called again as dark, here and in another window; then it is put back.
    qa.command('[');
    let left = now(qa);
    qa.lets_go(w);
    qa.leaves(w);
    qa.calls(w);
    let again = now(qa);
    qa.leaves(w);
    qa.calls(2);
    let there = qa.ask(|app, _| kept(app, 2).1);
    qa.leaves(2);
    let written = look_file().contains("drum_opacity");
    qa.calls(w);
    qa.command(']');
    let put_back = now(qa);
    qa.lets_go(w);
    qa.leaves(w);
    qa.check(
        format!("window {w}: the darkness that was given last is that of the drum when it is called again, here and in window 2, and the look file has it"),
        !near(left, first) && near(again, left) && near(there, left) && written && near(put_back, first),
        (first, left, again, there, written, put_back),
    );
}

/// The drum stays open while another window of Draken is in front, and Esc closes it when its window is back.
fn stays(qa: &mut Qa, w: usize) {
    let rests = qa.calls(w);
    qa.bring(2);
    nap(4 * WATCHED);
    let open = qa.ask(move |app, _| drum(app, w).is_some());
    qa.bring(w);
    nap(WATCHED);
    let still = qa.ask(move |app, _| drum(app, w).is_some());
    let gone = qa.leaves(w);
    qa.check(
        format!("window {w}: its drum stays open while window 2 is in front, and Esc closes it when window {w} has the keys again"),
        rests && open && still && gone,
        (rests, open, still, gone),
    );
}

/// The outline of the drum, the same menu on the drum with what is grey there, Make virtual on a picture, and Return
/// on an outline.
/// Item 42: every turn of the drum gives the front the next phrase of Sun Tzu. The drum of Draken is open and rests on
/// its front. It is turned down, up again, twice more, and called anew.
fn phrases(qa: &mut Qa, w: usize) {
    let mut said = vec![qa.ask(move |app, _| phrase(app, w))];
    let mut turned = true;
    for key in [DOWN, UP, DOWN, DOWN, UP, UP] {
        let before = qa.ask(move |app, _| drum(app, w).map(|one| one.1));
        qa.keys(&[key], NONE);
        turned &= qa.until(COMES, move |app| {
            drum(app, w).map(|one| one.1) != before
        });
        nap(2 * WATCHED);
        said.push(qa.ask(move |app, _| phrase(app, w)));
    }
    let front = qa.ask(move |app, _| drum(app, w).and_then(|one| one.1));
    let next = said.windows(2).all(|two| two[0] != two[1]);
    let mut different = said.clone();
    different.sort_unstable();
    different.dedup();
    qa.check(
        format!("window {w}: every turn of the drum gives the front another phrase of Sun Tzu: six turns, down and up, seven phrases, and the turns back bring none of before"),
        turned && front == Some(Shows::Front) && next && different.len() == 7 && !said[0].is_empty(),
        (turned, front, &said),
    );
    qa.lets_go(w);
    let gone = qa.leaves(w);
    let kept = qa.ask(move |app, _| phrase(app, w));
    let rests = qa.calls(w);
    let again = qa.ask(move |app, _| phrase(app, w));
    qa.check(
        format!("window {w}: closed and called again, the drum flies in and the front has the phrase it had: the flight is no turn"),
        gone && rests && kept == said[6] && again == said[6],
        (gone, rests, kept, again),
    );
}

fn on_the_drum(qa: &mut Qa, w: usize, main: u8) {
    let rests = qa.calls(w);
    let (count, all) = qa.ask(move |app, _| (drum(app, w).map(|one| one.0), roots(app).len()));
    qa.check(
        format!("window {w}: the drum of Draken has its front, the {all} terminals and one outline"),
        rests && count == Some(pictures(all)),
        (rests, count, all),
    );
    phrases(qa, w);
    for (on, wanted) in [(Shows::Empty(0), "an outline"), (Shows::Front, "the front")] {
        let closes = "Close this terminal";
        let turned = qa.turns_to(w, on);
        nap(2 * WATCHED);
        let opens = qa.opens_menu_on_drum(w);
        let (lines, greys, open) =
            qa.ask(move |app, _| (texts(app, w), grey(app, w), drum(app, w).is_some()));
        // Make virtual is the line after Split: there is nothing to point at here.
        let mut grey_there = FOR_ONE.to_vec();
        grey_there.insert(1, "Make virtual");
        let same = qa.ask(move |app, _| is_grey(app, w));
        qa.check(
            format!("window {w}: a right click on {wanted} of the drum opens the same menu over it, in the same grey, and the drum stays"),
            turned && opens && open && same && lines == lines_with(closes),
            (turned, opens, open, same, &lines),
        );
        qa.check(
            format!("window {w}: on {wanted} the lines that need a terminal are grey, Make virtual among them, and Make virtual all is not"),
            greys == grey_there,
            &greys,
        );
        let closed = qa.closes_menu(w);
        let open = qa.ask(move |app, _| drum(app, w).is_some());
        qa.check(
            format!("window {w}: Esc closes that menu, and the drum stays"),
            closed && open,
            (closed, open),
        );
    }
    // The picture of the terminal that this window displays.
    let turned = qa.turns_to(w, Shows::Terminal(main));
    nap(2 * WATCHED);
    let opens = qa.opens_menu_on_drum(w);
    let (lines, greys) = qa.ask(move |app, _| (texts(app, w), grey(app, w)));
    qa.check(
        format!("window {w}: on the picture of {main} the line that closes says Close with all its splits, and Make virtual is not grey"),
        turned && opens && lines == lines_with("Close with all its splits") && greys == ["Copy"],
        (&lines, &greys),
    );
    let chose = qa.clicks_line_on_drum(w, Act::Command(Command::MakeVirtual));
    let hidden = qa.until(COMES, move |app| shows(app, main).is_none());
    let state = qa.ask(move |app, _| {
        (
            drum(app, w).is_some(),
            app.windows.desk(w).is_some_and(|desk| desk.has(main)),
            sheets(app, w),
        )
    });
    qa.check(
        format!("window {w}: Make virtual on that picture hides {main} with its splits, this window keeps it, and the drum stays open"),
        chose && hidden && state == (true, true, 0),
        (chose, hidden, state),
    );
    let turned = qa.turns_to(w, Shows::Terminal(main));
    nap(2 * WATCHED);
    let opens = qa.opens_menu_on_drum(w);
    let greys = qa.ask(move |app, _| grey(app, w));
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: on the picture of {main}, which is out of sight now, Make virtual is grey"),
        turned && opens && greys.iter().any(|one| one == "Make virtual"),
        &greys,
    );
    qa.keys(&[RETURN], NONE);
    let back = qa.until(COMES, move |app| {
        shows(app, main) == Some(w) && drum(app, w).is_none()
    });
    qa.check(
        format!("window {w}: taken with Return, {main} is displayed here again, and the drum is closed"),
        back,
        qa.ask(move |app, _| (shows(app, main), drum(app, w))),
    );
    // Return on an outline makes a terminal more, where Cmd T on the drum puts one.
    let before = qa.ask(|app, _| roots(app));
    qa.calls(w);
    let turned = qa.turns_to(w, Shows::Empty(0));
    nap(2 * WATCHED);
    qa.keys(&[RETURN], NONE);
    let made = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        drum(app, w).is_none() && desk.shows_root().is_some_and(|root| root != main)
    });
    let new = qa.top(w);
    let now = qa.ask(|app, _| roots(app));
    qa.check(
        format!("window {w}: Return on the outline makes terminal {new} in this window, and the drum is closed"),
        turned && made && now.len() == before.len() + 1 && !before.contains(&new),
        (turned, made, now.len(), before.len()),
    );
    qa.types(
        &format!("window {w}: and typing goes to {new}"),
        w,
        new,
        &format!("w{w}t{new}e"),
    );
}

// ---- two runs of their own, in one home: all virtual and all closed, and then a second start

/// The window in which a question is asked.
fn asked(app: &App) -> Option<usize> {
    let mut all = app.windows.order().into_iter();
    all.find(|w| {
        let desk = app.windows.desk(*w);
        desk.is_some_and(|desk| desk.question().is_some())
    })
}

/// The window whose drum of Draken is open, with how many pictures it has.
fn open_drum(app: &App) -> Option<(usize, usize)> {
    let mut all = app.windows.order().into_iter();
    all.find_map(|w| drum(app, w).map(|(count, _)| (w, count)))
}

impl Qa {
    /// "Close all" from the menu of a terminal, and one of the answers to its question. Answers whether it asked
    /// with the words of all terminals.
    fn closes_all(&mut self, w: usize, t: u8, reply: Reply) -> bool {
        let chose = self.choose(w, t, |act| *act == Act::Command(Command::CloseAll));
        let asks = self.until(COMES, |app| asked(app).is_some());
        let words = self.ask(|app, _| {
            let desk = asked(app).and_then(|w| app.windows.desk(w));
            desk.and_then(|desk| desk.question())
        });
        nap(2 * WATCHED);
        let Some(on) = self.ask(|app, _| asked(app)) else {
            return false;
        };
        let wanted = Act::Answer(reply);
        let spot = self.ask(move |app, _| spot_of(app, on, &|act| *act == wanted));
        if let Some(spot) = spot {
            self.click(on, spot, NONE);
        }
        let answered = self.until(COMES, |app| asked(app).is_none());
        let right = "Save the text of all terminals before they close?";
        chose && asks && spot.is_some() && answered && words.as_deref() == Some(right)
    }
}

/// A run of its own, since it puts every terminal out of sight and then closes them all. The drum that Draken begins
/// with is left larger and darker for the start after it; then three windows, "Make virtual all" from the menu of a
/// terminal, a take from the drum, and "Close all" with both answers.
pub fn alone(qa: &mut Qa) {
    let w = 1;
    let comes = qa.until(COMES, move |app| drum(app, w).is_some());
    nap(FLIGHT);
    let before = qa.ask(move |app, _| kept(app, w));
    for _ in 0..LEFT {
        qa.command('+');
    }
    qa.command('[');
    qa.lets_go(w);
    nap(WATCHED);
    let left = qa.ask(move |app, _| kept(app, w));
    println!("expect drum_steps {}", left.0);
    qa.check(
        format!("a run of its own: the drum that Draken begins with is made {LEFT} steps larger and one step darker, for the start after this run"),
        comes && before.0 == 0 && left.0 == LEFT && (left.1 - before.1).abs() > 0.05,
        (before, left),
    );
    qa.keys(&[RETURN], NONE);
    let opens = qa.ready(w, 1);
    let first = qa.top(w);
    qa.check("Return on the front makes the first terminal", opens, ());
    qa.types(
        &format!("window {w}: {first} opens"),
        w,
        first,
        &format!("w{w}t{first}e"),
    );
    let mut tags = vec![format!("w{w}t{first}e")];
    let mut last = (w, first);
    for _ in 0..2 {
        let Some(more) = window_of_its_own(qa) else {
            return;
        };
        tags.push(format!("w{}t{}e", more.0, more.1));
        last = more;
    }
    println!("expect closed_all {}", tags.join(","));
    all_virtual(qa, last, first);
}

/// "Make virtual all" from the menu of a terminal: no terminal is displayed, one window keeps them all with the drum
/// open, and nothing is asked. Then one is taken, and all are closed.
fn all_virtual(qa: &mut Qa, (w, t): (usize, u8), first: u8) {
    let opens = qa.opens_menu(w, t);
    let greys = qa.ask(move |app, _| grey(app, w));
    qa.closes_menu(w);
    qa.check(
        format!("window {w}: on a terminal Make virtual and Make virtual all both work: Copy alone is grey"),
        opens && greys == ["Copy"],
        &greys,
    );
    let chose = qa.choose(w, t, |act| {
        *act == Act::Command(Command::MakeVirtualAll)
    });
    let gone = qa.until(COMES, |app| {
        let none = roots(app).iter().all(|root| shows(app, *root).is_none());
        none && open_drum(app).is_some()
    });
    nap(FLIGHT);
    let state = qa.ask(|app, _| {
        (
            roots(app).len(),
            app.windows.order(),
            open_drum(app),
            asked(app),
            this_app().isHidden(),
        )
    });
    let keeper = state.2.map_or(w, |(keeper, _)| keeper);
    qa.check(
        "Make virtual all from the menu of a terminal: none of the 3 terminals is displayed, one window keeps them all with the drum of Draken open, nothing is asked, and Draken stays in sight",
        chose && gone && state == (3, vec![keeper], Some((keeper, pictures(3))), None, false),
        (chose, gone, &state),
    );
    let turned = qa.turns_to(keeper, Shows::Front);
    nap(2 * WATCHED);
    let opens = qa.opens_menu_on_drum(keeper);
    let greys = qa.ask(move |app, _| grey(app, keeper));
    qa.closes_menu(keeper);
    let both = ["Make virtual", "Make virtual all"].map(|line| greys.iter().any(|one| one == line));
    qa.check(
        "with all virtual, Make virtual and Make virtual all are grey on the front of the drum, and Close all is not",
        turned && opens && both == [true, true] && !greys.iter().any(|one| one == "Close all"),
        &greys,
    );
    let turned = qa.turns_to(keeper, Shows::Terminal(first));
    nap(2 * WATCHED);
    qa.keys(&[RETURN], NONE);
    let comes = qa.until(COMES, move |app| shows(app, first).is_some());
    let now = qa.ask(move |app, _| shows(app, first)).unwrap_or(keeper);
    // The window that keeps all three displays it.
    let ready = comes && qa.ready(now, 3);
    qa.check(
        format!("taken from the drum with Return, {first} is displayed again"),
        turned && ready,
        (turned, comes, now),
    );
    qa.types(
        "and it ran on meanwhile: typing goes to it",
        now,
        first,
        "takenfromall",
    );
    close_all(qa, now, first);
}

/// "Close all" asks once: "Keep it open" leaves all as it is, and yes saves the text of every terminal and closes
/// them. Draken stays with its drum, and makes a terminal again.
fn close_all(qa: &mut Qa, w: usize, t: u8) {
    let asked_once = qa.closes_all(w, t, Reply::Stay);
    nap(2 * WATCHED);
    let all = qa.ask(|app, _| (roots(app).len(), asked(app)));
    qa.check(
        "Close all asks once whether the text of all terminals is saved, and on Keep it open nothing closes",
        asked_once && all == (3, None),
        (asked_once, all),
    );
    let asked_again = qa.closes_all(w, t, Reply::Yes);
    let closed = qa.until(COMES, |app| roots(app).is_empty());
    nap(FLIGHT);
    let state = qa.ask(|app, _| (app.windows.order().len(), open_drum(app), this_app().isHidden()));
    let keeper = state.1.map_or(w, |(keeper, _)| keeper);
    qa.check(
        "on yes every terminal closes, and Draken stays in sight with one window and its drum: the front and six outlines",
        asked_again && closed && state == (1, Some((keeper, pictures(0))), false),
        (asked_again, closed, state),
    );
    qa.keys(&[RETURN], NONE);
    let opens = qa.ready(keeper, 1);
    let new = qa.top(keeper);
    qa.check(
        format!("Return on the front makes terminal {new} after all were closed"),
        opens,
        (),
    );
    qa.types(
        "and typing goes to it",
        keeper,
        new,
        &format!("w{keeper}t{new}e"),
    );
}

/// The second start in the same home: the drum that Draken begins with has the size and the darkness that were left,
/// as the look file has them.
pub fn remembered(qa: &mut Qa) {
    let w = 1;
    let comes = qa.until(COMES, move |app| drum(app, w).is_some());
    nap(FLIGHT);
    let begun = qa.ask(move |app, _| (kept(app, w), high(app, w)));
    let file = look_file();
    let written = |name: &str| {
        let line = file.lines().find(|line| line.starts_with(name))?;
        line.split('=').nth(1)?.trim().parse::<f32>().ok()
    };
    let (steps, dark) = (written("drum_steps"), written("drum_opacity"));
    qa.check(
        format!("after a restart the drum has the size and the darkness that were left: {LEFT} steps and one step darker than at first, as the look file has them"),
        comes
            && begun.0.0 == LEFT
            && steps == Some(LEFT as f32)
            && dark.is_some_and(|dark| (dark - begun.0.1).abs() < 0.001),
        (comes, begun, steps, dark),
    );
    qa.command('0');
    nap(WATCHED);
    let first = qa.ask(move |app, _| high(app, w));
    for _ in 0..LEFT {
        qa.command('+');
    }
    nap(WATCHED);
    let again = qa.ask(move |app, _| high(app, w));
    qa.lets_go(w);
    qa.check(
        format!("and it is as large as the first size made {LEFT} steps larger"),
        first > 0.0 && first < begun.1 && again == begun.1,
        (first, begun.1, again),
    );
    qa.keys(&[RETURN], NONE);
    let opens = qa.ready(w, 1);
    let top = qa.top(w);
    qa.check("Return on the front makes the first terminal", opens, ());
    qa.types(
        "and typing goes to it",
        w,
        top,
        &format!("w{w}t{top}e"),
    );
}
