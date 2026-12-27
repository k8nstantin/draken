//! The drum of Draken in real windows: how Draken begins with it, what calls it, how it flies in, is turned, dragged and
//! sized, what is taken from it, and the shape of a cluster in its picture. The part of specs/qa.xml that was appended
//! with issue 32 on 2026-12-26. script.rs runs it.

use super::clusters::{ARROWS, CLUSTERED, WATCHED, WAYS};
use super::*;
use crate::frame::{Canvas, Frame, Paint, Quad};
use crate::front::NOT_A_TERMINAL;
use crate::turn::Shows;

/// The window that Draken begins with.
const FIRST: usize = 1;
/// A window with a terminal that the drum is not called from.
const OTHER: usize = 2;
const ESCAPE: (char, &str) = ('\u{1b}', "\u{1b}");
const RETURN: (char, &str) = ('\r', "\r");
const UP: (char, &str) = (ARROWS[2].0, "");
const DOWN: (char, &str) = (ARROWS[3].0, "");
/// Longer than the drum flies, in seconds.
const FLOWN: f64 = 3.0;
/// Longer than the drum takes from one picture to the next, in seconds.
const TURNS: f64 = 2.0;
/// More points of the wheel than one picture of the drum takes.
const PICTURE: f64 = 45.0;
/// How far the drum is dragged, in points: less far down than it may go on any screen.
const DRAGGED: Point = [150.0, 40.0];

/// The last frame that a window over the screen was given.
static OVER: Mutex<Option<Frame>> = Mutex::new(None);

/// The canvas of a window over the screen, which keeps the last frame that the chip was given to paint.
pub struct Watched<C>(pub C);

impl<C: Canvas> Canvas for Watched<C> {
    fn resize(&mut self, width: u32, height: u32) {
        self.0.resize(width, height);
    }

    fn begin(&mut self) -> Result<(), crate::error::Error> {
        self.0.begin()
    }

    fn keep(&mut self, uploads: &[crate::store::Upload]) {
        self.0.keep(uploads);
    }

    fn show(&mut self, frame: &Frame) -> Result<(), crate::error::Error> {
        *OVER.lock().unwrap() = Some(frame.clone());
        self.0.show(frame)
    }
}

/// What is seen of the drum of Draken in a window.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Called {
    /// How many pictures it has, the front too.
    count: usize,
    /// The one in the middle.
    chosen: Option<Shows>,
    flies: bool,
}

fn called(app: &App, w: usize) -> Option<Called> {
    let drum = app.windows.desk(w)?.drum()?;
    drum.is_called().then(|| Called {
        count: drum.count(),
        chosen: drum.chosen(),
        flies: drum.flies(Instant::now()),
    })
}

/// The one in the middle of the drum of Draken.
fn chosen(app: &App, w: usize) -> Option<Shows> {
    called(app, w)?.chosen
}

/// How large the pictures are while the drum flies, over their size at rest; none when it rests.
fn flown(app: &App, w: usize) -> Option<f32> {
    let desk = app.windows.desk(w)?;
    let cards = desk.drum()?.cards(&desk.stage(), Instant::now());
    cards.last()?.flown.map(|flown| flown.scale)
}

/// Where the drum rests and where the middle of the screen is, in points of the window over the screen, and how high a
/// picture is.
fn rests(app: &App, w: usize) -> Option<(Point, Point, f64)> {
    let desk = app.windows.desk(w)?;
    let (drum, stage, scale) = (desk.drum()?, desk.stage(), desk.layout().scale);
    let points = |pixels: f32| f64::from(pixels / scale);
    Some((
        drum.rests(&stage).map(points),
        stage.screen.map(|side| points(side) / 2.0),
        points(drum.size(&stage)[1]),
    ))
}

/// The middles of the arrow up, the words and the arrow down, left and right of the drum, in points of the window over
/// the screen.
fn arrows(app: &App, w: usize) -> Option<[[Point; 3]; 2]> {
    let desk = app.windows.desk(w)?;
    let scale = desk.layout().scale;
    let middle = |[left, top, wide, high]: [f32; 4]| {
        [left + wide / 2.0, top + high / 2.0].map(|side| f64::from(side / scale))
    };
    let both = desk.arrows(Instant::now())?;
    Some(both.map(|one| [middle(one.up), middle(one.words), middle(one.down)]))
}

/// Every main terminal of the list, whichever window has it and whether one shows it.
pub fn roots(app: &App) -> Vec<u8> {
    let all = app.windows.order().into_iter();
    let mut all: Vec<u8> = all
        .flat_map(|w| app.windows.desk(w).unwrap().roots().collect::<Vec<_>>())
        .collect();
    all.sort_unstable();
    all
}

/// What each window shows.
pub fn shown(app: &App) -> Vec<(usize, Option<u8>)> {
    let all = app.windows.order().into_iter();
    let mut all: Vec<_> = all
        .map(|w| (w, app.windows.desk(w).unwrap().shows_root()))
        .collect();
    all.sort_unstable();
    all
}

/// The window that shows a main terminal.
pub fn shows(app: &App, root: u8) -> Option<usize> {
    let mut all = shown(app).into_iter();
    all.find(|(_, one)| *one == Some(root)).map(|(w, _)| w)
}

