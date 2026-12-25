//! What a desk wants done with its window, or with others.

use crate::arrows::Way;
use crate::grab::Pull;
use crate::stack::Number;
use crate::theme::Colour;

/// Something the window has to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    /// Open, with this size in points.
    Open([f32; 2]),
    /// Blur what is behind it, or not.
    Blur(bool),
    /// Throw a shadow, or not.
    Shadow(bool),
    /// Fill the screen, or stop doing so.
    FullScreen,
    /// Hide Draken.
    Hide,
    /// Follow the mouse until its button comes up.
    Drag,
    /// The mouse holds this part of the window: the window follows it until `LetGo`.
    Grab(Pull),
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
    /// The operator took a terminal of another window in the preview: that window comes to the front with it.
    Take {
        /// The window it is in.
        window: usize,
        /// Its number there.
        terminal: Number,
    },
    /// The operator clicked through the glass: what is behind the window there comes to the front.
    Through(Click),
    /// End Draken, as the operator ordered; something may have to be asked first.
    Quit,
    /// Every terminal of Draken closes, as the operator answered; with true their text is saved first.
    CloseAll(bool),
    /// This window is done with.
    Exit,
    /// Come to the front and take the keys.
    Front,
}

/// A click through the glass of a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    /// The place in the window, in pixels.
    pub at: [f32; 2],
    /// Whether Cmd was held: then the nearest window that lies there comes, else only a terminal whose letter shows.
    pub with_cmd: bool,
}
