//! What the QA does in the windows of Draken and what it looks at: the parts of specs/qa.xml, in their order.
//!
//! tools/qa/run.py puts this file into a copy of Draken. It is no part of Draken itself. It runs on a thread of its
//! own, gives the windows events of the Mac, and prints one line for each check: `ok`, `FAIL`, `skip` or `note`. A line
//! that begins with `expect` tells run.py what it has to find in the saved files.

use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::sync_channel;
use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{
    AllocAnyThread, ClassType, DefinedClass, MainThreadMarker, class, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSCursor, NSEvent, NSEventModifierFlags as Held,
    NSEventType as Kind, NSScreen, NSView, NSWindow, NSWindowButton, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSPoint, NSProcessInfo, NSString};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{DeviceId, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::{App, News};
use crate::desk::Showing;
use crate::lights::Light;
use crate::mouse::Asked;
use crate::pace::Seen;
use crate::terminal::Life;

#[path = "called.rs"]
mod called;
#[path = "clusters.rs"]
mod clusters;
#[path = "drum_menu_look.rs"]
mod drum_menu_look;
#[path = "judged.rs"]
mod judged;
#[path = "features.rs"]
mod features;
#[path = "one_list.rs"]
mod one_list;
#[path = "phones.rs"]
mod phones;

pub use called::Watched;
pub use clusters::{has_keys, in_front};
pub use phones::code_is_shown;

/// Something done on the thread of the windows.
pub type Work = Box<dyn FnOnce(&mut App, &ActiveEventLoop) + Send>;

type Point = [f64; 2];
/// The left top and the size, in points.
type Outline = (Point, Point);

const WINDOWS: usize = 12;
/// The number that the mouse events of the script bear, here and in run.py.
const BEARS: isize = 777;
/// Longer than `grab_hold_ms`.
const HOLD: Duration = Duration::from_millis(570);
/// Longer than `double_click_ms`.
const NO_DOUBLE: Duration = Duration::from_millis(450);
/// The longest wait for something that has to come.
const COMES: f64 = 10.0;
/// The slowest a press of the mouse may be heard while much output comes.
const HEARD_WITHIN: Duration = Duration::from_millis(100);
const NONE: Held = Held(0);
const CMD: Held = Held::Command;
/// So far from a side, in points, the mouse is on the edge that resizes.
const ON_EDGE: f64 = 7.0;
/// So far from the top or the bottom, on the edge at a side, Draken has the corner. Nearer the Mac takes it, or its red
/// button is there.
const IN_CORNER: f64 = 26.0;
/// The eight places that resize: how far across and down, in halves.
const EDGES: [(&str, usize, usize); 8] = [
    ("left top corner", 0, 0),
    ("top", 1, 0),
    ("right top corner", 2, 0),
    ("left edge", 0, 1),
    ("right edge", 2, 1),
    ("left bottom corner", 0, 2),
    ("bottom", 1, 2),
    ("right bottom corner", 2, 2),
];

static MOUSE: Mutex<Option<Point>> = Mutex::new(None);
static HEARD: AtomicUsize = AtomicUsize::new(0);
static TOOK_KEYBOARD: AtomicBool = AtomicBool::new(false);
/// Whether a window that is raised takes the keyboard too, as in Draken itself.
static FOCUSES: AtomicBool = AtomicBool::new(false);

/// Where the script holds the mouse on the screen, counted as the Mac does: from the bottom, further down being more.
pub fn mouse() -> Option<Point> {
    let [x, y] = (*MOUSE.lock().unwrap())?;
    Some([x, y - main_screen()[1]])
}

/// A button of the mouse arrived.
pub fn heard() {
    HEARD.fetch_add(1, Ordering::SeqCst);
}

/// Puts a window above the others, without giving it the keyboard.
pub fn raise(window: &Window) {
    if FOCUSES.load(Ordering::SeqCst) {
        window.focus_window();
    }
    of_mac(window).orderFrontRegardless();
}

fn of_mac(window: &Window) -> Retained<NSWindow> {
    let handle = window.window_handle().unwrap();
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        panic!("no window of the Mac")
    };
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window().unwrap()
}

/// Starts the script beside the app.
pub fn start(proxy: EventLoopProxy<News>) {
    std::thread::spawn(move || {
        let mut qa = Qa {
            proxy,
            at: [0.0; 2],
        };
        if catch_unwind(AssertUnwindSafe(|| all_parts(&mut qa))).is_err() {
            println!(
                "FAIL  the script came to its end | it stopped early; the log says where, see the check of the log below"
            );
            std::process::exit(3);
        }
    });
}

fn all_parts(qa: &mut Qa) {
    let real = real_mouse();
    qa.wait("the first window", |app| app.shown.contains_key(&1));
    if std::env::var("QA_ONLY").as_deref() == Ok("terminal") {
        called::in_a_terminal(qa);
        return end(qa);
    }
    // The two runs of issue 34 that have a home of their own.
    if std::env::var("QA_ONLY").as_deref() == Ok("all_virtual") {
        drum_menu_look::alone(qa);
        return end(qa);
    }
    if std::env::var("QA_ONLY").as_deref() == Ok("remembered") {
        drum_menu_look::remembered(qa);
        return end(qa);
    }
    called::start(qa);
    if let Ok(which) = std::env::var("QA_ONLY") {
        clusters::alone(qa, &which);
        return end(qa);
    }
    open_all(qa);
    click_splits(qa);
    click_through(qa);
    click_letter(qa);
    mark(qa);
    move_all(qa);
    resize_all(qa);
    smallest(qa);
    pointer(qa);
    edge(qa);
    edge_setting(qa);
    mac_buttons(qa);
    narrow_prompt(qa);
    mouse_program(qa);
    menu(qa);
    much_output(qa);
    stack(qa);
    save(qa);
    other_screen(qa);
    dropping(qa);
    clusters::all(qa);
    features::all(qa);
    one_list::all(qa);
    called::all(qa);
    drum_menu_look::all(qa);
    judged::all(qa);
    phones::all(qa);
    if std::env::var_os("QA_FULL_SCREEN").is_some() {
        full_screen(qa);
        drop_keyboard(qa);
    } else {
        println!("skip  full screen: only with --full-screen");
    }
    still_work(qa);
    println!(
        "note  the real mouse was moved meanwhile: {}",
        real != real_mouse()
    );
    end(qa);
}

// ---- the parts

fn open_all(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        if w > 1 {
            qa.command('n');
            let opens = qa.until(COMES, move |app| app.shown.contains_key(&w)) && qa.ready(w, 1);
            qa.check(
                format!("Cmd-N opens window {w} in front"),
                opens && qa.front() == w,
                qa.front(),
            );
        } else {
            let opens = qa.ready(1, 1);
            qa.check("window 1 opens with a shell", opens, ());
        }
        let screen = qa.ask(|_, _| main_screen());
        // Each window lies a little higher and further right than the one before, so that below each a strip of the
        // one before it can be clicked.
        let size = [
            (screen[0] - 300.0).min(1500.0),
            (screen[1] - 464.0).min(620.0),
        ];
        let up = 24.0 * (WINDOWS - w) as f64;
        let place = [40.0 + 20.0 * w as f64, 60.0 + up];
        qa.place(w, (place, size));
        for split in 1..=w {
            if split > 1 {
                // A split is as large as its terminal and makes the window wider: so all of them end in this size.
                let part = (split - 1) as f64 / split as f64;
                qa.place(w, (place, [(size[0] * part).max(240.0), size[1]]));
                qa.command('d');
                // Its number is one of the list of all windows: it is the new one, at the end of the row.
                let opens = qa.ready(w, split)
                    && qa.row(w).len() == split
                    && qa.row(w).last() == Some(&qa.top(w));
                qa.check(
                    format!("window {w}: Cmd-D opens split {split}"),
                    opens,
                    qa.top(w),
                );
                qa.place(w, (place, size));
            }
            let t = qa.top(w);
            // run.py looks for this one in the saved files.
            qa.types(
                &format!("window {w}, terminal {t}: a typed command runs"),
                w,
                t,
                &format!("w{w}t{t}e"),
            );
        }
    }
    let count = qa.terminals();
    qa.check("78 terminals are open", count == 78, count);
}

fn click_splits(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        qa.bring(w);
        let row = qa.row(w);
        let mut some = vec![0, row.len() / 2, row.len() - 1];
        some.dedup();
        // The one that is selected comes last, so that each click has something to do.
        for i in some {
            qa.click_split(w, i);
            let (front, top) = (qa.front(), qa.top(w));
            qa.check(
                format!("window {w}: a click selects split {}", i + 1),
                (front, top) == (w, row[i]),
                (front, top),
            );
            qa.types(
                &format!("window {w}: typing goes to split {}", i + 1),
                w,
                row[i],
                &format!("s{w}x{i}"),
            );
        }
    }
}

fn click_through(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        qa.bring(w);
    }
    for w in (2..=WINDOWS).rev() {
        let below = w - 1;
        let row = qa.row(below);
        let split = w % row.len();
        // In the strip at the bottom of this window, which those above it leave free, over a split of the one below.
        let ((place, size), (under, wide)) = (qa.outline(w), qa.outline(below));
        let across = under[0] + wide[0] * (split as f64 + 0.5) / row.len() as f64 - place[0];
        qa.click(w, [across, size[1] - 12.0], CMD);
        let (front, top) = (qa.front(), qa.top(below));
        qa.check(
            format!(
                "Cmd-click through window {w} brings window {below}, with the split under the mouse"
            ),
            (front, top) == (below, row[split]),
            (front, top, row[split]),
        );
        qa.types(
            &format!("typing goes to that split of window {below}"),
            below,
            row[split],
            &format!("c{below}"),
        );
    }
}

fn click_letter(qa: &mut Qa) {
    qa.bring(1);
    qa.bring(2);
    let spot = qa.ask(|app, _| {
        let (desk, now) = (app.windows.desk(2).unwrap(), Instant::now());
        let scale = desk.layout().scale;
        let places = (60..580)
            .step_by(4)
            .flat_map(|y| (60..1040).step_by(4).map(move |x| (x, y)));
        places.into_iter().find_map(|(x, y)| {
            let pixel = [x as f32 * scale, y as f32 * scale];
            let (window, terminal) = app.windows.behind(2, pixel, false, now)?;
            matches!(desk.shows(pixel, now), Showing::Behind).then_some((
                [x as f64, y as f64],
                window,
                terminal,
            ))
        })
    });
    let name = "a plain click on a letter that shows through brings its window";
    let Some((at, window, terminal)) = spot else {
        return qa.check(name, false, "no letter shows through window 2");
    };
    qa.click(2, at, NONE);
    let front = qa.front();
    qa.check(
        name,
        front == window && qa.top(window) == terminal,
        (front, window, terminal),
    );
}

