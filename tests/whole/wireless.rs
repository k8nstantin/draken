//! Control remotely: the line of the menu, the card of the phone on the called drum, and what the phone is shown.

use std::time::Duration;

use draken::commands::Command;
use draken::frame::Paint;
use draken::keys::{Key, Mods};
use draken::mouse::Button;
use draken::outside::AirNews;
use draken::pace::Seen;
use draken::phone::card::State;
use draken::phone::face::Face;
use draken::phone::order::AirOrder;
use draken::phone::told::Told;
use draken::sheet::Act;
use draken::theme::Colour;
use draken::turn::{Shows, Stage, Zoom};

use super::called::{MIDDLE, SHIFTED};
use super::support::several::Several;
use super::support::world::Aired;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
const GO: Act = Act::Command(Command::ControlRemotely);
/// What the paint of a quad has more when it does not shine: a light would blur the squares.
const NO_SHINE: u32 = 256;
/// Letters as the talk gives them.
const LETTERS: &str =
    "https://k8nstantin.github.io/draken/phone/#1:10.0.0.7:47365:mac.local:AAAA:BBBB";

fn chosen(several: &mut Several) -> Option<Shows> {
    let front = several.front();
    let desk = several.desk(front);
    desk.drum().and_then(|drum| drum.chosen())
}

fn tells(several: &mut Several, news: impl IntoIterator<Item = AirNews>) {
    several.world.air().lock().unwrap().news.extend(news);
    several.pass(SECOND);
}

fn with<T>(several: &Several, does: impl FnOnce(&mut Aired) -> T) -> T {
    does(&mut several.world.air().lock().unwrap())
}

fn airs(several: &Several) -> usize {
    several.world.state.lock().unwrap().airs.len()
}

/// Control remotely from the menu of a terminal, and the time of the flight and of the spin.
fn gone() -> Several {
    let mut several = Several::new("");
    several.settle();
    several.right_click([100.0, 30.0]);
    several.choose(&GO);
    several.pass(3 * SECOND);
    several
}

fn paired(is_on: bool) -> AirNews {
    AirNews::Kept {
        phones: vec![(1, "My phone".to_owned())],
        is_on,
    }
}

#[test]
fn draken_asks_once_what_was_kept_and_then_nothing_runs() {
    let mut several = Several::new("");
    several.settle();
    several.pass(3 * SECOND);
    assert_eq!(airs(&several), 1);
    assert_eq!(with(&several, |air| air.orders.clone()), [AirOrder::AsKept]);
    assert!(with(&several, |air| air.has_ended && air.shown.is_empty()));
    let limits = with(&several, |air| air.limits.clone()).unwrap();
    assert_eq!((limits.port, limits.interface.as_str()), (47_365, "en0"));
}

/// How far the card of the phone is from the middle of the drum, in pictures.
fn away(several: &mut Several) -> Option<f32> {
    let (front, now) = (several.front(), several.now);
    let desk = several.desk(front);
    let stage = Stage {
        screen: [1_920.0, 1_080.0],
        zoom: Zoom::default(),
        middle: [960.0, 540.0],
    };
    let cards = desk.drum()?.cards(&stage, now);
    let card = cards.iter().find(|card| card.shows == Shows::Phone)?;
    Some(card.away)
}

#[test]
fn control_remotely_opens_the_drum_and_spins_it_to_the_card_of_the_phone() {
    let mut several = Several::new("");
    several.settle();
    several.right_click([100.0, 30.0]);
    several.choose(&GO);
    several.pass(SECOND / 2);
    assert_eq!(
        chosen(&mut several),
        Some(Shows::Front),
        "it flies in with its front"
    );
    several.pass(SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    assert_ne!(away(&mut several), Some(0.0), "it is on its way");
    several.pass(SECOND * 5 / 4);
    assert_eq!(away(&mut several), Some(0.0));
    assert_eq!(airs(&several), 2, "the first one had ended");
    assert_eq!(with(&several, |air| air.orders.clone()), [AirOrder::Code]);
    several.press(Key::Up, "", Mods::NONE);
    assert_eq!(
        chosen(&mut several),
        Some(Shows::Front),
        "it is right after the front"
    );
}

#[test]
fn from_a_called_drum_it_spins_at_once() {
    let mut several = Several::new("");
    several.settle();
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
    several.over_right(MIDDLE);
    several.choose_over(&GO);
    several.pass(SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    assert_ne!(away(&mut several), Some(0.0), "all the way round");
    several.pass(SECOND / 2);
    assert_eq!(away(&mut several), Some(0.0));
    // The first terminal is behind the card now.
    several.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&mut several), Some(Shows::Terminal(1)));
}

