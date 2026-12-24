//! What the mouse does becomes the bytes a program in the terminal asked for.

use crate::keys::Mods;

/// A button, or a turn of the wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The left button.
    Left,
    /// The middle button.
    Middle,
    /// The right button.
    Right,
    /// The wheel, away from the operator.
    WheelUp,
    /// The wheel, toward the operator.
    WheelDown,
    /// The mouse moved with no button held.
    None,
}

/// What happened to the button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// It went down.
    Press,
    /// It came up.
    Release,
    /// The mouse moved while it was held.
    Drag,
}

/// Which mouse events a program asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Asked {
    /// None: the mouse is the operator's, to select.
    #[default]
    Nothing,
    /// Presses and releases.
    Clicks,
    /// Moves with a button held too.
    Drags,
    /// Every move.
    Moves,
}

/// How a program wants mouse events written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Writing {
    /// The old way, which ends at column and row 223.
    #[default]
    Old,
    /// The way of all programs of today.
    Sgr,
}

/// One mouse event on a cell; column and row count from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Which button.
    pub button: Button,
    /// What it did.
    pub act: Act,
    /// The column.
    pub column: usize,
    /// The row.
    pub row: usize,
    /// What was held on the keyboard.
    pub mods: Mods,
}

/// The bytes for a program that asked, or `None` when it did not ask for this.
#[must_use]
pub fn bytes(event: Event, asked: Asked, writing: Writing) -> Option<Vec<u8>> {
    let wanted = match (asked, event.act, event.button) {
        (Asked::Nothing, _, _)
        | (Asked::Clicks, Act::Drag, _)
        | (Asked::Drags, Act::Drag, Button::None) => false,
        (Asked::Clicks | Asked::Drags | Asked::Moves, _, _) => true,
    };
    if !wanted {
        return None;
    }
    let base = match event.button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
        Button::None => 3,
        Button::WheelUp => 64,
        Button::WheelDown => 65,
    };
    let held = 4 * u8::from(event.mods.has(Mods::SHIFT))
        + 8 * u8::from(event.mods.has(Mods::ALT))
        + 16 * u8::from(event.mods.has(Mods::CTRL));
    let moved = if event.act == Act::Drag { 32 } else { 0 };
    let (column, row) = (event.column + 1, event.row + 1);
    match writing {
        Writing::Sgr => {
            let end = if event.act == Act::Release { 'm' } else { 'M' };
            Some(format!("\x1b[<{};{column};{row}{end}", base + held + moved).into_bytes())
        }
        Writing::Old => {
            let code = if event.act == Act::Release {
                3 + held
            } else {
                base + held + moved
            };
            // safe-because: this writing has no way to name a place past 223, so the event is not sent.
            let place = |at: usize| u8::try_from(at + 32).ok();
            Some(vec![
                0x1b,
                b'[',
                b'M',
                code + 32,
                place(column)?,
                place(row)?,
            ])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(button: Button, act: Act) -> Event {
        Event {
            button,
            act,
            column: 4,
            row: 9,
            mods: Mods::NONE,
        }
    }

    #[test]
    fn todays_programs_get_todays_writing() {
        let of =
            |event| String::from_utf8(bytes(event, Asked::Moves, Writing::Sgr).unwrap()).unwrap();
        assert_eq!(of(event(Button::Left, Act::Press)), "\x1b[<0;5;10M");
        assert_eq!(of(event(Button::Left, Act::Release)), "\x1b[<0;5;10m");
        assert_eq!(of(event(Button::Right, Act::Drag)), "\x1b[<34;5;10M");
        assert_eq!(of(event(Button::None, Act::Drag)), "\x1b[<35;5;10M");
        assert_eq!(of(event(Button::WheelDown, Act::Press)), "\x1b[<65;5;10M");
        let held = Event {
            mods: Mods::SHIFT.with(Mods::CTRL),
            ..event(Button::Left, Act::Press)
        };
        assert_eq!(of(held), "\x1b[<20;5;10M");
    }

    #[test]
    fn the_old_writing_ends_where_it_ends() {
        let old = |event| bytes(event, Asked::Clicks, Writing::Old);
        assert_eq!(
            old(event(Button::Left, Act::Press)).unwrap(),
            [0x1b, b'[', b'M', 32, 37, 42]
        );
        assert_eq!(
            old(event(Button::Left, Act::Release)).unwrap(),
            [0x1b, b'[', b'M', 35, 37, 42]
        );
        assert_eq!(
            old(Event {
                column: 223,
                ..event(Button::Left, Act::Press)
            }),
            None
        );
        assert!(
            old(Event {
                column: 222,
                ..event(Button::Left, Act::Press)
            })
            .is_some()
        );
    }

    #[test]
    fn a_program_gets_only_what_it_asked_for() {
        let gets = |button, act, asked| bytes(event(button, act), asked, Writing::Sgr).is_some();
        assert!(!gets(Button::Left, Act::Press, Asked::Nothing));
        assert!(!gets(Button::Left, Act::Drag, Asked::Clicks));
        assert!(gets(Button::Left, Act::Drag, Asked::Drags));
        assert!(!gets(Button::None, Act::Drag, Asked::Drags));
        assert!(gets(Button::None, Act::Drag, Asked::Moves));
    }
}
