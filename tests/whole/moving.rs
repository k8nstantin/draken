//! Terminals with their splits that trade places between windows, are hidden, and come back as they were.

use std::time::Duration;

use draken::desk::Order;
use draken::frame::{Frame, Paint};
use draken::keys::{Key, Mods};
use draken::outside::Size;
use draken::pace::Seen;
use draken::turn::Shows;

use super::support::several::Several;
use super::support::table::{OTHER_SCREEN, PLACE, SCREEN};

pub const SECOND: Duration = Duration::from_secs(1); // constant: longer than the drum turns

/// Two windows with the terminals 1 and 2, the first one in front.
pub fn two() -> Several {
    let mut several = Several::new("");
    several.cmd('n');
    several.keys_go_to(1);
    several.settle();
    several
}

/// Turns the drum of all terminals by so many steps down and takes the one there.
fn take(several: &mut Several, steps: usize) {
    several.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    for _ in 1..steps {
        several.press(Key::Char('j'), "j", Mods::CMD);
    }
    let front = several.front();
    several.desk(front).let_go_of_cmd();
    several.settle();
}

/// The order of the drum of all terminals in the window in front, which closes again.
fn order(several: &mut Several) -> Vec<u8> {
    several.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    several.press(Key::Up, "", Mods::CMD);
    let front = several.front();
    let mut all = Vec::new();
    let chosen = |several: &mut Several| {
        let chosen = several.desk(front).drum().and_then(|drum| drum.chosen());
        chosen.and_then(Shows::number)
    };
    while let Some(next) = chosen(several) {
        if all.contains(&next) {
            break;
        }
        all.push(next);
        several.press(Key::Down, "", Mods::CMD);
    }
    several.press(Key::Escape, "", Mods::CMD);
    all
}

/// The terminal that each window shows.
pub fn shown(several: &mut Several) -> Vec<(usize, u8)> {
    let mut windows = several.windows.order();
    windows.sort_unstable();
    let mut show = |number: usize| Some((number, several.desk(number).shows_root()?));
    windows.into_iter().filter_map(&mut show).collect()
}

/// How often each program was told a size.
fn resizes(several: &Several) -> Vec<usize> {
    let count = several.world.state.lock().unwrap().shells.len();
    let told = |index| several.shell(index).lock().unwrap().resizes;
    (0..count).map(told).collect()
}

fn sizes(several: &Several) -> Vec<Option<Size>> {
    let count = several.world.state.lock().unwrap().shells.len();
    let size = |index| several.shell(index).lock().unwrap().size;
    (0..count).map(size).collect()
}

/// How many letters a frame has.
fn letters(frame: &Frame) -> usize {
    let is_letter = |quad: &&draken::frame::Quad| quad.paint == Paint::Letter as u32;
    frame.quads.iter().filter(is_letter).count()
}

/// The operator hides the terminal in front with its splits: Cmd Shift M with its main terminal selected. With a split
/// selected the key makes that split alone virtual, since issue 34.
pub fn hide(several: &mut Several) {
    let front = several.front();
    if let Some(root) = several.desk(front).shows_root() {
        several.desk(front).select(root);
    }
    several.press(Key::Char('M'), "M", Mods::CMD.with(Mods::SHIFT));
}

/// The click on the icon in the Dock, or Cmd Tab: the empty window gets the keys.
pub fn call(several: &mut Several) {
    let front = several.front();
    several.windows.seen(front, Seen::Not, several.now);
    several.settle();
    several.desk(front).called();
    several.keys_go_to(front);
    several.settle();
}

#[test]
fn two_that_are_displayed_trade_places_and_trade_back_with_one_step() {
    let mut several = two();
    // The first one gets a split, the second one is larger and stands elsewhere.
    several.cmd('d');
    let now = several.now;
    several.windows.moved(2, [200.0, 900.0]);
    several.desk(2).resized([1_024.0, 732.0], 1.0, now);
    several.settle();
    let (told, before) = (resizes(&several), sizes(&several));
    let first = several.places[&1];
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 2), (2, 1)]);
    // Each window has the size of what it shows, and each main one stands where the other stood.
    assert_eq!(several.places[&1], [first[0], first[1], 1_024.0, 732.0]);
    assert_eq!(several.places[&2], [200.0, 900.0, 2.0 * 824.0, 532.0]);
    assert_eq!(
        several.desk(2).cluster().unwrap().count(),
        2,
        "its split came along"
    );
    assert_eq!(several.front(), 1, "the operator stays where they are");
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert_eq!(several.places[&1], first);
    assert_eq!((resizes(&several), sizes(&several)), (told, before));
    // The other window has the same way back.
    several.keys_go_to(2);
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 2), (2, 1)]);
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
}

