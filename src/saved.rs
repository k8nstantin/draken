//! Goes through the folder of the saved text once, folder by folder and file by file, and counts or deletes by what
//! `history` answers. It holds one line for each day and the counts, never the names of the files.

use std::fs::{self, DirEntry};
use std::io;
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::error::Error;
use crate::history::{Day, Fate, Found, Pruned, Rule, fate, is_day};

/// What was being done when the disk refused, as the error says it. constant: the words of the error.
const READ: &str = "reading";
const LOOK: &str = "looking into";

fn failed<'a>(doing: &'static str, path: &'a Path) -> impl Fn(io::Error) -> Error + 'a {
    move |cause| Error::File {
        doing,
        path: path.to_owned(),
        cause,
    }
}

/// What lies directly in the folder of the saved text.
#[derive(Default)]
struct Top {
    /// The folders that are named as a day, each with its name.
    days: Vec<(String, PathBuf)>,
    /// How much else lies there: it is not entered, not read and not followed, a link named as a day too.
    others: u64,
}

/// `None` when there is no such folder.
fn top_of(folder: &Path) -> Result<Option<Top>, Error> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed(READ, folder)(error)),
    };
    let mut top = Top::default();
    // bounded-by: what lies directly in one folder
    for entry in entries {
        let entry = entry.map_err(failed(READ, folder))?;
        // A link is no folder here: what kind it is, is asked of the link itself.
        let kind = entry.file_type().map_err(failed(LOOK, folder))?;
        let name = entry.file_name();
        match name.to_str().filter(|name| kind.is_dir() && is_day(name)) {
            Some(name) => top.days.push((name.to_owned(), entry.path())),
            None => top.others += 1,
        }
    }
    Ok(Some(top))
}

/// What the folder of the saved text holds: each day with the count and the size of its plain files, in no order.
/// `None` when there is no such folder.
///
/// # Errors
/// When the folder or one of its days cannot be read.
pub fn read(folder: &Path) -> Result<Option<Vec<Day>>, Error> {
    let Some(top) = top_of(folder)? else {
        return Ok(None);
    };
    let days = top.days.iter().map(|(name, day)| count(name, day));
    days.collect::<Result<_, _>>().map(Some)
}

fn count(name: &str, day: &Path) -> Result<Day, Error> {
    let mut held = Day {
        name: name.to_owned(),
        files: 0,
        bytes: 0,
    };
    // bounded-by: what lies directly in the folder of one day
    for entry in fs::read_dir(day).map_err(failed(READ, day))? {
        let entry = entry.map_err(failed(READ, day))?;
        let about = entry.metadata().map_err(failed(LOOK, day))?;
        if about.is_file() {
            held.files += 1;
            held.bytes = held.bytes.saturating_add(about.len());
        }
    }
    Ok(held)
}

/// Deletes the saved text that the rule lets go, and the folder of a day that is empty after that. What cannot be
/// deleted does not stop the rest. Answers the counts; without a folder all are zero.
///
/// # Errors
/// When the folder cannot be read.
pub fn prune(folder: &Path, rule: &Rule<'_>) -> Result<Pruned, Error> {
    let mut pruned = Pruned::default();
    let Some(top) = top_of(folder)? else {
        return Ok(pruned);
    };
    pruned.foreign = top.others;
    for (_, day) in &top.days {
        prune_day(day, rule, &mut pruned);
    }
    Ok(pruned)
}

fn prune_day(day: &Path, rule: &Rule<'_>, pruned: &mut Pruned) {
    let entries = match fs::read_dir(day) {
        Ok(entries) => entries,
        Err(error) => return pruned.count_failed(error.kind()),
    };
    let before = pruned.clone();
    // bounded-by: what lies directly in the folder of one day
    for entry in entries {
        match prune_one(entry, rule) {
            Ok(fate) => pruned.count(fate),
            Err(error) => pruned.count_failed(error.kind()),
        }
    }
    if !pruned.emptied_since(&before) {
        return;
    }
    // It refuses a folder that is not empty, so nothing that came in the meantime is lost.
    if let Err(error) = fs::remove_dir(day) {
        warn!(%error, next = "the folder stays", "the empty folder of a day is not removed");
    }
}

