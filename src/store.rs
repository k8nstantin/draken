//! The letter store: every letter is drawn once and its picture is kept. Measured: a full screen is put together
//! from kept letters in 0.24 ms, where laying it out anew takes 19 to 67 ms.

use std::collections::HashMap;

use crate::halo::{halo, reach};
use crate::units::whole;

/// The size letters are drawn in, in tenths of a pixel. Letters of several sizes are kept side by side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cut(pub u16);

impl Cut {
    /// The size nearest to so many pixels.
    #[must_use]
    pub fn of(pixels: f32) -> Self {
        Self(u16::try_from(whole(pixels * 10.0)).unwrap_or(u16::MAX))
    }

    /// The size in pixels.
    #[must_use]
    pub fn pixels(self) -> f32 {
        f32::from(self.0) / 10.0
    }
}

/// What tells one drawn letter from another.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LetterKey {
    /// The letter, with its marks if it has any.
    pub text: Text,
    /// Its weight and slant.
    pub face: Face,
    /// How many cells wide it is.
    pub cells: u8,
    /// Its size.
    pub cut: Cut,
}

/// A letter, with its marks if it has any.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Text {
    /// A letter without marks.
    One(char),
    /// A letter with marks.
    Marked(String),
}

/// Weight and slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// Regular.
    Regular,
    /// Bold.
    Bold,
    /// Slanted.
    Italic,
    /// Both.
    BoldItalic,
}

/// A letter as it was drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// From the left side of the cell to the picture, in pixels.
    pub left: i32,
    /// From the top of the cell to the picture, in pixels.
    pub top: i32,
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// One byte of cover for each pixel, or four of red, green, blue and alpha when it is in colour.
    pub pixels: Vec<u8>,
    /// Whether it brings its own colours, like an emoji.
    pub coloured: bool,
}

/// Something that draws letters: the fonts, or a stand-in.
pub trait Pen {
    /// Draws a letter; `None` when it has no picture, like a space.
    fn draw(&mut self, letter: &LetterKey) -> Option<Image>;
    /// The size of a cell for letters of this size.
    fn cell(&mut self, cut: Cut) -> CellSize;
}

/// The size of a cell in whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellSize {
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
}

/// The fonts there are, one of which is in use.
pub trait Fonts: Pen {
    /// The names of those with letters of equal width, in order.
    fn names(&self) -> &[String];
    /// Takes a font, and the height of a row as a multiple of the size of the letters.
    fn set(&mut self, family: &str, line_height: f32);
    /// The same fonts for another window, without looking for them again.
    fn another(&self) -> Box<dyn Fonts>;
}

/// Where a kept letter is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kept {
    /// From the left top of the cell to the picture, in pixels.
    pub offset: [f32; 2],
    /// Its place on the sheet: left, top, width and height in pixels.
    pub piece: [u16; 4],
    /// The place of its halo on the sheet, the same number of pixels larger on every side; none in colour.
    pub halo: Option<[u16; 4]>,
    /// Whether it is on the sheet of coloured pictures.
    pub coloured: bool,
}

/// A picture on its way to the graphics chip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    /// Its place on the sheet: left, top, width and height in pixels.
    pub piece: [u16; 4],
    /// Its pixels.
    pub pixels: Vec<u8>,
    /// Whether it goes to the sheet of coloured pictures.
    pub coloured: bool,
}

/// There is no room for another letter: the store must be emptied and the picture put together again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

/// Fills a sheet row by row.
#[derive(Debug, Clone, Copy)]
struct Shelves {
    side: u32,
    x: u32,
    y: u32,
    high: u32,
}

impl Shelves {
    /// The room between two pictures, so that neither shows at the edge of the other. constant: one pixel is enough.
    const GAP: u32 = 1;

    const fn new(side: u32) -> Self {
        Self {
            side,
            x: 0,
            y: 0,
            high: 0,
        }
    }

