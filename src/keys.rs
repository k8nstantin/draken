//! What a key press becomes: the bytes a program in the terminal expects.

/// The keys held down with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods(u8);

impl Mods {
    /// None.
    pub const NONE: Self = Self(0);
    /// Shift.
    pub const SHIFT: Self = Self(1);
    /// An Option key that acts as Alt.
    pub const ALT: Self = Self(2);
    /// Control.
    pub const CTRL: Self = Self(4);
    /// Command: Draken's own, never sent to a program.
    pub const CMD: Self = Self(8);
    /// Any Option key, whether it acts as Alt or not.
    pub const OPTION: Self = Self(16);

    /// Both together.
    #[must_use]
    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// This, and the other one too when it is held.
    #[must_use]
    pub const fn with_if(self, other: Self, held: bool) -> Self {
        if held { self.with(other) } else { self }
    }

    /// This without the other.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether the other is held.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// The number xterm writes for shift, alt and control; 1 is none of them.
    const fn xterm(self) -> u8 {
        1 + (self.0 & 7)
    }
}

/// A key, by what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// A key that types: the character on it without any other key held.
    Char(char),
    /// Return.
    Return,
    /// Tab.
    Tab,
    /// The key above Return.
    Backspace,
    /// Escape.
    Escape,
    /// Arrow up.
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// To the start.
    Home,
    /// To the end.
    End,
    /// A page up.
    PageUp,
    /// A page down.
    PageDown,
    /// Insert.
    Insert,
    /// Delete forward.
    Delete,
    /// F1 and on.
    Function(u8),
}

/// One key press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    /// The key.
    pub key: Key,
    /// What the keyboard layout types with it.
    pub typed: String,
    /// What is held down with it.
    pub mods: Mods,
}

/// What the program in the terminal asked of the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModes {
    /// Arrow keys are sent the way full-screen programs want them.
    pub application_cursor: bool,
    /// Return sends a new line too.
    pub newline: bool,
}

/// The bytes of a press; nothing for a press with Command, which is Draken's own.
#[must_use]
pub fn bytes(press: &Press, modes: KeyModes, shift_return: &str) -> Vec<u8> {
    if press.mods.has(Mods::CMD) {
        return Vec::new();
    }
    let alt = press.mods.has(Mods::ALT);
    match press.key {
        Key::Char(char) => character(char, press),
        Key::Return if press.mods == Mods::SHIFT => shift_return.as_bytes().to_vec(),
        Key::Return if modes.newline => after_escape(alt, b"\r\n"),
        Key::Return => after_escape(alt, b"\r"),
        Key::Tab if press.mods.has(Mods::SHIFT) => b"\x1b[Z".to_vec(),
        Key::Tab => after_escape(alt, b"\t"),
        Key::Backspace if press.mods.has(Mods::CTRL) => after_escape(alt, b"\x08"),
        Key::Backspace => after_escape(alt, b"\x7f"),
        Key::Escape => after_escape(alt, b"\x1b"),
        Key::Left if plain_alt(press.mods) => b"\x1bb".to_vec(),
        Key::Right if plain_alt(press.mods) => b"\x1bf".to_vec(),
        Key::Up => arrow('A', press.mods, modes),
        Key::Down => arrow('B', press.mods, modes),
        Key::Right => arrow('C', press.mods, modes),
        Key::Left => arrow('D', press.mods, modes),
        Key::Home => arrow('H', press.mods, modes),
        Key::End => arrow('F', press.mods, modes),
        Key::Insert => numbered(2, press.mods),
        Key::Delete => numbered(3, press.mods),
        Key::PageUp => numbered(5, press.mods),
        Key::PageDown => numbered(6, press.mods),
        Key::Function(number) => function(number, press.mods),
    }
}

/// Alt alone, with nothing but the Option key it comes from.
fn plain_alt(mods: Mods) -> bool {
    mods.has(Mods::ALT) && mods.xterm() == 1 + Mods::ALT.0
}

fn after_escape(alt: bool, bytes: &[u8]) -> Vec<u8> {
    let mut all = Vec::with_capacity(bytes.len() + 1);
    if alt {
        all.push(0x1b);
    }
    all.extend_from_slice(bytes);
    all
}

fn character(char: char, press: &Press) -> Vec<u8> {
    let alt = press.mods.has(Mods::ALT);
    if press.mods.has(Mods::CTRL)
        && let Some(code) = control(char)
    {
        return after_escape(alt, &[code]);
    }
    after_escape(alt && !press.typed.is_empty(), press.typed.as_bytes())
}

/// The code of Control with a key, as terminals have always sent it.
fn control(char: char) -> Option<u8> {
    let code = match char.to_ascii_lowercase() {
        letter @ 'a'..='z' => u8::try_from(letter).ok()? - b'a' + 1,
        ' ' | '@' | '2' => 0,
        '[' | '3' => 27,
        '\\' | '4' => 28,
        ']' | '5' => 29,
        '^' | '6' => 30,
        '_' | '-' | '/' | '7' => 31,
        '?' | '8' => 127,
        _ => return None,
    };
    Some(code)
}

fn arrow(letter: char, mods: Mods, modes: KeyModes) -> Vec<u8> {
    let start = if modes.application_cursor {
        "\x1bO"
    } else {
        "\x1b["
    };
    lettered(start, mods, letter)
}

/// A key that is a letter after this start; one that is held with others always has the long form.
fn lettered(start: &str, mods: Mods, letter: char) -> Vec<u8> {
    match mods.xterm() {
        1 => format!("{start}{letter}"),
        held => format!("\x1b[1;{held}{letter}"),
    }
    .into_bytes()
}