fn prune_one(entry: io::Result<DirEntry>, rule: &Rule<'_>) -> io::Result<Fate> {
    let entry = entry?;
    // Of a link this tells of the link, not of what it points to.
    let about = entry.metadata()?;
    let name = entry.file_name();
    // A name that is no text is none that Draken wrote.
    let Some(name) = name.to_str() else {
        return Ok(Fate::Foreign);
    };
    let found = Found {
        name,
        is_plain: about.is_file(),
        changed: about.modified()?,
    };
    let fate = fate(&found, rule);
    if fate == Fate::Goes {
        fs::remove_file(entry.path())?;
    }
    Ok(fate)
}

#[cfg(test)]
mod tests {
    use std::fs::{File, Permissions};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::time::{Duration, SystemTime};

    use uuid::Uuid;

    use super::*;

    const ONE: &str = "019b5120-7c3e-7a41-9d52-3f8e6b1c0a77";
    const TWO: &str = "019b5164-e0b8-7f06-8c19-a4d27e905b3c";
    const HOUR: Duration = Duration::from_secs(3_600);
    const DAY: Duration = Duration::from_secs(86_400);

    /// A folder that is gone after the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("draken-{name}-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        /// The moment of the look in every test.
        fn now() -> SystemTime {
            SystemTime::UNIX_EPOCH + 20_000 * DAY
        }

