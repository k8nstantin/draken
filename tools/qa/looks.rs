use draken::history::Day;
use draken::shape::OneOf;
use draken::sheet::{Act, Sheet, Shows as Drawn, Side as List};
use draken::theme::Palette;

/// The least contrast of the letters to their ground, as it is drawn. constant: large text can be read from 3 on.
const READABLE: f64 = 3.0;
/// How far a drawn ground may be from that of its palette, of 255. constant: less is not seen.
const SEEN: u8 = 8;
/// How much light may change under a sheet when the text behind it does. constant: less is not seen.
const THROUGH: u8 = 4;
/// From this width on, in points, a window has room for the menu and a list beside it. constant: item 47 of issue 34.
const NARROW: u32 = 576;
/// How far from the edge of a sheet that is looked at, in pixels: the glow of the letters beside it reaches over it.
const INSET: usize = 40;
const MAKE_VIRTUAL: (Key, Mods) = (Key::Char('M'), SHIFTED);
const LISTS: [List; 4] = [List::Split, List::Palette, List::Colour, List::History];

fn check(name: &str, right: bool, seen: &str) {
    if right {
        println!("ok    pictures: {name}");
    } else {
        println!("FAIL  pictures: {name} | {seen}");
    }
}

fn save(ground: &Ground, name: &str) {
    let into = env::args().nth(1).expect("the folder for the pictures");
    ground.save(&format!("{into}/{name}.bmp"));
}

fn some_days(window: &Window) {
    let day = |name: &str, files, bytes| Day { name: name.to_owned(), files, bytes };
    let days = vec![day("2026-12-24", 18, 47_500), day("2026-12-26", 1, 1_200), day("2026-12-28", 14, 9_000_000)];
    window.table.world.state.lock().unwrap().days = Some(days);
}

/// The terminal is full of large letters from edge to edge, or nearly empty.
fn fill(window: &mut Window, full: bool) {
    let size = window.table.shell(0).lock().unwrap().size.unwrap();
    let row = format!("§w{}\n", "M".repeat(size.columns));
    window.show(0, &if full { row.repeat(size.rows) } else { "x".to_owned() });
}

fn sheet(window: &Window) -> Sheet {
    window.table.desk.sheets().pop().expect("a sheet is open")
}

fn no_sheet(window: &mut Window) {
    while !window.table.desk.sheets().is_empty() {
        window.table.press(Key::Escape, "", Mods::NONE);
    }
    window.table.settle();
}

/// The mouse on the line of a side list. Answers where the list stands against the menu.
fn list(window: &mut Window, of: List) -> &'static str {
    let menu = sheet(window);
    let line = menu.pieces.iter().find(|piece| piece.act == Some(Act::Side(of)));
    let [x, y, wide_of_line, high] = line.expect("its line").place;
    window.table.point([x + wide_of_line / 2.0, y + high / 2.0]);
    let menu = sheet(window);
    let [left, _, wide, _] = menu.place;
    if menu.also.is_none() {
        // Item 47 of issue 34: too narrow for both, a click opens the list in the place of the menu, and its first
        // line leads back.
        window.table.click([x + wide_of_line / 2.0, y + high / 2.0]);
        let list = sheet(window);
        if !list.pieces.iter().any(|piece| piece.act == Some(Act::Back)) {
            return "no list";
        }
        window.table.choose(&Act::Back);
        return "in its place";
    }
    match menu.also {
        None => "no list",
        Some([x, ..]) if x >= left + wide - 1.0 => "right",
        Some([x, _, long, _]) if x + long <= left + 1.0 => "left",
        Some(_) => "over the menu",
    }
}

/// The largest difference of light between two pictures inside of a place.
fn differs(one: &Picture, other: &Picture, [x, y, wide, high]: [f32; 4]) -> u8 {
    let rows = y as usize + INSET..((y + high) as usize).saturating_sub(INSET);
    let columns = x as usize + INSET..((x + wide) as usize).saturating_sub(INSET);
    let all = rows.flat_map(|row| columns.clone().map(move |column| (column, row)));
    let by = |(x, y)| {
        let (one, other) = (one.at(x, y), other.at(x, y));
        (0..3).map(|part| one[part].abs_diff(other[part])).max().unwrap_or(0)
    };
    all.map(by).max().unwrap_or(0)
}

/// The menu with a side list, the question and the settings, each over an empty terminal and over a full one.
fn through() {
    for name in ["menu", "side list", "question", "settings panel"] {
        let drawn = [false, true].map(|full| {
            let mut window = Window::new([620, 640], 0.75, 14.0);
            window.table.type_text("x");
            fill(&mut window, full);
            match name {
                "question" => window.table.cmd('w'),
                "settings panel" => window.table.cmd(','),
                _ => {
                    window.table.right_click([300.0, 200.0]);
                    window.table.settle();
                    list(&mut window, List::Palette);
                }
            }
            window.table.settle();
            let open = sheet(&window);
            let place = if name == "side list" { open.also.unwrap() } else { open.place };
            (window.picture(1.0), place)
        });
        let by = differs(&drawn[0].0, &drawn[1].0, drawn[1].1);
        save(&alone(&drawn[1].0), &format!("through_{}", name.replace(' ', "_")));
        check(&format!("no text shows through the {name}"), by <= THROUGH, &format!("the light under it changes by {by} of 255"));
    }
}

