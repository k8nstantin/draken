//! One window of the Mac with what Draken keeps of it: it tells its desk what it is like, and does what that orders.

use std::sync::Arc;
use std::time::Instant;

use tracing::{info, warn};
use winit::dpi::{LogicalPosition, PhysicalPosition, PhysicalSize};
use winit::event::Modifiers;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::ModifiersKeyState;
use winit::platform::macos::{ActiveEventLoopExtMacOS, WindowAttributesExtMacOS, WindowExtMacOS};
use winit::window::{Fullscreen, UserAttentionType, Window, WindowLevel};

use crate::config::OptionAsAlt;
use crate::desk::{Desk, Order};
use crate::gpu::window::WindowCanvas;
use crate::grab::{End, Pull};
use crate::hand::{Hand, put};
use crate::keys::Mods;
use crate::native::{Buttons, Mouse, Native};
use crate::pace::Seen;
use crate::pointer::Pointer;

/// The clear window over the screen, for the drum and the map.
pub struct Overlay {
    /// The window. It is a dot that nobody sees while neither is there.
    pub window: Arc<Window>,
    native: Option<Native>,
    /// The frame it was given last, in points.
    stands: Option<[f32; 4]>,
    /// Whether it has the keys, after a click in it.
    pub focused: bool,
    /// Where the mouse was in it last, in pixels.
    pub at: [f32; 2],
}

impl Overlay {
    /// Makes it, hidden still, and gives the desk its picture.
    fn open(title: &str, desk: &mut Desk, events: &ActiveEventLoop) -> Option<Self> {
        let wanted = Window::default_attributes()
            .with_title(title)
            .with_visible(false)
            .with_active(false)
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(true)
            .with_has_shadow(false)
            .with_window_level(WindowLevel::AlwaysOnTop);
        let window = match events.create_window(wanted) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                warn!(%error, next = "no drum and no map", "no window over the screen");
                return None;
            }
        };
        let native = Native::of(title, window.scale_factor());
        if let Some(native) = &native {
            native.comes_and_goes();
        }
        desk.take_over(Box::new(canvas_of(&window)));
        Some(Self {
            window,
            native,
            stands: None,
            focused: false,
            at: [0.0, 0.0],
        })
    }

    /// Stands at this frame in points, or goes.
    fn stand(&mut self, wanted: Option<[f32; 4]>, desk: &mut Desk) {
        let Some(wanted) = wanted else {
            // A dot without a colour, which lets the mouse through. Hidden windows are not painted: when it came back its
            // first picture was 50 ms late.
            if let (Some(native), Some([left, top, ..])) = (&mut self.native, self.stands.take()) {
                native.set_mouse(Mouse::LetThrough);
                native.pull([left, top, 1.0, 1.0]);
            } else {
                self.window.set_visible(false);
            }
            return;
        };
        self.stands = Some(wanted);
        let scale = crate::units::narrow(self.window.scale_factor());
        let mut paints = |[_, _, wide, high]: [f32; 4]| {
            let size = [wide, high].map(|side| (side * scale).round());
            desk.over_framed(size, Instant::now());
        };
        if let Some(native) = &mut self.native {
            native.set_mouse(Mouse::Taken);
            native.scaled(self.window.scale_factor());
            native.frame(wanted, &mut paints);
            native.show();
        } else {
            let sides = Pull {
                across: End::Last,
                down: End::Last,
            };
            put(&self.window, wanted, sides);
            self.window.set_visible(true);
            paints(wanted);
        }
    }
}

/// What a window of the Mac shows its picture on.
pub fn canvas_of(window: &Arc<Window>) -> WindowCanvas {
    let shown = Arc::clone(window);
    let make =
        Box::new(move |instance: &wgpu::Instance| instance.create_surface(Arc::clone(&shown)));
    let size = window.inner_size();
    WindowCanvas::new(make, [size.width, size.height])
}

