//! Everything Draken asks of the world, in two traits: a test puts its own world in their place.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use uuid::Uuid;

use crate::config::Prompt;
use crate::error::Error;
use crate::history::{Day, Prune, Pruned};
use crate::phone::does::{Does, Said};
use crate::phone::gate::PhoneId;
use crate::phone::rows::Shown;
use crate::phone::told::Told;
use crate::phone::words::Drum;
use crate::screen::Screen;
use crate::theme::{Colour, Palette};

/// Wakes the window's thread; it may be called from any thread, as often as one likes.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What a new terminal starts with.
#[derive(Debug, Clone, PartialEq)]
pub struct ShellOrder {
    /// Tells its marks from other titles.
    pub token: String,
    /// The program; empty is the operator's own shell.
    pub program: String,
    /// The locale where none is set.
    pub lang: String,
    /// Whose prompt is shown.
    pub prompt: Prompt,
    /// The folder it starts in; `None` is the one Draken was started in.
    pub folder: Option<PathBuf>,
    /// Its size.
    pub size: Size,
    /// How many of its newest lines it keeps in memory.
    pub scrollback_lines: usize,
    /// How much older text it keeps on the disk.
    pub keeps: Keeps,
    /// How many of its events may wait.
    pub events_max: usize,
    /// The colours it tells programs that ask.
    pub told: ToldColours,
}

/// How much old text a terminal keeps on the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keeps {
    /// The most bytes.
    pub max_bytes: u64,
    /// What always stays free on the disk.
    pub free_min_bytes: u64,
}

/// Why old lines of a terminal are gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gone {
    /// There are more than it keeps.
    Most,
    /// The disk is nearly full.
    Disk,
    /// They could not be written.
    Failed(String),
}

/// The size of a terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// In columns.
    pub columns: usize,
    /// In rows.
    pub rows: usize,
    /// Of one cell, in pixels.
    pub cell: [u16; 2],
}

/// The colours a program is told when it asks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToldColours {
    /// The 256 colours.
    pub palette: Palette,
    /// The letters.
    pub letters: Colour,
    /// The background.
    pub background: Colour,
}

/// Something a terminal reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    /// A title, or a mark in one.
    Title(String),
    /// The title is taken back.
    TitleGone,
    /// A program put this on the clipboard.
    Copied(String),
    /// The bell.
    Bell,
    /// So many events were lost, because they came faster than they were taken.
    Lost(usize),
    /// Its oldest lines are gone. Each reason is told once.
    Gone(Gone),
    /// The program ended with this code, or by a signal.
    Ended(Option<i32>),
}

/// How far to scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// So many lines back, or forward when it is below zero.
    Lines(i32),
    /// A page back.
    PageUp,
    /// A page forward.
    PageDown,
    /// To the newest line.
    Bottom,
    /// So many lines back from the newest one.
    To(usize),
}

/// What a selection takes at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grain {
    /// Single letters.
    Letters,
    /// Words.
    Words,
    /// Rows.
    Rows,
}

/// A place in a selection: a cell on the screen, and which half of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spot {
    /// The column.
    pub column: usize,
    /// The row on the screen.
    pub row: usize,
    /// Whether it is the right half.
    pub right_half: bool,
}

/// A change of what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Select {
    /// It starts here.
    From(Spot, Grain),
    /// It reaches to here.
    To(Spot),
    /// Nothing is selected.
    Nothing,
}

/// Everything a terminal holds, for a helper that writes it into a file.
pub trait WholeText: Send {
    /// Writes every line from the first to the last as plain text, as they are at the moment this is called.
    ///
    /// # Errors
    /// When it cannot be written.
    fn write(&self, into: &mut dyn io::Write) -> io::Result<()>;
}

/// The text of a terminal that is to be saved.
pub struct SaveOrder {
    /// The session, which names the file.
    pub session: Uuid,
    /// The folder in which the folders of the days are made, as the settings name it.
    pub folder: String,
    /// The folder the terminal stands in, if it is known.
    pub stands_in: Option<String>,
    /// The text.
    pub text: Box<dyn WholeText>,
}

