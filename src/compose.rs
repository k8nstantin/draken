//! Puts a frame together: the terminals from the back to the front, and what lies above them.

mod above;
mod borders;
mod monsters;
mod roll;
mod sheets;
mod strip;
mod terminal;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::cells::letter_quad;
use crate::config::{Config, Effects, Kind};
use crate::curve::BULGE;
use crate::decode::{Decode, katakana};
use crate::frame::{Finish, Frame, Layer, Paint, Quad};
use crate::grab::Near;
use crate::layout::{Crowd, Divide, Layout, Room};
use crate::look::Print;
use crate::mood::Mood;
use crate::rain::{Clock, letters};
use crate::screen::{Edition, Screen};
use crate::sheet::Sheet;
use crate::stack::{Number, Place};
use crate::stock::{Laid, Stock};
use crate::store::{Cut, Face, Full, LetterKey, Pen, Store, Text};
use crate::theme::Colour;
use crate::units::{floor, measure, whole};
pub use roll::{HEAD, Pictured, Shape, Shot};

/// One terminal as it is at this moment.
#[derive(Clone, Copy)]
pub struct View<'a> {
    /// Its number.
    pub number: Number,
    /// Where it is, and its cells in there.
    pub room: Room,
    /// Its letters.
    pub print: Print,
    /// What it shows.
    pub screen: &'a Screen,
    /// Which screen that is; `None` lays it out for this frame only.
    pub edition: Option<Edition>,
    /// Its letters that have not settled; `None` shows them all settled.
    pub decode: Option<&'a Decode>,
    /// The colour of its letters.
    pub letters: Colour,
    /// The colour of its background.
    pub background: Colour,
    /// How solid its letters are.
    pub letters_level: f32,
    /// How solid its background is.
    pub background_level: f32,
    /// Its monster.
    pub kind: Kind,
    /// How that feels.
    pub mood: Mood,
    /// How long ago the last key was pressed in it.
    pub since_key: Duration,
    /// Who its monster was before, and for how long it has been someone else.
    pub before: Option<(Kind, Duration)>,
    /// Whether an agent in it calls for the operator, who has not come to it yet.
    pub calls: bool,
}

/// The way the cursor just came.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Streak {
    /// The column and row it came from.
    pub from: (usize, usize),
    /// How far the streak has faded, from 0 to 1.
    pub faded: f32,
}

/// What stands in the strip at the top.
#[derive(Debug, Clone, Default)]
pub struct Strip {
    /// How many small monsters stand there.
    pub crowd: Crowd,
    /// The terminals of the window from left to right.
    pub terminals: Vec<Number>,
    /// The one of them that shows.
    pub shown: Option<Number>,
    /// Its splits from left to right, and whether each is in sight.
    pub splits: Vec<(Number, bool)>,
    /// What the terminal that shows is called.
    pub name: String,
    /// The terminals that call, or of which a split does.
    pub calling: Vec<Number>,
    /// The one that called first, and the words that say so.
    pub call: Option<(Number, String)>,
}

/// Everything a frame shows.
pub struct Scene<'a> {
    /// The parameters.
    pub config: &'a Config,
    /// The measures of the window.
    pub layout: Layout,
    /// This moment.
    pub now: Instant,
    /// The time since Draken started; what moves by itself follows it.
    pub time: Duration,
    /// Every terminal, by its number.
    pub views: Vec<View<'a>>,
    /// Which of them are drawn and where: from the back to the front, or the splits as they are read.
    pub places: Vec<Place>,
    /// The one that is selected.
    pub selected: Option<Number>,
    /// Whether splits are in sight.
    pub split: bool,
    /// The lines between the places.
    pub lines: Vec<Divide>,
    /// The strip at the top.
    pub strip: Strip,
    /// The number that stands at the top of some places.
    pub badges: Vec<(Number, String)>,
    /// The pictures of the open preview, from the back to the front.
    pub roll: Option<&'a [Shot<'a>]>,
    /// The letters of Draken itself.
    pub own: Print,
    /// The streak behind the cursor of the selected one.
    pub streak: Option<Streak>,
    /// The rain's own time.
    pub rain: Clock,
    /// How far the idle rain has taken over, from 0 to 1.
    pub idle: f32,
    /// How strong the jolt of a bell still is, and what makes it differ from the next.
    pub glitch: (f32, u32),
    /// Whether Draken is the app in front.
    pub in_front: bool,
    /// A line of Draken itself.
    pub notice: Option<&'a str>,
    /// The menu, the question and the panel, the topmost last.
    pub sheets: &'a [Sheet],
    /// The side or the line that is lit, because the mouse can pull it.
    pub near: Option<Near>,
}

/// Puts the frame together. What the frame held before is gone.
///
/// # Errors
/// When there is no room for the letters: empty the stock and call again.
pub fn compose(
    scene: &Scene<'_>,
    stock: &mut Stock,
    pen: &mut dyn Pen,
    frame: &mut Frame,
) -> Result<(), Full> {
    frame.quads.clear();
    frame.halos.clear();
    frame.layers.clear();
    frame.finish = finish(scene);
    let is_open = |number: &Number| scene.views.iter().any(|view| view.number == *number);
    stock.laid.retain(|number, _| is_open(number));
    let mut composer = Composer {
        scene,
        store: &mut stock.letters,
        laid: &mut stock.laid,
        old_small: std::mem::take(&mut stock.small),
        small: HashMap::new(),
        pen,
        quads: std::mem::take(&mut frame.quads),
        halos: std::mem::take(&mut frame.halos),
    };
    let done = composer.all(&mut frame.layers);
    frame.quads = composer.quads;
    frame.halos = composer.halos;
    stock.small = composer.small;
    done
}