fn mark(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    qa.types("a word to mark", w, 1, "word");
    let word = "q42word";
    let row = qa.text(w, 1).iter().rposition(|line| line == word).unwrap();
    let (from, to) = (
        qa.cell(w, 1, 0.1, row),
        qa.cell(w, 1, word.len() as f64 - 0.1, row),
    );
    let (before, wide) = (qa.outline(w), [to[0] - from[0], 0.0]);
    sleep(NO_DOUBLE);
    qa.down(w, from, NONE);
    qa.drag(w, wide, NONE);
    sleep(HOLD);
    qa.up(w, NONE);
    let marked = qa.marked(w);
    qa.check(
        "a drag marks text, also when it rests later",
        marked.as_deref() == Some(word),
        marked,
    );
    sleep(NO_DOUBLE);
    qa.down(w, from, Held::Shift);
    sleep(HOLD);
    qa.drag(w, wide, Held::Shift);
    qa.up(w, Held::Shift);
    let marked = qa.marked(w);
    qa.check(
        "with Shift it may rest first",
        marked.as_deref() == Some(word),
        marked,
    );
    sleep(NO_DOUBLE);
    let middle = qa.cell(w, 1, 2.3, row);
    qa.click(w, middle, NONE);
    let held = qa.hold(w, middle);
    qa.up(w, NONE);
    let marked = qa.marked(w);
    qa.check(
        "a double click marks a word and takes no hold",
        marked.as_deref() == Some(word) && !held,
        (marked, held),
    );
    let after = qa.outline(w);
    qa.check(
        "the window stays where it is while text is marked",
        near(after, before),
        after,
    );
}

fn move_all(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        qa.bring(w);
        let (place, size) = qa.outline(w);
        let columns = qa.columns(w);
        let by = if w % 2 == 0 {
            [60.0, 40.0]
        } else {
            [-30.0, 25.0]
        };
        let middle = qa.middle_of(w, w / 2);
        let held = qa.hold(w, middle);
        qa.drag(w, by, NONE);
        let now = qa.outline(w);
        let follows = held && near(now, ([place[0] + by[0], place[1] + by[1]], size));
        qa.check(
            format!("window {w}: held in the middle, it follows the mouse"),
            follows,
            (held, now, place, size),
        );
        qa.up(w, NONE);
        qa.drag(w, [80.0, 0.0], NONE);
        let after = qa.outline(w);
        qa.check(
            format!("window {w}: let go, it stays"),
            near(after, now) && !qa.held(w),
            after,
        );
        let kept = qa.columns(w);
        qa.check(
            format!("window {w}: moved, its terminals keep their size"),
            kept == columns,
            (kept, columns),
        );
        let top = qa.top(w);
        qa.types(
            &format!("window {w}: typing works after the move"),
            w,
            top,
            &format!("m{w}"),
        );
    }
}

fn resize_all(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        qa.bring(w);
        if w == 1 || w == 3 {
            for edge in EDGES {
                resize(qa, w, edge, [48.0, 36.0]);
                resize(qa, w, edge, [-48.0, -36.0]);
            }
        } else {
            resize(qa, w, EDGES[w % EDGES.len()], [40.0, 30.0]);
        }
        qa.knows_size(&format!("window {w}: the shell knows its new size"), w);
    }
}

/// Presses on the edge of a window or in a corner and pulls, without a rest. The opposite side has to stay.
fn resize(qa: &mut Qa, w: usize, (name, across, down): (&str, usize, usize), by: Point) {
    let (place, size) = qa.outline(w);
    let from_end = if across == 1 { ON_EDGE } else { IN_CORNER };
    let at = [
        [ON_EDGE, size[0] * 0.47, size[0] - ON_EDGE][across],
        [from_end, size[1] * 0.6, size[1] - from_end][down],
    ];
    let held = qa.takes(w, at);
    qa.drag(w, by, NONE);
    qa.up(w, NONE);
    let side = |half: usize, by: f64| [(by, -by), (0.0, 0.0), (0.0, by)][half];
    let ((left, wide), (top, high)) = (side(across, by[0]), side(down, by[1]));
    let want = (
        [place[0] + left, place[1] + top],
        [size[0] + wide, size[1] + high],
    );
    let now = qa.outline(w);
    let name = format!("window {w}: resized at the {name} by {} {}", by[0], by[1]);
    qa.check(name, held && near(now, want), (held, now, want));
}

fn smallest(qa: &mut Qa) {
    let w = 2;
    qa.bring(w);
    let (place, size) = qa.outline(w);
    let held = qa.takes(w, [size[0] - ON_EDGE, size[1] - IN_CORNER]);
    // Each of its places keeps a few columns and rows. The least size is the one of the moment of the press: the edge
    // gets narrower with the places while the window is pulled, and with it the least size a point or two.
    let least = qa.ask(move |app, _| app.windows.desk(w).unwrap().least());
    qa.drag(w, [-2000.0, -1200.0], NONE);
    let now = qa.outline(w);
    let stops = held && near(now, (place, least)) && least[0] >= 240.0 && least[1] >= 120.0;
    qa.check(
        "pulled far too small, a window stops at its least size and its left top stays",
        stops,
        (held, now, least),
    );
    qa.drag(w, [2000.0, 1200.0], NONE);
    qa.up(w, NONE);
    let now = qa.outline(w);
    qa.check(
        "pulled back, it has its size again",
        near(now, (place, size)),
        now,
    );
    let top = qa.top(w);
    qa.types("its shell lives on", w, top, "small");
    qa.knows_size("and knows its size", w);
}

/// The Mac shows the pointer of a window only where the real mouse is, so the window is put under it.
fn pointer(qa: &mut Qa) {
    let w = 3;
    for tried in 1..=3 {
        // The Mac puts no window above its menu bar, so a mouse near the top cannot lie on the bottom of one.
        let high = qa.ask(|_, _| mouse_from_top())[1] - 40.0;
        if high < 160.0 {
            println!("skip  the pointer: the real mouse rests too near the top of the screen");
            return;
        }
        let before = real_mouse();
        let seen = pointers(qa, w, high);
        if real_mouse() == before {
            for (name, right, seen) in seen {
                qa.check(name, right, seen);
            }
            return;
        }
        println!("note  the real mouse moved while the pointer was looked at, try {tried} of 3");
    }
    println!("skip  the pointer: the real mouse did not rest");
}

fn pointers(qa: &mut Qa, w: usize, high: f64) -> Vec<(String, bool, [&'static str; 5])> {
    qa.bring(w);
    let home = qa.outline(w);
    let size = [home.1[0], home.1[1].min(high)];
    let real = qa.ask(|_, _| mouse_from_top());
    let mut all = Vec::new();
    for (name, x, y) in [
        ("middle", 0.5, 0.6),
        ("left edge", 0.0, 0.6),
        ("right edge", 1.0, 0.6),
        ("bottom", 0.5, 1.0),
        ("left bottom corner", 0.0, 1.0),
        ("right bottom corner", 1.0, 1.0),
    ] {
        let at = [
            (size[0] * x).clamp(ON_EDGE, size[0] - ON_EDGE),
            (size[1] * y).min(size[1] - if x == 0.5 { ON_EDGE } else { IN_CORNER }),
        ];
        qa.place(w, ([real[0] - at[0], real[1] - at[1]], size));
        qa.hold(w, at);
        let held = qa.shows();
        nap(120);
        let later = qa.shows();
        qa.drag(w, [8.0, 6.0], NONE);
        let moved = qa.shows();
        qa.up(w, NONE);
        nap(60);
        let on_it = qa.shows();
        qa.go(w, [size[0] * 0.5, size[1] * 0.5]);
        qa.mouse(w, Kind::LeftMouseDragged, NONE);
        nap(60);
        let after = qa.shows();
        // Let go at the edge the mouse is still on it.
        let (want, still) = match name {
            "middle" => ("hand", "arrow"),
            _ => ("resize", "resize"),
        };
        let seen = [held, later, moved, on_it, after];
        all.push((
            format!("the pointer held at the {name}: {want}, let go: {still}, away from it: arrow"),
            seen == [want, want, want, still, "arrow"],
            seen,
        ));
    }
    // From the edge of a window behind straight to that of the one in front: both are told in one turn.
    let (at, middle) = ([ON_EDGE, size[1] * 0.6], [size[0] * 0.5, size[1] * 0.5]);
    qa.place(w, ([real[0] - at[0], real[1] - at[1]], size));
    let beside = [at[0], at[1] + 9.0];
    let seen = [
        (1, [ON_EDGE, 90.0]),
        (w, at),
        (w, beside),
        (w, middle),
        (w, at),
    ]
    .map(|(w, at)| {
        qa.go(w, at);
        qa.mouse(w, Kind::LeftMouseDragged, NONE);
        nap(60);
        qa.shows()
    });
    all.push((
        "from the edge of one window straight to that of another the arrows stay".to_owned(),
        seen == ["resize", "resize", "resize", "arrow", "resize"],
        seen,
    ));
    qa.place(w, home);
    all
}

/// What the edge takes from the Mac and what it leaves to it, and that the line between two splits is no edge.
fn edge(qa: &mut Qa) {
    let w = 3;
    qa.bring(w);
    let before = qa.outline(w);
    let size = before.1;
    // The red button is Draken's own, in the bar of the main terminal: those of the Mac are hidden. Where they were,
    // in the corner, is edge.
    let red = qa.light(w, Light::Close);
    for (name, at, may) in [
        ("the middle", [size[0] * 0.45, size[1] * 0.5], true),
        ("the top edge", [size[0] * 0.5, ON_EDGE], false),
        ("the strip", [size[0] * 0.5, 30.0], true),
        ("the left edge", [ON_EDGE, size[1] * 0.5], false),
        ("the red button", red, true),
        (
            "the corner where the Mac had its buttons",
            [14.0, 13.0],
            false,
        ),
        ("the bottom edge", [size[0] * 0.5, size[1] - ON_EDGE], false),
        ("the middle again", [size[0] * 0.45, size[1] * 0.5], true),
    ] {
        qa.go(w, at);
        qa.mouse(w, Kind::LeftMouseDragged, NONE);
        nap(60);
        let seen = qa.ask(|app, _| {
            let all = app.shown.values();
            all.map(|one| of_mac(&one.window).isMovable())
                .collect::<Vec<_>>()
        });
        qa.check(
            format!("with the mouse on {name} the Mac may drag windows: {may}"),
            seen.iter().all(|one| *one == may),
            seen,
        );
    }
    // Between the edge of 16 points and the letters.
    let held = qa.hold(w, [23.0, size[1] * 0.5]);
    qa.drag(w, [30.0, 20.0], NONE);
    qa.up(w, NONE);
    let (now, want) = (
        qa.outline(w),
        ([before.0[0] + 30.0, before.0[1] + 20.0], size),
    );
    qa.check(
        "held just inside of the edge the window moves",
        held && near(now, want),
        (held, now, want),
    );
    // Splits are equally large now, so the line between two of them is no edge.
    let columns = qa.columns(w);
    for beside in [6.0, -6.0] {
        let line = qa.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            let [left, _, wide, _] = desk.room(row(app, w)[0]).unwrap().place;
            f64::from((left + wide) / desk.layout().scale)
        });
        let held = qa.takes(w, [line + beside, size[1] * 0.5]);
        qa.up(w, NONE);
        qa.check(
            format!("a press {beside} points beside the line between two splits pulls nothing"),
            !held && near(qa.outline(w), now) && qa.columns(w) == columns,
            (held, qa.outline(w), qa.columns(w)),
        );
    }
}

