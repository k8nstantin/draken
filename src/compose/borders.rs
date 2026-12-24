//! What lies between the splits: thin lines, the fire around the selected one, and a red line around one that calls.

use std::time::Duration;

use super::{Composer, View};
use crate::fire::{Hearth, fire, outline};
use crate::frame::{Paint, Quad};
use crate::theme::Colour;
use crate::units::{wave, whole};

/// The moment at which fire that does not move stands still.
const STILL: Duration = Duration::from_millis(900); // constant: one with flames on every side
/// How dark the lines are in the window with the keys, and in one behind it. constant: the look of the lines.
const DARK: [f32; 2] = [0.45, 0.75];
/// What a radian of the red line's blinking takes in milliseconds: it blinks every 1.6 seconds.
const BLINK: f64 = 255.0; // constant: slow enough to be calm, and still seen from the side

impl Composer<'_> {
    /// Everything between the splits; nothing in a window that is not split.
    pub(super) fn borders(&mut self) {
        let scene = self.scene;
        if !scene.split {
            return;
        }
        let views: Vec<&View<'_>> = scene
            .places
            .iter()
            .filter_map(|place| scene.views.iter().find(|view| view.number == place.number))
            .collect();
        let [in_front, behind] = DARK;
        let dark = if scene.in_front { in_front } else { behind };
        for view in views.iter().take(views.len().saturating_sub(1)) {
            let [left, top, width, height] = scene.layout.hearth(&view.room);
            let thin = scene.layout.scale;
            let line = [left + width - thin / 2.0, top, thin, height];
            let ink = view.letters.toward(Colour::BLACK, dark);
            self.quads.push(Quad::plain(line, ink, 255, Paint::Always));
        }
        for view in &views {
            if view.calls {
                self.call(view);
            } else if scene.selected == Some(view.number) && scene.in_front {
                self.hearth(view);
            }
        }
    }

    /// The bars of the terminals that are scrolled back.
    pub(super) fn bars(&mut self) {
        let scene = self.scene;
        for view in &scene.views {
            let back = view.screen.scrolled_back;
            if back > 0 && (scene.split || scene.selected == Some(view.number)) {
                let place = scene.layout.bar(&view.room, view.screen.held).place(back);
                let bar = Quad::plain(place, view.letters, 150, Paint::Always);
                self.quads.push(bar);
            }
        }
    }

    /// Whether anything moves by itself now.
    fn moves(&self) -> bool {
        self.scene.config.monster_moves && self.scene.in_front
    }

    /// The fire around a split, or a plain line where no fire is wanted.
    fn hearth(&mut self, view: &View<'_>) {
        let (layout, config) = (self.scene.layout, self.scene.config);
        let hearth = Hearth {
            place: layout.hearth(&view.room),
            room: layout.margin(),
            width: config.fire_width * layout.scale,
            scale: layout.scale,
            ink: view.letters,
        };
        if config.fire_width > 0.0 {
            let time = if self.moves() { self.scene.time } else { STILL };
            fire(hearth, time, &mut self.quads);
        } else {
            let thin = layout.scale;
            outline(hearth.place, thin, view.letters, 255, &mut self.quads);
        }
    }

    /// The red line around a split whose agent needs the operator.
    fn call(&mut self, view: &View<'_>) {
        let layout = self.scene.layout;
        let light = if self.moves() {
            0.6 + 0.4 * wave(self.scene.time, BLINK)
        } else {
            1.0
        };
        let alpha = u8::try_from(whole(255.0 * light)).unwrap_or(u8::MAX);
        let place = layout.hearth(&view.room);
        let thin = 2.0 * layout.scale;
        outline(place, thin, Colour::ALARM, alpha, &mut self.quads);
    }
}
