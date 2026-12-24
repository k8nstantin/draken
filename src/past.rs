//! The old lines of a terminal on the disk: files without a name, of which the oldest goes when there are too many.

use std::collections::VecDeque;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::ops::Range;
use std::os::unix::fs::{DirBuilderExt, FileExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::outside::{Gone, Keeps};
use crate::prompt::without_monster;
use crate::rows::{CUT, plain};

/// The size of a file. constant: small beside what is kept, and large beside what is written at a time.
const PIECE: u64 = 64 << 20;
/// All files together are at least so many, once there is that much. constant: a program may have 256 open at once.
const PIECES: u64 = 16;
/// How much is kept while nobody says how much of the disk is free. constant: the start value of the parameter.
const UNKNOWN: u64 = 2 << 30;
/// The most lines from one mark to the next. constant: a mark takes 16 bytes of memory.
const MARK_LINES: u64 = 1_000;
/// The most bytes from one mark to the next, but for one line. constant: a block stays small with long lines too.
const MARK_BYTES: u64 = 256 << 10;
/// The lines of a block before the wanted one, and from it on. constant: a block is laid out in 15 ms.
const AROUND: [u64; 2] = [3_000, 2_000];
/// The most bytes on each side of it. constant: as many as those lines have when they are long.
const AROUND_BYTES: u64 = 2 << 20;
/// How much is read at a time for a file of the operator's. constant: large beside what one read costs.
const READ: usize = 1 << 20;
/// How many names are tried for a file. constant: a name is taken for a moment only, while it is made.
const NAMES: usize = 100;

/// Says how many bytes are free on the disk of a folder; `None` when that is not known.
pub type Free = fn(&Path) -> Option<u64>;

/// One file.
struct Piece {
    file: Arc<File>,
    /// The place of its first byte and of the one after its last, counted over all files.
    bytes: Range<u64>,
}

/// Where a line begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mark {
    line: u64,
    at: u64,
}

/// Lines that belong together, and where they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The first of them, and the one after the last.
    pub lines: Range<u64>,
    bytes: Range<u64>,
}

/// The beginning of a file.
pub struct Stretch {
    file: Arc<File>,
    bytes: u64,
}

/// The old lines of one terminal.
///
/// Lines and bytes are counted from the first one ever written, so that a number means the same line for ever.
pub struct Store {
    folder: PathBuf,
    keeps: Keeps,
    free: Free,
    pieces: VecDeque<Piece>,
    marks: VecDeque<Mark>,
    /// The number of the next line, and its place.
    end: Mark,
    /// How many bytes are still let go before the disk is tried again.
    skip: u64,
}

impl Store {
    /// No lines yet. Files are made in this folder when there are some.
    #[must_use]
    pub const fn new(folder: PathBuf, keeps: Keeps, free: Free) -> Self {
        Self {
            folder,
            keeps,
            free,
            pieces: VecDeque::new(),
            marks: VecDeque::new(),
            end: Mark { line: 0, at: 0 },
            skip: 0,
        }
    }

    /// The first line that is there, and the one after the last.
    #[must_use]
    pub fn lines(&self) -> Range<u64> {
        self.marks.front().map_or(self.end.line, |mark| mark.line)..self.end.line
    }

