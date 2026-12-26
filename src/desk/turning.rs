//! The drum (to come).
use super::Desk;
use crate::keys::Mods;
use crate::stack::Number;
use std::time::Instant;
impl Desk {
    pub(super) fn turn_place(&mut self, _now: Instant) {}
    pub(super) fn turn_terminals(&mut self, _now: Instant) {}
    pub(super) fn turn_by_click(&mut self, _number: Number, _now: Instant) {}
    pub(super) fn turned_drum(&mut self, _pixels: f32, _mods: Mods, _now: Instant) -> bool {
        false
    }
}
