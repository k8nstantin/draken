//! The front of the drum that the operator calls for: the words of Draken itself, the phrase of the day, the report, and
//! where each stands on its picture. It knows no drum and no window.

use crate::config::NAME;
use crate::sprites::{HIGH, WIDE};
use crate::units::{floor, measure};

/// The line under the name of Draken.
pub const MASTER: &str = "AI 大师";
/// Whose phrases the front shows.
pub const SAGE: &str = "孙子 Sun Tzu";
/// What Draken says when the front is taken while there are terminals.
pub const NOT_A_TERMINAL: &str = "This is Draken: roll to a terminal, or Cmd T makes a new one";
/// What stands between the parts of the report.
pub const BETWEEN: &str = " · ";
/// What the report says while the list has no terminal.
const NONE_YET: &str = "No terminal yet · Return or a click makes one";
/// The last line of the front: what the mouse and one key do on the drum.
pub const HINT: &str = "Right click: the menu · ⌘ T: new tab";

/// The phrases of Sun Tzu, one for each day in turn. constant: the fourteen of the clickable sample 4.
const PHRASES: [&str; 14] = [
    "Know the other side and know yourself, and a hundred battles hold no danger.",
    "What counts in war is to win, not to go on long.",
    "To win without a fight is the best of all.",
    "The winner wins first and then fights. The loser fights first and then looks for a win.",
    "War keeps no fixed shape, as water keeps no fixed form.",
    "Much planning wins. Little planning does not.",
    "The skilled fighter looks to the situation and does not lay it on the people.",
    "Meet them with the expected, win with the unexpected.",
    "The best way to fight is to defeat the plan.",
    "In war, speed comes first.",
    "Disorder comes out of order, fear out of courage, weakness out of strength.",
    "A plain, quick campaign has been heard of. A clever, long one has never been seen.",
    "A leader is wisdom, trust, kindness, courage and strictness.",
    "Strike where they are not ready, appear where they do not expect you.",
];

/// Where each part begins and how high it is, as shares of the height of the picture: the octopus, the name, the two
/// lines of names, the phrase, the report and the line under it. constant: the look of the front in the clickable
/// samples 4 and 5.
const OCTOPUS: [f32; 2] = [0.06, 0.30];
const NAMED: [f32; 2] = [0.40, 0.12]; // constant: see `OCTOPUS`
const MASTERED: [f32; 2] = [0.545, 0.075]; // constant: see `OCTOPUS`
const SAID_BY: [f32; 2] = [0.635, 0.075]; // constant: see `OCTOPUS`
const REPORTED: [f32; 2] = [0.865, 0.045]; // constant: see `OCTOPUS`
const HINTED: [f32; 2] = [0.925, 0.045]; // constant: see `OCTOPUS`
/// Where the phrase begins. Its letters are half as high as those of the line above it.
const PHRASED: f32 = 0.735; // constant: see `OCTOPUS`
/// How far one line of the phrase is below the last, in heights of its letters.
const APART: f32 = 1.3; // constant: see `OCTOPUS`
/// How much of the width of the picture a line may take.
const ACROSS: f32 = 0.92; // constant: see `OCTOPUS`

/// How many seconds a day has. constant: the calendar.
const DAY_SECS: i64 = 86_400;

/// The day of a moment where the operator is, counted from 1970-01-01: from the seconds since then in universal time,
/// and how many seconds the time there is ahead of that, which is less than nothing west of Greenwich. 0 before 1970.
#[must_use]
pub fn day_of(secs: u64, ahead_secs: i64) -> u64 {
    let there = i64::try_from(secs)
        .unwrap_or(i64::MAX)
        .saturating_add(ahead_secs);
    u64::try_from(there.div_euclid(DAY_SECS)).unwrap_or(0)
}

/// The phrase of a day, counted from 1970-01-01, after the drum has turned so often: with no turn the phrase of the
/// day, and with each turn the next one in their order, the first after the last.
#[must_use]
pub fn phrase(day: u64, turns: u32) -> &'static str {
    let count = u64::try_from(PHRASES.len()).unwrap_or(1).max(1);
    let on = (day % count + u64::from(turns) % count) % count;
    let place = usize::try_from(on).unwrap_or(0);
    PHRASES.get(place).copied().unwrap_or(NAME)
}

