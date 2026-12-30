//! A desk that runs in real time: real shells, real fonts, the real chip, and no window.

use std::cell::{Cell, RefCell};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::{Duration, Instant};

use draken::config::Places;
use draken::desk::{Desk, Order, Ways};
use draken::engine;
use draken::error::Error;
use draken::frame::{Canvas, Frame};
use draken::letters::MacFonts;
use draken::mac::{Mac, new_session};
use draken::store::{Fonts, Upload};

use super::chip::Chip;

/// The largest screen here: 5120 x 2880, where 14 pt gives about 300 x 85 cells.
pub const SCREEN: [u32; 2] = [5120, 2880];

/// Pixels of a point.
const SCALE: f32 = 2.0;

/// When each frame was handed over.
pub type Handed = Rc<RefCell<Vec<Instant>>>;

/// The chip's work for each frame while it is measured.
pub type Work = Rc<RefCell<Option<Vec<Duration>>>>;

/// How often a frame is painted again to measure the chip. One alone would mostly measure how the chip wakes up; many
/// would never fall between the work of other programs.
const AGAIN: u32 = 5;

/// A chip that is watched: what is painted on it, when, and how long that takes it.
#[derive(Clone)]
struct Watched {
    chip: Rc<RefCell<Chip>>,
    handed: Handed,
    work: Work,
}

impl Canvas for Watched {
    fn resize(&mut self, width: u32, height: u32) {
        self.chip.borrow_mut().resize(width, height);
    }

    fn begin(&mut self) -> Result<(), Error> {
        self.chip.borrow_mut().begin()
    }

    fn keep(&mut self, uploads: &[Upload]) {
        self.chip.borrow_mut().keep(uploads);
    }

    fn show(&mut self, frame: &Frame) -> Result<(), Error> {
        self.chip.borrow_mut().show(frame)?;
        self.handed.borrow_mut().push(Instant::now());
        if let Some(work) = self.work.borrow_mut().as_mut() {
            let mut chip = self.chip.borrow_mut();
            chip.wait();
            let start = Instant::now();
            for _ in 0..AGAIN {
                chip.show(frame)?;
            }
            chip.wait();
            work.push(start.elapsed() / AGAIN);
        }
        Ok(())
    }
}

pub struct Live {
    pub desk: Desk,
    pub chip: Rc<RefCell<Chip>>,
    pub handed: Handed,
    pub work: Work,
    /// The same of the window over the screen, for the drum.
    pub over_handed: Handed,
    pub over_work: Work,
    over: Option<Rc<RefCell<Chip>>>,
    window: [u32; 2],
    fonts: Box<dyn Fonts>,
    woken: Rc<Receiver<()>>,
    folder: Rc<Folder>,
}

/// The folder of a test, gone when the last window that used it is.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

impl Live {
    /// A desk whose terminals all run this script, never the operator's own shell or files.
    pub fn new(name: &str, script: &str, settings: &str) -> Self {
        Self::sized(name, script, settings, SCREEN)
    }

