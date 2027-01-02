//! A world a test controls: every call can fail or hang, and every shell is a puppet.

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

use draken::error::Error;
use draken::history::{Day, Prune, Pruned};
use draken::outside::{
    Air, AirLimits, AirNews, Keeps, Outside, SaveOrder, Scroll, Select, Shell, ShellEvent,
    ShellOrder, Size, ToldColours, Wake, WholeText,
};
use draken::phone::does::Said;
use draken::phone::gate::PhoneId;
use draken::phone::order::AirOrder;
use draken::phone::rows::Shown;
use draken::phone::words::Drum;
use draken::screen::Screen;
use uuid::Uuid;

/// How a call goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Goes {
    #[default]
    Well,
    Wrong,
    /// It does not come back before the test says so.
    Nowhere,
}

/// A shell as the test sees it.
#[derive(Default)]
pub struct Puppet {
    pub order: Option<ShellOrder>,
    pub sent: Vec<u8>,
    pub screen: Screen,
    pub output: bool,
    pub events: VecDeque<ShellEvent>,
    pub size: Option<Size>,
    /// How often it was told a size after its start.
    pub resizes: usize,
    pub copies: usize,
    pub scrolled: Vec<Scroll>,
    pub keeps: Option<Keeps>,
    pub selected: Option<String>,
    pub selects: Vec<Select>,
    pub told: Option<ToldColours>,
    pub hung_up: bool,
    pub ignores_hang_up: bool,
    /// Everything it holds, when it is saved.
    pub text: String,
}

pub type Strings = Arc<Mutex<Puppet>>;

struct PuppetShell(Strings);

struct PuppetText(Strings);

impl WholeText for PuppetText {
    fn write(&self, into: &mut dyn io::Write) -> io::Result<()> {
        into.write_all(self.0.lock().unwrap().text.as_bytes())
    }
}

/// A text as it was saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub session: Uuid,
    pub folder: String,
    pub stands_in: Option<String>,
    pub text: String,
}

impl Shell for PuppetShell {
    fn send(&mut self, bytes: Vec<u8>) -> bool {
        self.0.lock().unwrap().sent.extend(bytes);
        true
    }

    fn resize(&mut self, size: Size) {
        let mut puppet = self.0.lock().unwrap();
        puppet.resizes += 1;
        puppet.size = Some(size);
    }

    fn copy(&self, into: &mut Screen) {
        let mut puppet = self.0.lock().unwrap();
        puppet.copies += 1;
        into.clone_from(&puppet.screen);
    }

    fn take_output(&mut self) -> bool {
        std::mem::take(&mut self.0.lock().unwrap().output)
    }

    fn next_event(&mut self) -> Option<ShellEvent> {
        self.0.lock().unwrap().events.pop_front()
    }

    fn scroll(&mut self, by: Scroll) {
        let mut puppet = self.0.lock().unwrap();
        if by == Scroll::Bottom {
            puppet.screen.scrolled_back = 0;
        }
        puppet.scrolled.push(by);
    }

    fn keep(&mut self, keeps: Keeps) {
        self.0.lock().unwrap().keeps = Some(keeps);
    }

    fn select(&mut self, change: Select) {
        self.0.lock().unwrap().selects.push(change);
    }

    fn selected(&self) -> Option<String> {
        self.0.lock().unwrap().selected.clone()
    }

    fn text(&self) -> Box<dyn WholeText> {
        Box::new(PuppetText(Arc::clone(&self.0)))
    }

    fn clear_scrollback(&mut self) {}

    fn told_colours(&mut self, told: ToldColours) {
        self.0.lock().unwrap().told = Some(told);
    }

    fn stop(&mut self) {
        self.0.lock().unwrap().hung_up = true;
    }

    fn stopped(&self) -> bool {
        let puppet = self.0.lock().unwrap();
        puppet.hung_up && !puppet.ignores_hang_up
    }
}

#[derive(Default)]
pub struct State {
    pub goes: BTreeMap<&'static str, Goes>,
    pub calls: BTreeMap<&'static str, usize>,
    pub settings: Option<String>,
    /// Counts the changes of the settings file; its date is made of it.
    pub edits: u64,
    pub look: Option<String>,
    pub clipboard: Option<String>,
    pub notices: Vec<String>,
    pub shells: Vec<Strings>,
    pub saved: Vec<Saved>,
    /// The days in the folder of the saved text; `None` when there is no such folder.
    pub days: Option<Vec<Day>>,
    /// The folders that were read for the menu, as they were named.
    pub read_folders: Vec<String>,
    /// The orders to delete old saved text, and what the world answers to each.
    pub prunes: Vec<Prune>,
    pub pruned: Pruned,
    /// The folders that were opened: that of all days as it was named, and the day.
    pub opened: Vec<(String, Option<String>)>,
    /// Every talk with a phone that was started.
    pub airs: Vec<Waves>,
    /// Whether the animations of the Mac are switched off.
    pub is_calm: bool,
    /// What a talk tells when it starts, of a phone that was paired before.
    pub kept: VecDeque<AirNews>,
}

