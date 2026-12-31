//! What a desk wants done with its window, or with others.

use crate::arrows::Way;
use crate::commands::Command;
use crate::grab::Pull;
use crate::phone::order::AirOrder;
use crate::stack::Number;
use crate::theme::{Colour, Palette};

/// Whether the text of what closes is saved first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFirst {
    /// It is saved, and then it closes.
    Yes,
    /// It closes, and the text goes.
    No,
}

/// Something the window has to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Open, with this size in points.
    Open([f32; 2]),
    /// Blur what is behind it, or not.
    Blur(bool),
    /// Throw a shadow, or not.
    Shadow(bool),
    /// Take this place on the screens and this size, all in points, and tell the desk with `framed` what came of it.
    Frame([f32; 4]),
    /// The clear window over the screen takes this place, in points, and tells the desk with `over_framed`; with none it
    /// goes.
    Over(Option<[f32; 4]>),
    /// Hide the terminals of this window: it closes, and another one keeps them. The last window stays, with nothing in it.
    PutAway,
    /// Everything is hidden: take Draken out of sight until the operator calls it.
    Away,
    /// Bring this main terminal from another window. When that one shows it, the two trade places.
    Fetch(Number),
    /// Show this main terminal in a window of its own.
    Beside(Number),
    /// Show this main terminal and hide no other: its window comes to the front when it is displayed, else it gets a
    /// window of its own where it stood.
    Show(Number),
    /// Fill the screen, or stop doing so.
    FullScreen,
    /// Hide Draken.
    Hide,
    /// Follow the mouse until its button comes up.
    Drag,
    /// The mouse holds this part of the window: the window follows it until `LetGo`, and gets no smaller than this in
    /// points.
    Grab(Pull, [f64; 2]),
    /// The mouse holds the window no longer.
    LetGo,
    /// The pointer shows arrows along this way, in this colour; with none it is the usual one.
    Point(Option<(Way, Colour)>),
    /// Let the Dock icon bounce once.
    Attention,
    /// Open another window.
    NewWindow,
    /// The next window comes to the front.
    NextWindow,
    /// The operator clicked through the glass: what is behind the window there comes to the front.
    Through(Click),
    /// End Draken, as the operator ordered; something may have to be asked first.
    Quit,
    /// Every terminal of Draken closes, as the operator answered.
    CloseAll(SaveFirst),
    /// Every terminal of Draken closes, as the operator answered to "Close all". Draken does not end: this window
    /// stays with nothing in it, and opens the called drum.
    CloseAndStay(SaveFirst),
    /// Every terminal of every window goes out of sight and runs on: this window keeps them all, and the called drum
    /// opens here.
    HideAll,
    /// Do a line of the menu for this main terminal, in whichever window it is.
    ForOne(Number, ForOne),
    /// What the operator wants of wireless.
    Wireless(AirOrder),
    /// This window is done with.
    Exit,
    /// Come to the front and take the keys.
    Front,
}

/// A line of the menu for one main terminal, which another window may have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ForOne {
    /// What this command does for it: copy, paste and save where it is; for a split it is displayed first, as a click
    /// on its picture displays it.
    Does(Command),
    /// Its letters get this colour.
    Letters(Colour),
    /// It is dressed in this palette, with all its splits.
    Palette(Palette),
    /// This virtual split of it is seen again and selected. It is displayed first, as for a new split.
    Brings(Number),
    /// It closes with its splits, as the operator answered where the question stood.
    Closes(SaveFirst),
}

/// A click through the glass of a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    /// The place in the window, in pixels.
    pub at: [f32; 2],
    /// Whether Cmd was held: then the nearest window that lies there comes, else only a terminal whose letter shows.
    pub with_cmd: bool,
}