/// What the list holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Its terminals, displayed or not.
    pub terminals: usize,
    /// The splits of all of them together, virtual ones too.
    pub splits: usize,
    /// What is not seen: the terminals that are out of sight, and the virtual splits of all terminals.
    pub virtuals: usize,
}

impl Counts {
    /// Both together.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self {
            terminals: self.terminals + other.terminals,
            splits: self.splits + other.splits,
            virtuals: self.virtuals + other.virtuals,
        }
    }
}

/// The report of the front.
#[must_use]
pub fn report(counts: Counts) -> String {
    if counts.terminals == 0 {
        return NONE_YET.to_owned();
    }
    let counted = |count: usize, word: &str| {
        let more = if count == 1 { "" } else { "s" };
        format!("{count} {word}{more}")
    };
    let terminals = counted(counts.terminals, "terminal");
    let splits = counted(counts.splits, "split");
    [terminals, splits, format!("{} virtual", counts.virtuals)].join(BETWEEN)
}

/// What the front says at a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Says {
    /// The phrase: that of the day at first, and another one with every turn of the drum.
    pub phrase: &'static str,
    /// The report.
    pub report: String,
    /// Whether the drum still flies: then the octopus works.
    pub flies: bool,
}

/// How many cells a letter takes: a Chinese one takes two.
#[must_use]
pub fn cells(letter: char) -> usize {
    let is_wide = matches!(letter, '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}');
    if is_wide { 2 } else { 1 }
}

/// How many cells a line takes.
#[must_use]
pub fn width(text: &str) -> usize {
    text.chars().map(cells).sum()
}

/// Breaks a text into lines of so many cells at most, at its spaces. A word longer than that stands alone.
#[must_use]
pub fn broken(text: &str, most: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split(' ') {
        match lines.last_mut() {
            Some(line) if width(line) + 1 + width(word) <= most => {
                line.push(' ');
                line.push_str(word);
            }
            Some(_) | None => lines.push(word.to_owned()),
        }
    }
    lines
}

/// Which colour a line has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// White.
    Bright,
    /// The colour of Draken.
    Own,
    /// That colour, fainter.
    Faint,
}

/// A line of the front as it stands on its picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// What it says.
    pub text: String,
    /// How high a cell of its letters is, in pixels.
    pub high: f32,
    /// Its left top, counted from the left top of the picture, in pixels.
    pub at: [f32; 2],
    /// Its colour.
    pub ink: Ink,
}

/// Everything of the front on its picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    /// The left top of the octopus, counted as the lines are, and the size of one of its pixels.
    pub octopus: ([f32; 2], f32),
    /// The lines from the top to the bottom.
    pub lines: Vec<Line>,
}

/// What goes from a picture that is too small for it, in this order. constant: the order of item 50 of issue 34.
const GOES: [Part; 4] = [Part::Hint, Part::Phrase, Part::Master, Part::Sage];

/// A part of the front that can go. The name of Draken and the report always stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Master,
    Sage,
    Phrase,
    Hint,
}

/// A picture of the front, and the letters on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sized {
    /// Its width and its height in pixels.
    pub size: [f32; 2],
    /// How wide a cell of the letters is for its height.
    pub aspect: f32,
    /// How high a cell is at least, in pixels: a lower one cannot be read.
    pub least: f32,
}

impl Sized {
    /// How high the cells of a line are, in whole pixels.
    fn tall(self, share: f32) -> f32 {
        (share * self.size[1])
            .round()
            .max(self.least.ceil())
            .max(1.0)
    }

    fn line(self, text: &str, (top, tall): (f32, f32), ink: Ink) -> Line {
        let [wide, high] = self.size;
        let long = measure(width(text)) * tall * self.aspect;
        Line {
            text: text.to_owned(),
            high: tall,
            at: [
                ((wide - long) / 2.0).round(),
                // Letters that are held at the least size stay inside the picture.
                (top * high).round().min(self.lowest(tall)),
            ],
            ink,
        }
    }

