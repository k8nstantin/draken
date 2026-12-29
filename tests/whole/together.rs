//! What all windows do together by a line of the menu: Close all, Make virtual on the front of the drum and on a
//! picture, and a line on a picture of the drum for a terminal that another window has.

use draken::cluster::Toward;
use draken::commands::Command;
use draken::desk::Order;
use draken::front::Counts;
use draken::keys::{Key, Mods};
use draken::sheet::{Act, Reply};
use draken::theme::Colour;
use draken::turn::Shows;

use super::aimed::grey;
use super::called::with_outlines;
use super::moving::{SECOND, shown, two};
use super::support::several::Several;
use super::support::world::Goes;

const SHIFTED: Mods = Mods::CMD.with(Mods::SHIFT);
/// The middle of the picture in the middle of the called drum, in pixels of the window over the screen.
const MIDDLE: [f32; 2] = [1_280.0, 850.0];
/// A place in a terminal, in pixels of its window.
const INSIDE: [f32; 2] = [100.0, 100.0];
const ALL: &str = "Save the text of all terminals before they close?";
const CLOSE_ALL: Act = Act::Command(Command::CloseAll);
const MAKE_VIRTUAL: Act = Act::Command(Command::MakeVirtual);
const MAKE_VIRTUAL_ALL: Act = Act::Command(Command::MakeVirtualAll);

/// Cmd Shift D in the window with the keys, and the time of the flight.
fn call(several: &mut Several) {
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
}

/// What the picture in the middle of the drum of the window with the keys shows.
fn chosen(several: &Several) -> Option<Shows> {
    let desk = several.windows.desk(several.front())?;
    desk.drum().and_then(|drum| drum.chosen())
}

/// Whether the called drum is open in a window.
fn is_called(several: &Several, number: usize) -> bool {
    let desk = several.windows.desk(number);
    desk.and_then(|desk| desk.drum())
        .is_some_and(|drum| drum.is_called())
}

/// Every picture of the drum of the window with the keys, from the front downwards, once around.
fn ring(several: &mut Several) -> Vec<Shows> {
    roll_to(several, Shows::Front);
    let mut all = Vec::new();
    while let Some(next) = chosen(several) {
        all.push(next);
        assert!(all.len() < 100, "the drum comes around to its front");
        several.press(Key::Down, "", Mods::NONE);
        if chosen(several) == Some(Shows::Front) {
            break;
        }
    }
    several.pass(SECOND);
    all
}

/// Turns the drum until this is in the middle.
fn roll_to(several: &mut Several, shows: Shows) {
    for _ in 0..12 {
        if chosen(several) == Some(shows) {
            break;
        }
        several.press(Key::Down, "", Mods::NONE);
    }
    assert_eq!(chosen(several), Some(shows));
    several.pass(SECOND);
}

/// Opens the menu on the picture of this terminal, or on the front.
fn menu_on(several: &mut Several, shows: Shows) {
    roll_to(several, shows);
    several.over_right(MIDDLE);
    let front = several.front();
    assert_eq!(several.desk(front).sheets().len(), 1, "the menu");
}

/// The main terminals of every window, by the number of the window.
fn roots(several: &mut Several) -> Vec<(usize, Vec<u8>)> {
    let mut windows = several.windows.order();
    windows.sort_unstable();
    let of = |number: usize| (number, several.desk(number).roots().collect());
    windows.into_iter().map(of).collect()
}

/// Whether a line of the menu of the window with the keys is grey.
fn is_grey(several: &mut Several, says: &str) -> bool {
    let front = several.front();
    let sheets = several.desk(front).sheets();
    grey(sheets.first().expect("the menu")).contains(&says.to_owned())
}

/// Two windows and a hidden terminal: the first window shows terminal 3 with terminal 1 behind it, the second one
/// shows terminal 2. The operator used 2 and 3. The first window has the keys.
fn two_and_a_hidden_one() -> Several {
    let mut several = two();
    several.cmd('t');
    several.settle();
    several.press(Key::Char('a'), "a", Mods::NONE);
    several.keys_go_to(2);
    several.press(Key::Char('b'), "b", Mods::NONE);
    several.keys_go_to(1);
    several.settle();
    assert_eq!(roots(&mut several), [(1, vec![1, 3]), (2, vec![2])]);
    several
}

/// Chooses Close all in the menu of the terminal in front.
fn close_all_from_a_terminal(several: &mut Several) {
    several.right_click(INSIDE);
    several.choose(&CLOSE_ALL);
}

