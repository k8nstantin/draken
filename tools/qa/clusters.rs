//! Clusters of work in real windows: terminals with splits in four directions, virtual ones behind them, the drum, the map
//! and the calls. The part of specs/qa.xml that was appended with issue 28 on 2026-12-26. script.rs runs it.

use super::*;
use crate::cluster::{At, Toward};
use crate::commands::Command;
use crate::shape::OneOf;
use crate::sheet::{Act, Side};
use crate::turn::Shows;

/// The arrow keys as the Mac names them, left, right, up and down, with their codes.
pub const ARROWS: [(char, u16); 4] = [
    ('\u{f702}', 123),
    ('\u{f703}', 124),
    ('\u{f700}', 126),
    ('\u{f701}', 125),
];
/// The directions with their arrow keys. Those across from each other stand side by side.
pub const WAYS: [(Toward, char); 4] = [
    (Toward::Left, ARROWS[0].0),
    (Toward::Right, ARROWS[1].0),
    (Toward::Up, ARROWS[2].0),
    (Toward::Down, ARROWS[3].0),
];
/// The windows of this part: as many as Draken opens, less one.
pub const CLUSTERED: std::ops::RangeInclusive<usize> = WINDOWS + 1..=WINDOWS + 3;
/// The terminals of each of them, and what stands in each: six places, and three virtual ones behind two of those.
const STACKED: u8 = 3;
pub const PLACES: usize = 6;
const IN_ALL: u8 = 9;
/// The places in the order in which they open, each with the one it is split from, both counted from the main one.
const OPENS: [(u8, Toward, At); 5] = [
    (0, Toward::Right, at(1, 0)),
    (1, Toward::Right, at(2, 0)),
    (0, Toward::Up, at(0, -1)),
    (0, Toward::Down, at(0, 1)),
    (0, Toward::Left, at(-1, 0)),
];
/// Behind which of them the virtual ones open.
const COVERED: [u8; 3] = [1, 1, 3];
/// More points of the wheel than one picture of the drum takes, and longer than its pause between two, in milliseconds.
const PICTURE: f64 = 45.0;
const PICTURE_TAKES: u64 = 140;
/// So long each step stays on the screen, in milliseconds: somebody watches.
pub const WATCHED: u64 = 250;
/// The wheel has to rest so long before it scrolls again, in milliseconds.
pub(super) const RESTS: u64 = 250;

const fn at(across: i32, down: i32) -> At {
    At { across, down }
}

/// Makes a window the one with the keys and the others not, as the Mac says it when the copy has the keyboard.
pub fn in_front(app: &mut App, w: usize) {
    let now = Instant::now();
    for (number, shown) in &mut app.shown {
        shown.focused = *number == w;
        shown.told = shown.seen();
        app.windows.seen(*number, shown.told, now);
    }
}

/// Whether a window has the keys when the Mac says that it is covered or seen again. The copy opens without the
/// keyboard, so nobody took the keys from a window behind, and that one would come to the front.
pub fn has_keys(w: usize, had: bool, covered: bool, front: usize) -> bool {
    if had && !covered && w != front {
        println!("note  window {w} is seen again while window {front} has the keys");
    }
    w == front
}

/// Three windows with three terminals each, and a cluster around each terminal.
pub fn all(qa: &mut Qa) {
    for w in CLUSTERED {
        open(qa, w);
    }
    for w in CLUSTERED {
        qa.bring(w);
        for _ in 0..STACKED {
            gaps(qa, w);
            scroll(qa, w);
            drum_of_a_place(qa, w);
            next_terminal(qa, w);
        }
        drum_by_hand(qa, w);
        drum_size(qa, w);
        drop_on_each(qa, w);
        pull(qa, w);
        fill(qa, w);
        call(qa, w);
        menu_and_close(qa, w);
    }
    slide(qa, *CLUSTERED.end());
    glass(qa);
    for w in CLUSTERED {
        qa.bring(w);
        let all = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers());
        for t in all {
            qa.ask(move |app, _| app.windows.desk_mut(w).unwrap().select(t));
            qa.types(
                &format!("window {w}, {t}: it still works after all of this"),
                w,
                t,
                &format!("h{w}x{t}"),
            );
        }
        next_terminal(qa, w);
    }
}

/// One part without those of before, behind windows with one terminal each: the clusters, of that only the clicks through
/// the glass, or every feature.
pub fn alone(qa: &mut Qa, which: &str) {
    qa.ready(1, 1);
    for w in 2..=WINDOWS {
        qa.command('n');
        qa.until(COMES, move |app| app.shown.contains_key(&w));
        qa.ready(w, 1);
    }
    if which == "cluster" {
        return all(qa);
    }
    if which == "behind" {
        return super::drop_behind(qa);
    }
    if which == "phones" {
        return super::phones::all(qa);
    }
    if which == "drum_menu" {
        return super::drum_menu_look::all(qa);
    }
    if which == "judged" {
        return super::judged::all(qa);
    }
    for w in CLUSTERED {
        open(qa, w);
    }
    if which == "glass" {
        return glass(qa);
    }
    if which == "called" {
        one_list::all(qa);
        return called::all(qa);
    }
    for w in [2, 8] {
        qa.bring(w);
        qa.command('d');
        qa.ready(w, 2);
    }
    features::all(qa);
}

// ---- how a cluster stands

/// A terminal of a window: its number, where it stands, and its columns and rows.
pub(super) type Stands = (u8, At, [usize; 2]);

/// Every place of the cluster in front, with the one that is seen there.
pub(super) fn stand(app: &App, w: usize) -> Vec<Stands> {
    let desk = app.windows.desk(w).unwrap();
    let of = |place: &crate::cluster::Place| {
        let number = place.number().unwrap();
        let room = desk.room(number).unwrap();
        (number, place.at, [room.columns, room.rows])
    };
    desk.cluster().unwrap().places().iter().map(of).collect()
}

/// The left top of the main place on the screen, in points.
pub(super) fn root_on_screen(app: &App, w: usize) -> Point {
    let (desk, corner) = (app.windows.desk(w).unwrap(), app.shown[&w].place().unwrap());
    let (place, scale) = (desk.place_of_root(), desk.layout().scale);
    [0, 1].map(|i| f64::from(corner[i] + place[i] / scale))
}

