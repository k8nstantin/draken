//! The monster at the prompt, the sign after it, and the letters it eats.

use std::time::Duration;

use super::{Composer, View};
use crate::cells::Cells;
use crate::config::{Kind, Sign};
use crate::frame::Paint;
use crate::monster::{Pose, Spot, chomp_colour, draw};
use crate::mood::Mood;
use crate::prompt::{Apart, CELLS, ROWS};
use crate::sign::runes;
use crate::sprites::{HIGH, WIDE};
use crate::store::Full;
use crate::theme::Colour;
use crate::units::{cycle, measure};

/// How solid the monsters and signs of prompts gone by are. constant: the look of the prompts
const FAINT: u8 = 70;

/// How a monster and its sign are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shown {
    /// As its terminal feels.
    Alive,
    /// Asleep and still: its prompt is gone by.
    Asleep,
}

impl Composer<'_> {
    /// Whether the arrows run into the monster now.
    fn flows(&self, view: &View<'_>) -> bool {
        view.mood == Mood::Working && self.scene.config.monster_moves
    }

    /// Which arrows are not drawn as letters. `live` is the monster of the prompt in use.
    pub(super) fn apart(&self, view: &View<'_>, live: Option<(usize, usize)>) -> Apart {
        let runs = view.mood == Mood::Working;
        match self.scene.config.sign {
            // A command runs, but nothing may move: its arrows stand still.
            Sign::Code if runs && !self.flows(view) => Apart::AllBut(live),
            Sign::Code => Apart::AllBut(None),
            Sign::Arrows if self.flows(view) => live.map_or(Apart::None, Apart::Only),
            Sign::Arrows => Apart::None,
        }
    }

    /// The monsters of all prompts on a screen, and what stands in the place of their arrows.
    pub(super) fn prompts(
        &mut self,
        view: &View<'_>,
        cells: &Cells,
        live: Option<(usize, usize)>,
    ) -> Result<(), Full> {
        for mark in &cells.marks {
            self.monster_at_prompt(view, *mark, live);
        }
        let live = live.map(|(column, row)| (column + CELLS, row));
        for arrows in &cells.arrows {
            if live != Some(*arrows) {
                self.sign(view, *arrows, Shown::Asleep)?;
            } else if self.flows(view) {
                self.chomp(view, *arrows)?;
            } else {
                self.sign(view, *arrows, Shown::Alive)?;
            }
        }
        Ok(())
    }

    pub(super) fn pose(&self, view: &View<'_>, shown: Shown) -> Pose {
        let alive = shown == Shown::Alive;
        let moves = alive && self.scene.config.monster_moves;
        // Each monster has its own rhythm, so that they do not blink together.
        let time = self.scene.time + Duration::from_millis(u64::from(view.number) * 731); // constant: any odd time
        Pose {
            kind: view.kind,
            mood: if alive { view.mood } else { Mood::Asleep },
            ink: view.letters,
            time: if moves { time } else { Duration::from_secs(5) }, // constant: a moment with open eyes
            since_key: view.since_key,
            before: view.before.filter(|_| moves),
        }
    }

    /// The monster of a prompt. That of the prompt in use lives; those of prompts gone by are asleep and faint.
    fn monster_at_prompt(
        &mut self,
        view: &View<'_>,
        prompt: (usize, usize),
        in_use: Option<(usize, usize)>,
    ) {
        let (column, row) = prompt;
        let Some(above) = (row + 1).checked_sub(ROWS) else {
            return;
        };
        let grid = view.room.grid;
        let [cell_width, cell_height] = grid.cell;
        let room = [measure(CELLS) * cell_width, measure(ROWS) * cell_height];
        let pixel = (room[1] / measure(HIGH)).min(room[0] * 0.9 / measure(WIDE)) * 0.95;
        let [x, y] = grid.at(column, above);
        let at = [
            x + (room[0] - pixel * measure(WIDE)) / 2.0 - cell_width * 0.2,
            y + room[1] - pixel * measure(HIGH),
        ];
        let alive = in_use == Some(prompt);
        let pose = if alive {
            self.pose(view, Shown::Alive)
        } else {
            Pose {
                time: Duration::ZERO,
                ..self.pose(view, Shown::Asleep)
            }
        };
        draw(
            &pose,
            Spot {
                at,
                pixel,
                alpha: if alive { 255 } else { FAINT },
                paint: Paint::Solid,
            },
            &mut self.quads,
        );
    }

    /// The sign in the place of the arrows that begin in this cell.
    fn sign(
        &mut self,
        view: &View<'_>,
        (column, row): (usize, usize),
        shown: Shown,
    ) -> Result<(), Full> {
        let pose = self.pose(view, shown);
        let solid = match shown {
            Shown::Alive => 1.0,
            Shown::Asleep => f32::from(FAINT) / 255.0,
        };
        let grid = view.room.grid;
        for (place, rune) in runes(pose.mood, pose.time, pose.ink)
            .into_iter()
            .enumerate()
        {
            // The paint of the rain mirrors a letter, but does not follow the level of the letters by itself.
            let (alpha, paint) = if rune.mirrored {
                (solid * view.letters_level, Paint::Rain)
            } else {
                (solid, Paint::Letter)
            };
            let at = grid.at(column + place, row);
            self.letter(rune.char, at, view.print.cut, (rune.ink, alpha, paint))?;
        }
        Ok(())
    }

    /// The `>>>` that run into the monster while a command runs; the Dragon breathes them out as fire.
    fn chomp(&mut self, view: &View<'_>, (column, row): (usize, usize)) -> Result<(), Full> {
        let fire = view.kind == Kind::Dragon;
        let part = cycle(self.scene.time, if fire { 70.0 } else { 90.0 } * 2.0);
        let [x, y] = view.room.grid.at(column, row);
        for place in 0..4 {
            let along = if fire {
                measure(place) - 1.0 + part
            } else {
                measure(place) - part
            };
            let alpha = (along + 1.0).min(3.0 - along).clamp(0.0, 1.0);
            let colour = chomp_colour(
                view.kind,
                place,
                self.scene.time,
                view.letters.toward(Colour::WHITE, 0.35),
            );
            let at = [x + along * view.room.grid.cell[0], y];
            self.letter('>', at, view.print.cut, (colour, alpha, Paint::Letter))?;
        }
        Ok(())
    }
}
