//! All lines of one terminal: the newest in the engine's memory, the older ones on the disk. A thread of their own,
//! the keeper, takes them from the one to the other, and lays them out again where the operator scrolls back to them.

use std::io::{self, Write};
use std::mem::discriminant;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Row};
use alacritty_terminal::index::Line;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Cell;

use crate::copying::{Dims, on_ordinary_screen, whole_text};
use crate::outside::{Gone, Keeps, Scroll, Select, Size, WholeText};
use crate::page::{Lines, Page, Seam};
use crate::past::Store;
use crate::prompt::without_monster;
use crate::redraw::empty_prompt;
use crate::rows::{CUT, goes_on, write_row};
use crate::screen::Screen;
use crate::selecting::{select, selected};
use crate::view::View;

/// The most rows the engine holds: far more than ever wait for the keeper, so that none is lost. constant: at the
/// next bound below the program waits.
pub const MOST: usize = 4_000_000;
/// So many rows more than wanted stay in memory, so that not every new one is a turn for the keeper. constant: small
/// beside the start value of the parameter.
const SLACK: usize = 1_000;
/// The most rows that are taken out at a time. constant: as many as the engine sets aside to use them again.
const BITE: usize = 1_000;
/// When more wait, the program waits until they are written. constant: far above what a fast one is ahead, and never
/// more than 50 MiB.
const FLOOD: usize = 6_000;

/// How long nothing happens until it tidies up. constant: longer than the pauses inside of much output.
const QUIET: Duration = Duration::from_secs(1); // constant: see above

/// Who hears of what the keeper did.
pub trait Hears: Send + 'static {
    /// Other rows are shown than before.
    fn shown(&self);
    /// Old lines are gone. Answers whether it was heard.
    fn gone(&self, why: &Gone) -> bool;
}

/// All lines of one terminal. Its locks are always taken in this order: `store`, `view`, `term`.
pub struct Past<L> {
    term: Arc<FairMutex<Term<L>>>,
    view: Mutex<View>,
    store: Mutex<Store>,
    wakes: SyncSender<()>,
    closing: AtomicBool,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<L: EventListener + Send + 'static> Past<L> {
    /// Starts the keeper of a terminal that is to hold so many rows in memory. `woken` is the other end of `wakes`,
    /// which the engine is to use with each output.
    pub fn start(
        term: Arc<FairMutex<Term<L>>>,
        store: Store,
        newest: usize,
        (wakes, woken): (SyncSender<()>, Receiver<()>),
        hears: impl Hears,
    ) -> (Arc<Self>, JoinHandle<()>) {
        let past = Arc::new(Self {
            term,
            view: Mutex::default(),
            store: Mutex::new(store),
            wakes,
            closing: AtomicBool::new(false),
        });
        let keeper = Keeper {
            past: Arc::clone(&past),
            hears,
            newest,
            left: 0,
            resizes: 0,
            rows: Vec::new(),
            text: Vec::new(),
            told: Vec::new(),
            untold: Vec::new(),
        };
        (past, thread::spawn(move || keeper.run(&woken)))
    }

    fn wake(&self) {
        // safe-because: while the last wake waits for the keeper, one more says nothing new
        self.wakes.try_send(()).unwrap_or_default();
    }

    /// Ends the keeper, after what it does at this moment.
    pub fn close(&self) {
        self.closing.store(true, Ordering::Release);
        self.wake();
    }

    /// Copies what is shown.
    pub fn copy(&self, into: &mut Screen) {
        lock(&self.view).copy(&self.term.lock(), into);
    }

    /// Takes a size. Whether the shell waits at its prompt is looked at while nothing more can be written.
    pub fn resize(&self, size: Size, at_prompt: &AtomicBool) {
        let mut view = lock(&self.view);
        let mut term = self.term.lock();
        if term.columns() != size.columns && at_prompt.load(Ordering::Acquire) {
            empty_prompt(&mut term);
        }
        term.resize(Dims::from(size));
        view.resizes += 1;
        view.resize(size.into());
    }

    /// Scrolls. Lines from the disk come a moment later.
    pub fn scroll(&self, by: Scroll) {
        let is_wished = lock(&self.view).scroll(by, &mut self.term.lock());
        if is_wished {
            self.wake();
        }
    }

    /// Changes what is selected.
    pub fn select(&self, change: Select) {
        let mut view = lock(&self.view);
        let mut term = self.term.lock();
        let Some(page) = view.page_mut(&term) else {
            return select(&mut term, change);
        };
        if !matches!(change, Select::To(_)) {
            term.selection = None;
        }
        select(page.term_mut(), change);
    }

    /// The text that is selected.
    pub fn selected(&self) -> Option<String> {
        let view = lock(&self.view);
        let term = self.term.lock();
        let in_page = view.page(&term).and_then(|page| selected(page.term()));
        in_page.or_else(|| selected(&term))
    }

    /// Erases all but what is on the screen.
    pub fn erase(&self) {
        let mut view = lock(&self.view);
        let mut term = self.term.lock();
        term.selection = None;
        on_ordinary_screen(&mut term, |term| term.grid_mut().clear_history());
        view.forget();
        view.disk.start = view.disk.end;
        view.erase = true;
        self.wake();
    }

