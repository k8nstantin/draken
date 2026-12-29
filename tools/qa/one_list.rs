//! One list for all terminals, in real windows: the drum of the terminals has those of every window, each once and the
//! last one first; a terminal that another window displays trades places with the one here, by the drum and by Cmd and
//! its number; and Cmd-N on the drum displays a hidden one in a window of its own. These came with issue 28 after its QA
//! was written. The part of specs/qa.xml that was appended with issue 32 on 2026-12-26. script.rs runs it.

use super::called::{roots, shown, shows};
use super::clusters::{CLUSTERED, Stands, WATCHED, root_on_screen, stand};
use super::*;

/// A window with one terminal whose number a key has.
const THERE: usize = 2;
const ESCAPE: (char, &str) = ('\u{1b}', "\u{1b}");
/// Longer than the drum takes from one picture to the next, in milliseconds.
const TURNED: u64 = 180;

/// What two windows show, and where: the list, what every window shows, and of each of the two its places and where its
/// main one is on the screen.
type Both = (
    Vec<u8>,
    Vec<(usize, Option<u8>)>,
    [Vec<Stands>; 2],
    [Point; 2],
);

fn both(app: &App, here: usize, there: usize) -> Both {
    let pair = [here, there];
    (
        roots(app),
        shown(app),
        pair.map(|w| stand(app, w)),
        pair.map(|w| root_on_screen(app, w)),
    )
}

/// Whether two places on the screen are the same, to a point and a half.
fn same_place(one: Point, other: Point) -> bool {
    (0..2).all(|i| (one[i] - other[i]).abs() < 1.5)
}

pub fn all(qa: &mut Qa) {
    let here = *CLUSTERED.start();
    each_once(qa, here);
    way_back(qa, here);
    // A cluster of six needs room around its main one, wherever it goes: the other window is put beside this one, where
    // it has that. Where the screen has no room, Draken moves a cluster that comes until it has.
    let home = qa.outline(THERE);
    let beside = qa.ask(move |app, _| root_on_screen(app, here));
    // What comes from there has to have room here, or Draken moves it until it has.
    let room = qa.ask(|_, _| main_screen())[0] - beside[0] - 90.0;
    qa.place(THERE, ([beside[0] + 30.0, beside[1] + 30.0], [home.1[0].min(room), home.1[1]]));
    trades(qa, here, THERE);
    by_number(qa, here, THERE);
    qa.place(THERE, home);
    in_a_window_of_its_own(qa, here);
}

/// Cmd-Shift-J goes through the terminals of all windows, each once, and comes back to the one that is here.
fn each_once(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let (own, all) = (qa.root(w), qa.ask(|app, _| roots(app)));
    let before = qa.ask(|app, _| shown(app));
    qa.lets_go(w);
    let mut came = Vec::new();
    for _ in 0..all.len() {
        qa.keys(&[('J', "J")], CMD);
        nap(TURNED);
        came.extend(qa.chosen(w));
    }
    let last = came.last().copied();
    let mut each = came.clone();
    each.sort_unstable();
    qa.keys(&[ESCAPE], CMD);
    nap(WATCHED);
    qa.lets_go(w);
    let same = qa.ask(|app, _| shown(app)) == before;
    qa.check(
        format!("window {w}: Cmd-Shift-J goes through the {} terminals of all windows, each once, and comes back to {own}; Esc changes nothing", all.len()),
        each == all && last == Some(own) && same,
        (came, last, same),
    );
}

/// The last one comes first: after another one was taken, one key and letting go of Cmd is the way back.
fn way_back(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let own = qa.root(w);
    let other = qa.ask(move |app, _| {
        let mut all = app.windows.desk(w).unwrap().roots();
        all.find(|one| *one != own)
    });
    let Some(other) = other else {
        return qa.check(format!("window {w}: it has a second terminal"), false, ());
    };
    qa.lets_go(w);
    // The wheel is told to Draken alone, and so is that Cmd is let go after it.
    let rolled = qa.roll_to(w, own, other);
    qa.release(w);
    let comes = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        desk.drum().is_none() && desk.shows_root() == Some(other)
    });
    nap(2 * WATCHED);
    qa.keys(&[('J', "J")], CMD);
    nap(2 * WATCHED);
    let first = qa.chosen(w);
    qa.lets_go(w);
    let back = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        desk.drum().is_none() && desk.shows_root() == Some(own)
    });
    qa.check(
        format!("window {w}: after {other} was taken the drum opens at {own}, which was here before: letting go of Cmd is the way back"),
        rolled && comes && first == Some(own) && back,
        (rolled, comes, first, back),
    );
    nap(WATCHED);
}

