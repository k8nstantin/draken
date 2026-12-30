//! The drum that the operator calls for, on the desk: what opens it, the mouse on it, and what is taken from it.

use std::time::Instant;

use tracing::info;

use super::moving::{Away, Began};
use super::pointer::Holding;
use super::turning::Open;
use super::{Desk, Order};
use crate::flight::Begins;
use crate::front::NOT_A_TERMINAL;
use crate::mouse::Button;
use crate::spin::{Arrows, Bar, EMPTY, HELD, HELP, Hit, On, PHONE, Picture, arrows, hit};
use crate::stack::Number;
use crate::turn::{Drum, Hold, Shows, Through};

/// How far the mouse moves before it drags the drum, in points. constant: a hand that clicks moves less.
const DRAGS: f32 = 4.0;

/// The mouse while its button is down on a picture of the called drum.
pub(super) struct Pressed {
    /// What it went down on.
    on: Shows,
    /// Where the drum was moved to last, in pixels: where the button went down, until the drum is dragged.
    last: [f32; 2],
    /// Whether it has moved far enough to drag the drum.
    drags: bool,
}

impl Desk {
    /// Opens the called drum: the front in the middle, every terminal of the list after it, flying in to the middle of
    /// the screen from a place that chance picks.
    pub(super) fn call_drum(&mut self, now: Instant) {
        let ring = (Through::Terminals, self.ring_with_front());
        let Some(mut drum) = Drum::open(ring, Shows::Front, Hold::Open, now) else {
            return;
        };
        drum.fly(Begins::by((self.ways.chance)()), now);
        self.mouse_left();
        self.over.changed = true;
        let open = Open::new(drum, self.middle_of_screen());
        self.over.open(open);
    }

    /// The called drum by its key. Not while something covers the terminals or the mouse holds something.
    pub(super) fn call_drum_by_key(&mut self, now: Instant) {
        self.close_menu();
        if !self.covered() && self.pointer.holding == Holding::Nothing {
            // With all hidden it is the call that the Dock makes: leaving it sends Draken out of sight again.
            if self.among.away == Away::Hidden {
                self.among.away = Away::Called;
            }
            self.call_drum(now);
        }
    }

    /// The icon in the Dock was clicked while this window is in front: the called drum, as its key brings it. A drum
    /// that is open stays as it is. With all hidden nothing opens here: the keys that the Mac gives back bring it.
    pub fn dock_clicked(&mut self, now: Instant) {
        if self.over.drum.is_none() && self.among.away == Away::No {
            self.call_drum_by_key(now);
        }
    }

    /// Draken begins with the called drum and no terminal: the window shows nothing until one is asked for.
    pub(super) fn begin_with_drum(&mut self, now: Instant) {
        info!("Draken begins with its drum and no terminal");
        self.among.began = Began::Yes;
        self.among.away = Away::Called;
        self.call_drum(now);
    }

    /// This window shows nothing more, and the called drum is open over it: one that is open stays as it is, and else
    /// it opens as at the start of Draken. Leaving it sends Draken out of sight.
    pub fn stay_with_drum(&mut self, now: Instant) {
        info!("the window shows nothing, and the called drum stays");
        self.close_menu();
        self.among.away = Away::Called;
        self.among.began = Began::Yes;
        if !self.drum().is_some_and(Drum::is_called) {
            self.close_drum(now);
            self.call_drum(now);
        }
        self.over.changed = true;
        self.paint(now);
    }

    /// The middle of the screen, in points.
    pub(super) fn middle_of_screen(&self) -> [f32; 2] {
        let [left, top, wide, high] = self.screen();
        [left + wide / 2.0, top + high / 2.0]
    }

    /// The arrows beside the called drum once it has flown in, in pixels of the window over the screen. It always has
    /// them: an outline stands behind the front even when no terminal does.
    pub(super) fn arrows(&self, now: Instant) -> Option<[Arrows; 2]> {
        let drum = self.drum()?;
        let rests = drum.is_called() && drum.count() > 1 && !drum.flies(now);
        rests.then(|| {
            let on = On {
                size: self.stage().screen,
                cell: self.own.cell,
                scale: self.layout.scale,
            };
            arrows(self.in_middle(drum), on)
        })
    }

    /// The picture in the middle of a drum that rests, in pixels of the window over the screen.
    fn in_middle(&self, drum: &Drum) -> Picture {
        let stage = self.stage();
        Picture {
            middle: drum.rests(&stage),
            size: drum.size(&stage),
        }
    }