/// One running program with its screen.
pub trait Shell: Send {
    /// Sends it bytes; false when it is gone.
    fn send(&mut self, bytes: Vec<u8>) -> bool;
    /// Tells it its size.
    fn resize(&mut self, size: Size);
    /// Copies what is on its screen.
    fn copy(&self, into: &mut Screen);
    /// Whether anything came from it since this was last asked, or old lines that were scrolled to. The first output
    /// after that wakes the desk, what follows does not.
    fn take_output(&mut self) -> bool;
    /// The next thing it reports.
    fn next_event(&mut self) -> Option<ShellEvent>;
    /// Scrolls in what it keeps. Lines from the disk come a moment later.
    fn scroll(&mut self, by: Scroll);
    /// Keeps so much old text on the disk from now on.
    fn keep(&mut self, keeps: Keeps);
    /// Changes what is selected.
    fn select(&mut self, change: Select);
    /// The text that is selected.
    fn selected(&self) -> Option<String>;
    /// Everything it holds.
    fn text(&self) -> Box<dyn WholeText>;
    /// Forgets what scrolled away.
    fn clear_scrollback(&mut self);
    /// Takes the colours it tells programs that ask.
    fn told_colours(&mut self, told: ToldColours);
    /// Hangs up. It does not wait.
    fn stop(&mut self);
    /// Whether everything of it has ended.
    fn stopped(&self) -> bool;
}

/// How the talk with a phone is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AirLimits {
    /// The port that is listened at.
    pub port: u16,
    /// The interface whose address that is.
    pub interface: String,
    /// An address in place of that one; empty is none.
    pub address: String,
    /// The page that the QR code opens.
    pub page: String,
    /// How long a code is good.
    pub code: Duration,
    /// How long a stranger may take for the finger.
    pub finger: Duration,
    /// How often the phone says that it is there.
    pub alive: Duration,
    /// After what silence the phone is gone.
    pub quiet: Duration,
    /// How long a handshake, a write or a child process may take.
    pub send: Duration,
    /// How many strangers are heard at once.
    pub doors: usize,
    /// How many phones are paired at most.
    pub most: usize,
    /// The largest message from the phone.
    pub message_max_bytes: usize,
    /// How often the address is looked at.
    pub look: Duration,
    /// Where the wait after a failure stops growing.
    pub look_max: Duration,
    /// The longest wait of an address after refusals.
    pub refuse_max: Duration,
}

/// What the talk with a phone is to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirOrder {
    /// What was kept: listen when phones are paired and wireless is on, and else end.
    AsKept,
    /// Show a code; the one before is thrown away.
    Code,
    /// Throw the code away.
    NoCode,
    /// Listen for the phones that are paired, and remember that.
    On,
    /// Listen no more, and remember that.
    Off,
    /// Forget this phone.
    Remove(PhoneId),
    /// Forget every phone.
    RemoveAll,
}

/// What happened in the talk with a phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AirNews {
    /// What is kept.
    Kept {
        /// The phones, each with its name.
        phones: Vec<(PhoneId, String)>,
        /// Whether they are listened for.
        is_on: bool,
    },
    /// A phone was paired, or one that is has scanned the code: that is used now.
    Paired {
        /// Its number.
        id: PhoneId,
        /// Its name.
        name: String,
    },
    /// There is no code, since as many are paired as may be.
    Full(usize),
    /// There is a code to show, with these letters.
    Code(Told),
    /// The time of the code is over.
    CodeOver,
    /// It listens.
    Listens,
    /// It cannot, and why. It tries again by itself.
    Fails(String),
    /// Something could not be written or deleted, and why.
    Trouble(String),
    /// A phone is in.
    In(PhoneId),
    /// A phone has left.
    Out(PhoneId),
    /// A phone wants something of a terminal.
    Does(PhoneId, Does),
}

/// The talk with a phone, on threads of its own. Nothing here waits.
pub trait Air: Send {
    /// Gives it an order.
    fn order(&mut self, order: AirOrder);
    /// The next thing that happened.
    fn next(&mut self) -> Option<AirNews>;
    /// What the drum of every phone shows from now on; what was not sent yet is not sent any more.
    fn show(&mut self, drum: Drum);
    /// The screen of the terminal that is open on a phone from now on, or that none is.
    fn show_screen(&mut self, who: PhoneId, screen: Option<Shown>);
    /// Tells a phone what came of something it wanted.
    fn say(&mut self, who: PhoneId, said: Said);
    /// Ends it.
    fn stop(&mut self);
    /// Whether all of it has ended, be it by a stop or because there is nothing to listen for.
    fn stopped(&self) -> bool;
}

