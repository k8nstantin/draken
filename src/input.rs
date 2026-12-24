//! Turns the window's keys and buttons into Draken's own.

use winit::event::{KeyEvent, MouseButton};
use winit::keyboard::{Key as WinitKey, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

use crate::keys::{Key, Mods, Press};
use crate::mouse::Button;

/// The press of a key; nothing for a key that only changes others, or that waits for a second one.
#[must_use]
pub fn press(event: &KeyEvent, mods: Mods) -> Option<Press> {
    let key = match event.key_without_modifiers() {
        WinitKey::Named(name) => named(name)?,
        WinitKey::Character(text) => Key::Char(text.chars().next()?),
        WinitKey::Dead(_) | WinitKey::Unidentified(_) => return None,
    };
    if matches!(event.logical_key, WinitKey::Dead(_)) {
        return None;
    }
    let typed = event
        .text
        .as_ref()
        .map_or_else(String::new, ToString::to_string);
    Some(Press { key, typed, mods })
}

fn named(name: NamedKey) -> Option<Key> {
    const FUNCTIONS: [NamedKey; 20] = [
        NamedKey::F1,
        NamedKey::F2,
        NamedKey::F3,
        NamedKey::F4,
        NamedKey::F5,
        NamedKey::F6,
        NamedKey::F7,
        NamedKey::F8,
        NamedKey::F9,
        NamedKey::F10,
        NamedKey::F11,
        NamedKey::F12,
        NamedKey::F13,
        NamedKey::F14,
        NamedKey::F15,
        NamedKey::F16,
        NamedKey::F17,
        NamedKey::F18,
        NamedKey::F19,
        NamedKey::F20,
    ];
    let known = [
        (NamedKey::Enter, Key::Return),
        (NamedKey::Tab, Key::Tab),
        (NamedKey::Space, Key::Char(' ')),
        (NamedKey::Backspace, Key::Backspace),
        (NamedKey::Escape, Key::Escape),
        (NamedKey::ArrowUp, Key::Up),
        (NamedKey::ArrowDown, Key::Down),
        (NamedKey::ArrowLeft, Key::Left),
        (NamedKey::ArrowRight, Key::Right),
        (NamedKey::Home, Key::Home),
        (NamedKey::End, Key::End),
        (NamedKey::PageUp, Key::PageUp),
        (NamedKey::PageDown, Key::PageDown),
        (NamedKey::Insert, Key::Insert),
        (NamedKey::Delete, Key::Delete),
    ];
    let function = FUNCTIONS
        .iter()
        .position(|one| *one == name)
        .and_then(|at| u8::try_from(at + 1).ok());
    known
        .into_iter()
        .find(|(one, _)| *one == name)
        .map(|(_, key)| key)
        .or(function.map(Key::Function))
}

/// The button of the mouse, if a terminal has a use for it.
#[must_use]
pub const fn button(which: MouseButton) -> Option<Button> {
    match which {
        MouseButton::Left => Some(Button::Left),
        MouseButton::Middle => Some(Button::Middle),
        MouseButton::Right => Some(Button::Right),
        MouseButton::Back | MouseButton::Forward | MouseButton::Other(_) => None,
    }
}