    /// The bar of the drum: what Draken has to say for as long as it says it, and else what can be done now. While the
    /// drum flies in there is no help yet.
    pub(super) fn bar_of_drum(&self, now: Instant) -> Option<Bar<'_>> {
        let drum = self.drum()?;
        let help = || {
            if drum.is_held() {
                Some(HELD)
            } else if drum.flies(now) {
                None
            } else if matches!(drum.chosen(), Some(Shows::Empty(_))) {
                Some(EMPTY)
            } else if drum.chosen() == Some(Shows::Phone) {
                Some(PHONE)
            } else {
                Some(HELP)
            }
        };
        Some(Bar {
            says: self.notice().or_else(help)?,
            beside: self.in_middle(drum),
        })
    }

    /// A button went down on the called drum, at a point in pixels. The left one: an arrow turns it, the words between
    /// the arrows do nothing, a picture is held for a click or a drag. The right one opens the menu on a picture, and
    /// does nothing on an arrow and on the words. Beside all of them the drum closes, but not while its card shows a
    /// code: the operator is about to scan it. A press on a drum that spins ends that where it leads to.
    pub(super) fn press_on_called(&mut self, at: [f32; 2], button: Button, now: Instant) {
        let (stage, both) = (self.stage(), self.arrows(now));
        let keeps = self.keeps_drum();
        let Some(open) = &mut self.over.drum else {
            return;
        };
        if open.drum.end_spin(now) {
            self.over.changed = true;
            return;
        }
        let spin = both.and_then(|both| hit(&both, at));
        let on = open.drum.at(at, &stage, now);
        match (spin, on) {
            (None, Some(on)) if button == Button::Right => self.open_menu_on_drum(on, at),
            (Some(_), _) | (None, Some(_)) if button != Button::Left => {}
            (Some(Hit::Words), _) => {}
            (Some(Hit::Arrow(spin)), _) => {
                open.drum.step(spin.by(), now);
                self.last_input = now;
                self.over.changed = true;
            }
            (None, Some(on)) => {
                open.pressed = Some(Pressed {
                    on,
                    last: at,
                    drags: false,
                });
            }
            (None, None) if keeps => {}
            (None, None) => self.close_drum(now),
        }
    }

    /// The mouse moved in the window over the screen, to a point in pixels: a sheet over the drum takes it first, and
    /// with the button down on a picture and more than a few points away, it drags the called drum.
    pub fn over_moved(&mut self, at: [f32; 2], now: Instant) {
        if self.over.drum.is_some() && self.moved_on_sheet(at, now) {
            return;
        }
        let scale = self.layout.scale;
        let [left, top, wide, high] = self.screen();
        let Some(open) = &mut self.over.drum else {
            return;
        };
        let Some(pressed) = &mut open.pressed else {
            return;
        };
        let moved = [at[0] - pressed.last[0], at[1] - pressed.last[1]].map(|far| far / scale);
        pressed.drags |= moved[0].hypot(moved[1]) > DRAGS;
        if pressed.drags {
            pressed.last = at;
            open.middle = [
                (open.middle[0] + moved[0]).clamp(left, left + wide),
                (open.middle[1] + moved[1]).clamp(top, top + high),
            ];
            self.over.changed = true;
        }
    }

    /// The left button came up in the window over the screen: a picture of the called drum that was not dragged is
    /// taken.
    pub fn over_released(&mut self, button: Button, now: Instant) {
        if button != Button::Left {
            return;
        }
        self.let_go_of_slider();
        let open = self.over.drum.as_mut();
        let pressed = open.and_then(|open| open.pressed.take());
        if let Some(Pressed {
            on, drags: false, ..
        }) = pressed
        {
            self.take_called(on, now);
        }
    }

    /// Takes what a picture of the called drum shows. The front is no terminal: it makes one when the list has none, and
    /// else stays where it is. An outline becomes a terminal, where Cmd T on this drum puts one.
    pub(super) fn take_called(&mut self, shows: Shows, now: Instant) {
        self.last_input = now;
        match shows {
            Shows::Front if self.clusters.is_empty() && self.is_alone() => {
                self.open_after_away(now);
            }
            Shows::Empty(_) => self.open_after_away(now),
            Shows::Front => self.say(NOT_A_TERMINAL, now),
            Shows::Phone => self.take_phone(),
            Shows::Terminal(root) => {
                self.close_drum(now);
                self.show_root(root);
            }
        }
    }

    /// Shows a main terminal of the list and hides no other one: here when all are hidden or it is the one of this
    /// window, else wherever it is, or in a window of its own.
    fn show_root(&mut self, root: Number) {
        if self.has(root) && (self.is_away() || self.shows_root() == Some(root)) {
            self.take_root(root);
        } else {
            self.orders.push(Order::Show(root));
        }
    }
}