fn numbered(number: u8, mods: Mods) -> Vec<u8> {
    match mods.xterm() {
        1 => format!("\x1b[{number}~"),
        held => format!("\x1b[{number};{held}~"),
    }
    .into_bytes()
}

fn function(number: u8, mods: Mods) -> Vec<u8> {
    let code = match number {
        1..=4 => return lettered("\x1bO", mods, char::from(b'P' + number - 1)),
        5 => 15,
        6..=10 => 11 + number,
        11..=14 => 12 + number,
        15..=16 => 13 + number,
        17..=20 => 14 + number,
        _ => return Vec::new(),
    };
    numbered(code, mods)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(key: Key, typed: &str, mods: Mods) -> String {
        let press = Press {
            key,
            typed: typed.to_owned(),
            mods,
        };
        String::from_utf8(bytes(&press, KeyModes::default(), "\x1b\r")).unwrap()
    }

    #[test]
    fn what_is_typed_is_what_is_sent() {
        assert_eq!(sent(Key::Char('a'), "a", Mods::NONE), "a");
        assert_eq!(sent(Key::Char('a'), "A", Mods::SHIFT), "A");
        assert_eq!(sent(Key::Char('e'), "€", Mods::OPTION), "€");
        assert_eq!(sent(Key::Char('ü'), "ü", Mods::NONE), "ü");
    }

    #[test]
    fn control_sends_the_control_codes() {
        for (char, code) in [
            ('c', 3),
            ('Z', 26),
            (' ', 0),
            ('[', 27),
            ('\\', 28),
            (']', 29),
            ('6', 30),
            ('/', 31),
            ('?', 127),
        ] {
            assert_eq!(
                sent(Key::Char(char), "x", Mods::CTRL).as_bytes(),
                [code],
                "{char}"
            );
        }
        assert_eq!(sent(Key::Char('ä'), "ä", Mods::CTRL), "ä");
        assert_eq!(
            sent(Key::Char('c'), "c", Mods::CTRL.with(Mods::ALT)),
            "\x1b\x03"
        );
    }

    #[test]
    fn alt_puts_an_escape_in_front() {
        assert_eq!(sent(Key::Char('b'), "b", Mods::ALT), "\x1bb");
        assert_eq!(sent(Key::Backspace, "", Mods::ALT), "\x1b\x7f");
        assert_eq!(sent(Key::Left, "", Mods::ALT.with(Mods::OPTION)), "\x1bb");
        assert_eq!(sent(Key::Right, "", Mods::ALT), "\x1bf");
        assert_eq!(
            sent(Key::Left, "", Mods::ALT.with(Mods::SHIFT)),
            "\x1b[1;4D"
        );
    }

    #[test]
    fn the_keys_that_type_nothing() {
        for (key, plain, with_shift) in [
            (Key::Return, "\r", "\x1b\r"),
            (Key::Tab, "\t", "\x1b[Z"),
            (Key::Backspace, "\x7f", "\x7f"),
            (Key::Escape, "\x1b", "\x1b"),
            (Key::Up, "\x1b[A", "\x1b[1;2A"),
            (Key::Down, "\x1b[B", "\x1b[1;2B"),
            (Key::Right, "\x1b[C", "\x1b[1;2C"),
            (Key::Left, "\x1b[D", "\x1b[1;2D"),
            (Key::Home, "\x1b[H", "\x1b[1;2H"),
            (Key::End, "\x1b[F", "\x1b[1;2F"),
            (Key::Insert, "\x1b[2~", "\x1b[2;2~"),
            (Key::Delete, "\x1b[3~", "\x1b[3;2~"),
            (Key::PageUp, "\x1b[5~", "\x1b[5;2~"),
            (Key::PageDown, "\x1b[6~", "\x1b[6;2~"),
            (Key::Function(1), "\x1bOP", "\x1b[1;2P"),
            (Key::Function(4), "\x1bOS", "\x1b[1;2S"),
            (Key::Function(5), "\x1b[15~", "\x1b[15;2~"),
            (Key::Function(6), "\x1b[17~", "\x1b[17;2~"),
            (Key::Function(10), "\x1b[21~", "\x1b[21;2~"),
            (Key::Function(12), "\x1b[24~", "\x1b[24;2~"),
            (Key::Function(14), "\x1b[26~", "\x1b[26;2~"),
            (Key::Function(16), "\x1b[29~", "\x1b[29;2~"),
            (Key::Function(20), "\x1b[34~", "\x1b[34;2~"),
            (Key::Function(21), "", ""),
        ] {
            assert_eq!(sent(key.clone(), "", Mods::NONE), plain, "{key:?}");
            assert_eq!(
                sent(key.clone(), "", Mods::SHIFT),
                with_shift,
                "shift {key:?}"
            );
        }
    }

    #[test]
    fn a_program_can_ask_for_other_arrows_and_newlines() {
        let press = |key| Press {
            key,
            typed: String::new(),
            mods: Mods::NONE,
        };
        let modes = KeyModes {
            application_cursor: true,
            newline: true,
        };
        assert_eq!(bytes(&press(Key::Up), modes, ""), b"\x1bOA");
        assert_eq!(bytes(&press(Key::Return), modes, ""), b"\r\n");
    }

    #[test]
    fn command_never_reaches_a_program() {
        for key in [
            Key::Char('c'),
            Key::Return,
            Key::Up,
            Key::Function(3),
            Key::Tab,
        ] {
            assert_eq!(sent(key, "c", Mods::CMD), "");
        }
    }
}
