//! What can go wrong outside, told apart by what failed.

use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::PathBuf;

/// The cause a library gave.
pub type Cause = Box<dyn StdError + Send + Sync>;

/// A call that left the process and failed.
#[derive(Debug)]
pub enum Error {
    /// A file or folder.
    File {
        /// What was being done.
        doing: &'static str,
        /// To which file.
        path: PathBuf,
        /// Why it failed.
        cause: io::Error,
    },
    /// A file, or a text for one, above its limit.
    TooLarge {
        /// Which file.
        path: PathBuf,
        /// The limit in bytes.
        limit_bytes: usize,
    },
    /// The clipboard.
    Clipboard {
        /// What was being done.
        doing: &'static str,
        /// Why it failed.
        cause: Cause,
    },
    /// A Mac notification.
    Notice {
        /// Why it failed.
        cause: Cause,
    },
    /// Another program.
    Program {
        /// Which program.
        program: String,
        /// Why it could not be started.
        cause: io::Error,
    },
    /// A program that ended without what was asked of it.
    Said {
        /// Which program.
        program: &'static str,
        /// What is wrong with its answer.
        wrong: &'static str,
    },
    /// The interface of the Wi-Fi has no address.
    NoWifi,
    /// A port that nobody can be listened to at.
    Listening {
        /// The port.
        port: u16,
        /// Why it failed.
        cause: io::Error,
    },
    /// The certificate, its key, or random numbers.
    Encryption {
        /// What was being done.
        doing: &'static str,
        /// Why it failed.
        cause: Cause,
    },
    /// A file that is not as Draken wrote it.
    Damaged {
        /// Which file.
        path: PathBuf,
    },
    /// The graphics chip or the window.
    Picture {
        /// What was being done.
        doing: &'static str,
        /// Why it failed.
        cause: Cause,
    },
    /// The picture is not there for the moment; the next try may have it.
    PictureNotReady {
        /// What the system said.
        said: &'static str,
    },
    /// No answer inside the time limit.
    Late {
        /// What did not answer.
        what: &'static str,
    },
    /// The queue of a helper is full, or the helper is gone.
    Busy {
        /// Which helper.
        what: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File { doing, path, cause } => write!(f, "{doing} {}: {cause}", path.display()),
            Self::TooLarge { path, limit_bytes } => {
                write!(f, "{} is over {limit_bytes} bytes", path.display())
            }
            Self::Clipboard { doing, cause } => write!(f, "{doing} the clipboard: {cause}"),
            Self::Notice { cause } => write!(f, "showing a notification: {cause}"),
            Self::Program { program, cause } => write!(f, "starting {program}: {cause}"),
            Self::NoWifi => f.write_str("No Wi-Fi"),
            Self::Listening { port, cause } => write!(f, "listening at port {port}: {cause}"),
            Self::Said { program, wrong } => write!(f, "{program}: {wrong}"),
            Self::Damaged { path } => write!(f, "{} is damaged", path.display()),
            Self::Encryption { doing, cause } | Self::Picture { doing, cause } => {
                write!(f, "{doing}: {cause}")
            }
            Self::PictureNotReady { said } => {
                write!(f, "the window has no picture to draw on: {said}")
            }
            Self::Late { what } => write!(f, "{what} did not answer in time"),
            Self::Busy { what } => write!(f, "{what} takes no more work"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::File { cause, .. }
            | Self::Program { cause, .. }
            | Self::Listening { cause, .. } => Some(cause),
            Self::Clipboard { cause, .. }
            | Self::Notice { cause }
            | Self::Encryption { cause, .. }
            | Self::Picture { cause, .. } => Some(cause.as_ref()),
            Self::TooLarge { .. }
            | Self::NoWifi
            | Self::Said { .. }
            | Self::Damaged { .. }
            | Self::PictureNotReady { .. }
            | Self::Late { .. }
            | Self::Busy { .. } => None,
        }
    }
}