    /// The report at this place; one that is too wide has its last part on a line below the others.
    fn report(self, report: &str, [top, share]: [f32; 2]) -> Vec<Line> {
        let (high, tall) = (self.size[1].max(1.0), self.tall(share));
        let halves = report.rsplit_once(BETWEEN);
        let rows = match halves.filter(|_| width(report) > self.across(tall)) {
            Some((first, last)) => vec![first, last],
            None => vec![report],
        };
        let last = (top * high).round().min(self.lowest(tall));
        let count = rows.len();
        let row = |(row, text): (usize, &str)| {
            let above = measure(count - 1 - row) * tall;
            self.line(text, ((last - above) / high, tall), Ink::Faint)
        };
        rows.into_iter().enumerate().map(row).collect()
    }

    /// Where a line of this height stands at the lowest: half of it is free below it, so that it is clear of the frame.
    fn lowest(self, tall: f32) -> f32 {
        (self.size[1] - tall * 1.5).floor()
    }

    /// How many cells of this height a line may have.
    fn across(self, tall: f32) -> usize {
        floor(ACROSS * self.size[0] / (tall * self.aspect).max(1.0)).max(1)
    }

    /// The lines of a phrase, in letters half as high as those of the line above it.
    fn phrase(self, phrase: &str) -> Vec<Line> {
        let tall = self.tall(SAID_BY[1] / 2.0);
        let rows = broken(&format!("“{phrase}”"), self.across(tall))
            .into_iter()
            .enumerate();
        let row = |(row, text): (usize, String)| {
            let below = measure(row) * tall * APART / self.size[1].max(1.0);
            self.line(&text, (PHRASED + below, tall), Ink::Bright)
        };
        rows.map(row).collect()
    }

    /// The lines from the top to the bottom, without the parts that went.
    fn lines(self, says: &Says, phrase: &str, gone: &[Part]) -> Vec<Line> {
        let has = |part: Part| !gone.contains(&part);
        let line =
            |text: &str, [top, share]: [f32; 2], ink| self.line(text, (top, self.tall(share)), ink);
        let mut lines = vec![line(NAME, NAMED, Ink::Bright)];
        if has(Part::Master) {
            lines.push(line(MASTER, MASTERED, Ink::Own));
        }
        if has(Part::Sage) {
            lines.push(line(SAGE, SAID_BY, Ink::Own));
        }
        if has(Part::Phrase) {
            lines.extend(self.phrase(phrase));
        }
        // Without the last line the report stands in its place.
        let report = if has(Part::Hint) { REPORTED } else { HINTED };
        lines.extend(self.report(&says.report, report));
        if has(Part::Hint) {
            lines.push(line(HINT, HINTED, Ink::Faint));
        }
        lines
    }

    /// Whether every line is inside the picture and none lies on another.
    fn has_room(self, lines: &[Line]) -> bool {
        let below = lines.iter().skip(1).map(|line| line.at[1]);
        let ends = below.chain([self.size[1]]);
        let is_free =
            |(line, end): (&Line, f32)| line.at[0] >= 0.0 && line.at[1] + line.high <= end;
        lines.iter().zip(ends).all(is_free)
    }
}