/// After Close all: no terminal, one window with the called drum, its front and six outlines, and Draken runs on.
fn assert_all_closed(several: &mut Several, stays: usize) {
    several.wait_for(|several| several.windows.order().len() == 1);
    several.pass(2 * SECOND);
    assert_eq!(roots(several), [(stays, Vec::new())]);
    assert!(!several.ended, "Draken does not end");
    assert!(is_called(several, stays), "the called drum is open");
    assert_eq!(ring(several), with_outlines(&[Shows::Front]));
    let goes = |(_, order): &(usize, Order)| matches!(order, Order::Away | Order::Hide);
    assert!(!several.orders.iter().any(goes), "{:?}", several.orders);
}

#[test]
fn close_all_asks_once_and_keep_it_open_leaves_all_there() {
    let mut several = two_and_a_hidden_one();
    close_all_from_a_terminal(&mut several);
    assert_eq!(several.desk(1).question().as_deref(), Some(ALL));
    assert_eq!(several.desk(2).question(), None, "one question");
    several.choose(&Act::Answer(Reply::Stay));
    several.pass(SECOND);
    assert_eq!(roots(&mut several), [(1, vec![1, 3]), (2, vec![2])]);
    assert_eq!(several.world.calls("save"), 0);
    assert_eq!(several.desk(1).question(), None);
}

#[test]
fn close_all_saves_what_was_used_and_one_window_stays_with_the_called_drum() {
    for (reply, saves) in [(Reply::Yes, 2), (Reply::No, 0)] {
        let mut several = two_and_a_hidden_one();
        close_all_from_a_terminal(&mut several);
        several.choose(&Act::Answer(reply));
        assert_all_closed(&mut several, 1);
        assert_eq!(several.world.calls("save"), saves, "{reply:?}");
        // Esc leaves the drum, and Draken goes out of sight.
        several.press(Key::Escape, "", Mods::NONE);
        several.pass(SECOND);
        assert!(several.orders.contains(&(1, Order::Away)), "{reply:?}");
        assert!(!several.ended);
    }
}

#[test]
fn close_all_from_the_drum_leaves_the_drum_open() {
    let mut several = two_and_a_hidden_one();
    call(&mut several);
    menu_on(&mut several, Shows::Front);
    several.choose_over(&CLOSE_ALL);
    assert_eq!(several.desk(1).question().as_deref(), Some(ALL));
    assert!(is_called(&several, 1), "the question stands over the drum");
    several.press(Key::Return, "\r", Mods::NONE);
    assert_all_closed(&mut several, 1);
    assert_eq!(several.world.calls("save"), 2);
    // Without a terminal the line is grey, and Make virtual too.
    menu_on(&mut several, Shows::Front);
    assert!(is_grey(&mut several, "Close all") && is_grey(&mut several, "Make virtual"));
}

#[test]
fn close_all_leaves_a_window_whose_text_cannot_be_saved() {
    let mut several = two_and_a_hidden_one();
    several.world.goes("save", Goes::Wrong);
    close_all_from_a_terminal(&mut several);
    several.choose(&Act::Answer(Reply::Yes));
    several.pass(2 * SECOND);
    // Each window said why and kept its terminals.
    assert_eq!(roots(&mut several), [(1, vec![1, 3]), (2, vec![2])]);
    for number in [1, 2] {
        let said = several.desk(number).notice().unwrap_or_default().to_owned();
        assert!(
            said.starts_with("The text is not saved"),
            "{number}: {said}"
        );
    }
    assert!(!several.ended);
}

#[test]
fn cmd_q_ends_draken_as_before() {
    let mut several = two();
    several.cmd('q');
    several.wait_for(|several| several.ended);
    assert!(several.windows.order().is_empty());
}

