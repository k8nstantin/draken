//! Draken: the app, and the few things it does without a window.

use std::cell::Cell;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::{env, panic};

use draken::config::{Config, Places};
use draken::lanes::Files;
use draken::log::Log;
use draken::mac::{Mac, new_session};
use draken::outside::Outside;
use draken::settings::Settings;
use draken::shape::Live;
use draken::{app, engine, letters, tell};
use tracing::error;

const HELP: &str = "draken                    opens the terminal
draken --settings         prints every parameter in force, and what was refused
draken tell WORD          tells the monster of this terminal how an agent feels
draken agent-hooks        prints what Claude Code's settings need for that
";

fn main() -> ExitCode {
    let words: Vec<String> = env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        [] => return open(),
        ["tell", word] => tell::tell(word),
        ["agent-hooks"] => print(&tell::agent_hooks(&program())),
        ["--settings"] => print_settings(),
        ["--help" | "-h"] => print(HELP),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("not understood\n{HELP}"),
        )),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => complain(&error.to_string()),
    }
}

fn print(text: &str) -> io::Result<()> {
    io::stdout().lock().write_all(text.as_bytes())
}

/// Says what went wrong where the operator started Draken; from the Dock nobody reads it, but the log has it too.
fn complain(what: &str) -> ExitCode {
    match writeln!(io::stderr().lock(), "draken: {what}") {
        Ok(()) => ExitCode::FAILURE,
        Err(_) => ExitCode::from(74), // constant: the number for "the output is gone"
    }
}

/// This program, for the hooks of an agent.
fn program() -> String {
    env::current_exe().map_or_else(
        |_| env!("CARGO_PKG_NAME").to_owned(),
        |path| path.display().to_string(),
    )
}

fn places() -> Option<Places> {
    env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| Places::under(PathBuf::from(home)))
}

/// The same as `places`, or the reason there are none.
fn places_or_why() -> io::Result<Places> {
    places()
        .ok_or_else(|| io::Error::other("HOME is not set, so there is no place for the settings"))
}

fn print_settings() -> io::Result<()> {
    let mac = Mac::new(places_or_why()?, engine::start);
    let most = Config::default().config_max_bytes;
    let read = || -> Result<Files, draken::error::Error> {
        Ok(Files {
            stamp: None,
            settings: mac.read_settings(most)?,
            look: mac.read_look(most)?,
        })
    };
    let files = read().map_err(|error| io::Error::other(error.to_string()))?;
    let mut settings = Settings::default();
    let unreadable = settings.take(&files);
    let (config, refused) = settings.config();
    let mut text = String::new();
    for entry in config.entries() {
        let when = match entry.live {
            Live::Yes => "",
            Live::NewTerminals => "    # for new terminals",
            Live::No => "    # with the next start",
        };
        text.push_str(&format!("{} = {}{when}\n", entry.name, entry.value));
    }
    for wrong in unreadable {
        text.push_str(&format!("# refused: {wrong}\n"));
    }
    for wrong in refused {
        text.push_str(&format!("# refused: {} {}\n", wrong.name, wrong.wants));
    }
    print(&text)
}

fn open() -> ExitCode {
    let places = match places_or_why() {
        Ok(places) => places,
        Err(error) => return complain(&error.to_string()),
    };
    let config = Config::default();
    let log = Log::start(places.log.clone(), config.log_max_bytes, config.events_max);
    log.take_over();
    panic::set_hook(Box::new(|about| {
        // Only the place: the message could hold what is on the screen.
        let place = about.location().map(ToString::to_string);
        error!(place, next = "this thread ends", "a bug");
    }));
    Mac::name_notices();
    let outside: Arc<dyn Outside> = Arc::new(Mac::new(places, engine::start));
    let count = Cell::new(0_u64);
    let random = RandomState::new();
    let chance = Rc::new(move || {
        count.set(count.get() + 1);
        random.hash_one(count.get())
    });
    let ran = app::run(
        outside,
        || Box::new(letters::MacFonts::find()),
        chance,
        Rc::new(new_session),
        log.clone(),
    );
    if let Err(error) = &ran {
        error!(%error, next = "Draken ends", "no window");
    }
    let written = log.finish(config.stop_secs);
    match (ran, written) {
        (Ok(()), true) => ExitCode::SUCCESS,
        (Ok(()), false) => complain("the last lines may be missing from the log"),
        (Err(error), _) => complain(&error.to_string()),
    }
}
