//! Pieces side by side in low strips, one under the other: what the settings panel is made of.

use crate::config::Kind;
use crate::control::Slide;
use crate::menu::Ground;
use crate::sheet::{Act, Piece, Sheet, Shows, chosen, letters_in, middle, width_of, wrapped};
use crate::theme::Colour;

/// The height of a strip with something to click, in points.
const ROW: f32 = 32.0; // constant: the look of the panel
/// The height of a button in it, in points.
const BUTTON: f32 = 24.0; // constant: the look of the panel
/// The room between two buttons, and between two parameters, in points.
const GAP: f32 = 8.0; // constant: the look of the panel
/// The width of a monster in points.
const FACE: f32 = 44.0; // constant: the look of the panel
/// The width of a slider in points, where there is room for it.
const TRACK: f32 = 220.0; // constant: the look of the panel

/// What stands on one height of the list. Its pieces are placed from its left top.
pub struct Strip {
    /// Its height in pixels.
    pub high: f32,
    /// What stands in it.
    pub pieces: Vec<Piece>,
}

/// How high strips are together.
#[must_use]
pub fn height(strips: &[Strip]) -> f32 {
    strips.iter().map(|strip| strip.high).sum()
}

/// Puts a strip at its place in the window.
pub fn place(strip: &Strip, [x, y]: [f32; 2], sheet: &mut Sheet) {
    for piece in &strip.pieces {
        let mut piece = piece.clone();
        piece.place[0] += x;
        piece.place[1] += y;
        if let Some(Act::Slide(slide)) = &mut piece.act {
            slide.track[0] += x;
        }
        sheet.pieces.push(piece);
    }
}

/// How a button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Outlined.
    Plain,
    /// Filled: it holds now.
    Chosen,
    /// Something to type in.
    Field,
}

/// Lays pieces side by side, and goes to the next strip where there is no room for one more.
pub struct Strips {
    /// What they are drawn with.
    pub ground: Ground,
    /// How wide a strip is.
    pub wide: f32,
    done: Vec<Strip>,
    /// How far the last strip is filled; `None` begins a new one.
    x: Option<f32>,
}

impl Strips {
    /// None yet, each as wide as this.
    #[must_use]
    pub const fn new(ground: Ground, wide: f32) -> Self {
        Self {
            ground,
            wide,
            done: Vec::new(),
            x: None,
        }
    }

    /// All of them.
    #[must_use]
    pub fn done(self) -> Vec<Strip> {
        self.done
    }

    /// The most letters a button has room for.
    #[must_use]
    pub fn letters(&self) -> usize {
        let Ground { scale, cell, .. } = self.ground;
        letters_in(self.wide - 2.0 * GAP * scale, cell[0])
    }

    /// What comes stands in a new strip.
    pub const fn next(&mut self) {
        self.x = None;
    }

    fn strip(&mut self, high: f32) -> &mut Vec<Piece> {
        self.done.push(Strip {
            high,
            pieces: Vec::new(),
        });
        // cannot-fail: it was pushed right above
        &mut self.done.last_mut().expect("a strip").pieces
    }

    /// Room between two parameters.
    pub fn gap(&mut self) {
        let high = GAP * self.ground.scale;
        self.strip(high);
        self.next();
    }

    /// Text, in as many strips as it needs.
    pub fn text(&mut self, text: &str, ink: Colour) {
        let [letter, high] = self.ground.cell;
        for row in wrapped(text, letters_in(self.wide, letter)) {
            let place = [0.0, 0.0, width_of(&row, letter), high];
            self.strip(high).push(Piece {
                place,
                shows: Shows::Text(row, ink),
                act: None,
            });
        }
        self.next();
    }

    /// Finds room for a box so wide; answers its place and the pieces of its strip.
    fn room(&mut self, wide: f32) -> ([f32; 4], &mut Vec<Piece>) {
        let scale = self.ground.scale;
        let wide = wide.min(self.wide);
        let x = self.x.filter(|x| x + wide <= self.wide);
        if x.is_none() {
            self.strip((ROW * scale).round());
        }
        let x = x.unwrap_or(0.0);
        self.x = Some(x + wide + GAP * scale);
        let place = [
            x,
            middle(0.0, ROW * scale, BUTTON * scale),
            wide,
            BUTTON * scale,
        ];
        // cannot-fail: a strip was there before, or was pushed right above
        (place, &mut self.done.last_mut().expect("a strip").pieces)
    }

    /// Letters to click.
    pub fn button(&mut self, text: &str, act: Act, look: Look) {
        let Ground {
            scale, cell, ink, ..
        } = self.ground;
        let long = width_of(text, cell[0]);
        let (place, pieces) = self.room(long + 2.0 * GAP * scale);
        let ground = if look == Look::Chosen { 255 } else { 0 };
        pieces.push(Piece {
            place,
            shows: Shows::Fill(chosen(ink), ground),
            act: Some(act),
        });
        let line = match look {
            Look::Field => ink.toward(Colour::BLACK, 0.6),
            Look::Plain | Look::Chosen => ink,
        };
        let letters = if look == Look::Chosen {
            Colour::WHITE
        } else {
            ink
        };
        let at = [place[0] + GAP * scale, middle(place[1], place[3], cell[1])];
        for (place, shows) in [
            (place, Shows::Frame(line)),
            (
                [at[0], at[1], long, cell[1]],
                Shows::Text(text.to_owned(), letters),
            ),
        ] {
            pieces.push(Piece {
                place,
                shows,
                act: None,
            });
        }
    }

    /// A colour, to click or to look at.
    pub fn patch(&mut self, colour: Colour, act: Option<Act>, chosen: bool) {
        let side = BUTTON * self.ground.scale;
        let dim = self.ground.ink.toward(Colour::BLACK, 0.6);
        let (place, pieces) = self.room(side);
        let line = if chosen { Colour::WHITE } else { dim };
        for (act, shows) in [(act, Shows::Patch(colour)), (None, Shows::Frame(line))] {
            pieces.push(Piece { place, shows, act });
        }
    }

    /// A monster, to click or to look at.
    pub fn face(&mut self, kind: Kind, act: Option<Act>, chosen: bool) {
        let ink = self.ground.ink;
        let (place, pieces) = self.room(FACE * self.ground.scale);
        pieces.push(Piece {
            place,
            shows: Shows::Face(kind, ink),
            act,
        });
        if chosen {
            pieces.push(Piece {
                place,
                shows: Shows::Frame(Colour::WHITE),
                act: None,
            });
        }
    }

    /// A slider with its knob at a share of the way.
    pub fn track(&mut self, share: f32, slide: impl Fn([f32; 2]) -> Slide) {
        let Ground { scale, ink, .. } = self.ground;
        let (place, pieces) = self.room(TRACK * scale);
        let [x, y, wide, high] = place;
        let knob = 6.0 * scale;
        // The middle of the knob goes from one end of the track to the other.
        let track = [x + knob / 2.0, wide - knob];
        let at = track[0] + track[1] * share;
        let line = middle(y, high, 2.0 * scale);
        let dim = ink.toward(Colour::BLACK, 0.6);
        for (place, colour) in [
            ([track[0], line, track[1], 2.0 * scale], dim),
            ([track[0], line, at - track[0], 2.0 * scale], ink),
            ([at - knob / 2.0, y + high * 0.2, knob, high * 0.6], ink),
        ] {
            pieces.push(Piece {
                place,
                shows: Shows::Fill(colour, 255),
                act: None,
            });
        }
        pieces.push(Piece {
            place,
            shows: Shows::Fill(ink, 0),
            act: Some(Act::Slide(slide(track))),
        });
    }
}