/// The world.
#[derive(Default)]
pub struct World {
    pub state: Mutex<State>,
    freed: Condvar,
}

impl World {
    pub fn goes(&self, call: &'static str, how: Goes) {
        self.state.lock().unwrap().goes.insert(call, how);
        self.freed.notify_all();
    }

    pub fn calls(&self, call: &'static str) -> usize {
        self.state
            .lock()
            .unwrap()
            .calls
            .get(call)
            .copied()
            .unwrap_or(0)
    }

    /// All calls made so far, but those that look at the settings file.
    pub fn all_calls(&self) -> usize {
        let state = self.state.lock().unwrap();
        state
            .calls
            .iter()
            .filter(|(name, _)| **name != "settings_stamp")
            .map(|(_, count)| count)
            .sum()
    }

    pub fn edit(&self, settings: &str) {
        let mut state = self.state.lock().unwrap();
        state.settings = Some(settings.to_owned());
        state.edits += 1;
    }

    /// The last talk with a phone that was started.
    pub fn air(&self) -> Waves {
        Arc::clone(self.state.lock().unwrap().airs.last().unwrap())
    }

    pub fn shell(&self, index: usize) -> Strings {
        Arc::clone(&self.state.lock().unwrap().shells[index])
    }

    fn call(&self, name: &'static str) -> Result<(), io::Error> {
        let mut state = self.state.lock().unwrap();
        *state.calls.entry(name).or_default() += 1;
        // Only a test that forgets to free its call ever waits this long.
        let limit = Duration::from_secs(30); // constant: far above any test
        let hangs = |state: &mut State| state.goes.get(name) == Some(&Goes::Nowhere);
        let (state, _) = self.freed.wait_timeout_while(state, limit, hangs).unwrap();
        match state.goes.get(name) {
            Some(Goes::Wrong) => Err(io::Error::other("the test says no")),
            _ => Ok(()),
        }
    }

    fn file(&self, name: &'static str) -> Result<(), Error> {
        self.call(name).map_err(|cause| Error::File {
            doing: "using",
            path: PathBuf::from("the file"),
            cause,
        })
    }
}

/// The talk with a phone as a test sees it.
#[derive(Default)]
pub struct Aired {
    pub limits: Option<AirLimits>,
    pub orders: Vec<AirOrder>,
    /// What it tells next.
    pub news: VecDeque<AirNews>,
    /// What the phone was shown.
    pub shown: Vec<Drum>,
    /// The screens they were shown, each with its phone.
    pub screens: Vec<(PhoneId, Option<Shown>)>,
    /// What it was told of what it wanted.
    pub said: Vec<(PhoneId, Said)>,
    pub has_ended: bool,
}

pub type Waves = Arc<Mutex<Aired>>;

struct PuppetAir(Waves);

impl Air for PuppetAir {
    fn order(&mut self, order: AirOrder) {
        self.0.lock().unwrap().orders.push(order);
    }

    fn next(&mut self) -> Option<AirNews> {
        self.0.lock().unwrap().news.pop_front()
    }

    fn show(&mut self, drum: Drum) {
        self.0.lock().unwrap().shown.push(drum);
    }

    fn show_screen(&mut self, who: PhoneId, screen: Option<Shown>) {
        self.0.lock().unwrap().screens.push((who, screen));
    }

    fn say(&mut self, who: PhoneId, said: Said) {
        self.0.lock().unwrap().said.push((who, said));
    }

    fn stop(&mut self) {
        self.0.lock().unwrap().has_ended = true;
    }

    fn stopped(&self) -> bool {
        self.0.lock().unwrap().has_ended
    }
}

impl Outside for World {
    fn start_air(&self, limits: AirLimits, first: AirOrder, _: Wake) -> Box<dyn Air> {
        let mut state = self.state.lock().unwrap();
        let aired = Aired {
            limits: Some(limits),
            // With nothing kept there is nothing to listen for, and it ends by itself.
            has_ended: first == AirOrder::AsKept && state.kept.is_empty(),
            news: state.kept.clone(),
            orders: vec![first],
            ..Aired::default()
        };
        let waves = Arc::new(Mutex::new(aired));
        state.airs.push(Arc::clone(&waves));
        Box::new(PuppetAir(waves))
    }

