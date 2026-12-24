//! What a desk wants done with its window, or with others.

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
    /// Let the Dock icon bounce once.
    Attention,
    /// Open another window.
    NewWindow,
    /// The next window comes to the front.
    NextWindow,
    /// The operator clicked on clear glass at this place of the window, in pixels: what shows there comes to the
    /// front, if it is a terminal of another window.
    Through([f32; 2]),
    /// End Draken, as the operator ordered; something may have to be asked first.
    Quit,
    /// Every terminal of Draken closes, as the operator answered; with true their text is saved first.
    CloseAll(bool),
    /// This window is done with.
    Exit,
    /// Come to the front and take the keys.
    Front,
}