/// Where each room of the picture in the middle of the drum stands, counted in rooms from the left top one, as the last
/// frame over the screen has it. None when the rooms are not equally large or one lies on another.
fn shape(app: &App, root: u8) -> Option<Vec<[i32; 2]>> {
    let mut desks = app.windows.order().into_iter();
    let ground = desks.find_map(|w| Some(app.windows.desk(w)?.terminal(root)?.look.background))?;
    let ground = Quad::plain([0.0; 4], ground, 255, Paint::Always).ink;
    let frame = OVER.lock().unwrap().clone()?;
    let layer = frame.layers.iter().rfind(|layer| layer.tilt.is_some())?;
    let quads = &frame.quads[layer.quads.start as usize..layer.quads.end as usize];
    let rooms: Vec<[f32; 4]> = quads
        .iter()
        .filter(|quad| quad.ink == ground)
        .map(|quad| quad.place)
        .collect();
    let [left, top, wide, high] = *rooms.first()?;
    for (index, room) in rooms.iter().enumerate() {
        let alike = (room[2] - wide).abs() < 0.5 && (room[3] - high).abs() < 0.5;
        let apart = |other: &[f32; 4]| {
            (room[0] - other[0]).abs() >= wide - 0.5 || (room[1] - other[1]).abs() >= high - 0.5
        };
        if !alike || !rooms[..index].iter().all(apart) {
            return None;
        }
    }
    let at = |room: &[f32; 4]| {
        [
            ((room[0] - left) / wide).round() as i32,
            ((room[1] - top) / high).round() as i32,
        ]
    };
    Some(from_the_corner(rooms.iter().map(at).collect()))
}

/// The same places counted from the left top one of them, in order.
fn from_the_corner(mut all: Vec<[i32; 2]>) -> Vec<[i32; 2]> {
    let least = |i: usize| all.iter().map(|one| one[i]).min().unwrap_or(0);
    let (left, top) = (least(0), least(1));
    all.iter_mut()
        .for_each(|one| *one = [one[0] - left, one[1] - top]);
    all.sort_unstable();
    all
}

/// Where each place of a cluster stands, counted in places from the left top one.
fn places(app: &App, root: u8) -> Option<Vec<[i32; 2]>> {
    let mut desks = app.windows.order().into_iter();
    let cluster = desks.find_map(|w| app.windows.desk(w)?.cluster_of(root))?;
    let all = cluster.places().iter();
    Some(from_the_corner(
        all.map(|place| [place.at.across, place.at.down]).collect(),
    ))
}

// ---- how Draken begins

/// Draken begins with its drum and no terminal. Left without one it goes out of sight, and the Dock calls it back. The
/// parts of before need a terminal in window 1: the front is taken, and that makes the first one.
/// The called drum with nothing but its front, at rest.
const ALONE: Called = Called {
    count: 1,
    chosen: Some(Shows::Front),
    flies: false,
};

/// How small the drum is when it is called and 400 ms later, whether it comes to rest with the front alone, and whether
/// arrows stand beside it then.
fn flies_alone(qa: &Qa, w: usize) -> (Option<f32>, Option<f32>, bool, bool) {
    let small = qa.ask(move |app, _| flown(app, w));
    nap(400);
    let larger = qa.ask(move |app, _| flown(app, w));
    let lands = qa.until(FLOWN, move |app| called(app, w) == Some(ALONE));
    let sides = qa.ask(move |app, _| arrows(app, w).is_some());
    (small, larger, lands, sides)
}

pub fn start(qa: &mut Qa) {
    let w = FIRST;
    let comes = qa.until(COMES, move |app| called(app, w).is_some());
    let mut flight = flies_alone(qa, w);
    let (none, away) = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        (desk.numbers().is_empty(), desk.is_away())
    });
    qa.check(
        "Draken begins with its drum, and with no terminal",
        comes && none && away,
        (comes, none, away),
    );
    // The Mac may give the copy the keys at its start and take them away at once, since another app has the keyboard.
    // Then the drum closes and Draken is out of sight, as it is when another app comes to the front. It is called once
    // more, and the flight is looked at there.
    if qa.ask(move |app, _| called(app, w).is_none() && this_app().isHidden()) {
        println!(
            "note  the Mac took the keys from the copy at its start: the drum closed, and it is called once more"
        );
        as_the_dock(qa, w);
        qa.until(COMES, move |app| called(app, w).is_some());
        flight = flies_alone(qa, w);
    }
    let (small, larger, lands, sides) = flight;
    let grows = matches!((small, larger), (Some(small), Some(larger)) if small < larger);
    let now = qa.ask(move |app, _| (called(app, w), this_app().isHidden(), this_app().isActive()));
    qa.check(
        "the drum flies in from small to large and rests with Draken in front, alone and without arrows",
        grows && lands && !sides,
        (small, larger, lands, sides, now),
    );
    let alone = ALONE;
    nap(4 * WATCHED);
    qa.keys(&[ESCAPE], NONE);
    let gone = qa.until(COMES, move |app| {
        called(app, w).is_none() && this_app().isHidden()
    });
    qa.check(
        "Esc closes it, and with no terminal Draken goes out of sight",
        gone,
        qa.ask(move |app, _| (called(app, w), this_app().isHidden())),
    );
    nap(2 * WATCHED);
    as_the_dock(qa, w);
    let back = qa.until(COMES, move |app| {
        called(app, w) == Some(alone) && !this_app().isHidden()
    });
    qa.check(
        "called as the Dock calls, the drum of Draken comes again",
        back,
        qa.ask(move |app, _| (called(app, w), this_app().isHidden())),
    );
    if !back {
        // What comes next needs the drum, so that one fault stays one.
        qa.ask(|_, _| this_app().unhideWithoutActivation());
        qa.keys(&[('D', "D")], CMD);
        qa.lets_go(w);
        qa.until(FLOWN, move |app| called(app, w) == Some(alone));
    }
    nap(2 * WATCHED);
    qa.keys(&[RETURN], NONE);
    let opens = qa.ready(w, 1);
    let (closed, away) = qa.ask(move |app, _| {
        let desk = app.windows.desk(w).unwrap();
        (called(app, w).is_none(), desk.is_away())
    });
    qa.check(
        "Return on the front makes the first terminal, and the drum is gone",
        opens && closed && !away,
        (opens, closed, away),
    );
    all_hidden(qa, w);
}

