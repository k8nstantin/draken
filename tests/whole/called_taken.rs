//! What is taken from the called drum while Draken has several windows: a hidden terminal comes back where it stood
//! and hides no other, and a displayed one comes to the front.

use draken::desk::Order;
use draken::front::Counts;
use draken::keys::{Key, Mods};
use draken::mouse::Button;

use super::moving::{hide, shown, two};
use super::support::several::Several;
use super::support::table::{OTHER_SCREEN, PLACE, SCREEN};

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
/// Where the first window is moved to before its terminal is virtuals: the left top, in points.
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

/// What the report of the front counts, asked of the second window with the first one beside it.
fn counted(several: &Several) -> Counts {
    let desk = |number| several.windows.desk(number).expect("an open window");
    desk(2).counts(&[desk(1)])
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
    let kept = several.windows.desk(2).expect("the window that is left");
    let both = Counts {
        terminals: 2,
        splits: 0,
        virtuals: 1,
    };
    assert_eq!(kept.counts(&[]), both, "the report counts the hidden one");
    // The front, the terminal of this window, the hidden one. Its new window has the number that was free.
    take(&mut several, 2);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)], "both are displayed");
    let both = Counts {
        virtuals: 0,
        ..both
    };
    assert_eq!(counted(&several), both, "the report counts both windows");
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

#[test]
fn a_hidden_one_with_splits_comes_back_where_it_stood_with_rooms_as_large_as_before() {
    let mut several = two();
    several.press(Key::Right, "", SHIFTED);
    several.settle();
    several.press(Key::Down, "", SHIFTED);
    several.settle();
    several.windows.moved(1, STOOD);
    several.settle();
    let before = several.places[&1];
    // The size each program was told last, and how often it was told one.
    let told = |several: &Several| {
        let count = several.world.state.lock().unwrap().shells.len();
        let of = |index| {
            let shell = several.shell(index);
            let shell = shell.lock().unwrap();
            (shell.size, shell.resizes)
        };
        (0..count).map(of).collect::<Vec<_>>()
    };
    let large = told(&several);
    assert_eq!(
        large.len(),
        4,
        "an angle of three, and the terminal of the other window"
    );
    hide(&mut several);
    assert_eq!(shown(&mut several), [(2, 2)]);
    take(&mut several, 2);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)], "both are displayed");
    assert_eq!(told(&several), large, "no program is told another size");
    let stood = [STOOD[0], STOOD[1], before[2], before[3]];
    assert_eq!(
        several.places[&1], stood,
        "the window has its size and stands where it stood"
    );
}

#[test]
fn the_news_of_the_size_it_opened_with_spoils_neither_its_place_nor_its_rooms() {
    let mut several = two();
    several.press(Key::Right, "", SHIFTED);
    several.settle();
    several.press(Key::Down, "", SHIFTED);
    several.settle();
    several.windows.moved(1, STOOD);
    several.settle();
    let before = several.places[&1];
    let main = several.desk(1).place_of_root();
    let sizes = |several: &Several| {
        let count = several.world.state.lock().unwrap().shells.len();
        let of = |index| several.shell(index).lock().unwrap().size;
        (0..count).map(of).collect::<Vec<_>>()
    };
    let large = sizes(&several);
    hide(&mut several);
    roll(&mut several, 2);
    let now = several.now;
    let press = draken::keys::Press {
        key: Key::Return,
        typed: "\r".to_owned(),
        mods: Mods::NONE,
    };
    several.desk(2).key(&press, now);
    // The window opens, and the Mac tells its size once more before the frame that Draken ordered is there.
    several.wait_for(|several| several.shown.len() == 2);
    let [_, _, wide, high] = several.places[&1];
    several.desk(1).resized([wide, high], 1.0, now);
    several.settle();
    let stood = [STOOD[0], STOOD[1], before[2], before[3]];
    assert_eq!(
        several.places[&1], stood,
        "the window has its size and stands where it stood"
    );
    let lies = several.desk(1).place_of_root();
    assert_eq!(lies, main, "the main one lies in its window as before");
    assert_eq!(sizes(&several), large, "no program is told another size");
}

/// The size of the letters that the menu of a window is drawn with.
fn letters_of_menu(several: &mut Several, number: usize) -> [f32; 2] {
    several.keys_go_to(number);
    several.right_click([200.0, 200.0]);
    several.pass(super::moving::SECOND);
    let shown = several.shown[&number].lock().unwrap();
    shown.last.layers.last().expect("a layer").cell
}

#[test]
fn the_menu_of_a_window_that_opened_for_a_hidden_one_has_letters_for_its_screen() {
    for (scale, wanted) in [(1.0, [8.0, 17.0]), (2.0, [17.0, 35.0])] {
        let mut several = Several::on_screen("", scale);
        several.cmd('n');
        several.settle();
        let opened_with_cmd_n = letters_of_menu(&mut several, 2);
        assert_eq!(opened_with_cmd_n, wanted, "at a scale of {scale}");
        several.press(Key::Escape, "", Mods::NONE);
        several.windows.moved(1, STOOD);
        several.keys_go_to(1);
        several.press(Key::Char('M'), "M", SHIFTED);
        several.settle();
        assert_eq!(several.windows.order(), [2]);
        take(&mut several, 2);
        assert_eq!(several.windows.order().len(), 2);
        let opened_for_it = letters_of_menu(&mut several, 1);
        assert_eq!(opened_for_it, wanted, "at a scale of {scale}");
    }
}
