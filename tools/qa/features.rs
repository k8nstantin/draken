//! Every feature that a person sets with a key, the menu or the settings panel: the part of specs/qa.xml that was
//! appended with issue 15 on 2026-12-25. script.rs runs it after the parts before it, with its hands and its eyes.

use super::*;
use crate::config::{Config, Tab};
use crate::control::read;
use crate::shape::OneOf;
use crate::sheet::Shows;

/// The windows in which each split is tried: one with two beside each other, one with eight, and one with splits on all
/// four sides.
const TRIED: [usize; 3] = [2, 8, 14];
/// The oldest window: what the keys change there holds in all of them.
const OLDEST: usize = 1;
/// The clipboard of the copy, here and in run.py. The operator's is another one.
const CLIPBOARD: &str = "draken_qa";
/// The kind of text on a clipboard, as the Mac names it.
const TEXT: &str = "public.utf8-plain-text";
/// So long it is waited for something that must not happen, in milliseconds.
const NOTHING_COMES: u64 = 300;
/// The Backspace key as the Mac names it.
const BACKSPACE: (char, &str) = ('\u{7f}', "\u{7f}");
const ESCAPE: (char, &str) = ('\u{1b}', "\u{1b}");

/// How one terminal looks now, on its way too.
#[derive(Debug, Clone, PartialEq)]
struct Worn {
    window: usize,
    number: u8,
    letters: String,
    background: String,
    monster: &'static str,
    /// How solid its letters are, and its background, in thousandths.
    solid: [i32; 2],
    points: f32,
}

/// What is the same in a whole window.
#[derive(Debug, Clone, PartialEq)]
struct Shared {
    window: usize,
    font: String,
    effects: &'static str,
    glow: f32,
    rain: f32,
    through: bool,
}

