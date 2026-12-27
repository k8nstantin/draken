//! What is taken from the called drum while Draken has several windows: a hidden terminal comes back where it stood
//! and hides no other, and a displayed one comes to the front.

use draken::desk::Order;
use draken::keys::{Key, Mods};
use draken::mouse::Button;

use super::moving::{hide, shown, two};
use super::support::several::Several;
use super::support::table::{OTHER_SCREEN, PLACE, SCREEN};

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
/// Where the first window is moved to before its terminal is hidden: the left top, in points.
const STOOD: [f32; 2] = [300.0, 200.0];
/// The middle of the picture below the one in the middle of the called drum, in pixels of the window over the screen.
const BELOW: [f32; 2] = [1_280.0, 1_290.0];

/// Calls for the drum in the window in front, and rolls so many pictures down.
fn roll(several: &mut Several, steps: usize) {
    several.press(Key::Char('D'), "D", SHIFTED);
    for _ in 0..steps {
        several.press(Key::Down, "", Mods::NONE);
    }
}

/// The same, and Return takes the one there.
fn take(several: &mut Several, steps: usize) {
    roll(several, steps);
    several.press(Key::Return, "\r", Mods::NONE);
    several.settle();
}

/// Two windows; the first one is moved and its terminal hidden, so the second window is left, with terminal 2.
fn one_hidden() -> Several {
    let mut several = two();
    several.windows.moved(1, STOOD);
    hide(&mut several);
    assert_eq!(shown(&mut several), [(2, 2)]);
    several
}

#[test]
fn a_hidden_one_gets_a_window_of_its_own_where_it_stood_and_the_displayed_one_stays() {
    let mut several = one_hidden();
    let other = several.places[&2];
    assert_eq!(several.windows.order(), [2], "one window is left");
    // The front, the terminal of this window, the hidden one. Its new window has the number that was free.
    take(&mut several, 2);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)], "both are displayed");
    let [_, _, wide, high] = PLACE;
    assert_eq!(several.places[&1], [STOOD[0], STOOD[1], wide, high]);
    assert_eq!(several.places[&2], other, "the other one did not move");
    assert_eq!(several.front(), 1, "the one that came has the keys");
    assert!(several.desk(2).drum().is_none());
}

#[test]
fn a_click_on_its_picture_takes_it_as_return_does() {
    let mut several = one_hidden();
    roll(&mut several, 1);
    several.pass(2 * super::moving::SECOND);
    let now = several.now;
    let desk = several.desk(2);
    desk.over_pressed(BELOW, Button::Left, now);
    desk.over_released(Button::Left, now);
    several.settle();
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert_eq!(several.places[&1][..2], STOOD);
}

#[test]
fn one_that_stood_on_a_screen_that_is_gone_comes_where_the_mac_opens_a_window() {
    let mut several = two();
    several.windows.moved(1, [3_000.0, 200.0]);
    several.desk(1).stands_on(OTHER_SCREEN);
    hide(&mut several);
    several.desk(2).know_screens(vec![SCREEN]);
    take(&mut several, 2);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert_eq!(several.places[&1], PLACE);
}

#[test]
fn one_that_is_displayed_comes_to_the_front_and_nothing_trades_places() {
    let mut several = two();
    let places = several.places.clone();
    several.orders.clear();
    // The front, the terminal of this window, the one of the other window.
    take(&mut several, 2);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert_eq!(several.front(), 2, "its window has the keys");
    assert!(several.orders.contains(&(2, Order::Front)));
    assert_eq!(several.places, places, "no window moved");

    // The one of this window: nothing changes but that the drum has closed.
    several.orders.clear();
    take(&mut several, 1);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert_eq!(several.front(), 2);
    assert!(several.desk(2).drum().is_none());
    assert_eq!(several.orders, []);
}