/// Every side list, over the widths of the window and the places of the click.
fn sides() {
    for wide in [300_u32, 420, 620, 860, 1_100] {
        let mut wrong = Vec::new();
        for part in [0.05_f32, 0.25, 0.5, 0.75, 0.95] {
            let at = [wide as f32 * SCALE as f32 * part, 300.0];
            let mut window = Window::new([wide, 560], 0.85, 14.0);
            some_days(&window);
            window.table.right_click(at);
            window.table.turn();
            let first = list(&mut window, List::History);
            window.table.settle();
            let mut all = vec![first];
            all.extend(LISTS.map(|of| list(&mut window, of)));
            if part == 0.5 {
                if all[0] == "in its place" {
                    window.table.choose(&Act::Side(List::Split));
                }
                save(&alone(&window.picture(1.0)), &format!("side_{wide}"));
            }
            let wanted = if wide < NARROW { "in its place" } else { "right" };
            if all.iter().any(|side| *side != wanted) {
                wrong.push(format!("click at {part}: history while it is read, split, palette, color, history: {}", all.join(", ")));
            }
        }
        let stands = if wide < NARROW { "in the place of the menu and leads back to it" } else { "beside the menu, on its right side, and stays there" };
        check(&format!("in a window {wide} points wide every side list stands {stands}"), wrong.is_empty(), &wrong.join("; "));
    }
}

/// The lines of the menu in low windows: no line may lie in the letters of the next one.
fn low() {
    for high in [120_u32, 200, 300, 420, 560] {
        let mut window = Window::new([620, high], 0.85, 14.0);
        window.table.right_click([300.0, 100.0]);
        window.table.settle();
        let menu = sheet(&window);
        let mut rows: Vec<[f32; 2]> = Vec::new();
        for piece in &menu.pieces {
            if matches!(piece.shows, Drawn::Text(..)) && rows.last().is_none_or(|row| row[0] < piece.place[1]) {
                rows.push([piece.place[1], piece.place[3]]);
            }
        }
        let least = rows.windows(2).map(|two| two[1][0] - two[0][0]).fold(f32::MAX, f32::min);
        save(&alone(&window.picture(1.0)), &format!("low_{high}"));
        // What a letter of a cell really fills is about three quarters of it.
        let needs = rows[0][1] * 0.75;
        check(&format!("in a window {high} points high the lines of the menu can be read"), least >= needs, &format!("the lines are {least} pixels apart and their letters {needs} high"));
    }
}

/// The question and the settings panel in the narrow and the low windows of the menu: all their words are inside their
/// ground, and none lies in the letters of another.
fn small() {
    let sizes = [[300_u32, 560], [420, 560], [620, 560], [620, 120], [620, 200], [620, 300], [620, 420]];
    for (name, key) in [("question", 'w'), ("settings panel", ',')] {
        let mut wrong = Vec::new();
        for [wide, high] in sizes {
            let mut window = Window::new([wide, high], 0.85, 14.0);
            window.table.type_text("x");
            window.table.cmd(key);
            window.table.settle();
            let open = sheet(&window);
            save(&alone(&window.picture(1.0)), &format!("{}_{wide}_{high}", name.replace(' ', "_")));
            let [left, top, across, down] = open.place;
            let inside = |[x, y, w, h]: [f32; 4]| x >= left && y >= top && x + w <= left + across + 1.0 && y + h <= top + down + 1.0;
            let words: Vec<_> = open.pieces.iter().filter(|piece| matches!(piece.shows, Drawn::Text(..))).collect();
            let lies = |one: [f32; 4], other: [f32; 4]| {
                let over = |at: usize, long: usize| one[at] < other[at] + other[long] && other[at] < one[at] + one[long];
                // What a letter of a cell really fills is about three quarters of it.
                over(0, 2) && (one[1] - other[1]).abs() < 0.75 * one[3]
            };
            let on_another = words.iter().enumerate().any(|(at, one)| words[..at].iter().any(|other| lies(one.place, other.place)));
            if words.is_empty() || !words.iter().all(|piece| inside(piece.place)) || on_another {
                wrong.push(format!("{wide} by {high}: {} words, one on another: {on_another}", words.len()));
            }
        }
        check(&format!("in windows from 300 points wide and 120 high the words of the {name} are inside it and can be read"), wrong.is_empty(), &wrong.join("; "));
    }
}

