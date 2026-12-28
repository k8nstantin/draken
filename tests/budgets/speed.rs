//! Each budget, measured. The numbers are printed, so that they can be compared from one time to the next.

use std::io::Write;
use std::time::{Duration, Instant};

use draken::cluster::Toward;
use draken::commands::Command;
use draken::desk::Comes;
use draken::keys::{Key, Mods, Press};
use draken::mouse::Button;
use draken::prompt::MARK;
use draken::sheet::{Act, Shows, Side};

use super::live::{Live, SCREEN, memory};

/// Fills the screen with coloured text, the last rows of it behind monsters and signs, then echoes what is typed.
const FULL: &str = r#"i=0; while [ $i -lt 95 ]; do
printf '\033[3%dm%s\033[1;3%dm%s\033[0m%s\n' $((i%8)) "$(printf 'The quick brown fox jumps %.0s' 1 2 3 4)" $((i%7)) "$(printf 'over_the lazy {dog} [%.0s' 1 2 3 4)" "$(printf '0123456789 abcdefghij %.0s' 1 2 3 4)"
i=$((i+1)); done; i=0; while [ $i -lt 9 ]; do printf '~ \364\217\202\240     >>> %s\n' "$(printf 'The quick brown fox jumps %.0s' 1 2 3 4 5 6 7 8 9 10)"; i=$((i+1)); done
echo ready; printf '~ \364\217\202\240     >>> '; exec cat"#;

fn report(what: &str, value: impl std::fmt::Display) {
    writeln!(std::io::stderr(), "BUDGET {what}: {value}").unwrap();
}

/// The middle value and the one that 95 of 100 stay under.
fn middle_and_most(mut values: Vec<Duration>) -> (Duration, Duration) {
    values.sort();
    (values[values.len() / 2], values[values.len() * 95 / 100])
}

/// The least of some rounds. Other programs take cores and the chip away from this one, and a round they disturb says
/// more about them; what Draken itself needs shows in the round they disturb least.
fn least(rounds: &[Duration]) -> Duration {
    rounds.iter().copied().min().unwrap()
}

#[test]
fn a_frame_of_three_full_terminals_is_cheap() {
    let mut live = Live::new(
        "frame",
        FULL,
        // Without an edge: that is the most a window can show.
        "effects = \"full\"\nglow = 3.0\nrain = 1.0\nbackground_opacity = 0.3\nedge_points = 0.0",
    );
    live.desk.command(Command::NewTerminal, Instant::now());
    live.desk.command(Command::NewTerminal, Instant::now());
    live.run_until("the text", |live| {
        live.shows("ready") && live.desk.settled()
    });
    let screen = &live.desk.terminal(3).unwrap().screen;
    report("cells", format!("{} x {}", screen.columns, screen.rows));
    // 5120 x 2880 at 14 pt, less the margins and the strip.
    assert!(screen.columns * screen.rows > 24_000);
    let monsters = screen.cells.iter().filter(|cell| cell.char == MARK).count();
    assert_eq!(monsters, 10);
    assert_cheap(&mut live);
}

#[test]
fn a_frame_of_four_splits_with_rain_fire_and_the_panel_is_cheap() {
    let mut live = Live::new(
        "splits",
        FULL,
        "effects = \"full\"\nglow = 3.0\nrain = 1.0\nbackground_opacity = 0.3\nfire_width = 12",
    );
    for smaller in 0..3 {
        live.run_until("the text", |live| {
            live.desk.settled() && live.shows("ready")
        });
        live.desk
            .command(Command::Split(Toward::Right), Instant::now());
        for _ in 0..smaller {
            live.desk.command(Command::Smaller, Instant::now());
        }
    }
    live.run_until("the text", |live| {
        live.desk.settled() && live.shows("ready")
    });
    let sizes: Vec<f32> = (1..=4)
        .map(|number| live.desk.terminal(number).unwrap().print.points)
        .collect();
    assert_eq!(sizes, [14.0, 14.0, 13.0, 11.0]);
    live.desk.command(Command::Settings, Instant::now());
    assert_eq!(
        (
            live.desk.cluster().unwrap().count(),
            live.desk.sheets().len()
        ),
        (4, 1)
    );
    assert_cheap(&mut live);
}

