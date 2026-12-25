//! The windows of the Mac: tells Draken what happens in each, and carries out its orders.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use tracing::{info, warn};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{
    ElementState, Ime, Modifiers, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersKeyState;
use winit::platform::macos::{
    ActiveEventLoopExtMacOS, EventLoopBuilderExtMacOS, WindowAttributesExtMacOS, WindowExtMacOS,
};
use winit::window::{Fullscreen, UserAttentionType, Window, WindowId};

use crate::config::OptionAsAlt;
use crate::desk::{Chance, Desk, NewSession, Order, Ways};
use crate::gpu::window::WindowCanvas;
use crate::grab::LEAST;
use crate::hand::{Hand, mouse_in};
use crate::input::{button, press};
use crate::keys::Mods;
use crate::log::Log;
use crate::outside::{Outside, Wake};
use crate::pace::Seen;
use crate::pointer::{Pointer, settle};
use crate::store::Fonts;
use crate::windows::{WindowNumber, Windows, title};

/// What other threads tell the window's thread.
pub enum News {
    /// There is something to look at.
    Wake,
    /// The fonts were found.
    Fonts(Box<dyn Fonts + Send>),
}

/// A window of the Mac.
struct Shown {
    window: Arc<Window>,
    mods: Mods,
    focused: bool,
    covered: bool,
    option_as_alt: Option<OptionAsAlt>,
    /// What the mouse holds of it.
    hand: Option<Hand>,
    /// What the pointer looks like in it while nothing is held.
    pointer: Pointer,
}

