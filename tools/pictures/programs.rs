//! The made-up programs of the film: what the screen of each shows, so many seconds after it began.
//!
//! None of them runs anything. Each text is worked out from the time alone, so the film is the same each time it is
//! drawn. The marks for the colours are those of `screen` in main.rs.

/// The signs of something that is under way, one after the other.
const TURNING: [char; 4] = ['◐', '◓', '◑', '◒'];
/// The heights of a bar, the lowest first.
const HEIGHTS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// A program of the film.
#[derive(Clone, Copy)]
pub enum Program {
    /// An agent at its work: which one of `TASKS`.
    Agent(usize),
    /// The agent of the database, which waits for an answer.
    Asks,
    /// The same one, from the answer on.
    Answered,
    /// Tests that run again with every change.
    Tests,
    /// The log of a server.
    Server,
    /// The load of the machine.
    Monitor,
    /// A release that is built and sent out.
    Deploy,
}

impl Program {
    /// What it tells Draken when it begins, as a shell or an agent does.
    pub const fn tells(self) -> &'static str {
        match self {
            Self::Agent(_) | Self::Answered => "working",
            Self::Asks => "needs-you",
            Self::Tests | Self::Server | Self::Monitor | Self::Deploy => "run",
        }
    }

    /// The title it gives its terminal.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Agent(task) => TASKS[task].title,
            Self::Asks | Self::Answered => TASKS[DATABASE].title,
            Self::Tests => "tests",
            Self::Server => "server",
            Self::Monitor => "machine",
            Self::Deploy => "release",
        }
    }

    /// What it has written after this time.
    pub fn text(self, secs: f32) -> String {
        match self {
            Self::Agent(task) => agent(&TASKS[task], secs),
            Self::Asks => QUESTION.join("\n"),
            Self::Answered => {
                let done = ((secs / ANSWER_SECS) as usize).min(ANSWERED.len());
                let mut text = ANSWERED[..done].join("\n");
                text.push_str(&format!("\n\n§c{}§0 §dworking§0", turning(secs)));
                text
            }
            Self::Tests => tests(secs),
            Self::Server => server(secs),
            Self::Monitor => monitor(secs),
            Self::Deploy => deploy(secs),
        }
    }
}

/// What an agent of the film works on.
struct Task {
    title: &'static str,
    order: &'static str,
    /// What it writes, over and over.
    writes: &'static [&'static str],
    /// How long it takes for a line.
    line_secs: f32,
}

/// The agent that asks in the film.
pub const DATABASE: usize = 6;
/// The agents: the one that writes in the team, the one that reviews there, and those of the other terminals.
const TASKS: [Task; 7] = [
    Task {
        title: "cart",
        order: "add coupons to the cart, with tests",
        writes: &[
            "The price is made in two places now. I join them.",
            "",
            "§yedit§0 src/price.rs  §g+12§0 §r-19§0",
            "  §r- fn total(cart: &Cart) -> Cents {§0",
            "  §g+ pub fn total(&self, cart: &Cart) -> Cents {§0",
            "  §g✓§0 the tests of the price pass",
            "",
            "§yedit§0 src/checkout.rs  §g+8§0 §r-3§0",
            "  §g+ let owed = price.total(&cart);§0",
            "  §g✓§0 the order keeps its number",
            "",
            "Now a coupon that is typed wrong.",
            "",
            "§yedit§0 src/api/cart.rs  §g+27§0 §r-4§0",
            "  §g+ Err(Coupon::Unknown) => say(404),§0",
            "  §g✓§0 the answer names the coupon",
            "",
            "§yedit§0 tests/api.rs  §g+33§0",
            "  §g✓§0 a wrong coupon changes nothing",
            "  §g✓§0 a right one is used once",
            "",
            "Agent 2 asks for one rule more. I add it.",
            "",
            "§yedit§0 src/coupon.rs  §g+16§0",
            "  §g+ pub fn best(all: &[Coupon]) -> &Coupon {§0",
            "  §g✓§0 the better one of two is taken",
            "",
            "§yedit§0 docs/coupons.md  §g+21§0",
            "  §g✓§0 every rule has an example",
            "",
        ],
        line_secs: 0.6,
    },
    Task {
        title: "review",
        order: "review what the agent of the cart changes",
        writes: &[
            "I read the change to §csrc/cart.rs§0.",
            "  §g✓§0 an empty cart costs nothing",
            "  §g✓§0 the discount comes before the tax",
            "  §g✓§0 a price is never below zero",
            "",
            "I read the change to §csrc/price.rs§0.",
            "  §y!§0 one price is rounded twice",
            "  §g✓§0 the agent of the cart has it",
            "",
        ],
        line_secs: 0.7,
    },
    Task {
        title: "payments",
        order: "refund a payment in two steps",
        writes: &[
            "§yedit§0 src/refund.rs  §g+58§0",
            "  §g+ pub fn begin(&self, of: &Payment) -> Refund {§0",
            "  §g+ pub fn confirm(self) -> Result<Paid, Refused> {§0",
            "  §g✓§0 a refund is never paid twice",
            "",
            "§yedit§0 tests/refund.rs  §g+44§0",
            "  §g✓§0 a refused one changes nothing",
            "  §g✓§0 half of a payment can go back",
            "",
        ],
        line_secs: 0.45,
    },
    Task {
        title: "search",
        order: "let the search forgive typing errors",
        writes: &[
            "§yedit§0 src/search.rs  §g+31§0 §r-12§0",
            "  §r- if name == word {§0",
            "  §g+ if distance(name, word) <= 2 {§0",
            "  §g✓§0 \"lmap\" finds the lamp",
            "",
            "10,000 names take 3 ms. That is fast enough.",
            "",
        ],
        line_secs: 0.5,
    },
    Task {
        title: "mobile",
        order: "make the cart fit a small screen",
        writes: &[
            "§yedit§0 web/cart.css  §g+19§0 §r-7§0",
            "  §g+ grid-template-columns: 1fr auto;§0",
            "  §g✓§0 360 points wide: nothing is cut",
            "",
            "§yedit§0 web/cart.ts  §g+12§0 §r-2§0",
            "  §g✓§0 the button stays below the thumb",
            "",
        ],
        line_secs: 0.55,
    },
    Task {
        title: "docs",
        order: "write the guide for coupons",
        writes: &[
            "§yedit§0 docs/coupons.md  §g+64§0",
            "  §g✓§0 every rule has an example",
            "  §g✓§0 every example was run",
            "",
            "Two links lead nowhere. I mend them.",
            "  §g✓§0 38 links, all of them good",
            "",
        ],
        line_secs: 0.65,
    },
    Task {
        title: "database",
        order: "move the orders to the new table",
        writes: &[
            "I copy 50,000 orders at a time.",
            "  §g✓§0 the shop stays open",
            "  §g✓§0 both tables agree so far",
            "",
        ],
        line_secs: 0.4,
    },
];
/// How many lines of its work an agent has written when it is first seen.
const WRITTEN: usize = 6;