#[test]
fn make_virtual_all_hides_the_one_terminal_and_the_drum_remains() {
    let mut several = Several::new("");
    let stood = several.places[&1];
    call(&mut several);
    menu_on(&mut several, Shows::Front);
    several.choose_over(&MAKE_VIRTUAL_ALL);
    several.pass(2 * SECOND);
    assert_eq!(several.desk(1).question(), None, "nothing is asked");
    assert_eq!(shown(&mut several), [], "none is displayed");
    assert_eq!(roots(&mut several), [(1, vec![1])], "it runs on");
    assert_eq!(several.world.calls("start_shell"), 1);
    assert!(is_called(&several, 1));
    let hidden = Counts {
        terminals: 1,
        splits: 0,
        virtuals: 1,
    };
    assert_eq!(several.desk(1).counts(&[]), hidden);
    let goes = |(_, order): &(usize, Order)| matches!(order, Order::Away | Order::Hide);
    assert!(!several.orders.iter().any(goes), "the drum remains");
    // With all hidden the line is grey, and Make virtual is on the front always: there is nothing to point at.
    menu_on(&mut several, Shows::Front);
    assert!(is_grey(&mut several, "Make virtual all") && is_grey(&mut several, "Make virtual"));
    assert!(!is_grey(&mut several, "Close all"));
    several.press(Key::Escape, "", Mods::NONE);
    // A take displays it where it stood.
    roll_to(&mut several, Shows::Terminal(1));
    several.press(Key::Return, "\r", Mods::NONE);
    several.settle();
    assert_eq!(shown(&mut several), [(1, 1)]);
    assert_eq!(several.places[&1], stood);
}

#[test]
fn make_virtual_all_brings_the_terminals_of_three_windows_into_one() {
    let mut several = two_and_a_hidden_one();
    several.cmd('n');
    several.settle();
    assert_eq!(several.windows.order().len(), 3);
    // The third window stands at another place than the others.
    several.windows.moved(3, [300.0, 200.0]);
    several.keys_go_to(2);
    call(&mut several);
    menu_on(&mut several, Shows::Front);
    several.choose_over(&MAKE_VIRTUAL_ALL);
    several.pass(2 * SECOND);
    assert_eq!(roots(&mut several), [(2, vec![1, 2, 3, 4])], "one window");
    assert_eq!(shown(&mut several), []);
    assert_eq!(several.world.calls("start_shell"), 4, "all run on");
    assert!(is_called(&several, 2) && !several.ended);
    let hidden = Counts {
        terminals: 4,
        splits: 0,
        virtuals: 4,
    };
    assert_eq!(several.desk(2).counts(&[]), hidden);
    let all = [1, 2, 3, 4].map(Shows::Terminal);
    let mut pictures = ring(&mut several);
    pictures.sort_by_key(|one| one.number());
    assert_eq!(pictures[pictures.len() - 4..], all);
    // One that is taken is displayed where it stood, by the window that keeps them all.
    roll_to(&mut several, Shows::Terminal(4));
    several.press(Key::Return, "\r", Mods::NONE);
    several.settle();
    assert_eq!(shown(&mut several), [(2, 4)]);
    assert_eq!(several.places[&2][..2], [300.0, 200.0]);
}

#[test]
fn make_virtual_all_leaves_the_drum_open() {
    let mut several = two_and_a_hidden_one();
    call(&mut several);
    menu_on(&mut several, Shows::Front);
    several.choose_over(&MAKE_VIRTUAL_ALL);
    several.pass(SECOND);
    assert_eq!(roots(&mut several), [(1, vec![1, 2, 3])]);
    assert_eq!(shown(&mut several), []);
    assert!(is_called(&several, 1), "the drum is open after it");
    assert_eq!(several.desk(1).question(), None);
}

#[test]
fn make_virtual_all_hides_none_while_a_window_fills_the_screen() {
    let mut several = two();
    several.desk(2).fills_screen(true);
    call(&mut several);
    menu_on(&mut several, Shows::Front);
    several.choose_over(&MAKE_VIRTUAL_ALL);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert_eq!(
        several.desk(1).notice(),
        Some("Leave the full screen first")
    );
}

#[test]
fn make_virtual_all_leaves_one_that_closes_just_now_and_says_so() {
    let mut several = two();
    // The second window asks about its terminal, which is about to close.
    several.keys_go_to(2);
    several.press(Key::Char('a'), "a", Mods::NONE);
    several.cmd('w');
    assert!(several.desk(2).question().is_some());
    several.keys_go_to(1);
    call(&mut several);
    menu_on(&mut several, Shows::Front);
    several.choose_over(&MAKE_VIRTUAL_ALL);
    several.pass(SECOND);
    let said = "One starts or closes just now: try again";
    assert_eq!(several.desk(1).notice(), Some(said));
    assert_eq!(shown(&mut several), [(2, 2)], "what could be hidden is");
    assert!(is_called(&several, 1));
}