/// Lays the front out on its picture. Every line stands in the middle of its row, and none has letters that are too
/// small to read: what finds no room goes. Which parts go depends on the longest of all phrases, so that nothing comes
/// and goes while the drum turns from one to the next.
#[must_use]
pub fn lay(says: &Says, on: Sized) -> Laid {
    let [wide, high] = on.size;
    let pixel = OCTOPUS[1] * high / measure(HIGH);
    let octopus = [
        ((wide - pixel * measure(WIDE)) / 2.0).round(),
        (OCTOPUS[0] * high).round(),
    ];
    let longest = PHRASES.iter().max_by_key(|one| on.phrase(one).len());
    let longest = longest.copied().unwrap_or(says.phrase);
    let has_room = |gone: &usize| {
        let gone = GOES.get(..*gone).unwrap_or(&GOES);
        on.has_room(&on.lines(says, longest, gone))
    };
    let gone = (0..GOES.len()).find(has_room).unwrap_or(GOES.len());
    Laid {
        octopus: (octopus, pixel),
        lines: on.lines(says, says.phrase, GOES.get(..gone).unwrap_or(&GOES)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cell of Menlo is about so wide for its height.
    const ASPECT: f32 = 0.6;

    fn says(phrase: &'static str, report: &str) -> Says {
        Says {
            phrase,
            report: report.to_owned(),
            flies: false,
        }
    }

    const fn on(size: [f32; 2], least: f32) -> Sized {
        Sized {
            size,
            aspect: ASPECT,
            least,
        }
    }

    fn longest() -> &'static str {
        PHRASES.iter().copied().max_by_key(|one| one.len()).unwrap()
    }

    #[test]
    fn each_day_has_its_phrase_and_after_fourteen_they_come_again() {
        assert_eq!(phrase(0, 0), PHRASES[0]);
        assert_eq!(phrase(13, 0), PHRASES[13]);
        assert_eq!(phrase(14, 0), PHRASES[0]);
        assert_eq!(phrase(20_449, 0), "In war, speed comes first.");
        assert_eq!(phrase(u64::MAX, 0), PHRASES[1]);
        assert_eq!(PHRASES.len(), 14);
        assert_eq!(longest().chars().count(), 87);
    }

    #[test]
    fn each_turn_of_the_drum_takes_the_next_phrase_and_after_fourteen_turns_the_first_again() {
        // Day 9 has the tenth phrase. No two of the fourteen are the same, so each turn says something new.
        let day = 9;
        for turns in 0..=14_u32 {
            let place = (9 + usize::try_from(turns).unwrap()) % 14;
            assert_eq!(phrase(day, turns), PHRASES[place], "{turns} turns");
            assert_ne!(phrase(day, turns), phrase(day, turns + 1), "{turns}");
        }
        assert_eq!(phrase(day, 14), phrase(day, 0));
        // A day more is as one turn more, and the largest numbers stay inside the list.
        assert_eq!(phrase(day + 1, 3), phrase(day, 4));
        // The largest day is the second of a round and the largest count the fourth: the fifth phrase.
        assert_eq!(phrase(u64::MAX, u32::MAX), PHRASES[4]);
        let mut all = PHRASES.to_vec();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 14);
    }

    #[test]
    fn the_day_changes_at_midnight_where_the_operator_is() {
        // 2026-12-27 00:00:00 in universal time is 1 798 329 600 seconds after 1970: day 20 814 begins.
        let midnight = 1_798_329_600;
        let hour = 3_600;
        for (secs, ahead, day) in [
            (midnight - 1, 0, 20_813),
            (midnight, 0, 20_814),
            // Four hours behind: the day begins four hours later.
            (midnight + 4 * 3_600 - 1, -4 * hour, 20_813),
            (midnight + 4 * 3_600, -4 * hour, 20_814),
            // Nine hours ahead: nine hours earlier.
            (midnight - 9 * 3_600 - 1, 9 * hour, 20_813),
            (midnight - 9 * 3_600, 9 * hour, 20_814),
            // Before 1970, and a clock that the zone puts before it.
            (0, 0, 0),
            (3_599, -hour, 0),
            (u64::MAX, hour, 106_751_991_167_300),
        ] {
            assert_eq!(day_of(secs, ahead), day, "{secs} {ahead}");
        }
    }

    #[test]
    fn the_report_counts_terminals_splits_and_virtual_ones() {
        let report = |terminals, splits, virtuals| {
            report(Counts {
                terminals,
                splits,
                virtuals,
            })
        };
        assert_eq!(report(5, 20, 3), "5 terminals · 20 splits · 3 virtual");
        assert_eq!(report(1, 0, 0), "1 terminal · 0 splits · 0 virtual");
        assert_eq!(report(1, 1, 1), "1 terminal · 1 split · 1 virtual");
        assert_eq!(report(2, 1, 0), "2 terminals · 1 split · 0 virtual");
        assert_eq!(
            report(0, 0, 0),
            "No terminal yet · Return or a click makes one"
        );
    }

    #[test]
    fn the_counts_of_two_windows_add_up() {
        let one = Counts {
            terminals: 2,
            splits: 5,
            virtuals: 1,
        };
        let other = Counts {
            terminals: 3,
            splits: 15,
            virtuals: 2,
        };
        let both = Counts {
            terminals: 5,
            splits: 20,
            virtuals: 3,
        };
        assert_eq!(one.with(other), both);
    }

    #[test]
    fn a_chinese_letter_takes_two_cells() {
        assert_eq!(
            ["A", "大", "师", "孙", " ", "·"].map(width),
            [1, 2, 2, 2, 1, 1]
        );
        assert_eq!((width(MASTER), width(SAGE)), (7, 12));
    }

    #[test]
    fn a_text_is_broken_at_its_spaces() {
        assert_eq!(broken("one two three", 7), ["one two", "three"]);
        assert_eq!(broken("one two three", 13), ["one two three"]);
        assert_eq!(broken("one two three", 3), ["one", "two", "three"]);
        assert_eq!(broken("a longword b", 4), ["a", "longword", "b"]);
        assert_eq!(broken("大师 大师", 5), ["大师", "大师"]);
    }

    #[test]
    fn the_lines_stand_in_this_order_with_the_phrase_at_half_the_names() {
        let laid = lay(
            &says(
                "In war, speed comes first.",
                "1 terminal · 0 splits · 0 virtual",
            ),
            on([1_750.0, 1_000.0], 1.0),
        );
        let lines: Vec<(&str, f32, [f32; 2])> = laid
            .lines
            .iter()
            .map(|line| (line.text.as_str(), line.high, line.at))
            .collect();
        assert_eq!(
            lines,
            [
                ("Draken", 120.0, [659.0, 400.0]),
                ("AI 大师", 75.0, [718.0, 545.0]),
                ("孙子 Sun Tzu", 75.0, [605.0, 635.0]),
                ("“In war, speed comes first.”", 38.0, [556.0, 735.0]),
                ("1 terminal · 0 splits · 0 virtual", 45.0, [429.0, 865.0]),
                ("Right click: the menu · ⌘ T: new tab", 45.0, [389.0, 925.0]),
            ]
        );
        let inks: Vec<Ink> = laid.lines.iter().map(|line| line.ink).collect();
        let faint = Ink::Faint;
        assert_eq!(
            inks,
            [Ink::Bright, Ink::Own, Ink::Own, Ink::Bright, faint, faint]
        );
        let (at, pixel) = laid.octopus;
        assert_eq!(at, [682.0, 60.0]);
        assert!((pixel - 300.0 / 14.0).abs() < 0.001, "{pixel}");
    }

    #[test]
    fn every_phrase_stands_inside_the_picture_at_the_least_and_the_most_size() {
        for high in [100.0, 146.0, 270.0, 360.0, 702.0, 1_143.0] {
            let wide = high * 1.75;
            for text in PHRASES {
                let laid = lay(
                    &says(text, "255 terminals · 254 splits · 255 virtual"),
                    on([wide, high], 1.0),
                );
                let mut last = 0.0;
                for line in &laid.lines {
                    let [left, top] = line.at;
                    let right = left + measure(width(&line.text)) * line.high * ASPECT;
                    assert!(left >= 0.0 && right <= wide, "{high} {}", line.text);
                    assert!(top >= last, "{high} {}: on the line above", line.text);
                    last = top + line.high;
                    let middle = left + (right - left) / 2.0;
                    assert!((middle - wide / 2.0).abs() <= 1.0, "{high} {}", line.text);
                }
                assert!(last <= high, "{high} {text}");
                let (at, pixel) = laid.octopus;
                let below = at[1] + pixel * measure(HIGH);
                assert!(below <= laid.lines[0].at[1], "{high}: on the name");
            }
        }
    }

    #[test]
    fn the_longest_phrase_takes_two_lines() {
        let laid = lay(&says(longest(), "none"), on([630.0, 360.0], 1.0));
        let phrase: Vec<&str> = laid.lines[3..5]
            .iter()
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(
            phrase,
            [
                "“The winner wins first and then fights. The loser fights first and",
                "then looks for a win.”"
            ]
        );
        assert_eq!(laid.lines.len(), 7);
        assert_eq!(laid.lines[6].text, HINT, "the last line");
        assert_eq!(
            laid.lines[5].high, laid.lines[6].high,
            "as large as the report"
        );
    }
    /// The pictures of the drum at its 19 sizes, from the largest to the smallest, on a screen so high in pixels.
    fn sizes(screen: f32) -> Vec<[f32; 2]> {
        let part = |step: i32| (0.36 * 1.1_f32.powi(step)).max(0.135);
        let size = |step| [1.75, 1.0].map(|share: f32| (share * screen * part(step)).round());
        (-11..=7).rev().map(size).collect()
    }

    #[test]
    fn what_cannot_be_read_goes_in_its_order_and_the_name_and_the_counts_stay() {
        let report = "3 terminals · 6 splits · 2 virtual";
        let phrase = "“In war, speed comes first.”";
        let mut seen: Vec<Vec<String>> = Vec::new();
        for size in sizes(1_964.0) {
            let laid = lay(&says("In war, speed comes first.", report), on(size, 22.0));
            assert!(laid.lines.iter().all(|line| line.high >= 22.0), "{size:?}");
            let lines: Vec<String> = laid.lines.into_iter().map(|line| line.text).collect();
            if seen.last() != Some(&lines) {
                seen.push(lines);
            }
        }
        assert_eq!(
            seen,
            [
                vec![NAME, MASTER, SAGE, phrase, report, HINT],
                vec![NAME, MASTER, SAGE, phrase, report],
                vec![NAME, MASTER, SAGE, report],
                vec![NAME, MASTER, SAGE, "3 terminals · 6 splits", "2 virtual"],
            ]
        );
        // On a screen that is much lower the names go too, the Chinese line first.
        let names = |high: f32| {
            let laid = lay(&says(PHRASES[0], report), on([high * 1.75, high], 22.0));
            let has = |text: &str| laid.lines.iter().any(|line| line.text == text);
            [NAME, MASTER, SAGE].map(has)
        };
        assert_eq!(names(260.0), [true, true, true]);
        assert_eq!(names(220.0), [true, false, true]);
        assert_eq!(names(130.0), [true, false, false]);
    }

    #[test]
    fn a_report_that_is_too_wide_for_its_picture_takes_two_lines_inside_it() {
        let says = says(PHRASES[0], NONE_YET);
        for screen in [1_600.0, 1_964.0, 2_234.0] {
            for size in sizes(screen) {
                let laid = lay(&says, on(size, 22.0));
                let mut last = 0.0;
                for line in &laid.lines {
                    let long = measure(width(&line.text)) * line.high * ASPECT;
                    assert!(
                        line.at[0] >= 0.0 && long <= size[0],
                        "{size:?} {}",
                        line.text
                    );
                    assert!(line.at[1] >= last, "{size:?} {}", line.text);
                    last = line.at[1] + line.high;
                }
                assert!(last + 11.0 <= size[1], "{size:?}: clear of the frame");
                let texts: Vec<&str> = laid.lines.iter().map(|line| line.text.as_str()).collect();
                let whole = texts.join(" ").contains(NONE_YET);
                let halves = ["No terminal yet", "Return or a click makes one"];
                assert!(whole || texts.ends_with(&halves), "{size:?}: {texts:?}");
            }
        }
    }

    #[test]
    fn the_same_parts_stand_for_every_phrase_of_a_size() {
        for size in sizes(1_964.0) {
            let parts = |phrase| {
                let laid = lay(&says(phrase, "none"), on(size, 22.0));
                let begins = |text: &str| laid.lines.iter().any(|line| line.text.starts_with(text));
                [HINT, MASTER, SAGE, "“"].map(begins)
            };
            let first = parts(PHRASES[0]);
            assert!(PHRASES.iter().all(|one| parts(one) == first), "{size:?}");
        }
    }
}