/// How wide the edge of a window is for a setting, in pixels: as many points as are set, and at most an eighth of the
/// shorter side of its places, so that a small place keeps most of its room.
fn edge_for(desk: &crate::desk::Desk, points: f32) -> f32 {
    let layout = desk.layout();
    let reach = desk.cluster().unwrap().reach();
    let across = (reach.last.across - reach.first.across + 1) as f32;
    let down = (reach.last.down - reach.first.down + 1) as f32;
    let shorter = (layout.window[0] / across).min(layout.window[1] / down);
    (points * layout.scale).min(shorter / 8.0).round()
}

/// Changes the width of the edge in the settings file of the run.
fn edge_setting(qa: &mut Qa) {
    let home = std::env::var("HOME").unwrap();
    let path = std::path::Path::new(&home).join(".config/draken/config.toml");
    let (w, before) = (1, std::fs::read_to_string(&path).unwrap());
    qa.bring(w);
    let (size, columns) = (qa.outline(w).1, qa.columns(w));
    for (points, at, takes) in [
        (0.0, ON_EDGE, false),
        (24.0, 20.0, true),
        (16.0, 20.0, false),
    ] {
        let text = if points == 16.0 {
            before.clone()
        } else {
            format!("{before}\nedge_points = {points:.1}\n")
        };
        std::fs::write(&path, text).unwrap();
        let follow = qa.until(COMES, move |app| {
            let all = app.windows.order().into_iter();
            all.map(|w| app.windows.desk(w).unwrap())
                .all(|desk| desk.layout().edge == edge_for(desk, points as f32))
        });
        let edges = qa.ask(|app, _| {
            let all = app.windows.order().into_iter();
            all.map(|w| app.windows.desk(w).unwrap().layout().edge)
                .collect::<Vec<_>>()
        });
        qa.check(
            format!("set to {points} points, the edge of every open window follows"),
            follow,
            edges,
        );
        let held = qa.takes(w, [at, size[1] * 0.5]);
        qa.up(w, NONE);
        qa.check(
            format!("then a press {at} points from the side takes the window at once: {takes}"),
            held == takes,
            held,
        );
        let now = qa.columns(w);
        let right = match points {
            0.0 => now[0] > columns[0],
            24.0 => now[0] < columns[0],
            _ => now == columns,
        };
        qa.check(
            "and the text has the room that is left",
            right,
            (now, &columns),
        );
        qa.knows_size("and the shell knows it", w);
    }
}

/// The red and the yellow button, which Draken draws itself in the bar of the main one. The green one fills the screen:
/// that is tried with the full screen.
fn mac_buttons(qa: &mut Qa) {
    let w = 2;
    qa.bring(w);
    let before = qa.outline(w);
    let hidden = qa.ask(move |app, _| {
        let window = of_mac(&app.shown[&w].window);
        [0, 1, 2].map(|which| {
            let button = window.standardWindowButton(NSWindowButton(which));
            button.is_none_or(|button| button.isHidden())
        })
    });
    qa.check(
        "the buttons of the Mac are hidden, for Draken has its own in the bar of the main one",
        hidden == [true; 3],
        hidden,
    );
    qa.click_light(w, Light::Close);
    let asks = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w);
        desk.is_some_and(|desk| desk.question().is_some())
    });
    qa.check("a click on the red button asks", asks, ());
    qa.keys(&[('\u{1b}', "\u{1b}")], NONE);
    let stays = qa.until(COMES, move |app| {
        let desk = app.windows.desk(w);
        desk.is_some_and(|desk| desk.question().is_none())
    });
    qa.check("and Esc keeps the window", stays, ());
    // The yellow button hides the terminal now, and its window goes: the part with the one list tries it.
    let (now, top) = (qa.outline(w), qa.top(w));
    qa.check("and it is as it was", near(now, before), now);
    qa.types("its shell lives on", w, top, "dock");
}

/// Splits narrower than their prompt get narrower and wider: zsh draws the prompt again and wipes no output.
fn narrow_prompt(qa: &mut Qa) {
    let w = 11;
    qa.bring(w);
    let (place, size) = qa.outline(w);
    let all = qa.row(w);
    for (i, t) in all.iter().enumerate() {
        qa.click_split(w, i);
        qa.types(
            &format!("window {w}, split {}: a line above the prompt", i + 1),
            w,
            *t,
            &format!("n{i}"),
        );
    }
    nap(500);
    for by in [-300.0, 0.0, 200.0, 0.0] {
        qa.place(w, (place, [size[0] + by, size[1]]));
        nap(500);
        let lost = qa.ask(move |app, _| {
            let row = row(app, w).into_iter().enumerate();
            row.filter(|(i, t)| {
                let want = format!("q42n{i}");
                !text(app, w, *t).iter().any(|line| *line == want)
            })
            .collect::<Vec<_>>()
        });
        qa.check(
            format!("window {w} wider by {by}: no split loses the line above its prompt"),
            lost.is_empty(),
            lost,
        );
    }
}

fn mouse_program(qa: &mut Qa) {
    let (w, t) = (1, 1);
    qa.bring(w);
    qa.line("printf '\\e[?1002;1006h'; cat -v");
    let asks = move |app: &mut App| {
        app.windows
            .desk(w)
            .unwrap()
            .terminal(t)
            .unwrap()
            .modes()
            .mouse
            != Asked::Nothing
    };
    let asked = qa.until(COMES, asks);
    qa.check("a program asks for the mouse", asked, ());
    let size = qa.outline(w).1;
    let at = [size[0] * 0.4, size[1] * 0.7];
    sleep(NO_DOUBLE);
    qa.click(w, at, NONE);
    let clicked = qa.until(COMES, move |app| {
        let all = text(app, w, t).concat();
        all.matches("^[[<0;").count() == 2 && all.contains('m')
    });
    qa.check(
        "it hears the press and the release of a click",
        clicked,
        qa.last_lines(w, t),
    );
    qa.down(w, at, NONE);
    qa.drag(w, [40.0, 0.0], NONE);
    qa.up(w, NONE);
    let dragged = qa.until(COMES, move |app| {
        text(app, w, t).concat().contains("^[[<32;")
    });
    qa.check("it hears a drag", dragged, qa.last_lines(w, t));
    nap(200);
    let (heard, (place, size)) = (qa.text(w, t), qa.outline(w));
    let held = qa.hold(w, at);
    qa.drag(w, [30.0, 20.0], NONE);
    qa.up(w, NONE);
    let now = qa.outline(w);
    let moves = held && near(now, ([place[0] + 30.0, place[1] + 20.0], size));
    qa.check("held over it, the window moves", moves, (held, now, place));
    nap(200);
    qa.check(
        "and the program hears nothing of that",
        qa.text(w, t) == heard,
        qa.last_lines(w, t),
    );
    qa.keys(&[('c', "\u{3}")], Held::Control);
    qa.line("printf '\\e[?1002;1006l'");
    let over = qa.until(COMES, move |app| !asks(app));
    qa.check("after it the mouse is Draken's again", over, ());
    qa.types("and the shell is back", w, t, "after");
}

fn menu(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    let before = qa.outline(w);
    let size = before.1;
    qa.go(w, [size[0] * 0.4, size[1] * 0.4]);
    qa.button(w, Kind::RightMouseDown, NONE);
    qa.button(w, Kind::RightMouseUp, NONE);
    let sheets = move |app: &mut App| app.windows.desk(w).unwrap().sheets().len();
    let opens = qa.until(COMES, move |app| sheets(app) == 1);
    qa.check("a right click opens the menu", opens, ());
    let held = qa.hold(w, [size[0] * 0.15, size[1] - 60.0]);
    qa.drag(w, [40.0, 40.0], NONE);
    qa.up(w, NONE);
    let now = qa.outline(w);
    qa.check(
        "a hold beside the menu moves no window",
        !held && near(now, before),
        (held, now),
    );
    let gone = qa.until(COMES, move |app| sheets(app) == 0);
    qa.check("and the menu is gone after it", gone, ());
}

