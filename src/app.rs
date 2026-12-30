//! The windows of the Mac: tells Draken what happens in each, and carries out its orders.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use objc2_app_kit::NSWorkspace;
use tracing::{info, warn};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::platform::macos::{EventLoopBuilderExtMacOS, WindowAttributesExtMacOS};
use winit::window::{Window, WindowId};

use crate::desk::{Chance, Desk, NewSession, Order, Ways};
use crate::dock::Dock;
use crate::gaps::Watch;
use crate::grab::{End, LEAST, Pull};
use crate::hand::{mouse_in, put};
use crate::happened::{happened, happened_over, pixels, scale};
use crate::keys::Mods;
use crate::log::Log;
use crate::native::{Mouse, Native, is_hidden, rooms};
use crate::outside::{Outside, Wake};
use crate::pace::Seen;
use crate::pointer::{Pointer, settle};
use crate::shown::{Shown, canvas_of};
use crate::store::Fonts;
use crate::windows::{WindowNumber, Windows, title};

/// What other threads tell the window's thread.
pub enum News {
    /// There is something to look at.
    Wake,
    /// The fonts were found.
    Fonts(Box<dyn Fonts + Send>),
    /// The icon in the Dock was clicked.
    Dock,
}

/// Draken as an app of the Mac.
struct App {
    windows: Windows,
    shown: BTreeMap<WindowNumber, Shown>,
    /// Whether a wake is on its way: many of them are one.
    woken: Arc<AtomicBool>,
    /// Hears of the mouse beyond the windows of Draken.
    watch: Watch,
    log: Log,
    /// Hears a click on the icon in the Dock.
    dock: Option<Dock>,
}

/// How much further right and lower a new window opens than the one it is opened from, in points. constant: its strip
/// stays free.
const STEP: f64 = 28.0;

/// Why Draken could not run.
pub type Failure = winit::error::EventLoopError;

/// Runs Draken until its last window closes. `find_fonts` runs on a thread of its own.
///
/// # Errors
/// When the Mac gives it no event loop.
pub fn run(
    outside: Arc<dyn Outside>,
    find_fonts: impl FnOnce() -> Box<dyn Fonts + Send> + Send + 'static,
    chance: Chance,
    new_session: NewSession,
    log: Log,
) -> Result<(), Failure> {
    // Without a menu of the system's own, Cmd Q and Cmd H come here as keys.
    let events = EventLoop::with_user_event()
        .with_default_menu(false)
        .build()?;
    let (woken, wake) = waker(events.create_proxy());
    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        if proxy.send_event(News::Fonts(find_fonts())).is_err() {
            info!("fonts found after the end");
        }
    });
    let told = events.create_proxy();
    let dock = Dock::new(Box::new(move || {
        if told.send_event(News::Dock).is_err() {
            info!("the icon in the Dock clicked after the end");
        }
    }));
    if dock.is_none() {
        warn!(
            cause = "this is not the thread of the windows",
            next = "the icon brings the drum only while no terminal is displayed",
            "the Dock is not listened to"
        );
    }
    let watch = Watch::new(Arc::clone(&wake));
    let ways = Ways {
        outside,
        wake,
        chance,
        new_session,
        is_calm: Rc::new(|| {
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
        }),
    };
    let mut app = App {
        windows: Windows::new(ways, Instant::now()),
        shown: BTreeMap::new(),
        woken,
        watch,
        log,
        dock,
    };
    events.run_app(&mut app)
}

/// Wakes the window's thread, with one event for any number of calls before it is taken.
fn waker(proxy: EventLoopProxy<News>) -> (Arc<AtomicBool>, Wake) {
    let woken = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&woken);
    let wake = move || {
        if !flag.swap(true, Ordering::AcqRel) && proxy.send_event(News::Wake).is_err() {
            info!("woken after the end");
        }
    };
    (woken, Arc::new(wake))
}