/// The only terminal is moved and hidden, so Draken is out of sight. Called as the Dock calls, the drum has it after
/// the front, and taken it stands where it stood.
fn all_hidden(qa: &mut Qa, w: usize) {
    let main = qa.top(w);
    let home = qa.outline(w);
    qa.place(w, ([home.0[0] + 60.0, home.0[1] + 40.0], home.1));
    nap(2 * WATCHED);
    let stood = qa.ask(move |app, _| clusters::root_on_screen(app, w));
    for (hides, takes) in [
        ("Cmd-Shift-M", "Return"),
        ("the yellow button", "a click on its picture"),
    ] {
        if hides == "Cmd-Shift-M" {
            qa.keys(&[('M', "M")], CMD);
            qa.lets_go(w);
        } else {
            qa.click_light(w, Light::PutAway);
        }
        let away = qa.until(COMES, move |app| {
            app.windows.desk(w).unwrap().is_away() && this_app().isHidden()
        });
        let kept = qa.ask(|app, _| (roots(app), shown(app)));
        qa.check(
            format!(
                "{hides} hides the only terminal: Draken is out of sight, and the list keeps {main}"
            ),
            away && kept.0 == [main] && kept.1.iter().all(|one| one.1.is_none()),
            (away, &kept),
        );
        nap(2 * WATCHED);
        as_the_dock(qa, w);
        let back = qa.until(FLOWN, move |app| {
            called(app, w).is_some_and(|drum| drum.count == 2 && !drum.flies)
                && !this_app().isHidden()
        });
        let sides = qa.ask(move |app, _| arrows(app, w).is_some());
        qa.check(
            format!("hidden by {hides} and called as the Dock calls, the drum has Draken and {main}, with the arrows beside it"),
            back && sides,
            qa.ask(move |app, _| (called(app, w), this_app().isHidden(), sides)),
        );
        let turned = qa.turns_to(w, Shows::Terminal(main));
        nap(2 * WATCHED);
        if takes == "Return" {
            qa.keys(&[RETURN], NONE);
        } else {
            qa.click_picture(w, main);
        }
        let comes = qa.until(COMES, move |app| {
            called(app, w).is_none() && shows(app, main) == Some(w)
        });
        nap(2 * WATCHED);
        let now = qa.ask(move |app, _| clusters::root_on_screen(app, w));
        let same = (0..2).all(|i| (now[i] - stood[i]).abs() < 2.0);
        qa.check(
            format!("taken with {takes}, {main} is back in its window where it stood"),
            turned && comes && same,
            (turned, comes, now, stood),
        );
        let tag = if takes == "Return" {
            "backbyreturn"
        } else {
            "backbyclick"
        };
        qa.types(
            &format!("and typing goes to it, after {takes}"),
            w,
            main,
            tag,
        );
    }
    qa.place(w, home);
}

/// What the Mac says when the icon in the Dock is clicked: the window has the keys, while Draken is still hidden.
fn as_the_dock(qa: &Qa, w: usize) {
    qa.ask(move |app, events| {
        let window = app.shown[&w].window.id();
        app.window_event(events, window, WindowEvent::Focused(true));
        this_app().unhideWithoutActivation();
    });
}

// ---- a start in a terminal, in a run of its own

/// With the setting that says so Draken begins in a terminal, as it did before the drum, and the drum comes when it is
/// called. Then all is hidden: Cmd-T on the drum makes a terminal, and the hidden one gets a window of its own.
pub fn in_a_terminal(qa: &mut Qa) {
    let w = FIRST;
    let opens = qa.ready(w, 1);
    let (drum, away) =
        qa.ask(move |app, _| (called(app, w), app.windows.desk(w).unwrap().is_away()));
    qa.check(
        "with start set to terminal, Draken begins in a terminal and with no drum",
        opens && drum.is_none() && !away,
        (opens, drum, away),
    );
    let first = qa.top(w);
    qa.types("and typing goes to it", w, first, "beganinaterminal");
    let rests = qa.calls(w);
    let count = qa.ask(move |app, _| called(app, w).map(|drum| drum.count));
    qa.check(
        "Cmd-Shift-D brings the drum there too, with Draken and that terminal",
        rests && count == Some(2),
        (rests, count),
    );
    let gone = qa.leaves(w);
    let stays = qa.ask(move |app, _| !this_app().isHidden() && shows(app, first) == Some(w));
    qa.check(
        "Esc closes it, and the terminal stays",
        gone && stays,
        (gone, stays),
    );
    new_while_hidden(qa, w, first);
}

