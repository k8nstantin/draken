//! The pictures of the drum: terminals and splits with their real cells in smaller letters.

use super::monsters::Shown;
use super::outline::{GREY, GROUND, frame};
use super::{Composer, Site, View};
use crate::cells::{Cells, Colours, Grid, Painter};
use crate::cluster::Reach;
use crate::config::DRUM_OPACITY;
use crate::fire::outline;
use crate::frame::{Layer, Paint, Quad};
use crate::front::Says;
use crate::layout::{Room, grown, places};
use crate::look::Print;
use crate::monster::{Spot, draw};
use crate::mood::ASKS;
use crate::phone::face::Face;
use crate::prompt::live_mark;
use crate::screen::{Cell, Cursor, Screen};
use crate::sheet::shortened;
use crate::spin::{Arrows, Bar};
use crate::sprites::{HIGH, WIDE};
use crate::stock::{Laid, Source};
use crate::store::{Cut, Full};
use crate::theme::Colour;
use crate::turn::{Card, dark};
use crate::units::{floor, measure, whole};

/// How high the head of a picture is, in heights of a letter. constant: the look of the drum.
const HEAD: f32 = 1.6;
/// What the screen behind the drum is darkened with. constant: see `HEAD`.
pub(super) const VEIL: Colour = Colour::hex(0x06_0a_12);
/// How wide the frame of the picture in the middle is, and that of the others, in points. constant: see `HEAD`.
const FRAME: [f32; 2] = [3.0, 1.0];
/// The light around the picture in the middle: so many lines, each so many points wide. constant: see `HEAD`.
const LIGHT: (u8, f32) = (7, 4.0);
/// The room beside the letters of one split in its picture, in letters. constant: see `HEAD`.
const BESIDE: f32 = 0.6;

/// How many rows of a screen are left out at the top, and how many are drawn below them.
type Rows = (usize, usize);

/// How what a picture shows stands in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// All places of a terminal with its splits, where each has this width and height in pixels.
    Cluster(Reach, [f32; 2]),
    /// One alone: its last rows, as many as there is room for.
    Alone,
}

/// What a picture shows.
pub struct Pictured<'a> {
    /// How that stands.
    pub shape: Shape,
    /// Each one in it with its room, counted from the main place. The first one gives the picture its colour and monster.
    pub views: Vec<View<'a>>,
    /// What stands in its head.
    pub name: String,
    /// What is said of it at the end of the head.
    pub says: String,
    /// Whether an agent in it waits for the operator.
    pub calls: bool,
}

/// One side of the drum.
pub enum Side<'a> {
    /// Draken itself: the front of the called drum.
    Front(Says),
    /// The card of the phone.
    Phone(&'a Face),
    /// A terminal with its splits, or one alone.
    Terminal(Pictured<'a>),
    /// An outline: an empty place of the called drum.
    Empty,
}

impl<'a> Side<'a> {
    /// The terminals whose screens it shows.
    #[must_use]
    pub fn views(&self) -> &[View<'a>] {
        match self {
            Self::Front(_) | Self::Phone(_) | Self::Empty => &[],
            Self::Terminal(pictured) => &pictured.views,
        }
    }
}

/// The drum as a frame shows it.
pub struct Turned<'a> {
    /// Its pictures, the nearest last.
    pub shots: Vec<Shot<'a>>,
    /// How far it has come on its flight, from 0 to 1: so much of its darkness the screen behind it has.
    pub come: f32,
    /// How solid the dark behind it is, from 0 to 1. Under the first value the grounds of its pictures let through too.
    pub solid: f32,
    /// The arrows beside it, when it has them.
    pub arrows: Option<[Arrows; 2]>,
    /// The bar of help, or what Draken says meanwhile: the bar of the terminals is behind the veil, or not there at all.
    pub bar: Option<Bar<'a>>,
}

/// A picture and where it stands.
pub struct Shot<'a> {
    /// Its place on the cylinder.
    pub card: Card,
    /// Its width and height in pixels.
    pub size: [f32; 2],
    /// What it shows.
    pub shows: Side<'a>,
    /// How many of its small screens are drawn with their text; the others are empty.
    pub texts: usize,
}