/// Opens a window with all it has. Each new split stands on its side, as large as the one it comes from and with its look,
/// and what was there stays where it was and as large as it was.
fn open(qa: &mut Qa, w: usize) {
    qa.command('n');
    let opens = qa.until(COMES, move |app| app.shown.contains_key(&w)) && qa.ready(w, 1);
    qa.check(format!("Cmd-N opens window {w}"), opens, qa.front());
    let screen = qa.ask(|_, _| main_screen());
    let size = [
        ((screen[0] - 60.0) / 4.0 - 10.0).min(600.0),
        ((screen[1] - 160.0) / 3.0 - 10.0).min(390.0),
    ];
    let step = 12.0 * (w - WINDOWS) as f64;
    qa.place(w, ([size[0] + step, 60.0 + size[1] + step], size));
    for terminal in 0..STACKED {
        // The numbers are those of the one list of all windows: the script reads them and counts none.
        let had = usize::from(terminal * IN_ALL);
        if terminal > 0 {
            qa.command('t');
            qa.ready(w, had + 1);
        }
        let first = qa.top(w);
        let mut made = vec![first];
        // Not as the others, so that it shows what a split takes over.
        for _ in 0..=terminal {
            qa.command('l');
            qa.command('m');
        }
        opens_and_works(qa, w, first);
        for (index, (from, way, wanted)) in OPENS.into_iter().enumerate() {
            let from = made[usize::from(from)];
            qa.click_on(w, from);
            let before = qa.ask(move |app, _| (stand(app, w), root_on_screen(app, w)));
            let arrow = WAYS.into_iter().find(|(one, _)| *one == way).unwrap().1;
            qa.keys(&[(arrow, "")], CMD | Held::Shift);
            let opens = qa.ready(w, had + 2 + index) && !made.contains(&qa.top(w));
            let t = qa.top(w);
            made.push(t);
            let (stands, root) = qa.ask(move |app, _| (stand(app, w), root_on_screen(app, w)));
            let mut want = before.0.clone();
            want.push((t, wanted, want[0].2));
            qa.check(
                format!(
                    "window {w}: {t} opens {way:?} of {from}, as large as that, and no other changes"
                ),
                opens && stands == want,
                (opens, &stands, &want),
            );
            let moved = (0..2).any(|i| (root[i] - before.1[i]).abs() > 1.5);
            qa.check(
                format!("window {w}: {first} stays where it is on the screen meanwhile"),
                !moved,
                (before.1, root),
            );
            inherits(qa, w, (t, from));
            opens_and_works(qa, w, t);
        }
        for (index, from) in COVERED.into_iter().enumerate() {
            let from = made[usize::from(from)];
            let seen = qa.ask(move |app, _| {
                let desk = app.windows.desk(w).unwrap();
                desk.cluster()
                    .unwrap()
                    .place_of(from)
                    .unwrap()
                    .number()
                    .unwrap()
            });
            qa.click_on(w, seen);
            let mut want = qa.ask(move |app, _| stand(app, w));
            qa.command('b');
            let opens = qa.ready(w, had + PLACES + 1 + index) && !made.contains(&qa.top(w));
            let t = qa.top(w);
            made.push(t);
            want.iter_mut()
                .filter(|one| one.0 == seen)
                .for_each(|one| one.0 = t);
            let stands = qa.ask(move |app, _| stand(app, w));
            qa.check(
                format!("window {w}: Cmd-B opens {t} at the place of {seen}, which goes behind it"),
                opens && stands == want,
                (opens, stands, want),
            );
            inherits(qa, w, (t, seen));
            opens_and_works(qa, w, t);
        }
    }
}

fn opens_and_works(qa: &mut Qa, w: usize, t: u8) {
    // run.py looks for this one in the saved files.
    qa.types(
        &format!("window {w}: {t} opens, and a typed command runs in it"),
        w,
        t,
        &format!("w{w}t{t}e"),
    );
    nap(WATCHED / 2);
}

fn inherits(qa: &mut Qa, w: usize, (new, old): (u8, u8)) {
    let looks = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        [new, old].map(|t| {
            let one = desk.terminal(t).unwrap();
            let look = &one.look;
            (look.letters.code(), look.palette.name(), one.print.points)
        })
    });
    qa.check(
        format!("window {w}: {new} has the colour, the palette and the letters of {old}"),
        looks[0] == looks[1],
        looks,
    );
}

/// Where no terminal stands there is nothing: the window lets go of the mouse there, and takes it on every place.
fn gaps(qa: &mut Qa, w: usize) {
    let (gap, places) = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        let takes = |at: At| {
            let [left, top, wide, high] = desk.place_at(at);
            desk.takes([left + wide / 2.0, top + high / 2.0])
        };
        let mut all = desk.cluster().unwrap().places().iter();
        (takes(at(1, -1)), all.all(|place| takes(place.at)))
    });
    qa.check(
        format!("window {w}: a gap takes no mouse, and every place does"),
        !gap && places,
        (gap, places),
    );
}

// ---- the wheel