/// The only terminal is moved and hidden. Cmd-T on the drum makes one more in the window, and the hidden one, taken
/// while that one is displayed, gets a window of its own where it stood.
fn new_while_hidden(qa: &mut Qa, w: usize, first: u8) {
    let home = qa.outline(w);
    qa.place(w, ([home.0[0] + 60.0, home.0[1] + 40.0], home.1));
    nap(2 * WATCHED);
    let before = qa.ask(move |app, _| (clusters::root_on_screen(app, w), clusters::stand(app, w)));
    qa.keys(&[('M', "M")], CMD);
    qa.lets_go(w);
    let away = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().is_away() && this_app().isHidden()
    });
    nap(2 * WATCHED);
    as_the_dock(qa, w);
    let back = qa.until(FLOWN, move |app| {
        called(app, w).is_some_and(|drum| drum.count == 2 && !drum.flies) && !this_app().isHidden()
    });
    nap(2 * WATCHED);
    qa.command('t');
    qa.lets_go(w);
    let made = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        called(app, w).is_none() && desk.shows_root().is_some_and(|root| root != first)
    }) && qa.ready(w, 2);
    let second = qa.top(w);
    let kept = qa.ask(|app, _| (roots(app).len(), shown(app)));
    qa.check(
        format!("all hidden and the drum called: Cmd-T makes terminal {second} in the window, and {first} stays hidden"),
        away && back && made && kept.0 == 2 && kept.1 == [(w, Some(second))],
        (away, back, made, &kept),
    );
    qa.types(
        "and typing goes to the new one",
        w,
        second,
        "newwhilehidden",
    );
    let rests = qa.calls(w);
    let turned = qa.turns_to(w, Shows::Terminal(first));
    nap(2 * WATCHED);
    qa.keys(&[RETURN], NONE);
    let comes = qa.until(COMES, move |app| {
        called(app, w).is_none() && shows(app, first).is_some_and(|own| own != w)
    });
    let m = qa.ask(move |app, _| shows(app, first)).unwrap_or(w);
    let ready = comes && qa.ready(m, 1);
    let was = before.0;
    qa.until(COMES, move |app| {
        let at = clusters::root_on_screen(app, m);
        (0..2).all(|i| (at[i] - was[i]).abs() < 2.0) && app.windows.desk(m).unwrap().settled()
    });
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| (clusters::root_on_screen(app, m), clusters::stand(app, m)));
    let stood = (0..2).all(|i| (now.0[i] - before.0[i]).abs() < 2.0);
    let stays = qa.ask(move |app, _| shows(app, second)) == Some(w);
    qa.check(
        format!("taken with Return while {second} is displayed, {first} has a window of its own where it stood, as large as it was, and {second} stays"),
        rests && turned && ready && m != w && stood && now.1 == before.1 && stays,
        (rests, turned, ready, m, &now, &before, stays),
    );
    if m != w {
        qa.types("and typing goes to it", m, first, "ownwindowagain");
    }
}

// ---- the drum over the windows of the parts before

/// The drum of Draken, called from a window with clusters while 15 windows are open.
pub fn all(qa: &mut Qa) {
    let w = *CLUSTERED.start();
    flies_in(qa, w);
    turns(qa, w);
    front_taken(qa, w);
    sizes(qa, w);
    dragged(qa, w);
    not_over_a_question(qa, w);
    displayed_comes(qa, w);
    new_terminal(qa, w);
    hidden_comes(qa, w);
}

/// Cmd-Shift-D: it flies in, rests in the middle of the screen, and has every terminal behind its front.
fn flies_in(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let total = qa.ask(|app, _| roots(app).len());
    qa.keys(&[('D', "D")], CMD);
    qa.lets_go(w);
    let comes = qa.until(1.0, move |app| called(app, w).is_some());
    let small = qa.ask(move |app, _| flown(app, w));
    nap(400);
    let larger = qa.ask(move |app, _| flown(app, w));
    let lands = qa.until(FLOWN, move |app| {
        called(app, w).is_some_and(|drum| !drum.flies)
    });
    let grows =
        matches!((small, larger), (Some(small), Some(larger)) if small < larger && larger < 1.0);
    qa.check(
        format!(
            "window {w}: Cmd-Shift-D calls the drum of Draken, and it flies in from small to large"
        ),
        comes && grows && lands,
        (comes, small, larger, lands),
    );
    let seen = qa.ask(move |app, _| (called(app, w), rests(app, w), flown(app, w)));
    let want = Called {
        count: total + 1,
        chosen: Some(Shows::Front),
        flies: false,
    };
    let in_middle = seen
        .1
        .is_some_and(|(at, middle, _)| (0..2).all(|i| (at[i] - middle[i]).abs() < 1.5));
    qa.check(
        format!("window {w}: it rests in the middle of the screen at its full size, Draken in front and each of the {total} terminals of all windows once behind it"),
        seen.0 == Some(want) && in_middle && seen.2.is_none(),
        seen,
    );
    let sides = qa.ask(move |app, _| Some((arrows(app, w)?, rests(app, w)?)));
    let stand = sides.is_some_and(|([left, right], (at, _, high))| {
        let in_order = |side: &[Point; 3]| {
            side[0][1] < side[1][1]
                && side[1][1] < side[2][1]
                && (side[1][1] - at[1]).abs() < high / 2.0
        };
        left.iter().all(|one| one[0] < at[0])
            && right.iter().all(|one| one[0] > at[0])
            && in_order(&left)
            && in_order(&right)
    });
    qa.check(
        format!("window {w}: an arrow up, the words and an arrow down stand on both sides of it"),
        stand,
        sides,
    );
}