    /// How many bytes are kept.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let first = self.pieces.front();
        first.map_or(0, |piece| self.end.at - piece.bytes.start)
    }

    /// Takes other limits. What is over them goes at once.
    pub fn keep(&mut self, keeps: Keeps) {
        self.keeps = keeps;
        self.skip = 0;
        while self.bytes() > keeps.max_bytes && self.let_go().is_some() {}
    }

    /// Lets all lines go.
    pub fn erase(&mut self) {
        self.pieces.clear();
        self.marks.clear();
    }

    /// Lets the oldest file go. Answers how many bytes that were.
    fn let_go(&mut self) -> Option<u64> {
        let piece = self.pieces.pop_front()?;
        let gone = self.marks.partition_point(|mark| mark.at < piece.bytes.end);
        self.marks.drain(..gone);
        Some(piece.bytes.end - piece.bytes.start)
    }

    /// Adds whole lines. Answers why any had to go for them, or why they are not kept.
    pub fn add(&mut self, text: &[u8]) -> Option<Gone> {
        let long = text.len() as u64;
        let mut gone = None;
        if self.keeps.max_bytes == 0 || self.skip > 0 {
            self.skip = self.skip.saturating_sub(long);
        } else {
            let mut written = self.write(text, &mut gone);
            // What cannot be written may have room when the oldest file is gone.
            while written.is_err() && self.let_go().is_some() {
                written = self.write(text, &mut gone);
            }
            if let Err(cause) = written {
                self.skip = PIECE;
                gone = Some(Gone::Failed(cause.to_string()));
            }
        }
        self.end.at += long;
        self.end.line += text.iter().filter(|byte| ends(**byte)).count() as u64;
        while self.bytes() > self.keeps.max_bytes && self.let_go().is_some() {
            gone = gone.or(Some(Gone::Most));
        }
        gone
    }

    /// Writes text to the last file, or to a new one when that is full.
    fn write(&mut self, text: &[u8], gone: &mut Option<Gone>) -> io::Result<()> {
        let size = PIECE
            .max(self.bytes() / PIECES)
            .min(self.keeps.max_bytes / 8);
        let is_full = |piece: &Piece| piece.bytes.end - piece.bytes.start >= size;
        if self.pieces.back().is_none_or(is_full) {
            // Only the disk of a folder that is there is known.
            DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&self.folder)?;
            *gone = self.make_room(size)?.or(gone.take());
            let piece = Piece {
                file: Arc::new(nameless(&self.folder)?),
                bytes: self.end.at..self.end.at,
            };
            self.pieces.push_back(piece);
        }
        let Some(piece) = self.pieces.back_mut() else {
            return Ok(());
        };
        let from = self.end.at - piece.bytes.start;
        let is_new = piece.bytes.is_empty();
        if let Err(error) = piece.file.write_all_at(text, from) {
            if is_new {
                self.pieces.pop_back();
            }
            return Err(error);
        }
        piece.bytes.end += text.len() as u64;
        self.mark(text, is_new);
        Ok(())
    }

    /// Notes where lines of new text begin: the first one of a file, and one now and then.
    fn mark(&mut self, text: &[u8], is_new: bool) {
        let mut begins = is_new;
        let Mark { mut line, at } = self.end;
        for part in text
            .split_inclusive(|byte| ends(*byte))
            .scan(at, |at, part| {
                let from = *at;
                *at += part.len() as u64;
                Some(from)
            })
        {
            let far = self
                .marks
                .back()
                .is_none_or(|last| line - last.line >= MARK_LINES || part - last.at >= MARK_BYTES);
            if begins || far {
                self.marks.push_back(Mark { line, at: part });
            }
            begins = false;
            line += 1;
        }
    }

    /// Makes room for a new file of this size: under the limit of the operator, and on the disk.
    fn make_room(&mut self, size: u64) -> io::Result<Option<Gone>> {
        let mut gone = None;
        let free = (self.free)(&self.folder);
        let most = match free {
            Some(_) => self.keeps.max_bytes,
            None => self.keeps.max_bytes.min(UNKNOWN),
        };
        while self.bytes().saturating_add(size) > most && self.let_go().is_some() {
            gone = Some(Gone::Most);
        }
        let Some(mut free) = free else {
            return Ok(gone);
        };
        while free < self.keeps.free_min_bytes.saturating_add(size) {
            let Some(bytes) = self.let_go() else {
                return Err(io::ErrorKind::StorageFull.into());
            };
            free += bytes;
            gone = Some(Gone::Disk);
        }
        Ok(gone)
    }

    /// The block around a line.
    #[must_use]
    pub fn around(&self, line: u64) -> Block {
        let after = self.marks.partition_point(|mark| mark.line <= line);
        let middle = after.saturating_sub(1);
        let here = self.marks.get(middle).copied().unwrap_or(self.end);
        let is_near = |mark: &&Mark, most: u64| {
            mark.line.abs_diff(here.line) <= most && mark.at.abs_diff(here.at) <= AROUND_BYTES
        };
        let [before, on] = AROUND;
        let first = self.marks.iter().take(middle).rev();
        let first = first.take_while(|mark| is_near(mark, before)).last();
        let rest = self.marks.iter().skip(after).chain([&self.end]);
        // At least up to the next mark, however far that is.
        let next = rest.clone().next();
        let last = rest.take_while(|mark| is_near(mark, on)).last().or(next);
        let (first, last) = (first.unwrap_or(&here), last.unwrap_or(&self.end));
        Block {
            lines: first.line..last.line,
            bytes: first.at..last.at,
        }
    }

    /// Reads a block.
    ///
    /// # Errors
    /// When the disk does not give it back.
    pub fn read(&self, block: &Block) -> io::Result<Vec<u8>> {
        let mut text = Vec::new();
        for piece in &self.pieces {
            let from = block.bytes.start.max(piece.bytes.start);
            let to = block.bytes.end.min(piece.bytes.end);
            if from < to {
                let mut part = vec![0; usize::try_from(to - from).unwrap_or(usize::MAX)];
                piece
                    .file
                    .read_exact_at(&mut part, from - piece.bytes.start)?;
                text.append(&mut part);
            }
        }
        Ok(text)
    }

    /// Everything as it is now. It stays readable whatever happens here later.
    #[must_use]
    pub fn all(&self) -> Vec<Stretch> {
        let stretch = |piece: &Piece| Stretch {
            file: Arc::clone(&piece.file),
            bytes: piece.bytes.end - piece.bytes.start,
        };
        self.pieces.iter().map(stretch).collect()
    }
}

