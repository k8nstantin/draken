//! The files, the clipboard and the notifications of this Mac.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use objc2_foundation::NSTimeZone;
use uuid::Uuid;

use crate::air::Talk;
use crate::air::mac_ground::MacGround;
use crate::config::{EXAMPLE, FALLBACK_SHELL, IDENTIFIER, NAME, OPEN, Places};
use crate::error::Error;
use crate::front::day_of;
use crate::history::{Day, Prune, Pruned, Rule, is_day};
use crate::mood::MARK_VARIABLE;
use crate::outside::{
    Air, AirLimits, Outside, SaveOrder, Shell, ShellOrder, StartShell, Surroundings, Wake,
};
use crate::phone::order::AirOrder;
use crate::prompt::ZSH_PART;
use crate::saved;
use crate::saving;
use crate::shape::OneOf;

/// The uuid of a new session, of version 7: it begins with the time, and in one run of Draken each is greater than the
/// one before.
#[must_use]
pub fn new_session() -> Uuid {
    Uuid::now_v7()
}

/// This Mac.
pub struct Mac {
    places: Places,
    folder: PathBuf,
    start: StartShell,
    /// Opened with the first use. Only the clipboard's helper takes it, so nobody waits for the lock.
    clipboard: Mutex<Option<arboard::Clipboard>>,
}

impl Mac {
    /// This Mac, with the folders of Draken and what starts a shell. Terminals begin in the folder Draken was started
    /// in; from the Dock that is the top of the disk, and then they begin at home.
    #[must_use]
    pub fn new(places: Places, start: StartShell) -> Self {
        let folder = env::current_dir()
            .ok()
            .filter(|folder| folder.parent().is_some()); // safe-because: home is used
        Self {
            folder: folder.unwrap_or_else(|| places.home.clone()),
            places,
            start,
            clipboard: Mutex::new(None),
        }
    }

    /// Lets notifications come from Draken. It fails when Draken runs outside its app, and then they come from no app.
    pub fn name_notices() {
        if let Err(error) = notify_rust::set_application(IDENTIFIER) {
            tracing::warn!(%error, next = "notifications without a name", "notifications could not be named");
        }
    }

    fn clipboard<T>(
        &self,
        doing: &'static str,
        run: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, Error> {
        let mut kept = self
            .clipboard
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let failed = |cause: arboard::Error| Error::Clipboard {
            doing,
            cause: cause.into(),
        };
        let mut clipboard = match kept.take() {
            Some(clipboard) => clipboard,
            None => arboard::Clipboard::new().map_err(failed)?,
        };
        let done = run(&mut clipboard);
        // One that failed is opened again next time.
        *kept = done.is_ok().then_some(clipboard);
        done.map_err(failed)
    }

    /// The folder of an order, or the one Draken was started in when that is gone. Its name stays out of the log.
    fn folder_for(&self, order: &ShellOrder) -> PathBuf {
        let wanted = order.folder.as_ref();
        if let Some(folder) = wanted.filter(|folder| folder.is_dir()) {
            return folder.clone();
        }
        if wanted.is_some() {
            tracing::warn!(
                next = "it starts where Draken was started",
                "the folder for a shell is gone"
            );
        }
        self.folder.clone()
    }

    fn surroundings(&self, order: &ShellOrder) -> Surroundings {
        let set = |name: &str| env::var(name).ok().filter(|value| !value.is_empty()); // safe-because: not set is usual
        let own = Some(order.program.clone()).filter(|program| !program.is_empty());
        let program = own
            .or_else(|| set("SHELL"))
            .unwrap_or_else(|| FALLBACK_SHELL.to_owned());
        let mut environment = vec![
            ("TERM", "xterm-256color".to_owned()),
            ("COLORTERM", "truecolor".to_owned()),
            ("TERM_PROGRAM", NAME.to_owned()),
            ("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION").to_owned()),
            (MARK_VARIABLE, order.token.clone()),
        ];
        if set("LANG").is_none() {
            environment.push(("LANG", order.lang.clone()));
        }
        if program.ends_with("zsh") {
            if let Some(folder) = set("ZDOTDIR") {
                environment.push(("DRAKEN_USER_ZDOTDIR", folder));
            }
            environment.push(("ZDOTDIR", self.places.zsh.display().to_string()));
            environment.push(("DRAKEN_PROMPT", order.prompt.name().to_owned()));
        }
        Surroundings {
            program,
            folder: self.folder_for(order),
            old_lines: self.places.old_lines.clone(),
            environment: environment
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        }
    }
}

fn failed(doing: &'static str, path: &Path) -> impl FnOnce(io::Error) -> Error {
    let path = path.to_owned();
    move |cause| Error::File { doing, path, cause }
}

/// Lets the Mac open a file or a folder with the program that it has for it; `how` is a mark for that program.
fn open(how: Option<&str>, path: &Path) -> Result<(), Error> {
    let refused = |cause| Error::Program {
        program: OPEN.to_owned(),
        cause,
    };
    let status = Command::new(OPEN)
        .args(how)
        .arg(path)
        .status()
        .map_err(refused)?;
    if status.success() {
        Ok(())
    } else {
        Err(refused(io::Error::other(status.to_string())))
    }
}