/// The four arrows, the words between them, the arrow keys and the wheel. Nothing changes meanwhile, and Esc leaves all
/// as it was. The drum is open when this begins.
fn turns(qa: &mut Qa, w: usize) {
    let own = Shows::Terminal(qa.root(w));
    let before = qa.ask(|app, _| shown(app));
    let Some([left, right]) = qa.ask(move |app, _| arrows(app, w)) else {
        return qa.check(
            format!("window {w}: the drum of Draken has its arrows"),
            false,
            (),
        );
    };
    let mut came = Vec::new();
    for (name, spot, wanted) in [
        ("down on the right", right[2], own),
        ("up on the left", left[0], Shows::Front),
        ("down on the left", left[2], own),
        ("up on the right", right[0], Shows::Front),
    ] {
        qa.click_over(w, spot);
        let turned = qa.until(TURNS, move |app| chosen(app, w) == Some(wanted));
        came.push((name, turned));
        nap(WATCHED);
    }
    qa.check(
        format!("window {w}: a click on each of the four arrows turns it by one, down to the terminal of this window and up to Draken"),
        came.iter().all(|one| one.1),
        came,
    );
    for spot in [left[1], right[1]] {
        qa.click_over(w, spot);
        nap(WATCHED);
    }
    let stays = qa.ask(move |app, _| chosen(app, w));
    qa.check(
        format!(
            "window {w}: a click on the words between the arrows turns nothing and closes nothing"
        ),
        stays == Some(Shows::Front),
        stays,
    );
    let mut came = Vec::new();
    for (key, wanted) in [(DOWN, own), (UP, Shows::Front)] {
        qa.keys(&[key], NONE);
        came.push(qa.until(TURNS, move |app| chosen(app, w) == Some(wanted)));
        nap(WATCHED);
    }
    qa.check(
        format!("window {w}: the arrow keys turn it down and up"),
        came == [true, true],
        came,
    );
    let mut came = Vec::new();
    for (key, wanted) in [(('j', "j"), own), (UP, Shows::Front)] {
        qa.keys(&[key], NONE);
        came.push(qa.until(TURNS, move |app| chosen(app, w) == Some(wanted)));
        nap(WATCHED);
    }
    qa.check(
        format!("window {w}: the letter j turns it down as the arrow does"),
        came == [true, true],
        came,
    );
    let mut came = Vec::new();
    for (by, wanted) in [(-PICTURE, own), (PICTURE, Shows::Front)] {
        qa.wheel_over(w, by);
        came.push(qa.until(TURNS, move |app| chosen(app, w) == Some(wanted)));
        nap(2 * WATCHED);
    }
    qa.check(
        format!("window {w}: the wheel turns it down and up, with no key held"),
        came == [true, true],
        came,
    );
    let same = qa.ask(|app, _| shown(app)) == before && qa.front() == w;
    let gone = qa.leaves(w);
    qa.check(
        format!("window {w}: nothing changes while it turns, and Esc closes it"),
        same && gone,
        (same, gone),
    );
}

/// The front is no terminal: while there are terminals, Return and a click on it take nothing, and Draken says how one
/// is taken or made.
fn front_taken(qa: &mut Qa, w: usize) {
    let rested = qa.calls(w);
    let before = qa.ask(|app, _| (shown(app), roots(app)));
    let says = move |app: &mut App| {
        let said = app.windows.desk(w).unwrap().notice() == Some(NOT_A_TERMINAL);
        said && chosen(app, w) == Some(Shows::Front)
    };
    qa.tells(w, "Return on the front of the drum".to_owned());
    qa.keys(&[RETURN], NONE);
    let by_key = qa.until(TURNS, says);
    nap(2 * WATCHED);
    qa.tells(w, "a click on the front of the drum".to_owned());
    if let Some((at, ..)) = qa.ask(move |app, _| rests(app, w)) {
        qa.click_over(w, at);
    }
    let by_click = qa.until(TURNS, says);
    nap(2 * WATCHED);
    let same = qa.ask(|app, _| (shown(app), roots(app))) == before;
    qa.leaves(w);
    qa.check(
        format!("window {w}: Return on the front and a click on it take nothing: Draken says that it is no terminal, and the drum stays"),
        rested && by_key && by_click && same,
        (rested, by_key, by_click, same),
    );
}

/// Cmd + and Cmd - size it, and it keeps that for the next call. The drum of the terminals and the letters keep theirs.
fn sizes(qa: &mut Qa, w: usize) {
    let high = move |app: &App| {
        let desk = app.windows.desk(w).unwrap();
        desk.drum().map_or(0.0, |drum| drum.size(&desk.stage())[1])
    };
    let points = move |app: &App| {
        let desk = app.windows.desk(w).unwrap();
        desk.terminal(desk.current().unwrap()).unwrap().print.points
    };
    // The drum of the terminals, as Cmd-Shift-J opens it.
    let of_the_list = |qa: &mut Qa| {
        qa.keys(&[('J', "J")], CMD);
        nap(WATCHED);
        let high = qa.ask(move |app, _| high(app));
        qa.keys(&[ESCAPE], CMD);
        qa.lets_go(w);
        nap(WATCHED);
        high
    };
    qa.bring(w);
    let letters = qa.ask(move |app, _| points(app));
    let list_before = of_the_list(qa);
    qa.calls(w);
    let first = qa.ask(move |app, _| high(app));
    let mut sizes = Vec::new();
    for key in ['+', '+', '-'] {
        qa.command(key);
        nap(WATCHED);
        sizes.push(qa.ask(move |app, _| high(app)));
    }
    qa.lets_go(w);
    qa.leaves(w);
    let list_after = of_the_list(qa);
    qa.calls(w);
    let again = qa.ask(move |app, _| high(app));
    qa.command('0');
    nap(WATCHED);
    let back = qa.ask(move |app, _| high(app));
    qa.lets_go(w);
    qa.leaves(w);
    let [one, two, three] = sizes[..] else { return };
    qa.check(
        format!("window {w}: Cmd + and Cmd - size the drum of Draken, it is called again as large, and Cmd 0 gives the first size"),
        first > 0.0 && first < one && one < two && three == one && again == one && back == first,
        (first, &sizes, again, back),
    );
    let stays = qa.ask(move |app, _| points(app)) == letters;
    qa.check(
        format!(
            "window {w}: the drum of the terminals and the letters keep their own size meanwhile"
        ),
        list_before > 0.0 && list_after == list_before && stays,
        (list_before, list_after, stays),
    );
}