#[test]
fn a_drum_without_its_front_closes_and_the_called_one_opens() {
    let mut several = Several::new("");
    several.settle();
    several.cmd('t');
    several.settle();
    several.press(Key::Char('j'), "j", Mods::CMD);
    several.pass(SECOND);
    several.over_right(MIDDLE);
    several.choose_over(&GO);
    several.pass(3 * SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    let front = several.front();
    assert!(several.desk(front).drum().unwrap().is_called());
}

#[test]
fn a_key_the_wheel_and_a_press_end_the_spin_at_the_card() {
    type Touch = fn(&mut Several);
    let touches: [(&str, Touch); 3] = [
        ("a key", |several| {
            several.press(Key::Down, "", Mods::NONE);
        }),
        ("the wheel", |several| {
            for _ in 0..4 {
                several.wheel(-60.0);
                several.pass(Duration::from_millis(150));
            }
        }),
        ("a press", |several| several.over_press([5.0, 5.0])),
    ];
    for (what, touch) in touches {
        let mut several = Several::new("");
        several.settle();
        several.right_click([100.0, 30.0]);
        several.choose(&GO);
        several.pass(SECOND * 3 / 2);
        assert_ne!(away(&mut several), Some(0.0), "{what}: it is on its way");
        touch(&mut several);
        assert_eq!(chosen(&mut several), Some(Shows::Phone), "{what}");
        assert_eq!(away(&mut several), Some(0.0), "{what}");
    }
}

#[test]
fn with_the_animations_of_the_mac_off_the_card_is_there_at_once() {
    let mut several = Several::new("");
    several.settle();
    several.world.state.lock().unwrap().is_calm = true;
    several.right_click([100.0, 30.0]);
    several.choose(&GO);
    several.turn();
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    assert_eq!(away(&mut several), Some(0.0));
}

#[test]
fn a_drum_with_a_code_stays_whatever_is_clicked_and_closes_by_a_key() {
    let mut several = gone();
    tells(&mut several, [AirNews::Code(Told(LETTERS.to_owned()))]);
    let front = several.front();
    several.over_press([5.0, 5.0]);
    let now = several.now;
    several
        .desk(front)
        .mouse_pressed(Button::Left, Mods::NONE, now);
    several.windows.seen(front, Seen::Behind, now);
    several.pass(SECOND);
    several.windows.seen(front, Seen::InFront, several.now);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    let orders = with(&several, |air| air.orders.clone());
    assert_eq!(orders, [AirOrder::Code], "and so does the code");
    several.press(Key::Escape, "", Mods::NONE);
    several.pass(SECOND);
    assert_eq!(chosen(&mut several), None);
    let last = with(&several, |air| air.orders.last().copied());
    assert_eq!(last, Some(AirOrder::NoCode));
    // Without a code a press beside the pictures closes the drum, as ever.
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
    several.over_press([5.0, 5.0]);
    assert_eq!(chosen(&mut several), None);
}

#[test]
fn the_card_shows_the_code_as_whole_dark_squares_on_white() {
    let mut several = gone();
    tells(
        &mut several,
        [AirNews::Listens, AirNews::Code(Told(LETTERS.to_owned()))],
    );
    let front = several.front();
    let frame = several.over_frame(front);
    let plain = |colour: Colour| {
        let quads = frame.quads.iter();
        let of = move |quad: &&draken::frame::Quad| {
            quad.ink == [colour.red, colour.green, colour.blue, u8::MAX]
                && quad.paint == Paint::Always as u32 + NO_SHINE
        };
        quads.filter(of).map(|quad| quad.place).collect::<Vec<_>>()
    };
    let white = plain(Colour::WHITE);
    let ground = white.iter().find(|place| place[2] > 100.0).unwrap();
    assert!(
        (ground[2] - ground[3]).abs() < f32::EPSILON,
        "a square: {ground:?}"
    );
    let qr = draken::phone::face::Qr::of(LETTERS).unwrap();
    let module = ground[2] / (qr.side + 8) as f32;
    assert!(module >= 3.0 && module.fract() == 0.0, "{module}");
    let dark: Vec<_> = plain(Colour::BLACK)
        .into_iter()
        .filter(|place| place[3] == module)
        .collect();
    assert_eq!(dark.len(), qr.runs().len());
    assert!(
        dark.iter().flatten().all(|side| side.fract() == 0.0),
        "whole pixels"
    );
}

#[test]
fn after_a_while_the_card_says_what_may_be_in_the_way() {
    let mut several = gone();
    let front = several.front();
    tells(
        &mut several,
        [AirNews::Listens, AirNews::Code(Told(LETTERS.to_owned()))],
    );
    several.pass(17 * SECOND);
    assert!(matches!(several.desk(front).phone(), Face::Code(_)));
    // Nothing else happens, and it is turned at the time of the hint all the same.
    several.pass(5 * SECOND);
    assert!(matches!(several.desk(front).phone(), Face::Hint(_)));
    several.press(Key::Return, "\r", Mods::NONE);
    several.pass(SECOND);
    let orders = with(&several, |air| air.orders.clone());
    assert_eq!(orders, [AirOrder::Code], "the code that is shown stays");
}

#[test]
fn a_code_goes_when_the_drum_closes_and_a_new_one_comes_by_a_click() {
    let mut several = gone();
    tells(
        &mut several,
        [AirNews::Code(Told(LETTERS.to_owned())), AirNews::CodeOver],
    );
    several.press(Key::Return, "\r", Mods::NONE);
    several.pass(SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone), "the drum stays");
    let orders = with(&several, |air| air.orders.clone());
    assert_eq!(orders, [AirOrder::Code, AirOrder::Code]);
    several.press(Key::Escape, "", Mods::NONE);
    several.pass(SECOND);
    let last = with(&several, |air| air.orders.last().copied());
    assert_eq!(last, Some(AirOrder::NoCode));
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
    several.press(Key::Down, "", Mods::NONE);
    assert_eq!(
        chosen(&mut several),
        Some(Shows::Terminal(1)),
        "the card is gone"
    );
}