#[test]
fn make_virtual_on_a_picture_hides_that_terminal_where_it_is_displayed() {
    // The first window shows terminal 3 with terminal 1 behind it, the second one shows terminal 2.
    let mut several = two_and_a_hidden_one();
    call(&mut several);
    // One that is hidden already: grey. An outline has nothing: grey.
    menu_on(&mut several, Shows::Terminal(1));
    assert!(is_grey(&mut several, "Make virtual"));
    several.press(Key::Escape, "", Mods::NONE);
    menu_on(&mut several, Shows::Empty(0));
    assert!(is_grey(&mut several, "Make virtual") && !is_grey(&mut several, "Close all"));
    several.press(Key::Escape, "", Mods::NONE);
    // The one this window displays: it goes out of sight, this window keeps it, and the drum is open with it.
    menu_on(&mut several, Shows::Terminal(3));
    assert!(!is_grey(&mut several, "Make virtual"));
    several.choose_over(&MAKE_VIRTUAL);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(2, 2)]);
    assert_eq!(roots(&mut several), [(1, vec![1, 3]), (2, vec![2])]);
    assert_eq!(several.desk(1).question(), None, "nothing is asked");
    assert!(is_called(&several, 1), "the drum is open after it");
    assert!(ring(&mut several).contains(&Shows::Terminal(3)));
    assert_eq!(several.world.calls("start_shell"), 3, "all run on");
}

#[test]
fn make_virtual_on_a_picture_of_another_window_hides_it_there() {
    let mut several = two_and_a_hidden_one();
    call(&mut several);
    // The one that another window displays: that window hides it, as Cmd Shift M does there, and is done with.
    menu_on(&mut several, Shows::Terminal(2));
    assert!(!is_grey(&mut several, "Make virtual"));
    several.choose_over(&MAKE_VIRTUAL);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(1, 3)]);
    assert_eq!(roots(&mut several), [(1, vec![1, 2, 3])]);
    assert!(is_called(&several, 1) && !several.ended);
    assert_eq!(several.world.calls("start_shell"), 3);
    menu_on(&mut several, Shows::Terminal(2));
    assert!(is_grey(&mut several, "Make virtual"), "it is hidden now");
}

#[test]
fn cmd_shift_m_on_the_drum_is_for_the_picture_in_the_middle() {
    let mut several = two_and_a_hidden_one();
    call(&mut several);
    // On an outline: nothing.
    roll_to(&mut several, Shows::Empty(0));
    several.press(Key::Char('M'), "M", SHIFTED);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(1, 3), (2, 2)]);
    // On a displayed terminal: that one.
    roll_to(&mut several, Shows::Terminal(3));
    several.press(Key::Char('M'), "M", SHIFTED);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(2, 2)]);
    assert!(is_called(&several, 1));
    // On the front: nothing, as there is nothing to point at. All of them go by the line "Make virtual all".
    roll_to(&mut several, Shows::Front);
    several.press(Key::Char('M'), "M", SHIFTED);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(2, 2)]);
    assert!(is_called(&several, 1));
}

#[test]
fn make_virtual_all_from_the_menu_of_a_terminal_hides_every_window_and_opens_the_drum() {
    let mut several = two_and_a_hidden_one();
    assert!(!is_called(&several, 1));
    several.right_click([100.0, 100.0]);
    assert!(!is_grey(&mut several, "Make virtual all") && !is_grey(&mut several, "Make virtual"));
    several.choose(&MAKE_VIRTUAL_ALL);
    several.pass(2 * SECOND);
    assert_eq!(several.desk(1).question(), None, "nothing is asked");
    assert_eq!(shown(&mut several), [], "none is displayed");
    assert_eq!(
        roots(&mut several),
        [(1, vec![1, 2, 3])],
        "one window keeps all"
    );
    assert_eq!(several.world.calls("start_shell"), 3, "all run on");
    assert!(is_called(&several, 1) && !several.ended, "the drum remains");
}

/// Two windows, the first with terminal 1 and the second with terminal 2, which the operator used; the called drum is
/// open in the first one.
fn far() -> Several {
    let mut several = two();
    several.keys_go_to(2);
    several.press(Key::Char('b'), "b", Mods::NONE);
    several.keys_go_to(1);
    several.settle();
    several.sent();
    for index in 0..2 {
        several.shell(index).lock().unwrap().text = format!("text {index}\n");
    }
    call(&mut several);
    several
}