/// The wheel alone in every place: up, sideways and down again.
fn scroll(qa: &mut Qa, w: usize) {
    let row = qa.row(w);
    for t in &row {
        qa.click_on(w, *t);
        qa.line("seq 1 300; echo q$((40+2))seq");
        let comes = qa.comes_out(w, *t, "q42seq");
        qa.check(
            format!("window {w}: 300 lines come out in {t}"),
            comes,
            (qa.top(w), qa.front(), qa.last_lines(w, *t)),
        );
    }
    let back = move |app: &App| -> Vec<(u8, usize)> {
        let desk = app.windows.desk(w).unwrap();
        let of = |t: u8| (t, desk.terminal(t).unwrap().screen.scrolled_back);
        super::row(app, w).into_iter().map(of).collect()
    };
    let selected = qa.top(w);
    for t in row {
        qa.tells(w, format!("the wheel over {t}"));
        let middle = qa.center(w, t);
        for _ in 0..12 {
            qa.wheel(w, middle, [0.0, 60.0], NONE);
            nap(17); // one frame
        }
        let up = qa.until(COMES, move |app| {
            back(app)
                .iter()
                .all(|(one, lines)| (*lines > 0) == (*one == t))
        });
        let before = qa.ask(move |app, _| back(app));
        for by in [90.0, -90.0] {
            qa.wheel(w, middle, [by, 0.0], NONE);
        }
        nap(60);
        let after = qa.ask(move |app, _| back(app));
        for _ in 0..14 {
            qa.wheel(w, middle, [0.0, -60.0], NONE);
            nap(17);
        }
        let down = qa.until(COMES, move |app| {
            back(app).iter().all(|(_, lines)| *lines == 0)
        });
        qa.check(
            format!("window {w}: the wheel over {t} scrolls it up and down, and no other"),
            up && down && qa.top(w) == selected,
            (up, down, &before),
        );
        qa.check(
            format!("window {w}: a wheel that goes sideways over {t} scrolls nothing"),
            before == after,
            (before, after),
        );
    }
}

/// Cmd and the wheel over the place with three: around through all of them. Nothing changes until Cmd is let go, and then
/// that place alone.
fn drum_of_a_place(qa: &mut Qa, w: usize) {
    let place = at(1, 0);
    let ring = qa.ask(move |app, _| {
        let cluster = app.windows.desk(w).unwrap().cluster().unwrap();
        cluster.place(place).unwrap().ring().to_vec()
    });
    for _ in 0..ring.len() {
        let before = qa.ask(move |app, _| stand(app, w));
        let selected = qa.top(w);
        let seen = before.iter().find(|one| one.1 == place).unwrap().0;
        let index = ring.iter().position(|one| *one == seen).unwrap();
        let wanted = ring[(index + 1) % ring.len()];
        let rolled = qa.roll_to(w, seen, wanted);
        nap(WATCHED);
        let meanwhile = (qa.ask(move |app, _| stand(app, w)), qa.top(w));
        qa.check(
            format!(
                "window {w}: the drum over {seen} turns to {wanted}, and nothing changes meanwhile"
            ),
            rolled && meanwhile == (before.clone(), selected),
            (rolled, meanwhile, &before),
        );
        qa.release(w);
        let comes = qa.until(COMES, move |app| {
            let desk = app.windows.desk(w).unwrap();
            desk.drum().is_none() && desk.current() == Some(wanted)
        });
        let mut want = before;
        want.iter_mut()
            .filter(|one| one.1 == place)
            .for_each(|one| one.0 = wanted);
        let now = qa.ask(move |app, _| stand(app, w));
        qa.check(
            format!("window {w}: Cmd let go, {wanted} is seen there and selected, and no other place changes"),
            comes && now == want,
            (comes, now, want),
        );
        nap(RESTS);
    }
}

/// The drum over the main one: the next terminal comes with its cluster as it was left. After the last comes the first.
pub fn next_terminal(qa: &mut Qa, w: usize) {
    let (now, wanted, left) = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        let roots: Vec<u8> = desk.roots().collect();
        let now = desk.cluster().unwrap().root().unwrap();
        let index = roots.iter().position(|one| *one == now).unwrap();
        let wanted = roots[(index + 1) % roots.len()];
        (now, wanted, desk.cluster_of(wanted).unwrap().clone())
    });
    let rolled = qa.roll_to(w, now, wanted);
    nap(WATCHED);
    qa.release(w);
    let shows = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        desk.drum().is_none() && desk.cluster().unwrap().root() == Some(wanted)
    });
    let same = qa.ask(move |app, _| app.windows.desk(w).unwrap().cluster() == Some(&left));
    qa.check(
        format!("window {w}: the drum over {now} brings terminal {wanted}, with its cluster as it was left"),
        rolled && shows && same,
        (rolled, shows, same),
    );
    nap(RESTS);
}

/// The other ways to open the drum and to take one: the count, the keys, a click on a picture, and Esc.
fn drum_by_hand(qa: &mut Qa, w: usize) {
    let place = at(1, 0);
    let now_there = move |app: &App| {
        let cluster = app.windows.desk(w).unwrap().cluster().unwrap();
        let place = cluster.place(place).unwrap();
        (
            place.number().unwrap(),
            place.ring()[1 % place.ring().len()],
        )
    };
    let closed = move |app: &mut App| app.windows.desk(w).unwrap().drum().is_none();
    let (seen, next) = qa.ask(move |app, _| now_there(app));
    let count = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        let [left, top, wide, _] = desk.room(seen).unwrap().place;
        let layout = desk.layout();
        aimed(
            app,
            w,
            [
                left + wide - 12.0 * layout.scale,
                top + layout.strip() / 2.0,
            ],
        )
    });
    qa.click(w, count, NONE);
    let opens = qa.until(1.0, move |app| !closed(app));
    let takes = qa.until(3.0, move |app| closed(app) && now_there(app).0 == next);
    qa.check(
        format!("window {w}: a click on the count of {seen} opens the drum, and it takes {next} by itself"),
        opens && takes,
        (opens, takes),
    );
    nap(RESTS);
    // By key, from the selected one, and a click on the picture in the middle and on the one below it.
    for below in [false, true] {
        let (seen, next) = qa.ask(move |app, _| now_there(app));
        qa.click_on(w, seen);
        qa.holds(w, true);
        qa.command('j');
        let opens = qa.until(1.0, move |app| !closed(app));
        nap(2 * WATCHED);
        let wanted = if below {
            qa.ask(move |app, _| {
                let cluster = app.windows.desk(w).unwrap().cluster().unwrap();
                let ring = cluster.place(place).unwrap().ring();
                let index = ring.iter().position(|one| *one == next).unwrap();
                ring[(index + 1) % ring.len()]
            })
        } else {
            next
        };
        let clicked = qa.click_picture(w, wanted);
        let takes = qa.until(COMES, move |app| closed(app) && now_there(app).0 == wanted);
        qa.release(w);
        nap(NO_DOUBLE.as_millis() as u64);
        qa.check(
            format!(
                "window {w}: Cmd-J opens the drum, and a click on the picture of {wanted} takes it"
            ),
            opens && clicked && takes && qa.top(w) == wanted && qa.front() == w,
            (opens, clicked, takes, qa.top(w), qa.front()),
        );
    }
    let before = qa.ask(move |app, _| stand(app, w));
    qa.holds(w, true);
    for (key, name) in [('j', "Cmd-J"), ('J', "Cmd-Shift-J")] {
        qa.keys(&[(key, &key.to_string())], CMD);
        let opens = qa.until(1.0, move |app| !closed(app));
        nap(WATCHED);
        qa.keys(&[('\u{1b}', "\u{1b}")], CMD);
        let gone = qa.until(1.0, closed);
        let now = qa.ask(move |app, _| stand(app, w));
        qa.check(
            format!("window {w}: {name} opens the drum, and Esc leaves all as it was"),
            opens && gone && now == before,
            (opens, gone, now),
        );
    }
    qa.release(w);
}