#[test]
fn an_order_that_comes_as_the_talk_ends_is_not_lost() {
    let mut several = gone();
    tells(
        &mut several,
        [AirNews::Code(Told(LETTERS.to_owned())), AirNews::CodeOver],
    );
    several.press(Key::Return, "\r", Mods::NONE);
    // It ended before it heard of the order.
    with(&several, |air| air.has_ended = true);
    several.pass(SECOND);
    assert_eq!(airs(&several), 3);
    assert_eq!(with(&several, |air| air.orders.clone()), [AirOrder::Code]);
}

fn says(several: &mut Several) -> String {
    let front = several.front();
    let Face::Paired { first, says } = several.desk(front).phone() else {
        panic!("no phone");
    };
    format!("{first}: {says}")
}

fn new_one(id: u32, name: &str) -> AirNews {
    let name = name.to_owned();
    AirNews::Paired { id, name }
}

#[test]
fn two_seconds_after_the_phone_has_come_the_drum_closes() {
    let mut several = gone();
    tells(
        &mut several,
        [AirNews::Listens, AirNews::Code(Told(LETTERS.to_owned()))],
    );
    let news = [new_one(1, "My phone"), AirNews::In(1)];
    several.world.air().lock().unwrap().news.extend(news);
    several.pass(Duration::from_millis(1_900));
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    assert_eq!(says(&mut several), "My phone: Connected");
    several.pass(Duration::from_millis(200));
    assert_eq!(chosen(&mut several), None);
    // The card stays on the drum, and that one does not close by itself.
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
    several.press(Key::Down, "", Mods::NONE);
    several.pass(5 * SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    // One that has been turned away from the card is left alone.
    let mut several = gone();
    several.press(Key::Down, "", Mods::NONE);
    tells(&mut several, [new_one(1, "My phone"), AirNews::In(1)]);
    several.pass(5 * SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Terminal(1)));
}

#[test]
fn with_a_phone_paired_there_is_a_new_code_and_another_one_comes_beside_it() {
    let mut several = gone();
    tells(&mut several, [new_one(1, "My phone"), AirNews::In(1)]);
    several.pass(2 * SECOND);
    several.right_click([100.0, 30.0]);
    several.choose(&GO);
    several.pass(3 * SECOND);
    let last = with(&several, |air| air.orders.last().copied());
    assert_eq!(last, Some(AirOrder::Code), "a new one each time");
    tells(&mut several, [AirNews::Code(Told(LETTERS.to_owned()))]);
    let front = several.front();
    // The first one leaves and comes back meanwhile: the code stays.
    tells(&mut several, [AirNews::Out(1), AirNews::In(1)]);
    assert!(matches!(several.desk(front).phone(), Face::Code(_)));
    tells(&mut several, [new_one(2, "My tablet"), AirNews::In(2)]);
    assert_eq!(says(&mut several), "My tablet: Connected");
    several.pass(2 * SECOND);
    assert_eq!(chosen(&mut several), None);
    assert_eq!(
        says(&mut several),
        "2 of 2 connected: My phone, My tablet",
        "both are in"
    );
    tells(&mut several, [AirNews::Out(1)]);
    assert_eq!(says(&mut several), "1 of 2 connected: My tablet");
    tells(&mut several, [AirNews::Out(2)]);
    assert_eq!(says(&mut several), "2 devices: None here now");
    // One is removed from the menu, by its name.
    several.right_click([100.0, 30.0]);
    several.choose(&Act::Command(Command::Wireless(AirOrder::Remove(2))));
    several.pass(SECOND);
    let last = with(&several, |air| air.orders.last().copied());
    assert_eq!(last, Some(AirOrder::Remove(2)));
    tells(&mut several, [paired(true)]);
    assert_eq!(says(&mut several), "My phone: Not here now");
}