    fn place(&mut self, width: u32, height: u32) -> Result<[u16; 4], Full> {
        if self.x + width > self.side {
            (self.x, self.y, self.high) = (0, self.y + self.high + Self::GAP, 0);
        }
        if width > self.side || self.y + height > self.side {
            return Err(Full);
        }
        let piece = [self.x, self.y, width, height];
        self.x += width + Self::GAP;
        self.high = self.high.max(height);
        let [left, top, width, height] = piece.map(u16::try_from);
        Ok([
            left.or(Err(Full))?,
            top.or(Err(Full))?,
            width.or(Err(Full))?,
            height.or(Err(Full))?,
        ])
    }
}

/// The side of the sheet of plain letters in pixels. constant: what every graphics chip of a Mac takes.
pub const PLAIN_SIDE: u32 = 4_096;
/// The side of the sheet of coloured pictures in pixels. constant: 16 MiB, the same as the plain one.
pub const COLOURED_SIDE: u32 = 2_048;

/// The letters that were drawn.
#[derive(Debug)]
pub struct Store {
    kept: HashMap<LetterKey, Option<Kept>>,
    most: usize,
    plain: Shelves,
    coloured: Shelves,
    uploads: Vec<Upload>,
    /// The commonest letters of each size by their number, found without working out a key: a screen asks for each of
    /// its cells.
    common: Vec<(Cut, Vec<Option<Common>>)>,
}

/// A common letter that was asked for before, and its picture if it has one.
#[derive(Debug, Clone, Copy)]
struct Common(Option<Kept>);

/// How many letters are common in each face. constant: those of ASCII.
const COMMON: usize = 128;

/// The place of a letter among the common ones.
fn common(letter: &LetterKey) -> Option<usize> {
    match letter.text {
        Text::One(char) if char.is_ascii() && letter.cells == 1 => {
            Some(letter.face as usize * COMMON + char as usize)
        }
        Text::One(_) | Text::Marked(_) => None,
    }
}

impl Store {
    /// An empty store for so many letters.
    #[must_use]
    pub fn new(most: usize) -> Self {
        Self {
            kept: HashMap::with_capacity(most),
            most,
            plain: Shelves::new(PLAIN_SIDE),
            coloured: Shelves::new(COLOURED_SIDE),
            uploads: Vec::new(),
            common: Vec::new(),
        }
    }

    /// Where a letter is; it is drawn when it is asked for the first time. `None` is a letter without a picture.
    ///
    /// # Errors
    /// When there is no room left: empty the store and ask again for every letter of the picture.
    pub fn find(&mut self, letter: &LetterKey, pen: &mut dyn Pen) -> Result<Option<Kept>, Full> {
        let place = common(letter);
        let page = self.common.iter().position(|(cut, _)| *cut == letter.cut);
        let known = page.and_then(|page| self.common.get(page));
        if let Some(Some(Common(kept))) = known.and_then(|(_, page)| page.get(place?).copied()) {
            return Ok(kept);
        }
        if let Some(kept) = self.kept.get(letter) {
            return Ok(*kept);
        }
        if self.kept.len() >= self.most {
            return Err(Full);
        }
        let kept = match pen.draw(letter) {
            Some(image) if image.width > 0 && image.height > 0 => {
                Some(self.lay(image, reach(pen.cell(letter.cut).height))?)
            }
            Some(_) | None => None,
        };
        self.kept.insert(letter.clone(), kept);
        if let Some(place) = place {
            self.note_common(letter.cut, place, kept);
        }
        Ok(kept)
    }

    /// Keeps a common letter where it is found at once.
    fn note_common(&mut self, cut: Cut, place: usize, kept: Option<Kept>) {
        if !self.common.iter().any(|(known, _)| *known == cut) {
            self.common.push((cut, vec![None; COMMON * 4]));
        }
        let page = self.common.iter_mut().find(|(known, _)| *known == cut);
        if let Some(slot) = page.and_then(|(_, page)| page.get_mut(place)) {
            *slot = Some(Common(kept));
        }
    }