        /// A file of so many bytes that was changed so long before the look.
        fn file(&self, place: &str, bytes: usize, age: Duration) -> PathBuf {
            let path = self.0.join(place);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, vec![b'x'; bytes]).unwrap();
            let file = File::options().write(true).open(&path).unwrap();
            file.set_modified(Self::now() - age).unwrap();
            path
        }

        fn has(&self, place: &str) -> bool {
            self.0.join(place).symlink_metadata().is_ok()
        }

        fn prune(&self, older_than: Duration, running: &[Uuid]) -> Pruned {
            let rule = Rule {
                older_than,
                now: Self::now(),
                running,
            };
            prune(&self.0, &rule).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // A day that a test closed is opened again, or it could not be removed after a test that failed.
            for inner in fs::read_dir(&self.0).unwrap() {
                let inner = inner.unwrap().path();
                if inner.is_dir() && !inner.is_symlink() {
                    fs::set_permissions(&inner, Permissions::from_mode(0o700)).unwrap();
                }
            }
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_folder_that_is_not_there_is_none_and_an_empty_one_has_no_day() {
        let folder = Folder::new("saved-none");
        assert_eq!(read(&folder.0.join("gone")).unwrap(), None);
        assert_eq!(read(&folder.0).unwrap(), Some(Vec::new()));
        let rule = Rule {
            older_than: HOUR,
            now: Folder::now(),
            running: &[],
        };
        let gone = prune(&folder.0.join("gone"), &rule).unwrap();
        assert_eq!(gone, Pruned::default());
        assert!(!folder.has("gone"), "it is not made by looking");
    }

    #[test]
    fn each_day_is_counted_with_its_plain_files_and_nothing_else_is() {
        let folder = Folder::new("saved-read");
        folder.file(&format!("2026-12-24/{ONE}_shop.txt"), 48_000, HOUR);
        folder.file(&format!("2026-12-24/{TWO}.txt"), 722, HOUR);
        folder.file(&format!("2026-12-23/{ONE}.txt"), 418, DAY);
        folder.file("2026-12-22/inner/deep.txt", 5, DAY);
        folder.file("notes/2026-12-24.txt", 7, DAY);
        folder.file("stray.txt", 9, DAY);
        folder.file("2026-12-99/x.txt", 11, DAY);
        symlink(folder.0.join("notes"), folder.0.join("2026-12-21")).unwrap();
        symlink(
            folder.0.join("stray.txt"),
            folder.0.join("2026-12-23/link.txt"),
        )
        .unwrap();
        let mut days = read(&folder.0).unwrap().unwrap();
        days.sort_by(|one, other| one.name.cmp(&other.name));
        let held: Vec<(&str, u64, u64)> = days
            .iter()
            .map(|day| (day.name.as_str(), day.files, day.bytes))
            .collect();
        assert_eq!(
            held,
            [
                ("2026-12-22", 0, 0),
                ("2026-12-23", 1, 418),
                ("2026-12-24", 2, 48_722)
            ]
        );
    }

    #[test]
    fn what_is_older_than_the_time_goes_and_a_day_left_empty_with_it() {
        let folder = Folder::new("saved-old");
        let old = format!("2026-12-01/{ONE}_shop.txt");
        let young = format!("2026-12-02/{ONE}_shop.txt");
        let beside = format!("2026-12-02/{TWO}.txt");
        folder.file(&old, 10, 25 * HOUR);
        folder.file(&young, 10, 23 * HOUR);
        folder.file(&beside, 10, 25 * HOUR);
        let pruned = folder.prune(24 * HOUR, &[]);
        assert_eq!((pruned.deleted, pruned.young, pruned.seen()), (2, 1, 3));
        assert!(!folder.has(&old) && !folder.has(&beside) && folder.has(&young));
        assert!(!folder.has("2026-12-01"), "the day that is left empty");
        assert!(folder.has("2026-12-02"), "the day with a file left");
        // With 30 days one of 31 goes, and the folder of all days stays when it is empty.
        let month = Folder::new("saved-month");
        month.file(&old, 10, 31 * DAY);
        let pruned = month.prune(30 * DAY, &[]);
        assert_eq!((pruned.deleted, pruned.seen()), (1, 1));
        assert!(!month.has("2026-12-01"));
        assert!(month.0.is_dir(), "the folder of all days is never removed");
    }

    #[test]
    fn a_session_that_runs_and_a_date_to_come_stay() {
        let folder = Folder::new("saved-runs");
        let runs = format!("2026-12-01/{ONE}_shop.txt");
        let ended = format!("2026-12-01/{TWO}_shop.txt");
        let to_come = format!("2026-12-03/{TWO}.txt");
        folder.file(&runs, 10, 500 * DAY);
        folder.file(&ended, 10, 500 * DAY);
        let ahead = folder.file(&to_come, 10, Duration::ZERO);
        let file = File::options().write(true).open(ahead).unwrap();
        file.set_modified(Folder::now() + DAY).unwrap();
        let pruned = folder.prune(HOUR, &[Uuid::try_parse(ONE).unwrap()]);
        assert_eq!(
            (pruned.deleted, pruned.running, pruned.young, pruned.seen()),
            (1, 1, 1, 3)
        );
        assert!(folder.has(&runs) && !folder.has(&ended) && folder.has(&to_come));
    }

    #[test]
    fn what_is_not_drakens_stays_at_any_age() {
        let folder = Folder::new("saved-foreign");
        let old = 900 * DAY;
        let stays = [
            format!("2026-12-01/{ONE}_shop.text"),
            "2026-12-01/notes.txt".to_owned(),
            format!("2026-12-01/{ONE}_shop.part"),
            format!("notes/{ONE}_shop.txt"),
            format!("{ONE}_shop.txt"),
            format!("2026-12-01/inner/{ONE}_shop.txt"),
            format!("elsewhere/{TWO}.txt"),
        ];
        for place in &stays {
            folder.file(place, 10, old);
        }
        // A link to a file, named as a saved text, and a link to a folder, named as a day.
        let link = format!("2026-12-01/{TWO}_link.txt");
        symlink(folder.0.join(&stays[3]), folder.0.join(&link)).unwrap();
        symlink(folder.0.join("elsewhere"), folder.0.join("2026-11-30")).unwrap();
        let pruned = folder.prune(HOUR, &[]);
        assert_eq!(pruned.deleted, 0);
        // In the folder: notes, elsewhere, the stray file and the link to a folder; in the day: three files, a folder
        // and the link to a file.
        assert_eq!((pruned.foreign, pruned.seen()), (9, 9));
        for place in stays.iter().chain([&link, &"2026-11-30".to_owned()]) {
            assert!(folder.has(place), "{place}");
        }
    }

    #[test]
    fn a_file_that_cannot_be_deleted_does_not_stop_the_others() {
        let folder = Folder::new("saved-failed");
        let held = format!("2026-12-01/{ONE}_shop.txt");
        let free = format!("2026-12-02/{TWO}_shop.txt");
        folder.file(&held, 10, 9 * DAY);
        folder.file(&free, 10, 9 * DAY);
        let day = folder.0.join("2026-12-01");
        // Nothing can be taken out of a folder that may not be written.
        fs::set_permissions(&day, Permissions::from_mode(0o500)).unwrap();
        let pruned = folder.prune(DAY, &[]);
        fs::set_permissions(&day, Permissions::from_mode(0o700)).unwrap();
        assert_eq!((pruned.deleted, pruned.failed, pruned.seen()), (1, 1, 2));
        assert!(folder.has(&held) && !folder.has(&free));
        assert_eq!(pruned.why, Some(io::ErrorKind::PermissionDenied));
        let said = pruned.said_of_failed().unwrap();
        assert_eq!(said, "1 saved text could not be deleted: permission denied");
    }
}