/// A terminal that another window displays is taken from the drum: the two trade places. Doing it again trades them back.
fn trades(qa: &mut Qa, here: usize, there: usize) {
    let (a, b) = (qa.root(here), qa.root(there));
    let before = qa.ask(move |app, _| both(app, here, there));
    qa.bring(here);
    qa.lets_go(here);
    let (mut found, mut came) = (false, Vec::new());
    for _ in 0..before.0.len() {
        qa.keys(&[('J', "J")], CMD);
        nap(TURNED);
        came.extend(qa.chosen(here));
        if came.last() == Some(&b) {
            found = true;
            break;
        }
    }
    nap(2 * WATCHED);
    qa.lets_go(here);
    let shows_both = move |app: &mut App, (first, second): (u8, u8)| {
        let settled = |w: usize, root: u8| {
            let desk = app.windows.desk(w).unwrap();
            desk.settled() && desk.drum().is_none() && desk.shows_root() == Some(root)
        };
        settled(here, first) && settled(there, second)
    };
    let traded = qa.until(COMES, move |app| shows_both(app, (b, a)));
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| both(app, here, there));
    let as_left = now.2[0] == before.2[1] && now.2[1] == before.2[0];
    let stood = same_place(now.3[0], before.3[0]) && same_place(now.3[1], before.3[1]);
    qa.check(
        format!("window {here} takes terminal {b} from the drum, which window {there} displays: the two trade places, each with its splits as they were, and each main one stands where the other stood"),
        found && traded && as_left && stood && now.0 == before.0,
        (found, came, traded, as_left, now.3, before.3),
    );
    qa.bring(here);
    qa.types(
        &format!("window {here}: typing goes to the one that came"),
        here,
        qa.top(here),
        "tradedhere",
    );
    // The one that was here before is one step down.
    qa.keys(&[('J', "J")], CMD);
    nap(2 * WATCHED);
    let first = qa.chosen(here);
    qa.lets_go(here);
    let back = qa.until(COMES, move |app| shows_both(app, (a, b)));
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| both(app, here, there));
    qa.check(
        format!("window {here}: doing it again takes {a}, and all is as it was before"),
        first == Some(a) && back && now == before,
        (first, back, now == before),
    );
}

/// Cmd and a number brings the terminal of the whole list that has this number: one that another window displays trades
/// places, from either side.
fn by_number(qa: &mut Qa, here: usize, there: usize) {
    let (a, b) = (qa.root(here), qa.root(there));
    if b > 9 {
        return qa.check(
            format!("window {there} displays a terminal whose number a key has"),
            false,
            b,
        );
    }
    let before = qa.ask(move |app, _| both(app, here, there));
    let key = (b'0' + b) as char;
    let shows_both = move |app: &mut App, (first, second): (u8, u8)| {
        let settled = |w: usize, root: u8| {
            let desk = app.windows.desk(w).unwrap();
            desk.settled() && desk.shows_root() == Some(root)
        };
        settled(here, first) && settled(there, second)
    };
    qa.bring(here);
    qa.lets_go(here);
    qa.command(key);
    qa.lets_go(here);
    let traded = qa.until(COMES, move |app| shows_both(app, (b, a)));
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| both(app, here, there));
    let as_left = now.2[0] == before.2[1] && now.2[1] == before.2[0];
    qa.check(
        format!("window {here}: Cmd-{b} brings terminal {b}, which window {there} displays, and that one gets {a} with all its splits"),
        traded && as_left,
        (traded, as_left),
    );
    qa.bring(there);
    qa.lets_go(there);
    qa.command(key);
    qa.lets_go(there);
    let back = qa.until(COMES, move |app| shows_both(app, (a, b)));
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| both(app, here, there));
    qa.check(
        format!("window {there}: Cmd-{b} brings it back from there, and all is as it was before"),
        back && now == before,
        (back, now == before),
    );
    qa.types(
        &format!("window {there}: and typing goes to {b}"),
        there,
        qa.top(there),
        "tradedback",
    );
}

