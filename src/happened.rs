//! What the Mac tells of a window: each event is told to its desk.

use std::time::Instant;

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::window::Window;

use crate::desk::Desk;
use crate::hand::mouse_in;
use crate::input::{button, press};
use crate::keys::Mods;
use crate::shown::Shown;

/// Tells a desk what happened in its window over the screen: the keys and the wheel mean the same there.
pub fn happened_over(shown: &mut Shown, desk: &mut Desk, event: WindowEvent, now: Instant) {
    let Some(over) = &mut shown.over else { return };
    if let WindowEvent::Focused(focused) = event {
        over.focused = focused;
    } else if matches!(
        event,
        WindowEvent::Occluded(false) | WindowEvent::RedrawRequested
    ) {
        desk.over_spoiled();
    } else if let WindowEvent::CursorMoved { position, .. } = event {
        over.at = [position.x, position.y].map(crate::units::narrow);
        desk.over_moved(over.at, now);
    } else if let WindowEvent::MouseInput { state, button, .. } = event {
        match (state, crate::input::button(button)) {
            (ElementState::Pressed, Some(button)) => {
                desk.over_pressed(over.at, button, now);
                shown.window.focus_window();
            }
            (ElementState::Released, Some(button)) => desk.over_released(button, now),
            (ElementState::Pressed | ElementState::Released, None) => {}
        }
    } else if matches!(
        event,
        WindowEvent::ModifiersChanged(_) | WindowEvent::KeyboardInput { .. }
    ) || (matches!(event, WindowEvent::MouseWheel { .. }) && desk.drum().is_some())
    {
        happened(shown, desk, event, now);
    }
}

/// Tells a desk what happened in its window.
pub fn happened(shown: &mut Shown, desk: &mut Desk, event: WindowEvent, now: Instant) {
    match event {
        // The size it has by now: when it changed twice the news of the first change is old.
        WindowEvent::Resized(_) => {
            if let Some(native) = &shown.native {
                native.scaled(shown.window.scale_factor());
            }
            desk.resized(pixels(shown.window.inner_size()), scale(&shown.window), now);
        }
        WindowEvent::RedrawRequested => desk.spoiled(),
        WindowEvent::CloseRequested => desk.close_front(now),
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
                hand.follow(&shown.window, shown.native.as_ref(), &shown.pointer);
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

fn wheel(desk: &mut Desk, mods: Mods, delta: MouseScrollDelta, phase: TouchPhase) {
    let now = Instant::now();
    let pixels = match delta {
        MouseScrollDelta::LineDelta(_, lines) => lines * desk.wheel_line(mods),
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

/// A size in pixels.
#[must_use]
pub fn pixels(size: PhysicalSize<u32>) -> [f32; 2] {
    [size.width, size.height].map(|side| crate::units::measure(side as usize))
}

/// How many pixels a point has in a window.
#[must_use]
pub fn scale(window: &Window) -> f32 {
    crate::units::narrow(window.scale_factor())
}