/// What a step presses, and what has to be different after it.
type Step<T> = (&'static str, char, Held, fn(&mut T));

pub fn all(qa: &mut Qa) {
    let general = qa.ask(|_, _| changes_of_the_operators_clipboard());
    for w in TRIED {
        dimmed(qa, w);
    }
    for w in [OLDEST, TRIED[1]] {
        whole_window(qa, w);
    }
    for w in TRIED {
        copied(qa, w);
    }
    for w in [TRIED[0], TRIED[2]] {
        cleared(qa, w);
        panel(qa, w);
    }
    preview_by_key(qa, TRIED[2]);
    beside(qa, TRIED[2]);
    dissolved(qa);
    solid_and_switch(qa);
    next_window(qa);
    hidden(qa);
    // Only in the oldest window Cmd-0 forgets what is remembered, as the switch of the menu is.
    qa.bring(OLDEST);
    qa.command('0');
    let left = qa.until(COMES, |_| !look_file().contains('='));
    qa.check(
        "after Cmd-0 nothing is remembered in the look file",
        left,
        look_file(),
    );
    let now = qa.ask(|_, _| {
        clip(None);
        changes_of_the_operators_clipboard()
    });
    println!(
        "note  the operator's clipboard was changed meanwhile: {}",
        now != general
    );
}

// ---- how one terminal looks

fn worn(app: &App) -> Vec<Worn> {
    let now = Instant::now();
    let mut windows = app.windows.order();
    windows.sort_unstable();
    let of = |window: usize| {
        let desk = app.windows.desk(window).unwrap();
        let fade = desk.config().glass_fade_ms;
        desk.numbers().into_iter().map(move |number| {
            let one = desk.terminal(number).unwrap();
            let look = &one.look;
            Worn {
                window,
                number,
                letters: look.letters.code(),
                background: look.background.code(),
                monster: look.monster.name(),
                solid: [&look.letters_level, &look.background_level]
                    .map(|level| (level.now(now, fade) * 1_000.0).round() as i32),
                points: one.print.points,
            }
        })
    };
    windows.into_iter().flat_map(of).collect()
}

/// The look of the settings file of the run.
fn plain(one: &mut Worn) {
    one.letters = "#4fd8ff".to_owned();
    one.background = "#000000".to_owned();
    one.monster = "squid";
    one.solid = [1_000, 380];
    one.points = 12.0;
}

/// The keys that change one terminal, each after the one before it.
fn dresses() -> [Step<Worn>; 17] {
    let option = CMD | Held::Option;
    [
        ("Cmd-] dims the background", ']', CMD, |one| {
            one.solid[1] = 280;
        }),
        ("Cmd-[ makes it darker", '[', CMD, |one| one.solid[1] = 380),
        ("Cmd-[ again, darker still", '[', CMD, |one| {
            one.solid[1] = 480;
        }),
        ("Cmd-G makes it solid", 'g', CMD, |one| one.solid[1] = 1_000),
        ("Cmd-G again, as clear as before", 'g', CMD, |one| {
            one.solid[1] = 480;
        }),
        ("Cmd-Option-[ dims the letters", '[', option, |one| {
            one.solid[0] = 900;
        }),
        ("Cmd-Option-[ again, fainter", '[', option, |one| {
            one.solid[0] = 800;
        }),
        ("Cmd-Option-] makes them stronger", ']', option, |one| {
            one.solid[0] = 900;
        }),
        ("Cmd-Shift-G gives full letters", 'G', CMD, |one| {
            one.solid[0] = 1_000;
        }),
        ("Cmd-Shift-G again, as faint as before", 'G', CMD, |one| {
            one.solid[0] = 900;
        }),
        ("Cmd-L takes the next colour", 'l', CMD, |one| {
            one.letters = "#00ff41".to_owned();
        }),
        ("Cmd-Shift-L takes the next background", 'L', CMD, |one| {
            one.background = "#001a08".to_owned();
        }),
        ("Cmd-M takes the next monster", 'm', CMD, |one| {
            one.monster = "fang";
        }),
        ("Cmd-= makes the letters larger", '=', CMD, |one| {
            one.points = 13.0;
        }),
        ("Cmd-Shift-= does too", '+', CMD, |one| one.points = 14.0),
        ("Cmd-- makes them smaller", '-', CMD, |one| {
            one.points = 13.0;
        }),
        ("Cmd-0 gives the look of the settings file", '0', CMD, plain),
    ]
}

/// Every split of a window is dimmed and dressed by key, and no other terminal of any window changes by it.
fn dimmed(qa: &mut Qa, w: usize) {
    qa.bring(w);
    for t in qa.row(w) {
        qa.click_on(w, t);
        qa.command('0');
        let start = qa.ask(|app, _| worn(app));
        let mut stand = qa.wears(
            format!("window {w}, {t}: it begins with the look of the settings file"),
            &start,
            (w, t),
            plain,
        );
        for (what, key, held, change) in dresses() {
            qa.keys(&[(key, &key.to_string())], held);
            stand = qa.wears(
                format!("window {w}, {t}: {what}, and no other changes"),
                stand,
                (w, t),
                change,
            );
            if key == 'g' {
                let solid = stand
                    .iter()
                    .any(|one| (one.window, one.number) == (w, t) && one.solid[1] == 1_000);
                let clear = qa.ask(move |app, _| is_clear(app, w, t));
                qa.check(
                    format!(
                        "window {w}, {t}: what is behind shows through it: {}",
                        !solid
                    ),
                    clear != solid,
                    clear,
                );
            }
            if key == '+' {
                qa.knows_size(
                    &format!("window {w}, {t}: the shell knows how many letters have room now"),
                    w,
                );
            }
            nap(WATCHED);
        }
        qa.types(
            &format!("window {w}, {t}: it works after all of it"),
            w,
            t,
            &format!("look{w}x{t}"),
        );
    }
}

/// Whether anything behind the window shows somewhere in a split.
fn is_clear(app: &App, w: usize, t: u8) -> bool {
    let desk = app.windows.desk(w).unwrap();
    let [left, top, wide, high] = desk.room(t).unwrap().place;
    let now = Instant::now();
    let parts = || (3..=17).map(|i| i as f32 / 20.0);
    parts().any(|y| {
        parts().any(|x| {
            let at = [left + wide * x, top + high * y];
            matches!(desk.shows(at, now), Showing::Behind)
        })
    })
}

// ---- what is the same in a whole window

fn shared(app: &App) -> Vec<Shared> {
    let mut windows = app.windows.order();
    windows.sort_unstable();
    let of = |window: usize| {
        let config = app.windows.desk(window).unwrap().config();
        Shared {
            window,
            font: config.font.clone(),
            effects: config.effects.name(),
            glow: config.glow,
            rain: config.rain,
            through: config.click_through,
        }
    };
    windows.into_iter().map(of).collect()
}

fn look_file() -> String {
    let home = std::env::var("HOME").unwrap();
    let path = std::path::Path::new(&home).join(".config/draken/look.toml");
    // Without a file nothing is remembered.
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The glow, the effects, the rain and the font. In the oldest window they change in all windows and are remembered, in
/// a further one they stay there.
fn whole_window(qa: &mut Qa, w: usize) {
    let steps: [Step<Shared>; 9] = [
        ("Cmd-Shift-] makes the glow stronger", '}', CMD, |one| {
            one.glow = 1.25;
        }),
        ("Cmd-Shift-[ makes it weaker", '{', CMD, |one| {
            one.glow = 1.0;
        }),
        ("Cmd-Shift-[ again, weaker still", '{', CMD, |one| {
            one.glow = 0.75;
        }),
        ("Cmd-E gives all effects", 'e', CMD, |one| {
            one.effects = "full";
        }),
        ("Cmd-E again gives none", 'e', CMD, |one| {
            one.effects = "clean";
        }),
        ("Cmd-Shift-] brings the glow back", '}', CMD, |one| {
            one.effects = "glow";
        }),
        ("Cmd-Shift-] makes it stronger again", '}', CMD, |one| {
            one.glow = 1.0;
        }),
        ("Cmd-R stops the rain", 'r', CMD, |one| one.rain = 0.0),
        ("Cmd-R again, it rains as before", 'r', CMD, |one| {
            one.rain = 0.45;
        }),
    ];
    qa.bring(w);
    let start: &'static [Shared] = qa.ask(|app, _| shared(app)).leak();
    let mut stand = start;
    let place = if w == OLDEST {
        "in every window"
    } else {
        "in this window alone"
    };
    for (what, key, held, change) in steps {
        qa.keys(&[(key, &key.to_string())], held);
        stand = qa.shares(format!("window {w}: {what}, {place}"), stand, w, change);
        nap(2 * WATCHED);
        if key == 'e' {
            let t = qa.top(w);
            qa.types(
                &format!("window {w}: and typing goes on with it"),
                w,
                t,
                &format!("effects{w}{}", stand[w - 1].effects),
            );
        }
    }
    let kept = qa.until(COMES, |_| look_file().contains("rain = 0.45"));
    let wanted = w == OLDEST;
    qa.check(
        format!("window {w}: what its keys change is remembered: {wanted}"),
        kept == wanted,
        look_file(),
    );
    qa.keys(&[('F', "F")], CMD);
    let changes = qa.until(COMES, move |app| {
        let all = shared(app).into_iter().zip(start);
        all.into_iter()
            .all(|(now, old)| (now.font != old.font) == (wanted || now.window == w))
    });
    let fonts = qa.ask(|app, _| shared(app));
    qa.check(
        format!("window {w}: Cmd-Shift-F takes the next font, {place}"),
        changes,
        fonts,
    );
    nap(2 * WATCHED);
    qa.knows_size(
        &format!("window {w}: the shell knows its size in that font"),
        w,
    );
    qa.command('0');
    let back = qa.until(COMES, move |app| shared(app) == start);
    let now = qa.ask(|app, _| shared(app));
    qa.check(
        format!("window {w}: Cmd-0 gives back what the settings file says, {place}"),
        back,
        now,
    );
}

// ---- copying and pasting

/// How often somebody wrote on the operator's own clipboard. What stands there is not read.
fn changes_of_the_operators_clipboard() -> isize {
    unsafe {
        let board: Retained<AnyObject> = msg_send![class!(NSPasteboard), generalPasteboard];
        msg_send![&*board, changeCount]
    }
}

fn clipboard() -> Retained<AnyObject> {
    let name = NSString::from_str(CLIPBOARD);
    unsafe { msg_send![class!(NSPasteboard), pasteboardWithName: &*name] }
}

/// The text on the clipboard of the copy.
fn clipped() -> Option<String> {
    let kind = NSString::from_str(TEXT);
    let text: Option<Retained<NSString>> =
        unsafe { msg_send![&*clipboard(), stringForType: &*kind] };
    text.map(|text| text.to_string())
}

/// Empties the clipboard of the copy, and puts a text there.
fn clip(text: Option<&str>) {
    let board = clipboard();
    let _count: isize = unsafe { msg_send![&*board, clearContents] };
    if let Some(text) = text {
        let (text, kind) = (NSString::from_str(text), NSString::from_str(TEXT));
        let _written: bool = unsafe { msg_send![&*board, setString: &*text, forType: &*kind] };
    }
}

/// The terminals of all windows in which this stands.
fn holders(app: &App, what: &str) -> Vec<(usize, u8)> {
    let all = worn(app).into_iter().map(|one| (one.window, one.number));
    all.filter(|(w, t)| squeezed(app, *w, *t).contains(what))
        .collect()
}

/// Text is copied by key and by the menu, and pasted in another split and in another window.
fn copied(qa: &mut Qa, w: usize) {
    qa.ask(|_, _| clip(Some("before")));
    qa.bring(w);
    let row = qa.row(w);
    let (from, to) = (row[0], row[row.len() - 1]);
    let other = if w == TRIED[0] { TRIED[1] } else { TRIED[0] };
    let there = qa.row(other)[0];
    let word = format!("q42copy{w}");
    let marked = qa.marks(w, from, &format!("copy{w}"), 1);
    qa.command('c');
    let is = qa.clips(&word);
    qa.check(
        format!("window {w}: Cmd-C copies the word that is marked in {from}"),
        marked && is,
        (marked, is),
    );
    let by_key = |qa: &mut Qa| qa.command('v');
    qa.pastes(
        format!("window {w}: Cmd-V pastes it in {to}, and nowhere else"),
        (w, to),
        &word,
        by_key,
    );
    qa.command('c');
    nap(NOTHING_COMES);
    let stays = qa.clips(&word);
    qa.check(
        format!("window {w}: Cmd-C with nothing marked leaves the clipboard as it is"),
        stays,
        stays,
    );
    qa.pastes(
        format!("window {w}: and Cmd-V pastes it in window {other} too"),
        (other, there),
        &word,
        by_key,
    );
    qa.bring(w);
    let marked = qa.marks(w, from, &format!("menu{w}"), 1);
    let clicked = qa.choose(w, from, |act| *act == Act::Command(Command::Copy));
    let word = format!("q42menu{w}");
    let is = qa.clips(&word);
    qa.check(
        format!("window {w}: Copy in the menu copies what is marked"),
        marked && clicked && is,
        (marked, clicked, is),
    );
    qa.pastes(
        format!("window {w}: Paste in the menu pastes it in {to}"),
        (w, to),
        &word,
        |qa: &mut Qa| {
            qa.choose(w, to, |act| *act == Act::Command(Command::Paste));
        },
    );
    let marked = qa.marks(w, from, &format!("lines{w}"), 2);
    qa.command('c');
    let is = qa.clips(&format!("q42lines{w}\nq42lines{w}"));
    qa.check(
        format!("window {w}: two lines are copied as two lines"),
        marked && is,
        (marked, is),
    );
    qa.pastes(
        format!("window {w}: pasted, both stand at the prompt of {to} and none runs"),
        (w, to),
        &format!("q42lines{w}q42lines{w}"),
        by_key,
    );
}

/// Cmd-K forgets what scrolled away in one split, and in no other.
fn cleared(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let row = qa.row(w);
    for t in &row {
        qa.click_on(w, *t);
        qa.line("seq 1 300; echo q$((40+2))clear");
        qa.comes_out(w, *t, "q42clear");
    }
    let gone = row[0];
    qa.click_on(w, gone);
    let before = qa.scrolls(w, gone);
    qa.command('k');
    nap(WATCHED);
    let after = qa.scrolls(w, gone);
    qa.check(
        format!("window {w}: Cmd-K forgets what scrolled away in {gone}"),
        before && !after,
        (before, after),
    );
    let others: Vec<(u8, bool)> = row[1..].iter().map(|t| (*t, qa.scrolls(w, *t))).collect();
    qa.check(
        format!("window {w}: the others keep theirs"),
        others.iter().all(|(_, scrolls)| *scrolls),
        others,
    );
    qa.click_on(w, gone);
    // run.py looks for this one in the saved files, and Cmd-K has just thrown it away.
    qa.types(
        &format!("window {w}: {gone} works after it"),
        w,
        gone,
        &format!("w{w}t{gone}e"),
    );
}

// ---- the settings panel

/// What a parameter is in every window.
fn everywhere(app: &App, name: &str) -> Vec<Option<toml::Value>> {
    let of = |w: usize| {
        let all = app.windows.desk(w).unwrap().config().entries();
        read(&all.into_iter().find(|one| one.name == name)?.value)
    };
    app.windows.order().into_iter().map(of).collect()
}

/// All that is written in the open panel.
fn written(app: &App, w: usize) -> String {
    let sheets = app.windows.desk(w).unwrap().sheets();
    let pieces = sheets.iter().flat_map(|sheet| &sheet.pieces);
    let texts = pieces.filter_map(|piece| match &piece.shows {
        Shows::Text(text, _) => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join("\n")
}

/// The panel with the mouse: each tab, and one parameter of each kind, changed and put back.
fn panel(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let t = *qa.row(w).last().unwrap();
    qa.click_on(w, t);
    qa.command(',');
    let opens = qa.until(COMES, move |app| sheets(app, w) == 1);
    qa.check(format!("window {w}: Cmd-, opens the settings"), opens, ());
    for (name, tab) in Tab::ALL {
        let clicked = qa
            .press_piece(w, move |act| *act == Act::Tab(*tab))
            .is_some();
        let first = Config::about().into_iter().find(|one| one.tab == *tab);
        let first: &'static str = first.unwrap().name.replace('_', " ").leak();
        let shows = qa.until(COMES, move |app| written(app, w).contains(first));
        qa.check(
            format!("window {w}: a click on the tab {name} shows its parameters"),
            clicked && shows,
            (clicked, first),
        );
        nap(WATCHED);
    }
    slid(qa, w, t);
    chosen(qa, w, t);
    typed(qa, w, t);
    qa.keys(&[ESCAPE], NONE);
    let gone = qa.until(COMES, move |app| sheets(app, w) == 0);
    qa.check(format!("window {w}: Esc closes the settings"), gone, ());
    let reached = qa.ask(move |app, _| squeezed(app, w, t).contains("9999"));
    qa.check(
        format!("window {w}: nothing that was typed there reached the shell"),
        !reached,
        qa.last_lines(w, t),
    );
    qa.types(
        &format!("window {w}: typing goes to {t} again"),
        w,
        t,
        &format!("panel{w}"),
    );
}

/// The slider of the background, which is the look of the selected split alone.
fn slid(qa: &mut Qa, w: usize, t: u8) {
    const NAME: &str = "background_opacity";
    qa.press_piece(w, |act| *act == Act::Tab(Tab::Look));
    let start: &'static [Worn] = qa.ask(|app, _| worn(app)).leak();
    let slider = |act: &Act| matches!(act, Act::Slide(slide) if slide.name == NAME);
    let Some((Act::Slide(slide), at)) = qa.piece(w, slider) else {
        return qa.check(format!("window {w}: {NAME} has a slider"), false, ());
    };
    let scale = qa.ask(move |app, _| app.windows.desk(w).unwrap().layout().scale);
    let [from, long] = slide.track.map(|side| f64::from(side / scale));
    qa.down(w, [from + long * 0.8, at[1]], NONE);
    let stand = qa.wears(
        format!("window {w}: a press on the slider of {NAME} takes it there, in {t} alone"),
        start,
        (w, t),
        |one| one.solid[1] = 800,
    );
    qa.drag(w, [-long * 0.6, 0.0], NONE);
    let stand = qa.wears(
        format!("window {w}: it follows the mouse"),
        stand,
        (w, t),
        |one| one.solid[1] = 200,
    );
    qa.up(w, NONE);
    qa.go(w, [from + long * 0.5, at[1]]);
    qa.mouse(w, Kind::MouseMoved, NONE);
    nap(NOTHING_COMES);
    let stand = qa.wears(
        format!("window {w}: let go, it stays"),
        stand,
        (w, t),
        |_| {},
    );
    let clicked = qa.press_piece(w, |act| *act == Act::Reset(NAME)).is_some();
    qa.wears(
        format!("window {w}: its reset puts it back ({clicked})"),
        stand,
        (w, t),
        |one| one.solid[1] = 380,
    );
}

/// What is chosen with one click: a colour, one of several words, a switch, and more of a number.
fn chosen(qa: &mut Qa, w: usize, t: u8) {
    let start: &'static [Worn] = qa.ask(|app, _| worn(app)).leak();
    qa.press_piece(w, |act| *act == Act::Set("letters", "#ffb000".into()));
    let stand = qa.wears(
        format!("window {w}: a click on a colour gives it to {t} alone"),
        start,
        (w, t),
        |one| one.letters = "#ffb000".to_owned(),
    );
    nap(WATCHED);
    qa.press_piece(w, |act| *act == Act::Reset("letters"));
    qa.wears(
        format!("window {w}: and its reset takes it away"),
        stand,
        (w, t),
        |one| one.letters = "#4fd8ff".to_owned(),
    );
    for (tab, name, what) in [
        (Tab::Look, "effects", "one of several words"),
        (Tab::Monster, "monster_moves", "a switch"),
        (Tab::Motion, "decode_ms", "less or more of a number"),
    ] {
        qa.press_piece(w, move |act| *act == Act::Tab(tab));
        let before: &'static _ = &*Box::leak(Box::new(qa.ask(move |app, _| everywhere(app, name))));
        let wanted = move |act: &Act| match act {
            Act::Set(one, value) => *one == name && before[0].as_ref() != Some(value),
            _ => false,
        };
        let Some(Act::Set(_, value)) = qa.press_piece(w, wanted) else {
            qa.check(format!("window {w}: {name} can be clicked"), false, ());
            continue;
        };
        let value: &'static toml::Value = Box::leak(Box::new(value));
        let holds = qa.until(COMES, move |app| {
            let mut all = everywhere(app, name).into_iter();
            all.all(|one| one.as_ref() == Some(value))
        });
        nap(WATCHED);
        qa.press_piece(w, move |act| *act == Act::Reset(name));
        let back = qa.until(COMES, move |app| everywhere(app, name) == *before);
        qa.check(
            format!(
                "window {w}: {name}, {what}: a click changes it in every window, reset puts it back"
            ),
            holds && back,
            (value, holds, back),
        );
    }
}

/// What is typed in a field, what is refused, and what is pasted there.
fn typed(qa: &mut Qa, w: usize, t: u8) {
    qa.press_piece(w, |act| *act == Act::Tab(Tab::Text));
    let start: &'static [Worn] = qa.ask(|app, _| worn(app)).leak();
    qa.fills_in(w, "font_size", |qa| qa.begins("9999"));
    let refused = qa.until(COMES, move |app| written(app, w).contains("Not taken"));
    qa.check(
        format!("window {w}: 9999 points are not taken, and it says what is allowed"),
        refused,
        (),
    );
    nap(WATCHED);
    let stand = qa.wears(
        format!("window {w}: and the letters stay as they are"),
        start,
        (w, t),
        |_| {},
    );
    qa.keys(&[ESCAPE], NONE);
    let stays = qa.until(COMES, move |app| sheets(app, w) == 1);
    qa.fills_in(w, "font_size", |qa| qa.begins("16"));
    let stand = qa.wears(
        format!(
            "window {w}: 16 points are taken, in {t} alone; Esc had left the field only ({stays})"
        ),
        stand,
        (w, t),
        |one| one.points = 16.0,
    );
    nap(WATCHED);
    qa.press_piece(w, |act| *act == Act::Reset("font_size"));
    qa.wears(format!("window {w}: and reset"), stand, (w, t), |one| {
        one.points = 12.0
    });
    qa.press_piece(w, |act| *act == Act::Tab(Tab::Look));
    qa.ask(|_, _| clip(Some("0.75")));
    qa.fills_in(w, "rain", |qa| {
        qa.command('v');
        qa.until(COMES, move |app| written(app, w).contains("0.75"));
    });
    let holds = qa.until(COMES, |app| shared(app).iter().all(|one| one.rain == 0.75));
    nap(WATCHED);
    qa.press_piece(w, |act| *act == Act::Reset("rain"));
    let back = qa.until(COMES, |app| shared(app).iter().all(|one| one.rain == 0.45));
    let rain = qa.ask(|app, _| shared(app));
    qa.check(
        format!("window {w}: Cmd-V pastes into the field, it rains more in every window, reset puts it back"),
        holds && back,
        (holds, back, rain),
    );
}

// ---- from one to the other by key

fn preview_by_key(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let first = qa.shown_terminal(w);
    let split = qa.row(w)[0];
    let opens = move |app: &mut App| {
        let desk = app.windows.desk(w).unwrap();
        desk.preview().is_some_and(|roll| roll.cards().len() > 1)
    };
    let closed = move |app: &mut App| app.windows.desk(w).unwrap().preview().is_none();
    for (key, name, on) in [('j', "Cmd-J", first), ('J', "Cmd-Shift-J", split)] {
        qa.click_on(w, on);
        qa.holds(w, true);
        qa.keys(&[(key, &key.to_string())], CMD);
        let open = qa.until(COMES, opens);
        nap(2 * WATCHED);
        qa.keys(&[ESCAPE], CMD);
        let gone = qa.until(COMES, closed);
        qa.release(w);
        nap(NOTHING_COMES);
        let stays = qa.front() == w && qa.top(w) == on;
        qa.check(
            format!("window {w}: {name} on {on} opens the preview of all terminals, and Esc changes nothing"),
            open && gone && stays,
            (open, gone, qa.front(), qa.top(w)),
        );
    }
    qa.click_on(w, first);
    qa.holds(w, true);
    qa.keys(&[('j', "j")], CMD);
    qa.until(COMES, opens);
    qa.keys(&[('j', "j")], CMD);
    nap(2 * WATCHED);
    let chosen = qa.chosen(w);
    qa.release(w);
    let (window, number) = chosen.unwrap_or((None, 0));
    let comes = qa.until(COMES, move |app| {
        let front = app.windows.order()[0];
        let parts = app.windows.desk(front).unwrap().parts().unwrap();
        front == window.unwrap_or(w) && parts.terminal() == number
    });
    qa.check(
        format!("window {w}: Cmd-J twice and let go takes the one that was chosen"),
        comes && (window, number) != (None, first),
        (chosen, qa.front()),
    );
    qa.bring(w);
    // winit does not say again that Cmd is held, and it has not heard that the script let go.
    qa.holds(w, true);
    let before = qa.shown_terminal(w);
    qa.command('1');
    let comes = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().selected() == Some(1)
    });
    qa.release(w);
    qa.check(
        format!("window {w}: Cmd-1 brings terminal 1 with its splits, from another one"),
        comes && before != 1 && qa.row(w).len() == usize::from(AROUND),
        (before, qa.top(w), qa.row(w)),
    );
}

/// What lies across from the cursor of a split, on a side of it.
fn across(app: &App, w: usize, t: u8, side: Side) -> Option<u8> {
    let desk = app.windows.desk(w).unwrap();
    let places = desk.parts().unwrap().places(&desk.layout());
    let (_, [left, top, wide, high]) = *places.iter().find(|(one, _)| *one == t)?;
    let (grid, cursor) = (desk.room(t)?.grid, desk.terminal(t)?.screen.cursor?);
    let x = grid.origin[0] + grid.cell[0] * (cursor.column as f32 + 0.5);
    let y = grid.origin[1] + grid.cell[1] * (cursor.row as f32 + 0.5);
    let [x, y] = match side {
        Side::Left => [left - 2.0, y],
        Side::Right => [left + wide + 2.0, y],
        Side::Up => [x, top - 2.0],
        Side::Down => [x, top + high + 2.0],
    };
    let holds = |[left, top, wide, high]: [f32; 4]| {
        (left..left + wide).contains(&x) && (top..top + high).contains(&y)
    };
    let mut all = places.iter();
    all.find(|(_, place)| holds(*place)).map(|(one, _)| *one)
}

/// Cmd-Option and an arrow select what lies on that side, and back.
fn beside(qa: &mut Qa, w: usize) {
    qa.bring(w);
    for (i, (side, arrow)) in SIDES.into_iter().enumerate() {
        let (first, inner, _) = qa.of_side(w, side);
        qa.click_on(w, first);
        qa.keys(&[(arrow, "")], CMD | Held::Option);
        let goes = qa.until(2.0, move |app| {
            app.windows.desk(w).unwrap().selected() == Some(inner)
        });
        qa.types(
            &format!(
                "window {w}: Cmd-Option and the arrow {} go to {inner}, and typing too",
                side.name()
            ),
            w,
            inner,
            &format!("beside{w}x{i}"),
        );
        // Left and right are neighbours in the list, and so are up and down.
        let (other, arrow) = SIDES[i ^ 1];
        let wants = qa.ask(move |app, _| across(app, w, inner, other));
        qa.keys(&[(arrow, "")], CMD | Held::Option);
        let back = qa.until(2.0, move |app| {
            app.windows.desk(w).unwrap().selected() == wants
        });
        qa.check(
            format!(
                "window {w}: and the arrow the other way goes to what lies across from its cursor"
            ),
            goes && back && wants.is_some(),
            (goes, wants, qa.top(w)),
        );
    }
}

/// Cmd-Option-Down in a window without splits: the terminal melts away and the one behind it comes, and back.
fn dissolved(qa: &mut Qa) {
    let w = OLDEST;
    qa.bring(w);
    let all = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers());
    if all.len() < 2 {
        qa.command('t');
        qa.ready(w, 2);
        let t = qa.top(w);
        qa.types("Cmd-T opens one more", w, t, &format!("w{w}t{t}e"));
    }
    let before = qa.top(w);
    let mut seen = Vec::new();
    for _ in 0..2 {
        let from = qa.top(w);
        qa.keys(&[(SIDES[3].1, "")], CMD | Held::Option);
        qa.until(COMES, move |app| {
            let desk = app.windows.desk(w).unwrap();
            desk.settled() && desk.selected() != Some(from)
        });
        seen.push(qa.top(w));
        nap(2 * WATCHED);
    }
    qa.check(
        format!("window {w}: Cmd-Option-Down dissolves to the next terminal, and again back"),
        seen[0] != before && seen[1] == before,
        (before, seen),
    );
}

/// A split that is solid lets no click through. Then the switch in the menu: off, no click goes through any glass.
fn solid_and_switch(qa: &mut Qa) {
    let (under, over) = (*HAMMERED.start(), *HAMMERED.end());
    let (home, lower) = (qa.outline(over), qa.outline(under));
    let lay = |qa: &mut Qa| {
        qa.bring(under);
        qa.bring(over);
        nap(NO_DOUBLE.as_millis() as u64);
    };
    qa.bring(over);
    qa.place(over, ([lower.0[0] + 30.0, lower.0[1] + 30.0], home.1));
    lay(qa);
    let row = qa.row(under);
    let mut all = row.into_iter();
    let Some((t, at)) = all.find_map(|t| Some((t, qa.see_through(over, under, t, false)?))) else {
        return qa.check("a letter shows through the glass", false, "no place for it");
    };
    let split = qa.ask(move |app, _| {
        let desk = app.windows.desk(over).unwrap();
        let scale = desk.layout().scale;
        desk.lies(at.map(|side| side as f32 * scale)).unwrap()
    });
    let goes = |qa: &mut Qa, name: String, with_cmd: bool, wanted: bool| {
        lay(qa);
        qa.holds(over, with_cmd);
        qa.click(over, at, if with_cmd { CMD } else { NONE });
        qa.release(over);
        let came = if wanted {
            qa.until(2.0, move |app| app.windows.order()[0] == under)
        } else {
            nap(NOTHING_COMES);
            qa.front() == under
        };
        qa.check(name, came == wanted, (at, t, qa.front()));
        nap(WATCHED);
    };
    qa.click_on(over, split);
    qa.command('g');
    qa.until(COMES, move |app| !is_clear(app, over, split));
    goes(
        qa,
        format!("window {over}: {split} is solid, and a click on it stays there"),
        false,
        false,
    );
    qa.bring(over);
    qa.click_on(over, split);
    qa.command('g');
    qa.until(COMES, move |app| is_clear(app, over, split));
    goes(
        qa,
        format!("window {over}: {split} is clear again, and the click goes to window {under}"),
        false,
        true,
    );
    for on in [false, true] {
        qa.bring(over);
        let clicked = qa.choose(over, split, |act| {
            *act == Act::Command(Command::FlipClickThrough)
        });
        let word = if on { "on" } else { "off" };
        let follow = qa.until(COMES, move |app| {
            shared(app).iter().all(|one| one.through == on)
        });
        qa.check(
            format!("the menu switches the click through the glass {word}, in every window"),
            clicked && follow,
            (clicked, follow),
        );
        for with_cmd in [true, false] {
            let how = if with_cmd {
                "a Cmd-click"
            } else {
                "a click on a letter"
            };
            goes(
                qa,
                format!("it is {word}: {how} goes through the glass: {on}"),
                with_cmd,
                on,
            );
        }
    }
    qa.bring(over);
    qa.command('0');
    qa.place(over, home);
}

/// Cmd-` as often as there are windows: each comes once, and the first one again.
fn next_window(qa: &mut Qa) {
    let first = qa.front();
    let mut all = qa.ask(|app, _| app.windows.order());
    let mut came = Vec::new();
    for _ in 0..all.len() {
        let next = qa.ask(|app, _| *app.windows.order().last().unwrap());
        qa.command('`');
        qa.until(2.0, move |app| app.windows.order()[0] == next);
        let front = qa.front();
        came.push(front);
        let t = qa.top(front);
        qa.types(
            &format!("Cmd-` brings window {next}, and typing goes there"),
            next,
            if front == next { t } else { 0 },
            &format!("next{next}"),
        );
        nap(WATCHED);
    }
    let last = came.last().copied();
    all.sort_unstable();
    let mut each = came.clone();
    each.sort_unstable();
    qa.check(
        "Cmd-` goes through every window once and comes back to the first",
        each == all && last == Some(first),
        (first, came),
    );
}

/// Cmd-H hides all windows. The Dock would bring them back; here the script asks the Mac for it, without the keyboard.
fn hidden(qa: &mut Qa) {
    let w = qa.front();
    let seen = |app: &App| {
        let all = app.shown.values().map(|one| of_mac(&one.window));
        all.filter(|window| window.isVisible()).count()
    };
    let before = qa.ask(move |app, _| seen(app));
    qa.command('h');
    let gone = qa.until(COMES, move |app| this_app().isHidden() && seen(app) == 0);
    let left = qa.ask(move |app, _| seen(app));
    qa.check(
        "Cmd-H hides every window",
        gone && before > 0,
        (before, left),
    );
    nap(2 * WATCHED);
    qa.ask(|_, _| this_app().unhideWithoutActivation());
    let back = qa.until(COMES, move |app| {
        !this_app().isHidden() && seen(app) == before
    });
    let now = qa.ask(move |app, _| seen(app));
    qa.check("shown again, all of them are back", back, (before, now));
    let t = qa.top(w);
    qa.types("and typing goes on where it was", w, t, "hidden");
}

// ---- the hands and the eyes of this part

/// Leaks what a check on the thread of the windows looks at. The copy ends soon after.
fn kept<T>(all: Vec<T>) -> &'static [T] {
    all.leak()
}

