//! One window of the Mac with what Draken keeps of it: it tells its desk what it is like, and does what that orders.

use std::sync::Arc;
use std::time::Instant;

use tracing::info;
use winit::dpi::{LogicalPosition, PhysicalPosition, PhysicalSize};
use winit::event::Modifiers;
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::ModifiersKeyState;
use winit::platform::macos::{ActiveEventLoopExtMacOS, WindowExtMacOS};
use winit::window::{Fullscreen, UserAttentionType, Window};

use crate::config::OptionAsAlt;
use crate::desk::{Desk, Order};
use crate::hand::Hand;
use crate::keys::Mods;
use crate::native::Native;
use crate::pace::Seen;
use crate::pointer::Pointer;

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
        match (self.covered, self.focused) {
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
            native.show_buttons(fills);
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
            Order::PutAway => window.set_minimized(true),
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
            | Order::Exit
            | Order::NewWindow
            | Order::NextWindow
            | Order::Through(_)
            | Order::Quit
            | Order::CloseAll(_) => {}
        }
    }
}