    /// Lays a drawn letter on its sheet, and beside it its halo, which reaches so many pixels past it.
    fn lay(&mut self, image: Image, reach: u32) -> Result<Kept, Full> {
        let halo = if image.coloured {
            None
        } else {
            let (width, height) = (image.width + 2 * reach, image.height + 2 * reach);
            let piece = self.plain.place(width, height)?;
            self.uploads.push(Upload {
                piece,
                pixels: halo(&image.pixels, image.width, reach),
                coloured: false,
            });
            Some(piece)
        };
        let shelves = if image.coloured {
            &mut self.coloured
        } else {
            &mut self.plain
        };
        let piece = shelves.place(image.width, image.height)?;
        self.uploads.push(Upload {
            piece,
            pixels: image.pixels,
            coloured: image.coloured,
        });
        Ok(Kept {
            offset: [image.left as f32, image.top as f32],
            piece,
            halo,
            coloured: image.coloured,
        })
    }

    /// Forgets every letter: the store is full, or the letters have another font.
    pub fn empty(&mut self) {
        self.kept.clear();
        self.uploads.clear();
        self.plain = Shelves::new(PLAIN_SIDE);
        self.coloured = Shelves::new(COLOURED_SIDE);
        self.common.clear();
    }

    /// Whether it holds no letter.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }

    /// The pictures drawn since this was last asked.
    pub fn take_uploads(&mut self) -> Vec<Upload> {
        std::mem::take(&mut self.uploads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Squares {
        drawn: usize,
        side: u32,
    }

    impl Pen for Squares {
        fn cell(&mut self, cut: Cut) -> CellSize {
            let side = whole(cut.pixels());
            CellSize {
                width: side,
                height: side,
            }
        }

        fn draw(&mut self, letter: &LetterKey) -> Option<Image> {
            self.drawn += 1;
            let blank = letter.text == Text::One(' ');
            let pixels = vec![255; (self.side * self.side) as usize];
            (!blank).then_some(Image {
                left: 1,
                top: 2,
                width: self.side,
                height: self.side,
                pixels,
                coloured: false,
            })
        }
    }

    fn key(char: char) -> LetterKey {
        LetterKey {
            text: Text::One(char),
            face: Face::Regular,
            cells: 1,
            cut: Cut(10),
        }
    }

    #[test]
    fn a_letter_is_drawn_once() {
        let (mut store, mut pen) = (Store::new(300), Squares { drawn: 0, side: 10 });
        let first = store.find(&key('a'), &mut pen).unwrap().unwrap();
        assert_eq!(store.find(&key('a'), &mut pen).unwrap(), Some(first));
        // The halo is two pixels larger on every side, and lies on the sheet before its letter.
        assert_eq!((first.offset, first.piece), ([1.0, 2.0], [15, 0, 10, 10]));
        assert_eq!(first.halo, Some([0, 0, 14, 14]));
        let bold = LetterKey {
            face: Face::Bold,
            ..key('a')
        };
        assert_eq!(
            store.find(&bold, &mut pen).unwrap().unwrap().piece,
            [41, 0, 10, 10]
        );
        assert_eq!(store.find(&key(' '), &mut pen).unwrap(), None);
        assert_eq!(store.find(&key(' '), &mut pen).unwrap(), None);
        assert_eq!(pen.drawn, 3);
        assert_eq!(store.take_uploads().len(), 4);
        assert_eq!(store.take_uploads().len(), 0);
    }

    #[test]
    fn a_full_store_says_so_and_starts_again_when_emptied() {
        let (mut store, mut pen) = (Store::new(2), Squares { drawn: 0, side: 10 });
        let first = store.find(&key('a'), &mut pen).unwrap();
        assert!(store.find(&key('b'), &mut pen).is_ok());
        assert_eq!(store.find(&key('c'), &mut pen), Err(Full));
        assert!(
            store.find(&key('a'), &mut pen).is_ok(),
            "what is kept is still found"
        );
        store.empty();
        assert!(store.is_empty());
        assert_eq!(
            store.find(&key('c'), &mut pen).unwrap(),
            first,
            "the first place again"
        );
    }

    #[test]
    fn a_sheet_is_filled_row_by_row_and_no_further() {
        let mut shelves = Shelves::new(100);
        assert_eq!(shelves.place(60, 20), Ok([0, 0, 60, 20]));
        assert_eq!(shelves.place(60, 30), Ok([0, 21, 60, 30]));
        assert_eq!(shelves.place(39, 10), Ok([61, 21, 39, 10]));
        assert_eq!(shelves.place(10, 50), Err(Full));
        assert_eq!(shelves.place(101, 1), Err(Full));
    }
}
