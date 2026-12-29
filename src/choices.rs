//! What the operator can choose from: every list of names a parameter takes.

use crate::shape::OneOf;
use crate::theme::Palette;

/// How much the picture is dressed up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effects {
    /// Letters and nothing else.
    Clean,
    /// Letters that glow.
    Glow,
    /// Glow, scanlines, dark edges and curved glass.
    Full,
}

/// Who lives at the prompt. One kind is left: the octopus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Many red eyes, many arms.
    Squid,
}

/// Whose prompt is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    /// The monster's, where the prompt is the Mac's default.
    Monster,
    /// The operator's own, whatever it is.
    Mine,
}

/// What stands after the monster at its prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// Three letters of the rain that keep changing.
    Code,
    /// The arrows the shell writes.
    Arrows,
}

/// Which Option keys act as Alt instead of typing symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionAsAlt {
    /// Neither.
    None,
    /// The left one.
    Left,
    /// The right one.
    Right,
    /// Both.
    Both,
}

impl OneOf for Effects {
    const ALL: &'static [(&'static str, Self)] = &[
        ("clean", Self::Clean),
        ("glow", Self::Glow),
        ("full", Self::Full),
    ];
}

impl OneOf for Kind {
    const ALL: &'static [(&'static str, Self)] = &[("squid", Self::Squid)];
}

impl OneOf for Prompt {
    const ALL: &'static [(&'static str, Self)] =
        &[("monster", Self::Monster), ("mine", Self::Mine)];
}

impl OneOf for Sign {
    const ALL: &'static [(&'static str, Self)] = &[("code", Self::Code), ("arrows", Self::Arrows)];
}

impl OneOf for OptionAsAlt {
    const ALL: &'static [(&'static str, Self)] = &[
        ("none", Self::None),
        ("left", Self::Left),
        ("right", Self::Right),
        ("both", Self::Both),
    ];
}

impl OneOf for Palette {
    /// `matrix` is what `draken` was called before: a file that names it is read as before.
    const ALL: &'static [(&'static str, Self)] = &[
        ("draken", Self::Draken),
        ("solarized_dark", Self::SolarizedDark),
        ("solarized_light", Self::SolarizedLight),
        ("dracula", Self::Dracula),
        ("nord", Self::Nord),
        ("gruvbox_dark", Self::GruvboxDark),
        ("one_dark", Self::OneDark),
        ("tokyo_night", Self::TokyoNight),
        ("monokai", Self::Monokai),
        ("matrix", Self::Draken),
    ];
}

/// Which theme a new window has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewLook {
    /// The one Draken starts with.
    Start,
    /// The next colour of the stack's list.
    Next,
}

impl OneOf for NewLook {
    const ALL: &'static [(&'static str, Self)] = &[("start", Self::Start), ("next", Self::Next)];
}

/// What Draken shows when it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// The drum, with Draken itself on its front and no terminal yet.
    Drum,
    /// A terminal, at once.
    Terminal,
}

impl OneOf for Start {
    const ALL: &'static [(&'static str, Self)] =
        &[("drum", Self::Drum), ("terminal", Self::Terminal)];
}

/// Where a parameter stands in the settings panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    /// Colours, rain and fire.
    Look,
    /// How see-through everything is.
    Glass,
    /// The letters.
    Text,
    /// The monster at the prompt.
    Monster,
    /// What moves, and how fast.
    Motion,
    /// What is kept of the text.
    Saving,
    /// The programs, the keys and the mouse.
    Shell,
    /// The phone.
    Phone,
    /// How much of everything there may be.
    Limits,
}

impl OneOf for Tab {
    const ALL: &'static [(&'static str, Self)] = &[
        ("Look", Self::Look),
        ("Glass", Self::Glass),
        ("Text", Self::Text),
        ("Monster", Self::Monster),
        ("Motion", Self::Motion),
        ("Saving", Self::Saving),
        ("Shell", Self::Shell),
        ("Phone", Self::Phone),
        ("Limits", Self::Limits),
    ];
}
