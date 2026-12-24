//! Draws letters with the fonts of the Mac: finds the font, falls back to another where a letter is missing.

use std::collections::{BTreeSet, HashMap};

use cosmic_text::{
    Attrs, Buffer, Family, FontSystem, Metrics, PhysicalGlyph, Shaping, Style, SwashCache,
    SwashContent, SwashImage, Weight,
};

use crate::boxes;
use crate::config::TERMINAL_FONTS;
use crate::store::{CellSize, Cut, Face, Fonts, Image, LetterKey, Pen, Text};
use crate::units::whole;

/// The fonts of the Mac and the one in use.
pub struct MacFonts {
    system: FontSystem,
    names: Vec<String>,
    drawing: SwashCache,
    family: String,
    line_height: f32,
    /// The measures of each size that was asked for.
    measures: HashMap<Cut, Measures>,
}

/// The measures of the font in one size.
#[derive(Debug, Clone, Copy)]
struct Measures {
    cell: CellSize,
    /// From the top of a cell to the line the letters stand on.
    baseline: f32,
}

impl std::fmt::Debug for MacFonts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MacFonts({})", self.family)
    }
}

impl MacFonts {
    /// Finds every font of the Mac. It takes about half a second, so it has a thread of its own at the start.
    #[must_use]
    pub fn find() -> Self {
        let mut system = FontSystem::new();
        system.db_mut().load_fonts_dir(TERMINAL_FONTS);
        let names = equal_width(&mut system);
        Self::with(system, names)
    }

    fn with(system: FontSystem, names: Vec<String>) -> Self {
        Self {
            system,
            names,
            drawing: SwashCache::new(),
            family: String::new(),
            line_height: 1.0,
            measures: HashMap::new(),
        }
    }

    /// The glyphs of a text at the left top of nothing: their place is relative to the line they stand on.
    fn lay_out(&mut self, text: &str, face: Face, size: f32) -> Vec<PhysicalGlyph> {
        let (weight, style) = match face {
            Face::Regular => (Weight::NORMAL, Style::Normal),
            Face::Bold => (Weight::BOLD, Style::Normal),
            Face::Italic => (Weight::NORMAL, Style::Italic),
            Face::BoldItalic => (Weight::BOLD, Style::Italic),
        };
        let attrs = Attrs::new()
            .family(Family::Name(&self.family))
            .weight(weight)
            .style(style);
        let mut buffer = Buffer::new_empty(Metrics::new(size.max(1.0), size.max(1.0)));
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.system, false);
        buffer
            .layout_runs()
            .flat_map(|run| run.glyphs)
            .map(|glyph| glyph.physical((0.0, 0.0), 1.0))
            .collect()
    }

    /// The pictures of a text, each with its left top relative to the line it stands on, and how wide they are.
    fn pictures(
        &mut self,
        text: &str,
        face: Face,
        size: f32,
    ) -> (Vec<(i32, i32, SwashImage)>, f32) {
        let glyphs = self.lay_out(text, face, size);
        let pictures: Vec<_> = glyphs
            .iter()
            .filter_map(|glyph| {
                let image = self
                    .drawing
                    .get_image_uncached(&mut self.system, glyph.cache_key)?;
                Some((
                    glyph.x + image.placement.left,
                    glyph.y - image.placement.top,
                    image,
                ))
            })
            .collect();
        let right = pictures
            .iter()
            .map(|(left, _, image)| *left as f32 + image.placement.width as f32);
        let wide = right.fold(0.0, f32::max);
        (pictures, wide)
    }
}

impl Fonts for MacFonts {
    fn names(&self) -> &[String] {
        &self.names
    }

    fn set(&mut self, family: &str, line_height: f32) {
        family.clone_into(&mut self.family);
        self.line_height = line_height;
        self.measures.clear();
    }

    fn another(&self) -> Box<dyn Fonts> {
        let (locale, found) = (self.system.locale().to_owned(), self.system.db().clone());
        let system = FontSystem::new_with_locale_and_db(locale, found);
        Box::new(Self::with(system, self.names.clone()))
    }
}

impl MacFonts {
    /// The measures of the font in a size; they are worked out once.
    fn measures(&mut self, cut: Cut) -> Measures {
        if let Some(known) = self.measures.get(&cut) {
            return *known;
        }
        let measures = self.measure(cut.pixels());
        self.measures.insert(cut, measures);
        measures
    }

