//! A screen is laid out again when something it shows changed, and only then.

use std::time::{Duration, Instant};

use draken::compose::{Scene, Strip, View, compose};
use draken::config::{Config, Kind};
use draken::decode::{Decode, Rules};
use draken::frame::Frame;
use draken::look::Print;
use draken::mood::Mood;
use draken::rain::Clock;
use draken::screen::{Edition, Screen};
use draken::stack::Place;
use draken::stock::Stock;
use draken::store::{Cut, Fonts};
use draken::theme::Colour;

use super::support::page::{LAYOUT, PRINT};
use super::support::table::Blocks;
use super::support::text::screen;

const LASTS: Duration = Duration::from_millis(120); // constant: decode_ms below

/// Something that changes on a page, and how.
type Change = (&'static str, fn(&mut Page));

/// What a frame is made of here, so that a test can change one thing of it.
struct Page {
    screen: Screen,
    edition: Edition,
    letters: Colour,
    decode: Decode,
    in_front: bool,
    print: Print,
    now: Instant,
}

impl Page {
    fn new(text: &str) -> Self {
        let edition = Edition {
            program: 1,
            changes: 1,
        };
        let letters = Colour::hex(0x00_ff_41);
        Self {
            screen: screen(40, 12, &[text]),
            edition,
            letters,
            decode: Decode::default(),
            in_front: true,
            print: PRINT,
            now: Instant::now(),
        }
    }

    /// How many letters the frame shows, by their halos, which nothing else has.
    fn letters_shown(&self, stock: &mut Stock) -> usize {
        let config = Config {
            rain: 0.0,
            decode_ms: LASTS,
            ..Config::default()
        };
        let view = View {
            number: 1,
            room: LAYOUT.whole(self.print.cell),
            print: self.print,
            calls: false,
            screen: &self.screen,
            edition: Some(self.edition),
            decode: Some(&self.decode),
            letters: self.letters,
            background: Colour::BLACK,
            letters_level: 1.0,
            background_level: 0.0,
            kind: Kind::Skull,
            mood: Mood::Ready,
            since_key: Duration::MAX,
            before: None,
        };
        let scene = Scene {
            config: &config,
            layout: LAYOUT,
            now: self.now,
            time: Duration::ZERO,
            views: vec![view],
            places: vec![Place {
                number: 1,
                depth: 0.0,
                melt: 0.0,
                presence: 1.0,
            }],
            selected: Some(1),
            split: false,
            lines: Vec::new(),
            strip: Strip::default(),
            badges: Vec::new(),
            roll: None,
            own: PRINT,
            streak: None,
            rain: Clock::default(),
            idle: 0.0,
            glitch: (0.0, 0),
            in_front: self.in_front,
            notice: None,
            sheets: &[],
            near: None,
        };
        let mut fonts = Blocks(Vec::new());
        fonts.set("", 1.2);
        let mut frame = Frame::default();
        compose(&scene, stock, &mut fonts, &mut frame).unwrap();
        frame.halos.len()
    }

    /// The same page with another text that nobody told of, so that only a new layout can show it.
    fn secretly(mut self, text: &str) -> Self {
        self.screen = screen(40, 12, &[text]);
        self
    }
}

#[test]
fn a_screen_that_did_not_change_is_taken_as_it_was() {
    let mut stock = Stock::new(300);
    let page = Page::new("abc");
    assert_eq!(page.letters_shown(&mut stock), 3);
    assert_eq!(page.secretly("abcde").letters_shown(&mut stock), 3);
}

#[test]
fn whatever_it_follows_from_lays_it_out_again() {
    let changes: [Change; 7] = [
        ("the screen", |page| page.edition.changes += 1),
        ("the program", |page| page.edition.program += 1),
        ("the colour", |page| page.letters = Colour::WHITE),
        ("the app in front", |page| page.in_front = false),
        ("the size of a cell", |page| page.print.cell = [10.0, 22.0]),
        ("the size of the letters", |page| page.print.cut = Cut(160)),
        ("a letter that flickers", |page| {
            let rules = Rules {
                lasts: LASTS,
                most: 9,
                allowed: true,
            };
            page.decode.note(480, 0, &[0], page.now, rules);
        }),
    ];
    for (what, change) in changes {
        let mut stock = Stock::new(300);
        let page = Page::new("abc");
        assert_eq!(page.letters_shown(&mut stock), 3, "{what}");
        let mut page = page.secretly("abcde");
        change(&mut page);
        assert_eq!(page.letters_shown(&mut stock), 5, "{what}");
    }
}

#[test]
fn letters_that_flicker_settle_in_the_end() {
    let mut stock = Stock::new(300);
    let mut page = Page::new("abc");
    let rules = Rules {
        lasts: LASTS,
        most: 9,
        allowed: true,
    };
    page.decode.note(480, 0, &[0, 1, 2], page.now, rules);
    assert_eq!(page.letters_shown(&mut stock), 3);
    assert!(
        stock.laid[&1].source.is_none(),
        "it is for this moment only"
    );
    page.now += LASTS;
    assert_eq!(page.letters_shown(&mut stock), 3);
    assert!(stock.laid[&1].source.is_some());
}

#[test]
fn it_goes_with_the_letters_it_is_made_of() {
    let mut stock = Stock::new(300);
    let page = Page::new("abc");
    page.letters_shown(&mut stock);
    stock.empty();
    let page = page.secretly("abcde");
    assert_eq!(page.letters_shown(&mut stock), 5);
}