fn much_output(qa: &mut Qa) {
    let w = 3;
    qa.bring(w);
    let top = qa.top(w);
    println!("expect flood w{w}t{top}");
    qa.line("seq 1 400000; echo q$((40+2))flood");
    let (mut presses, mut right, mut seen) = (Vec::new(), true, Vec::new());
    for by in [[60.0, 40.0], [-60.0, -40.0], [60.0, 40.0], [-60.0, -40.0]] {
        let (place, size) = qa.outline(w);
        qa.go(w, [size[0] - ON_EDGE, size[1] - IN_CORNER]);
        presses.push(qa.button(w, Kind::LeftMouseDown, NONE));
        let held = qa.held(w);
        qa.drag(w, by, NONE);
        qa.up(w, NONE);
        let now = qa.outline(w);
        right &= held && near(now, (place, [size[0] + by[0], size[1] + by[1]]));
        seen.push((held, now));
    }
    qa.check(
        "a window is resized while 400000 lines come out",
        right,
        seen,
    );
    let slowest = presses.iter().max().copied().unwrap();
    println!(
        "note  the slowest press of the mouse meanwhile was heard after {} ms, of {presses:.0?}",
        slowest.as_millis()
    );
    qa.check(
        "a press of the mouse is heard at once meanwhile",
        slowest < HEARD_WITHIN,
        slowest,
    );
    let all = qa.until(60.0, move |app| {
        text(app, w, top).iter().any(|line| line == "q42flood")
    });
    qa.check("all of the output arrives", all, qa.last_lines(w, top));
}

fn stack(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    // The numbers are those of the list of all windows, so the two new ones have high ones, and no key has their
    // number: Cmd-1 brings the first, and the drum the others.
    let mut all = vec![qa.top(w)];
    for count in 2..=3 {
        qa.command('t');
        let opens = qa.ready(w, count) && !all.contains(&qa.top(w));
        let t = qa.top(w);
        all.push(t);
        qa.check(
            format!("window {w}: Cmd-T stacks terminal {count}"),
            opens,
            t,
        );
        qa.types(
            &format!("window {w}, terminal {count}: a typed command runs"),
            w,
            t,
            &format!("w{w}t{t}e"),
        );
    }
    for (count, t) in all.clone().into_iter().enumerate() {
        if count == 0 {
            qa.command((b'0' + t) as char);
        } else {
            clusters::next_terminal(qa, w);
        }
        let comes = qa.until(COMES, move |app| {
            app.windows.desk(w).unwrap().current() == Some(t)
        });
        qa.check(
            format!("terminal {t} comes to the front of window {w}"),
            comes,
            qa.top(w),
        );
        qa.types(
            &format!("typing goes to terminal {t}"),
            w,
            t,
            &format!("k{t}"),
        );
    }
    qa.command('w');
    let asks = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().question().is_some()
    });
    qa.check("Cmd-W asks whether the text is saved", asks, ());
    qa.keys(&[('n', "n")], NONE);
    let closes = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().numbers().len() == 2
    });
    let left = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers());
    qa.check(
        "n closes that terminal alone",
        closes && !left.contains(&all[2]),
        left,
    );
}

fn save(qa: &mut Qa) {
    let (w, flooded) = (2, 3);
    qa.bring(w);
    let t = qa.top(w);
    qa.line("cd 'two words'");
    let stands = qa.until(COMES, move |app| {
        let folder = &app.windows.desk(w).unwrap().terminal(t).unwrap().folder;
        folder
            .as_ref()
            .is_some_and(|folder| folder.ends_with("two words"))
    });
    qa.check("Draken knows the folder of the shell", stands, ());
    let first = qa.save(w, None);
    qa.check("Cmd-S saves the text", first.is_some(), qa.notice(w));
    let second = qa.save(w, first);
    qa.check(
        "Cmd-S again saves it into a second file",
        second.is_some(),
        qa.notice(w),
    );
    qa.bring(flooded);
    let saved = qa.save(flooded, None);
    qa.check(
        "Cmd-S saves the 400000 lines",
        saved.is_some(),
        qa.notice(flooded),
    );
}

fn other_screen(qa: &mut Qa) {
    let w = 4;
    let screens = qa.ask(move |app, _| {
        let all = app.shown[&w].window.available_monitors();
        all.map(|one| {
            let (scale, size) = (one.scale_factor(), one.size());
            let place: LogicalPosition<f64> = one.position().to_logical(scale);
            let size: LogicalSize<f64> = size.to_logical(scale);
            ([place.x, place.y], [size.width, size.height])
        })
        .collect::<Vec<Outline>>()
    });
    qa.bring(w);
    let home = qa.outline(w);
    let (place, size) = home;
    let lies = |(from, wide): &&Outline| {
        (0..2).all(|i| place[i] >= from[i] && place[i] < from[i] + wide[i])
    };
    let here = screens.iter().find(lies).copied();
    let Some((other, _)) = screens.iter().find(|one| Some(**one) != here) else {
        return println!("skip  a window carried to a second screen: only one is connected");
    };
    let by = [other[0] + 60.0 - place[0], other[1] + 60.0 - place[1]];
    let held = qa.hold(w, [size[0] * 0.55, size[1] * 0.6]);
    qa.drag(w, by, NONE);
    qa.up(w, NONE);
    nap(400);
    let now = qa.outline(w);
    let there = held && near(now, ([place[0] + by[0], place[1] + by[1]], size));
    qa.check(
        "a window is carried to the second screen",
        there,
        (held, now, by),
    );
    let top = qa.top(w);
    qa.types("and works there", w, top, "there");
    qa.knows_size("and knows its size there", w);
    let held = qa.hold(w, [size[0] * 0.55, size[1] * 0.6]);
    qa.drag(w, [-by[0], -by[1]], NONE);
    qa.up(w, NONE);
    nap(400);
    let now = qa.outline(w);
    qa.check("and is carried back", held && near(now, home), (held, now));
}

fn keyboard_untouched(qa: &mut Qa, when: &str) {
    let took = TOOK_KEYBOARD.load(Ordering::SeqCst);
    let name = format!("Draken does not take the keyboard, {when}");
    qa.check(
        name,
        !took,
        "it became the active app: was a window clicked?",
    );
}

/// The Mac lets only an ordinary app fill the screen, so the copy is one for that time and has the keyboard. It is given
/// back as soon as that is over.
fn full_screen(qa: &mut Qa) {
    let w = 5;
    keyboard_untouched(qa, "until it fills the screen");
    qa.ask(|_, _| listen_for_the_end());
    qa.bring(w);
    let before = qa.outline(w);
    qa.ask(move |app, _| {
        this_app().setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.shown[&w].window.focus_window();
    });
    nap(800); // until the keyboard is there
    // The Mac is asked: winit says so as soon as it was ordered, also when nothing comes of it.
    let fills = move |app: &mut App| {
        let mask = of_mac(&app.shown[&w].window).styleMask();
        mask.contains(NSWindowStyleMask::FullScreen)
    };
    qa.command('\r');
    let goes = qa.until(COMES, fills);
    nap(1500); // the Mac slides it in
    let (_, size) = qa.outline(w);
    let screen = qa.ask(|_, _| main_screen());
    let whole = size[0] >= screen[0] - 1.0 && size[1] >= screen[1] - 40.0; // a notch may stay free
    qa.check(
        "Cmd-Return fills the screen",
        goes && whole,
        (goes, size, screen),
    );
    let held = qa.hold(w, [400.0, 400.0]);
    qa.up(w, NONE);
    qa.check(
        "a window that fills the screen cannot be grabbed",
        !held,
        held,
    );
    let held = qa.takes(w, [ON_EDGE, 400.0]);
    qa.up(w, NONE);
    let edge = qa.ask(move |app, _| app.windows.desk(w).unwrap().layout().edge);
    qa.check("and it has no edge", !held && edge == 0.0, (held, edge));
    let top = qa.top(w);
    qa.types("it takes typing", w, top, "full");
    qa.command('\r');
    let back = qa.until(COMES, move |app| !fills(app));
    let done = Instant::now();
    let left = qa.until(COMES, |_| LEFT_FULL_SCREEN.load(Ordering::SeqCst) > 0);
    println!(
        "note  the Mac was done with leaving the full screen after {} ms more: {left}",
        done.elapsed().as_millis()
    );
    nap(1500);
    let now = qa.outline(w);
    qa.check(
        "Cmd-Return again puts it back where it was",
        back && near(now, before),
        now,
    );
    // The press does it, and the Mac's own buttons are there as soon as the screen is filled: a release at this point
    // goes to them and Draken does not hear it. So it is sent, and not waited for.
    let spot = qa.light(w, Light::Fill);
    qa.down(w, spot, NONE);
    qa.mouse(w, Kind::LeftMouseUp, NONE);
    let goes = qa.until(COMES, fills);
    nap(1500);
    let seen = qa.ask(move |app, _| {
        let window = of_mac(&app.shown[&w].window);
        let button = window.standardWindowButton(NSWindowButton(2)).unwrap();
        (
            button.isEnabled(),
            window.isKeyWindow(),
            this_app().isActive(),
            app.shown[&w].window.fullscreen().is_some(),
            outline(app, w),
        )
    });
    qa.check(
        "a click on the green button fills the screen too",
        goes,
        seen,
    );
    qa.command('\r');
    let back = qa.until(COMES, move |app| !fills(app));
    nap(1500);
    let now = qa.outline(w);
    qa.check("and it goes back", back && near(now, before), now);
    qa.ask(|_, _| {
        this_app().setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        this_app().deactivate();
    });
    nap(500);
    TOOK_KEYBOARD.store(false, Ordering::SeqCst);
}

fn still_work(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        qa.bring(w);
        let all = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers());
        for t in all {
            qa.bring(w); // one click that went wrong stays one
            // A window also keeps terminals that are out of sight, with their splits: the drum brings the main one.
            let root = qa.ask(move |app, _| app.windows.desk(w).unwrap().root_of(t));
            let now = qa.root(w);
            if let Some(root) = root.filter(|root| *root != now) {
                // The drum may have brought the one before a moment ago: the wheel rests first. A turn inside the rest
                // opens no drum and begins the rest anew, and so none of these turns would open one.
                nap(clusters::RESTS);
                let rolled = qa.roll_to(w, now, root);
                let middle = qa.chosen(w);
                qa.release(w);
                let came = qa.until(COMES, move |app| {
                    app.windows.desk(w).unwrap().shows_root() == Some(root)
                });
                if !(rolled && came) {
                    // Said on its own, so that the check after it does not hide which step went wrong.
                    qa.check(
                        format!("window {w}: the drum brings terminal {root} at the end"),
                        false,
                        (rolled, middle, came, qa.top(w)),
                    );
                }
            }
            let row = qa.row(w);
            match row.iter().position(|one| *one == t) {
                // Not on a letter of another terminal that shows through: such a click goes to that one.
                Some(_) if row.len() > 1 => {
                    qa.click_on(w, t);
                    let top = qa.top(w);
                    if top != t {
                        qa.check(format!("window {w}: a click selects {t} at the end"), false, top);
                    }
                }
                Some(_) => {}
                None => {
                    // A virtual split: how it comes back is judged in the part for it, here only that it works.
                    println!("note  window {w}: {t} is virtual at the end, and is selected without the mouse");
                    qa.ask(move |app, _| app.windows.desk_mut(w).unwrap().select(t));
                }
            }
            qa.types(
                &format!("window {w}, terminal {t}: it still works at the end"),
                w,
                t,
                &format!("z{w}x{t}"),
            );
        }
    }
}