    fn day(&self) -> u64 {
        9
    }

    fn settings_stamp(&self) -> Result<Option<SystemTime>, Error> {
        self.file("settings_stamp")?;
        let state = self.state.lock().unwrap();
        Ok(state
            .settings
            .as_ref()
            .map(|_| SystemTime::UNIX_EPOCH + Duration::from_secs(state.edits)))
    }

    fn read_settings(&self, most_bytes: usize) -> Result<Option<String>, Error> {
        self.file("read_settings")?;
        let settings = self.state.lock().unwrap().settings.clone();
        match settings {
            Some(text) if text.len() > most_bytes => Err(Error::TooLarge {
                path: PathBuf::from("the file"),
                limit_bytes: most_bytes,
            }),
            // The tests begin with a terminal, as Draken did before the called drum, unless they say how it starts.
            Some(text) if !text.contains("start =") => {
                Ok(Some(format!("{text}\nstart = \"terminal\"")))
            }
            other => Ok(other),
        }
    }

    fn open_settings(&self) -> Result<(), Error> {
        self.file("open_settings")
    }

    fn read_look(&self, _: usize) -> Result<Option<String>, Error> {
        self.file("read_look")?;
        Ok(self.state.lock().unwrap().look.clone())
    }

    fn write_look(&self, text: &str) -> Result<(), Error> {
        self.file("write_look")?;
        self.state.lock().unwrap().look = Some(text.to_owned());
        Ok(())
    }

    fn write_zsh_part(&self) -> Result<(), Error> {
        self.file("write_zsh_part")
    }

    fn save(&self, order: &SaveOrder) -> Result<String, Error> {
        self.file("save")?;
        let mut text = Vec::new();
        order.text.write(&mut text).unwrap();
        let saved = &mut self.state.lock().unwrap().saved;
        saved.push(Saved {
            session: order.session,
            folder: order.folder.clone(),
            stands_in: order.stands_in.clone(),
            text: String::from_utf8(text).unwrap(),
        });
        Ok(format!("the file {}", saved.len()))
    }

    fn read_saved(&self, folder: &str) -> Result<Option<Vec<Day>>, Error> {
        self.file("read_saved")?;
        let mut state = self.state.lock().unwrap();
        state.read_folders.push(folder.to_owned());
        Ok(state.days.clone())
    }

    fn prune_saved(&self, order: &Prune) -> Result<Pruned, Error> {
        self.file("prune_saved")?;
        let mut state = self.state.lock().unwrap();
        state.prunes.push(order.clone());
        Ok(state.pruned.clone())
    }

    fn open_folder(&self, folder: &str, day: Option<&str>) -> Result<(), Error> {
        self.file("open_folder")?;
        let opened = (folder.to_owned(), day.map(str::to_owned));
        self.state.lock().unwrap().opened.push(opened);
        Ok(())
    }

    fn start_shell(&self, order: &ShellOrder, _: Wake) -> Result<Box<dyn Shell>, Error> {
        self.call("start_shell").map_err(|cause| Error::Program {
            program: "shell".to_owned(),
            cause,
        })?;
        let puppet = Puppet {
            order: Some(order.clone()),
            told: Some(order.told),
            size: Some(order.size),
            screen: super::text::screen(order.size.columns, order.size.rows, &[">"]),
            ..Puppet::default()
        };
        let strings = Arc::new(Mutex::new(puppet));
        self.state.lock().unwrap().shells.push(Arc::clone(&strings));
        Ok(Box::new(PuppetShell(strings)))
    }

    fn read_clipboard(&self) -> Result<Option<String>, Error> {
        let failed = |cause: io::Error| Error::Clipboard {
            doing: "reading",
            cause: cause.into(),
        };
        self.call("read_clipboard").map_err(failed)?;
        Ok(self.state.lock().unwrap().clipboard.clone())
    }

    fn write_clipboard(&self, text: String) -> Result<(), Error> {
        let failed = |cause: io::Error| Error::Clipboard {
            doing: "writing",
            cause: cause.into(),
        };
        self.call("write_clipboard").map_err(failed)?;
        self.state.lock().unwrap().clipboard = Some(text);
        Ok(())
    }

    fn show_notice(&self, title: &str, text: &str) -> Result<(), Error> {
        self.call("show_notice").map_err(|cause| Error::Notice {
            cause: cause.into(),
        })?;
        self.state
            .lock()
            .unwrap()
            .notices
            .push(format!("{title}: {text}"));
        Ok(())
    }
}