impl Composer<'_> {
    /// The pictures over the darkened screen, the nearest last, and what stands beside them. A picture in flight is laid
    /// out where it rests, and its layer is shrunk and moved as a whole.
    pub(super) fn drum(
        &mut self,
        turned: &Turned<'_>,
        layers: &mut Vec<Layer>,
    ) -> Result<(), Full> {
        let from = self.quads.len();
        let [wide, high] = self.scene.layout.window;
        let solid = part(u8::MAX, turned.solid.clamp(0.0, 1.0) * turned.come);
        let veil = Quad::plain([0.0, 0.0, wide, high], VEIL, solid, Paint::Always).dull();
        self.quads.push(veil);
        layers.push(self.flat(from));
        let grounds = (turned.solid / DRUM_OPACITY).clamp(0.0, 1.0);
        for shot in &turned.shots {
            let from = self.quads.len();
            self.shot(shot, grounds)?;
            let solid = shot.card.solid;
            let (at, scale, tilt) = shot.card.seen();
            layers.push(Layer {
                at,
                scale,
                letters: solid,
                presence: solid,
                tilt: Some(tilt),
                ..self.flat(from)
            });
        }
        let from = self.quads.len();
        if let Some(arrows) = &turned.arrows {
            self.arrows(arrows)?;
        }
        if let Some(bar) = &turned.bar {
            self.bar(bar)?;
        }
        if self.quads.len() > from {
            layers.push(self.flat(from));
        }
        Ok(())
    }

    /// The colour of a picture's frame, and that of its letters: the front has the colour of Draken, and an outline
    /// its grey.
    fn inks(&self, shows: &Side<'_>) -> Option<(Colour, Colour)> {
        match shows {
            Side::Front(_) | Side::Phone(_) => {
                Some((self.scene.config.letters, self.scene.config.letters))
            }
            Side::Empty => Some((GREY, GREY)),
            Side::Terminal(shows) => {
                let letters = shows.views.first()?.letters;
                let ink = if shows.calls { Colour::ALARM } else { letters };
                Some((ink, letters))
            }
        }
    }

    /// One picture where it rests. Its ground is so much of what it is in a drum of the first darkness.
    fn shot(&mut self, shot: &Shot<'_>, grounds: f32) -> Result<(), Full> {
        let scale = self.scene.layout.scale;
        let Some((ink, letters)) = self.inks(&shot.shows) else {
            return Ok(());
        };
        let [wide, high] = shot.size;
        let [x, y] = shot.card.tilt.middle;
        let place = [x - wide / 2.0, y - high / 2.0, wide, high].map(f32::round);
        let away = shot.card.away.abs();
        let is_middle = away < 0.5;
        if is_middle {
            let (lines, thick) = LIGHT;
            for line in 1..=lines {
                let around = grown(place, f32::from(line) * thick * scale);
                let light = 9 * (lines + 1 - line);
                outline(around, thick * scale, ink, light, &mut self.quads);
            }
        }
        let (ground, solid) = match &shot.shows {
            Side::Empty => GROUND,
            Side::Front(_) | Side::Phone(_) | Side::Terminal(_) => (letters.hollow(), u8::MAX),
        };
        let ground = Quad::plain(place, ground, part(solid, grounds), Paint::Always).dull();
        self.quads.push(ground);
        let [thick, thin] = FRAME;
        match &shot.shows {
            Side::Front(says) => self.front(says, place)?,
            Side::Phone(face) => self.phone(face, place)?,
            Side::Terminal(shows) => self.screens(shows, place, (shot.texts, grounds))?,
            Side::Empty => {}
        }
        let shade = u8::try_from(whole(255.0 * dark(away))).unwrap_or(u8::MAX);
        if shade > 0 {
            self.quads
                .push(Quad::plain(place, Colour::BLACK, shade, Paint::Always));
        }
        let line = if is_middle { thick } else { thin } * scale;
        if matches!(shot.shows, Side::Empty) {
            frame(place, line, &mut self.quads);
        } else {
            outline(place, line, ink, 255, &mut self.quads);
        }
        Ok(())
    }

    /// The small screens of a terminal in the place of its picture, under their head. Only so many have their text,
    /// and their grounds are so much of solid.
    fn screens(
        &mut self,
        shows: &Pictured<'_>,
        [left, top, wide, high]: [f32; 4],
        (texts, grounds): (usize, f32),
    ) -> Result<(), Full> {
        let Some(first) = shows.views.first() else {
            return Ok(());
        };
        let above = (self.scene.own.cell[1] * HEAD).round();
        let free = FRAME[0] * self.scene.layout.scale;
        let inner = [
            left + free,
            top + above,
            (wide - 2.0 * free).max(1.0),
            (high - above - free).max(1.0),
        ];
        for (index, view) in shows.views.iter().enumerate() {
            let (small, rows) = match shows.shape {
                Shape::Cluster(reach, place) => {
                    (smaller(view, (reach, place), inner), (0, view.screen.rows))
                }
                Shape::Alone => last_rows(view, inner),
            };
            self.small_screen(&small, (index < texts).then_some(rows), grounds)?;
        }
        self.card_head(shows, (first, grounds), [left, top, wide, above])
    }

    /// The monster, the name, and what is said of it, on a ground that is so much of solid.
    fn card_head(
        &mut self,
        shows: &Pictured<'_>,
        (view, grounds): (&View<'_>, f32),
        [left, top, wide, high]: [f32; 4],
    ) -> Result<(), Full> {
        let cell = self.scene.own.cell;
        let ground = view.letters.toward(Colour::BLACK, 0.82);
        let solid = part(u8::MAX, grounds);
        let ground = Quad::plain([left, top, wide, high], ground, solid, Paint::Always).dull();
        self.quads.push(ground);
        let pixel = high * 0.8 / measure(HIGH);
        let face = [
            left + cell[0] * 0.8,
            top + (high - pixel * measure(HIGH)) / 2.0,
        ];
        let spot = Spot {
            at: face,
            pixel,
            alpha: 255,
            paint: Paint::Always,
        };
        draw(&self.pose(view, Shown::Alive), spot, &mut self.quads);
        let from = face[0] + pixel * measure(WIDE) + cell[0];
        let to = left + wide - cell[0];
        let row = top + ((high - cell[1]) / 2.0).round();
        let most = floor((to - from).max(0.0) / cell[0]);
        // That it needs the operator is always said, then its name; the rest only where the name has room beside it.
        let long = shows.name.chars().count();
        let (says, ink) = if shows.calls {
            (ASKS, Colour::ALARM)
        } else if long + 2 + shows.says.chars().count() <= most {
            (shows.says.as_str(), view.letters)
        } else {
            ("", view.letters)
        };
        let count = says.chars().count();
        let for_name = if count > 0 {
            most.saturating_sub(count + 2)
        } else {
            most
        };
        if for_name > 0 {
            let name = shortened(shows.name.clone(), for_name);
            self.line(&name, [from, row], (Colour::WHITE, 1.0, Paint::Notice))?;
        }
        let at = (to - measure(count) * cell[0]).max(from);
        self.line(says, [at, row], (ink, 1.0, Paint::Notice))
    }

    /// One small screen: its background, so much of solid, its cells and its monsters. Of its rows only these are
    /// drawn, and none when it is one too many.
    fn small_screen(
        &mut self,
        view: &View<'_>,
        rows: Option<Rows>,
        grounds: f32,
    ) -> Result<(), Full> {
        let solid = part(u8::MAX, grounds);
        let ground = Quad::plain(view.room.place, view.background, solid, Paint::Always).dull();
        self.quads.push(ground);
        if let Some(rows) = rows {
            let from = self.quads.len();
            self.small_cells(view, rows)?;
            self.dull_the_dark(from, view.background);
        }
        let line = if view.calls {
            Colour::ALARM
        } else {
            view.letters.toward(Colour::BLACK, 0.55)
        };
        let thin = self.scene.layout.scale;
        outline(view.room.place, thin, line, 255, &mut self.quads);
        Ok(())
    }

    /// The cells of a small screen, and the monsters among them. What did not change since the last frame is not laid
    /// out again: on the largest screen that took 5 ms of each frame.
    fn small_cells(&mut self, view: &View<'_>, rows: Rows) -> Result<(), Full> {
        let (skipped, count) = rows;
        let live = live_mark(view.screen).and_then(|(column, row)| {
            let row = row.checked_sub(skipped).filter(|row| *row < count)?;
            Some((column, row))
        });
        let grid = Grid {
            origin: view.room.grid.at(0, skipped),
            ..view.room.grid
        };
        let view = &View {
            room: Room { grid, ..view.room },
            letters_level: 1.0,
            ..view.clone()
        };
        let (cut, left_out) = (view.print.cut, self.apart(view, live));
        let colours = Colours {
            palette: view.palette,
            letters: view.letters,
            background: view.background,
        };
        let source = view.edition.map(|edition| Source {
            edition,
            rows,
            grid,
            cut,
            colours,
            has_keys: false,
            left_out,
        });
        let mut laid: Laid = self.laid.remove(&view.number).unwrap_or_default(); // safe-because: an Option, no error
        if !laid.follows(source.as_ref()) {
            let mut painter = Painter {
                store: &mut *self.store,
                pen: &mut *self.pen,
                grid,
                cut,
                colours,
                flicker: None,
                has_keys: false,
                left_out,
            };
            painter.paint(&rows_of(view.screen, rows), &mut laid.cells)?;
            settle(&mut laid.cells);
            laid.source = source;
        }
        self.quads.extend_from_slice(&laid.cells.quads);
        self.prompts(view, &laid.cells, live)?;
        self.laid.insert(view.number, laid);
        Ok(())
    }
}