    /// The same in a window of this size in pixels.
    pub fn sized(name: &str, script: &str, settings: &str, window: [u32; 2]) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-{}", std::process::id()));
        let places = Places::under(folder.clone());
        fs::create_dir_all(places.settings.parent().unwrap()).unwrap();
        let program = folder.join("program");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(
            &places.settings,
            format!(
                "font_size = 14\nstart = \"terminal\"\nshell = \"{}\"\n{settings}",
                program.display()
            ),
        )
        .unwrap();
        let (wake, woken) = sync_channel(1);
        let wake = Arc::new(move || if wake.try_send(()).is_err() {});
        let count = Cell::new(0);
        let chance = Rc::new(move || {
            count.set(count.get() + 1);
            count.get()
        });
        let ways = Ways {
            outside: Arc::new(Mac::new(places, engine::start)),
            wake,
            chance,
            new_session: Rc::new(new_session),
            is_calm: Rc::new(|| false),
        };
        let mut desk = Desk::new(ways, Instant::now());
        // The window is ordered when the settings are known. Until then the shell would be the operator's own.
        while !desk
            .take_orders()
            .iter()
            .any(|order| matches!(order, Order::Open(_)))
        {
            assert!(
                woken.recv_timeout(Duration::from_secs(10)).is_ok(),
                "the settings never came"
            );
            desk.turn(Instant::now());
        }
        assert!(
            desk.config().shell.ends_with("program"),
            "{:?}",
            desk.notice()
        );
        let fonts = Box::new(MacFonts::find());
        let mut live = Self {
            desk,
            chip: Rc::new(RefCell::new(Chip::new(window))),
            over_handed: Handed::default(),
            over_work: Work::default(),
            over: None,
            window,
            fonts: fonts.another(),
            handed: Handed::default(),
            work: Work::default(),
            woken: Rc::new(woken),
            folder: Rc::new(Folder(folder)),
        };
        live.open(fonts);
        live
    }

    /// Another window with one terminal, which runs the same script.
    pub fn another(&self) -> Self {
        let mut live = Self {
            desk: self.desk.another(None, Instant::now()),
            chip: Rc::new(RefCell::new(Chip::new(self.window))),
            over_handed: Handed::default(),
            over_work: Work::default(),
            over: None,
            window: self.window,
            fonts: self.fonts.another(),
            handed: Handed::default(),
            work: Work::default(),
            woken: Rc::clone(&self.woken),
            folder: Rc::clone(&self.folder),
        };
        live.open(self.fonts.another());
        live
    }

    fn open(&mut self, fonts: Box<dyn Fonts>) {
        let canvas = Watched {
            chip: Rc::clone(&self.chip),
            handed: Rc::clone(&self.handed),
            work: Rc::clone(&self.work),
        };
        let points = |side: u32| draken::units::measure(side as usize) / SCALE;
        let [wide, high] = SCREEN.map(points);
        self.desk.stands_on([0.0, 0.0, wide, high]);
        self.desk.moved([0.0, 0.0]);
        let size = self.window.map(|side| points(side) * SCALE);
        self.desk
            .take_canvas(Box::new(canvas), size, SCALE, Instant::now());
        self.desk.take_fonts(fonts, Instant::now());
    }

    /// Puts a file beside the script.
    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.folder.0.join(name), text).unwrap();
    }

    /// Puts so many days of saved text into the folder of the test, each with one file: the folder is the home of
    /// this desk, so that its `~/draken` lies in it.
    pub fn save_days(&self, count: u32) {
        for index in 0..count {
            let (year, month, day) = (2026 + index / 336, index / 28 % 12 + 1, index % 28 + 1);
            let folder = self
                .folder
                .0
                .join(format!("draken/{year}-{month:02}-{day:02}"));
            fs::create_dir_all(&folder).unwrap();
            let file = folder.join("019b5120-7c3e-7a41-9d52-3f8e6b1c0a77_shop.txt");
            fs::write(file, "saved\n").unwrap();
        }
    }

    /// One turn, after waiting as the window would. Answers how long the turn itself took.
    pub fn turn(&mut self) -> Duration {
        let now = Instant::now();
        let longest = Duration::from_millis(50); // constant: so that a test can look in between
        let wait = self
            .desk
            .next(now)
            .map_or(longest, |at| at.saturating_duration_since(now))
            .min(longest);
        if self.woken.recv_timeout(wait).is_err() {}
        let start = Instant::now();
        self.desk.turn(start);
        for order in self.desk.take_orders() {
            if let Order::Frame(frame) = order {
                self.desk.framed(frame, Instant::now());
            } else if let Order::Over(Some([_, _, wide, high])) = order {
                self.stand_over([wide, high]);
            }
        }
        start.elapsed()
    }

    /// The window over the screen is there, with this size in points.
    fn stand_over(&mut self, size: [f32; 2]) {
        if self.over.is_none() {
            let chip = Rc::new(RefCell::new(Chip::new([1, 1])));
            self.over = Some(Rc::clone(&chip));
            self.desk.take_over(Box::new(Watched {
                chip,
                handed: Rc::clone(&self.over_handed),
                work: Rc::clone(&self.over_work),
            }));
        }
        let size = size.map(|side| side * SCALE);
        self.desk.over_framed(size, Instant::now());
    }

    /// Waits until the chip is done with the window over the screen.
    pub fn wait_over(&self) {
        if let Some(chip) = &self.over {
            chip.borrow().wait();
        }
    }

    /// Turns until this is so.
    pub fn run_until(&mut self, what: &str, so: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20); // constant: far above every budget
        while !so(self) {
            assert!(
                Instant::now() < end,
                "{what} never came: {:?}",
                self.desk.notice()
            );
            self.turn();
        }
    }

    /// Whether the front terminal shows this text.
    pub fn shows(&self, text: &str) -> bool {
        let front = self.desk.terminal(self.desk.order()[0]).unwrap();
        front.screen.lines().any(|line| {
            line.iter()
                .map(|cell| cell.char)
                .collect::<String>()
                .contains(text)
        })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.desk.finish();
    }
}

/// The memory of this process in MiB, as the Mac counts it and shows it to the operator: what was given back but not
/// taken yet is not in it.
pub fn memory() -> f64 {
    let about = Command::new("/usr/bin/footprint")
        .args(["-f", "bytes", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    let text = String::from_utf8(about.stdout).unwrap();
    let (_, after) = text.split_once("Footprint:").unwrap();
    let bytes: f64 = after.split_whitespace().next().unwrap().parse().unwrap();
    bytes / f64::from(1 << 20)
}
