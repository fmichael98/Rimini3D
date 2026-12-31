//! What somebody measured of a clock tower that stands over its loggia, part
//! by part.

use crate::shape::Polygon;

/// The thinnest and the thickest front wall of a loggia, in metres.
const THICK: (f32, f32) = (0.2, 1.5);
/// The least wall between an arch and what is beside it, in metres.
const LEFT_OF_WALL: f32 = 0.1;

/// A clock tower over its loggia, measured. Heights are from the ground at
/// the middle of the tower, widths along the face with the dials.
#[derive(Debug, Clone, PartialEq)]
pub struct TowerSurvey {
    /// How wide each of the two arches of the loggia is.
    pub arch: f32,
    /// How far from the middle of the tower the middle of each arch is.
    pub apart: f32,
    /// Where the arches spring; they are half circles.
    pub springing: f32,
    /// How thick the front wall of the loggia is: behind it one goes on into
    /// the porticoes at its two sides, around the foot of the tower.
    pub thick: f32,
    /// How high the plinth of the loggia is.
    pub plinth: f32,
    /// Where the balustrade over the loggia ends.
    pub parapet: f32,
    /// The block of stone the brick stands on: how wide, and where its
    /// cornice ends.
    pub pedestal: (f32, f32),
    /// Where the brick starts.
    pub brick: f32,
    /// Where the stone course half-way up the shaft ends.
    pub belt: f32,
    /// The dials, from the lowest: the height of the middle and the radius.
    pub dials: Vec<(f32, f32)>,
    /// The openings of the cell of the bells: how wide each is, and where
    /// its arch springs.
    pub bells: (f32, f32),
    /// The stone on top of the spire: how wide it is, and where it ends. What
    /// there is over it is iron.
    pub tip: (f32, f32),
}

impl TowerSurvey {
    /// What does not fit, if something does not, in a tower `side` metres
    /// wide over a loggia of `porch` metres, whose parts end at `levels`.
    pub(super) fn problem(&self, side: f32, porch: f32, levels: [f32; 4]) -> Option<&'static str> {
        let [base, shaft, belfry, top] = levels;
        let numbers = [
            self.arch,
            self.apart,
            self.springing,
            self.thick,
            self.plinth,
            self.parapet,
            self.pedestal.0,
            self.pedestal.1,
            self.brick,
            self.belt,
            self.bells.0,
            self.bells.1,
            self.tip.0,
            self.tip.1,
        ];
        let dials = self.dials.iter().flat_map(|dial| [&dial.0, &dial.1]);
        if !numbers.iter().chain(dials).all(|number| number.is_finite()) {
            return Some("every measure must be a number");
        }
        let half = self.arch * 0.5;
        if half <= 0.4
            || self.apart - half < LEFT_OF_WALL
            || self.apart + half > porch * 0.5 - LEFT_OF_WALL
            || !(THICK.0..=THICK.1.min(side)).contains(&self.thick)
        {
            return Some("the arches of the loggia do not fit in its front");
        }
        let climbs = [
            0.0,
            self.plinth,
            self.springing,
            self.springing + half,
            base,
            self.brick,
            self.belt,
            shaft,
            self.bells.1,
            self.bells.1 + self.bells.0 * 0.5,
            belfry,
            self.tip.1,
            top,
        ];
        if climbs.windows(2).any(|pair| pair[1] <= pair[0])
            || !(base..self.brick).contains(&self.pedestal.1)
            || !(base..self.brick).contains(&self.parapet)
        {
            return Some("a part of the tower ends under the one it stands on");
        }
        let fits = |&(middle, radius): &(f32, f32)| {
            radius > 0.1
                && radius < side * 0.5
                && middle - radius > self.brick
                && middle + radius < shaft
        };
        let apart = |pair: &[(f32, f32)]| pair[1].0 - pair[0].0 > pair[0].1 + pair[1].1;
        if !self.dials.iter().all(fits) || !self.dials.windows(2).all(apart) {
            return Some("the shaft has no room for its dials");
        }
        let widths = self.pedestal.0 >= side
            && self.pedestal.0 <= porch
            && self.bells.0 < side * 0.8
            && (0.2..side).contains(&self.tip.0);
        (!widths).then_some("a part of the tower is wider than the one it stands on")
    }

    /// The stretches of the front of the loggia that stand on the ground at
    /// its two ends, along the face from its middle.
    pub(super) fn ends(&self, porch: f32) -> [(f32, f32); 2] {
        let (outer, half) = (self.apart + self.arch * 0.5, porch * 0.5);
        [(-half, -outer), (outer, half)]
    }

    /// Half the width of the foot of the tower between the two arches.
    pub fn core(&self) -> f32 {
        self.apart - self.arch * 0.5
    }
}

/// A rectangle of the plan as an outline, if it is one.
pub(super) fn outline(corners: [glam::Vec2; 4]) -> Option<Polygon> {
    Polygon::new(corners).ok()
}
