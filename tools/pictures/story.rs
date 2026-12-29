//! The story of the film: its scenes, in the order in which they are seen. Each says what is pressed and clicked, what
//! stands below the picture, and how long it is looked at.

use draken::desk::Order;
use draken::history::Day;

use super::*;

/// Draken with the version of this checkout, and the lines below it.
fn title(below: &str) -> String {
    let version = include_str!("../../Cargo.toml")
        .lines()
        .find_map(|line| line.strip_prefix("version = "))
        .expect("Cargo.toml has a version")
        .trim_matches('"');
    format!("Draken {version}|{below}")
}

/// The terminals of the film by the number that Draken gives them.
const CART: u8 = 1;
const PAYMENTS: u8 = 6;
const MOBILE: u8 = 9;
const ORDERS: u8 = 11;
/// The middle of the screen, where the picture in front of the drum is.
const MIDDLE: [f32; 2] = [640.0, 320.0];

pub fn draw() {
    let mut film = Film::new();
    film.drum();
    film.needs_you();
    film.team();
    film.through();
    film.history();
    film.end();
    while film.hand_on() {}
    eprintln!("film: {:.1} s", film.secs);
}

/// The scenes.
impl Film {
    /// The drum turns through every agent. The film begins when it is already there: its first picture is all that some
    /// will see of it.
    fn drum(&mut self) {
        let now = self.windows[0].table.now;
        self.windows[0].table.desk.stay_with_drum(now);
        self.windows[0].table.pass(Duration::from_millis(500));
        self.short = Short::In;
        self.caption =
            "Draken|The Mac terminal designed for working with a team of agents".to_owned();
        for _ in 0..2 {
            self.press("", Key::Char('='), "=", Mods::CMD);
        }
        self.run(0.8);
        self.roll(&Key::Down, 5, 0.3);
        self.caption = "The drum|Every agent on one wheel, live".to_owned();
        self.roll(&Key::Down, 5, 0.3);
    }

    /// An agent waits. The drum says which one, a click goes there, and it goes on.
    fn needs_you(&mut self) {
        self.begins(
            Terminal {
                window: 0,
                shell: usize::from(ORDERS) - 1,
            },
            Program::Asks,
        );
        self.caption = "Who needs you?|The drum says it. One click, and you are there".to_owned();
        self.roll_to(ORDERS, &Key::Down, 0.4);
        self.run(0.5);
        self.click_drum();
        self.run(1.0);
        self.pointer = None;
        self.keys_shown("↩");
        self.begins(
            Terminal {
                window: 0,
                shell: usize::from(ORDERS) - 1,
            },
            Program::Answered,
        );
        self.run(1.3);
    }

    /// A whole team comes from the drum, goes out of sight, and has worked on when it is back.
    fn team(&mut self) {
        self.away();
        self.run(0.3);
        self.caption =
            "A whole team, one click|Agent, reviewer, tests, server and release".to_owned();
        self.call();
        self.roll_to(CART, &Key::Up, 0.3);
        self.click_drum();
        self.run(1.6);
        self.pointer = None;
        self.caption = "Out of sight, still at work|Clear the screen. Nothing stops".to_owned();
        self.away();
        self.run(0.8);
    }

    /// One virtual terminal after the other.
    fn through(&mut self) {
        self.caption =
            "Click through them all|In from the drum, out again, on to the next".to_owned();
        for (number, way) in [(PAYMENTS, Key::Up), (MOBILE, Key::Down)] {
            self.call();
            self.roll_to(number, &way, 0.28);
            self.click_drum();
            self.run(0.8);
            self.pointer = None;
            self.away();
            self.run(0.2);
        }
    }

    /// The saved text of each day, from the menu of the drum.
    fn history(&mut self) {
        let day = |name: &str, files, bytes| Day {
            name: name.to_owned(),
            files,
            bytes,
        };
        self.windows[0].table.world.state.lock().unwrap().days = Some(vec![
            day("2026-12-20", 6, 310_000),
            day("2026-12-21", 9, 1_240_000),
            day("2026-12-22", 14, 5_800_000),
            day("2026-12-23", 11, 2_460_000),
            day("2026-12-24", 4, 96_000),
            day("2026-12-27", 17, 8_120_000),
            day("2026-12-28", 21, 9_730_000),
        ]);
        self.caption = "History|Look up any session you saved, day by day".to_owned();
        self.call();
        self.run(0.2);
        self.pointer = Some([640.0, 300.0]);
        self.glide([520.0, 260.0], 0.25);
        self.click(Button::Right);
        self.run(0.2);
        self.over_line(List::History);
        self.run(1.0);
    }

    /// Where Draken is.
    fn end(&mut self) {
        self.pointer = None;
        self.caption.clear();
        self.cuts = true;
        self.seen.clear();
        self.title = title(
            "Designed for working with a team of agents|Get it at github.com/k8nstantin/draken",
        );
        self.run(1.6);
    }

    /// The drum turns so many pictures on.
    fn roll(&mut self, way: &Key, steps: usize, secs: f32) {
        for _ in 0..steps {
            let shown = if *way == Key::Up { "↑" } else { "↓" };
            self.press(shown, way.clone(), "", Mods::NONE);
            self.run(secs);
        }
    }

    /// The drum turns until this terminal is in front.
    fn roll_to(&mut self, number: u8, way: &Key, secs: f32) {
        let is_there = |film: &Self| {
            let drum = film.windows[0].table.desk.drum();
            drum.and_then(|drum| drum.chosen()) == Some(Shows::Terminal(number))
        };
        while !is_there(self) {
            self.roll(way, 1, secs);
        }
        self.run(0.2);
    }

    /// The mouse comes to the picture in front of the drum and clicks it.
    fn click_drum(&mut self) {
        self.pointer = Some([MIDDLE[0] + 90.0, MIDDLE[1] + 110.0]);
        self.glide(MIDDLE, 0.3);
        self.click(Button::Left);
    }

    /// What is displayed goes out of sight. The desk of the tests has no windows around it, so what src/together.rs
    /// does with the order of the last window is done here.
    fn away(&mut self) {
        self.press("⌘ ⇧ M", Key::Char('M'), "M", SHIFTED);
        let table = &mut self.windows[0].table;
        assert!(table.orders.contains(&Order::PutAway), "it goes");
        table.orders.clear();
        table.desk.go_away(table.now);
        table.turn();
        self.cuts = true;
    }

    /// A click on the icon in the Dock calls the drum while nothing is displayed.
    fn call(&mut self) {
        self.keys_shown("Dock icon");
        self.windows[0].table.desk.called();
        self.windows[0].table.turn();
        self.run(0.65);
    }
}
