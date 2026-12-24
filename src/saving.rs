//! Writes the text of a terminal into a file of its own, in a folder for each day.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::DATE;
use crate::error::Error;
use crate::outside::SaveOrder;

/// The most bytes of a folder's name in the name of a file. constant: with the time and a number it fits any Mac disk.
const NAME: usize = 200;
/// How many files of one second and one folder are told apart by a number. constant: no hand saves as fast.
const SAME: usize = 1_000;

/// The day and the time, each as it names a folder or a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// Such as `2026-12-23`.
    pub day: String,
    /// Such as `08.31.24`.
    pub time: String,
}

/// The day and the time on this Mac, where the operator is.
///
/// # Errors
/// When the Mac's own program for it does not say.
pub fn now() -> Result<Moment, Error> {
    let failed = |cause| Error::Program {
        program: DATE.to_owned(),
        cause,
    };
    let said = Command::new(DATE)
        .arg("+%Y-%m-%d %H.%M.%S")
        .output()
        .map_err(failed)?;
    let text = String::from_utf8_lossy(&said.stdout).trim().to_owned();
    match text.split_once(' ') {
        Some((day, time)) if said.status.success() => Ok(Moment {
            day: day.to_owned(),
            time: time.to_owned(),
        }),
        _ => Err(failed(io::Error::other(said.status.to_string()))),
    }
}

/// Writes the text of an order into a new file under this folder, which only the operator can read. A file that is
/// there already is never written over. Answers where it is.
///
/// # Errors
/// When it cannot be written whole; then no file is left.
pub fn save(order: &SaveOrder, folder: &Path, moment: &Moment) -> Result<PathBuf, Error> {
    let day = folder.join(&moment.day);
    let failed = |doing: &'static str, path: &Path| {
        let path = path.to_owned();
        move |cause| Error::File { doing, path, cause }
    };
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&day)
        .map_err(failed("making", &day))?;
    let place = claim(&day, &title(order, moment)).map_err(failed("making a file in", &day))?;
    let part = place.with_extension("part");
    let written = write(order, &part).and_then(|()| fs::rename(&part, &place));
    written.map(|()| place.clone()).map_err(|cause| {
        for half in [&part, &place] {
            if let Err(error) = fs::remove_file(half)
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(%error, next = "it stays", "what was written of a text cannot be removed");
            }
        }
        failed("writing", &place)(cause)
    })
}

/// The name of the file without its ending: the time, and the name of the folder the terminal stands in.
fn title(order: &SaveOrder, moment: &Moment) -> String {
    let stands_in = order.stands_in.as_deref().map(Path::new);
    let name = stands_in.and_then(Path::file_name);
    let Some(name) = name.map(|name| name.to_string_lossy().into_owned()) else {
        return moment.time.clone();
    };
    let mut short = String::new();
    for char in name.chars() {
        if short.len() + char.len_utf8() > NAME {
            break;
        }
        short.push(char);
    }
    format!("{} {short}", moment.time)
}

/// Makes the empty file, so that no other text can take its name. A name that is taken gets a number.
fn claim(day: &Path, title: &str) -> io::Result<PathBuf> {
    for number in 1..=SAME {
        let name = if number == 1 {
            format!("{title}.txt")
        } else {
            format!("{title} {number}.txt")
        };
        let place = day.join(name);
        match new_file(&place) {
            Ok(_) => return Ok(place),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn new_file(place: &Path) -> io::Result<fs::File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(place)
}

fn write(order: &SaveOrder, part: &Path) -> io::Result<()> {
    let mut file = BufWriter::new(new_file(part)?);
    order.text.write(&mut file)?;
    file.flush()?;
    file.get_ref().sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outside::WholeText;
    use std::os::unix::fs::PermissionsExt;

    struct Said(&'static str, bool);

    impl WholeText for Said {
        fn write(&self, into: &mut dyn Write) -> io::Result<()> {
            into.write_all(self.0.as_bytes())?;
            into.flush()?;
            if self.1 {
                Ok(())
            } else {
                Err(io::ErrorKind::StorageFull.into())
            }
        }
    }

    fn order(stands_in: Option<&str>, text: &'static str, well: bool) -> SaveOrder {
        SaveOrder {
            folder: String::new(),
            stands_in: stands_in.map(str::to_owned),
            text: Box::new(Said(text, well)),
        }
    }

    fn moment() -> Moment {
        Moment {
            day: "2026-12-23".to_owned(),
            time: "08.31.24".to_owned(),
        }
    }

    /// A folder that is gone after the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("draken-{name}-{}", std::process::id())))
        }

        fn files(&self) -> Vec<String> {
            let all = fs::read_dir(self.0.join("2026-12-23")).unwrap();
            let mut names: Vec<_> = all
                .map(|one| one.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_text_gets_a_file_of_its_own_that_only_the_operator_reads() {
        let folder = Folder::new("own");
        let here = Some("/Users/me/my shöp");
        let first = save(&order(here, "one\n", true), &folder.0, &moment()).unwrap();
        let second = save(&order(here, "two\n", true), &folder.0, &moment()).unwrap();
        save(&order(None, "three\n", true), &folder.0, &moment()).unwrap();
        save(&order(Some("/"), "four\n", true), &folder.0, &moment()).unwrap();
        let wanted = [
            "08.31.24 2.txt",
            "08.31.24 my shöp 2.txt",
            "08.31.24 my shöp.txt",
            "08.31.24.txt",
        ];
        assert_eq!(folder.files(), wanted);
        assert_eq!(fs::read_to_string(&first).unwrap(), "one\n");
        assert_eq!(fs::read_to_string(second).unwrap(), "two\n");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&first), 0o600);
        assert_eq!(mode(first.parent().unwrap()), 0o700);
    }

    #[test]
    fn a_text_that_cannot_be_written_whole_leaves_no_file() {
        let folder = Folder::new("half");
        let failed = save(&order(None, "half", false), &folder.0, &moment());
        assert!(failed.unwrap_err().to_string().contains("08.31.24.txt"));
        assert_eq!(folder.files(), Vec::<String>::new());
    }

    #[test]
    fn a_folder_with_a_very_long_name_is_cut_and_not_in_the_middle_of_a_letter() {
        let long = format!("/tmp/{}", "ü".repeat(127));
        let title = title(&order(Some(&long), "", true), &moment());
        assert_eq!(title, format!("08.31.24 {}", "ü".repeat(100)));
    }

    #[test]
    fn the_mac_tells_the_day_and_the_time() {
        let Moment { day, time } = now().unwrap();
        assert_eq!(day.split('-').map(str::len).collect::<Vec<_>>(), [4, 2, 2]);
        assert_eq!(time.split('.').map(str::len).collect::<Vec<_>>(), [2, 2, 2]);
    }
}