/// The mouse drags it by a picture. A press that hardly moves is a click, and beside the drum a click closes it. The next
/// call brings it to the middle again.
fn dragged(qa: &mut Qa, w: usize) {
    qa.calls(w);
    let Some((from, ..)) = qa.ask(move |app, _| rests(app, w)) else {
        return qa.check(
            format!("window {w}: the drum of Draken rests somewhere"),
            false,
            (),
        );
    };
    qa.tells(w, "the drum is dragged".to_owned());
    qa.over_mouse(w, Kind::LeftMouseDown, from);
    let steps = 8;
    for step in 1..=steps {
        let part = f64::from(step) / f64::from(steps);
        let spot = [from[0] + DRAGGED[0] * part, from[1] + DRAGGED[1] * part];
        qa.over_mouse(w, Kind::LeftMouseDragged, spot);
    }
    nap(WATCHED);
    let there = [from[0] + DRAGGED[0], from[1] + DRAGGED[1]];
    qa.over_mouse(w, Kind::LeftMouseUp, there);
    nap(2 * WATCHED);
    let now = qa.ask(move |app, _| (rests(app, w).map(|one| one.0), chosen(app, w)));
    let moved = now
        .0
        .is_some_and(|at| (0..2).all(|i| (at[i] - there[i]).abs() < 2.0));
    let said = qa.notice(w);
    qa.check(
        format!(
            "window {w}: the mouse drags the drum of Draken by a picture, and takes nothing by that"
        ),
        moved && now.1 == Some(Shows::Front) && said.as_deref() != Some(NOT_A_TERMINAL),
        (from, now, said),
    );
    // Less than a hand moves when it clicks: that is a click on the front.
    qa.over_mouse(w, Kind::LeftMouseDown, there);
    qa.over_mouse(w, Kind::LeftMouseDragged, [there[0] + 2.0, there[1] + 1.0]);
    qa.over_mouse(w, Kind::LeftMouseUp, [there[0] + 2.0, there[1] + 1.0]);
    let clicked = qa.until(TURNS, move |app| {
        app.windows.desk(w).unwrap().notice() == Some(NOT_A_TERMINAL)
    });
    let stays = qa.ask(move |app, _| rests(app, w).map(|one| one.0));
    qa.check(
        format!("window {w}: a press that moves two points is a click, and drags nothing"),
        clicked && stays == now.0,
        (clicked, stays),
    );
    nap(WATCHED);
    // Far from every picture and every arrow.
    qa.click_over(w, [24.0, 24.0]);
    let closes = qa.until(TURNS, move |app| called(app, w).is_none());
    qa.check(
        format!("window {w}: a click beside the drum of Draken closes it"),
        closes,
        qa.ask(move |app, _| called(app, w)),
    );
    qa.leaves(w);
    qa.calls(w);
    let again = qa.ask(move |app, _| rests(app, w));
    let in_middle =
        again.is_some_and(|(at, middle, _)| (0..2).all(|i| (at[i] - middle[i]).abs() < 1.5));
    qa.leaves(w);
    qa.check(
        format!("window {w}: called again, it rests in the middle of the screen"),
        in_middle,
        again,
    );
}

/// While a question is open the key calls no drum.
fn not_over_a_question(qa: &mut Qa, w: usize) {
    qa.bring(w);
    qa.command('w');
    let asks = qa.until(COMES, move |app| asks(app, w));
    qa.keys(&[('D', "D")], CMD);
    qa.lets_go(w);
    nap(2 * WATCHED);
    let none = qa.ask(move |app, _| called(app, w).is_none() && super::asks(app, w));
    qa.keys(&[ESCAPE], NONE);
    let stays = qa.until(COMES, move |app| !super::asks(app, w));
    qa.check(
        format!("window {w}: over a question Cmd-Shift-D calls no drum, and the question stays"),
        asks && none && stays,
        (asks, none, stays),
    );
}

/// A terminal that another window displays comes to the front with its window. Nothing is hidden and nothing trades.
fn displayed_comes(qa: &mut Qa, w: usize) {
    let wanted = qa.root(OTHER);
    let before = qa.ask(|app, _| (shown(app), roots(app)));
    qa.calls(w);
    let turned = qa.turns_to(w, Shows::Terminal(wanted));
    nap(2 * WATCHED);
    qa.keys(&[RETURN], NONE);
    let comes = qa.until(COMES, move |app| {
        called(app, w).is_none() && app.windows.order()[0] == OTHER
    });
    let same = qa.ask(|app, _| (shown(app), roots(app))) == before;
    qa.check(
        format!("window {w}: terminal {wanted} is taken from the drum of Draken, and window {OTHER}, which displays it, comes to the front: none is hidden and none trades"),
        turned && comes && same,
        (turned, comes, same, qa.front()),
    );
    qa.types(
        &format!("window {OTHER}: and typing goes to it"),
        OTHER,
        qa.top(OTHER),
        "calledfront",
    );
    qa.leaves(w);
}

