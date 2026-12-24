//! The terminal engine: a shell on a device of its own, and the screen its output makes.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;

use alacritty_terminal::Term;
use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg, State};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::Config;
use alacritty_terminal::tty::{self, Pty};
use alacritty_terminal::vte::ansi::{NamedColor, Rgb};

use crate::copying::Dims;
use crate::error::Error;
use crate::free::free_bytes;
use crate::keeper::{Hears, Held, MOST, Past};
use crate::mood::{Mark, Title, read_title};
use crate::outside::{
    Gone, Keeps, Scroll, Select, Shell, ShellEvent, ShellOrder, Size, Surroundings, ToldColours,
    Wake, WholeText,
};
use crate::past::Store;
use crate::screen::Screen;
use crate::theme::{Colour, Ink};

/// Hears what the engine reports. It is called while the engine holds its lock, so it never waits.
#[derive(Clone)]
struct Listener(Arc<Heard>);

struct Heard {
    events: SyncSender<ShellEvent>,
    lost: AtomicUsize,
    output: AtomicBool,
    /// How the program ended. It has a place of its own, so that a full queue cannot lose it.
    ended: OnceLock<Option<i32>>,
    to_program: OnceLock<EventLoopSender>,
    told: Mutex<(ToldColours, Size)>,
    /// The token in the marks of this terminal's own shell.
    token: String,
    /// Whether the shell waits at its prompt, as its marks say. Without marks it never does.
    at_prompt: AtomicBool,
    wake: Wake,
    /// Wakes the keeper of the old lines.
    keeper: SyncSender<()>,
}