#[test]
fn save_paste_copy_and_a_colour_reach_a_terminal_of_another_window() {
    let mut several = far();
    several.world.state.lock().unwrap().clipboard = Some("from outside".to_owned());
    menu_on(&mut several, Shows::Terminal(2));
    several.choose_over(&Act::Command(Command::Save));
    several.pass(SECOND);
    let saved = several.world.state.lock().unwrap().saved.clone();
    let texts: Vec<&str> = saved.iter().map(|one| one.text.as_str()).collect();
    assert_eq!(texts, ["text 1\n"], "of that one, not of the one here");
    // What its window says of it is said where it was ordered.
    let said = several.desk(1).notice().unwrap_or_default().to_owned();
    assert!(said.starts_with("Saved in"), "{said}");
    assert!(is_called(&several, 1));
    menu_on(&mut several, Shows::Terminal(2));
    several.choose_over(&Act::Command(Command::Paste));
    several.pass(SECOND);
    assert_eq!(several.sent(), ["", "from outside"]);
    // Copy is grey until text is selected there.
    menu_on(&mut several, Shows::Terminal(2));
    assert!(is_grey(&mut several, "Copy"));
    several.press(Key::Escape, "", Mods::NONE);
    several.shell(1).lock().unwrap().selected = Some("of the second".to_owned());
    several.shell(0).lock().unwrap().selected = Some("of the first".to_owned());
    several.pass(SECOND);
    menu_on(&mut several, Shows::Terminal(2));
    assert!(!is_grey(&mut several, "Copy"));
    several.choose_over(&Act::Command(Command::Copy));
    several.pass(SECOND);
    let clipboard = several.world.state.lock().unwrap().clipboard.clone();
    assert_eq!(clipboard.as_deref(), Some("of the second"));
    let pink = Colour::hex(0xff_4f_a3);
    menu_on(&mut several, Shows::Terminal(2));
    several.choose_over(&Act::Letters(pink));
    let letters = |several: &mut Several, number: u8| {
        let desk = several.desk(usize::from(number));
        desk.terminal(number).unwrap().look.letters
    };
    assert_eq!(letters(&mut several, 2), pink);
    assert_ne!(letters(&mut several, 1), pink);
    assert_eq!(shown(&mut several), [(1, 1), (2, 2)]);
    assert!(is_called(&several, 1), "the drum is open after each");
}

#[test]
fn the_closing_line_asks_here_for_a_terminal_of_another_window_and_closes_it_there() {
    for (reply, saves) in [(Reply::Yes, 1), (Reply::No, 0)] {
        let mut several = far();
        menu_on(&mut several, Shows::Terminal(2));
        several.choose_over(&Act::Command(Command::Close));
        let question = "Save the text of terminal 2 before it closes?";
        assert_eq!(several.desk(1).question().as_deref(), Some(question));
        assert_eq!(several.desk(2).question(), None);
        several.choose_over(&Act::Answer(reply));
        several.wait_for(|several| several.windows.order().len() == 1);
        several.pass(SECOND);
        assert_eq!(several.world.calls("save"), saves, "{reply:?}");
        assert_eq!(roots(&mut several), [(1, vec![1])], "{reply:?}");
        assert!(is_called(&several, 1), "{reply:?}: the drum is open");
        assert!(!several.ended);
    }
}

#[test]
fn the_closing_line_counts_the_splits_of_a_terminal_of_another_window() {
    let mut several = two();
    several.keys_go_to(2);
    several.cmd('d');
    several.keys_go_to(1);
    several.settle();
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(2));
    // Where its main one has a split, the direction is grey.
    several.choose_over(&Act::Side(draken::sheet::Side::Split));
    assert!(is_grey(&mut several, "Right") && !is_grey(&mut several, "Up"));
    several.choose_over(&Act::Command(Command::Close));
    let question = "2 terminals close: terminal 2 with its splits. Save their text?";
    assert_eq!(several.desk(1).question().as_deref(), Some(question));
    several.press(Key::Escape, "", Mods::NONE);
    assert_eq!(roots(&mut several), [(1, vec![1]), (2, vec![2])]);
}

#[test]
fn a_split_on_a_picture_of_another_window_displays_it_there_and_splits_it() {
    let mut several = far();
    menu_on(&mut several, Shows::Terminal(2));
    several.choose_over(&Act::Command(Command::Split(Toward::Up)));
    several.pass(SECOND);
    assert_eq!(several.front(), 2, "its window came to the front");
    assert!(several.desk(1).drum().is_none(), "the drum closed");
    let cluster = several.desk(2).cluster().unwrap();
    // The new one above is selected, and has the main one below it.
    assert!(cluster.count() == 2 && cluster.is_taken(Toward::Down));
    assert_eq!(several.desk(1).cluster().unwrap().count(), 1);
}