impl App {
    /// Opens a window: the first one where the Mac puts it, a further one beside the one that had the keys.
    fn open(&mut self, number: WindowNumber, [width, height]: [f32; 2], events: &ActiveEventLoop) {
        let mut wanted = Window::default_attributes()
            .with_title(title(number))
            .with_inner_size(LogicalSize::new(width, height))
            .with_min_inner_size(LogicalSize::new(LEAST[0], LEAST[1]))
            .with_transparent(true)
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true);
        if let Some(place) = self.beside(number, [width, height]) {
            wanted = wanted.with_position(place);
        }
        let window = match events.create_window(wanted) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                warn!(%error, number, next = "it closes", "no window");
                if let Some(desk) = self.windows.desk_mut(number) {
                    desk.quit(Instant::now());
                }
                return;
            }
        };
        // Clear parts of the window take clicks too, instead of handing them to what is behind.
        if let Err(error) = window.set_cursor_hittest(true) {
            warn!(%error, next = "clicks on clear parts go through", "hit test not set");
        }
        window.set_ime_allowed(true);
        let native = Native::of(&title(number), window.scale_factor());
        let canvas = canvas_of(&window);
        let (size, scale) = (pixels(window.inner_size()), scale(&window));
        let shown = Shown {
            window,
            mods: Mods::NONE,
            focused: true,
            covered: false,
            told: Seen::InFront,
            over: None,
            option_as_alt: None,
            native,
            hand: None,
            pointer: Pointer::usual(),
        };
        // The desk learns where its window stands before it has its size: a cluster that comes with the window is
        // arranged with that size, and would go to the corner of the screen.
        stands(&mut self.windows, number, &shown);
        if let Some(desk) = self.windows.desk_mut(number) {
            desk.take_canvas(Box::new(canvas), size, scale, Instant::now());
        }
        self.shown.insert(number, shown);
    }

    /// Gives a window the frame of its cluster, and lets the desk draw it at the same moment.
    fn frame(&mut self, number: WindowNumber, wanted: [f32; 4]) {
        let desk = self.windows.desk_mut(number);
        let (Some(desk), Some(shown)) = (desk, self.shown.get(&number)) else {
            return;
        };
        let mut paints = |frame| desk.framed(frame, Instant::now());
        if let Some(native) = &shown.native {
            native.frame(wanted, &mut paints);
        } else {
            let sides = Pull {
                across: End::Last,
                down: End::Last,
            };
            put(&shown.window, wanted, sides);
            paints(wanted);
        }
        if let Some(place) = shown.place() {
            self.windows.moved(number, place);
        }
    }

    /// Lets go of the mouse where it is over a gap of a cluster, and takes it again beside one.
    fn mind_gaps(&mut self) {
        let has_gaps = |number: &WindowNumber| {
            let desk = self.windows.desk(*number);
            desk.is_some_and(Desk::has_gaps)
        };
        let wanted = self.shown.keys().any(has_gaps);
        let hears = self.watch.want(wanted);
        for (number, shown) in &mut self.shown {
            let is_over_gap = hears
                && self.windows.desk(*number).is_some_and(|desk| {
                    let at = mouse_in(&shown.window).filter(|_| desk.has_gaps());
                    at.is_some_and(|at| !desk.takes(at))
                });
            if let Some(native) = &mut shown.native {
                native.set_mouse(if is_over_gap {
                    Mouse::LetThrough
                } else {
                    Mouse::Taken
                });
            }
        }
    }

    /// Where a further window opens: a step beside the one that was in front, and on none that is there already.
    fn beside(&self, number: WindowNumber, size: [f32; 2]) -> Option<LogicalPosition<f64>> {
        let order = self.windows.order();
        let front = order.iter().find(|other| **other != number)?;
        let window = &self.shown.get(front)?.window;
        let screen = window.current_monitor()?;
        let factor = window.scale_factor();
        let corner: LogicalPosition<f64> = screen.position().to_logical(factor);
        let room: LogicalSize<f64> = screen.size().to_logical(factor);
        let taken: Vec<[f64; 2]> = self.shown.values().filter_map(Shown::corner).collect();
        let [x, y] = stepped(
            self.shown.get(front)?.corner()?,
            &taken,
            size.map(f64::from),
            [corner.x, corner.y, room.width, room.height],
        );
        Some(LogicalPosition::new(x, y))
    }

    fn carry_out(&mut self, number: WindowNumber, order: Order, events: &ActiveEventLoop) {
        if let Order::Open(size) = order {
            if let Some(desk) = self.windows.desk(number) {
                self.log.limit(desk.config().log_max_bytes);
            }
            self.open(number, size, events);
        } else if let Order::Frame(wanted) = order {
            self.frame(number, wanted);
        } else if let Order::Over(wanted) = order {
            let desk = self.windows.desk_mut(number);
            if let (Some(desk), Some(shown)) = (desk, self.shown.get_mut(&number)) {
                let title = format!("{} over the screen", title(number));
                shown.stand_over(wanted, (&title, desk), events);
            }
        } else if order == Order::Exit {
            self.shown.remove(&number);
            if self.windows.order().is_empty() {
                events.exit();
            }
        } else if let Some(shown) = self.shown.get_mut(&number) {
            shown.carry_out(order, events);
        }
        // A window that closed may have had the mouse on its edge.
        if matches!(order, Order::Point(_) | Order::Exit) {
            settle(self.shown.values().map(|one| &one.pointer));
        }
    }

    /// Tells the desks that lost the keys or are covered. Not at once: a click on the drum takes them from its window for
    /// a moment.
    fn tell_seen(&mut self, now: Instant) {
        for (number, shown) in &mut self.shown {
            let seen = shown.seen();
            if shown.told != seen {
                shown.told = seen;
                self.windows.seen(*number, seen, now);
            }
        }
    }

    /// Lets the windows do their turn and sleeps until one wants the next.
    fn turn(&mut self, events: &ActiveEventLoop) {
        self.woken.store(false, Ordering::Release);
        let now = Instant::now();
        self.tell_seen(now);
        for (number, order) in self.windows.turn(now) {
            self.carry_out(number, order, events);
        }
        for (number, shown) in &mut self.shown {
            if let Some(desk) = self.windows.desk_mut(*number) {
                shown.tell(desk);
            }
        }
        self.mind_gaps();
        events.set_control_flow(match self.windows.next(now) {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
}

/// Tells Draken where a window stands, and on what screen.
fn stands(windows: &mut Windows, number: WindowNumber, shown: &Shown) {
    if let Some(place) = shown.place() {
        windows.moved(number, place);
    }
    let room = shown.native.as_ref().and_then(Native::room);
    if let (Some(room), Some(desk)) = (room, windows.desk_mut(number)) {
        desk.stands_on(room);
        desk.know_screens(rooms().0);
    }
}

/// All terminals are hidden, and the operator has called for them: the drum opens on the screen where the mouse is.
fn called_from(desk: &mut Desk) {
    let (rooms, at) = rooms();
    if let Some(room) = at.and_then(|at| rooms.get(at)) {
        desk.stands_on(*room);
    }
    desk.know_screens(rooms);
    desk.called();
}

/// The left top of a window of this size that opens a step beside another one, on a screen with this left, top, width
/// and height. It takes more steps while a window is there already, and begins at the left top of the screen when it
/// would not be whole. All in points.
fn stepped(
    from: [f64; 2],
    taken: &[[f64; 2]],
    size: [f64; 2],
    [left, top, wide, high]: [f64; 4],
) -> [f64; 2] {
    let steps = |[x, y]: [f64; 2]| {
        let place = move |count: u16| [x + STEP * f64::from(count), y + STEP * f64::from(count)];
        (1..=u16::MAX).map(place)
    };
    let is_whole = |[x, y]: &[f64; 2]| x + size[0] <= left + wide && y + size[1] <= top + high;
    let is_free = |[x, y]: &[f64; 2]| {
        let is_there = |[a, b]: &[f64; 2]| (x - a).abs() < STEP / 2.0 && (y - b).abs() < STEP / 2.0;
        !taken.iter().any(is_there)
    };
    let beside = steps(from).take_while(is_whole).find(is_free);
    beside
        .or_else(|| steps([left, top]).find(is_free))
        .unwrap_or(from)
}

impl ApplicationHandler<News> for App {
    fn resumed(&mut self, _: &ActiveEventLoop) {
        // The Mac has launched Draken: from now on its own answer to a click on the icon in the Dock is in place.
        if let Some(dock) = &self.dock {
            dock.listen();
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, news: News) {
        match news {
            News::Wake => {}
            News::Fonts(fonts) => self.windows.take_fonts(fonts, Instant::now()),
            News::Dock => {
                // The window in front is the one that has the keys, or gets them with this click.
                let front = self.windows.order().first().copied();
                if let Some(desk) = front.and_then(|number| self.windows.desk_mut(number)) {
                    desk.dock_clicked(Instant::now());
                }
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, which: WindowId, event: WindowEvent) {
        let now = Instant::now();
        let mut all = self.shown.iter_mut();
        let is_it = |shown: &Shown| {
            let over = shown.over.as_ref();
            shown.window.id() == which || over.is_some_and(|over| over.window.id() == which)
        };
        // What still comes for a window that has closed is of no use any more.
        let Some((number, shown)) = all.find(|(_, shown)| is_it(shown)) else {
            return;
        };
        if shown.window.id() != which {
            if matches!(event, WindowEvent::CursorMoved { .. }) {
                self.windows.mouse_in(*number);
            }
            if let Some(desk) = self.windows.desk_mut(*number) {
                // The Mac gives the keys back to the window that had them last, and after a click in the drum it is this one.
                if event == WindowEvent::Focused(true) && desk.is_away() && is_hidden() {
                    called_from(desk);
                    shown.window.focus_window();
                }
                happened_over(shown, desk, event, now);
            }
        } else if let WindowEvent::Focused(focused) = event {
            shown.focused = focused;
            let desk = self.windows.desk_mut(*number);
            if let Some(desk) = desk.filter(|desk| focused && desk.is_away() && is_hidden()) {
                called_from(desk);
            }
            if shown.seen() == Seen::InFront {
                shown.told = Seen::InFront;
                self.windows.seen(*number, Seen::InFront, now);
            }
        } else if let WindowEvent::Occluded(covered) = event {
            shown.covered = covered;
        } else {
            if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
                stands(&mut self.windows, *number, shown);
            }
            if matches!(event, WindowEvent::CursorMoved { .. }) {
                self.windows.mouse_in(*number);
            }
            if let Some(desk) = self.windows.desk_mut(*number) {
                happened(shown, desk, event, now);
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.turn(events);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // The Mac ends Draken on its own too, from the Dock or when it shuts down.
        self.windows.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_opens_beside_the_last_one_and_whole_on_the_screen() {
        let screen = [1_000.0, 0.0, 1_440.0, 900.0];
        let place = |from, taken: &[[f64; 2]]| stepped(from, taken, [800.0, 500.0], screen);
        let from = [1_100.0, 90.0];
        assert_eq!(place(from, &[from]), [1_128.0, 118.0]);
        let taken = [from, [1_128.0, 118.0], [1_156.0, 146.0]];
        assert_eq!(place(from, &taken), [1_184.0, 174.0], "none on another");
        for low_or_right in [[1_100.0, 380.0], [1_620.0, 90.0]] {
            assert_eq!(place(low_or_right, &[low_or_right]), [1_028.0, 28.0]);
        }
        let taken = [[1_100.0, 380.0], [1_028.0, 28.0]];
        assert_eq!(place(taken[0], &taken), [1_056.0, 56.0]);
    }
}