/// So many splits, one after the other in these directions, each with its text.
fn split_all(live: &mut Live, ways: &[Toward]) {
    for toward in ways {
        live.desk.command(Command::Split(*toward), Instant::now());
        live.run_until("a split", |live| live.desk.settled());
    }
}

/// Every terminal there is has its text.
fn run_until_all_full(live: &mut Live) {
    // Those that are not seen are copied only when they are drawn: each is looked at once.
    for number in (1..=u8::MAX).rev() {
        if live.desk.terminal(number).is_some() {
            live.desk.select(number);
            let shows = move |live: &Live| {
                let one = live.desk.terminal(number).unwrap();
                one.screen.cells.iter().any(|cell| cell.char == MARK)
            };
            live.run_until("the text", shows);
        }
    }
}

const EVERYTHING: &str = "effects = \"full\"\nglow = 3.0\nrain = 1.0\nbackground_opacity = 0.3";

#[test]
fn nine_places_in_view_and_a_view_that_slides_are_cheap() {
    use Toward::{Down, Left, Right};
    // A ninth of the screen each, with the room of the edge around them.
    let mut live = Live::sized("nine", FULL, EVERYTHING, [1_680, 930]);
    split_all(
        &mut live,
        &[Right, Right, Down, Left, Left, Down, Right, Right],
    );
    run_until_all_full(&mut live);
    let cluster = live.desk.cluster().unwrap();
    assert_eq!(cluster.places().len(), 9);
    let [wide, high] = live.desk.layout().window;
    assert!(
        wide <= 5_120.0 && high <= 2_880.0 && wide * high > 13_000_000.0,
        "{wide} {high}"
    );
    report("nine places", format!("{wide} x {high}"));
    assert_cheap(&mut live);
    // A fourth column has no room: the view slides from one end to the other. The third one stands at the right end.
    live.desk.select(3);
    split_all(&mut live, &[Right]);
    run_until_all_full(&mut live);
    let rounds: Vec<Duration> = (0..3)
        .map(|_| middle_and_most(slides(&mut live)).0)
        .collect();
    report("a slide, the middle of each round", format!("{rounds:?}"));
    assert!(least(&rounds) <= Duration::from_millis(4), "{rounds:?}");
}

#[test]
fn a_trade_of_two_clusters_of_nine_places_is_there_within_a_frame() {
    use Toward::{Down, Left, Right};
    let mut one = Live::sized("trade", FULL, EVERYTHING, [1_680, 930]);
    let mut other = one.another();
    for live in [&mut one, &mut other] {
        live.run_until("the first one", |live| live.desk.settled());
        split_all(live, &[Right, Right, Down, Left, Left, Down, Right, Right]);
        run_until_all_full(live);
        assert_eq!(live.desk.cluster().unwrap().places().len(), 9);
    }
    let mut took = Vec::new();
    for _ in 0..30 {
        for live in [&one, &other] {
            live.chip.borrow().wait();
        }
        let before = [&one, &other].map(|live| live.handed.borrow().len());
        let start = Instant::now();
        let hand_over = |live: &mut Live| {
            let root = live.desk.shows_root().unwrap();
            live.desk.hand_over(root).unwrap()
        };
        let (going, coming) = (hand_over(&mut one), hand_over(&mut other));
        one.desk.receive(coming, Comes::InFront);
        other.desk.receive(going, Comes::InFront);
        let trading = start.elapsed();
        let turning = one.turn() + other.turn();
        let after = [&one, &other].map(|live| live.handed.borrow().len());
        if after
            .iter()
            .zip(before)
            .all(|(after, before)| *after > before)
        {
            took.push(trading + turning);
        }
    }
    assert!(took.len() >= 10, "{} trades with both pictures", took.len());
    let (middle, most) = middle_and_most(took);
    report("a trade, middle and most", format!("{middle:?} {most:?}"));
    // constant: one frame of a screen with 60 a second, for both windows together
    assert!(middle <= Duration::from_micros(16_600), "{middle:?}");
}