/// Cmd-N on the drum displays the hidden one in the middle in a window of its own. For one that is displayed already
/// Draken says where it is, and adds no window.
fn in_a_window_of_its_own(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let own = qa.root(w);
    let hidden = qa.ask(move |app, _| {
        let mut all = app.windows.desk(w).unwrap().roots();
        all.find(|one| *one != own)
    });
    let Some(hidden) = hidden else {
        return qa.check(format!("window {w}: it has a hidden terminal"), false, ());
    };
    let windows = qa.ask(|app, _| app.windows.order().len());
    // How large each of its places is while it is hidden, in pixels.
    let place = qa.ask(move |app, _| app.windows.desk(w).unwrap().place_of(hidden));
    let to_it = |qa: &mut Qa| {
        qa.lets_go(w);
        for _ in 0..=u8::MAX {
            qa.keys(&[('J', "J")], CMD);
            nap(TURNED);
            if qa.chosen(w) == Some(hidden) {
                return true;
            }
        }
        false
    };
    let found = to_it(qa);
    nap(2 * WATCHED);
    qa.command('n');
    qa.lets_go(w);
    let comes = qa.until(COMES, move |app| {
        let own_window = shows(app, hidden);
        let settled = own_window.and_then(|m| Some(app.windows.desk(m)?.settled()));
        app.windows.order().len() == windows + 1 && settled == Some(true)
    });
    let m = qa.ask(move |app, _| shows(app, hidden)).unwrap_or(w);
    let stays = qa.ask(move |app, _| app.windows.desk(w).unwrap().shows_root()) == Some(own);
    qa.check(
        format!("window {w}: Cmd-N on the drum displays the hidden {hidden} in window {m}, a window of its own, and {own} stays here"),
        found && comes && stays && m != w,
        (found, comes, stays, m),
    );
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| app.windows.desk(m).unwrap().place_of(hidden));
    qa.check(
        format!("window {m}: every place of {hidden} is as large as it was"),
        m != w && now == place,
        (now, place),
    );
    qa.bring(m);
    qa.types(
        &format!("window {m}: and typing goes to it"),
        m,
        qa.top(m),
        "ownwindow",
    );
    qa.bring(w);
    let found = to_it(qa);
    qa.command('n');
    nap(2 * WATCHED);
    let said = qa.notice(w);
    let count = qa.ask(|app, _| app.windows.order().len());
    if qa.chosen(w).is_some() {
        qa.keys(&[ESCAPE], CMD);
    }
    qa.lets_go(w);
    qa.check(
        format!("window {w}: Cmd-N on {hidden}, which is displayed now, says where it is and adds no window"),
        found
            && said
                .as_deref()
                .is_some_and(|said| said.starts_with("It is displayed already"))
            && count == windows + 1,
        (found, said, count),
    );
    // Draken opens 16 windows and the part after this one needs one: this one is hidden again. Since issue 34 the key
    // is for what is selected, a split too: the main terminal is selected first, and the key hides it with its splits.
    qa.bring(m);
    qa.click_on(m, hidden);
    qa.keys(&[('M', "M")], CMD);
    let goes = qa.until(COMES, move |app| {
        !app.shown.contains_key(&m) && shows(app, hidden).is_none()
    });
    let kept = qa.ask(|app, _| roots(app)).contains(&hidden);
    qa.check(
        format!(
            "window {m}: Cmd-Shift-M with the main terminal selected hides {hidden} again: its window goes, and the list keeps it"
        ),
        goes && kept,
        (goes, kept),
    );
}