#[test]
fn keys_reach_what_came_and_its_program_never_noticed() {
    let mut several = two();
    take(&mut several, 1);
    several.press(Key::Char('x'), "x", Mods::NONE);
    assert_eq!(several.sent(), ["", "x"]);
    several.keys_go_to(2);
    several.press(Key::Char('y'), "y", Mods::NONE);
    assert_eq!(several.sent(), ["y", ""]);
    let stopped = |index| several.shell(index).lock().unwrap().hung_up;
    assert_eq!([0, 1].map(stopped), [false, false]);
}

#[test]
fn a_hidden_one_comes_from_another_window_and_the_one_here_is_hidden() {
    let mut several = two();
    several.keys_go_to(2);
    several.cmd('t');
    // The second window shows 3, and 2 is hidden behind it.
    several.keys_go_to(1);
    assert_eq!(order(&mut several), [1, 2, 3]);
    several.cmd('2');
    assert_eq!(shown(&mut several), [(1, 2), (2, 3)]);
    assert_eq!(several.desk(1).order(), [2, 1]);
    assert_eq!(several.desk(2).order(), [3]);
    assert_eq!(order(&mut several), [2, 1, 3]);
}

#[test]
fn the_last_ones_come_first_in_each_window_by_itself() {
    let mut several = two();
    several.cmd('t');
    several.cmd('t');
    // Window 1 had 1, 3 and 4.
    assert_eq!(order(&mut several), [4, 3, 1, 2]);
    several.cmd('1');
    assert_eq!(order(&mut several), [1, 4, 3, 2]);
    take(&mut several, 1);
    assert_eq!(
        order(&mut several),
        [4, 1, 3, 2],
        "one step is the way back"
    );
    take(&mut several, 1);
    assert_eq!(order(&mut several), [1, 4, 3, 2]);
    several.keys_go_to(2);
    assert_eq!(order(&mut several), [2, 1, 3, 4], "it had none of them");
    // One that closes is in it no longer.
    several.keys_go_to(1);
    several.cmd('w');
    assert_eq!(order(&mut several), [4, 3, 2]);
}

#[test]
fn the_pictures_of_another_window_are_live_and_say_where_they_are() {
    let mut several = two();
    several.show(1, &["one"]);
    several.keys_go_to(1);
    several.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    several.pass(SECOND);
    let count = |several: &Several| letters(&several.over[&1].lock().unwrap().last);
    let before = count(&several);
    several.show(1, &["one and more"]);
    assert_eq!(count(&several), before + 7, "7 letters more");
    // Every picture says where its terminal is.
    let place = |several: &mut Several, window, root| several.desk(window).place_in_words(root);
    assert_eq!(place(&mut several, 1, 1), "screen 1");
    several.desk(2).stands_on(OTHER_SCREEN);
    assert_eq!(place(&mut several, 2, 2), "screen 2");
    several.press(Key::Escape, "", Mods::NONE);
    several.cmd('t');
    assert_eq!(place(&mut several, 1, 1), "virtual");
}

#[test]
fn a_hidden_one_leaves_its_window_and_all_in_it_runs_on() {
    let mut several = two();
    several.keys_go_to(2);
    several.cmd('d');
    let told = resizes(&several);
    hide(&mut several);
    assert_eq!(several.windows.order(), [1], "its window has gone");
    assert_eq!(shown(&mut several), [(1, 1)]);
    let stopped = |index| several.shell(index).lock().unwrap().hung_up;
    assert_eq!([0, 1, 2].map(stopped), [false; 3]);
    // What its program writes is there when it comes.
    several.show(1, &["still here"]);
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 2)]);
    let desk = several.desk(1);
    assert_eq!(desk.cluster().unwrap().count(), 2);
    assert_eq!(desk.terminal(2).unwrap().screen.cells[0].char, 's');
    assert_eq!(resizes(&several), told);
}