/// What the main thread did for each slide from one end of ten places to the other, with the frame that shows it.
fn slides(live: &mut Live) -> Vec<Duration> {
    let mut work = Vec::new();
    for round in 0..30_u8 {
        let number = if round % 2 == 0 { 1 } else { 10 };
        live.chip.borrow().wait();
        let before = live.handed.borrow().len();
        let start = Instant::now();
        live.desk.select(number);
        let selecting = start.elapsed();
        let turning = live.turn();
        assert_eq!(live.desk.current(), Some(number));
        if live.handed.borrow().len() > before {
            work.push(selecting + turning);
        }
    }
    work
}

/// So many terminals, each with four splits around it, all full of text.
fn full_clusters(name: &str, count: usize) -> Live {
    use Toward::{Down, Left, Right};
    let mut live = Live::sized(name, FULL, EVERYTHING, [1_680, 930]);
    for terminal in 0..count {
        if terminal > 0 {
            live.desk.command(Command::NewTerminal, Instant::now());
            live.run_until("a terminal", |live| live.desk.settled());
        }
        split_all(&mut live, &[Right, Down, Left, Down]);
    }
    run_until_all_full(&mut live);
    live
}

/// What the main thread did for each frame of one flight of the called drum, which is closed again after it.
fn flight_frames(live: &mut Live) -> Vec<Duration> {
    let escape = Press {
        key: Key::Escape,
        typed: String::new(),
        mods: Mods::NONE,
    };
    live.desk.command(Command::CallDrum, Instant::now());
    let flies = |live: &Live| {
        let drum = live.desk.drum();
        drum.is_some_and(|drum| drum.flies(Instant::now()))
    };
    let mut work = Vec::new();
    while flies(live) {
        let before = live.over_handed.borrow().len();
        let took = live.turn();
        if live.over_handed.borrow().len() > before {
            live.wait_over();
            work.push(took);
        }
    }
    live.desk.key(&escape, Instant::now());
    live.turn();
    work
}

#[test]
fn the_called_drum_with_seven_pictures_is_cheap_in_flight_and_at_rest() {
    // The front and six terminals: seven pictures are seen, and 25 of their 30 small screens have their text.
    let mut live = full_clusters("called", 6);
    let flights: Vec<Vec<Duration>> = (0..5).map(|_| flight_frames(&mut live)).collect();
    // The chip is measured in flights of their own: measuring it holds the main thread up.
    *live.over_work.borrow_mut() = Some(Vec::new());
    for _ in 0..2 {
        flight_frames(&mut live);
    }
    let chip = live.over_work.take().unwrap();
    let counts: Vec<usize> = flights.iter().map(Vec::len).collect();
    let rounds: Vec<Duration> = flights
        .into_iter()
        .map(|frames| middle_and_most(frames).0)
        .collect();
    report(
        "the called drum in flight, one frame, the middle of each flight",
        format!("{rounds:?} of {counts:?} frames"),
    );
    report(
        "the called drum in flight, graphics chip, least",
        format!("{:?}", least(&chip)),
    );
    assert!(counts.iter().all(|count| *count >= 30), "{counts:?}");
    assert!(least(&chip) <= Duration::from_millis(8), "{chip:?}");
    // At rest it turns as the drums of the terminals do.
    live.desk.command(Command::CallDrum, Instant::now());
    live.run_until("the end of the flight", |live| {
        let drum = live.desk.drum();
        drum.is_some_and(|drum| !drum.flies(Instant::now()))
    });
    assert_drum_cheap(&mut live, "the called drum at rest");
}

#[test]
fn the_drum_with_25_small_screens_is_cheap() {
    let mut live = full_clusters("drum", 5);
    live.desk.command(Command::TurnTerminals, Instant::now());
    live.run_until("the drum", |live| live.over_handed.borrow().len() > 5);
    assert_drum_cheap(&mut live, "the drum");
    let larger = Press {
        key: Key::Char('+'),
        typed: "+".to_owned(),
        mods: Mods::CMD,
    };
    for _ in 0..9 {
        live.desk.key(&larger, Instant::now());
    }
    assert_drum_cheap(&mut live, "the largest drum");
}