fn light([red, green, blue]: [u8; 3]) -> f64 {
    let part = |part: u8| {
        let part = f64::from(part) / 255.0;
        if part <= 0.039_28 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue)
}

/// Each palette with the settings as they are at first: its ground, and a row of text in its letters.
fn palettes() {
    for (name, palette) in Palette::ALL {
        let mut window = Window::new([620, 640], 1.0, 14.0);
        window.table.right_click([500.0, 300.0]);
        window.table.choose(&Act::Palette(*palette));
        no_sheet(&mut window);
        let current = window.table.desk.current().unwrap();
        let look = window.table.desk.terminal(current).unwrap().look.clone();
        let size = window.table.shell(0).lock().unwrap().size.unwrap();
        let text = "The quick brown fox jumps over 0123\n";
        window.show(0, &("\n".repeat(size.rows - 4) + text));
        let picture = window.picture(1.0);
        let pixel = |x: usize, y: usize| {
            let [red, green, blue, _] = picture.at(x, y);
            [red, green, blue]
        };
        // The lower part holds the text; the corner at the right bottom is ground alone.
        let all = (picture.height * 3 / 4..picture.height - 40).flat_map(|y| (60..picture.width / 2).map(move |x| (x, y)));
        let lights: Vec<f64> = all.map(|(x, y)| light(pixel(x, y))).collect();
        let (dark, bright) = lights.iter().fold((1.0_f64, 0.0_f64), |(dark, bright), one| (dark.min(*one), bright.max(*one)));
        let contrast = (bright + 0.05) / (dark + 0.05);
        save(&alone(&picture), &format!("palette_{name}"));
        check(&format!("text can be read with the palette {name}"), contrast >= READABLE, &format!("a contrast of {contrast:.1}, and {READABLE} is the least"));
        let ground = pixel(picture.width - 60, picture.height - 60);
        let wanted = look.background.parts().map(|part| (part * 255.0).round() as u8);
        let by = (0..3).map(|part| ground[part].abs_diff(wanted[part])).max().unwrap();
        check(&format!("the ground of the palette {name} has the colour of that palette"), by <= SEEN, &format!("wanted {wanted:?}, drawn {ground:?}"));
    }
}

/// A split alone at its place is made virtual, at each side of its terminal; then all four, and their picture on the
/// drum.
fn virtuals() {
    for (name, key) in [("right", Key::Right), ("left", Key::Left), ("top", Key::Up), ("bottom", Key::Down)] {
        let mut window = Window::new([380, 260], 0.85, 12.0);
        window.stands([600.0, 400.0]);
        window.steps(&[(key, SHIFTED)]);
        window.show(1, TESTS);
        window.steps(&[MAKE_VIRTUAL]);
        let (left, [_, _, wide, high]) = (window.table.desk.cluster().unwrap().places().len(), window.table.frame);
        save(&alone(&window.picture(1.0)), &format!("virtual_{name}"));
        check(&format!("a virtual split at the {name} leaves nothing behind, and the window is as large as its terminal"), left == 1 && [wide, high] == [380.0, 260.0], &format!("{left} places, and the window is {wide} x {high} with a terminal of 380 x 260"));
    }
    let mut called = Called::new();
    called.window.table.press(Key::Escape, "", Mods::NONE);
    called.window.table.settle();
    for number in 2..=5 {
        called.window.table.desk.select(number);
        called.window.table.settle();
        called.window.steps(&[MAKE_VIRTUAL]);
    }
    save(&alone(&called.window.picture(1.0)), "virtual_all_four");
    called.call();
    called.window.table.pass(Duration::from_secs(2));
    save(&called.picture(), "virtual_drum_front");
    called.window.table.press(Key::Down, "", Mods::NONE);
    save(&called.picture(), "virtual_drum");
}

/// The menu on the drum, at both ends of its size. These are looked at.
fn drum() {
    let mut called = Called::new();
    for (name, key, times) in [("small", '-', 12), ("large", '=', 20)] {
        for _ in 0..times {
            called.window.table.cmd(key);
        }
        called.window.table.pass(Duration::from_secs(1));
        save(&called.picture(), &format!("drum_{name}_front"));
        called.window.table.press(Key::Down, "", Mods::NONE);
        called.window.table.pass(Duration::from_secs(1));
        save(&called.picture(), &format!("drum_{name}_terminal"));
        called.window.table.press(Key::Up, "", Mods::NONE);
        called.window.table.pass(Duration::from_secs(1));
        called.menu();
        save(&called.picture(), &format!("drum_{name}_menu"));
        called.window.table.press(Key::Escape, "", Mods::NONE);
    }
}

fn main() {
    let only = env::args().nth(2).expect("the part");
    let parts: [(&str, fn()); 7] = [("through", through), ("sides", sides), ("low", low), ("small", small), ("palettes", palettes), ("virtuals", virtuals), ("drum", drum)];
    let (_, part) = parts.iter().find(|(name, _)| *name == only).expect("a part of this name");
    part();
}