/// A window of the Mac.
pub struct Shown {
    /// The window.
    pub window: Arc<Window>,
    /// The same as the Mac has it; none when that did not list it.
    pub native: Option<Native>,
    /// The keys held with others.
    pub mods: Mods,
    /// Whether it has the keys.
    pub focused: bool,
    /// Whether nothing of it is seen.
    pub covered: bool,
    /// How much of it the operator sees, as its desk was told last.
    pub told: Seen,
    /// The window over the screen, once it was needed.
    pub over: Option<Overlay>,
    /// Which Option key types symbols, as the window was told last.
    pub option_as_alt: Option<OptionAsAlt>,
    /// What the mouse holds of it.
    pub hand: Option<Hand>,
    /// What the pointer looks like in it while nothing is held.
    pub pointer: Pointer,
}

impl Shown {
    /// The left top of what it shows, in points.
    pub fn place(&self) -> Option<[f32; 2]> {
        let place = self.window.inner_position().ok()?; // safe-because: only a phone has none
        Some(self.in_points(place).map(crate::units::narrow))
    }

    /// Its left top with all that belongs to it, in points.
    pub fn corner(&self) -> Option<[f64; 2]> {
        let place = self.window.outer_position().ok()?; // safe-because: only a phone has none
        Some(self.in_points(place))
    }

    fn in_points(&self, place: PhysicalPosition<i32>) -> [f64; 2] {
        let place: LogicalPosition<f64> = place.to_logical(self.window.scale_factor());
        [place.x, place.y]
    }

    /// How much the operator sees of it.
    #[must_use]
    pub fn seen(&self) -> Seen {
        // A click on the drum or the map takes the keys to that window for a moment: it is the same one for the operator.
        let over = self.over.as_ref().is_some_and(|over| over.focused);
        match (self.covered, self.focused || over) {
            (true, _) => Seen::Not,
            (false, true) => Seen::InFront,
            (false, false) => Seen::Behind,
        }
    }

    /// Tells the desk whether the window fills the screen, and the window which Option key types symbols and where the
    /// cursor is, for the window of an input method.
    pub fn tell(&mut self, desk: &mut Desk) {
        let fills = self.window.fullscreen().is_some();
        desk.fills_screen(fills);
        if let Some(native) = &mut self.native {
            native.set_buttons(if fills {
                Buttons::Shown
            } else {
                Buttons::Hidden
            });
        }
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

    /// Other keys are held, or let go.
    pub fn mods_changed(&mut self, held: &Modifiers, desk: &mut Desk) {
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
        if !(state.super_key() && state.alt_key()) {
            desk.let_go(Instant::now());
        }
        if !state.super_key() {
            desk.let_go_of_cmd();
        }
    }

    /// Puts the window over the screen where its desk wants it, or lets it go.
    pub fn stand_over(
        &mut self,
        wanted: Option<[f32; 4]>,
        (title, desk): (&str, &mut Desk),
        events: &ActiveEventLoop,
    ) {
        if self.over.is_none() && wanted.is_some() {
            self.over = Overlay::open(title, desk, events);
        }
        if let Some(over) = &mut self.over {
            over.stand(wanted, desk);
        }
    }

    /// Does what its desk orders and only this window concerns.
    pub fn carry_out(&mut self, order: Order, events: &ActiveEventLoop) {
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
            Order::Grab(pull, least) => {
                self.hand = Hand::take(window, (pull, least), &self.pointer);
            }
            Order::Away => events.hide_application(),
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
            | Order::Frame(_)
            | Order::Over(_)
            | Order::Exit
            | Order::NewWindow
            | Order::NextWindow
            | Order::PutAway
            | Order::Fetch(_)
            | Order::Beside(_)
            | Order::Show(_)
            | Order::Through(_)
            | Order::Quit
            | Order::CloseAll(_)
            | Order::CloseAndStay(_)
            | Order::HideAll
            | Order::ForOne(..)
            | Order::Wireless(_) => {}
        }
    }
}