fn assert_drum_cheap(live: &mut Live, name: &str) {
    assert_over_cheap(live, name, &turn_drum);
}

/// The frames of the window over the screen take the main thread and the chip no longer than they may. Something
/// changes before each of them: `change` is told how many came so far.
fn assert_over_cheap(live: &mut Live, name: &str, change: &dyn Fn(&mut Live, usize)) {
    let rounds: Vec<Duration> = (0..5)
        .map(|_| middle_and_most(over_frames(live, 50, change)).0)
        .collect();
    report(
        &format!("{name}, one frame, the middle of each round"),
        format!("{rounds:?}"),
    );
    *live.over_work.borrow_mut() = Some(Vec::new());
    while live.over_work.borrow().as_ref().unwrap().len() < 60 {
        over_frames(live, 1, change);
    }
    let chip = live.over_work.take().unwrap();
    report(
        &format!("{name}, graphics chip, least"),
        format!("{:?}", least(&chip)),
    );
    assert!(least(&rounds) <= Duration::from_millis(4), "{rounds:?}");
    assert!(least(&chip) <= Duration::from_millis(8), "{chip:?}");
}

/// The drum turns on by one picture.
fn turn_drum(live: &mut Live, _: usize) {
    let next = Press {
        key: Key::Down,
        typed: String::new(),
        mods: Mods::CMD,
    };
    live.desk.key(&next, Instant::now());
}

/// What the main thread did for each of so many frames of the window over the screen.
fn over_frames(live: &mut Live, count: usize, change: &dyn Fn(&mut Live, usize)) -> Vec<Duration> {
    let mut work = Vec::with_capacity(count);
    let mut tries = 0;
    while work.len() < count {
        let before = live.over_handed.borrow().len();
        change(live, tries);
        tries += 1;
        assert!(tries < 1_000 * (count + 1), "no frame of the drum comes");
        let took = live.turn();
        if live.over_handed.borrow().len() > before {
            live.wait_over();
            work.push(took);
        }
    }
    work
}

/// The middle of the piece of the topmost sheet that does this.
fn place_of(live: &Live, act: &Act) -> [f32; 2] {
    let sheets = live.desk.sheets();
    let pieces = &sheets.last().expect("a sheet").pieces;
    let piece = pieces.iter().find(|one| one.act.as_ref() == Some(act));
    let [left, top, wide, high] = piece.unwrap_or_else(|| panic!("no {act:?}")).place;
    [left + wide / 2.0, top + high / 2.0]
}

/// The lines of the list of the saved text that are in sight: the folder and its days.
fn days_in_sight(live: &Live) -> Vec<Act> {
    let sheets = live.desk.sheets();
    let pieces = sheets.last().into_iter().flat_map(|sheet| &sheet.pieces);
    let mut days: Vec<Act> = pieces
        .filter_map(|one| one.act.clone())
        .filter(|act| matches!(act, Act::Folder(_)))
        .collect();
    days.dedup();
    days
}