/// Cmd + and Cmd - size the drum while it is open, and the cluster keeps that. The letters stay as they are.
fn drum_size(qa: &mut Qa, w: usize) {
    let high = move |app: &App| {
        let desk = app.windows.desk(w).unwrap();
        desk.drum().map_or(0.0, |drum| drum.size(&desk.stage())[1])
    };
    let points = move |app: &App| {
        let desk = app.windows.desk(w).unwrap();
        desk.terminal(desk.current().unwrap()).unwrap().print.points
    };
    let letters = qa.ask(move |app, _| points(app));
    let opens = |qa: &mut Qa| {
        qa.keys(&[('J', "J")], CMD);
        nap(WATCHED);
        qa.ask(move |app, _| high(app))
    };
    let closes = |qa: &mut Qa| {
        qa.keys(&[('\u{1b}', "\u{1b}")], CMD);
        nap(WATCHED);
    };
    qa.holds(w, true);
    let first = opens(qa);
    let mut sizes = Vec::new();
    for key in ['+', '+', '-'] {
        qa.command(key);
        nap(WATCHED);
        sizes.push(qa.ask(move |app, _| high(app)));
    }
    closes(qa);
    let again = opens(qa);
    qa.command('0');
    let back = qa.ask(move |app, _| high(app));
    for _ in 0..9 {
        qa.command('-');
    }
    let least = qa.ask(move |app, _| high(app));
    qa.command('0');
    closes(qa);
    qa.release(w);
    let [one, two, three] = sizes[..] else { return };
    let right = first > 0.0 && first < one && one < two && three == one;
    qa.check(
        format!("window {w}: Cmd + and Cmd - size the drum, it opens again as large, and Cmd 0 gives the first size"),
        right && again == one && back == first,
        (first, &sizes, again, back),
    );
    let stays = qa.ask(move |app, _| points(app)) == letters;
    qa.check(
        format!("window {w}: it gets smaller up to an end, and the letters of the terminal stay as they are"),
        least < first && least > 0.3 * first && stays,
        (first, least, stays),
    );
}

// ---- what each place can do

/// A file dropped on each place, while another one is selected.
fn drop_on_each(qa: &mut Qa, w: usize) {
    let row = qa.row(w);
    for (i, t) in row.iter().copied().enumerate() {
        qa.click_on(w, row[(i + 1) % row.len()]);
        let file = format!("d{w}x{t}.txt");
        let (path, middle) = (made(&file, "q7cluster"), qa.center(w, t));
        let taken = qa.drops_at(w, middle, &[path]);
        let want = format!("/dropped/{file}");
        let stands = qa.stands(w, t, &want);
        let elsewhere = qa.ask(move |app, _| {
            let mut all = app.windows.desk(w).unwrap().numbers();
            all.retain(|one| *one != t && squeezed(app, w, *one).contains(&want));
            all
        });
        nap(WATCHED);
        let selected = qa.top(w);
        qa.check(
            format!("window {w}: a file dropped on {t} stands there and nowhere else"),
            taken && stands && elsewhere.is_empty() && selected == t,
            (taken, stands, elsewhere, selected, qa.last_lines(w, t)),
        );
        qa.wipes();
    }
}

/// The outer edge is pulled and pulled back: all places change alike and keep formation.
fn pull(qa: &mut Qa, w: usize) {
    for (name, of, share, by) in [
        ("right", at(2, 0), [1.0, 0.5], [-160.0, 0.0]),
        ("lower", at(0, 1), [0.5, 1.0], [0.0, -120.0]),
    ] {
        let before = qa.ask(move |app, _| stand(app, w));
        let edge = qa.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            let ([left, top, wide, high], half) = (desk.place_at(of), desk.layout().edge / 2.0);
            let far = |side: f32| if side == 1.0 { half } else { 0.0 };
            let point = [
                left + wide * share[0] + far(share[0]),
                top + high * share[1] + far(share[1]),
            ];
            aimed(app, w, point)
        });
        let held = qa.takes(w, edge);
        qa.drag(w, by, NONE);
        nap(WATCHED);
        let pulled = qa.ask(move |app, _| stand(app, w));
        qa.drag(w, by.map(|side: f64| -side), NONE);
        qa.up(w, NONE);
        let after = qa.ask(move |app, _| stand(app, w));
        let alike = pulled.iter().all(|one| one.2 == pulled[0].2);
        let places = |all: &[Stands]| all.iter().map(|one| (one.0, one.1)).collect::<Vec<_>>();
        qa.check(
            format!("window {w}: pulled at the {name} edge, all places get smaller alike and keep formation"),
            held && alike && pulled[0].2 != before[0].2 && places(&pulled) == places(&before),
            (held, &before, &pulled),
        );
        qa.check(
            format!("window {w}: pulled back, all are as large as before"),
            after == before,
            (after, before),
        );
    }
}