/// Reads a small file; `None` when there is none.
fn read(path: &Path, most_bytes: usize) -> Result<Option<String>, Error> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(failed("reading", path)(error)),
    };
    let mut text = String::new();
    let limit = u64::try_from(most_bytes)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let mut start = file.take(limit);
    let read = start.read_to_string(&mut text); // bounded-by: most_bytes, by the line above
    read.map_err(failed("reading", path))?;
    if text.len() > most_bytes {
        return Err(Error::TooLarge {
            path: path.to_owned(),
            limit_bytes: most_bytes,
        });
    }
    Ok(Some(text))
}

/// Writes a file whole: whoever reads it sees the old text or the new one, never a part.
fn write(path: &Path, text: &str) -> Result<(), Error> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(failed("making the folder of", path))?;
    }
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let new = PathBuf::from(new);
    fs::write(&new, text).map_err(failed("writing", &new))?;
    fs::rename(&new, path).map_err(failed("writing", path))
}

impl Outside for Mac {
    fn start_air(&self, limits: AirLimits, first: AirOrder, wake: Wake) -> Box<dyn Air> {
        let ground = Arc::new(MacGround::new(self.places.phone.clone()));
        Box::new(Talk::start(ground, limits, first, wake))
    }

    fn day(&self) -> u64 {
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        // The time zone the Mac is set to, summer time counted; it is asked each time, for it may change.
        let ahead = NSTimeZone::localTimeZone().secondsFromGMT();
        let ahead = i64::try_from(ahead).unwrap_or(0);
        day_of(since.map_or(0, |since| since.as_secs()), ahead)
    }

    fn settings_stamp(&self) -> Result<Option<SystemTime>, Error> {
        let path = &self.places.settings;
        match fs::metadata(path).and_then(|about| about.modified()) {
            Ok(stamp) => Ok(Some(stamp)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(failed("looking at", path)(error)),
        }
    }

    fn read_settings(&self, most_bytes: usize) -> Result<Option<String>, Error> {
        read(&self.places.settings, most_bytes)
    }

    fn open_settings(&self) -> Result<(), Error> {
        let path = &self.places.settings;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed("making the folder of", path))?;
        }
        // The operator's file is never written over: it is made only when there is none.
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(mut file) => file
                .write_all(EXAMPLE.as_bytes())
                .map_err(failed("writing", path))?,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(failed("making", path)(error)),
        }
        open(Some("-t"), path)
    }

    fn read_saved(&self, folder: &str) -> Result<Option<Vec<Day>>, Error> {
        saved::read(&self.places.folder(folder))
    }

    fn prune_saved(&self, order: &Prune) -> Result<Pruned, Error> {
        let rule = Rule {
            older_than: order.older_than,
            now: SystemTime::now(),
            running: &order.running,
        };
        saved::prune(&self.places.folder(&order.folder), &rule)
    }

    fn open_folder(&self, folder: &str, day: Option<&str>) -> Result<(), Error> {
        let mut path = self.places.folder(folder);
        path.extend(day);
        // Only the folder of a day is ever opened under it: a name of another shape could lead anywhere. And the
        // folder is asked for first, so that one that is gone is told with its cause: the Mac's program says only
        // that it failed.
        let asked = match day {
            Some(day) if !is_day(day) => Err(io::ErrorKind::InvalidInput.into()),
            Some(_) | None => fs::metadata(&path),
        };
        asked.map_err(failed("opening", &path))?;
        open(None, &path)
    }

    fn read_look(&self, most_bytes: usize) -> Result<Option<String>, Error> {
        read(&self.places.look, most_bytes)
    }

    fn write_look(&self, text: &str) -> Result<(), Error> {
        write(&self.places.look, text)
    }

    fn write_zsh_part(&self) -> Result<(), Error> {
        write(&self.places.zsh.join(".zshenv"), ZSH_PART)
    }

    fn start_shell(&self, order: &ShellOrder, wake: Wake) -> Result<Box<dyn Shell>, Error> {
        (self.start)(order, &self.surroundings(order), wake)
    }

    fn save(&self, order: &SaveOrder) -> Result<String, Error> {
        let place = saving::save(order, &self.places.folder(&order.folder), &saving::today()?)?;
        Ok(self.places.said(&place))
    }

    fn read_clipboard(&self) -> Result<Option<String>, Error> {
        self.clipboard("reading", |clipboard| match clipboard.get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(error),
        })
    }

    fn write_clipboard(&self, text: String) -> Result<(), Error> {
        self.clipboard("writing", |clipboard| clipboard.set_text(text))
    }

    fn show_notice(&self, title: &str, text: &str) -> Result<(), Error> {
        let shown = notify_rust::Notification::new()
            .summary(title)
            .body(text)
            .show();
        shown.map(drop).map_err(|cause| Error::Notice {
            cause: cause.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_session_has_a_uuid_of_version_seven_that_comes_after_the_one_before() {
        let sessions: Vec<Uuid> = (0..1_000).map(|_| new_session()).collect();
        assert!(sessions.iter().all(|one| one.get_version_num() == 7));
        assert!(sessions.windows(2).all(|two| two[0] < two[1]));
        let names: Vec<String> = sessions.iter().map(Uuid::to_string).collect();
        assert!(names.iter().all(|name| name.len() == 36));
        assert!(names.windows(2).all(|two| two[0] < two[1]));
    }
}