#[test]
fn the_drum_at_rest_with_the_menu_and_a_history_of_400_days_is_cheap() {
    // The front and six terminals: seven pictures. Over them the menu, and its list of the saved text, which is as
    // high as the screen.
    let mut live = full_clusters("history", 6);
    live.save_days(400);
    live.desk.command(Command::CallDrum, Instant::now());
    live.run_until("the end of the flight", |live| {
        let drum = live.desk.drum();
        drum.is_some_and(|drum| !drum.flies(Instant::now()))
    });
    let middle = SCREEN.map(|side| draken::units::measure(side as usize) / 2.0);
    live.desk
        .over_pressed(middle, Button::Right, Instant::now());
    live.run_until("the menu", |live| !live.desk.sheets().is_empty());
    let history = place_of(&live, &Act::Side(Side::History));
    live.desk.over_moved(history, Instant::now());
    live.run_until("the folder", |live| days_in_sight(live).len() > 30);
    let days = days_in_sight(&live);
    report("lines of the saved text in sight", days.len());
    let first = live.desk.sheets();
    let said = first
        .last()
        .unwrap()
        .pieces
        .iter()
        .find_map(|one| match &one.shows {
            Shows::Text(text, _) if text.starts_with("400 days") => Some(text.clone()),
            _ => None,
        });
    assert!(said.is_some(), "the folder counts all of them");
    // The mouse goes from line to line of the list: each frame has the drum, the menu and the list.
    let places: Vec<[f32; 2]> = days.iter().map(|day| place_of(&live, day)).collect();
    let over_lines = move |live: &mut Live, tries: usize| {
        let at = places[tries % places.len()];
        live.desk.over_moved(at, Instant::now());
    };
    assert_over_cheap(
        &mut live,
        "the drum with the menu and 400 days",
        &over_lines,
    );
}

#[test]
fn a_frame_of_a_terminal_with_the_menu_is_cheap() {
    let mut live = Live::new("menu", FULL, EVERYTHING);
    live.run_until("the text", |live| {
        live.shows("ready") && live.desk.settled()
    });
    let now = Instant::now();
    live.desk.mouse_moved([400.0, 300.0], Mods::NONE, now);
    live.desk.mouse_pressed(Button::Right, Mods::NONE, now);
    live.desk.mouse_released(Button::Right, Mods::NONE, now);
    live.run_until("the menu", |live| !live.desk.sheets().is_empty());
    // The mouse goes from line to line: each frame has the terminal, its rain and the menu with a lit line.
    let lines = [
        Act::Command(Command::NewWindow),
        Act::Command(Command::NewTerminal),
        Act::Command(Command::Settings),
    ];
    let places: Vec<[f32; 2]> = lines.iter().map(|line| place_of(&live, line)).collect();
    let rounds: Vec<Duration> = (0..5)
        .map(|_| middle_and_most(menu_frames(&mut live, 50, &places)).0)
        .collect();
    report(
        "a terminal with the menu, one frame, the middle of each round",
        format!("{rounds:?}"),
    );
    *live.work.borrow_mut() = Some(Vec::new());
    while live.work.borrow().as_ref().unwrap().len() < 60 {
        menu_frames(&mut live, 1, &places);
    }
    let chip = live.work.take().unwrap();
    report(
        "a terminal with the menu, graphics chip, least",
        format!("{:?}", least(&chip)),
    );
    assert!(!live.desk.sheets().is_empty(), "the menu stayed open");
    assert!(least(&rounds) <= Duration::from_millis(4), "{rounds:?}");
    assert!(least(&chip) <= Duration::from_millis(8), "{chip:?}");
}

/// What the main thread did for each of so many frames of a window whose menu the mouse goes over.
fn menu_frames(live: &mut Live, count: usize, places: &[[f32; 2]]) -> Vec<Duration> {
    let mut work = Vec::with_capacity(count);
    let mut tries = 0;
    while work.len() < count {
        let before = live.handed.borrow().len();
        live.desk
            .mouse_moved(places[tries % places.len()], Mods::NONE, Instant::now());
        tries += 1;
        assert!(tries < 1_000 * (count + 1), "no frame with the menu comes");
        let took = live.turn();
        if live.handed.borrow().len() > before {
            live.chip.borrow().wait();
            work.push(took);
        }
    }
    work
}

/// Frames in which everything moves take the main thread and the chip no longer than they may.
fn assert_cheap(live: &mut Live) {
    let rounds: Vec<Duration> = (0..5)
        .map(|_| middle_and_most(frames(live, 50)).0)
        .collect();
    report(
        "main thread, one frame, the middle of each round",
        format!("{rounds:?}"),
    );
    *live.work.borrow_mut() = Some(Vec::new());
    live.run_until("the chip", |live| {
        live.work
            .borrow()
            .as_ref()
            .is_some_and(|work| work.len() >= 60)
    });
    let chip = live.work.take().unwrap();
    report(
        "graphics chip, one frame, least",
        format!("{:?}", least(&chip)),
    );
    report(
        "graphics chip, one frame, middle",
        format!("{:?}", middle_and_most(chip.clone()).0),
    );
    assert!(least(&rounds) <= Duration::from_millis(4), "{rounds:?}");
    assert!(least(&chip) <= Duration::from_millis(8), "{chip:?}");
}