/// So much of a value of 255.
fn part(of: u8, share: f32) -> u8 {
    u8::try_from(whole(f32::from(of) * share)).unwrap_or(of)
}

/// Makes the cells of a terminal those of a small picture.
fn settle(cells: &mut Cells) {
    // The background is solid here: a halo would show nothing.
    cells.halos.clear();
    cells.quads.retain(|quad| quad.paint != Paint::Shade as u32);
    for quad in &mut cells.quads {
        // On whole pixels small letters stay sharp.
        let [x, y, wide, high] = quad.place;
        quad.place = [x.round(), y.round(), wide, high];
    }
}

/// The same letters so much smaller.
fn print_of(print: Print, scale: f32) -> Print {
    Print {
        points: print.points * scale,
        cut: Cut::of(print.cut.pixels() * scale),
        cell: print.cell.map(|side| side * scale),
    }
}

/// One of a cluster as it stands in the picture of all of it.
fn smaller<'a>(
    view: &View<'a>,
    (Reach { first, last }, place): (Reach, [f32; 2]),
    [left, top, wide, high]: [f32; 4],
) -> View<'a> {
    let across = places(last.across - first.across + 1) * place[0];
    let down = places(last.down - first.down + 1) * place[1];
    let scale = (wide / across.max(1.0)).min(high / down.max(1.0));
    let from = [
        left + (wide - across * scale) / 2.0 - places(first.across) * place[0] * scale,
        top + (high - down * scale) / 2.0 - places(first.down) * place[1] * scale,
    ];
    let at = |[x, y]: [f32; 2]| [from[0] + x * scale, from[1] + y * scale];
    let [x, y, w, h] = view.room.place;
    let ([x, y], print) = (at([x, y]), print_of(view.print, scale));
    View {
        room: Room {
            place: [x, y, w * scale, h * scale],
            grid: Grid {
                origin: at(view.room.grid.origin),
                cell: print.cell,
            },
            ..view.room
        },
        site: Site::default(),
        print,
        ..view.clone()
    }
}

