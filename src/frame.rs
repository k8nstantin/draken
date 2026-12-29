//! What one frame shows, in words the graphics chip understands, and what a canvas must be able to do.

use bytemuck::{Pod, Zeroable};

use crate::error::Error;
use crate::store::Upload;
use crate::theme::Colour;

/// What a quad is painted with, and which of the terminal's levels it follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Paint {
    /// A background a program asked for: it stays when the terminal's own goes.
    Paper = 0,
    /// A letter from the sheet of plain letters.
    Letter = 1,
    /// A picture from the sheet of coloured pictures.
    Picture = 2,
    /// All halos of a terminal at once: the picture of them, stronger the clearer the background is.
    Shade = 3,
    /// Solid, and as faint as the letters.
    Solid = 4,
    /// The cursor: never fainter than its floor.
    Cursor = 5,
    /// Solid, whatever the levels are: the small monsters.
    Always = 6,
    /// A letter that shows whatever the levels are: a line of Draken itself.
    Notice = 7,
    /// A letter of the rain, mirrored.
    Rain = 8,
    /// The terminal's own background.
    Background = 9,
    /// The halo of one letter, on its way into the picture of all of them.
    Halo = 10,
}

/// Added to the number of a paint: this quad does not shine. constant: the same as DULL in shaders/scene.wgsl.
const DULL: u32 = 256;

/// What the graphics chip needs for a quad. Changing it takes time, so neighbours of the same kind go together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// A colour alone.
    Plain,
    /// The sheet of plain letters.
    Letter,
    /// The sheet of coloured pictures.
    Picture,
    /// The picture of all halos.
    Shade,
}

/// One rectangle of a terminal, in pixels from the left top of its window.
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct Quad {
    /// Left, top, width and height.
    pub place: [f32; 4],
    /// Its piece of the sheet: left, top, width and height in pixels.
    pub piece: [u16; 4],
    /// Red, green, blue and how solid.
    pub ink: [u8; 4],
    /// A `Paint` as its number, and more than that where the quad does not shine.
    pub paint: u32,
}

impl Quad {
    /// What the graphics chip needs for it.
    #[must_use]
    pub const fn tool(&self) -> Tool {
        const LETTER: u32 = Paint::Letter as u32;
        const NOTICE: u32 = Paint::Notice as u32;
        const RAIN: u32 = Paint::Rain as u32;
        const PICTURE: u32 = Paint::Picture as u32;
        const SHADE: u32 = Paint::Shade as u32;
        match self.paint & !DULL {
            LETTER | NOTICE | RAIN => Tool::Letter,
            PICTURE => Tool::Picture,
            SHADE => Tool::Shade,
            _ => Tool::Plain,
        }
    }

    /// The same without light of its own: the glow is made of what shines, and a ground does not. The background of a
    /// terminal, and one that a program asked for, never shine.
    #[must_use]
    pub const fn dull(self) -> Self {
        Self {
            paint: self.paint | DULL,
            ..self
        }
    }

    /// Whether it adds to the glow.
    #[must_use]
    pub const fn shines(&self) -> bool {
        const PAPER: u32 = Paint::Paper as u32;
        const BACKGROUND: u32 = Paint::Background as u32;
        self.paint < DULL && self.paint != PAPER && self.paint != BACKGROUND
    }

    /// A rectangle of one colour.
    #[must_use]
    pub const fn plain(place: [f32; 4], colour: Colour, alpha: u8, paint: Paint) -> Self {
        let ink = [colour.red, colour.green, colour.blue, alpha];
        Self {
            place,
            piece: [0; 4],
            ink,
            paint: paint as u32,
        }
    }
}

/// How a layer is tilted: it is a flat picture on a cylinder that lies across and is seen from the front, as those of the
/// drum are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tilt {
    /// Where the middle of the picture is when it is not tilted, in pixels.
    pub middle: [f32; 2],
    /// How far it is turned about the middle of the cylinder; above zero is down.
    pub angle: f32,
    /// How far that middle lies behind the picture, in pixels.
    pub deep: f32,
    /// How far the eye is before the picture, in pixels.
    pub eye: f32,
}

impl Tilt {
    /// Whether its front is seen, and not its back.
    #[must_use]
    pub fn is_facing(&self) -> bool {
        self.angle.cos() * (self.eye + self.deep) > self.deep
    }