#[test]
fn with_all_hidden_the_call_opens_the_drum_and_the_taken_one_stands_where_it_stood() {
    let mut several = Several::new("");
    several.cmd('t');
    hide(&mut several);
    assert!(!several.ended, "Draken runs on");
    assert_eq!(shown(&mut several), []);
    assert_eq!(several.orders.last(), Some(&(1, Order::Away)));
    let clear = several.shown[&1].lock().unwrap().last.clone();
    assert!(clear.quads.is_empty(), "nothing is seen of it");
    let frames = several.frames(1);
    several.windows.seen(1, Seen::Not, several.now);
    several.show(0, &["on and on"]);
    several.pass(20 * SECOND);
    assert_eq!(several.frames(1), frames, "no frame is drawn");
    several.orders.clear();
    call(&mut several);
    let chosen = |several: &mut Several| several.desk(1).drum().and_then(|drum| drum.chosen());
    assert_eq!(
        chosen(&mut several),
        Some(Shows::Front),
        "the front is in the middle"
    );
    several.pass(5 * SECOND);
    assert_eq!(
        chosen(&mut several),
        Some(Shows::Front),
        "nothing is taken by itself"
    );
    // None is taken: all stay hidden, and Draken goes again.
    several.press(Key::Escape, "", Mods::NONE);
    assert_eq!(several.orders, [(1, Order::Away)]);
    assert_eq!(shown(&mut several), []);
    call(&mut several);
    several.press(Key::Down, "", Mods::NONE);
    assert_eq!(
        chosen(&mut several),
        Some(Shows::Terminal(2)),
        "the one used last comes after the front"
    );
    several.press(Key::Down, "", Mods::NONE);
    several.press(Key::Return, "", Mods::NONE);
    assert_eq!(shown(&mut several), [(1, 1)]);
    assert_eq!(several.places[&1], PLACE);
    several.pass(SECOND / 10);
    assert!(!several.shown[&1].lock().unwrap().last.quads.is_empty());
    several.press(Key::Char('a'), "a", Mods::NONE);
    assert_eq!(several.sent()[0], "a");
}

#[test]
fn the_call_brings_the_drum_for_one_alone_too_and_the_keys_alone_are_no_call() {
    let mut several = Several::new("");
    hide(&mut several);
    assert_eq!(shown(&mut several), []);
    several.windows.seen(1, Seen::Behind, several.now);
    several.keys_go_to(1);
    several.settle();
    assert!(
        several.desk(1).drum().is_none(),
        "the keys alone are no call"
    );
    call(&mut several);
    assert_eq!(shown(&mut several), [], "the front is no terminal");
    let chosen = several.desk(1).drum().and_then(|drum| drum.chosen());
    assert_eq!(chosen, Some(Shows::Front));
    several.press(Key::Down, "", Mods::NONE);
    several.press(Key::Return, "", Mods::NONE);
    assert_eq!(shown(&mut several), [(1, 1)]);
}

#[test]
fn one_whose_screen_is_gone_comes_on_the_screen_of_the_mouse() {
    let mut several = Several::new("");
    several.windows.moved(1, [3_000.0, 200.0]);
    several.desk(1).stands_on(OTHER_SCREEN);
    hide(&mut several);
    let desk = several.desk(1);
    desk.know_screens(vec![SCREEN]);
    desk.stands_on(SCREEN);
    call(&mut several);
    several.press(Key::Down, "", Mods::NONE);
    several.press(Key::Return, "", Mods::NONE);
    let [_, _, wide, high] = PLACE;
    let middle = [(2_560.0 - wide) / 2.0, 30.0 + (1_700.0 - high) / 2.0];
    assert_eq!(several.places[&1], [middle[0], middle[1], wide, high]);
}

#[test]
fn a_new_terminal_can_be_made_while_all_are_hidden() {
    let mut several = Several::new("");
    several.cmd('t');
    hide(&mut several);
    call(&mut several);
    several.cmd('t');
    assert_eq!(shown(&mut several), [(1, 3)]);
    assert_eq!(order(&mut several), [3, 2, 1]);
}

