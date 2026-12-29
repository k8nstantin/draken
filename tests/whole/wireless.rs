//! Go wireless: the line of the menu, the card of the phone on the called drum, and what the phone is shown.

use std::time::Duration;

use draken::commands::Command;
use draken::frame::Paint;
use draken::keys::{Key, Mods};
use draken::outside::{AirNews, AirOrder};
use draken::phone::card::State;
use draken::phone::face::Face;
use draken::phone::words::Told;
use draken::sheet::{Act, Side};
use draken::theme::Colour;
use draken::turn::Shows;

use super::called::{MIDDLE, SHIFTED};
use super::support::several::Several;
use super::support::world::Aired;

const SECOND: Duration = Duration::from_secs(1); // constant: some frames
const GO: Act = Act::Command(Command::GoWireless);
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

/// Go wireless from the menu of a terminal, and the time of the flight and of the turn.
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
        paired: Some("My phone".to_owned()),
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

#[test]
fn go_wireless_opens_the_drum_and_turns_it_to_the_card_of_the_phone() {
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
    several.pass(3 * SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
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
fn from_an_open_drum_it_turns_there_by_the_shorter_way() {
    let mut several = Several::new("");
    several.settle();
    several.press(Key::Char('D'), "D", SHIFTED);
    several.pass(2 * SECOND);
    several.over_right(MIDDLE);
    several.choose_over(&GO);
    several.pass(SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    // The first terminal is behind the card now, and a second Go wireless changes nothing but the code.
    several.press(Key::Down, "", Mods::NONE);
    assert_eq!(chosen(&mut several), Some(Shows::Terminal(1)));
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

#[test]
fn the_menu_of_a_paired_phone_shows_it_turns_it_off_and_removes_it() {
    let mut several = gone();
    tells(&mut several, [paired(true), AirNews::In]);
    let front = several.front();
    several.press(Key::Escape, "", Mods::NONE);
    several.pass(SECOND);
    let last = with(&several, |air| air.orders.last().copied());
    assert_eq!(
        last,
        Some(AirOrder::Code),
        "with a phone the drum may close"
    );
    for (line, order) in [
        (Command::WirelessOff, AirOrder::Off),
        (Command::RemovePhone, AirOrder::Remove),
    ] {
        several.right_click([100.0, 30.0]);
        several.choose(&Act::Side(Side::Phone));
        several.choose(&Act::Command(line));
        several.pass(SECOND);
        let last = with(&several, |air| air.orders.last().copied());
        assert_eq!(last, Some(order));
    }
    several.right_click([100.0, 30.0]);
    several.choose(&Act::Side(Side::Phone));
    several.choose(&GO);
    several.pass(3 * SECOND);
    assert_eq!(chosen(&mut several), Some(Shows::Phone));
    let last = with(&several, |air| air.orders.last().copied());
    assert_eq!(
        last,
        Some(AirOrder::Remove),
        "it makes no code while there is a phone"
    );
    let says = |several: &mut Several| {
        let Face::Paired { says, .. } = several.desk(front).phone() else {
            panic!("no phone");
        };
        says.clone()
    };
    assert_eq!(says(&mut several), "Connected");
    tells(&mut several, [AirNews::Out]);
    assert_eq!(says(&mut several), "Not here now");
    tells(&mut several, [AirNews::Fails("No Wi-Fi".to_owned())]);
    assert_eq!(says(&mut several), "No Wi-Fi");
    tells(&mut several, [AirNews::Listens, paired(false)]);
    assert_eq!(says(&mut several), "Wireless is off");
    tells(
        &mut several,
        [AirNews::Kept {
            paired: None,
            is_on: false,
        }],
    );
    assert_ne!(chosen(&mut several), Some(Shows::Phone), "the card is gone");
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
    tells(&mut several, [paired(true), AirNews::In]);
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
    tells(&mut several, [AirNews::Out]);
    let count = with(&several, |air| air.shown.len());
    several.show(0, &["● Later."]);
    several.pass(2 * SECOND);
    assert_eq!(with(&several, |air| air.shown.len()), count);
}
