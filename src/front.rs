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
    format!("{terminals} · {splits} · {} virtual", counts.virtuals)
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

/// Lays the front out on a picture of this width and height, for letters whose cell is so wide for its height. Every
/// line stands in the middle of its row.
#[must_use]
pub fn lay(says: &Says, [wide, high]: [f32; 2], aspect: f32) -> Laid {
    let line = |text: &str, [top, tall]: [f32; 2], ink: Ink| {
        let tall = (tall * high).round().max(1.0);
        Line {
            text: text.to_owned(),
            high: tall,
            at: [
                ((wide - measure(width(text)) * tall * aspect) / 2.0).round(),
                (top * high).round(),
            ],
            ink,
        }
    };
    let pixel = OCTOPUS[1] * high / measure(HIGH);
    let octopus = [
        ((wide - pixel * measure(WIDE)) / 2.0).round(),
        (OCTOPUS[0] * high).round(),
    ];
    let half = SAID_BY[1] / 2.0;
    // As the line itself is laid: with letters of whole pixels.
    let letter = (half * high).round().max(1.0) * aspect;
    let most = floor(ACROSS * wide / letter.max(1.0)).max(1);
    let quoted = format!("“{}”", says.phrase);
    let phrase = broken(&quoted, most).into_iter().enumerate();
    let phrase = phrase.map(|(row, text)| {
        let top = PHRASED + measure(row) * half * APART;
        line(&text, [top, half], Ink::Bright)
    });
    let mut lines = vec![
        line(NAME, NAMED, Ink::Bright),
        line(MASTER, MASTERED, Ink::Own),
        line(SAGE, SAID_BY, Ink::Own),
    ];
    lines.extend(phrase);
    lines.push(line(&says.report, REPORTED, Ink::Faint));
    lines.push(line(HINT, HINTED, Ink::Faint));
    Laid {
        octopus: (octopus, pixel),
        lines,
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
            [1_750.0, 1_000.0],
            ASPECT,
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
                    [wide, high],
                    ASPECT,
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
        let laid = lay(&says(longest(), "none"), [630.0, 360.0], ASPECT);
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
}