fn end(qa: &mut Qa) {
    println!("expect terminals {}", qa.terminals());
    keyboard_untouched(qa, "until the end");
    qa.command('q');
    let asks = qa.until(COMES, |app| {
        let mut all = app.windows.order().into_iter();
        all.any(|w| {
            app.windows
                .desk(w)
                .is_some_and(|desk| desk.question().is_some())
        })
    });
    qa.check(
        "Cmd-Q asks whether the text of all terminals is saved",
        asks,
        (),
    );
    qa.press_last('y');
    sleep(Duration::from_secs(90));
    println!("FAIL  Draken ends after Cmd-Q and y | it still runs after 90 s");
    std::process::exit(3);
}

// ---- the end of the full screen, appended with issue 11

/// How often the Mac was done with taking a window out of the full screen. Until then it takes no click on the green
/// button.
static LEFT_FULL_SCREEN: AtomicUsize = AtomicUsize::new(0);

define_class!(
    #[unsafe(super(NSObject))]
    struct Listener;

    impl Listener {
        #[unsafe(method(left:))]
        fn left(&self, _: &AnyObject) {
            LEFT_FULL_SCREEN.fetch_add(1, Ordering::SeqCst);
        }
    }
);

fn listen_for_the_end() {
    unsafe {
        let listener: Retained<Listener> = msg_send![Listener::class(), new];
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        let name = NSString::from_str("NSWindowDidExitFullScreenNotification");
        let of: Option<&AnyObject> = None;
        let _: () = msg_send![&*center, addObserver: &*listener, selector: sel!(left:), name: &*name, object: of];
        std::mem::forget(listener); // it listens until the end
    }
}

// ---- files that are dropped, appended with issue 11

define_class!(
    /// What the Mac gives a window while files are dragged over it: here with a pasteboard of the script's own.
    #[unsafe(super(NSObject))]
    #[ivars = Retained<AnyObject>]
    struct Carried;

    impl Carried {
        #[unsafe(method_id(draggingPasteboard))]
        fn dragging_pasteboard(&self) -> Retained<AnyObject> {
            self.ivars().clone()
        }
    }
);

/// Puts files on a pasteboard as the Finder does, and tells a window of the drop with the calls the Mac makes. Answers
/// whether the window took it.
fn drop_files(window: &NSWindow, paths: &[String]) -> bool {
    let urls: Vec<Retained<AnyObject>> = paths
        .iter()
        .map(|path| unsafe {
            msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(path)]
        })
        .collect();
    let urls = NSArray::from_retained_slice(&urls);
    unsafe {
        let board: Retained<AnyObject> = msg_send![class!(NSPasteboard), pasteboardWithUniqueName];
        let _count: isize = msg_send![&*board, clearContents];
        let written: bool = msg_send![&*board, writeObjects: &*urls];
        let carried = Carried::alloc().set_ivars(board.clone());
        let carried: Retained<Carried> = msg_send![super(carried), init];
        let taker: Retained<AnyObject> = msg_send![window, delegate];
        let enters: bool = msg_send![&*taker, draggingEntered: &*carried];
        let ready: bool = msg_send![&*taker, prepareForDragOperation: &*carried];
        let drops: bool = msg_send![&*taker, performDragOperation: &*carried];
        let _: () = msg_send![&*taker, concludeDragOperation: &*carried];
        let _: () = msg_send![&*board, releaseGlobally];
        written && enters && ready && drops
    }
}

/// Makes a file in the home folder of the run and answers its path.
fn made(name: &str, holds: &str) -> String {
    let path = std::path::Path::new(&std::env::var("HOME").unwrap())
        .join("dropped")
        .join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("{holds}\n")).unwrap();
    path.to_str().unwrap().to_owned()
}

/// The text of a terminal without spaces and ends of rows, so that it does not matter where a long line wraps.
fn squeezed(app: &App, w: usize, t: u8) -> String {
    text(app, w, t).concat().replace(' ', "")
}

fn has_line(app: &App, w: usize, t: u8, want: &str) -> bool {
    text(app, w, t).iter().any(|line| line == want)
}

fn sheets(app: &App, w: usize) -> usize {
    app.windows.desk(w).unwrap().sheets().len()
}

fn asks(app: &App, w: usize) -> bool {
    app.windows.desk(w).unwrap().question().is_some()
}

impl Qa {
    /// Drops files on the selected split.
    fn drops(&mut self, w: usize, paths: &[String]) -> bool {
        let top = self.top(w);
        let split = self.row(w).iter().position(|one| *one == top).unwrap();
        self.drops_on(w, split, paths)
    }

    /// Drops files on the middle of a split. No event tells the window of the mouse before, as in a real drop.
    fn drops_on(&mut self, w: usize, split: usize, paths: &[String]) -> bool {
        self.drops_at(w, self.middle_of(w, split), paths)
    }

    /// The same at a place of the window, in points.
    fn drops_at(&mut self, w: usize, place: Point, paths: &[String]) -> bool {
        let paths = paths.to_vec();
        self.go(w, place);
        let at = self.at;
        self.ask(move |app, _| {
            *MOUSE.lock().unwrap() = Some(at);
            drop_files(&of_mac(&app.shown[&w].window), &paths)
        })
    }

    /// Types without Return.
    fn begins(&self, line: &str) {
        let letters: Vec<String> = line.chars().map(String::from).collect();
        let keys: Vec<(char, &str)> = letters
            .iter()
            .map(|one| (one.chars().next().unwrap(), one.as_str()))
            .collect();
        self.keys(&keys, NONE);
    }

    /// Waits until this stands in a terminal, wrapped or not.
    fn stands(&self, w: usize, t: u8, what: &str) -> bool {
        let what: &'static str = what.to_owned().leak();
        self.until(COMES, move |app| squeezed(app, w, t).contains(what))
    }

    fn comes_out(&self, w: usize, t: u8, line: &str) -> bool {
        let line: &'static str = line.to_owned().leak();
        self.until(COMES, move |app| has_line(app, w, t, line))
    }

    /// Empties the line that is typed at the prompt.
    fn wipes(&self) {
        self.keys(&[('u', "\u{15}")], Held::Control);
        nap(100);
    }

    fn says(&self, w: usize, what: &'static str) -> bool {
        self.until(2.0, move |app| {
            let said = app.windows.desk(w).unwrap().notice();
            said.is_some_and(|said| said.contains(what))
        })
    }
}

fn dropping(qa: &mut Qa) {
    drop_everywhere(qa);
    drop_names(qa);
    drop_several(qa);
    drop_program(qa);
    drop_covered(qa);
    drop_ended(qa);
    drop_behind(qa);
    drop_split(qa);
    drop_refused(qa);
}

fn drop_everywhere(qa: &mut Qa) {
    for w in 1..=WINDOWS {
        qa.bring(w);
        let row = qa.row(w);
        let t = row[row.len() / 2];
        if row.len() > 1 {
            qa.click_split(w, row.len() / 2);
        }
        let (path, holds) = (
            made(&format!("w{w}.txt"), &format!("q7w{w}")),
            format!("q7w{w}"),
        );
        qa.begins("cat ");
        let taken = qa.drops(w, &[path]);
        let stands = qa.stands(w, t, &format!("/dropped/w{w}.txt"));
        nap(200);
        let want: &'static str = holds.leak();
        let early = qa.ask(move |app, _| has_line(app, w, t, want));
        qa.check(
            format!("window {w}: a dropped file stands at the prompt and nothing runs"),
            taken && stands && !early,
            (taken, stands, early, qa.last_lines(w, t)),
        );
        qa.keys(&[('\r', "\r")], NONE);
        let comes = qa.comes_out(w, t, want);
        let elsewhere = qa.ask(move |app, _| {
            let mut all = Vec::new();
            for n in app.windows.order() {
                for u in app.windows.desk(n).unwrap().numbers() {
                    if (n, u) != (w, t) && has_line(app, n, u, want) {
                        all.push((n, u));
                    }
                }
            }
            all
        });
        qa.check(
            format!("window {w}: after Return the shell reads that file, there and nowhere else"),
            comes && elsewhere.is_empty(),
            (comes, elsewhere, qa.last_lines(w, t)),
        );
    }
}

fn drop_names(qa: &mut Qa) {
    let w = 2;
    qa.bring(w);
    let t = qa.top(w);
    let inside = made("a folder/inside.txt", "q7inside");
    let folder = inside.strip_suffix("/inside.txt").unwrap().to_owned();
    for (what, order, path, comes) in [
        (
            "a name with every sign a shell knows",
            "cat ",
            made(
                r#"it's "it" $HOME (1) [2]{3} & ; * ? ! # ~ ^ = % \ <a>|`b`.txt"#,
                "q7signs",
            ),
            "q7signs",
        ),
        (
            "a name with an umlaut taken apart and a Chinese letter",
            "cat ",
            made("Gru\u{308}\u{df}e \u{732b}.txt", "q7letters"),
            "q7letters",
        ),
        ("a folder", "ls ", folder, "inside.txt"),
    ] {
        qa.begins(order);
        let taken = qa.drops(w, &[path]);
        let stands = qa.stands(w, t, "/dropped/");
        nap(300);
        qa.keys(&[('\r', "\r")], NONE);
        let right = qa.comes_out(w, t, comes);
        qa.check(
            format!("dropped, the shell finds {what}"),
            taken && stands && right,
            (taken, stands, right, qa.last_lines(w, t)),
        );
    }
}