#[test]
fn a_split_on_a_picture_of_a_hidden_one_displays_it_in_a_window_of_its_own() {
    let mut several = two_and_a_hidden_one();
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(1));
    several.choose_over(&Act::Command(Command::Split(Toward::Down)));
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(1, 3), (2, 2), (3, 1)]);
    let cluster = several.desk(3).cluster().unwrap();
    assert!(cluster.count() == 2 && cluster.is_taken(Toward::Up));
}

#[test]
fn a_line_for_a_terminal_that_its_window_has_lost_says_so() {
    let mut several = two();
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(2));
    // The second window closes its terminal while the menu is open here.
    let now = several.now;
    several.desk(2).close_front(now);
    several.choose_over(&Act::Command(Command::Save));
    let said = "It starts or closes just now: try again";
    assert_eq!(several.desk(1).notice(), Some(said));
    assert_eq!(several.world.calls("save"), 0);
}

#[test]
fn the_window_of_the_drum_stays_when_its_last_terminal_closes_from_a_picture() {
    let mut several = Several::new("");
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(1));
    several.choose_over(&Act::Command(Command::Close));
    several.pass(2 * SECOND);
    assert_eq!(roots(&mut several), [(1, Vec::new())]);
    assert!(!several.ended && is_called(&several, 1));
    assert_eq!(ring(&mut several), with_outlines(&[Shows::Front]));
    several.press(Key::Escape, "", Mods::NONE);
    several.pass(SECOND);
    assert!(several.orders.contains(&(1, Order::Away)));
}

#[test]
fn a_window_left_empty_under_the_drum_goes_when_another_one_displays_something() {
    let mut several = two();
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(1));
    several.choose_over(&Act::Command(Command::Close));
    several.pass(2 * SECOND);
    assert_eq!(roots(&mut several), [(1, Vec::new()), (2, vec![2])]);
    assert!(is_called(&several, 1), "the drum stays open");
    several.press(Key::Escape, "", Mods::NONE);
    several.wait_for(|several| several.windows.order() == [2]);
    assert_eq!(shown(&mut several), [(2, 2)]);
    let goes = |(_, order): &(usize, Order)| matches!(order, Order::Away | Order::Hide);
    assert!(!several.orders.iter().any(goes), "Draken stays in sight");
}

/// Two windows; terminal 1 in the first has a split 3 that is virtual, and the first window has the keys.
fn two_and_a_virtual_split() -> Several {
    let mut several = two();
    several.cmd('d');
    several.settle();
    several.press(Key::Char('M'), "M", SHIFTED);
    several.settle();
    let cluster = several.desk(1).cluster().unwrap();
    assert_eq!((cluster.virtuals(), cluster.places().len()), (vec![3], 1));
    several
}

/// The splits that a window shows of the terminal it displays, and which one is selected.
fn seen(several: &mut Several, window: usize) -> (Vec<u8>, Option<u8>) {
    let desk = several.desk(window);
    let places = desk.cluster().expect("a terminal").places().iter();
    (
        places.filter_map(|place| place.number()).collect(),
        desk.current(),
    )
}

#[test]
fn a_picture_of_a_terminal_in_another_window_brings_its_virtual_split_back_there() {
    let mut several = two_and_a_virtual_split();
    several.keys_go_to(2);
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(1));
    several.choose_over(&Act::Bring(3));
    several.pass(SECOND);
    assert_eq!(
        shown(&mut several),
        [(1, 1), (2, 2)],
        "each stays in its window"
    );
    assert_eq!(seen(&mut several, 1), (vec![1, 3], Some(3)));
    assert_eq!(seen(&mut several, 2), (vec![2], Some(2)));
    let front = several.front();
    assert!(several.desk(front).drum().is_none(), "the drum is closed");
    assert_eq!(several.world.calls("start_shell"), 3, "all ran on");
}

#[test]
fn a_picture_of_a_terminal_out_of_sight_displays_it_with_its_virtual_split() {
    let mut several = two_and_a_virtual_split();
    super::moving::hide(&mut several);
    several.pass(SECOND);
    assert_eq!(shown(&mut several), [(2, 2)]);
    call(&mut several);
    menu_on(&mut several, Shows::Terminal(1));
    several.choose_over(&Act::Bring(3));
    several.pass(2 * SECOND);
    let all = shown(&mut several);
    let (window, _) = *all
        .iter()
        .find(|(_, root)| *root == 1)
        .expect("it is displayed");
    assert_eq!(seen(&mut several, window), (vec![1, 3], Some(3)));
    assert_eq!(several.world.calls("start_shell"), 3, "all ran on");
}