/// Each place fills the window and goes back.
fn fill(qa: &mut Qa, w: usize) {
    let drawn = move |app: &App| -> Vec<u8> {
        let desk = app.windows.desk(w).unwrap();
        let mut all = super::row(app, w);
        all.retain(|t| desk.room(*t).is_some());
        all
    };
    for t in qa.row(w) {
        qa.click_on(w, t);
        qa.keys(&[('\r', "\r")], CMD | Held::Shift);
        let fills = qa.until(COMES, move |app| drawn(app) == [t]);
        nap(WATCHED);
        qa.keys(&[('\r', "\r")], CMD | Held::Shift);
        let back = qa.until(COMES, move |app| drawn(app).len() == PLACES);
        qa.check(
            format!("window {w}: {t} fills the window and goes back"),
            fills && back,
            (fills, back, qa.row(w)),
        );
    }
}

/// A virtual one needs the operator: the bar of the selected one says so, nothing moves by itself, and one click goes there.
fn call(qa: &mut Qa, w: usize) {
    let (caller, next, root) = qa.ask(move |app, _| {
        let cluster = app.windows.desk(w).unwrap().cluster().unwrap();
        let place = cluster.place(at(1, 0)).unwrap();
        let next = place.ring()[1 % place.ring().len()];
        (place.number().unwrap(), next, cluster.root().unwrap())
    });
    qa.click_on(w, caller);
    qa.line("sleep 4; printf '\\e]2;draken:%s:needs-you\\a' $DRAKEN_TOKEN; read");
    nap(200);
    let hidden = qa.roll_to(w, caller, next);
    qa.release(w);
    nap(RESTS);
    qa.click_on(w, root);
    let before = qa.ask(move |app, _| stand(app, w));
    let who = move |app: &App| app.windows.desk(w).unwrap().caller();
    let calls = qa.until(COMES, move |app| who(app) == Some(caller));
    nap(2 * WATCHED);
    let stays = qa.ask(move |app, _| stand(app, w)) == before && qa.top(w) == root;
    qa.check(
        format!("window {w}: the virtual {caller} calls in the bar of {root}, and nothing moves"),
        hidden && calls && stays,
        (hidden, calls, stays),
    );
    let bar = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        let [left, top, wide, _] = desk.room(root).unwrap().place;
        aimed(
            app,
            w,
            [left + wide / 2.0, top + desk.layout().strip() / 2.0],
        )
    });
    qa.click(w, bar, NONE);
    let goes = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        desk.current() == Some(caller) && desk.caller().is_none()
    });
    qa.check(
        format!("window {w}: one click on the bar goes to {caller}, and the light is out"),
        goes && qa.row(w).contains(&caller),
        (goes, qa.row(w)),
    );
    nap(WATCHED);
    qa.keys(&[('\r', "\r")], NONE);
    qa.types(
        &format!("window {w}: typing goes on in {caller}"),
        w,
        caller,
        &format!("call{w}x{caller}"),
    );
}

// ---- the menu, and who steps in

fn menu_and_close(qa: &mut Qa, w: usize) {
    let before = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers());
    qa.command('t');
    let count = before.len() + 1;
    qa.ready(w, count);
    let first = qa.top(w);
    qa.types(
        &format!("window {w}: Cmd-T opens {first}"),
        w,
        first,
        &format!("new{w}"),
    );
    let mut splits = Vec::new();
    for (i, (way, _)) in WAYS.into_iter().enumerate() {
        let act = Act::Command(Command::Split(way));
        let wanted = act.clone();
        let clicked = qa.choose(w, first, move |one| *one == wanted);
        let opens = qa.ready(w, count + i + 1);
        let new = qa.top(w);
        qa.check(
            format!("window {w}: the menu splits {way:?}"),
            clicked && opens && new != first,
            (clicked, opens, new, qa.row(w)),
        );
        qa.types(
            &format!("window {w}: and {new} works"),
            w,
            new,
            &format!("menu{w}x{new}"),
        );
        // The one before it is taken now: its line is there and does nothing.
        let taken = qa.choose(w, first, move |one| *one == act);
        // One Esc closes the side list, and the next one the menu. A right click on an open menu does nothing.
        qa.leaves_sheets(w);
        qa.until(COMES, move |app| sheets(app, w) == 0);
        qa.check(
            format!("window {w}: {way:?} cannot be chosen again from {first}"),
            !taken,
            taken,
        );
        splits.push(new);
    }
    let [_, right, ..] = splits[..] else { return };
    let count = count + splits.len();
    let clicked = qa.choose(w, right, |one| *one == Act::Command(Command::NewVirtual));
    let told = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        (desk.notice().map(str::to_owned), desk.current(), desk.sheets().last().map(|sheet| (sheet.place, sheet.also)), desk.layout().window)
    });
    let opens = qa.ready(w, count + 1);
    let front = qa.top(w);
    qa.check(
        format!("window {w}: the menu puts the virtual {front} before {right}"),
        clicked && opens && !qa.row(w).contains(&right),
        (clicked, opens, qa.row(w), told),
    );
    qa.types(
        &format!("window {w}: and {front} works"),
        w,
        front,
        &format!("menu{w}x{front}"),
    );
    // One more on the right of it, which steps in when nothing is left there.
    qa.keys(&[(WAYS[1].1, "")], CMD | Held::Shift);
    qa.ready(w, count + 2);
    let outer = qa.top(w);
    qa.types(
        &format!("window {w}: and {outer} works"),
        w,
        outer,
        &format!("menu{w}x{outer}"),
    );
    for (closes, steps_in, why) in [
        (front, right, "the virtual one behind it"),
        (right, outer, "the next one of its branch"),
    ] {
        let all = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers().len());
        qa.click_on(w, closes);
        qa.command('w');
        let asks = qa.until(COMES, move |app| asks(app, w));
        qa.keys(&[('n', "n")], NONE);
        let there = qa.until(COMES, move |app| {
            let desk = app.windows.desk(w).unwrap();
            let place = desk.cluster().unwrap().place(at(1, 0));
            desk.settled()
                && desk.numbers().len() == all - 1
                && place.and_then(crate::cluster::Place::number) == Some(steps_in)
        });
        nap(WATCHED);
        qa.check(
            format!("window {w}: Cmd-W on {closes} asks, and {steps_in} steps in: {why}"),
            asks && there,
            (asks, there, qa.row(w)),
        );
    }
    qa.click_on(w, first);
    qa.command('w');
    let asks = qa.until(COMES, move |app| super::asks(app, w));
    nap(WATCHED);
    qa.keys(&[('n', "n")], NONE);
    let gone = qa.until(COMES, {
        let want: &'static [u8] = before.leak();
        move |app| {
            let desk = app.windows.desk(w).unwrap();
            desk.settled() && desk.numbers() == want
        }
    });
    qa.check(
        format!(
            "window {w}: Cmd-W on the main one asks once, and the whole cluster goes, and no other"
        ),
        asks && gone && qa.row(w).len() == PLACES,
        (asks, gone, qa.row(w)),
    );
}