fn drop_several(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    let t = qa.top(w);
    let four = [
        made("one.txt", "q7one"),
        made("bro\nken.txt", "q7broken"),
        made("two.txt", "q7two"),
        made("three.txt", "q7three"),
    ];
    qa.begins("cat ");
    let taken = qa.drops(w, &four);
    let said = qa.says(w, "line break");
    qa.check(
        "of four files the one with a line break in its name is refused, and the window says so",
        taken && said,
        (taken, qa.notice(w)),
    );
    qa.stands(w, t, "/dropped/three.txt");
    nap(200);
    qa.keys(&[('\r', "\r")], NONE);
    qa.comes_out(w, t, "q7three");
    let lines = qa.text(w, t);
    let came: Vec<&str> = lines
        .iter()
        .map(String::as_str)
        .filter(|line| ["q7one", "q7two", "q7three", "q7broken"].contains(line))
        .collect();
    qa.check(
        "the other three come in their order",
        came == ["q7one", "q7two", "q7three"],
        &came,
    );
    let sixty: Vec<String> = (1..=60)
        .map(|i| made(&format!("many {i}.txt"), "q7many"))
        .collect();
    qa.begins("n=(");
    let taken = qa.drops(w, &sixty);
    qa.stands(w, t, r"/dropped/many\60.txt");
    nap(500);
    qa.line(")");
    qa.line("echo q$((3+4))n-${#n}-${${n[1]}:t}-${${n[60]}:t}-");
    let all = qa.comes_out(w, t, "q7n-60-many 1.txt-many 60.txt-");
    qa.check(
        "sixty files at once all arrive, in order",
        taken && all,
        (taken, qa.last_lines(w, t)),
    );
}

fn drop_program(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    let t = qa.top(w);
    let wraps = move |app: &mut App| {
        let desk = app.windows.desk(w).unwrap();
        desk.terminal(t).unwrap().modes().wrapped_paste
    };
    let prompt = qa.until(COMES, wraps);
    qa.line("cat");
    let plain = qa.until(COMES, move |app| !wraps(app));
    let taken = qa.drops(w, &[made("plain.txt", "q7plain")]);
    qa.stands(w, t, "/dropped/plain.txt");
    qa.keys(&[('\r', "\r")], NONE);
    let twice = qa.until(COMES, move |app| {
        squeezed(app, w, t).matches("/dropped/plain.txt").count() == 2
    });
    let marks = qa.ask(move |app, _| squeezed(app, w, t).contains("200~"));
    qa.check(
        "a program that asks for no marks gets the bare path",
        prompt && plain && taken && twice && !marks,
        (prompt, plain, taken, twice, marks, qa.last_lines(w, t)),
    );
    qa.keys(&[('c', "\u{3}")], Held::Control);
    qa.until(COMES, wraps);
    qa.types("and the shell is back after it", w, t, "dropcat");
}

fn drop_covered(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    let t = qa.top(w);
    let size = qa.outline(w).1;
    qa.go(w, [size[0] * 0.4, size[1] * 0.4]);
    qa.button(w, Kind::RightMouseDown, NONE);
    qa.button(w, Kind::RightMouseUp, NONE);
    let opens = qa.until(COMES, move |app| sheets(app, w) == 1);
    qa.drops(w, &[made("menu.txt", "q7menu")]);
    let gone = qa.until(COMES, move |app| sheets(app, w) == 0);
    let stands = qa.stands(w, t, "/dropped/menu.txt");
    qa.check(
        "dropped with the menu open, it closes and the path is pasted",
        opens && gone && stands,
        (opens, gone, stands),
    );
    qa.wipes();
    qa.command(',');
    let opens = qa.until(COMES, move |app| sheets(app, w) == 1);
    qa.drops(w, &[made("settings.txt", "q7settings")]);
    let said = qa.says(w, "settings are open");
    nap(200);
    let (stays, pasted) = qa.ask(move |app, _| {
        let pasted = squeezed(app, w, t).contains("/dropped/settings");
        (sheets(app, w) == 1, pasted)
    });
    qa.check(
        "with the settings open nothing is pasted, it says why, and they stay",
        opens && said && stays && !pasted,
        (opens, said, stays, pasted, qa.notice(w)),
    );
    qa.command(',');
    qa.until(COMES, move |app| sheets(app, w) == 0);
    qa.command('w');
    let opens = qa.until(COMES, move |app| asks(app, w));
    qa.drops(w, &[made("question.txt", "q7question")]);
    let said = qa.says(w, "question is open");
    nap(200);
    let (stays, pasted) = qa.ask(move |app, _| {
        let pasted = squeezed(app, w, t).contains("/dropped/question");
        (asks(app, w), pasted)
    });
    qa.check(
        "with a question open nothing is pasted, it says why, and the question stays",
        opens && said && stays && !pasted,
        (opens, said, stays, pasted, qa.notice(w)),
    );
    qa.keys(&[('\u{1b}', "\u{1b}")], NONE);
    qa.until(COMES, move |app| !asks(app, w));
    qa.types("and typing goes on after it", w, t, "dropcovered");
}

fn drop_ended(qa: &mut Qa) {
    let w = 1;
    qa.bring(w);
    let before = qa.ask(move |app, _| app.windows.desk(w).unwrap().numbers().len());
    qa.command('t');
    qa.ready(w, before + 1);
    let t = qa.top(w);
    let ended = move |app: &mut App| {
        let desk = app.windows.desk(w).unwrap();
        desk.terminal(t)
            .is_some_and(|one| matches!(one.life, Life::Ended { .. }))
    };
    qa.line("exit 3");
    let ends = qa.until(COMES, ended);
    qa.drops(w, &[made("ended.txt", "q7ended")]);
    let said = qa.says(w, "has ended");
    qa.check(
        "dropped where the shell has ended, the window says so",
        ends && said,
        (ends, qa.notice(w)),
    );
    qa.keys(&[('\r', "\r")], NONE);
    let again = qa.until(COMES, move |app| !ended(app)) && qa.ready(w, before + 1);
    let pasted = qa.ask(move |app, _| squeezed(app, w, t).contains("/dropped/ended"));
    qa.check(
        "Return starts a new shell there, and the path is not in it",
        again && !pasted,
        (again, pasted),
    );
    qa.types("and that shell works", w, t, "dropended");
    qa.command('w');
    qa.until(COMES, move |app| asks(app, w));
    qa.keys(&[('n', "n")], NONE);
    let closes = qa.until(COMES, move |app| {
        app.windows.desk(w).unwrap().numbers().len() == before
    });
    qa.check("n closes it again", closes, ());
}

fn drop_behind(qa: &mut Qa) {
    let (over, w) = (5, 4);
    qa.bring(w);
    let t = qa.top(w);
    qa.bring(over);
    // The topmost window with terminals. The window over the screen of a drum stays as a dot when the drum is closed,
    // and lies over all: it is none of them.
    let on_top = |app: &App| -> isize {
        let all: Retained<AnyObject> = unsafe { msg_send![&*this_app(), orderedWindows] };
        let count: usize = unsafe { msg_send![&*all, count] };
        let number = |index: usize| {
            let one: Retained<NSWindow> = unsafe { msg_send![&*all, objectAtIndex: index] };
            let mut shown = app.shown.iter();
            shown
                .find(|(_, shown)| of_mac(&shown.window).windowNumber() == one.windowNumber())
                .map(|(number, _)| *number as isize)
        };
        (0..count).find_map(number).unwrap_or(0)
    };
    // The keyboard is not at the copy, so the Mac does not say that this one lies behind: the script does.
    let first = qa.ask(move |app, _| {
        app.windows.seen(w, Seen::Behind, Instant::now());
        on_top(app)
    });
    qa.drops(w, &[made("behind.txt", "q7behind")]);
    let comes = qa.until(COMES, move |app| on_top(app) == w as isize);
    let stands = qa.stands(w, t, "/dropped/behind.txt");
    qa.check(
        "dropped on a window behind another, it comes on top and has the path",
        first == over as isize && comes && stands,
        (first, comes, stands),
    );
    qa.bring(w);
    qa.wipes();
    qa.types("and typing goes to it", w, t, "dropbehind");
}

/// The split under the mouse gets the file, also when another one is selected.
fn drop_split(qa: &mut Qa) {
    for w in [2, 3, WINDOWS] {
        qa.bring(w);
        let row = qa.row(w);
        let (first, last) = (row[0], row[row.len() - 1]);
        qa.click_split(w, 0);
        let was = qa.top(w);
        let taken = qa.drops_on(w, row.len() - 1, &[made("under.txt", "q7under")]);
        let stands = qa.stands(w, last, "/dropped/under.txt");
        let (now, other) = (
            qa.top(w),
            qa.ask(move |app, _| squeezed(app, w, first).contains("/dropped/under.txt")),
        );
        qa.check(
            format!("window {w}: the split under the mouse gets the file and is selected"),
            taken && was == first && now == last && stands && !other,
            (taken, was, now, stands, other),
        );
        qa.wipes();
        qa.types(
            &format!("window {w}: typing goes on in that split"),
            w,
            last,
            &format!("under{w}"),
        );
    }
}

fn drop_refused(qa: &mut Qa) {
    let w = 2;
    qa.bring(w);
    let t = qa.top(w);
    let three = [
        made("bad\none.txt", "q7bad"),
        made("good.txt", "q7good"),
        made("bad\ntwo.txt", "q7bad"),
    ];
    qa.drops(w, &three);
    let said = qa.says(w, "2 files are not pasted");
    let stands = qa.stands(w, t, "/dropped/good.txt");
    qa.check(
        "of three files two are refused, and one message says so",
        said && stands,
        (stands, qa.notice(w)),
    );
    qa.wipes();
}

/// An app of the Mac, carried between the two threads and only used on that of the windows.
struct SendBack(Retained<AnyObject>);
unsafe impl Send for SendBack {}

