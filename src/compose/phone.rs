//! The card of the phone on the drum: the code to scan, or the octopus and how the phone stands.

use std::time::Duration;

use super::Composer;
use crate::frame::{Paint, Quad};
use crate::front::{Ink, Line};
use crate::monster::{Pose, Spot, draw};
use crate::mood::Mood;
use crate::phone::face::{Face, Qr};
use crate::sheet::shortened;
use crate::sprites::{HIGH, WIDE};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{floor, measure};

/// So many empty modules stand around the code. constant: the least that the standard of the QR code allows.
const QUIET: usize = 4;
/// So much of the height of the card the code takes at most. constant: the spec of issue 41.
const SHARE: f32 = 0.75;
/// The least size of a module in pixels. constant: what the camera of a phone reads from an arm's length.
const LEAST: usize = 3;
/// How far the code is from the top of the card, as a share of its height. constant: the look of the card.
const ABOVE: f32 = 0.055;
/// How high the octopus is, as a share of the height of the card. constant: the look of the card.
const OCTOPUS: f32 = 0.34;
/// How high the letters of the first line are, as a share of the height of the card. constant: the look of the card.
const FIRST: f32 = 0.105;
/// How high those of the second line are.
const SECOND: f32 = 0.062; // constant: the look of the card

/// What to do with the code.
const SCAN: &str = "Scan it with the camera of your phone";
/// What it says after a while: the firewall of the Mac may have a question open.
const ALLOW: &str = "If your Mac asks, allow Draken to accept connections";

/// The first line of the card, and the second one.
fn words(face: &Face) -> [&str; 2] {
    match face {
        Face::None | Face::Code { .. } | Face::Hint(_) => ["", ""],
        Face::Coming => ["Control remotely", "One moment"],
        Face::Over => ["The code has run out", "Click for a new one"],
        Face::Paired { name, says } => [name, says],
        Face::Trouble(why) => ["No code yet", why],
    }
}

impl Composer<'_> {
    /// The card in a place: left, top, width and height in pixels.
    pub(super) fn phone(&mut self, face: &Face, place: [f32; 4]) -> Result<(), Full> {
        let [left, top, wide, high] = place;
        let config = self.scene.config;
        match face {
            Face::Code { qr, instead_of } => {
                let instead = instead_of.as_ref();
                let says = instead.map(|name| format!("A new phone takes the place of {name}"));
                return self.code(qr, says.as_deref().unwrap_or(SCAN), place);
            }
            Face::Hint(qr) => return self.code(qr, ALLOW, place),
            Face::None | Face::Coming | Face::Over | Face::Paired { .. } | Face::Trouble(_) => {}
        }
        let pixel = high * OCTOPUS / measure(HIGH);
        let pose = Pose {
            mood: Mood::Ready,
            ink: config.letters,
            time: if config.monster_moves {
                self.scene.time
            } else {
                Duration::ZERO
            },
        };
        let spot = Spot {
            at: [
                left + (wide - pixel * measure(WIDE)) / 2.0,
                top + high * 0.14,
            ],
            pixel,
            alpha: 255,
            paint: Paint::Always,
        };
        draw(&pose, spot, &mut self.quads);
        let [first, second] = words(face);
        self.centred(first, (high * 0.56, high * FIRST), Ink::Bright, place)?;
        self.centred(second, (high * 0.72, high * SECOND), Ink::Own, place)
    }

    /// The code on its white ground, each module a whole number of pixels, and what to do with it.
    fn code(&mut self, qr: &Qr, says: &str, place: [f32; 4]) -> Result<(), Full> {
        let [left, top, wide, high] = place;
        let all = qr.side + 2 * QUIET;
        let module = floor(high * SHARE / measure(all));
        if module < LEAST {
            let says = "Make the drum larger: Cmd +";
            return self.centred(says, (high * 0.45, high * FIRST), Ink::Bright, place);
        }
        let module = measure(module);
        let size = module * measure(all);
        let from = [
            (left + (wide - size) / 2.0).round(),
            (top + high * ABOVE).round(),
        ];
        let ground = [from[0], from[1], size, size];
        // A light of its own would blur the edges of the modules.
        let ground = Quad::plain(ground, Colour::WHITE, u8::MAX, Paint::Always).dull();
        self.quads.push(ground);
        for [column, row, long] in qr.runs() {
            let run = [
                from[0] + measure(column + QUIET) * module,
                from[1] + measure(row + QUIET) * module,
                measure(long) * module,
                module,
            ];
            let dark = Quad::plain(run, Colour::BLACK, u8::MAX, Paint::Always).dull();
            self.quads.push(dark);
        }
        let below = from[1] - top + size;
        let line = high * SECOND;
        let at = below + (high - below - line) / 2.0;
        self.centred(says, (at, line), Ink::Own, place)
    }

    /// A line in the middle of a card, so far below its top and so high; what has no room is cut.
    fn centred(
        &mut self,
        text: &str,
        (at, high): (f32, f32),
        ink: Ink,
        [left, top, wide, _]: [f32; 4],
    ) -> Result<(), Full> {
        let cell = self.scene.own.cell;
        let letter = cell[0] * high / cell[1].max(1.0);
        let text = shortened(
            text.to_owned(),
            floor(wide / letter.max(1.0)).saturating_sub(4),
        );
        let taken = measure(crate::front::width(&text)) * letter;
        let line = Line {
            text,
            high,
            at: [(wide - taken) / 2.0, at],
            ink,
        };
        self.sized(&line, [left, top], self.scene.config.letters)
    }
}
