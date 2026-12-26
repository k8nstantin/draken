//! What lies around the splits: thin lines, the fire around the selected one, a red line around one that calls, and the
//! part of the edge that is lit.

use std::time::Duration;

use super::{Composer, View};
use crate::fire::{Hearth, fire, outline};
use crate::frame::{Paint, Quad};
use crate::layout::grown;
use crate::theme::Colour;
use crate::units::{wave, whole};

/// The moment at which fire that does not move stands still.
const STILL: Duration = Duration::from_millis(900); // constant: one with flames on every side
/// How dark the lines are in the window with the keys, and in one behind it. constant: the look of the lines.
const DARK: [f32; 2] = [0.45, 0.75];
/// How solid the lit part of the edge is, of 255, and the bright bar along its middle. constant: the look of the light.
const LIT: [u8; 2] = [70, 235];

/// What a radian of the red line's blinking takes in milliseconds: it blinks every 1.6 seconds.
const BLINK: f64 = 255.0; // constant: slow enough to be calm, and still seen from the side

impl Composer<'_> {
    /// Everything between the splits; nothing in a window that is not split.
    pub(super) fn borders(&mut self) {
        let scene = self.scene;
        if !scene.split {
            return;
        }
        // The least there is of black, so that the glow knows also under a clear background where a terminal stands.
        let grounds = scene.views.iter().flat_map(|view| &view.site.grounds);
        self.quads
            .extend(grounds.map(|one| Quad::plain(*one, Colour::BLACK, 1, Paint::Always)));
        let [in_front, behind] = DARK;
        let dark = if scene.in_front { in_front } else { behind };
        for view in &scene.views {
            let ink = view.letters.toward(Colour::BLACK, dark);
            let line = |place| Quad::plain(place, ink, 255, Paint::Always);
            self.quads.extend(view.site.lines.iter().copied().map(line));
        }
        for view in &scene.views {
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

    /// The side or the corner of the cluster that the mouse can pull where it is.
    pub(super) fn lit(&mut self) {
        let scene = self.scene;
        let mut views = scene.views.iter();
        let front = views.find(|view| scene.selected == Some(view.number));
        let (Some(near), Some(front)) = (scene.near, front) else {
            return;
        };
        // The bar takes the middle third, and keeps as far from the ends as from the sides.
        let free = scene.layout.edge / 3.0;
        for place in scene.layout.sides(near).into_iter().flatten() {
            let [ground, bar] = LIT;
            let ground = Quad::plain(place, front.letters, ground, Paint::Always);
            let inner = grown(place, -free);
            let bar = Quad::plain(inner, front.letters, bar, Paint::Always);
            self.quads.extend([ground, bar]);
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