/// Whether a line ends here, or was cut.
const fn ends(byte: u8) -> bool {
    byte == b'\n' || byte == CUT
}

/// Makes a file and takes its name away: no other program can open it, and it is gone with this one.
fn nameless(folder: &Path) -> io::Result<File> {
    for number in 0..NAMES {
        let name = folder.join(format!("old-lines-{}-{number}", std::process::id()));
        let made = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&name);
        match made {
            Ok(file) => return fs::remove_file(&name).map(|()| file),
            // Another terminal makes one at this moment.
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

impl Stretch {
    /// Writes its lines as the operator reads them: without colours, and with the sign where a monster stood.
    ///
    /// # Errors
    /// When one disk does not give them, or the other does not take them.
    pub fn write_plain(&self, into: &mut dyn Write) -> io::Result<()> {
        let (mut from, mut text) = (0, Vec::new());
        while from < self.bytes {
            let long = self.bytes - from;
            let mut part = vec![0; READ.min(usize::try_from(long).unwrap_or(READ))];
            self.file.read_exact_at(&mut part, from)?;
            from += part.len() as u64;
            text.append(&mut part);
            let whole = match text.iter().rposition(|byte| ends(*byte)) {
                Some(last) => last + 1,
                None if from < self.bytes => continue,
                None => text.len(),
            };
            let rest = text.split_off(whole);
            into.write_all(without_monster(&plain(&text)).as_bytes())?;
            text = rest;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEEPS: Keeps = Keeps {
        max_bytes: UNKNOWN,
        free_min_bytes: 1 << 30,
    };

    fn plenty(_: &Path) -> Option<u64> {
        Some(100 << 30)
    }

    fn store(keeps: Keeps, free: Free) -> Store {
        Store::new(folder("lines"), keeps, free)
    }

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("draken-past-{name}-{}", std::process::id()))
    }

    /// Lines with these numbers, each of 100 bytes.
    fn lines(numbers: Range<u64>) -> Vec<u8> {
        let line = |number: u64| format!("{number:099}\n");
        numbers.map(line).collect::<String>().into_bytes()
    }

    fn numbers(text: &[u8]) -> Vec<u64> {
        let text = std::str::from_utf8(text).unwrap();
        text.lines().map(|line| line.parse().unwrap()).collect()
    }

    fn saved(store: &Store) -> Vec<u64> {
        let mut text = Vec::new();
        for stretch in store.all() {
            stretch.write_plain(&mut text).unwrap();
        }
        numbers(&text)
    }

    #[test]
    fn every_line_is_found_again_with_those_around_it() {
        let mut store = store(KEEPS, plenty);
        for from in (0..60_000).step_by(3_000) {
            assert_eq!(store.add(&lines(from..from + 3_000)), None);
        }
        assert_eq!((store.lines(), store.bytes()), (0..60_000, 6_000_000));
        for line in [0, 1, 999, 1_000, 31_234, 59_999, 60_000, 90_000] {
            let block = store.around(line);
            let held = line.min(59_999);
            assert!(block.lines.contains(&held), "{line} {block:?}");
            let long = block.lines.end - block.lines.start;
            assert!((2_000..=6_000).contains(&long), "{line} {block:?}");
            let text = store.read(&block).unwrap();
            assert_eq!(numbers(&text), block.lines.collect::<Vec<_>>());
        }
        assert_eq!(saved(&store), (0..60_000).collect::<Vec<_>>());
        let kept = store.all();
        store.erase();
        assert_eq!((store.lines(), store.bytes()), (60_000..60_000, 0));
        assert_eq!(kept.len(), 1, "what is being saved stays");
        store.add(&lines(60_000..60_010));
        assert_eq!(store.lines(), 60_000..60_010);
        assert_eq!(saved(&store), (60_000..60_010).collect::<Vec<_>>());
    }

    #[test]
    fn the_oldest_go_when_there_are_more_than_is_kept() {
        let keeps = Keeps {
            max_bytes: 1_000_000,
            ..KEEPS
        };
        let mut store = store(keeps, plenty);
        let mut told = Vec::new();
        for from in (0..50_000).step_by(100) {
            told.extend(store.add(&lines(from..from + 100)));
            assert!(store.bytes() <= 1_000_000);
        }
        assert!(told.iter().all(|gone| *gone == Gone::Most) && !told.is_empty());
        let left = store.lines();
        assert_eq!(left.end, 50_000);
        assert!(
            (8_000..=10_000).contains(&(left.end - left.start)),
            "{left:?}"
        );
        assert_eq!(saved(&store), left.collect::<Vec<_>>());
        store.keep(Keeps {
            max_bytes: 300_000,
            ..KEEPS
        });
        assert!(store.bytes() <= 300_000 && store.bytes() > 0);
        store.keep(Keeps {
            max_bytes: 0,
            ..KEEPS
        });
        assert_eq!((store.bytes(), store.add(&lines(0..10))), (0, None));
        assert_eq!(store.lines(), 50_010..50_010);
    }

    #[test]
    fn the_disk_keeps_its_room() {
        // Files of ten lines each.
        let keeps = Keeps {
            max_bytes: 8_000,
            free_min_bytes: 1 << 30,
        };
        let mut store = store(keeps, |_| Some((1 << 30) + 1_000));
        for line in 0..20 {
            assert_eq!(store.add(&lines(line..line + 1)), None);
        }
        store.free = |_| Some(1 << 30);
        let told: Vec<Gone> = (20..40)
            .filter_map(|line| store.add(&lines(line..line + 1)))
            .collect();
        assert!(told.contains(&Gone::Disk), "{told:?}");
        // Nothing is left to go: the new ones are not kept, until so much went by that it is tried again.
        store.free = |_| Some(0);
        let mut told: Vec<Gone> = Vec::new();
        for line in 40..60 {
            told.extend(store.add(&lines(line..line + 1)));
        }
        assert!(matches!(told.last(), Some(Gone::Failed(_))), "{told:?}");
        assert_eq!(store.lines(), 60..60);
        store.skip = 100;
        store.free = plenty;
        store.add(&lines(60..61));
        assert_eq!(store.lines(), 61..61);
        assert_eq!(store.add(&lines(61..62)), None);
        assert_eq!(saved(&store), [61]);
    }

    #[test]
    fn a_disk_nobody_knows_and_one_that_takes_nothing() {
        let unlimited = Keeps {
            max_bytes: u64::MAX,
            ..KEEPS
        };
        let mut unknown = store(unlimited, |_| None);
        assert_eq!(unknown.add(&lines(0..100)), None);
        assert_eq!(saved(&unknown), (0..100).collect::<Vec<_>>());
        let mut nowhere = Store::new(PathBuf::from("/dev/null/no"), KEEPS, plenty);
        assert!(matches!(nowhere.add(&lines(0..100)), Some(Gone::Failed(_))));
        assert_eq!(nowhere.add(&lines(100..200)), None, "it is told once");
        assert_eq!((nowhere.lines(), nowhere.bytes()), (200..200, 0));
    }

    #[test]
    fn a_line_without_end_is_cut_and_whole_again_when_it_is_saved() {
        let mut store = store(KEEPS, plenty);
        for _ in 0..30 {
            let mut part = vec![b'x'; 100_000];
            part.push(CUT);
            store.add(&part);
        }
        store.add(b"end\n");
        assert_eq!(store.lines(), 0..31);
        let block = store.around(30);
        assert!(block.lines.start > 0 && block.lines.end == 31, "{block:?}");
        let mut text = Vec::new();
        store.all()[0].write_plain(&mut text).unwrap();
        assert_eq!(text.len(), 3_000_004);
        assert_eq!(text.iter().filter(|byte| **byte == b'\n').count(), 1);
    }

    #[test]
    fn no_file_has_a_name() {
        let folder = folder("nameless");
        let mut store = Store::new(folder.clone(), KEEPS, plenty);
        store.add(&lines(0..1_000));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        assert_eq!(saved(&store).len(), 1_000);
        fs::remove_dir(&folder).unwrap();
    }
}
