//! What a terminal shows when the operator scrolls back: the engine's memory, or a page of older lines.

use std::ops::Range;

use alacritty_terminal::Term;
use alacritty_terminal::event::EventListener;
use alacritty_terminal::grid::{Dimensions, Scroll as GridScroll};
use alacritty_terminal::term::TermMode;

use crate::copying::{Dims, copy, modes_of};
use crate::outside::{Keeps, Scroll};
use crate::page::{Page, Spot};
use crate::screen::Screen;

/// So many rows before the end of a page the next one is wished for. constant: no hand scrolls as far in the time
/// it takes.
const NEAR: usize = 1_000;
/// The most rows that are scrolled to row by row; what is farther is found by its line. constant: less than a page
/// has on each side.
const JUMP: usize = 2_000;

/// Where the operator wants to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goal {
    /// Where the page is.
    Here,
    /// A row of the engine's memory, by how many were taken out of that before it.
    Row(u64),
    /// A line on the disk.
    Line(u64),
}

/// A page the keeper is to lay out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wish {
    goal: Goal,
    /// So many rows above it; below zero is under it.
    up: i64,
}

/// What is shown, and what the keeper has to know of it.
#[derive(Default)]
pub struct View {
    /// Older lines, in place of the engine's memory.
    page: Option<Page>,
    wish: Option<Wish>,
    /// How many rows were ever taken out of the engine's memory.
    pub taken: u64,
    /// The lines on the disk: the first, and the one after the last.
    pub disk: Range<u64>,
    /// How often the size changed.
    pub resizes: u64,
    /// Whether the old lines are to be erased.
    pub erase: bool,
    /// What is to be kept from now on, if that changed.
    pub keeps: Option<Keeps>,
}

/// Whether a program like vim has the screen.
fn is_other<L>(term: &Term<L>) -> bool {
    term.mode().contains(TermMode::ALT_SCREEN)
}

/// Shows the engine's memory so many rows back.
fn go_back<L: EventListener>(term: &mut Term<L>, rows: usize) {
    let far = |rows: usize| i32::try_from(rows).unwrap_or(i32::MAX);
    let now = term.grid().display_offset();
    let by = far(rows.min(term.history_size())) - far(now);
    term.scroll_display(GridScroll::Delta(by));
}

fn signed(rows: usize) -> i64 {
    i64::try_from(rows).unwrap_or(i64::MAX)
}

impl View {
    /// The page, when it is what is shown.
    #[must_use]
    pub fn page<L>(&self, term: &Term<L>) -> Option<&Page> {
        self.page.as_ref().filter(|_| !is_other(term))
    }

    /// The page itself, when it is what is shown.
    pub fn page_mut<L>(&mut self, term: &Term<L>) -> Option<&mut Page> {
        self.page.as_mut().filter(|_| !is_other(term))
    }

    /// Copies what is shown.
    pub fn copy<L: EventListener>(&self, term: &Term<L>, into: &mut Screen) {
        if let Some(page) = self.page(term) {
            copy(page.term(), term.colors(), into);
            into.modes = modes_of(term);
            into.cursor = None;
        } else {
            copy(term, term.colors(), into);
        }
        if !is_other(term) {
            into.scrolled_back = self.back(term);
            into.held = self.held(term);
        }
    }

    /// Lays the page out for another size.
    pub fn resize(&mut self, dims: Dims) {
        if let Some(page) = &mut self.page {
            page.resize(dims);
        }
    }

    /// How far back there is anything.
    fn held<L: EventListener>(&self, term: &Term<L>) -> usize {
        let disk = self.disk.end - self.disk.start;
        term.history_size() + usize::try_from(disk).unwrap_or(usize::MAX)
    }

    /// How far back is shown.
    fn back<L: EventListener>(&self, term: &Term<L>) -> usize {
        let history = term.history_size();
        let Some(page) = &self.page else {
            return term.grid().display_offset();
        };
        let top = page.top();
        let back = match page.seam() {
            Some((row, taken)) if top >= row => {
                let at = taken + (top - row) as u64;
                (self.taken + history as u64).saturating_sub(at)
            }
            Some(_) | None => history as u64 + self.disk.end.saturating_sub(page.spot(top).line),
        };
        usize::try_from(back).unwrap_or(usize::MAX).max(1)
    }

    /// Goes back to the newest line.
    pub fn newest<L: EventListener>(&mut self, term: &mut Term<L>) {
        (self.page, self.wish) = (None, None);
        go_back(term, 0);
    }

    /// Scrolls. What is not at hand is wished for; answers whether anything is.
    pub fn scroll<L: EventListener>(&mut self, by: Scroll, term: &mut Term<L>) -> bool {
        if is_other(term) {
            return false;
        }
        let screen = signed(term.screen_lines());
        match by {
            Scroll::Bottom => self.newest(term),
            Scroll::To(back) => self.go_to(back, term),
            Scroll::Lines(rows) => self.go_by(i64::from(rows), term),
            Scroll::PageUp => self.go_by(screen, term),
            Scroll::PageDown => self.go_by(-screen, term),
        }
        self.wish.is_some()
    }

