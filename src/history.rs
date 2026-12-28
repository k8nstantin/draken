//! What Draken decides about the saved text from names, sizes and dates alone, with no disk and no clock at hand:
//! what the side list of the menu says of it, and whether a time deletes a file.

use std::io;
use std::time::{Duration, SystemTime};

use uuid::Uuid;

use crate::kept::{bytes, counted};
use crate::lines::Line;
use crate::sheet::Act;
use crate::ttl::Ttl;

/// What stands between the session and the rest of the name of a saved text. constant: a name with a space in it is
/// several words to a shell.
pub const GAP: char = '_';
/// How the name of a saved text ends. constant: it is plain text, and the Mac opens it as such.
pub const ENDING: &str = ".txt";
/// The letters of a session in a name. constant: a uuid with its four hyphens.
const SESSION: usize = 36;
/// What the side list says before the first answer. constant: the words of the spec.
pub const READING: &str = "Reading the folder";
/// What it says when the folder cannot be read. constant: the words of the spec.
pub const UNREADABLE: &str = "The folder cannot be read";
/// What it says of a folder without a day. constant: the words of the spec.
const NOTHING: &str = "nothing saved yet";

/// What one day holds of saved text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    /// The name of its folder, such as `2026-12-24`.
    pub name: String,
    /// How many plain files lie in it.
    pub files: u64,
    /// The sum of their lengths.
    pub bytes: u64,
}

/// Whether a folder is named as a day: four digits, two and two, with a hyphen between them, a month and a day that
/// a calendar has.
#[must_use]
pub fn is_day(name: &str) -> bool {
    let mut parts = name.split('-');
    let mut part = |letters: usize| {
        let part = parts.next()?;
        let fits = part.len() == letters && part.bytes().all(|byte| byte.is_ascii_digit());
        part.parse::<u32>().ok().filter(|_| fits)
    };
    let (Some(_), Some(month), Some(day)) = (part(4), part(2), part(2)) else {
        return false;
    };
    parts.next().is_none() && (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// What a folder holds, as its line says it: `18 files · 47.5 KiB`.
fn holds(count: u64, of: &str, size_bytes: u64) -> String {
    format!("{} · {}", counted(count, of), bytes(size_bytes))
}

/// The side list: the folder as the settings name it with all that it holds, then every day, the newest first.
/// `None` is a folder that is not there yet.
#[must_use]
pub fn lines(folder: &str, days: Option<&[Day]>) -> Vec<Line> {
    let Some(days) = days.filter(|days| !days.is_empty()) else {
        // A folder that is not there cannot be opened; an empty one can.
        let line = Line::does(folder, Act::Folder(None)).keyed(NOTHING);
        return vec![line.only_where(days.is_some())];
    };
    let all_bytes = days
        .iter()
        .fold(0_u64, |sum, day| sum.saturating_add(day.bytes));
    let count = u64::try_from(days.len()).unwrap_or(u64::MAX);
    let all = holds(count, "day", all_bytes);
    let mut newest_first: Vec<&Day> = days.iter().collect();
    newest_first.sort_by(|one, other| other.name.cmp(&one.name));
    let of_day = |day: &Day| {
        let holds = holds(day.files, "file", day.bytes);
        Line::does(&day.name, Act::Folder(Some(day.name.clone()))).keyed(&holds)
    };
    let first = Line::does(folder, Act::Folder(None)).keyed(&all);
    std::iter::once(first)
        .chain(newest_first.into_iter().map(of_day))
        .collect()
}

/// The time, the moment and the sessions that run: by these a look decides.
#[derive(Debug, Clone, Copy)]
pub struct Rule<'a> {
    /// What was changed longer ago than this goes.
    pub older_than: Duration,
    /// The moment of the look.
    pub now: SystemTime,
    /// The sessions of the terminals that run, in every window.
    pub running: &'a [Uuid],
}

/// What a look knows of one thing that lies in the folder of a day.
#[derive(Debug, Clone, Copy)]
pub struct Found<'a> {
    /// Its name.
    pub name: &'a str,
    /// Whether it is a plain file: no folder, and no link to anything.
    pub is_plain: bool,
    /// When it was last changed.
    pub changed: SystemTime,
}

/// What a look does with what it found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It is deleted.
    Goes,
    /// It stays: it is not older than the time, or its date lies in the time to come.
    Young,
    /// It stays: its terminal runs.
    Runs,
    /// It stays: it is no saved text of Draken's.
    Foreign,
}

