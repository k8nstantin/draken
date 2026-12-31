//! Puts a frame together: the terminals from the back to the front, and what lies above them.

mod above;
mod borders;
mod drum;
mod front;
mod map;
mod monsters;
mod outline;
mod phone;
mod sheets;
mod signs;
mod spin;
mod strip;
mod terminal;

pub use drum::{Pictured, Shape, Shot, Side, Turned};
pub use map::{Dot, Map};

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::cells::letter_quad;
use crate::config::{Config, Effects};
use crate::curve::BULGE;
use crate::decode::{Decode, katakana};
use crate::frame::{Finish, Frame, Layer, Paint, Quad};
use crate::grab::Near;
use crate::layout::{Layout, Room};
use crate::look::Print;
use crate::mood::Mood;
use crate::rain::{Clock, letters};
use crate::screen::{Edition, Screen};
use crate::sheet::Sheet;
use crate::stack::{Number, Place};
use crate::stock::{Laid, Stock};
use crate::store::{Cut, Face, Full, LetterKey, Pen, Store, Text};
use crate::theme::{Colour, Palette};
use crate::units::{floor, measure, whole};

/// Where a terminal stands among its neighbours, and what of its bar follows from that.
#[derive(Debug, Clone, Default)]
pub struct Site {
    /// Its ground: its place, and the edge on each side where no other one stands.
    pub grounds: Vec<[f32; 4]>,
    /// The lines between it and the next one on its right and below.
    pub lines: Vec<[f32; 4]>,
    /// Which one is seen here and how many there are, such as "1 of 4".
    pub count: Option<String>,
    /// Whether the three buttons of the window stand in its bar.
    pub has_lights: bool,
    /// Whether it is a split; else it is the main one.
    pub is_split: bool,
}

/// What a bar calls a terminal: "terminal 1" or "split 2".
#[must_use]
pub fn called(is_split: bool, number: Number) -> String {
    let word = if is_split { "split" } else { "terminal" };
    format!("{word} {number}")
}

/// One terminal as it is at this moment.
#[derive(Clone)]
pub struct View<'a> {
    /// Its number.
    pub number: Number,
    /// Where it is, and its cells in there.
    pub room: Room,
    /// What stands beside it.
    pub site: Site,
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
    /// Its 16 basic colours.
    pub palette: Palette,
    /// How solid its letters are.
    pub letters_level: f32,
    /// How solid its background is.
    pub background_level: f32,
    /// How its monster feels.
    pub mood: Mood,
    /// Its name in its bar.
    pub title: &'a str,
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

/// What the bar of the selected terminal is lit for: one that calls the operator from where it is not seen.
#[derive(Debug, Clone, PartialEq)]
pub struct Calling {
    /// The colour of its letters.
    pub ink: Colour,
    /// Where it is, and how many more call.
    pub says: String,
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
    /// Every terminal that is in the picture, by its number.
    pub views: Vec<View<'a>>,
    /// Which of them are drawn and where: from the back to the front, or the splits from left to right.
    pub places: Vec<Place>,
    /// The one that is selected.
    pub selected: Option<Number>,
    /// Whether the terminal in front has splits.
    pub split: bool,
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
    /// The side of the cluster that is lit, because the mouse can pull it.
    pub near: Option<Near>,
    /// Those that call the operator from where they are not seen.
    pub calling: Option<Calling>,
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
    frame.finish = finish(scene);
    let is_open = |number: &Number| scene.views.iter().any(|view| view.number == *number);
    stock.laid.retain(|number, _| is_open(number));
    fill(scene, (stock, pen), frame, |composer, layers| {
        composer.all(layers)
    })
}