/// Some rows of a screen.
fn rows_of(screen: &Screen, (skipped, count): Rows) -> Screen {
    let lines = screen.lines().skip(skipped).take(count);
    let cells: Vec<Cell> = lines.flatten().copied().collect();
    let before = skipped * screen.columns;
    let marked = screen.marked.iter().filter_map(|(at, text)| {
        let at = at.checked_sub(before)?;
        (at < cells.len()).then(|| (at, text.clone()))
    });
    Screen {
        columns: screen.columns,
        rows: cells.len() / screen.columns.max(1),
        marked: marked.collect(),
        cursor: screen.cursor.and_then(|cursor| {
            let row = cursor.row.checked_sub(skipped).filter(|row| *row < count)?;
            Some(Cursor { row, ..cursor })
        }),
        modes: screen.modes,
        scrolled_back: screen.scrolled_back,
        held: screen.held,
        cells,
    }
}

/// The last rows of one alone, as many as there is room for, and as large as all its columns fit.
fn last_rows<'a>(view: &View<'a>, into: [f32; 4]) -> (View<'a>, Rows) {
    let [left, top, wide, high] = into;
    let screen = view.screen;
    let cell = view.print.cell;
    let needed = (measure(screen.columns) + 2.0 * BESIDE) * cell[0];
    let print = print_of(view.print, (wide / needed.max(1.0)).min(1.0));
    let fit = floor(high / print.cell[1].max(1.0) - BESIDE);
    let is_used = |line: &[Cell]| line.iter().any(|cell| cell.char != ' ');
    let text = screen.lines().enumerate();
    let text = text.filter(|(_, line)| is_used(line)).last();
    let used = text.map_or(0, |(row, _)| row + 1);
    let used = used.max(screen.cursor.map_or(0, |cursor| cursor.row + 1));
    let skipped = used.saturating_sub(fit);
    let count = fit.min(screen.rows.saturating_sub(skipped));
    let small = View {
        room: Room {
            place: into,
            grid: Grid {
                origin: [
                    left + BESIDE * print.cell[0],
                    top + (BESIDE * 0.5 - measure(skipped)) * print.cell[1],
                ],
                cell: print.cell,
            },
            columns: screen.columns,
            rows: screen.rows,
        },
        site: Site::default(),
        print,
        ..view.clone()
    };
    (small, (skipped, count))
}