impl Qa {
    /// Waits until one terminal looks as wanted and every other one as before. Answers how all have to look now.
    fn wears(
        &mut self,
        name: String,
        before: &[Worn],
        (w, t): (usize, u8),
        change: impl Fn(&mut Worn),
    ) -> &'static [Worn] {
        let mut want = before.to_vec();
        let mut own = want.iter_mut();
        change(own.find(|one| (one.window, one.number) == (w, t)).unwrap());
        let want = kept(want);
        let right = self.until(3.0, move |app| worn(app) == want);
        let wrong = if right {
            Vec::new()
        } else {
            let now = self.ask(|app, _| worn(app));
            let both = now.into_iter().zip(want.iter().cloned());
            both.filter(|(now, want)| now != want).take(3).collect()
        };
        self.check(name, right, wrong);
        want
    }

    /// The same for what holds in a whole window: a key of the oldest one changes all, one of another only that.
    fn shares(
        &mut self,
        name: String,
        before: &[Shared],
        w: usize,
        change: fn(&mut Shared),
    ) -> &'static [Shared] {
        let mut want = before.to_vec();
        let all = want.iter_mut();
        all.filter(|one| w == OLDEST || one.window == w)
            .for_each(change);
        let want = kept(want);
        let right = self.until(3.0, move |app| shared(app) == want);
        let now = self.ask(|app, _| shared(app));
        self.check(name, right, now);
        want
    }

    /// Lets a word come out in a terminal, once or in several rows, and marks it: one with a double click, several with
    /// a drag. Answers whether it is marked.
    fn marks(&mut self, w: usize, t: u8, tag: &str, rows: usize) -> bool {
        self.click_on(w, t);
        let word = format!("q42{tag}");
        // All in one command, so that no prompt stands between them.
        self.line(&vec![format!("echo q$((40+2)){tag}"); rows].join("; "));
        let want: &'static str = vec![word.as_str(); rows].join("\n").leak();
        let line: &'static str = word.leak();
        let found = move |app: &App| -> Option<usize> {
            let text = text(app, w, t);
            let last = text.iter().rposition(|one| one == line)?;
            let first = (last + 1).checked_sub(rows)?;
            // The prompt after it stands too, so nothing moves any more.
            let all = text[first..=last].iter().all(|one| one == line);
            let ends = text[last + 1..].iter().any(|one| !one.is_empty());
            (all && ends).then_some(first)
        };
        if !self.until(COMES, move |app| found(app).is_some()) {
            return false;
        }
        nap(100);
        let row = self.ask(move |app, _| found(app)).unwrap();
        sleep(NO_DOUBLE);
        if rows == 1 {
            let at = self.cell(w, t, 2.3, row);
            self.click(w, at, NONE);
            self.click(w, at, NONE);
        } else {
            let from = self.cell(w, t, 0.1, row);
            let to = self.cell(w, t, line.len() as f64 - 0.1, row + rows - 1);
            self.down(w, from, NONE);
            self.drag(w, [to[0] - from[0], to[1] - from[1]], NONE);
            self.up(w, NONE);
        }
        self.until(2.0, move |app| {
            app.windows.desk_mut(w).unwrap().marked().as_deref() == Some(want)
        })
    }

    /// Whether this comes to stand on the clipboard of the copy.
    fn clips(&self, want: &str) -> bool {
        let want: &'static str = want.to_owned().leak();
        self.until(2.0, move |_| clipped().as_deref() == Some(want))
    }

    /// Pastes in a terminal, and looks that it stands there now and in no further one. Then the line is given up.
    fn pastes(&mut self, name: String, (w, t): (usize, u8), want: &str, paste: impl Fn(&mut Self)) {
        self.bring(w);
        self.click_on(w, t);
        let want: &'static str = want.to_owned().leak();
        let mut before = self.ask(move |app, _| holders(app, want));
        let is_new = !before.contains(&(w, t));
        paste(self);
        let stands = self.stands(w, t, want);
        nap(NOTHING_COMES);
        let mut now = self.ask(move |app, _| holders(app, want));
        now.sort_unstable();
        before.push((w, t));
        before.sort_unstable();
        let runs = self.ask(move |app, _| squeezed(app, w, t).contains("notfound"));
        self.check(
            name,
            is_new && stands && now == before && !runs,
            (is_new, stands, now, before, self.last_lines(w, t)),
        );
        // zsh gives up all lines that are typed, also several.
        self.keys(&[('g', "\u{7}")], Held::Control);
        nap(100);
    }

    /// Whether the wheel over a split finds something above what it shows. It is turned back.
    fn scrolls(&self, w: usize, t: u8) -> bool {
        let at = self.center(w, t);
        let back = move |app: &App| {
            let desk = app.windows.desk(w).unwrap();
            desk.terminal(t).unwrap().screen.scrolled_back
        };
        for _ in 0..6 {
            self.wheel(w, at, [0.0, 60.0], NONE);
            nap(17); // one frame
        }
        let up = self.until(1.0, move |app| back(app) > 0);
        for _ in 0..10 {
            self.wheel(w, at, [0.0, -60.0], NONE);
            nap(17);
        }
        self.until(2.0, move |app| back(app) == 0);
        up
    }

    /// A piece of the open panel, found by turning the wheel over it, and its middle in points of the window.
    fn piece(
        &self,
        w: usize,
        wanted: impl Fn(&Act) -> bool + Copy + Send + 'static,
    ) -> Option<(Act, Point)> {
        let over = self.ask(move |app, _| {
            let [left, top, wide, high] = app.windows.desk(w).unwrap().sheets().last()?.place;
            Some(aimed(app, w, [left + wide / 2.0, top + high * 0.7]))
        })?;
        let find = move |app: &App| {
            let sheets = app.windows.desk(w).unwrap().sheets();
            let sheet = sheets.last()?;
            let mut all = sheet.pieces.iter();
            all.find_map(|piece| {
                let act = piece.act.as_ref().filter(|act| wanted(act))?;
                let [left, top, wide, high] = piece.place;
                let middle = [left + wide / 2.0, top + high / 2.0];
                (sheet.at(middle) == Some(act)).then(|| (act.clone(), aimed(app, w, middle)))
            })
        };
        let here = self.ask(move |app, _| find(app));
        if here.is_some() {
            return here;
        }
        for _ in 0..12 {
            self.wheel(w, over, [0.0, 900.0], NONE);
        }
        for _ in 0..300 {
            let here = self.ask(move |app, _| find(app));
            if here.is_some() {
                return here;
            }
            self.wheel(w, over, [0.0, -32.0], NONE);
            nap(8);
        }
        None
    }

    /// Clicks a piece of the open panel, and answers which it was.
    fn press_piece(
        &mut self,
        w: usize,
        wanted: impl Fn(&Act) -> bool + Copy + Send + 'static,
    ) -> Option<Act> {
        let (act, at) = self.piece(w, wanted)?;
        self.click(w, at, NONE);
        nap(60);
        Some(act)
    }

    /// Clicks the field of a parameter, empties it, writes into it and presses Return.
    fn fills_in(&mut self, w: usize, name: &'static str, writes: impl Fn(&mut Self)) {
        self.press_piece(w, move |act| *act == Act::Edit(name));
        self.keys(&[BACKSPACE; 12], NONE);
        writes(self);
        nap(WATCHED);
        self.keys(&[('\r', "\r")], NONE);
    }
}