    /// Goes so many rows up, or down when it is below zero.
    fn go_by<L: EventListener>(&mut self, up: i64, term: &mut Term<L>) {
        if let Some(wish) = &mut self.wish
            && matches!(wish.goal, Goal::Line(_))
        {
            wish.up = wish.up.saturating_add(up);
            return;
        }
        let owed = self.wish.map_or(0, |wish| wish.up);
        let up = up.saturating_add(owed);
        let far = signed(self.back(term)).saturating_add(up).max(0);
        let rest = self.go_at_hand(up, term);
        if rest.unsigned_abs() > JUMP as u64 {
            self.go_to(usize::try_from(far).unwrap_or(0), term);
            return;
        }
        let goal = if self.page.is_some() {
            Goal::Here
        } else {
            Goal::Row(self.taken)
        };
        let is_wanted = rest != 0 || self.is_near_an_edge();
        self.wish = is_wanted.then_some(Wish { goal, up: rest });
    }

    /// Goes as far as what is shown allows. Answers how many rows are left to go.
    fn go_at_hand<L: EventListener>(&mut self, up: i64, term: &mut Term<L>) -> i64 {
        let Some(page) = &mut self.page else {
            let now = signed(term.grid().display_offset());
            let to = now.saturating_add(up).max(0);
            go_back(term, usize::try_from(to).unwrap_or(0));
            let rest = to - signed(term.history_size());
            return if self.disk.is_empty() { 0 } else { rest.max(0) };
        };
        let to = signed(page.top()).saturating_sub(up);
        let held = to.clamp(0, signed(page.last()));
        page.show(usize::try_from(held).unwrap_or(0));
        let rest = held - to;
        if up < 0 && self.go_into_memory(term) {
            return 0;
        }
        let is_first = self
            .page
            .as_ref()
            .is_some_and(|page| page.first() <= self.disk.start);
        if rest > 0 && is_first { 0 } else { rest }
    }

    /// Shows the engine's memory again, when all of the screen is in it.
    fn go_into_memory<L: EventListener>(&mut self, term: &mut Term<L>) -> bool {
        let at = self.page.as_ref().and_then(|page| {
            let (row, taken) = page.seam()?;
            Some(taken + page.top().checked_sub(row)? as u64)
        });
        let Some(below) = at.and_then(|at| at.checked_sub(self.taken)) else {
            return false;
        };
        let below = usize::try_from(below).unwrap_or(usize::MAX);
        let back = term.history_size().saturating_sub(below);
        (self.page, self.wish) = (None, None);
        go_back(term, back);
        true
    }

    /// Whether the page ends soon and there is more behind it.
    fn is_near_an_edge(&self) -> bool {
        self.page.as_ref().is_some_and(|page| {
            let top = page.top();
            let is_whole = page.seam().is_some_and(|(_, taken)| taken == self.taken);
            (top < NEAR && page.first() > self.disk.start)
                || (page.last() - top < NEAR && !is_whole)
        })
    }

    /// Goes so many rows and lines back from the newest.
    fn go_to<L: EventListener>(&mut self, back: usize, term: &mut Term<L>) {
        let history = term.history_size();
        self.wish = None;
        let older = back.saturating_sub(history) as u64;
        if older == 0 || self.disk.is_empty() {
            self.page = None;
            go_back(term, back);
            return;
        }
        let line = self.disk.end.saturating_sub(older).max(self.disk.start);
        if let Some(page) = self.page.as_mut().filter(|page| page.holds(line)) {
            page.show(page.row(Spot { line, row: 0 }));
            let is_near = self.is_near_an_edge();
            self.wish = is_near.then_some(Wish {
                goal: Goal::Here,
                up: 0,
            });
            return;
        }
        self.wish = Some(Wish {
            goal: Goal::Line(line),
            up: 0,
        });
    }

    /// Wishes for a page that shows what the engine's memory shows, so that this can be taken out of it.
    pub fn leave_memory(&mut self) {
        self.wish.get_or_insert(Wish {
            goal: Goal::Row(self.taken),
            up: 0,
        });
    }

    /// The line the wished page is to be laid out around.
    #[must_use]
    pub fn wished(&self) -> Option<u64> {
        let line = match self.wish?.goal {
            Goal::Here => self.page.as_ref().map(|page| page.spot(page.top()).line),
            Goal::Row(_) => None,
            Goal::Line(line) => Some(line),
        };
        Some(line.unwrap_or(self.disk.end))
    }

    /// Shows a page that was laid out around a line, if it still is what is wished for.
    pub fn show<L: EventListener>(&mut self, mut page: Page, around: u64, term: &mut Term<L>) {
        let Some(wish) = self.wish else {
            return;
        };
        if self.wished() != Some(around) && !self.wished().is_some_and(|line| page.holds(line)) {
            return;
        }
        let row = match wish.goal {
            Goal::Here => self.page.as_ref().map(|old| {
                let spot = old.spot(old.top());
                page.row(spot)
            }),
            Goal::Row(at) => page.seam().and_then(|(row, taken)| {
                let at = usize::try_from(at).ok()?; // safe-because: then the last rows are shown
                (row + at).checked_sub(usize::try_from(taken).ok()?) // safe-because: as above
            }),
            Goal::Line(line) => Some(page.row(Spot { line, row: 0 })),
        };
        let row = row.unwrap_or_else(|| page.last());
        page.show(row);
        if wish.goal == Goal::Here
            && let Some(old) = &mut self.page
        {
            page.take_selection(old);
        }
        self.page = Some(page);
        self.wish = None;
        go_back(term, 0);
        if wish.up != 0 {
            self.go_by(wish.up, term);
        }
    }

    /// Lets go of what is shown of the old lines: they are erased.
    pub fn forget(&mut self) {
        (self.page, self.wish) = (None, None);
    }
}