/// What the main thread did for each of so many frames, all of them with a key in it.
fn frames(live: &mut Live, count: usize) -> Vec<Duration> {
    let mut work = Vec::with_capacity(count);
    while work.len() < count {
        let before = live.handed.borrow().len();
        live.desk.text("x", Instant::now());
        let took = live.turn();
        if live.handed.borrow().len() > before {
            live.chip.borrow().wait();
            work.push(took);
        }
    }
    work
}

#[test]
fn a_key_is_on_its_way_to_the_screen_within_a_frame() {
    let mut live = Live::new("key", FULL, "effects = \"glow\"");
    live.run_until("the text", |live| {
        live.shows("ready") && live.desk.settled()
    });
    let mut took = Vec::new();
    for number in 0..50_u32 {
        // Fingers know nothing of frames, so the keys come at every distance from the last one.
        let after = Duration::from_micros(16_667) * (number * 7 % 50) / 50;
        let seen = live.handed.borrow().len();
        live.run_until("a frame", |live| live.handed.borrow().len() > seen);
        let key = Instant::now() + after;
        while Instant::now() < key {
            std::hint::spin_loop();
        }
        let start = Instant::now();
        live.desk.text("k", start);
        let text = "k".repeat(usize::try_from(number).unwrap() + 1);
        live.run_until("the letter", |live| live.shows(&text));
        took.push(live.handed.borrow().last().unwrap().duration_since(start));
    }
    let (middle, most) = middle_and_most(took);
    report(
        "key to frame, middle and 95 of 100",
        format!("{middle:?} {most:?}"),
    );
    assert!(
        middle <= Duration::from_micros(16_667 + 5_000),
        "{middle:?}"
    );
}

#[test]
fn a_hundred_mebibytes_of_output_pass_while_frames_and_keys_go_on() {
    // The lines the budget was set with, out of a file with `cat`: `head` would write them one by one, and then it is
    // the slow one.
    let flood =
        "while read go; do cat \"$(dirname \"$0\")/flood\"; echo; echo \"finished $go\"; done";
    let mut live = Live::new("flood", flood, "effects = \"glow\"");
    let line = " the quick brown fox jumps over the lazy dog and keeps running\n";
    let lines = (100 << 20) / (line.len() + 7);
    let text = (1_000_000..1_000_000 + lines).map(|number| format!("{number}{line}"));
    live.write("flood", &text.collect::<String>());
    live.run_until("the program", |live| {
        live.desk.settled() && live.handed.borrow().len() > 2
    });
    rest(&mut live);
    let before = memory();
    let mut rounds = Vec::new();
    for round in ["one", "two", "three"] {
        let first = live.handed.borrow().len();
        let start = Instant::now();
        live.desk.text(&format!("{round}\n"), start);
        live.run_until("the end", |live| live.shows(&format!("finished {round}")));
        let took = start.elapsed();
        let last = format!("{} the quick brown fox", 1_000_000 + lines - 1);
        assert!(live.shows(&last), "the last line is there");
        let frames = live.handed.borrow()[first..].to_vec();
        let gap = frames.windows(2).map(|two| two[1] - two[0]).max().unwrap();
        report(
            "100 MiB",
            format!("{took:?}, {} frames, longest gap {gap:?}", frames.len()),
        );
        rounds.push((took, gap));
    }
    let at_the_end = memory();
    rest(&mut live);
    let after = memory();
    report(
        "memory before, at the end and after",
        format!("{before:.0} MiB, {at_the_end:.0} MiB, {after:.0} MiB"),
    );
    assert!(
        after - before <= 150.0,
        "more than the lines that stay in memory: {before} {after}"
    );
    // The round that other programs disturbed least, as with the frames.
    let (took, gap) = *rounds.iter().min().unwrap();
    assert!(took <= Duration::from_secs(4), "{rounds:?}");
    assert!(gap <= Duration::from_millis(100), "{rounds:?}");
}