/// The session of a saved text by its name: a uuid as Draken writes it, alone or followed by the gap and more, and
/// the ending.
fn session_of(name: &str) -> Option<Uuid> {
    let title = name.strip_suffix(ENDING)?;
    let (session, rest) = title.split_at_checked(SESSION)?;
    if !rest.is_empty() && !rest.starts_with(GAP) {
        return None;
    }
    let read = Uuid::try_parse(session).ok()?;
    (read.as_hyphenated().to_string() == session).then_some(read)
}

/// Whether a time deletes what was found, and why not.
#[must_use]
pub fn fate(found: &Found<'_>, rule: &Rule<'_>) -> Fate {
    let Some(session) = session_of(found.name).filter(|_| found.is_plain) else {
        return Fate::Foreign;
    };
    if rule.running.contains(&session) {
        return Fate::Runs;
    }
    match rule.now.duration_since(found.changed) {
        Ok(age) if age > rule.older_than => Fate::Goes,
        // A date in the time to come: the clock was set back, and the file is young.
        Ok(_) | Err(_) => Fate::Young,
    }
}

/// The order to delete the saved text that is older than a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prune {
    /// The folder of the days, as the settings name it.
    pub folder: String,
    /// What was changed longer ago than this goes.
    pub older_than: Duration,
    /// The sessions of the terminals that run, in every window.
    pub running: Vec<Uuid>,
}

/// What came of a look, in counts: it has no name of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pruned {
    /// Deleted.
    pub deleted: u64,
    /// Kept as young.
    pub young: u64,
    /// Kept because its terminal runs.
    pub running: u64,
    /// Not Draken's, and left alone.
    pub foreign: u64,
    /// Could not be looked at or deleted.
    pub failed: u64,
    /// Why the first of those could not.
    pub why: Option<io::ErrorKind>,
}

impl Pruned {
    /// Counts what became of one thing that was found.
    pub const fn count(&mut self, fate: Fate) {
        match fate {
            Fate::Goes => self.deleted += 1,
            Fate::Young => self.young += 1,
            Fate::Runs => self.running += 1,
            Fate::Foreign => self.foreign += 1,
        }
    }

    /// Counts one thing that could not be looked at or deleted, and keeps why the first could not.
    pub fn count_failed(&mut self, why: io::ErrorKind) {
        self.failed += 1;
        self.why.get_or_insert(why);
    }

    /// Whether everything that was seen since these counts was deleted, and something was: the folder of a day that
    /// was gone through since then is empty, as far as this look knows.
    #[must_use]
    pub const fn emptied_since(&self, before: &Self) -> bool {
        let deleted = self.deleted - before.deleted;
        deleted > 0 && deleted == self.seen() - before.seen()
    }

    /// Everything the look saw.
    #[must_use]
    pub const fn seen(&self) -> u64 {
        self.deleted + self.young + self.running + self.foreign + self.failed
    }

    /// What the operator is told of what was deleted; nothing when nothing was.
    #[must_use]
    pub fn said(&self, ttl: Ttl) -> Option<String> {
        let time = ttl.told();
        match self.deleted {
            0 => None,
            1 => Some(format!("1 saved text older than {time} is deleted")),
            many => Some(format!("{many} saved texts older than {time} are deleted")),
        }
    }

