//! The sign after the monster at the prompt, and the keys of the glow.

use std::time::{Duration, Instant};

use draken::compose::{Scene, Strip, View, compose};
use draken::config::{Config, Effects, Kind, Sign};
use draken::frame::{Frame, Paint, Quad};
use draken::keys::{Key, Mods};
use draken::mood::Mood;
use draken::rain::Clock;
use draken::stack::Place;
use draken::stock::Stock;
use draken::store::Fonts;
use draken::theme::Colour;

use super::support::page::{LAYOUT, PRINT};
use super::support::table::{Blocks, Table};
use super::support::text::screen;

const RED: [u8; 3] = [0xff, 0x4a, 0x3d];

/// One terminal with prompts, and what a test changes of it.
struct Prompts {
    lines: &'static [&'static str],
    columns: usize,
    sign: Sign,
    mood: Mood,
    moves: bool,
    letters_level: f32,
    time: Duration,
}

impl Prompts {
    fn new(lines: &'static [&'static str]) -> Self {
        Self {
            lines,
            columns: 40,
            sign: Sign::Code,
            mood: Mood::Ready,
            moves: true,
            letters_level: 1.0,
            time: Duration::from_millis(3_500),
        }
    }

    fn frame(&self) -> Frame {
        let config = Config {
            rain: 0.0,
            sign: self.sign,
            monster_moves: self.moves,
            ..Config::default()
        };
        let shown = screen(self.columns, 12, self.lines);
        let scene = Scene {
            config: &config,
            layout: LAYOUT,
            now: Instant::now(),
            time: self.time,
            views: vec![View {
                number: 1,
                room: LAYOUT.whole(PRINT.cell),
                print: PRINT,
                calls: false,
                screen: &shown,
                edition: None,
                decode: None,
                letters: Colour::hex(0x00_ff_41),
                background: Colour::BLACK,
                letters_level: self.letters_level,
                background_level: 0.0,
                kind: Kind::Dragon,
                mood: self.mood,
                since_key: Duration::MAX,
                before: None,
            }],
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
            in_front: true,
            notice: None,
            sheets: &[],
            near: None,
        };
        let mut fonts = Blocks(Vec::new());
        fonts.set("", 1.2);
        let mut frame = Frame::default();
        compose(&scene, &mut Stock::new(300), &mut fonts, &mut frame).unwrap();
        frame
    }

    /// The letters in the cells of the arrows in this row, of this paint: where the rain is off, only a sign is
    /// painted as rain.
    fn letters(&self, row: usize, paint: Paint) -> Vec<Quad> {
        let grid = LAYOUT.whole(PRINT.cell).grid;
        let ([left, top], [right, _]) = (grid.at(8, row), grid.at(11, row));
        self.frame()
            .quads
            .iter()
            .filter(|quad| quad.paint == paint as u32)
            .filter(|quad| (left..right).contains(&quad.place[0]) && quad.place[1] == top)
            .copied()
            .collect()
    }
}

#[test]
fn the_sign_stands_where_the_arrows_were() {
    let mut prompts = Prompts::new(&["", "~ ^>>> ls"]);
    assert_eq!(prompts.letters(1, Paint::Rain).len(), 3);
    assert_eq!(
        prompts.letters(1, Paint::Letter),
        [],
        "no arrow is left under it"
    );
    prompts.sign = Sign::Arrows;
    assert_eq!(prompts.letters(1, Paint::Rain), []);
    assert_eq!(prompts.letters(1, Paint::Letter).len(), 3);
}

#[test]
fn a_failure_turns_the_sign_red() {
    let mut prompts = Prompts::new(&["", "~ ^>>> "]);
    prompts.mood = Mood::Failed;
    let letters = prompts.letters(1, Paint::Letter);
    assert_eq!(letters.len(), 3);
    assert!(letters.iter().all(|quad| quad.ink[..3] == RED));
    assert_eq!(prompts.letters(1, Paint::Rain), [], "none is mirrored");
}

#[test]
fn the_sign_fades_with_the_letters() {
    let mut prompts = Prompts::new(&["", "~ ^>>> "]);
    prompts.letters_level = 0.5;
    let solid: Vec<u8> = prompts
        .letters(1, Paint::Rain)
        .iter()
        .map(|quad| quad.ink[3])
        .collect();
    assert_eq!(solid, [128; 3]);
}

#[test]
fn prompts_gone_by_have_a_still_and_faint_sign() {
    let mut prompts = Prompts::new(&["", "~ ^>>> ls", "", "~ ^>>> "]);
    prompts.mood = Mood::Failed;
    let old = prompts.letters(1, Paint::Rain);
    assert_eq!(
        old.iter().map(|quad| quad.ink[3]).collect::<Vec<_>>(),
        [70; 3]
    );
    assert!(
        old.iter().all(|quad| quad.ink[..3] != RED),
        "only the prompt in use tells of the failure"
    );
    prompts.time += Duration::from_secs(7);
    assert_eq!(prompts.letters(1, Paint::Rain), old);
}