/// A cluster that gets wider than the screen: the view slides, no size changes, and the map leads back.
fn slide(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let before = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers());
    qa.command('t');
    qa.ready(w, before.len() + 1);
    let root = qa.top(w);
    let size = qa.ask(move |app, _| stand(app, w)[0].2);
    qa.types(
        &format!("window {w}: {root} opens"),
        w,
        root,
        &format!("slide{w}"),
    );
    for i in 1..=5 {
        qa.keys(&[(WAYS[1].1, "")], CMD | Held::Shift);
        qa.ready(w, before.len() + 1 + i);
        nap(WATCHED);
    }
    let in_view = move |app: &App, place: At| {
        let desk = app.windows.desk(w).unwrap();
        desk.is_in_view(place)
    };
    let slid = qa.ask(move |app, _| (in_view(app, at(5, 0)), in_view(app, At::ROOT)));
    let alike = qa.ask(move |app, _| stand(app, w).iter().all(|one| one.2 == size));
    qa.check(
        format!(
            "window {w}: with six side by side the view slides to the last, and no size changes"
        ),
        slid == (true, false) && alike,
        (slid, alike),
    );
    let there = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().spot_on_map(At::ROOT).is_some()
    });
    let spot = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        let scale = desk.layout().scale;
        Some(
            desk.spot_on_map(At::ROOT)?
                .map(|side| f64::from(side / scale)),
        )
    });
    if let Some(spot) = spot {
        qa.click_over(w, spot);
    }
    let comes = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().current() == Some(root) && in_view(app, At::ROOT)
    });
    qa.check(
        format!("window {w}: the map is there, and a click on it slides back to {root}"),
        there && comes && qa.front() == w,
        (there, comes, qa.front()),
    );
    qa.types(
        &format!("window {w}: and typing goes there"),
        w,
        root,
        &format!("back{w}"),
    );
    qa.command('w');
    qa.until(COMES, move |app| asks(app, w));
    qa.keys(&[('n', "n")], NONE);
    let want: &'static [u8] = before.leak();
    let gone = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        desk.settled() && desk.numbers() == want && desk.spot_on_map(At::ROOT).is_none()
    });
    qa.check(
        format!("window {w}: closed, the map is gone too"),
        gone,
        qa.row(w),
    );
}

/// One window lies over another one: each split of the one behind is seen through it. A Cmd-click there goes to it, and
/// so does a plain click on one of its letters.
fn glass(qa: &mut Qa) {
    let (under, over) = (*CLUSTERED.start(), *CLUSTERED.end());
    for with_cmd in [true, false] {
        for t in qa.row(under) {
            qa.bring(under);
            qa.bring(over);
            nap(NO_DOUBLE.as_millis() as u64);
            let name = if with_cmd {
                format!("Cmd-click through window {over} goes to {t} in window {under}")
            } else {
                format!("a click on a letter of {t} seen through window {over} goes there")
            };
            let Some(spot) = qa.see_through(over, under, t, with_cmd) else {
                qa.check(name, false, "no place for it");
                continue;
            };
            qa.holds(over, with_cmd);
            qa.click(over, spot, if with_cmd { CMD } else { NONE });
            qa.release(over);
            let comes = qa.until(2.0, move |app| {
                app.windows.order()[0] == under
                    && app.windows.desk(under).unwrap().current() == Some(t)
            });
            qa.check(name, comes, (spot, qa.front(), qa.top(under)));
            nap(WATCHED);
        }
    }
    qa.release(over);
}

/// Where a piece of the menu that fits can be clicked, in the menu itself or in its side list that is open, in the
/// points of its window.
pub(super) fn spot_of(app: &App, w: usize, fits: &dyn Fn(&Act) -> bool) -> Option<Point> {
    let sheets = app.windows.desk(w)?.sheets();
    let sheet = sheets.last()?;
    let mut pieces = sheet.pieces.iter();
    let piece = pieces.find(|piece| piece.act.as_ref().is_some_and(fits))?;
    let [left, top, wide, high] = piece.place;
    let mut places = [0.5, 0.1]
        .map(|part| [left + wide * part, top + high / 2.0])
        .into_iter();
    let flat = places.find(|flat| sheet.at(*flat) == piece.act.as_ref())?;
    Some(aimed(app, w, flat))
}

/// Where the mouse has to be, in points of the window, for a place in the flat picture: the glass bulges.
pub fn aimed(app: &App, w: usize, flat: [f32; 2]) -> Point {
    let desk = app.windows.desk(w).unwrap();
    let mut mouse = flat;
    for _ in 0..12 {
        let seen = desk.layout().seen(mouse, desk.bulge());
        mouse = [0, 1].map(|i| mouse[i] + flat[i] - seen[i]);
    }
    mouse.map(|side| f64::from(side / desk.layout().scale))
}

impl Qa {
    /// Says in the window what is done now, for the one who watches.
    pub(super) fn tells(&self, w: usize, what: String) {
        self.ask(move |app, _| {
            let desk = app.windows.desk_mut(w).unwrap();
            desk.say(format!("QA: {what}"), Instant::now());
        });
    }