    /// What the operator is told of what could not be deleted; nothing when all went.
    #[must_use]
    pub fn said_of_failed(&self) -> Option<String> {
        let said = |kind: io::ErrorKind| kind.to_string();
        let why = self
            .why
            .map_or_else(|| "the disk does not say why".to_owned(), said);
        match self.failed {
            0 => None,
            1 => Some(format!("1 saved text could not be deleted: {why}")),
            many => Some(format!("{many} saved texts could not be deleted: {why}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION_ONE: &str = "0193f0a2-7c3e-7b1a-9f00-0123456789ab";
    const HOUR: Duration = Duration::from_secs(3_600);
    const DAY: Duration = Duration::from_secs(86_400);

    fn day(name: &str, files: u64, bytes: u64) -> Day {
        Day {
            name: name.to_owned(),
            files,
            bytes,
        }
    }

    fn said(lines: &[Line]) -> Vec<(&str, &str)> {
        lines
            .iter()
            .map(|line| (line.says.as_str(), line.key.as_str()))
            .collect()
    }

    #[test]
    fn a_folder_that_is_not_there_or_empty_has_nothing_saved_yet() {
        let none = lines("~/draken", None);
        assert_eq!(said(&none), [("~/draken", "nothing saved yet")]);
        assert_eq!(none[0].act, None, "what is not there is not opened");
        let empty = lines("~/draken", Some(&[]));
        assert_eq!(said(&empty), [("~/draken", "nothing saved yet")]);
        assert_eq!(empty[0].act, Some(Act::Folder(None)));
    }

    #[test]
    fn one_day_with_one_file_and_the_two_days_of_the_operator() {
        let one = lines("~/draken", Some(&[day("2026-12-24", 1, 418)]));
        assert_eq!(
            said(&one),
            [
                ("~/draken", "1 day · 418 bytes"),
                ("2026-12-24", "1 file · 418 bytes")
            ]
        );
        let two = [day("2026-12-23", 1, 418), day("2026-12-24", 18, 48_722)];
        let both = lines("~/texts", Some(&two));
        assert_eq!(
            said(&both),
            [
                ("~/texts", "2 days · 47.9 KiB"),
                ("2026-12-24", "18 files · 47.5 KiB"),
                ("2026-12-23", "1 file · 418 bytes"),
            ]
        );
        let acts: Vec<_> = both.iter().map(|line| line.act.clone()).collect();
        assert_eq!(
            acts,
            [
                Some(Act::Folder(None)),
                Some(Act::Folder(Some("2026-12-24".to_owned()))),
                Some(Act::Folder(Some("2026-12-23".to_owned()))),
            ]
        );
    }

    #[test]
    fn every_day_is_there_the_newest_first_and_sizes_are_told_as_elsewhere() {
        let days: Vec<Day> = (0..400_u64)
            .map(|index| {
                let name = format!(
                    "{}-{:02}-{:02}",
                    2026 + index / 336,
                    index / 28 % 12 + 1,
                    index % 28 + 1
                );
                day(&name, 0, 0)
            })
            .collect();
        let all = lines("~/draken", Some(&days));
        assert_eq!(all.len(), 401);
        assert_eq!(all[0].key, "400 days · 0 bytes");
        assert_eq!(all[1].says, "2027-03-08");
        assert_eq!(all[400].says, "2026-01-01");
        let names: Vec<&str> = all[1..].iter().map(|line| line.says.as_str()).collect();
        assert!(names.windows(2).all(|two| two[0] > two[1]));
        let sizes = [
            day("2026-01-01", 0, 0),
            day("2026-01-02", 1, 1 << 10),
            day("2026-01-03", 2, 3 << 30),
        ];
        let told = lines("~/draken", Some(&sizes));
        assert_eq!(
            said(&told)[1..],
            [
                ("2026-01-03", "2 files · 3 GiB"),
                ("2026-01-02", "1 file · 1 KiB"),
                ("2026-01-01", "0 files · 0 bytes"),
            ]
        );
    }

    #[test]
    fn only_a_name_of_a_day_is_a_day() {
        for name in ["2026-12-24", "1999-01-01", "2026-02-31"] {
            assert!(is_day(name), "{name}");
        }
        for name in [
            "2026-12-24 ",
            "2026-13-01",
            "2026-00-10",
            "2026-12-00",
            "2026-12-32",
            "26-12-24",
            "2026-1-2",
            "2026-12-24-1",
            "2026_12_24",
            "+026-12-24",
            "notes",
            "..",
            "",
        ] {
            assert!(!is_day(name), "{name:?}");
        }
    }

    fn rule(older_than: Duration, running: &[Uuid]) -> Rule<'_> {
        Rule {
            older_than,
            now: SystemTime::UNIX_EPOCH + 1_000 * DAY,
            running,
        }
    }

    fn of(name: &str, age: Duration, older_than: Duration) -> Fate {
        let found = Found {
            name,
            is_plain: true,
            changed: SystemTime::UNIX_EPOCH + 1_000 * DAY - age,
        };
        fate(&found, &rule(older_than, &[]))
    }

    #[test]
    fn what_is_older_than_the_time_goes_and_what_is_not_stays() {
        let name = format!("{SESSION_ONE}_shop.txt");
        assert_eq!(of(&name, 25 * HOUR, 24 * HOUR), Fate::Goes);
        assert_eq!(of(&name, 23 * HOUR, 24 * HOUR), Fate::Young);
        assert_eq!(of(&name, 24 * HOUR, 24 * HOUR), Fate::Young, "not older");
        assert_eq!(of(&name, 31 * DAY, 30 * DAY), Fate::Goes);
        assert_eq!(of(&name, 29 * DAY, 30 * DAY), Fate::Young);
        let alone = format!("{SESSION_ONE}.txt");
        assert_eq!(of(&alone, 31 * DAY, 30 * DAY), Fate::Goes);
        let numbered = format!("{SESSION_ONE}_shop_2.txt");
        assert_eq!(of(&numbered, 31 * DAY, 30 * DAY), Fate::Goes);
    }

    #[test]
    fn a_date_in_the_time_to_come_is_young() {
        let found = Found {
            name: &format!("{SESSION_ONE}.txt"),
            is_plain: true,
            changed: SystemTime::UNIX_EPOCH + 1_001 * DAY,
        };
        assert_eq!(fate(&found, &rule(HOUR, &[])), Fate::Young);
    }

    #[test]
    fn the_text_of_a_session_that_runs_stays_at_any_age() {
        let session = Uuid::try_parse(SESSION_ONE).unwrap();
        let other = Uuid::try_parse("0193f0a2-7c3e-7b1a-9f00-0123456789ac").unwrap();
        let found = Found {
            name: &format!("{SESSION_ONE}_shop.txt"),
            is_plain: true,
            changed: SystemTime::UNIX_EPOCH,
        };
        assert_eq!(fate(&found, &rule(HOUR, &[other, session])), Fate::Runs);
        assert_eq!(fate(&found, &rule(HOUR, &[other])), Fate::Goes);
    }

    #[test]
    fn what_is_not_drakens_stays_at_any_age() {
        let old = 1_000 * DAY;
        for name in [
            format!("{SESSION_ONE}_shop.part"),
            format!("{SESSION_ONE}.text"),
            SESSION_ONE.to_owned(),
            format!("{SESSION_ONE}shop.txt"),
            format!("{SESSION_ONE}-shop.txt"),
            format!("x{SESSION_ONE}.txt"),
            "0193F0A2-7C3E-7B1A-9F00-0123456789AB.txt".to_owned(),
            "0193f0a27c3e7b1a9f000123456789ab_shop.txt".to_owned(),
            "0193f0a2-7c3e-7b1a-9f00-0123456789a.txt".to_owned(),
            "notes.txt".to_owned(),
            ".DS_Store".to_owned(),
            ".txt".to_owned(),
            "é193f0a2-7c3e-7b1a-9f00-0123456789ab.txt".to_owned(),
            String::new(),
        ] {
            assert_eq!(of(&name, old, HOUR), Fate::Foreign, "{name:?}");
        }
        let link_or_folder = Found {
            name: &format!("{SESSION_ONE}.txt"),
            is_plain: false,
            changed: SystemTime::UNIX_EPOCH,
        };
        assert_eq!(fate(&link_or_folder, &rule(HOUR, &[])), Fate::Foreign);
    }

    #[test]
    fn a_day_is_empty_when_all_that_was_seen_in_it_was_deleted() {
        let before = Pruned {
            deleted: 4,
            young: 2,
            ..Pruned::default()
        };
        let after = |deleted, young, failed| Pruned {
            deleted: before.deleted + deleted,
            young: before.young + young,
            failed,
            ..Pruned::default()
        };
        assert!(after(3, 0, 0).emptied_since(&before));
        assert!(!after(0, 0, 0).emptied_since(&before), "nothing was in it");
        assert!(!after(3, 1, 0).emptied_since(&before), "a young one stays");
        assert!(!after(3, 0, 1).emptied_since(&before), "one could not go");
        assert!(!after(0, 2, 0).emptied_since(&before));
    }

    #[test]
    fn what_was_deleted_is_said_in_counts() {
        let pruned = |deleted, failed| Pruned {
            deleted,
            young: 3,
            running: 2,
            foreign: 1,
            failed,
            why: (failed > 0).then_some(io::ErrorKind::PermissionDenied),
        };
        assert_eq!(pruned(0, 0).said(Ttl::Days(30)), None);
        assert_eq!(pruned(0, 0).said_of_failed(), None);
        assert_eq!(
            pruned(12, 0).said(Ttl::Days(30)).as_deref(),
            Some("12 saved texts older than 30 days are deleted")
        );
        assert_eq!(
            pruned(1, 0).said(Ttl::Hours(1)).as_deref(),
            Some("1 saved text older than 1 hour is deleted")
        );
        assert_eq!(
            pruned(4, 1).said_of_failed().as_deref(),
            Some("1 saved text could not be deleted: permission denied")
        );
        assert_eq!(
            pruned(4, 3).said_of_failed().as_deref(),
            Some("3 saved texts could not be deleted: permission denied")
        );
        assert_eq!(pruned(4, 3).seen(), 13);
    }
}