/// Another app has the keyboard, as while something is dragged out of the Finder. Only with --full-screen, because the
/// copy takes the keyboard for a moment.
fn drop_keyboard(qa: &mut Qa) {
    let w = 6;
    qa.bring(w);
    let t = qa.top(w);
    let has =
        move |app: &mut App| this_app().isActive() && of_mac(&app.shown[&w].window).isKeyWindow();
    let sees = move |app: &mut App| {
        let shown = &app.shown[&w];
        let key = of_mac(&shown.window).isKeyWindow();
        (this_app().isActive(), key, shown.focused)
    };
    // The app that has the keyboard now gets it back, as the Finder has it while a file is dragged out of it.
    let other = qa.ask(|_, _| unsafe {
        let space: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let front: Retained<AnyObject> = msg_send![&*space, frontmostApplication];
        SendBack(front)
    });
    qa.ask(move |app, _| {
        this_app().setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.shown[&w].window.focus_window();
    });
    let had = qa.until(COMES, has);
    qa.ask(move |_, _| unsafe {
        let other = other;
        let _: () = msg_send![&*this_app(), yieldActivationToApplication: &*other.0];
        let _given: bool = msg_send![&*other.0, activateWithOptions: 0usize];
    });
    let away = qa.until(COMES, move |app| {
        let (active, _, focused) = sees(app);
        !active && !focused
    });
    let before = qa.ask(move |app, _| sees(app));
    FOCUSES.store(true, Ordering::SeqCst);
    qa.drops(w, &[made("keyboard.txt", "q7keyboard")]);
    let back = qa.until(3.0, has);
    let after = qa.ask(move |app, _| sees(app));
    let stands = qa.stands(w, t, "/dropped/keyboard.txt");
    qa.check(
        "dropped while another app has the keyboard, Draken has it after that",
        had && away && back && stands,
        (had, away, before, back, after, stands),
    );
    FOCUSES.store(false, Ordering::SeqCst);
    qa.ask(|_, _| {
        this_app().setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        this_app().deactivate();
    });
    nap(500);
    TOOK_KEYBOARD.store(false, Ordering::SeqCst);
    qa.bring(w);
    qa.wipes();
}

// ---- the hands and the eyes

struct Qa {
    proxy: EventLoopProxy<News>,
    /// Where the mouse is on the screen.
    at: Point,
}

impl Qa {
    /// Does something on the thread of the windows and waits for what it answers.
    fn ask<T: Send + 'static>(
        &self,
        what: impl FnOnce(&mut App, &ActiveEventLoop) -> T + Send + 'static,
    ) -> T {
        let (answer, answered) = sync_channel(1);
        let work: Work = Box::new(move |app, events| {
            if this_app().isActive() {
                TOOK_KEYBOARD.store(true, Ordering::SeqCst);
            }
            answer.send(what(app, events)).unwrap();
        });
        assert!(
            self.proxy.send_event(News::Script(work)).is_ok(),
            "Draken is gone"
        );
        answered
            .recv_timeout(Duration::from_secs(20))
            .expect("Draken does not answer")
    }

    fn until(&self, secs: f64, is: impl Fn(&mut App) -> bool + Copy + Send + 'static) -> bool {
        let end = Instant::now() + Duration::from_secs_f64(secs);
        while !self.ask(move |app, _| is(app)) {
            if Instant::now() > end {
                return false;
            }
            nap(10);
        }
        true
    }

    /// Something without which nothing after it makes sense.
    fn wait(&self, what: &str, is: impl Fn(&mut App) -> bool + Copy + Send + 'static) {
        assert!(self.until(COMES, is), "{what} does not come");
    }

    /// A check of before that tries what Draken no longer does, on purpose: it is left out, and counted apart from
    /// passed and failed. What ended it stands after its name.
    fn ended(&self, name: &str, by: &str) {
        println!("ended {name} | {by}");
    }

    fn check(&mut self, name: impl Into<String>, right: bool, seen: impl Debug) {
        let name = name.into();
        if right {
            println!("ok    {name}");
        } else {
            println!("FAIL  {name} | {seen:?}");
        }
    }

    fn front(&self) -> usize {
        self.ask(|app, _| app.windows.order()[0])
    }

    fn top(&self, w: usize) -> u8 {
        self.ask(move |app, _| app.windows.desk(w).unwrap().current().unwrap())
    }

    /// The terminals that are seen in the cluster in front, row by row from the left.
    fn row(&self, w: usize) -> Vec<u8> {
        self.ask(move |app, _| row(app, w))
    }

    fn terminals(&self) -> usize {
        self.ask(|app, _| {
            app.windows
                .order()
                .iter()
                .map(|w| app.windows.desk(*w).unwrap().numbers().len())
                .sum()
        })
    }

    fn outline(&self, w: usize) -> Outline {
        self.ask(move |app, _| outline(app, w))
    }

    fn held(&self, w: usize) -> bool {
        self.ask(move |app, _| app.shown[&w].hand.is_some())
    }

    fn text(&self, w: usize, t: u8) -> Vec<String> {
        self.ask(move |app, _| text(app, w, t))
    }

    fn last_lines(&self, w: usize, t: u8) -> Vec<String> {
        let mut lines = self.text(w, t);
        lines.retain(|line| !line.is_empty());
        lines.split_off(lines.len().saturating_sub(6))
    }

    fn marked(&self, w: usize) -> Option<String> {
        self.ask(move |app, _| app.windows.desk_mut(w).unwrap().marked())
    }

    fn notice(&self, w: usize) -> Option<String> {
        self.ask(move |app, _| app.windows.desk(w).unwrap().notice().map(str::to_owned))
    }

    fn columns(&self, w: usize) -> Vec<usize> {
        self.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            row(app, w)
                .into_iter()
                .map(|t| desk.room(t).unwrap().columns)
                .collect()
        })
    }

    /// Which pointer the Mac shows.
    fn shows(&self) -> &'static str {
        self.ask(|_, _| {
            let now = NSCursor::currentCursor();
            if now == NSCursor::closedHandCursor() {
                "hand"
            } else if now == NSCursor::arrowCursor() {
                "arrow"
            } else if now == NSCursor::IBeamCursor() {
                "text"
            } else {
                "resize"
            }
        })
    }

    /// Whether a window stands with this many terminals, the shell of the selected one at its prompt.
    fn ready(&self, w: usize, count: usize) -> bool {
        self.until(COMES, move |app| {
            let Some(desk) = app.windows.desk(w) else {
                return false;
            };
            let Some(top) = desk.current() else {
                return false;
            };
            desk.settled()
                && desk.numbers().len() == count
                && desk
                    .terminal(top)
                    .is_some_and(|one| one.screen.cursor.is_some())
                && text(app, w, top).iter().any(|line| !line.is_empty())
        })
    }

    fn place(&self, w: usize, (place, size): Outline) {
        self.ask(move |app, _| {
            let window = &app.shown[&w].window;
            let _later = window.request_inner_size(LogicalSize::new(size[0], size[1]));
            window.set_outer_position(LogicalPosition::new(place[0], place[1]));
        });
        if !self.until(COMES, move |app| near(outline(app, w), (place, size))) {
            println!(
                "note  window {w} was to lie at {place:?} with {size:?} and is {:?}",
                self.outline(w)
            );
            panic!("window {w} cannot be placed");
        }
        nap(60);
    }

    fn bring(&self, w: usize) {
        if self.front() == w {
            return;
        }
        self.ask(move |app, _| raise(&app.shown[&w].window));
        // A window that was covered, as every window is behind one that fills the screen, is seen again a moment after
        // it is raised, when the Mac says so. Until then Draken cannot hold it for the one in front.
        self.until(COMES, move |app| !app.shown[&w].covered);
        self.ask(move |app, _| in_front(app, w));
        self.wait("a window that is brought to the front", move |app| {
            app.windows.order()[0] == w
        });
        nap(40);
    }

    /// The middle of a split, in the points of its window.
    fn middle_of(&self, w: usize, split: usize) -> Point {
        let (size, splits) = (self.outline(w).1, self.row(w).len());
        [
            size[0] * (split as f64 + 0.5) / splits as f64,
            size[1] * 0.75,
        ]
    }

    /// Clicks a split where no letter of a window behind shows: a click on such a letter means that window.
    fn click_split(&mut self, w: usize, split: usize) {
        let (middle, splits) = (self.middle_of(w, split), self.row(w).len());
        let (wide, high) = (self.outline(w).1[0] / splits as f64, self.outline(w).1[1]);
        let at = self.ask(move |app, _| {
            let (desk, now) = (app.windows.desk(w).unwrap(), Instant::now());
            let near = [
                0.0, 0.05, -0.05, 0.1, -0.1, 0.15, -0.15, 0.2, -0.2, 0.3, -0.3,
            ];
            let across = near.iter().map(|part| middle[0] + wide * part);
            let places = across.flat_map(|x| {
                near.iter()
                    .map(move |part| [x, middle[1] + high * part.min(0.2)])
            });
            // When letters show through at all of these, the rest of the split is looked through.
            let rest = (0..=16).flat_map(|i| {
                let x = middle[0] + wide * (f64::from(i) * 0.05 - 0.4);
                (0..=60).map(move |j| [x, high * (0.12 + f64::from(j) * 0.013)])
            });
            let mut free = places.chain(rest).filter(|place| {
                let pixel = place.map(|side| side as f32 * desk.layout().scale);
                !matches!(desk.shows(pixel, now), Showing::Behind)
                    || app.windows.behind(w, pixel, false, now).is_none()
            });
            free.next()
        });
        let Some(at) = at else {
            return self.check(
                format!("window {w}: split {} has a clear place", split + 1),
                false,
                "letters everywhere",
            );
        };
        self.click(w, at, NONE);
    }

    /// The middle of a row, this many letters from the left.
    fn cell(&self, w: usize, t: u8, column: f64, row: usize) -> Point {
        self.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            let (grid, scale) = (desk.room(t).unwrap().grid, desk.layout().scale);
            let across = grid.origin[0] + grid.cell[0] * column as f32;
            let down = grid.origin[1] + grid.cell[1] * (row as f32 + 0.5);
            [f64::from(across / scale), f64::from(down / scale)]
        })
    }

    // The mouse.

    fn go(&mut self, w: usize, at: Point) {
        let place = self.outline(w).0;
        self.at = [place[0] + at[0], place[1] + at[1]];
    }

    fn mouse(&self, w: usize, kind: Kind, held: Held) {
        let at = self.at;
        self.ask(move |app, _| {
            *MOUSE.lock().unwrap() = Some(at);
            let (window, (place, size)) = (of_mac(&app.shown[&w].window), outline(app, w));
            // The Mac counts from the bottom.
            let point = NSPoint::new(at[0] - place[0], size[1] - (at[1] - place[1]));
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, point, held, NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, BEARS, 1, 1.0,
            );
            this_app().postEvent_atStart(&event.unwrap(), false);
        });
    }

    /// Presses or lets go of a button, and answers how long it took until Draken heard it.
    fn button(&self, w: usize, kind: Kind, held: Held) -> Duration {
        let (before, began) = (HEARD.load(Ordering::SeqCst), Instant::now());
        self.mouse(w, kind, held);
        while HEARD.load(Ordering::SeqCst) == before {
            assert!(
                began.elapsed().as_secs() < 10,
                "a button of the mouse is not heard"
            );
            nap(1);
        }
        let took = began.elapsed();
        nap(10);
        took
    }

    fn down(&mut self, w: usize, at: Point, held: Held) {
        self.go(w, at);
        self.button(w, Kind::LeftMouseDown, held);
    }

    fn drag(&mut self, w: usize, by: Point, held: Held) {
        let (from, steps) = (self.at, 8);
        for step in 1..=steps {
            let part = f64::from(step) / f64::from(steps);
            self.at = [from[0] + by[0] * part, from[1] + by[1] * part];
            self.mouse(w, Kind::LeftMouseDragged, held);
            nap(17); // one frame
        }
    }

    fn up(&self, w: usize, held: Held) {
        self.button(w, Kind::LeftMouseUp, held);
        nap(50);
    }

    fn click(&mut self, w: usize, at: Point, held: Held) {
        self.down(w, at, held);
        self.up(w, held);
    }

    /// Presses. Answers whether the window is held at once.
    fn takes(&mut self, w: usize, at: Point) -> bool {
        self.down(w, at, NONE);
        self.held(w)
    }

    /// Presses and rests. Answers whether the window is held.
    fn hold(&mut self, w: usize, at: Point) -> bool {
        self.down(w, at, NONE);
        sleep(HOLD);
        self.held(w)
    }

    /// Clicks one of the three buttons in the bar of the main terminal.
    fn click_light(&mut self, w: usize, which: Light) {
        let spot = self.light(w, which);
        self.click(w, spot, NONE);
    }

    /// Where one of the three buttons in the bar of the main terminal is, in points of the window.
    fn light(&self, w: usize, which: Light) -> Point {
        self.ask(move |app, _| {
            let desk = app.windows.desk(w).unwrap();
            let layout = desk.layout();
            let root = desk.cluster().unwrap().root().unwrap();
            let bar = layout.head(desk.room(root).unwrap().place);
            let (middle, wide) = (bar[1] + bar[3] / 2.0, crate::lights::width(layout.scale));
            let is_it = |x: &f32| crate::lights::at(bar, layout.scale, [*x, middle]) == Some(which);
            let all: Vec<f32> = (0..wide as usize)
                .map(|x| bar[0] + x as f32)
                .filter(is_it)
                .collect();
            clusters::aimed(app, w, [all[all.len() / 2], middle])
        })
    }

    // The keys.

    /// Types keys into the front window: each key, and the text it makes.
    fn keys(&self, keys: &[(char, &str)], held: Held) {
        let (w, keys) = (self.front(), owned(keys));
        self.ask(move |app, _| press(app, w, &keys, held));
    }

    /// The key after which Draken ends and answers no more.
    fn press_last(&self, key: char) {
        let (w, keys) = (self.front(), owned(&[(key, &key.to_string())]));
        let work: Work = Box::new(move |app, _| press(app, w, &keys, NONE));
        assert!(
            self.proxy.send_event(News::Script(work)).is_ok(),
            "Draken is gone"
        );
    }

    fn command(&self, key: char) {
        self.keys(&[(key, &key.to_string())], CMD);
        nap(20);
    }

    fn line(&self, line: &str) {
        let letters: Vec<String> = line.chars().chain(['\r']).map(String::from).collect();
        let keys: Vec<(char, &str)> = letters
            .iter()
            .map(|one| (one.chars().next().unwrap(), one.as_str()))
            .collect();
        self.keys(&keys, NONE);
    }

    /// Types a command whose output does not stand in the command, and looks where it comes out.
    fn types(&mut self, name: &str, w: usize, t: u8, tag: &str) {
        self.line(&format!("echo q$((40+2)){tag}"));
        let want: &'static str = format!("q42{tag}").leak();
        let there = self.until(COMES, move |app| {
            text(app, w, t).iter().any(|line| line == want)
        });
        let elsewhere = self.ask(move |app, _| {
            let all = app.windows.order().into_iter();
            let all = all.flat_map(|n| {
                let all = app.windows.desk(n).unwrap().numbers();
                all.into_iter().map(move |u| (n, u))
            });
            all.filter(|(n, u)| {
                (*n, *u) != (w, t) && text(app, *n, *u).iter().any(|line| line == want)
            })
            .collect::<Vec<_>>()
        });
        let seen = (
            there,
            &elsewhere,
            if there { vec![] } else { self.last_lines(w, t) },
        );
        self.check(name, there && elsewhere.is_empty(), seen);
    }

    /// Asks the shell for its size and compares it with the room Draken gives it.
    fn knows_size(&mut self, name: &str, w: usize) {
        let t = self.top(w);
        self.line("echo size-$(stty size | tr ' ' x)-");
        let want = self.ask(move |app, _| {
            let room = app.windows.desk(w).unwrap().room(t).unwrap();
            format!("size-{}x{}-", room.rows, room.columns)
        });
        let wanted: &'static str = want.leak();
        let knows = self.until(COMES, move |app| text(app, w, t).concat().contains(wanted));
        self.check(name, knows, (wanted, self.last_lines(w, t)));
    }

    /// Presses Cmd-S and answers what Draken says once it is another place than before.
    fn save(&self, w: usize, before: Option<String>) -> Option<String> {
        self.command('s');
        let end = Instant::now() + Duration::from_secs(30);
        while Instant::now() < end {
            let said = self.notice(w).filter(|said| said.starts_with("Saved in"));
            if said.is_some() && said != before {
                return said;
            }
            nap(20);
        }
        None
    }
}