/// Lets a composer lay out the layers of an empty frame, with the memory of the frame before.
fn fill(
    scene: &Scene<'_>,
    (stock, pen): (&mut Stock, &mut dyn Pen),
    frame: &mut Frame,
    lays: impl FnOnce(&mut Composer<'_>, &mut Vec<Layer>) -> Result<(), Full>,
) -> Result<(), Full> {
    frame.quads.clear();
    frame.halos.clear();
    frame.layers.clear();
    let mut composer = Composer {
        scene,
        store: &mut stock.letters,
        laid: &mut stock.laid,
        pen,
        quads: std::mem::take(&mut frame.quads),
        halos: std::mem::take(&mut frame.halos),
    };
    let done = lays(&mut composer, &mut frame.layers);
    frame.quads = composer.quads;
    frame.halos = composer.halos;
    done
}

/// Puts together what the window over the screen shows: the drum, or the map. What the frame held before is gone.
///
/// # Errors
/// When there is no room for the letters: empty the stock and call again.
pub fn compose_over(
    scene: &Scene<'_>,
    (turned, map): (&Turned<'_>, Option<&Map>),
    stock: &mut Stock,
    pen: &mut dyn Pen,
    frame: &mut Frame,
) -> Result<(), Full> {
    frame.finish = Finish {
        scale: scene.layout.scale,
        ..Finish::default()
    };
    let shots = &turned.shots;
    let is_there = |number: &Number| {
        let mut views = shots.iter().flat_map(|shot| shot.shows.views());
        views.any(|view| view.number == *number)
    };
    stock.laid.retain(|number, _| is_there(number));
    fill(scene, (stock, pen), frame, |composer, layers| match map {
        _ if !shots.is_empty() => {
            composer.drum(turned, layers)?;
            // What lies over the drum: the menu, the question, the settings panel.
            let from = composer.quads.len();
            composer.sheets()?;
            if composer.quads.len() > from {
                layers.push(composer.flat(from));
            }
            Ok(())
        }
        Some(map) => composer.map(map, layers),
        None => Ok(()),
    })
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
        // Several places do not bulge as one.
        bulge: if scene.split { 0.0 } else { bulge },
        glitch: scene.glitch.0,
        gaps: if scene.split { 1.0 } else { 0.0 },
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
            self.dull_the_dark(from.0, view.background);
            layers.push(self.layer(from, view, *place));
        }
        let from = self.quads.len();
        self.borders();
        self.bars();
        self.lit();
        self.above()?;
        self.heads()?;
        self.sheets()?;
        layers.push(self.flat(from));
        Ok(())
    }

    /// What was drawn since then as a layer over everything.
    fn flat(&self, from: usize) -> Layer {
        Layer {
            quads: span(from, self.quads.len()),
            halos: 0..0,
            at: [0.0, 0.0],
            scale: 1.0,
            background: 0.0,
            letters: 1.0,
            presence: 1.0,
            cursor_floor: 0.0,
            melt: 0.0,
            cell: self.scene.own.cell,
            tilt: None,
        }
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
            tilt: None,
        }
    }

    /// What was put on the ground of a terminal since then and is no brighter than that does not shine: dark letters on
    /// a bright ground would only wash it out.
    fn dull_the_dark(&mut self, from: usize, ground: Colour) {
        // Nothing is darker than black, and black adds no light.
        if ground == Colour::BLACK {
            return;
        }
        let least = ground.bright();
        for quad in self.quads.iter_mut().skip(from) {
            let [red, green, blue, _] = quad.ink;
            let ink = Colour { red, green, blue };
            if quad.shines() && ink.bright() <= least {
                *quad = quad.dull();
            }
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
        brush: (Colour, f32, Paint),
    ) -> Result<(), Full> {
        self.letter_of((char, 1), at, cut, brush)
    }

    /// One letter that is so many cells wide, at any place, with its left top there.
    fn letter_of(
        &mut self,
        (char, cells): (char, u8),
        at: [f32; 2],
        cut: Cut,
        (ink, alpha, paint): (Colour, f32, Paint),
    ) -> Result<(), Full> {
        let key = LetterKey {
            text: Text::One(char),
            face: Face::Regular,
            cells,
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
