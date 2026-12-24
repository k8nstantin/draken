//! The log: a file under ~/Library/Logs that never grows past its limit, written by a thread of its own.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use tracing::Level;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::prelude::*;

enum Entry {
    Line(Vec<u8>),
    /// The file may be this large from now on.
    Limit(usize),
    /// Everything before it is in the file; the sender is told.
    End(SyncSender<()>),
}

/// The way into the log.
#[derive(Clone)]
pub struct Log {
    lines: SyncSender<Entry>,
    lost: Arc<AtomicUsize>,
}

/// One line on its way.
pub struct Line {
    log: Log,
    bytes: Vec<u8>,
}

impl Log {
    /// Starts the thread that writes. At most `waiting` lines wait for the disk; more are counted, not kept.
    #[must_use]
    pub fn start(path: PathBuf, most_bytes: usize, waiting: usize) -> Self {
        let (lines, entries) = sync_channel(waiting);
        let lost = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&lost);
        thread::spawn(move || write(&path, most_bytes, &entries, &counted));
        Self { lines, lost }
    }

    /// What writes every line of Draken itself into this log, and none of its libraries'.
    pub fn subscriber(&self) -> impl tracing::Subscriber + Send + Sync + use<> {
        let own = tracing_subscriber::filter::filter_fn(|about| {
            about.target().starts_with(env!("CARGO_CRATE_NAME")) && *about.level() <= Level::INFO
        });
        let layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(self.clone())
            .with_filter(own);
        tracing_subscriber::registry().with(layer)
    }

    /// Makes this the log of the whole program.
    pub fn take_over(&self) {
        if tracing::subscriber::set_global_default(self.subscriber()).is_err() {
            tracing::warn!(next = "the first log stays", "there is a log already");
        }
    }

    /// Takes the size at which a new file starts, once the settings are known.
    pub fn limit(&self, most_bytes: usize) {
        if self.lines.try_send(Entry::Limit(most_bytes)).is_err() {
            tracing::warn!(next = "the usual size stays", "log size not taken");
        }
    }

    /// Waits until everything said so far is in the file, at most so long. Answers whether it is.
    #[must_use]
    pub fn finish(&self, limit: Duration) -> bool {
        let (done, wait) = sync_channel(1); // constant: one answer
        self.lines.try_send(Entry::End(done)).is_ok() && wait.recv_timeout(limit).is_ok()
    }
}

impl<'a> MakeWriter<'a> for Log {
    type Writer = Line;

    fn make_writer(&'a self) -> Line {
        Line {
            log: self.clone(),
            bytes: Vec::new(),
        }
    }
}

impl Write for Line {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Line {
    fn drop(&mut self) {
        let bytes = std::mem::take(&mut self.bytes);
        if !bytes.is_empty() && self.log.lines.try_send(Entry::Line(bytes)).is_err() {
            self.log.lost.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The file, and how much is in it.
struct Open {
    file: File,
    bytes: usize,
}

fn open(path: &Path) -> io::Result<Open> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    let bytes = usize::try_from(file.metadata()?.len()).unwrap_or(usize::MAX);
    Ok(Open { file, bytes })
}

fn put(
    open_file: &mut Option<Open>,
    path: &Path,
    most_bytes: usize,
    line: &[u8],
) -> io::Result<()> {
    if open_file
        .as_ref()
        .is_some_and(|open| open.bytes.saturating_add(line.len()) > most_bytes)
    {
        *open_file = None;
        fs::rename(path, path.with_extension("log.old"))?;
    }
    let open = match open_file {
        Some(open) => open,
        None => open_file.insert(open(path)?),
    };
    open.file.write_all(line)?;
    open.bytes += line.len();
    Ok(())
}

/// Writes line after line. What the disk refuses is counted and said once it takes lines again.
fn write(path: &Path, mut most_bytes: usize, entries: &Receiver<Entry>, lost: &AtomicUsize) {
    let mut file = None;
    for entry in entries {
        match entry {
            Entry::Line(line) => {
                let missing = lost.swap(0, Ordering::Relaxed);
                let said = format!("{missing} lines were lost here\n");
                let before = if missing > 0 { said.as_bytes() } else { &[] };
                let text = [before, &line].concat();
                if put(&mut file, path, most_bytes, &text).is_err() {
                    file = None;
                    lost.fetch_add(missing + 1, Ordering::Relaxed);
                }
            }
            Entry::Limit(bytes) => most_bytes = bytes,
            // The one who asked may have stopped waiting.
            Entry::End(done) => drop(done.try_send(())),
        }
    }
}