/// Lets time pass until the keepers of old lines have tidied up.
fn rest(live: &mut Live) {
    let end = Instant::now() + Duration::from_millis(1_500); // constant: longer than they wait for that
    live.run_until("the end of the pause", |_| Instant::now() > end);
}

#[test]
fn memory_stays_inside_its_bounds() {
    let fill = "seq -f %.0f 1 12000; echo filled; exec cat";
    let mut live = Live::new("memory", fill, "effects = \"full\"");
    live.run_until("the text", |live| {
        live.shows("filled") && live.desk.settled()
    });
    rest(&mut live);
    let one = memory();
    live.desk.command(Command::NewTerminal, Instant::now());
    live.run_until("the text", |live| {
        live.desk.settled() && live.shows("filled")
    });
    rest(&mut live);
    let two = memory();
    report(
        "memory, one terminal and each more",
        format!("{one:.0} MiB, {:.0} MiB", two - one),
    );
    assert!(one <= 450.0, "{one}");
    assert!(two - one <= 75.0, "{}", two - one);
}

#[test]
fn the_letters_are_there_within_a_second() {
    let start = Instant::now();
    let mut live = Live::new("start", "echo hello; exec cat", "");
    live.run_until("the text", |live| live.shows("hello"));
    let took = start.elapsed();
    let picture = live.chip.borrow().read();
    // Below the edge of 16 points, the bar of 28 and the margin of 12.
    let row = picture.height * 56 / 1440 + 10;
    assert!(
        (0..200).any(|x| picture.at(x, row)[1] > 200),
        "the letters are on the picture"
    );
    report("start to letters, without the window", format!("{took:?}"));
    assert!(took <= Duration::from_secs(1), "{took:?}");
}

#[test]
fn another_window_is_soon_there_and_costs_little() {
    let mut live = Live::new("windows", "echo hello; exec cat", "effects = \"full\"");
    live.run_until("the text", |live| {
        live.shows("hello") && live.handed.borrow().len() > 5
    });
    live.chip.borrow().wait();
    let before = memory();
    let mut took = Vec::new();
    let mut more = Vec::new();
    for _ in 0..3 {
        let start = Instant::now();
        let mut other = live.another();
        other.run_until("the text", |live| live.shows("hello"));
        other.chip.borrow().wait();
        took.push(start.elapsed());
        other.run_until("some frames", |live| live.handed.borrow().len() > 5);
        more.push(memory() - before);
    }
    report("another window, to its letters", format!("{took:?}"));
    report("another window, memory in MiB", format!("{more:.0?}"));
    assert!(least(&took) <= Duration::from_millis(700), "{took:?}");
    assert!(more[0] <= 230.0, "{more:?}");
}

#[test]
fn a_terminal_where_nothing_happens_does_no_work() {
    // Many lines, and then one without an end: whatever is in memory, the keeper of old lines comes to rest.
    let fill = "seq 1 100000; head -c 9000000 /dev/zero | tr '\\0' x; echo; echo filled; exec cat";
    let mut live = Live::new("rest", fill, "scrollback_lines = 0");
    live.run_until("the text", |live| {
        live.shows("filled") && live.desk.settled()
    });
    rest(&mut live);
    let before = work();
    std::thread::sleep(Duration::from_millis(1_500)); // real-time: nothing happens meanwhile // constant: long enough
    let took = work() - before;
    report("work in 1.5 s of rest", format!("{took:.2} s"));
    assert!(took <= 0.05, "{took}");
}

/// The seconds of work this process has done so far.
fn work() -> f64 {
    let about = std::process::Command::new("ps")
        .args(["-o", "cputime=", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8(about.stdout).unwrap();
    let parts = text
        .trim()
        .split(':')
        .map(|part| part.parse::<f64>().unwrap());
    parts.fold(0.0, |sum, part| sum * 60.0 + part)
}