/// Cmd-T on the drum makes a new terminal in the window it was called from.
fn new_terminal(qa: &mut Qa, w: usize) {
    let (own, before) = (
        qa.root(w),
        qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers()),
    );
    qa.calls(w);
    qa.command('t');
    qa.lets_go(w);
    let opens = qa.ready(w, before.len() + 1);
    let (new, closed) = (qa.root(w), qa.ask(move |app, _| called(app, w).is_none()));
    qa.check(
        format!("window {w}: Cmd-T on the drum of Draken makes terminal {new} here, and the drum is gone"),
        opens && closed && new != own && !before.contains(&new),
        (opens, closed, new),
    );
    qa.types(
        &format!("window {w}: and {new} works"),
        w,
        new,
        &format!("callednew{w}"),
    );
    qa.command('w');
    qa.until(COMES, move |app| asks(app, w));
    qa.keys(&[('n', "n")], NONE);
    let want: &'static [u8] = before.leak();
    let gone = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w).unwrap();
        desk.settled() && desk.numbers() == want
    });
    qa.check(
        format!("window {w}: closed again, the one that was here before comes up"),
        gone && qa.root(w) == own,
        (gone, qa.root(w)),
    );
}

/// A new window with an angle: one right of the main one and one below that. It is hidden, its picture on the drum has
/// its shape, and taken from there it stands where it stood, in a window of its own, and no other is hidden.
fn hidden_comes(qa: &mut Qa, w: usize) {
    qa.bring(w);
    let had: &'static [usize] = qa.ask(|app, _| app.windows.order()).leak();
    qa.command('n');
    qa.lets_go(w);
    // The new one is the one that was not there.
    let new = move |app: &App| {
        let mut all = app.windows.order().into_iter();
        all.find(|one| !had.contains(one))
    };
    let Some(n) = qa
        .until(COMES, move |app| {
            new(app).is_some_and(|n| app.shown.contains_key(&n))
        })
        .then(|| qa.ask(move |app, _| new(app)))
        .flatten()
    else {
        return qa.check("Cmd-N opens one more window", false, ());
    };
    let opens = qa.ready(n, 1);
    let main = qa.top(n);
    qa.check(
        format!("Cmd-N opens window {n}"),
        opens && qa.front() == n,
        qa.front(),
    );
    let screen = qa.ask(|_, _| main_screen());
    qa.place(n, ([screen[0] * 0.3, screen[1] * 0.25], [420.0, 260.0]));
    qa.types(
        &format!("window {n}: {main} opens"),
        n,
        main,
        &format!("w{n}t{main}e"),
    );
    for (count, way) in [(2, WAYS[1].1), (3, WAYS[3].1)] {
        qa.keys(&[(way, "")], CMD | Held::Shift);
        qa.ready(n, count);
        let t = qa.top(n);
        qa.types(
            &format!("window {n}: {t} opens"),
            n,
            t,
            &format!("w{n}t{t}e"),
        );
    }
    // Counted from the left top: the main one, the one right of it, and the one below that.
    let angle = vec![[0, 0], [1, 0], [1, 1]];
    let stands = qa.ask(move |app, _| places(app, main));
    qa.check(
        format!("window {n}: the cluster of {main} is an angle of three"),
        stands.as_ref() == Some(&angle),
        stands,
    );
    let before = qa.ask(move |app, _| {
        let all = (shown(app), roots(app));
        (
            all,
            clusters::root_on_screen(app, n),
            clusters::stand(app, n),
        )
    });
    // It runs on while it is hidden.
    qa.click_on(n, main);
    qa.line("sleep 3; echo q$((40+2))ran");
    for (hides, takes) in [
        ("Cmd-Shift-M", "Return"),
        ("the yellow button", "a click on its picture"),
    ] {
        let n = qa.ask(move |app, _| shows(app, main)).unwrap_or(n);
        qa.bring(n);
        if hides == "Cmd-Shift-M" {
            qa.keys(&[('M', "M")], CMD);
        } else {
            qa.click_light(n, Light::PutAway);
        }
        let hidden = qa.until(COMES, move |app| {
            !app.shown.contains_key(&n) && shows(app, main).is_none()
        });
        let kept = qa.ask(|app, _| roots(app)) == before.0.1;
        qa.check(
            format!("{hides} hides terminal {main} with its splits: window {n} goes, and the list keeps it"),
            hidden && kept,
            (hidden, kept),
        );
        nap(2 * WATCHED);
        let rested = qa.calls(w);
        let count = qa.ask(move |app, _| called(app, w).map(|drum| drum.count));
        let turned = qa.turns_to(w, Shows::Terminal(main));
        nap(4 * WATCHED);
        let shape = qa.ask(move |app, _| shape(app, main));
        // Where Draken has noted that it stood, and on which screen.
        let noted = qa.ask(move |app, _| {
            let mut all = app.windows.order().into_iter();
            all.find_map(|w| app.windows.desk(w)?.stood(main))
        });
        qa.check(
            format!("the drum of Draken has the hidden {main} too, and its picture shows the angle: a room right of the main one and one below that, and none else"),
            rested && turned && count == Some(before.0.1.len() + 1) && shape.as_ref() == Some(&angle),
            (rested, turned, count, shape),
        );
        if takes == "Return" {
            qa.keys(&[RETURN], NONE);
        } else {
            qa.click_picture(w, main);
        }
        let comes = qa.until(COMES, move |app| {
            called(app, w).is_none() && shows(app, main).is_some()
        });
        let m = qa.ask(move |app, _| shows(app, main)).unwrap_or(n);
        let ready = comes && qa.ready(m, 3);
        // The window opens beside the one in front and is put where the terminal stood in the turn after it.
        let was = before.1;
        let arrives = qa.until(COMES, move |app| {
            let at = clusters::root_on_screen(app, m);
            (0..2).all(|i| (at[i] - was[i]).abs() < 2.0) && app.windows.desk(m).unwrap().settled()
        });
        nap(2 * WATCHED);
        let now = qa.ask(move |app, _| {
            // The Mac may give its window another number than it had.
            let mut all = (shown(app), roots(app));
            all.0
                .iter_mut()
                .filter(|one| one.0 == m)
                .for_each(|one| one.0 = n);
            all.0.sort_unstable();
            (
                all,
                clusters::root_on_screen(app, m),
                clusters::stand(app, m),
            )
        });
        let stood = (0..2).all(|i| (now.1[i] - before.1[i]).abs() < 2.0);
        qa.check(
            format!("taken with {takes}, {main} is displayed in a window of its own where it stood, with its splits as they were, and no other is hidden"),
            ready && now.0 == before.0 && stood && now.2 == before.2 && qa.front() == m,
            (ready, arrives, stood, now.1, before.1, qa.front(), noted, now.0 == before.0, &now.2, &before.2),
        );
        if takes == "Return" && !(stood && now.2 == before.2) {
            // In a window that is not as it was, the next round would try something else than it says.
            println!(
                "skip  the yellow button hides {main} and a click on its picture takes it: its window is not as it was"
            );
            break;
        }
    }
    let m = qa.ask(move |app, _| shows(app, main)).unwrap_or(n);
    let ran = qa.comes_out(m, main, "q42ran");
    qa.check(
        format!("window {m}: what ran in {main} while it was hidden has come out"),
        ran,
        qa.last_lines(m, main),
    );
    odd_shapes(qa, w);
}

