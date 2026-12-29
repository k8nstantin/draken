//! Draken's own keys: what a press with Command does.

use crate::cluster::Toward;
use crate::keys::{Key, Mods, Press};

/// Something the operator orders with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// The background solid, or the last see-through value.
    FlipBackground,
    /// The background one step clearer.
    BackgroundClearer,
    /// The background one step darker.
    BackgroundDarker,
    /// The letters full, or the last fainter value.
    FlipLetters,
    /// The letters one step stronger.
    LettersStronger,
    /// The letters one step fainter.
    LettersFainter,
    /// The glow one step stronger.
    GlowStronger,
    /// The glow one step weaker.
    GlowWeaker,
    /// A split next to the selected one, in this direction.
    Split(Toward),
    /// A virtual split at the place of the selected one, which runs on behind it.
    NewVirtual,
    /// Select the next one in this direction.
    Select(Toward),
    /// Turn through the ones at the place of the selected split.
    TurnPlace,
    /// Turn through the terminals of the window.
    TurnTerminals,
    /// Call for the drum of Draken: its front and every terminal of the list.
    CallDrum,
    /// Let the selected split fill the window, or put it back.
    Fill,
    /// A new terminal in front.
    NewTerminal,
    /// The terminal with this number to the front.
    Bring(u8),
    /// Larger letters.
    Larger,
    /// Smaller letters.
    Smaller,
    /// The look of the settings file again.
    ResetLook,
    /// The next font.
    NextFont,
    /// The next letter colour.
    NextLetterColour,
    /// The next background colour.
    NextBackgroundColour,
    /// The next level of effects.
    NextEffects,
    /// Rain on or off.
    FlipRain,
    /// The click through the glass on or off.
    FlipClickThrough,
    /// Copy what is selected.
    Copy,
    /// Paste.
    Paste,
    /// Forget what scrolled away.
    ClearScrollback,
    /// Save the text of this terminal.
    Save,
    /// Close this terminal.
    Close,
    /// End Draken.
    Quit,
    /// Make what is selected virtual: a split alone, a terminal with all its splits. It runs on, out of sight.
    MakeVirtual,
    /// Hide Draken, as every Mac app does.
    Hide,
    /// Make every terminal of every window virtual: all run on, out of sight, and Draken stays with its drum. It has
    /// no key.
    MakeVirtualAll,
    /// Close every terminal of every window, and leave Draken open with its drum. It has no key.
    CloseAll,
    /// The drum turns to the card of the phone; with no phone paired it shows a code for one. It has no key.
    GoWireless,
    /// Listen for the phone that is paired. It has no key.
    WirelessOn,
    /// Listen for no phone. It has no key.
    WirelessOff,
    /// Forget the phone. It has no key.
    RemovePhone,
    /// A new window.
    NewWindow,
    /// The next window of Draken to the front.
    NextWindow,
    /// Open the settings panel, or close it.
    Settings,
    /// Open the settings file.
    OpenSettings,
    /// Full screen, or back.
    FullScreen,
}

/// The command of a press, if it is one.
#[must_use]
pub fn command(press: &Press) -> Option<Command> {
    if !press.mods.has(Mods::CMD) || press.mods.has(Mods::CTRL) {
        return None;
    }
    let shift = press.mods.has(Mods::SHIFT);
    let option = press.mods.has(Mods::OPTION);
    let Key::Char(char) = press.key else {
        return match (shift, option) {
            (false, false) => (press.key == Key::Return).then_some(Command::FullScreen),
            (true, false) if press.key == Key::Return => Some(Command::Fill),
            (true, false) => toward(&press.key).map(Command::Split),
            (false, true) => toward(&press.key).map(Command::Select),
            (true, true) => None,
        };
    };
    match (shift, option) {
        (false, false) => plain(char),
        (true, false) => with_shift(char),
        (false, true) => with_option(char),
        (true, true) => None,
    }
}

/// The direction of an arrow.
fn toward(key: &Key) -> Option<Toward> {
    [
        (Key::Up, Toward::Up),
        (Key::Down, Toward::Down),
        (Key::Left, Toward::Left),
        (Key::Right, Toward::Right),
    ]
    .into_iter()
    .find_map(|(own, toward)| (own == *key).then_some(toward))
}

fn with_option(char: char) -> Option<Command> {
    Some(match char {
        ']' => Command::LettersStronger,
        '[' => Command::LettersFainter,
        _ => return None,
    })
}

fn with_shift(char: char) -> Option<Command> {
    Some(match char.to_ascii_lowercase() {
        'g' => Command::FlipLetters,
        ']' | '}' => Command::GlowStronger,
        '[' | '{' => Command::GlowWeaker,
        'f' => Command::NextFont,
        'l' => Command::NextBackgroundColour,
        'j' => Command::TurnTerminals,
        'd' => Command::CallDrum,
        'm' => Command::MakeVirtual,
        '=' | '+' => Command::Larger,
        _ => return None,
    })
}