    /// The main terminal of the cluster in front.
    pub(super) fn root(&self, w: usize) -> u8 {
        self.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            desk.cluster().unwrap().root().unwrap()
        })
    }

    /// The middle of a terminal below its bar, in the points of its window.
    pub(super) fn center(&self, w: usize, t: u8) -> Point {
        self.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            let [left, top, wide, high] = desk.room(t).unwrap().place;
            aimed(
                app,
                w,
                [
                    left + wide / 2.0,
                    top + (high + desk.layout().strip()) / 2.0,
                ],
            )
        })
    }

    /// Selects one by a click where no letter of a window behind shows: a click on such a letter means that window. The
    /// window keeps the keys by it.
    pub(super) fn click_on(&mut self, w: usize, t: u8) {
        let middle = self.center(w, t);
        let spot = self.ask(move |app, _| {
            let now = Instant::now();
            let desk = app.windows.desk(w).unwrap();
            let scale = desk.layout().scale;
            let place = desk.room(t).unwrap().place;
            let half = [place[2], place[3]].map(|side| f64::from(side / scale) / 2.0);
            // From the middle outward, over the whole place.
            let steps = || (0..46).flat_map(|i| [f64::from(i) / 50.0, -f64::from(i) / 50.0]);
            let mut all = steps().flat_map(|y| {
                steps().map(move |x| [middle[0] + half[0] * x, middle[1] + half[1] * y])
            });
            all.find(|place| {
                let desk = app.windows.desk_mut(w).unwrap();
                let pixel = place.map(|side| side as f32 * scale);
                // A letter of another terminal that shows through means that one, in this window as in one behind.
                desk.is_plain(pixel)
                    && desk.lies(pixel) == Some(t)
                    && match desk.shows(pixel, now) {
                        Showing::Letter(shows) => shows == t,
                        Showing::Solid => true,
                        Showing::Behind => app.windows.behind(w, pixel, false, now).is_none(),
                    }
            })
        });
        self.click(w, spot.unwrap_or(middle), NONE);
        let selected = self.until(2.0, move |app| {
            app.windows.desk(w).unwrap().current() == Some(t)
        });
        let front = self.front();
        if !selected || front != w {
            self.check(
                format!("window {w}: a click selects {t}, and the window stays in front"),
                false,
                (spot, self.top(w), front),
            );
            // What comes next is typed where it belongs, so that one fault stays one.
            self.bring(w);
            self.ask(move |app, _| app.windows.desk_mut(w).unwrap().select(t));
        }
    }

    /// A place in points of a window where a click goes through its glass to one of the window behind it: with Cmd
    /// anywhere, without it on a letter.
    pub(super) fn see_through(
        &self,
        over: usize,
        under: usize,
        t: u8,
        with_cmd: bool,
    ) -> Option<Point> {
        self.ask(move |app, _| {
            let (now, [wide, high]) = (Instant::now(), outline(app, over).1);
            let all = (12..190)
                .flat_map(|y| (4..236).map(move |x| [f64::from(x) / 240.0, f64::from(y) / 200.0]));
            let mut all = all.map(|[x, y]| [x * wide, y * high]);
            all.find(|spot| {
                let desk = app.windows.desk_mut(over).unwrap();
                let scale = desk.layout().scale;
                let pixel = spot.map(|side| side as f32 * scale);
                // On the edge, in a gap or on a bar a press means something else.
                desk.is_plain(pixel)
                    && (with_cmd || matches!(desk.shows(pixel, now), Showing::Behind))
                    && app.windows.behind(over, pixel, with_cmd, now) == Some((under, t))
            })
        })
    }

    /// Opens the drum with Cmd and the wheel over a terminal and turns it until this one is in the middle. Answers
    /// whether it is.
    pub(super) fn roll_to(&self, w: usize, over: u8, wanted: u8) -> bool {
        let middle = self.center(w, over);
        for _ in 0..40 {
            self.wheel(w, middle, [0.0, -PICTURE], CMD);
            nap(PICTURE_TAKES);
            if self.chosen(w) == Some(wanted) {
                return true;
            }
        }
        false
    }

    /// The one in the middle of the open drum.
    pub(super) fn chosen(&self, w: usize) -> Option<u8> {
        self.ask(move |app, _| app.windows.desk(w)?.drum()?.chosen()?.number())
    }

    /// Clicks a picture of the open drum where no nearer one lies over it. Answers whether it is there.
    pub(super) fn click_picture(&self, w: usize, number: u8) -> bool {
        let spot = self.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            let (drum, stage, now) = (desk.drum()?, desk.stage(), Instant::now());
            let middle = drum.cards(&stage, now).last()?.tilt.middle;
            let high = stage.screen[1] as usize;
            let ys: Vec<f32> = (0..high)
                .step_by(4)
                .map(|y| y as f32)
                .filter(|y| drum.at([middle[0], *y], &stage, now) == Some(Shows::Terminal(number)))
                .collect();
            let y = *ys.get(ys.len() / 2)?;
            Some([middle[0], y].map(|side| f64::from(side / desk.layout().scale)))
        });
        if let Some(spot) = spot {
            self.click_over(w, spot);
        }
        spot.is_some()
    }

    /// Clicks in the window over the screen, at a place in its points.
    pub(super) fn click_over(&self, w: usize, spot: Point) {
        self.ask(move |app, _| {
            let Some(over) = &app.shown[&w].over else { return };
            let window = of_mac(&over.window);
            let point = NSPoint::new(spot[0], window.frame().size.height - spot[1]);
            for kind in [Kind::LeftMouseDown, Kind::LeftMouseUp] {
                let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                    kind, point, NONE, NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, BEARS, 1, 1.0,
                );
                this_app().postEvent_atStart(&event.unwrap(), false);
            }
        });
        nap(50);
    }

    /// Opens the menu with a right click on one and clicks what is wanted in it. Answers whether it was there.
    pub(super) fn choose(
        &mut self,
        w: usize,
        t: u8,
        wanted: impl Fn(&Act) -> bool + Send + Sync + 'static,
    ) -> bool {
        let middle = self.center(w, t);
        self.go(w, middle);
        self.button(w, Kind::RightMouseDown, NONE);
        self.button(w, Kind::RightMouseUp, NONE);
        if !self.until(COMES, move |app| sheets(app, w) == 1) {
            return false;
        }
        nap(WATCHED);
        let wanted = std::sync::Arc::new(wanted);
        let asked = wanted.clone();
        let mut spot = self.ask(move |app, _| spot_of(app, w, &*asked));
        // Since issue 34 the lines of Split, the palettes and the colours stand in side lists: each is opened by a
        // click on its line, until what is wanted is there.
        for side in [Side::Split, Side::Palette, Side::Colour] {
            if spot.is_some() {
                break;
            }
            let line = self.ask(move |app, _| spot_of(app, w, &|act| *act == Act::Side(side)));
            let Some(line) = line else { continue };
            self.click(w, line, NONE);
            nap(WATCHED);
            let asked = wanted.clone();
            spot = self.ask(move |app, _| spot_of(app, w, &*asked));
        }
        if let Some(spot) = spot {
            self.click(w, spot, NONE);
        }
        spot.is_some()
    }

    /// Turns the wheel over a place, with keys held, as winit tells the window of it.
    pub(super) fn wheel(&self, w: usize, spot: Point, by: Point, held: Held) {
        self.ask(move |app, events| {
            let (window, scale) = {
                let window = &app.shown[&w].window;
                (window.id(), window.scale_factor())
            };
            let device_id = DeviceId::dummy();
            let mods = if held.contains(CMD) {
                ModifiersState::SUPER
            } else {
                ModifiersState::empty()
            };
            let position = LogicalPosition::new(spot[0], spot[1]).to_physical(scale);
            let delta = LogicalPosition::new(by[0], by[1]).to_physical(scale);
            for event in [
                WindowEvent::ModifiersChanged(mods.into()),
                WindowEvent::CursorMoved {
                    device_id,
                    position,
                },
                WindowEvent::MouseWheel {
                    device_id,
                    delta: MouseScrollDelta::PixelDelta(delta),
                    phase: TouchPhase::Moved,
                },
            ] {
                app.window_event(events, window, event);
            }
        });
    }

    /// Lets go of every key that changes others, as the Mac says it: the library for windows hears it and tells Draken.
    /// After a key with Cmd this is the way: told to Draken alone, the library goes on believing that Cmd is held,
    /// and says nothing when the next key comes with Cmd and Shift.
    pub(super) fn lets_go(&self, w: usize) {
        self.ask(move |app, _| {
            let Some(shown) = app.shown.get(&w) else { return };
            let (window, none) = (of_mac(&shown.window), NSString::from_str(""));
            // The key with the code 0 stands for none: only the keys that are held change.
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                Kind::FlagsChanged, NSPoint::new(0.0, 0.0), NONE, NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, &none, &none, false, 0,
            );
            window.sendEvent(&event.unwrap());
        });
        nap(20);
    }

    /// Lets go of Cmd.
    pub(super) fn release(&self, w: usize) {
        self.holds(w, false);
        nap(20);
    }

    /// Tells a window whether Cmd is held. winit does not say it again when it was held in the click before, and it
    /// has not heard that the script let go.
    pub(super) fn holds(&self, w: usize, cmd: bool) {
        self.ask(move |app, events| {
            let window = app.shown[&w].window.id();
            let held = if cmd {
                ModifiersState::SUPER
            } else {
                ModifiersState::empty()
            };
            app.window_event(events, window, WindowEvent::ModifiersChanged(held.into()));
        });
    }
}