    /// Keeps so much on the disk from now on.
    pub fn keep(&self, keeps: Keeps) {
        lock(&self.view).keeps = Some(keeps);
        self.wake();
    }

    /// The lines around one on the disk, and those in memory after them when they reach it.
    fn around(&self, line: u64) -> io::Result<Lines> {
        let store = lock(&self.store);
        let block = store.around(line);
        let mut lines = Lines {
            first: block.lines.start,
            text: store.read(&block)?,
            seam: None,
        };
        if block.lines.end == store.lines().end {
            let view = lock(&self.view);
            let mut term = self.term.lock();
            on_ordinary_screen(&mut term, |term| first_rows(term, &mut lines.text));
            lines.seam = Some(Seam {
                line: block.lines.end,
                taken: view.taken,
            });
        }
        Ok(lines)
    }
}

/// Adds the oldest rows in memory to a text: all above the screen that is shown, and two screens more.
fn first_rows<L: EventListener>(term: &mut Term<L>, into: &mut Vec<u8>) {
    let above = term.history_size() - term.grid().display_offset();
    let least = above + 2 * term.screen_lines();
    let mut line = term.topmost_line();
    let mut rows = 0;
    // bounded-by: the rows in memory
    while line <= term.bottommost_line() {
        let row = &term.grid()[line];
        write_row(row, into);
        rows += 1;
        if rows >= least && !goes_on(row) {
            return;
        }
        line += 1;
    }
}

/// The thread, and what it knows.
struct Keeper<L, H> {
    past: Arc<Past<L>>,
    hears: H,
    /// How many of the newest rows stay in memory.
    newest: usize,
    /// How many rows were in memory when it last looked, and how often the size had changed.
    left: usize,
    resizes: u64,
    /// The rows it took out last.
    rows: Vec<Row<Cell>>,
    /// The text it writes at the moment.
    text: Vec<u8>,
    /// Why old lines went so far: each reason is told once.
    told: Vec<Gone>,
    /// What nobody has heard yet.
    untold: Vec<Gone>,
}