    fn measure(&mut self, size: f32) -> Measures {
        let (mut width, mut ascent, mut descent) = (size * 0.6, size * 0.93, size * 0.24);
        if let Some(glyph) = self.lay_out("M", Face::Regular, size).first()
            && let Some(font) = self
                .system
                .get_font(glyph.cache_key.font_id, glyph.cache_key.font_weight)
        {
            let font = font.as_swash();
            let metrics = font.metrics(&[]);
            let scale = size / f32::from(metrics.units_per_em.max(1));
            width = font
                .glyph_metrics(&[])
                .advance_width(glyph.cache_key.glyph_id)
                * scale;
            (ascent, descent) = (metrics.ascent * scale, metrics.descent * scale);
        }
        let height = (size * self.line_height).max(ascent + descent);
        let height = height.round().max(2.0);
        Measures {
            baseline: ((height - ascent - descent) / 2.0 + ascent).round(),
            cell: CellSize {
                width: whole(width).max(1),
                height: whole(height),
            },
        }
    }
}

impl Pen for MacFonts {
    fn cell(&mut self, cut: Cut) -> CellSize {
        self.measures(cut).cell
    }

    fn draw(&mut self, letter: &LetterKey) -> Option<Image> {
        let Measures { cell, baseline } = self.measures(letter.cut);
        let size = letter.cut.pixels();
        let width = cell.width * u32::from(letter.cells);
        let mut one = [0; 4];
        let text = match &letter.text {
            Text::One(char) => {
                if let Some(mask) = boxes::draw(*char, width as usize, cell.height as usize) {
                    return Some(Image {
                        left: 0,
                        top: 0,
                        width,
                        height: cell.height,
                        pixels: mask.cover,
                        coloured: false,
                    });
                }
                &*char.encode_utf8(&mut one)
            }
            Text::Marked(text) => text,
        };
        let (mut pictures, wide) = self.pictures(text, letter.face, size);
        // A letter of another font may be wider than its cells: it is drawn again, smaller.
        let room = width as f32 * 1.15;
        let mut shift = 0;
        if wide > room {
            let (smaller, wide) = self.pictures(text, letter.face, size * width as f32 / wide);
            pictures = smaller;
            shift = signed(whole((width as f32 - wide) / 2.0));
        }
        together(&pictures, shift, signed(whole(baseline)))
    }
}

/// The fonts whose letters are all equally wide. Not every such font says so: Monaco does not. So they are measured.
fn equal_width(system: &mut FontSystem) -> Vec<String> {
    let upright = |face: &&cosmic_text::fontdb::FaceInfo| {
        face.style == Style::Normal && face.weight == Weight::NORMAL
    };
    let faces = system.db().faces().filter(upright);
    let faces: Vec<_> = faces
        .filter_map(|face| Some((face.families.first()?.0.clone(), face.id, face.weight)))
        .filter(|(name, _, _)| !name.starts_with('.'))
        .collect();
    let mut names = BTreeSet::new();
    for (name, id, weight) in faces {
        let Some(font) = system.get_font(id, weight) else {
            continue;
        };
        let font = font.as_swash();
        let (letters, sizes) = (font.charmap(), font.glyph_metrics(&[]));
        let widths = ['i', '.', 'M', 'W'].map(|char| match letters.map(char) {
            0 => 0.0,
            glyph => sizes.advance_width(glyph),
        });
        let [first, ..] = widths;
        if first > 0.0 && widths.iter().all(|width| (width - first).abs() < 0.5) {
            names.insert(name);
        }
    }
    names.into_iter().collect()
}