#[test]
fn a_sign_that_may_not_move_stands_still() {
    let mut prompts = Prompts::new(&["", "~ ^>>> "]);
    let moving = prompts.letters(1, Paint::Rain);
    prompts.time += Duration::from_millis(400);
    assert_ne!(prompts.letters(1, Paint::Rain), moving);
    prompts.moves = false;
    let still = prompts.letters(1, Paint::Rain);
    prompts.time += Duration::from_millis(12_345);
    assert_eq!(prompts.letters(1, Paint::Rain), still);
}

#[test]
fn arrows_that_are_not_whole_stay_letters() {
    for line in ["~ ^>> ", "~ ^>>x ", "~ ^>"] {
        let mut prompts = Prompts::new(Box::leak(Box::new(["", line])));
        for mood in [Mood::Ready, Mood::Working] {
            prompts.mood = mood;
            let here = prompts.letters(1, Paint::Letter).len();
            let written = line.chars().skip(3).filter(|char| *char != ' ').count();
            assert_eq!(here, written, "{line:?} {mood:?}");
            assert_eq!(prompts.letters(1, Paint::Rain), [], "{line:?} {mood:?}");
        }
    }
    // The window ends in the middle of the arrows.
    let mut narrow = Prompts::new(&["", "~ ^>>"]);
    narrow.columns = 10;
    assert_eq!(narrow.letters(1, Paint::Letter).len(), 2);
}

#[test]
fn while_a_command_runs_it_is_as_with_the_arrows() {
    for moves in [true, false] {
        let frame = |sign| {
            Prompts {
                sign,
                moves,
                mood: Mood::Working,
                ..Prompts::new(&["", "~ ^>>> cargo test"])
            }
            .frame()
        };
        let (code, arrows) = (frame(Sign::Code), frame(Sign::Arrows));
        assert_eq!(code.quads, arrows.quads, "moves: {moves}");
        assert_eq!(code.halos, arrows.halos, "moves: {moves}");
    }
}

#[test]
fn a_wrong_sign_or_glow_is_named_and_the_usual_holds() {
    let table = Table::new("sign = \"smile\"\nglow = 9\nglow_step = 0");
    let said = table.notice().unwrap();
    assert!(
        ["sign", "glow", "glow_step"]
            .iter()
            .all(|name| said.contains(name)),
        "{said}"
    );
    let config = table.desk.config();
    assert_eq!(
        (config.sign, config.glow, config.glow_step),
        (Sign::Code, 1.0, 0.25)
    );
}

fn glow(table: &mut Table, char: char) -> f32 {
    table.press(Key::Char(char), "", Mods::CMD.with(Mods::SHIFT));
    table.desk.config().glow
}

/// How solid the letters and the background of the first terminal are going to be.
fn levels(table: &Table) -> (f32, f32) {
    let look = &table.desk.terminal(1).unwrap().look;
    (look.letters_level.target(), look.background_level.target())
}

#[test]
fn the_bracket_keys_do_one_thing_each() {
    let mut table = Table::new("background_opacity = 0.5\nletters_opacity = 0.5");
    assert_eq!(glow(&mut table, ']'), 1.25);
    assert_eq!(table.notice().as_deref(), Some("Glow: 1.25"));
    assert_eq!(glow(&mut table, '['), 1.0);
    assert_eq!(levels(&table), (0.5, 0.5), "the glow is all that changed");
    table.press(Key::Char(']'), "", Mods::CMD.with(Mods::OPTION));
    assert_eq!(levels(&table), (0.6, 0.5));
    table.press(Key::Char('['), "", Mods::CMD.with(Mods::OPTION));
    assert_eq!(levels(&table), (0.5, 0.5));
    table.cmd(']');
    assert_eq!(levels(&table), (0.5, 0.4));
    table.cmd('[');
    assert_eq!(levels(&table), (0.5, 0.5));
    assert_eq!(table.desk.config().glow, 1.0);
    assert_eq!(table.sent(0), "", "none of them reaches the shell");
}

#[test]
fn the_glow_ends_at_none_and_at_three_and_is_remembered() {
    let mut table = Table::new("glow = 2.5");
    let up: Vec<f32> = (0..3).map(|_| glow(&mut table, ']')).collect();
    assert_eq!(up, [2.75, 3.0, 3.0]);
    let down: Vec<f32> = (0..13).map(|_| glow(&mut table, '[')).collect();
    assert_eq!(down[10..], [0.25, 0.0, 0.0]);
    glow(&mut table, ']');
    table.pass(Duration::from_secs(5));
    let look = table.world.state.lock().unwrap().look.clone().unwrap();
    assert!(look.contains("glow = 0.25"), "{look}");
    table.cmd('0');
    assert_eq!(table.desk.config().glow, 2.5);
}

#[test]
fn from_clean_only_more_glow_does_something() {
    let mut table = Table::new("effects = \"clean\"\nglow = 1.5");
    assert_eq!(glow(&mut table, '['), 1.5);
    assert_eq!(table.desk.config().effects, Effects::Clean);
    assert_eq!(glow(&mut table, ']'), 1.5, "as strong as it was");
    assert_eq!(table.desk.config().effects, Effects::Glow);
    assert_eq!(glow(&mut table, ']'), 1.75);
}