/// The clusters of the parts before are a plus with one arm of two: the picture of each on the drum has that shape.
fn odd_shapes(qa: &mut Qa, w: usize) {
    let all = qa.ask(move |app, _| app.windows.desk(w).unwrap().roots().collect::<Vec<u8>>());
    qa.calls(w);
    for root in all {
        let turned = qa.turns_to(w, Shows::Terminal(root));
        nap(4 * WATCHED);
        let (shape, want) = qa.ask(move |app, _| (shape(app, root), places(app, root)));
        qa.check(
            format!("window {w}: the picture of {root} on the drum of Draken has the shape of its cluster, room for room"),
            turned && shape.is_some() && shape == want && want.as_ref().is_some_and(|all| all.len() > 4),
            (turned, shape, want),
        );
    }
    qa.leaves(w);
}

// ---- the hands of this part

impl Qa {
    /// Calls the drum of Draken from a window and waits until it has flown in. Answers whether it rests.
    fn calls(&self, w: usize) -> bool {
        self.bring(w);
        self.keys(&[('D', "D")], CMD);
        self.lets_go(w);
        let rests = self.until(FLOWN, move |app| {
            called(app, w).is_some_and(|drum| !drum.flies)
        });
        nap(WATCHED);
        rests
    }

    /// Closes the drum of Draken with Esc, when it is open. Answers whether it is closed.
    fn leaves(&self, w: usize) -> bool {
        if self.ask(move |app, _| called(app, w).is_some()) {
            self.keys(&[ESCAPE], NONE);
        }
        let gone = self.until(COMES, move |app| called(app, w).is_none());
        nap(WATCHED);
        gone
    }

    /// Turns the drum of Draken with the arrow down until this one is in the middle. Answers whether it is.
    fn turns_to(&self, w: usize, wanted: Shows) -> bool {
        for _ in 0..=u8::MAX {
            let now = self.ask(move |app, _| chosen(app, w));
            if now == Some(wanted) {
                return true;
            }
            self.keys(&[DOWN], NONE);
            if !self.until(TURNS, move |app| chosen(app, w) != now) {
                return false;
            }
        }
        false
    }

    /// Something the mouse does in the window over the screen, at a place in its points.
    fn over_mouse(&self, w: usize, kind: Kind, spot: Point) {
        self.ask(move |app, _| {
            let Some(over) = app.shown.get(&w).and_then(|shown| shown.over.as_ref()) else {
                return;
            };
            let window = of_mac(&over.window);
            let point = NSPoint::new(spot[0], window.frame().size.height - spot[1]);
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, point, NONE, NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, BEARS, 1, 1.0,
            );
            this_app().postEvent_atStart(&event.unwrap(), false);
        });
        nap(17); // one frame
    }

    /// Turns the wheel in the window over the screen, by points, as winit tells that window of it.
    fn wheel_over(&self, w: usize, by: f64) {
        self.ask(move |app, events| {
            let Some(over) = app.shown.get(&w).and_then(|shown| shown.over.as_ref()) else {
                return;
            };
            let (window, scale) = (over.window.id(), over.window.scale_factor());
            let delta = LogicalPosition::new(0.0, by).to_physical(scale);
            let event = WindowEvent::MouseWheel {
                device_id: DeviceId::dummy(),
                delta: MouseScrollDelta::PixelDelta(delta),
                phase: TouchPhase::Moved,
            };
            app.window_event(events, window, event);
        });
    }
}