// ---- the wheel that has to rest after a drum closed: appended on 2026-12-27

/// So often the wheel turns on without a rest, and so many milliseconds lie between two turns: less than the rest that
/// Draken asks for, as with a wheel that goes on turning by itself.
const TURNS_ON: usize = 10;
const TURN_ON_TAKES: u64 = 100;

/// After a drum closed, a wheel that turns on opens none, with Cmd or without: the push that is left in a wheel shall not
/// roll the terminals once more. Each turn inside the rest begins the rest anew. After a rest the same turn opens the drum.
/// This is what failed at the end of whole runs: the script rolled to one terminal, typed, and rolled to the next at once.
pub(super) fn wheel_rests(qa: &mut Qa) {
    let found = qa.ask(|app, _| {
        let mut all = app.windows.order().into_iter();
        all.find(|w| {
            let desk = app.windows.desk(*w).unwrap();
            desk.roots().count() > 1 && desk.shows_root().is_some()
        })
    });
    let Some(w) = found else {
        return qa.check(
            "a window has two terminals for the wheel that has to rest",
            false,
            (),
        );
    };
    qa.bring(w);
    let own = qa.root(w);
    let other = qa.ask(move |app, _| {
        let mut all = app.windows.desk(w).unwrap().roots();
        all.find(|one| *one != own).unwrap()
    });
    let taken = move |app: &mut App, wanted: u8| {
        let desk = app.windows.desk(w).unwrap();
        desk.drum().is_none() && desk.shows_root() == Some(wanted)
    };
    qa.lets_go(w);
    nap(RESTS);
    let rolled = qa.roll_to(w, own, other);
    qa.release(w);
    let comes = qa.until(COMES, move |app| taken(app, other));
    // No rest: the wheel turns on with Cmd, as the script did at the end of a whole run.
    let middle = qa.center(w, other);
    let mut opened = Vec::new();
    for _ in 0..TURNS_ON {
        qa.wheel(w, middle, [0.0, -PICTURE], CMD);
        nap(TURN_ON_TAKES);
        opened.push(qa.ask(move |app, _| app.windows.desk(w).unwrap().drum().is_some()));
    }
    qa.release(w);
    let stays = qa.ask(move |app, _| taken(app, other));
    qa.check(
        format!("window {w}: {other} is taken from the drum, and a wheel that turns on with Cmd at once, {TURNS_ON} times with {TURN_ON_TAKES} ms between two, opens no drum: {other} stays"),
        rolled && comes && opened.iter().all(|open| !open) && stays,
        (rolled, comes, &opened, stays),
    );
    nap(RESTS);
    let back = qa.roll_to(w, other, own);
    qa.release(w);
    let returns = qa.until(COMES, move |app| taken(app, own));
    qa.check(
        format!("window {w}: after a rest of {RESTS} ms the same turn opens the drum, and {own} comes back"),
        back && returns,
        (back, returns),
    );
    nap(RESTS);
}
