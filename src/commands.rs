//! Draken's own keys: what a press with Command does.

use crate::keys::{Key, Mods, Press};
use crate::parts::Side;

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
    /// Dissolve to the next terminal; in one with splits select what is below.
    Dissolve,
    /// A new split on this side of the terminal.
    Split(Side),
    /// Select what comes on this side.
    Select(Side),
    /// Take the selected split out of sight; it runs on.
    MakeVirtual,
    /// The preview: of all terminals, or in a split of the virtual ones of its side.
    Preview,
    /// The preview of all terminals.
    PreviewTerminals,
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
    /// The next monster for this terminal.
    NextMonster,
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
    /// Hide Draken, as every Mac app does.
    Hide,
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
            (true, false) => arrow(&press.key).map(Command::Split),
            (false, true) => with_option_named(&press.key),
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

fn with_option_named(key: &Key) -> Option<Command> {
    let side = arrow(key)?;
    Some(if side == Side::Down {
        Command::Dissolve
    } else {
        Command::Select(side)
    })
}

/// The side an arrow key points to.
fn arrow(key: &Key) -> Option<Side> {
    [
        (Key::Left, Side::Left),
        (Key::Right, Side::Right),
        (Key::Up, Side::Up),
        (Key::Down, Side::Down),
    ]
    .into_iter()
    .find_map(|(own, side)| (own == *key).then_some(side))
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
        'j' => Command::PreviewTerminals,
        '=' | '+' => Command::Larger,
        _ => return None,
    })
}

fn plain(char: char) -> Option<Command> {
    Some(match char.to_ascii_lowercase() {
        'g' => Command::FlipBackground,
        ']' => Command::BackgroundClearer,
        '[' => Command::BackgroundDarker,
        'd' => Command::Split(Side::Right),
        't' => Command::NewTerminal,
        'b' => Command::MakeVirtual,
        'j' => Command::Preview,
        digit @ '1'..='9' => Command::Bring(u8::try_from(digit).ok()? - b'0'),
        '=' | '+' => Command::Larger,
        '-' => Command::Smaller,
        '0' => Command::ResetLook,
        'l' => Command::NextLetterColour,
        'e' => Command::NextEffects,
        'r' => Command::FlipRain,
        'm' => Command::NextMonster,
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
            ('d', Command::Split(Side::Right), None),
            ('b', Command::MakeVirtual, None),
            ('j', Command::Preview, Some(Command::PreviewTerminals)),
            ('s', Command::Save, None),
            ('1', Command::Bring(1), None),
            ('9', Command::Bring(9), None),
            ('=', Command::Larger, Some(Command::Larger)),
            ('-', Command::Smaller, None),
            ('0', Command::ResetLook, None),
            ('e', Command::NextEffects, None),
            ('r', Command::FlipRain, None),
            ('m', Command::NextMonster, None),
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
        assert_eq!(of(Key::Return, Mods::NONE), Some(Command::FullScreen));
        assert_eq!(of(Key::Return, Mods::SHIFT), Some(Command::Fill));
        for (key, command) in [
            (Key::Down, Command::Dissolve),
            (Key::Left, Command::Select(Side::Left)),
            (Key::Right, Command::Select(Side::Right)),
            (Key::Up, Command::Select(Side::Up)),
            (Key::Char(']'), Command::LettersStronger),
            (Key::Char('['), Command::LettersFainter),
        ] {
            assert_eq!(of(key.clone(), Mods::OPTION), Some(command), "{key:?}");
            assert_eq!(of(key, Mods::OPTION.with(Mods::SHIFT)), None);
        }
        for (key, side) in [
            (Key::Left, Side::Left),
            (Key::Right, Side::Right),
            (Key::Up, Side::Up),
            (Key::Down, Side::Down),
        ] {
            assert_eq!(of(key.clone(), Mods::SHIFT), Some(Command::Split(side)));
            assert_eq!(of(key, Mods::NONE), None, "alone it is no command");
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