    /// Where a point of the picture is seen; both are counted from the middle, the second one on the screen. The same is
    /// done in `corner` of shaders/scene.wgsl.
    #[must_use]
    pub fn seen(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let near = self.deep * cos - y * sin - self.deep;
        let larger = self.eye / (self.eye - near);
        [
            self.middle[0] + x * larger,
            self.middle[1] + (y * cos + self.deep * sin) * larger,
        ]
    }

    /// The point of the picture that is seen at one of the screen, counted from its middle. None where the eye sees along
    /// the picture or past it.
    #[must_use]
    pub fn flat(&self, point: [f32; 2]) -> Option<[f32; 2]> {
        let (sin, cos) = self.angle.sin_cos();
        let [right, down] = [point[0] - self.middle[0], point[1] - self.middle[1]];
        let along = self.eye * cos - down * sin;
        let y =
            (down * (self.eye + self.deep - self.deep * cos) - self.eye * self.deep * sin) / along;
        let far = self.eye + self.deep - self.deep * cos + y * sin;
        (along > f32::EPSILON && far > 0.0).then(|| [right * far / self.eye, y])
    }
}

/// One terminal, or what lies above all of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// Its quads among those of the frame.
    pub quads: std::ops::Range<u32>,
    /// Its halos among those of the frame.
    pub halos: std::ops::Range<u32>,
    /// Its left top in the window, in pixels.
    pub at: [f32; 2],
    /// Its size over the size it would have in front.
    pub scale: f32,
    /// How solid its background is.
    pub background: f32,
    /// How solid its letters are.
    pub letters: f32,
    /// How solid everything else of it is.
    pub presence: f32,
    /// The faintest its cursor gets; 0 for a terminal that is not in front.
    pub cursor_floor: f32,
    /// How far it is dissolved.
    pub melt: f32,
    /// The size of a cell in pixels, for the dissolve and the halo.
    pub cell: [f32; 2],
    /// How it is tilted; none in the window of the terminals.
    pub tilt: Option<Tilt>,
}

/// What is done to the picture as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Finish {
    /// How much bright parts glow.
    pub glow: f32,
    /// How strong the scanlines and dark edges are.
    pub tube: f32,
    /// How much the glass bulges.
    pub bulge: f32,
    /// How strong the jolt of a bell is.
    pub glitch: f32,
    /// 1 where terminals stand side by side: what nothing was drawn on stays wholly clear then.
    pub gaps: f32,
    /// What makes one jolt differ from the next.
    pub glitch_seed: f32,
    /// How many pixels a point has, for the scanlines.
    pub scale: f32,
}

/// One frame.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// Every quad of every layer.
    pub quads: Vec<Quad>,
    /// The halo of every letter. They are soft, so they are drawn small and laid under the letters together.
    pub halos: Vec<Quad>,
    /// The layers from the back to the front.
    pub layers: Vec<Layer>,
    /// What is done to the whole.
    pub finish: Finish,
}

impl Frame {
    /// The quads of a layer in the order they are drawn, neighbours that need the same together.
    pub fn batches(&self, layer: &Layer) -> impl Iterator<Item = (Tool, std::ops::Range<u32>)> {
        let quads = self
            .quads
            .get(layer.quads.start as usize..layer.quads.end as usize);
        let mut from = layer.quads.start;
        quads
            .unwrap_or(&[])
            .chunk_by(|one, next| one.tool() == next.tool())
            .filter_map(move |batch| {
                let start = from;
                from = start.saturating_add(u32::try_from(batch.len()).unwrap_or(u32::MAX));
                batch.first().map(|quad| (quad.tool(), start..from))
            })
    }
}

/// Something that shows frames: the graphics chip, or a stand-in.
pub trait Canvas {
    /// Takes the size of the window in pixels.
    fn resize(&mut self, width: u32, height: u32);
    /// Makes ready for a frame, setting up again what was lost.
    ///
    /// # Errors
    /// When the graphics chip or the window cannot be used now.
    fn begin(&mut self) -> Result<(), Error>;
    /// Takes letters that were drawn since the last frame.
    fn keep(&mut self, uploads: &[Upload]);
    /// Shows a frame. After `Error::Picture` every letter it was given is lost.
    ///
    /// # Errors
    /// When the window has no picture to draw on, or the graphics chip refused.
    fn show(&mut self, frame: &Frame) -> Result<(), Error>;
}