impl<L: EventListener + Send + 'static, H: Hears> Keeper<L, H> {
    fn run(mut self, woken: &Receiver<()>) {
        // It sleeps until there is output, the operator scrolls, or the terminal closes. When it was quiet for a while
        // after that, it tidies up, once.
        let mut tidy = true;
        while !self.past.closing.load(Ordering::Acquire) {
            let next = if tidy {
                woken.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                woken.recv_timeout(QUIET)
            };
            match next {
                Ok(()) => self.work(SLACK),
                Err(RecvTimeoutError::Timeout) => {
                    self.work(0);
                    self.give_back();
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
            tidy = next.is_err();
        }
    }

    /// Does what there is to do, until no more rows than wanted are in memory, and so many.
    fn work(&mut self, slack: usize) {
        // bounded-by: what the program printed, as each turn takes some of it away
        while self.fulfil() || self.bite(slack) {
            self.tell();
            if self.past.closing.load(Ordering::Acquire) {
                return;
            }
        }
        self.tell();
    }

    /// Gives back the memory that is held only to be fast while a program prints much.
    fn give_back(&mut self) {
        (self.rows, self.text) = (Vec::new(), Vec::new());
        self.past.term.lock().grid_mut().truncate();
    }

    /// Lays out the page that is wished for. Answers whether one was.
    fn fulfil(&mut self) -> bool {
        let Some(line) = lock(&self.past.view).wished() else {
            return false;
        };
        let lines = self.past.around(line);
        let dims = |term: &Term<L>| Dims {
            columns: term.columns(),
            rows: term.screen_lines(),
        };
        let size = dims(&self.past.term.lock());
        let page = lines.map(|lines| Page::new(lines, size));
        let mut view = lock(&self.past.view);
        let mut term = self.past.term.lock();
        match page {
            Ok(mut page) => {
                if dims(&term) != size {
                    page.resize(dims(&term));
                }
                view.show(page, line, &mut term);
            }
            Err(cause) => {
                view.newest(&mut term);
                note(
                    &mut self.told,
                    &mut self.untold,
                    Gone::Failed(cause.to_string()),
                );
            }
        }
        drop((view, term));
        self.hears.shown();
        true
    }

    /// Takes the oldest rows out of memory when there are too many. Answers whether there may be more to do.
    fn bite(&mut self, slack: usize) -> bool {
        let past = Arc::clone(&self.past);
        let mut store = lock(&past.store);
        let mut view = lock(&past.view);
        let mut term = past.term.lock();
        self.look(&mut store, &mut view, &term);
        // A program like vim has a screen without old rows.
        if term.mode().contains(TermMode::ALT_SCREEN) || self.over(&term) <= slack {
            return false;
        }
        // While far too many wait, everything that prints waits too.
        while self.over(&term) > FLOOD {
            let rows = self.take(&mut term);
            if rows == 0 {
                break;
            }
            view.taken += rows as u64;
            self.write(rows, &mut store);
            view.disk = store.lines();
        }
        let rows = self.take(&mut term);
        if rows == 0 {
            // The operator looks at them: from now on at a copy. Else they are all one line that ends on the screen.
            let is_seen = term.grid().display_offset() > 0;
            if is_seen {
                view.leave_memory();
            }
            return is_seen;
        }
        view.taken += rows as u64;
        // They count as written from now on, so that at no moment there seem to be fewer lines.
        let ends = self.rows.iter().take(rows).filter(|row| !goes_on(row));
        view.disk.end += ends.count() as u64;
        drop((term, view));
        self.write(rows, &mut store);
        let mut view = lock(&past.view);
        if !view.erase {
            view.disk = store.lines();
        }
        true
    }

    /// Finds out what changed since it last looked: what is kept, and whether old lines were erased.
    fn look(&mut self, store: &mut Store, view: &mut View, term: &Term<L>) {
        if let Some(keeps) = view.keeps.take() {
            store.keep(keeps);
        }
        let history = term.history_size();
        let is_other = term.mode().contains(TermMode::ALT_SCREEN);
        let is_less = !is_other && history < self.left && self.resizes == view.resizes;
        if std::mem::take(&mut view.erase) || is_less {
            store.erase();
            view.forget();
        }
        view.disk = store.lines();
        if !is_other {
            (self.left, self.resizes) = (history, view.resizes);
        }
    }

    /// How many rows more than wanted are in memory.
    fn over(&self, term: &Term<L>) -> usize {
        term.history_size().saturating_sub(self.newest)
    }

    /// Takes some of the oldest rows out of the engine's memory. Answers how many; none when the operator looks at
    /// the first of them.
    fn take(&mut self, term: &mut Term<L>) -> usize {
        let history = term.history_size();
        let above = history - term.grid().display_offset();
        let rows = whole_lines(term, self.over(term).min(BITE).min(above), above);
        // The engine gets those that were taken the last time for them: making new ones takes it longer than all the
        // rest of its work.
        let columns = term.columns();
        self.rows.retain(|row| row.len() == columns);
        let least = self.rows.len().max(rows);
        self.rows.resize_with(least, || Row::new(columns));
        let first = row_at(term, 0);
        let grid = term.grid_mut();
        for (line, row) in (first.0..).map(Line).zip(self.rows.iter_mut().take(rows)) {
            std::mem::swap(&mut grid[line], row);
        }
        grid.update_history(history - rows);
        grid.update_history(MOST);
        self.left = history - rows;
        let top = term.topmost_line();
        let selection = term.selection.take();
        term.selection = selection.filter(|selection| !selection.intersects_range(..top));
        rows
    }

    /// Writes the rows it took.
    fn write(&mut self, rows: usize, store: &mut Store) {
        self.text.clear();
        for row in self.rows.iter().take(rows) {
            write_row(row, &mut self.text);
        }
        if self.text.last() != Some(&b'\n') {
            self.text.push(CUT);
        }
        if let Some(gone) = store.add(&self.text) {
            note(&mut self.told, &mut self.untold, gone);
        }
    }

    /// Tells what nobody has heard yet.
    fn tell(&mut self) {
        self.untold.retain(|gone| !self.hears.gone(gone));
    }
}

/// Notes why lines went, if that was not told before.
fn note(told: &mut Vec<Gone>, untold: &mut Vec<Gone>, gone: Gone) {
    if !told
        .iter()
        .any(|old| discriminant(old) == discriminant(&gone))
    {
        told.push(gone.clone());
        untold.push(gone);
    }
}

/// The row of the engine's memory at a place, counted from the oldest.
fn row_at<L: EventListener>(term: &Term<L>, place: usize) -> Line {
    let far = |rows: usize| i32::try_from(rows).unwrap_or(i32::MAX);
    Line(far(place) - far(term.history_size()))
}

/// How many of the oldest rows can be taken, up to so many, without cutting a line in two. One that is longer than
/// all of them is cut, unless its end is on the screen that is shown.
fn whole_lines<L: EventListener>(term: &Term<L>, most: usize, above: usize) -> usize {
    let mut rows = (1..=most).rev();
    let whole = rows.find(|rows| !goes_on(&term.grid()[row_at(term, rows - 1)]));
    whole.unwrap_or(if above > most { most } else { 0 })
}

/// What a terminal holds, for the helper that saves it. It keeps the text also when the terminal is gone.
pub struct Held<L>(pub Arc<Past<L>>);

impl<L: EventListener + Send + 'static> WholeText for Held<L> {
    fn write(&self, into: &mut dyn Write) -> io::Result<()> {
        // The locks are held while the text is copied, not while the disk is waited for.
        let (older, text) = {
            let store = lock(&self.0.store);
            let view = lock(&self.0.view);
            let older = if view.erase { Vec::new() } else { store.all() };
            (older, whole_text(&mut self.0.term.lock()))
        };
        for stretch in older {
            stretch.write_plain(into)?;
        }
        into.write_all(without_monster(&text).as_bytes())
    }
}