/// Starts a shell. The engine provides it, and the Mac side calls it once everything else is ready.
pub type StartShell = fn(&ShellOrder, &Surroundings, Wake) -> Result<Box<dyn Shell>, Error>;

/// What a shell gets from the Mac.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surroundings {
    /// The program.
    pub program: String,
    /// The folder it starts in.
    pub folder: PathBuf,
    /// Its environment, on top of Draken's own.
    pub environment: Vec<(String, String)>,
    /// The folder on whose disk its old lines lie.
    pub old_lines: PathBuf,
}

/// The files, the clipboard, the notifications and the shells of the Mac. Every call may fail and any may hang, so
/// they are made by helper threads only.
pub trait Outside: Send + Sync {
    /// When the settings file was last changed; `None` when there is none.
    ///
    /// # Errors
    /// When the file cannot be looked at.
    fn settings_stamp(&self) -> Result<Option<SystemTime>, Error>;
    /// How many days have passed since 1970-01-01 where the operator is, in the time zone the Mac is set to; 0 when
    /// the clock stands before that.
    fn day(&self) -> u64;
    /// The settings file; `None` when there is none.
    ///
    /// # Errors
    /// When it cannot be read or is larger than `most_bytes`.
    fn read_settings(&self, most_bytes: usize) -> Result<Option<String>, Error>;
    /// Opens the settings file in an editor; makes it first when there is none.
    ///
    /// # Errors
    /// When it cannot be made or the editor cannot be started.
    fn open_settings(&self) -> Result<(), Error>;
    /// What the keys changed; `None` when nothing was.
    ///
    /// # Errors
    /// When it cannot be read or is larger than `most_bytes`.
    fn read_look(&self, most_bytes: usize) -> Result<Option<String>, Error>;
    /// Keeps what the keys changed.
    ///
    /// # Errors
    /// When it cannot be written.
    fn write_look(&self, text: &str) -> Result<(), Error>;
    /// Puts the zsh part in its place.
    ///
    /// # Errors
    /// When it cannot be written.
    fn write_zsh_part(&self) -> Result<(), Error>;
    /// Saves the text of a terminal in a new file, and answers how the operator is told where.
    ///
    /// # Errors
    /// When it cannot be written whole; then no file is left.
    fn save(&self, order: &SaveOrder) -> Result<String, Error>;
    /// What the folder of the saved text holds, by the name the settings give it: each day with the count and the
    /// size of its files, in no order; `None` when there is no such folder.
    ///
    /// # Errors
    /// When the folder or one of its days cannot be read.
    fn read_saved(&self, folder: &str) -> Result<Option<Vec<Day>>, Error>;
    /// Deletes the saved text that is older than the time of an order, and answers what came of it in counts.
    ///
    /// # Errors
    /// When the folder cannot be read.
    fn prune_saved(&self, order: &Prune) -> Result<Pruned, Error>;
    /// Opens a folder of the saved text in the Finder: that of a day by its name, or the folder of all days.
    ///
    /// # Errors
    /// When the folder is not there or the Finder cannot be asked.
    fn open_folder(&self, folder: &str, day: Option<&str>) -> Result<(), Error>;
    /// Starts a shell.
    ///
    /// # Errors
    /// When the program cannot be started.
    fn start_shell(&self, order: &ShellOrder, wake: Wake) -> Result<Box<dyn Shell>, Error>;
    /// Starts the talk with a phone, with this as its first order. It does not wait: what fails is told as news, and
    /// each news wakes.
    fn start_air(&self, limits: AirLimits, first: AirOrder, wake: Wake) -> Box<dyn Air>;
    /// The text on the clipboard; `None` when it holds none.
    ///
    /// # Errors
    /// When the clipboard cannot be read.
    fn read_clipboard(&self) -> Result<Option<String>, Error>;
    /// Puts text on the clipboard.
    ///
    /// # Errors
    /// When the clipboard refuses it.
    fn write_clipboard(&self, text: String) -> Result<(), Error>;
    /// Shows a Mac notification.
    ///
    /// # Errors
    /// When the Mac refuses it.
    fn show_notice(&self, title: &str, text: &str) -> Result<(), Error>;
}
