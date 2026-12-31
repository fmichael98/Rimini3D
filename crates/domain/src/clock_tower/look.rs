//! What somebody saw of a plain tower for bells: a shaft of brick, a cell
//! open in an arch on each side, a flat block of stone on top.

use crate::city::Colour;

/// The least wall at the two sides of an arch of the cell, and over it, in
/// metres.
const LEFT_OF_WALL: f32 = 0.2;
/// The highest cross, in metres.
const HIGHEST_CROSS: f32 = 6.0;

/// A tower for bells as it was seen. Its parts end where
/// [`ClockTower::levels`](super::ClockTower::levels) says: the shaft at the
/// sill of the cell, the belfry at the top of the cornice over it. Heights
/// are from the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct BellTowerLook {
    /// The arch of the cell on each side: how wide, and how high its crown.
    pub arch: (f32, f32),
    /// The dial of the clock, on the face that looks where the tower does:
    /// how high its middle is, and its radius.
    pub dial: Option<(f32, f32)>,
    /// The slits in that face: how high the middle, how wide, how tall.
    pub slits: Vec<(f32, f32, f32)>,
    /// How wide the block of stone on top is.
    pub cap: f32,
    /// How high the cross on it is; none if nothing.
    pub cross: f32,
    /// The colour of its bricks.
    pub colour: Colour,
}

impl BellTowerLook {
    /// What does not fit, if something does not, in a tower `side` metres
    /// wide whose parts end at `levels`.
    pub(super) fn problem(&self, side: f32, levels: [f32; 4]) -> Option<&'static str> {
        let [base, sill, belfry, _] = levels;
        let (wide, crown) = self.arch;
        if !(wide > 0.3 && wide <= side - 2.0 * LEFT_OF_WALL) {
            return Some("the cell has no room for its arches");
        }
        if !(crown - wide * 0.5 > sill && crown <= belfry - LEFT_OF_WALL) {
            return Some("the arches of the cell are not in it");
        }
        let on_the_shaft = |middle: f32, half: f32, tall: f32| {
            half > 0.0 && half * 2.0 < side && middle - tall > base && middle + tall < sill
        };
        let dial = self
            .dial
            .is_none_or(|(at, radius)| on_the_shaft(at, radius, radius));
        let slit = |&(at, wide, tall): &(f32, f32, f32)| {
            tall > 0.0 && on_the_shaft(at, wide * 0.5, tall * 0.5)
        };
        if !dial || !self.slits.iter().all(slit) {
            return Some("what is on the shaft of the tower is not on it");
        }
        let top = self.cap > 0.0 && self.cap <= side + 1.0;
        if !top || !(0.0..=HIGHEST_CROSS).contains(&self.cross) {
            return Some("the top of the tower is not one");
        }
        None
    }
}