/// How bright the letters of a terminal are that is so far behind the front.
fn nearness(depth: f32) -> f32 {
    1.0 / (1.0 + 0.72 * depth)
}

fn finish(scene: &Scene<'_>) -> Finish {
    let (glow, tube, bulge) = match scene.config.effects {
        Effects::Clean => (0.0, 0.0, 0.0),
        Effects::Glow => (0.85, 0.0, 0.0),
        Effects::Full => (1.2, 1.0, BULGE),
    };
    Finish {
        glow: glow * scene.config.glow,
        tube,
        bulge,
        glitch: scene.glitch.0,
        glitch_seed: measure(scene.glitch.1 as usize % 1_000),
        scale: scene.layout.scale,
    }
}

/// Rain over a place.
struct Shower {
    /// Left, top, width and height in pixels.
    place: [f32; 4],
    /// Its letters.
    print: Print,
    /// Their colour.
    colour: Colour,
    /// How solid they are.
    strength: f32,
    /// How much of it there is.
    amount: f32,
    /// What makes it differ from other rain.
    seed: u32,
}

struct Composer<'a> {
    scene: &'a Scene<'a>,
    store: &'a mut Store,
    laid: &'a mut HashMap<Number, Laid>,
    /// The small screens of the last frame, and those of this one: what is not drawn any more is not kept.
    old_small: HashMap<Edition, Laid>,
    small: HashMap<Edition, Laid>,
    pen: &'a mut dyn Pen,
    quads: Vec<Quad>,
    halos: Vec<Quad>,
}

impl Composer<'_> {
    fn all(&mut self, layers: &mut Vec<Layer>) -> Result<(), Full> {
        let scene = self.scene;
        for place in &scene.places {
            let Some(view) = scene.views.iter().find(|view| view.number == place.number) else {
                continue;
            };
            let from = (self.quads.len(), self.halos.len());
            self.terminal(view, *place)?;
            layers.push(self.layer(from, view, *place));
        }
        let from = self.quads.len();
        self.borders();
        self.bars();
        self.lit();
        self.above()?;
        self.roll()?;
        self.sheets()?;
        layers.push(Layer {
            quads: span(from, self.quads.len()),
            halos: 0..0,
            at: [0.0, 0.0],
            scale: 1.0,
            background: 0.0,
            letters: 1.0,
            presence: 1.0,
            cursor_floor: 0.0,
            melt: 0.0,
            cell: scene.own.cell,
        });
        Ok(())
    }

    fn layer(&self, from: (usize, usize), view: &View<'_>, place: Place) -> Layer {
        let (at, scale) = self.scene.layout.behind(place.depth);
        let near = nearness(place.depth) * place.presence;
        Layer {
            quads: span(from.0, self.quads.len()),
            halos: span(from.1, self.halos.len()),
            at,
            scale,
            background: view.background_level * place.presence,
            letters: view.letters_level * near,
            presence: near,
            cursor_floor: if self.scene.selected == Some(view.number) {
                self.scene.config.cursor_floor
            } else {
                0.0
            },
            melt: place.melt,
            cell: view.room.grid.cell,
        }
    }

    fn rain(&mut self, shower: &Shower) -> Result<(), Full> {
        let Shower {
            place: [left, top, width, height],
            print,
            colour,
            strength,
            amount,
            seed,
        } = *shower;
        let step = print.cell[1] * 0.84;
        let (columns, rows) = (floor(width / step), floor(height / step));
        for letter in letters(self.scene.rain, columns, rows, amount.min(1.0), seed) {
            let at = [
                left + measure(letter.column) * step + step * 0.25,
                top + measure(letter.row) * step,
            ];
            let ink = if letter.light > 1.0 {
                colour.toward(Colour::WHITE, 0.45)
            } else {
                colour
            };
            let alpha = (letter.light * strength).min(1.0);
            let brush = (ink, alpha, Paint::Rain);
            self.letter(katakana(letter.seed), at, print.cut, brush)?;
        }
        Ok(())
    }

    /// One letter at any place, with its left top there.
    fn letter(
        &mut self,
        char: char,
        at: [f32; 2],
        cut: Cut,
        (ink, alpha, paint): (Colour, f32, Paint),
    ) -> Result<(), Full> {
        let key = LetterKey {
            text: Text::One(char),
            face: Face::Regular,
            cells: 1,
            cut,
        };
        if char == ' ' {
            return Ok(());
        }
        if let Some(kept) = self.store.find(&key, self.pen)? {
            let mut quad = letter_quad(kept, at, ink, paint);
            quad.ink[3] = u8::try_from(whole(alpha * 255.0)).unwrap_or(u8::MAX);
            self.quads.push(quad);
        }
        Ok(())
    }

    /// A line of Draken itself.
    fn line(
        &mut self,
        text: &str,
        [x, y]: [f32; 2],
        brush: (Colour, f32, Paint),
    ) -> Result<(), Full> {
        let Print { cut, cell, .. } = self.scene.own;
        for (place, char) in text.chars().enumerate() {
            self.letter(char, [x + measure(place) * cell[0], y], cut, brush)?;
        }
        Ok(())
    }
}

fn span(from: usize, to: usize) -> std::ops::Range<u32> {
    let count = |place: usize| u32::try_from(place).unwrap_or(u32::MAX);
    count(from)..count(to)
}