/// Draken as an app of the Mac.
struct App {
    windows: Windows,
    shown: BTreeMap<WindowNumber, Shown>,
    /// Whether a wake is on its way: many of them are one.
    woken: Arc<AtomicBool>,
    log: Log,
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
    let ways = Ways {
        outside,
        wake,
        chance,
        new_session,
    };
    let mut app = App {
        windows: Windows::new(ways, Instant::now()),
        shown: BTreeMap::new(),
        woken,
        log,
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

impl Shown {
    /// The left top of what it shows, in points.
    fn place(&self) -> Option<[f32; 2]> {
        let place = self.window.inner_position().ok()?; // safe-because: only a phone has none
        Some(self.in_points(place).map(crate::units::narrow))
    }

    /// Its left top with all that belongs to it, in points.
    fn corner(&self) -> Option<[f64; 2]> {
        let place = self.window.outer_position().ok()?; // safe-because: only a phone has none
        Some(self.in_points(place))
    }

    fn in_points(&self, place: PhysicalPosition<i32>) -> [f64; 2] {
        let place: LogicalPosition<f64> = place.to_logical(self.window.scale_factor());
        [place.x, place.y]
    }

    fn seen(&self) -> Seen {
        match (self.covered, self.focused) {
            (true, _) => Seen::Not,
            (false, true) => Seen::InFront,
            (false, false) => Seen::Behind,
        }
    }

    /// Tells the desk whether the window fills the screen, and the window which Option key types symbols and where the
    /// cursor is, for the window of an input method.
    fn tell(&mut self, desk: &mut Desk) {
        desk.fills_screen(self.window.fullscreen().is_some());
        let wanted = desk.config().option_as_alt;
        if self.option_as_alt != Some(wanted) {
            self.option_as_alt = Some(wanted);
            self.window.set_option_as_alt(match wanted {
                OptionAsAlt::None => winit::platform::macos::OptionAsAlt::None,
                OptionAsAlt::Left => winit::platform::macos::OptionAsAlt::OnlyLeft,
                OptionAsAlt::Right => winit::platform::macos::OptionAsAlt::OnlyRight,
                OptionAsAlt::Both => winit::platform::macos::OptionAsAlt::Both,
            });
        }
        if let Some([x, y, width, height]) = desk.cursor_moved() {
            self.window.set_ime_cursor_area(
                PhysicalPosition::new(x, y),
                PhysicalSize::new(width, height),
            );
        }
    }

    fn mods_changed(&mut self, held: &Modifiers, desk: &mut Desk) {
        let state = held.state();
        let left = held.lalt_state() == ModifiersKeyState::Pressed;
        let right = held.ralt_state() == ModifiersKeyState::Pressed;
        let alt = match desk.config().option_as_alt {
            OptionAsAlt::None => false,
            OptionAsAlt::Left => left,
            OptionAsAlt::Right => right,
            OptionAsAlt::Both => state.alt_key(),
        };
        self.mods = Mods::NONE
            .with_if(Mods::SHIFT, state.shift_key())
            .with_if(Mods::CTRL, state.control_key())
            .with_if(Mods::CMD, state.super_key())
            .with_if(Mods::OPTION, state.alt_key())
            .with_if(Mods::ALT, alt);
        if !state.super_key() {
            desk.let_go_of_cmd(Instant::now());
        }
        if !(state.super_key() && state.alt_key()) {
            desk.let_go(Instant::now());
        }
    }

    fn carry_out(&mut self, order: Order, events: &ActiveEventLoop) {
        let window = &self.window;
        match order {
            Order::Blur(blur) => window.set_blur(blur),
            Order::Shadow(shadow) => window.set_has_shadow(shadow),
            Order::FullScreen => {
                let now = window.fullscreen().is_some();
                window.set_fullscreen((!now).then_some(Fullscreen::Borderless(None)));
            }
            Order::Hide => events.hide_application(),
            Order::Drag => {
                if let Err(error) = window.drag_window() {
                    info!(%error, "window not dragged");
                }
            }
            Order::Grab(pull) => self.hand = Hand::take(window, pull, &self.pointer),
            Order::LetGo => {
                if self.hand.take().is_some() {
                    self.pointer.give(window);
                }
            }
            Order::Point(shown) => {
                self.pointer = Pointer::of(shown, events);
                self.pointer.give(window);
            }
            Order::Attention => {
                window.request_user_attention(Some(UserAttentionType::Informational))
            }
            Order::Front => {
                window.set_minimized(false);
                window.focus_window();
            }
            // What concerns more than this window is done before it comes here.
            Order::Open(_)
            | Order::Exit
            | Order::NewWindow
            | Order::Take { .. }
            | Order::NextWindow
            | Order::Through(_)
            | Order::Quit
            | Order::CloseAll(_) => {}
        }
    }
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
        let shown = Arc::clone(&window);
        let make =
            Box::new(move |instance: &wgpu::Instance| instance.create_surface(Arc::clone(&shown)));
        let size = window.inner_size();
        let canvas = WindowCanvas::new(make, [size.width, size.height]);
        if let Some(desk) = self.windows.desk_mut(number) {
            let (size, scale) = (pixels(size), scale(&window));
            desk.take_canvas(Box::new(canvas), size, scale, Instant::now());
        }
        let shown = Shown {
            window,
            mods: Mods::NONE,
            focused: true,
            covered: false,
            option_as_alt: None,
            hand: None,
            pointer: Pointer::usual(),
        };
        if let Some(place) = shown.place() {
            self.windows.moved(number, place);
        }
        self.shown.insert(number, shown);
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

    /// Lets the windows do their turn and sleeps until one wants the next.
    fn turn(&mut self, events: &ActiveEventLoop) {
        self.woken.store(false, Ordering::Release);
        let now = Instant::now();
        for (number, order) in self.windows.turn(now) {
            self.carry_out(number, order, events);
        }
        for (number, shown) in &mut self.shown {
            if let Some(desk) = self.windows.desk_mut(*number) {
                shown.tell(desk);
            }
        }
        events.set_control_flow(match self.windows.next(now) {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }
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

fn wheel(desk: &mut Desk, mods: Mods, delta: MouseScrollDelta, phase: TouchPhase) {
    let now = Instant::now();
    let pixels = match delta {
        MouseScrollDelta::LineDelta(_, lines) => lines * desk.row_height(),
        MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => crate::units::narrow(y),
    };
    if pixels != 0.0 {
        desk.wheel(pixels, mods, now);
    }
    if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
        desk.let_go(now);
    }
}

fn mouse(desk: &mut Desk, mods: Mods, which: MouseButton, state: ElementState) {
    let Some(button) = button(which) else { return };
    let now = Instant::now();
    match state {
        ElementState::Pressed => desk.mouse_pressed(button, mods, now),
        ElementState::Released => desk.mouse_released(button, mods, now),
    }
}

fn pixels(size: PhysicalSize<u32>) -> [f32; 2] {
    [size.width, size.height].map(|side| crate::units::measure(side as usize))
}

fn scale(window: &Window) -> f32 {
    crate::units::narrow(window.scale_factor())
}

impl ApplicationHandler<News> for App {
    fn resumed(&mut self, _: &ActiveEventLoop) {}

    fn user_event(&mut self, _: &ActiveEventLoop, news: News) {
        match news {
            News::Wake => {}
            News::Fonts(fonts) => self.windows.take_fonts(fonts, Instant::now()),
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, which: WindowId, event: WindowEvent) {
        let now = Instant::now();
        let mut all = self.shown.iter_mut();
        // What still comes for a window that has closed is of no use any more.
        let Some((number, shown)) = all.find(|(_, shown)| shown.window.id() == which) else {
            return;
        };
        if let WindowEvent::Focused(focused) = event {
            shown.focused = focused;
            self.windows.seen(*number, shown.seen(), now);
        } else if let WindowEvent::Occluded(covered) = event {
            shown.covered = covered;
            self.windows.seen(*number, shown.seen(), now);
        } else {
            if matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_))
                && let Some(place) = shown.place()
            {
                self.windows.moved(*number, place);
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

/// Tells a desk what happened in its window.
fn happened(shown: &mut Shown, desk: &mut Desk, event: WindowEvent, now: Instant) {
    match event {
        WindowEvent::Resized(size) => desk.resized(pixels(size), scale(&shown.window), now),
        WindowEvent::RedrawRequested => desk.spoiled(),
        WindowEvent::CloseRequested => desk.close_window(now),
        WindowEvent::ModifiersChanged(held) => shown.mods_changed(&held, desk),
        WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } if event.state.is_pressed() => {
            if let Some(press) = press(&event, shown.mods) {
                desk.key(&press, now);
            }
        }
        WindowEvent::Ime(Ime::Commit(text)) => desk.text(&text, now),
        // The event does not say where, so the Mac is asked for the mouse.
        WindowEvent::DroppedFile(path) => desk.dropped(&path, mouse_in(&shown.window), now),
        WindowEvent::CursorMoved { position, .. } => {
            if let Some(hand) = &shown.hand {
                hand.follow(&shown.window, &shown.pointer);
            }
            let at = [position.x, position.y].map(crate::units::narrow);
            desk.mouse_moved(at, shown.mods, now);
        }
        WindowEvent::MouseInput { state, button, .. } => mouse(desk, shown.mods, button, state),
        WindowEvent::CursorLeft { .. } => desk.mouse_left(),
        WindowEvent::MouseWheel { delta, phase, .. } => wheel(desk, shown.mods, delta, phase),
        // These ask nothing of a terminal, or were taken before; a new scale comes with a new size.
        WindowEvent::Focused(_)
        | WindowEvent::Occluded(_)
        | WindowEvent::ActivationTokenDone { .. }
        | WindowEvent::Moved(_)
        | WindowEvent::Destroyed
        | WindowEvent::HoveredFile(_)
        | WindowEvent::HoveredFileCancelled
        | WindowEvent::KeyboardInput { .. }
        | WindowEvent::Ime(_)
        | WindowEvent::CursorEntered { .. }
        | WindowEvent::PinchGesture { .. }
        | WindowEvent::PanGesture { .. }
        | WindowEvent::DoubleTapGesture { .. }
        | WindowEvent::RotationGesture { .. }
        | WindowEvent::TouchpadPressure { .. }
        | WindowEvent::AxisMotion { .. }
        | WindowEvent::Touch(_)
        | WindowEvent::ScaleFactorChanged { .. }
        | WindowEvent::ThemeChanged(_) => {}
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