#[test]
fn cmd_n_on_the_drum_displays_a_hidden_one_in_a_window_of_its_own() {
    let mut several = Several::new("windows_max = 2");
    several.cmd('d');
    several.cmd('t');
    let told = resizes(&several);
    several.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    several.cmd('n');
    assert_eq!(shown(&mut several), [(1, 3), (2, 1)]);
    assert_eq!(
        several.places[&2][2..],
        [2.0 * 824.0, 532.0],
        "as large as it was"
    );
    assert_eq!(
        several.places[&2][..2],
        PLACE[..2],
        "where the Mac opened its window, not at the corner of the screen"
    );
    assert_eq!(resizes(&several), told);
    // The one that is displayed stays where it is.
    several.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    several.cmd('n');
    assert_eq!(shown(&mut several), [(1, 3), (2, 1)]);
    let notice = several.desk(2).notice().map(str::to_owned);
    assert_eq!(
        notice.as_deref(),
        Some("It is displayed already, on screen 1")
    );
    // No window more than the settings allow.
    several.cmd('t');
    several.press(Key::Char('J'), "J", Mods::CMD.with(Mods::SHIFT));
    several.cmd('n');
    assert_eq!(shown(&mut several), [(1, 3), (2, 4)]);
    assert_eq!(several.desk(2).order(), [4, 1]);
}

#[test]
fn after_closing_the_one_that_was_here_before_comes_up_or_the_window_goes() {
    let mut several = two();
    several.cmd('t');
    several.cmd('t');
    several.cmd('1');
    several.cmd('w');
    assert_eq!(
        shown(&mut several),
        [(1, 4), (2, 2)],
        "the last one before it"
    );
    several.cmd('w');
    several.cmd('w');
    assert_eq!(shown(&mut several), [(2, 2)], "none was here before");
    // One that is hidden in this window but came from another does not come up in it.
    several.cmd('n');
    several.keys_go_to(2);
    hide(&mut several);
    several.cmd('w');
    assert_eq!(
        shown(&mut several),
        [(1, 2)],
        "with no other window it does"
    );
    assert!(!several.ended);
    several.cmd('w');
    assert!(several.ended);
}

#[test]
fn a_full_screen_is_filled_by_what_comes_and_what_goes_has_its_own_size_again() {
    let mut several = two();
    let own = sizes(&several);
    let now = several.now;
    let desk = several.desk(1);
    desk.fills_screen(true);
    desk.resized([2_560.0, 1_440.0], 1.0, now);
    several.settle();
    let large = sizes(&several)[0];
    assert!(large != own[0]);
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 2), (2, 1)]);
    assert_eq!(sizes(&several), [own[0], large]);
    // Hiding waits for the end of the full screen.
    hide(&mut several);
    assert_eq!(shown(&mut several), [(1, 2), (2, 1)]);
    let notice = several.desk(1).notice().map(str::to_owned);
    assert_eq!(notice.as_deref(), Some("Leave the full screen first"));
    let now = several.now;
    let desk = several.desk(1);
    desk.fills_screen(false);
    desk.resized([PLACE[2], PLACE[3]], 1.0, now);
    several.settle();
    assert_eq!(sizes(&several), own);
}

#[test]
fn one_that_is_about_to_close_does_not_move() {
    let mut several = two();
    several.keys_go_to(2);
    several.press(Key::Char('a'), "a", Mods::NONE);
    several.cmd('w');
    assert!(several.desk(2).question().is_some());
    several.keys_go_to(1);
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    let notice = several.desk(1).notice().map(str::to_owned);
    assert_eq!(
        notice.as_deref(),
        Some("It starts or closes just now: try again")
    );
}

#[test]
fn the_yellow_button_hides_too() {
    let mut several = two();
    // The three buttons stand at the left of the bar, the yellow one in the middle.
    several.click([34.0, 14.0]);
    assert_eq!(shown(&mut several), [(2, 2)]);
    several.keys_go_to(2);
    assert_eq!(order(&mut several), [2, 1]);
}