fn nap(ms: u64) {
    sleep(Duration::from_millis(ms));
}

fn near(one: Outline, other: Outline) -> bool {
    (0..2).all(|i| (one.0[i] - other.0[i]).abs() <= 1.0 && (one.1[i] - other.1[i]).abs() <= 1.0)
}

fn owned(keys: &[(char, &str)]) -> Vec<(char, String)> {
    keys.iter()
        .map(|(key, makes)| (*key, (*makes).to_owned()))
        .collect()
}

fn this_app() -> Retained<NSApplication> {
    NSApplication::sharedApplication(MainThreadMarker::new().unwrap())
}

fn main_screen() -> Point {
    let screens = NSScreen::screens(MainThreadMarker::new().unwrap());
    let size = screens.objectAtIndex(0).frame().size;
    [size.width, size.height]
}

fn real_mouse() -> (i64, i64) {
    let at = NSEvent::mouseLocation();
    (at.x as i64, at.y as i64)
}

fn mouse_from_top() -> Point {
    let at = NSEvent::mouseLocation();
    [at.x, main_screen()[1] - at.y]
}

fn outline(app: &App, w: usize) -> Outline {
    let shown = &app.shown[&w];
    let size: LogicalSize<f64> = shown
        .window
        .inner_size()
        .to_logical(shown.window.scale_factor());
    (shown.corner().unwrap(), [size.width, size.height])
}

fn row(app: &App, w: usize) -> Vec<u8> {
    let desk = app.windows.desk(w).unwrap();
    let cluster = desk.cluster().unwrap();
    let mut all: Vec<_> = cluster.places().iter().collect();
    all.sort_unstable_by_key(|place| (place.at.down, place.at.across));
    all.into_iter().filter_map(|place| place.number()).collect()
}

fn text(app: &App, w: usize, t: u8) -> Vec<String> {
    let Some(one) = app.windows.desk(w).and_then(|desk| desk.terminal(t)) else {
        return Vec::new();
    };
    let lines = one.screen.lines();
    lines
        .map(|line| {
            line.iter()
                .map(|cell| cell.char)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// Presses keys and lets go of them, as the Mac tells a window of it.
fn press(app: &App, w: usize, keys: &[(char, String)], held: Held) {
    let window = of_mac(&app.shown[&w].window);
    for (key, makes) in keys {
        let (code, shift) = key_code(*key);
        let held = if shift { held | Held::Shift } else { held };
        let (makes, bare) = (
            NSString::from_str(makes),
            NSString::from_str(&key.to_string()),
        );
        for kind in [Kind::KeyDown, Kind::KeyUp] {
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                kind, NSPoint::new(0.0, 0.0), held, NSProcessInfo::processInfo().systemUptime(), window.windowNumber(), None, &makes, &bare, false, code,
            );
            window.sendEvent(&event.unwrap());
        }
    }
}

/// The key of an American keyboard that makes this letter, and whether it needs Shift.
fn key_code(char: char) -> (u16, bool) {
    const ROWS: [(&str, &str, &[u16]); 4] = [
        (
            "qwertyuiop[]\\",
            "QWERTYUIOP{}|",
            &[12, 13, 14, 15, 17, 16, 32, 34, 31, 35, 33, 30, 42],
        ),
        (
            "asdfghjkl;'",
            "ASDFGHJKL:\"",
            &[0, 1, 2, 3, 5, 4, 38, 40, 37, 41, 39],
        ),
        (
            "zxcvbnm,./`",
            "ZXCVBNM<>?~",
            &[6, 7, 8, 9, 11, 45, 46, 43, 47, 44, 50],
        ),
        (
            "1234567890-= \r",
            "!@#$%^&*()_+\u{0}\u{0}",
            &[18, 19, 20, 21, 23, 22, 26, 28, 25, 29, 27, 24, 49, 36],
        ),
    ];
    if char == '\u{1b}' {
        return (53, false);
    }
    if char == '\u{7f}' {
        return (51, false);
    }
    if let Some((_, code)) = clusters::ARROWS.iter().find(|(arrow, _)| *arrow == char) {
        return (*code, false);
    }
    for (plain, shifted, codes) in ROWS {
        for (row, shift) in [(plain, false), (shifted, true)] {
            if let Some(i) = row.chars().position(|one| one == char) {
                return (codes[i], shift);
            }
        }
    }
    panic!("no key makes {char:?}")
}