impl Listener {
    fn report(&self, event: ShellEvent) {
        if self.0.events.try_send(event).is_err() {
            self.0.lost.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn answer(&self, text: String) {
        if let Some(program) = self.0.to_program.get()
            && program.send(Msg::Input(text.into_bytes().into())).is_err()
        {
            // The program is gone, so nobody waits for the answer; its end is reported on its own.
            self.0.lost.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The mark of an ended command comes just before the prompt, and that of a new one when the prompt is left.
    fn hear_mark(&self, title: &str) {
        let is_there = match read_title(title, &self.0.token, title.len()) {
            Title::Mark(Mark::End(_)) => true,
            Title::Mark(Mark::Run) => false,
            Title::Mark(_) | Title::At(_) | Title::Broken | Title::Text => return,
        };
        self.0.at_prompt.store(is_there, Ordering::Release);
    }

    fn told(&self) -> (ToldColours, Size) {
        *self.0.told.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        match event {
            Event::Wakeup => {
                // safe-because: while the last wake waits for the keeper, one more says nothing new
                self.0.keeper.try_send(()).unwrap_or_default();
                // Once is enough until the desk asks: a flood comes in 100,000 small pieces.
                if self.0.output.swap(true, Ordering::AcqRel) {
                    return;
                }
            }
            Event::Title(title) => {
                self.hear_mark(&title);
                self.report(ShellEvent::Title(title));
            }
            Event::ResetTitle => self.report(ShellEvent::TitleGone),
            Event::ClipboardStore(_, text) => self.report(ShellEvent::Copied(text)),
            Event::Bell => self.report(ShellEvent::Bell),
            Event::PtyWrite(text) => return self.answer(text),
            Event::ColorRequest(index, write) => {
                let (told, _) = self.told();
                return self.answer(write(rgb(told_colour(told, index))));
            }
            Event::TextAreaSizeRequest(write) => {
                let (_, size) = self.told();
                return self.answer(write(window_size(size)));
            }
            // It is set once; a second end of the same program says nothing new.
            Event::ChildExit(status) => drop(self.0.ended.set(status.code())),
            Event::Exit => drop(self.0.ended.set(None)),
            // The clipboard is never given to a program, and the cursor does not blink.
            Event::ClipboardLoad(..) | Event::CursorBlinkingChange | Event::MouseCursorDirty => {
                return;
            }
        }
        (self.0.wake)();
    }
}

impl Hears for Listener {
    fn shown(&self) {
        self.0.output.store(true, Ordering::Release);
        (self.0.wake)();
    }

    fn gone(&self, why: &Gone) -> bool {
        let event = ShellEvent::Gone(why.clone());
        let is_heard = self.0.events.try_send(event).is_ok();
        (self.0.wake)();
        is_heard
    }
}

const fn rgb(colour: Colour) -> Rgb {
    Rgb {
        r: colour.red,
        g: colour.green,
        b: colour.blue,
    }
}

fn told_colour(told: ToldColours, index: usize) -> Colour {
    let ink = u8::try_from(index).map_or(
        if index == NamedColor::Background as usize {
            Ink::Paper
        } else {
            Ink::Letters
        },
        Ink::Listed,
    );
    told.palette.colour(ink, told.letters, told.background)
}

fn window_size(size: Size) -> WindowSize {
    let short = |count: usize| u16::try_from(count).unwrap_or(u16::MAX);
    let [cell_width, cell_height] = size.cell;
    WindowSize {
        num_lines: short(size.rows),
        num_cols: short(size.columns),
        cell_width,
        cell_height,
    }
}

type Reader = JoinHandle<(EventLoop<Pty, Listener>, State)>;

/// A shell run by the engine.
struct Running {
    past: Arc<Past<Listener>>,
    listener: Listener,
    events: Receiver<ShellEvent>,
    program: EventLoopSender,
    reader: Option<Reader>,
    keeper: Option<JoinHandle<()>>,
    closer: Option<JoinHandle<()>>,
    end_told: bool,
}

/// Starts a shell on a device of its own.
///
/// # Errors
/// When the program cannot be started.
pub fn start(
    order: &ShellOrder,
    around: &Surroundings,
    wake: Wake,
) -> Result<Box<dyn Shell>, Error> {
    let failed = |cause| Error::Program {
        program: around.program.clone(),
        cause,
    };
    let options = tty::Options {
        shell: Some(tty::Shell::new(
            around.program.clone(),
            vec!["-l".to_owned()],
        )),
        working_directory: Some(around.folder.clone()),
        drain_on_exit: true,
        env: around.environment.iter().cloned().collect(),
    };
    let pty = tty::new(&options, window_size(order.size), 0).map_err(failed)?;
    let (sender, events) = sync_channel(order.events_max);
    let (wakes, woken) = sync_channel(1);
    let listener = Listener(Arc::new(Heard {
        events: sender,
        lost: AtomicUsize::new(0),
        output: AtomicBool::new(false),
        ended: OnceLock::new(),
        to_program: OnceLock::new(),
        told: Mutex::new((order.told, order.size)),
        token: order.token.clone(),
        at_prompt: AtomicBool::new(false),
        wake,
        keeper: wakes.clone(),
    }));
    let config = Config {
        scrolling_history: MOST,
        ..Config::default()
    };
    let term = Arc::new(FairMutex::new(Term::new(
        config,
        &Dims::from(order.size),
        listener.clone(),
    )));
    let engine =
        EventLoop::new(Arc::clone(&term), listener.clone(), pty, true, false).map_err(failed)?;
    let program = engine.channel();
    drop(listener.0.to_program.set(program.clone()));
    let reader = Some(engine.spawn());
    let store = Store::new(around.old_lines.clone(), order.keeps, free_bytes);
    // `stop` ends it and waits for it.
    let (past, keeper) = Past::start(
        term,
        store,
        order.scrollback_lines,
        (wakes, woken),
        listener.clone(),
    );
    Ok(Box::new(Running {
        past,
        listener,
        events,
        program,
        reader,
        keeper: Some(keeper),
        closer: None,
        end_told: false,
    }))
}

impl Shell for Running {
    fn send(&mut self, bytes: Vec<u8>) -> bool {
        self.program.send(Msg::Input(bytes.into())).is_ok()
    }

    fn resize(&mut self, size: Size) {
        self.listener
            .0
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .1 = size;
        self.past.resize(size, &self.listener.0.at_prompt);
        if self.program.send(Msg::Resize(window_size(size))).is_err() {
            tracing::debug!("size not told: the program has ended");
        }
    }

    fn copy(&self, into: &mut Screen) {
        self.past.copy(into);
    }

    fn take_output(&mut self) -> bool {
        self.listener.0.output.swap(false, Ordering::AcqRel)
    }

    fn next_event(&mut self) -> Option<ShellEvent> {
        if let Ok(event) = self.events.try_recv() {
            return Some(event);
        }
        let lost = self.listener.0.lost.swap(0, Ordering::Relaxed);
        if lost > 0 {
            return Some(ShellEvent::Lost(lost));
        }
        let ended = self.listener.0.ended.get().filter(|_| !self.end_told)?;
        self.end_told = true;
        Some(ShellEvent::Ended(*ended))
    }

    fn scroll(&mut self, by: Scroll) {
        self.past.scroll(by);
    }

    fn keep(&mut self, keeps: Keeps) {
        self.past.keep(keeps);
    }

    fn select(&mut self, change: Select) {
        self.past.select(change);
    }

    fn selected(&self) -> Option<String> {
        self.past.selected()
    }

    fn text(&self) -> Box<dyn WholeText> {
        Box::new(Held(Arc::clone(&self.past)))
    }

    fn clear_scrollback(&mut self) {
        self.past.erase();
    }

    fn told_colours(&mut self, told: ToldColours) {
        self.listener
            .0
            .told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .0 = told;
    }

    fn stop(&mut self) {
        let Some(reader) = self.reader.take() else {
            return;
        };
        if self.program.send(Msg::Shutdown).is_err() {
            tracing::debug!("hang-up not sent: the program has ended");
        }
        self.past.close();
        let keeper = self.keeper.take();
        let wake = Arc::clone(&self.listener.0.wake);
        // The engine's device waits for its program when it is dropped, and a program may ignore the hang-up. So
        // that happens on a thread of its own, which nobody has to wait for.
        self.closer = Some(std::thread::spawn(move || {
            if keeper.is_some_and(|keeper| keeper.join().is_err()) {
                tracing::error!(
                    next = "the terminal closes as usual",
                    "the keeper of old lines broke down"
                );
            }
            drop(reader.join());
            wake();
        }));
    }

    fn stopped(&self) -> bool {
        self.reader.is_none() && self.closer.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Palette;

    const SIZE: Size = Size {
        columns: 20,
        rows: 4,
        cell: [9, 18],
    };

    fn listener() -> (Listener, Receiver<ShellEvent>) {
        let (events, heard) = sync_channel(4);
        let told = ToldColours {
            palette: Palette::Matrix,
            letters: Colour::hex(0x00_ff_41),
            background: Colour::BLACK,
        };
        let listener = Listener(Arc::new(Heard {
            events,
            lost: AtomicUsize::new(0),
            output: AtomicBool::new(false),
            ended: OnceLock::new(),
            to_program: OnceLock::new(),
            told: Mutex::new((told, SIZE)),
            token: String::new(),
            at_prompt: AtomicBool::new(false),
            wake: Arc::new(|| {}),
            keeper: sync_channel(1).0,
        }));
        (listener, heard)
    }

    #[test]
    fn events_that_do_not_fit_are_counted_and_the_end_is_never_lost() {
        let (listener, heard) = listener();
        for _ in 0..10 {
            listener.send_event(Event::Bell);
        }
        listener.send_event(Event::Exit);
        assert_eq!(heard.try_iter().count(), 4);
        assert_eq!(listener.0.lost.load(Ordering::Relaxed), 6);
        assert_eq!(listener.0.ended.get(), Some(&None));
    }

    #[test]
    fn a_program_that_asks_is_told_the_colours() {
        let told = listener().0.told().0;
        assert_eq!(
            told_colour(told, NamedColor::Background as usize),
            Colour::BLACK
        );
        assert_eq!(
            told_colour(told, NamedColor::Foreground as usize),
            Colour::hex(0x00_ff_41)
        );
    }
}
