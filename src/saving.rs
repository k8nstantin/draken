//! Writes the text of a terminal into a file of its own, in a folder for each day.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::DATE;
use crate::error::Error;
use crate::outside::SaveOrder;

/// The most bytes of a folder's name in the name of a file. constant: with the uuid, a number and the
/// ending it fits the 255 bytes of any Mac disk.
const NAME: usize = 200;
/// What stands between the parts of a file's name, and for each white space of a folder's name. constant: a name with a
/// space in it is several words to a shell.
const GAP: char = '_';
/// How many files of one session and one folder are told apart by a number. constant: no hand saves as often in a day.
const SAME: usize = 1_000;

/// The day on this Mac, where the operator is, as it names a folder: such as `2026-12-23`.
///
/// # Errors
/// When the Mac's own program for it does not say.
pub fn today() -> Result<String, Error> {
    let failed = |cause| Error::Program {
        program: DATE.to_owned(),
        cause,
    };
    let said = Command::new(DATE)
        .arg("+%Y-%m-%d")
        .output()
        .map_err(failed)?;
    let day = String::from_utf8_lossy(&said.stdout).trim().to_owned();
    if said.status.success() && !day.is_empty() {
        Ok(day)
    } else {
        Err(failed(io::Error::other(said.status.to_string())))
    }
}

/// Writes the text of an order into a new file under this folder, which only the operator can read. A file that is
/// there already is never written over. Answers where it is.
///
/// # Errors
/// When it cannot be written whole; then no file is left.
pub fn save(order: &SaveOrder, folder: &Path, day: &str) -> Result<PathBuf, Error> {
    let day = folder.join(day);
    let failed = |doing: &'static str, path: &Path| {
        let path = path.to_owned();
        move |cause| Error::File { doing, path, cause }
    };
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&day)
        .map_err(failed("making", &day))?;
    let place = claim(&day, &title(order)).map_err(failed("making a file in", &day))?;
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

/// The name of the file without its ending: the uuid of the session, and the name of the folder the terminal stands in.
/// It has no white space.
fn title(order: &SaveOrder) -> String {
    let stands_in = order.stands_in.as_deref().map(Path::new);
    let name = stands_in.and_then(Path::file_name);
    let Some(name) = name.map(|name| name.to_string_lossy().into_owned()) else {
        return order.session.to_string();
    };
    let mut short = String::new();
    for char in name.chars() {
        let char = if char.is_whitespace() { GAP } else { char };
        if short.len() + char.len_utf8() > NAME {
            break;
        }
        short.push(char);
    }
    format!("{}{GAP}{short}", order.session)
}

/// Makes the empty file, so that no other text can take its name. A name that is taken gets a number.
fn claim(day: &Path, title: &str) -> io::Result<PathBuf> {
    for number in 1..=SAME {
        let name = if number == 1 {
            format!("{title}.txt")
        } else {
            format!("{title}{GAP}{number}.txt")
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
    use uuid::{Uuid, uuid};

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

    /// The first and the second session of these tests.
    const FIRST: Uuid = uuid!("019b5120-7c3e-7a41-9d52-3f8e6b1c0a77");
    const SECOND: Uuid = uuid!("019b5164-e0b8-7f06-8c19-a4d27e905b3c");
    const DAY: &str = "2026-12-23";

    fn order(session: Uuid, stands_in: Option<&str>, text: &'static str) -> SaveOrder {
        SaveOrder {
            session,
            folder: String::new(),
            stands_in: stands_in.map(str::to_owned),
            text: Box::new(Said(text, true)),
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
        let saved = |order| save(&order, &folder.0, DAY).unwrap();
        let first = saved(order(FIRST, here, "one\n"));
        let second = saved(order(FIRST, here, "two\n"));
        saved(order(SECOND, None, "three\n"));
        saved(order(SECOND, Some("/"), "four\n"));
        let wanted = [
            "019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_my_shöp.txt",
            "019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_my_shöp_2.txt",
            "019b5164-e0b8-7f06-8c19-a4d27e905b3c.txt",
            "019b5164-e0b8-7f06-8c19-a4d27e905b3c_2.txt",
        ];
        assert_eq!(folder.files(), wanted);
        assert!(first.ends_with(wanted[0]) && second.ends_with(wanted[1]));
        assert_eq!(fs::read_to_string(&first).unwrap(), "one\n");
        assert_eq!(fs::read_to_string(second).unwrap(), "two\n");
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&first), 0o600);
        assert_eq!(mode(first.parent().unwrap()), 0o700);
    }

    #[test]
    fn no_white_space_of_a_folder_gets_into_the_name_of_a_file() {
        let folder = Folder::new("white");
        let here = "/Users/me/a b\tc\nd\u{a0}e  f";
        save(&order(FIRST, Some(here), "one\n"), &folder.0, DAY).unwrap();
        assert_eq!(
            folder.files(),
            ["019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_a_b_c_d_e__f.txt"]
        );
    }

    #[test]
    fn two_folders_that_ask_for_one_name_get_two_files() {
        let folder = Folder::new("alike");
        let saved = |here, text| save(&order(FIRST, Some(here), text), &folder.0, DAY).unwrap();
        let all = [
            saved("/a 2", "one\n"),
            saved("/a", "two\n"),
            saved("/a", "three\n"),
        ];
        assert_eq!(
            folder.files(),
            [
                "019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_a.txt",
                "019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_a_2.txt",
                "019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_a_3.txt",
            ]
        );
        let texts = all.map(|one| fs::read_to_string(one).unwrap());
        assert_eq!(texts, ["one\n", "two\n", "three\n"]);
    }

    #[test]
    fn a_text_that_cannot_be_written_whole_leaves_no_file() {
        let folder = Folder::new("half");
        let half = SaveOrder {
            text: Box::new(Said("half", false)),
            ..order(FIRST, None, "")
        };
        let failed = save(&half, &folder.0, DAY).unwrap_err().to_string();
        assert!(failed.contains("019b5120-7c3e-7a41-9d52-3f8e6b1c0a77.txt"));
        assert_eq!(folder.files(), Vec::<String>::new());
    }

    #[test]
    fn a_folder_with_a_very_long_name_is_cut_and_not_in_the_middle_of_a_letter() {
        let folder = Folder::new("long");
        let long = format!("/tmp/{}", "ü".repeat(127));
        for _ in 0..2 {
            save(&order(FIRST, Some(&long), "long\n"), &folder.0, DAY).unwrap();
        }
        let cut = format!("{FIRST}_{}", "ü".repeat(100));
        assert_eq!(
            folder.files(),
            [format!("{cut}.txt"), format!("{cut}_2.txt")]
        );
        // The disk took the names with their longest number and ending too.
        let longest = folder.0.join(DAY).join(format!("{cut}_{SAME}.part"));
        new_file(&longest).unwrap();
    }

    #[test]
    fn the_mac_tells_the_day() {
        let day = today().unwrap();
        assert_eq!(day.split('-').map(str::len).collect::<Vec<_>>(), [4, 2, 2]);
    }
}