fn signed(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Lays the pictures of one letter over each other: the letter itself and its marks.
fn together(pictures: &[(i32, i32, SwashImage)], shift: i32, baseline: i32) -> Option<Image> {
    let coloured = pictures
        .iter()
        .any(|(_, _, image)| image.content == SwashContent::Color);
    let seen = |image: &SwashImage| image.placement.width > 0 && image.placement.height > 0;
    let pictures: Vec<_> = pictures
        .iter()
        .filter(|(_, _, image)| seen(image))
        .collect();
    let left = pictures.iter().map(|(left, _, _)| *left).min()?;
    let top = pictures.iter().map(|(_, top, _)| *top).min()?;
    let right = pictures
        .iter()
        .map(|(left, _, image)| left + signed(image.placement.width))
        .max()?;
    let bottom = pictures
        .iter()
        .map(|(_, top, image)| top + signed(image.placement.height))
        .max()?;
    let (width, height) = (
        usize::try_from(right - left).ok()?,
        usize::try_from(bottom - top).ok()?,
    );
    let bytes = if coloured { 4 } else { 1 };
    let mut pixels = vec![0; width * height * bytes];
    for (x, y, image) in &pictures {
        let from = usize::try_from(x - left).ok()?;
        let down = usize::try_from(y - top).ok()?;
        lay(
            image,
            (coloured, bytes),
            pixels.chunks_mut(width * bytes).skip(down),
            from * bytes,
        );
    }
    Some(Image {
        left: left + shift,
        top: top + baseline,
        width: u32::try_from(width).ok()?,
        height: u32::try_from(height).ok()?,
        pixels,
        coloured,
    })
}

/// Lays one picture on the rows of another; where both cover a pixel the stronger stays.
fn lay<'a>(
    image: &SwashImage,
    (coloured, bytes): (bool, usize),
    rows: impl Iterator<Item = &'a mut [u8]>,
    from: usize,
) {
    let width = image.placement.width as usize;
    let own = if image.content == SwashContent::Mask {
        1
    } else {
        4
    };
    for (row, line) in rows.zip(image.data.chunks(width * own)) {
        let pixels = row.iter_mut().skip(from);
        if coloured && own == 1 {
            // A plain mark on a coloured letter: white, as strong as its cover.
            let four = line.iter().flat_map(|cover| std::iter::repeat_n(*cover, 4));
            pixels
                .zip(four)
                .for_each(|(pixel, new)| *pixel = (*pixel).max(new));
        } else {
            let step = if bytes == own { 1 } else { own };
            pixels
                .zip(line.iter().step_by(step))
                .for_each(|(pixel, new)| *pixel = (*pixel).max(*new));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> MacFonts {
        let mut fonts = MacFonts::find();
        fonts.set("Menlo", 1.2);
        fonts
    }

    fn key(text: &str, cells: u8) -> LetterKey {
        let mut chars = text.chars();
        let text = match (chars.next(), chars.next()) {
            (Some(one), None) => Text::One(one),
            _ => Text::Marked(text.to_owned()),
        };
        LetterKey {
            text,
            face: Face::Regular,
            cells,
            cut: Cut(300),
        }
    }

    #[test]
    fn letters_are_drawn_inside_their_cells() {
        let mut fonts = fonts();
        assert_eq!(
            fonts.cell(Cut(300)),
            CellSize {
                width: 18,
                height: 36
            }
        );
        for (text, cells) in [
            ("M", 1),
            ("g", 1),
            ("W", 1),
            ("ｱ", 1),
            ("漢", 2),
            ("🐉", 2),
            ("e\u{301}", 1),
            ("⠋", 1),
            ("❯", 1),
        ] {
            let image = fonts.draw(&key(text, cells)).unwrap();
            let right = image.left + i32::try_from(image.width).unwrap();
            let bottom = image.top + i32::try_from(image.height).unwrap();
            let room = i32::from(cells) * 18;
            assert!(
                image.left >= -4 && right <= room + 4,
                "{text}: {} to {right} of {room}",
                image.left
            );
            assert!(
                image.top >= -2 && bottom <= 38,
                "{text}: {} to {bottom}",
                image.top
            );
            let bytes = if image.coloured { 4 } else { 1 };
            assert_eq!(
                image.pixels.len(),
                (image.width * image.height) as usize * bytes,
                "{text}"
            );
            assert!(image.pixels.iter().any(|pixel| *pixel > 200), "{text}");
            assert_eq!(image.coloured, text == "🐉");
        }
        assert_eq!(fonts.draw(&key(" ", 1)), None);
    }

    #[test]
    fn letters_of_two_sizes_are_drawn_side_by_side() {
        let mut fonts = fonts();
        let small = fonts.cell(Cut(150));
        assert_eq!((small.width, small.height), (9, 18));
        let heights = [150, 300, 150].map(|cut| {
            let letter = LetterKey {
                cut: Cut(cut),
                ..key("M", 1)
            };
            fonts.draw(&letter).unwrap().height
        });
        assert_eq!(heights[0], heights[2]);
        assert!(heights[1] > heights[0] + 8, "{heights:?}");
    }

    #[test]
    fn a_mark_is_drawn_with_its_letter() {
        let mut fonts = fonts();
        let plain = fonts.draw(&key("e", 1)).unwrap();
        let marked = fonts.draw(&key("e\u{301}", 1)).unwrap();
        assert!(marked.top < plain.top && marked.height > plain.height);
    }

    #[test]
    fn bold_and_slanted_are_not_the_regular_letter() {
        let mut fonts = fonts();
        let mut drawn = |face| {
            fonts
                .draw(&LetterKey {
                    face,
                    ..key("m", 1)
                })
                .unwrap()
                .pixels
        };
        let faces = [
            drawn(Face::Regular),
            drawn(Face::Bold),
            drawn(Face::Italic),
            drawn(Face::BoldItalic),
        ];
        for (one, face) in faces.iter().enumerate() {
            assert!(
                faces.iter().skip(one + 1).all(|other| other != face),
                "{one}"
            );
        }
    }

    #[test]
    fn only_fonts_with_equal_letters_are_named() {
        let fonts = fonts();
        let names = fonts.names();
        for wanted in ["Menlo", "Monaco", "Courier New", "SF Mono"] {
            assert!(
                names.iter().any(|name| name == wanted),
                "{wanted} is not in {names:?}"
            );
        }
        assert!(!names.contains(&"Helvetica".to_owned()));
    }
}