#[test]
fn with_as_many_paired_as_may_be_the_card_says_so_and_the_drum_closes_by_a_click() {
    let mut several = gone();
    tells(&mut several, [AirNews::Full(16)]);
    assert_eq!(
        says(&mut several),
        "16 are paired, which is the most: Remove one in the menu first"
    );
    several.over_press([5.0, 5.0]);
    assert_eq!(chosen(&mut several), None);
}

#[test]
fn a_paired_phone_is_told_on_its_card_and_is_turned_off_and_removed_from_the_menu() {
    let mut several = gone();
    tells(&mut several, [new_one(1, "My phone"), AirNews::In(1)]);
    several.pass(2 * SECOND);
    let front = several.front();
    assert_eq!(says(&mut several), "My phone: Connected");
    tells(&mut several, [AirNews::Out(1)]);
    assert_eq!(says(&mut several), "My phone: Not here now");
    tells(&mut several, [AirNews::Fails("No Wi-Fi".to_owned())]);
    assert_eq!(says(&mut several), "My phone: No Wi-Fi");
    tells(&mut several, [AirNews::Listens]);
    for (line, order) in [
        (Command::Wireless(AirOrder::Off), AirOrder::Off),
        (Command::Wireless(AirOrder::Remove(1)), AirOrder::Remove(1)),
    ] {
        several.right_click([100.0, 30.0]);
        several.choose(&Act::Command(line));
        several.pass(SECOND);
        let last = with(&several, |air| air.orders.last().copied());
        assert_eq!(last, Some(order));
    }
    tells(&mut several, [paired(false)]);
    assert_eq!(says(&mut several), "My phone: Wireless is off");
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
    several.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    let gone = AirNews::Kept {
        phones: Vec::new(),
        is_on: false,
    };
    tells(&mut several, [gone]);
    assert_eq!(*several.desk(front).phone(), Face::None);
    assert_ne!(chosen(&mut several), Some(Shows::Phone), "the card is gone");
}

#[test]
fn turning_it_off_throws_a_code_away_that_is_shown() {
    let mut several = gone();
    let code = AirNews::Code(Told(LETTERS.to_owned()));
    tells(&mut several, [paired(true), code]);
    several.over_right(MIDDLE);
    several.choose_over(&Act::Command(Command::Wireless(AirOrder::Off)));
    tells(&mut several, [paired(false)]);
    assert_eq!(says(&mut several), "My phone: Wireless is off");
}

#[test]
fn the_phone_is_shown_every_terminal_and_only_what_is_new() {
    let mut several = Several::new("");
    several.settle();
    several.cmd('n');
    several.settle();
    several.show(0, &["● It works.", "  22 passed"]);
    several.right_click([100.0, 30.0]);
    several.choose(&GO);
    tells(&mut several, [paired(true), AirNews::In(1)]);
    let shown = with(&several, |air| air.shown.last().cloned()).unwrap();
    let ids: Vec<u8> = shown.cards.iter().map(|card| card.id).collect();
    assert_eq!(ids, [1, 2], "of both windows");
    assert_eq!(shown.cards[0].said, "It works.");
    assert_eq!(shown.cards[0].last, ["  22 passed"]);
    assert_eq!(shown.cards[0].parts[0].state, State::Quiet);
    several.show(0, &["● Shall I go on?"]);
    several.pass(SECOND);
    let shown = with(&several, |air| air.shown.last().cloned()).unwrap();
    assert_eq!(shown.cards[0].said, "Shall I go on?");
    // With the phone away nothing is put together.
    tells(&mut several, [AirNews::Out(1)]);
    let count = with(&several, |air| air.shown.len());
    several.show(0, &["● Later."]);
    several.pass(2 * SECOND);
    assert_eq!(with(&several, |air| air.shown.len()), count);
}