const QUESTION: [&str; 9] = [
    "§B› move the orders to the new table§0",
    "",
    "1,240,000 orders are copied. Both tables agree.",
    "",
    "§yWhat do I do with the old table?§0",
    "",
    "  §B❯ keep it for 30 days§0",
    "    drop it now",
    "    wait",
];
const ANSWERED: [&str; 6] = [
    "§yThe old table:§0 §Bkeep it for 30 days§0",
    "",
    "  §g✓§0 orders is now orders_old",
    "  §g✓§0 orders_new is now orders",
    "  §g✓§0 the shop was open all the time",
    "  §g✓§0 a note to drop it on day 30",
];
/// How long a line of that takes.
const ANSWER_SECS: f32 = 0.2;

/// The order an agent was given, and what it has written by now.
fn agent(task: &Task, secs: f32) -> String {
    let mut text = format!("§B› {}§0\n\n", task.order);
    let done = WRITTEN + (secs / task.line_secs) as usize;
    for line in task.writes.iter().cycle().take(done) {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str(&format!("\n§c{}§0 §dworking§0", turning(secs)));
    text
}

fn turning(secs: f32) -> char {
    TURNING[(secs * 8.0) as usize % TURNING.len()]
}

/// A number below a limit that looks like chance and is the same in every run.
fn chance(seed: usize, limit: usize) -> usize {
    let mixed = (seed as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let mixed = (mixed ^ (mixed >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((mixed ^ (mixed >> 32)) % limit as u64) as usize
}

/// A run of the tests, from its first line to the wait for the next change, in seconds.
const RUN_SECS: f32 = 9.0;
const TESTED: [&str; 9] = [
    "cart::adds_a_thing",
    "cart::one_coupon_lowers_the_total",
    "cart::an_old_coupon_does_nothing",
    "price::is_never_below_zero",
    "tax::comes_after_the_discount",
    "checkout::keeps_the_order",
    "stock::says_when_it_is_empty",
    "mail::is_sent_once",
    "mail::names_every_thing",
];

fn tests(secs: f32) -> String {
    let (run, at) = ((secs / RUN_SECS) as usize, secs % RUN_SECS);
    let mut text = format!(
        "\nshop ^>>> §Bcargo watch -x test§0\n§drun {}§0\n\n",
        run + 1
    );
    let done = (((at - 0.6) / 0.45).max(0.0) as usize).min(TESTED.len());
    for name in &TESTED[..done] {
        let dots = ".".repeat(38 - name.len());
        text.push_str(&format!("{name} §d{dots}§0 §gok§0\n"));
    }
    if done == TESTED.len() {
        let all = 214 + 2 * run;
        text.push_str(&format!(
            "\n§g§B{all} passed§0, 0 failed\n§dwaiting for a change§0"
        ));
    } else {
        text.push_str(&format!(
            "\n§c{}§0 §d{done} of {}§0",
            turning(secs),
            TESTED.len()
        ));
    }
    text
}

fn server(secs: f32) -> String {
    const PATHS: [(&str, &str); 7] = [
        ("GET ", "/"),
        ("GET ", "/things/lamp"),
        ("POST", "/cart"),
        ("GET ", "/cart"),
        ("POST", "/checkout"),
        ("GET ", "/things/chair"),
        ("GET ", "/orders/1182"),
    ];
    let mut text = "\nshop ^>>> §Bshop serve§0\n§glistening on :8080§0\n".to_owned();
    // It has run for a while when it is first seen.
    let lines = 40 + (secs * 6.0) as usize;
    for line in 0..lines {
        let (verb, path) = PATHS[chance(line, PATHS.len())];
        let second = 12 + line / 6;
        let time = format!("09:{:02}:{:02}", 41 + second / 60, second % 60);
        let status = match chance(line * 7 + 3, 24) {
            0 => "§r500§0",
            1 | 2 => "§y404§0",
            _ => "§g200§0",
        };
        let took = 2 + chance(line * 3 + 1, 46);
        text.push_str(&format!(
            "§d{time}§0 {verb} §c{path:<16}§0 {status} {took:>3} ms\n"
        ));
    }
    text
}

/// A wave between 0 and 1 that no two seeds share.
fn wave(secs: f32, seed: f32) -> f32 {
    let slow = (secs * (0.7 + seed * 0.13) + seed * 2.1).sin();
    let quick = (secs * (1.9 + seed * 0.21) + seed).sin();
    (0.5 + 0.32 * slow + 0.16 * quick).clamp(0.03, 0.98)
}

fn monitor(secs: f32) -> String {
    const WIDE: usize = 26;
    // The numbers change so often in a second, as those of such a program do.
    let secs = (secs * 5.0).floor() / 5.0;
    let mut text = "§Bload of the machine§0\n\n".to_owned();
    for core in 0..6 {
        let load = wave(secs, core as f32);
        let full = (load * WIDE as f32).round() as usize;
        let colour = match full {
            0..=12 => 'g',
            13..=19 => 'y',
            _ => 'r',
        };
        let (on, off) = ("█".repeat(full), "░".repeat(WIDE - full));
        text.push_str(&format!(
            "core {core} §{colour}{on}§0§d{off}§0 {:>3.0} %\n",
            load * 100.0
        ));
    }
    let line: String = (0..38)
        .map(|back| HEIGHTS[(wave(secs - (38 - back) as f32 * 0.2, 7.0) * 7.9) as usize])
        .collect();
    text.push_str(&format!("\n§drequests§0\n§c{line}§0\n\n"));
    for (seed, name) in ["shop serve", "database", "cargo test", "agent 1"]
        .iter()
        .enumerate()
    {
        let load = wave(secs, seed as f32 + 9.0) * 80.0;
        let held = 120 + 85 * seed + (wave(secs, seed as f32 + 3.0) * 20.0) as usize;
        text.push_str(&format!("{name:<14}{load:>6.1} %  {held:>5} MB\n"));
    }
    text
}

fn deploy(secs: f32) -> String {
    const STEPS: [(&str, f32); 5] = [
        ("compile", 5.0),
        ("pack the image", 3.0),
        ("send it", 4.0),
        ("start 3 copies", 3.0),
        ("move the traffic", 3.0),
    ];
    const WIDE: usize = 20;
    let all: f32 = STEPS.iter().map(|(_, takes)| takes).sum();
    let mut left = secs % (all + 3.0);
    let mut text = "\nshop ^>>> §Bshop deploy --to staging§0\n\n".to_owned();
    for (name, takes) in STEPS {
        let part = (left / takes).clamp(0.0, 1.0);
        left -= takes;
        let full = (part * WIDE as f32) as usize;
        let (on, off) = ("█".repeat(full), "░".repeat(WIDE - full));
        let sign = match full {
            WIDE => "§g✓§0".to_owned(),
            0 => "§d·§0".to_owned(),
            _ => format!("§c{}§0", turning(secs)),
        };
        text.push_str(&format!(
            "{sign} {name:<17}§g{on}§0§d{off}§0 {:>3.0} %\n",
            part * 100.0
        ));
    }
    if left >= 0.0 {
        text.push_str("\n§g§Bstaging runs the new release§0\n");
    }
    text
}