fn plain(char: char) -> Option<Command> {
    Some(match char.to_ascii_lowercase() {
        'g' => Command::FlipBackground,
        ']' => Command::BackgroundClearer,
        '[' => Command::BackgroundDarker,
        'd' => Command::Split(Toward::Right),
        'b' => Command::NewVirtual,
        'j' => Command::TurnPlace,
        't' => Command::NewTerminal,
        digit @ '1'..='9' => Command::Bring(u8::try_from(digit).ok()? - b'0'),
        '=' | '+' => Command::Larger,
        '-' => Command::Smaller,
        '0' => Command::ResetLook,
        'l' => Command::NextLetterColour,
        'e' => Command::NextEffects,
        'r' => Command::FlipRain,
        'c' => Command::Copy,
        'v' => Command::Paste,
        'k' => Command::ClearScrollback,
        's' => Command::Save,
        'w' => Command::Close,
        'q' => Command::Quit,
        'h' => Command::Hide,
        ',' => Command::Settings,
        'n' => Command::NewWindow,
        '`' => Command::NextWindow,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(key: Key, mods: Mods) -> Option<Command> {
        command(&Press {
            key,
            typed: String::new(),
            mods: mods.with(Mods::CMD),
        })
    }

    #[test]
    fn every_key_of_the_table_of_keys() {
        for (char, plain, shifted) in [
            ('g', Command::FlipBackground, Some(Command::FlipLetters)),
            (']', Command::BackgroundClearer, Some(Command::GlowStronger)),
            ('[', Command::BackgroundDarker, Some(Command::GlowWeaker)),
            (
                'l',
                Command::NextLetterColour,
                Some(Command::NextBackgroundColour),
            ),
            ('t', Command::NewTerminal, None),
            ('d', Command::Split(Toward::Right), Some(Command::CallDrum)),
            ('b', Command::NewVirtual, None),
            ('j', Command::TurnPlace, Some(Command::TurnTerminals)),
            ('s', Command::Save, None),
            ('1', Command::Bring(1), None),
            ('9', Command::Bring(9), None),
            ('=', Command::Larger, Some(Command::Larger)),
            ('-', Command::Smaller, None),
            ('0', Command::ResetLook, None),
            ('e', Command::NextEffects, None),
            ('r', Command::FlipRain, None),
            ('c', Command::Copy, None),
            ('v', Command::Paste, None),
            ('k', Command::ClearScrollback, None),
            ('w', Command::Close, None),
            ('q', Command::Quit, None),
            ('h', Command::Hide, None),
            (',', Command::Settings, None),
            ('n', Command::NewWindow, None),
            ('`', Command::NextWindow, None),
        ] {
            assert_eq!(of(Key::Char(char), Mods::NONE), Some(plain), "{char}");
            assert_eq!(of(Key::Char(char), Mods::SHIFT), shifted, "shift {char}");
        }
        assert_eq!(of(Key::Char('f'), Mods::SHIFT), Some(Command::NextFont));
        // Cmd M is no key of Draken any more; with Shift it hides the terminal as before.
        assert_eq!(of(Key::Char('m'), Mods::NONE), None);
        assert_eq!(of(Key::Char('m'), Mods::SHIFT), Some(Command::MakeVirtual));
        assert_eq!(of(Key::Return, Mods::NONE), Some(Command::FullScreen));
        assert_eq!(of(Key::Return, Mods::SHIFT), Some(Command::Fill));
        for (key, command) in [
            (Key::Up, Command::Select(Toward::Up)),
            (Key::Down, Command::Select(Toward::Down)),
            (Key::Left, Command::Select(Toward::Left)),
            (Key::Right, Command::Select(Toward::Right)),
            (Key::Char(']'), Command::LettersStronger),
            (Key::Char('['), Command::LettersFainter),
        ] {
            assert_eq!(of(key.clone(), Mods::OPTION), Some(command), "{key:?}");
            assert_eq!(of(key, Mods::OPTION.with(Mods::SHIFT)), None);
        }
    }

    #[test]
    fn shift_and_an_arrow_split_in_its_direction() {
        for (key, toward) in [
            (Key::Up, Toward::Up),
            (Key::Down, Toward::Down),
            (Key::Left, Toward::Left),
            (Key::Right, Toward::Right),
        ] {
            assert_eq!(of(key.clone(), Mods::SHIFT), Some(Command::Split(toward)));
            assert_eq!(of(key, Mods::NONE), None);
        }
    }

    #[test]
    fn other_presses_are_no_command() {
        assert_eq!(of(Key::Char('9'), Mods::SHIFT), None);
        assert_eq!(of(Key::Return, Mods::OPTION), None);
        assert_eq!(of(Key::Down, Mods::NONE), None);
        assert_eq!(of(Key::Char('g'), Mods::CTRL), None);
        assert_eq!(
            command(&Press {
                key: Key::Char('g'),
                typed: "g".to_owned(),
                mods: Mods::NONE
            }),
            None
        );
    }
}
