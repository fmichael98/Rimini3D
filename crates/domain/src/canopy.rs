//! The roof of a platform: a slab on a single row of piers down its middle,
//! reaching out over the edges on both sides (or against a wall on one of
//! them); or, where buses stop, on a row of thin posts along its back, each
//! with an arm that reaches out over who waits. The eaves of a warehouse
//! are one too: no piers at all, only the arms that come out of its wall,
//! and a slab that slopes as the roof does.
//!
//! A canopy nobody looked at stands on a post at every corner
//! ([`crate::stops::posts`]). One somebody measured says how large its
//! piers are, how far apart they stand and how thick its slab is; where
//! each pier stands is worked out here, once, for who draws them and for
//! who bumps into them.

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;
use crate::shape::Polygon;

/// The limits of a pier: how long along the canopy, how thick across it.
const PIER: (f32, f32) = (0.1, 3.0);
/// The limits of the distance from the middle of a pier to that of the next.
const PITCH: (f32, f32) = (1.0, 20.0);
/// The steepest slab: a metre down for each metre.
const STEEPEST: f32 = 1.0;
/// The thickest slab, and the deepest beam.
const THICKEST: f32 = 2.0;
/// Under a beam there is room for a head and a hat.
const LOWEST_BEAM: f32 = 2.2;

/// The measures of a canopy on piers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanopySpec {
    /// A pier: how long along the canopy, how thick across it. Nothing
    /// where the roof hangs from a wall.
    pub pier: Option<(f32, f32)>,
    /// From the middle of a pier to that of the next.
    pub pitch: f32,
    /// How thick the slab is, at its edge.
    pub slab: f32,
    /// The beam along the heads of the piers, under the slab: how wide, how
    /// deep. Nothing where the piers go up to the slab.
    pub beam: Option<(f32, f32)>,
    /// How far from the middle of the roof the row stands, and which way.
    pub aside: Vec2,
    /// The arm over each pier, under the slab, from edge to edge of the
    /// roof: how wide, how deep.
    pub arm: Option<(f32, f32)>,
    /// How the slab slopes: the way it goes down, as long as it goes down
    /// for each metre.
    pub fall: Vec2,
    /// What the piers are made of.
    pub make: Make,
    /// The colour of the piers, of the beam where it is of steel too.
    pub colour: Option<Colour>,
    /// The colour of the edge of the slab, where a flashing covers it.
    pub edge: Option<Colour>,
}

/// What the piers of a canopy are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Make {
    /// Concrete faced with slabs of stone.
    #[default]
    Stone,
    /// Painted steel, and so are the beam and the arms.
    Steel,
}

/// Why some measures are not those of a canopy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CanopyError {
    /// A pier too thin or too large, or piers that would touch.
    #[error("the piers of a canopy are thin, huge, or have no room between them")]
    Piers,
    /// The slab or the beam is nothing, or hangs into the heads.
    #[error("the slab and the beam of a canopy leave no room to walk under them")]
    Slab,
    /// The row of piers is not under the roof.
    #[error("the piers of a canopy stand outside of it")]
    Outside,
    /// Neither piers nor arms: nothing would hold it up.
    #[error("a canopy needs piers under it or arms that come out of a wall")]
    Nothing,
}

/// A canopy on a row of piers, with the place of each.
#[derive(Debug, Clone, PartialEq)]
pub struct Canopy {
    spec: CanopySpec,
    middle: Vec2,
    along: Vec2,
    feet: Vec<Vec2>,
    arms: Vec<(Vec2, Vec2)>,
}

/// The stone of piers nobody said the colour of: travertine.
pub const TRAVERTINE: Colour = Colour([203, 194, 176]);

impl Canopy {
    /// Checks the measures and puts the piers in a row down the middle of
    /// the roof, as many as fit at about their distance, half of it from
    /// either end. `underside` is how high the underside of the slab is.
    pub fn new(spec: CanopySpec, outline: &Polygon, underside: f32) -> Result<Self, CanopyError> {
        let within = |value: f32, (low, high): (f32, f32)| (low..=high).contains(&value);
        let stands = spec.pier.is_none_or(|(long, thick)| {
            within(long, PIER) && within(thick, PIER) && spec.pitch > long + 0.5
        });
        if !within(spec.pitch, PITCH) || !stands {
            return Err(CanopyError::Piers);
        }
        if spec.pier.is_none() && spec.arm.is_none() {
            return Err(CanopyError::Nothing);
        }
        let bars = [spec.beam, spec.arm];
        let deep = bars
            .iter()
            .flatten()
            .fold(0.0, |most: f32, (_, deep)| most.max(*deep));
        let wide = bars.iter().flatten().all(|(wide, _)| within(*wide, PIER));
        let thin = within(spec.slab, (0.05, THICKEST)) && within(deep, (0.0, THICKEST));
        // Never NaN: a comparison with it is false.
        let sloped = spec.fall.length() <= STEEPEST;
        let shape = outline.oriented_box();
        let lowest = underside - deep - spec.fall.perp_dot(shape.axis).abs() * shape.half_width;
        if !thin || !wide || !sloped || lowest < LOWEST_BEAM {
            return Err(CanopyError::Slab);
        }
        let length = shape.half_length * 2.0;
        let count = (length / spec.pitch).round().max(1.0);
        let arms: Vec<(Vec2, Vec2)> = (0..count as u32)
            .filter_map(|index| {
                let at = (index as f32 + 0.5) * (length / count) - shape.half_length;
                outline.crossed(shape.centre + shape.axis * at, shape.axis)
            })
            .collect();
        let feet: Vec<Vec2> = arms
            .iter()
            .filter(|_| spec.pier.is_some())
            .map(|(right, left)| right.midpoint(*left) + spec.aside)
            .collect();
        if !spec.aside.is_finite() || !feet.iter().all(|foot| outline.contains(*foot)) {
            return Err(CanopyError::Outside);
        }
        Ok(Self {
            spec,
            middle: shape.centre,
            along: shape.axis,
            feet,
            arms,
        })
    }

    /// The middle of the foot of each pier, from one end to the other.
    pub fn feet(&self) -> &[Vec2] {
        &self.feet
    }

    /// The unit direction the row runs in.
    pub fn along(&self) -> Vec2 {
        self.along
    }

    /// A pier: how long along the row, how thick across it; none where the
    /// roof hangs from a wall.
    pub fn pier(&self) -> Option<(f32, f32)> {
        self.spec.pier
    }

    /// How much lower than in its middle the slab is at a place.
    pub fn drop_at(&self, place: Vec2) -> f32 {
        (place - self.middle).dot(self.spec.fall)
    }

    /// How thick the slab is.
    pub fn slab(&self) -> f32 {
        self.spec.slab
    }

    /// The beam under the slab: how wide, how deep.
    pub fn beam(&self) -> Option<(f32, f32)> {
        self.spec.beam
    }

    /// The arm over each pier: how wide, how deep.
    pub fn arm(&self) -> Option<(f32, f32)> {
        self.spec.arm
    }

    /// Where each arm starts and ends; none where the piers have none.
    pub fn arms(&self) -> &[(Vec2, Vec2)] {
        self.spec.arm.map_or(&[], |_| &self.arms)
    }

    /// What the piers are made of.
    pub fn make(&self) -> Make {
        self.spec.make
    }

    /// The colour of the edge of the slab, if somebody saw one.
    pub fn edge(&self) -> Option<Colour> {
        self.spec.edge
    }

    /// The colour of the piers.
    pub fn colour(&self) -> Colour {
        self.spec.colour.unwrap_or(TRAVERTINE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: CanopySpec = CanopySpec {
        pier: Some((1.0, 0.45)),
        pitch: 4.8,
        slab: 0.4,
        beam: Some((0.6, 0.45)),
        aside: Vec2::ZERO,
        arm: None,
        fall: Vec2::ZERO,
        make: Make::Stone,
        colour: None,
        edge: None,
    };

    fn roof() -> Polygon {
        // Forty-eight metres by eight, with a cut corner at one end.
        let drawn = [(0.0, 0.0), (48.0, 0.0), (48.0, 8.0), (4.0, 8.0), (0.0, 4.0)];
        Polygon::new(drawn.map(|(x, y)| Vec2::new(x, y))).expect("a roof")
    }

    #[test]
    fn the_piers_stand_in_a_row_down_the_middle_of_the_roof() {
        let canopy = Canopy::new(SPEC, &roof(), 4.0).expect("a canopy");
        assert_eq!(canopy.feet().len(), 10);
        for pair in canopy.feet().windows(2).skip(1) {
            assert!((pair[0].distance(pair[1]) - 4.8).abs() < 1e-3);
        }
        // Half a distance from the ends, and half way across; where the
        // roof is narrower, in the middle of what there is.
        let xs = canopy.feet().iter().map(|foot| foot.x);
        assert!((xs.fold(f32::INFINITY, f32::min) - 2.4).abs() < 1e-3);
        let far = canopy.feet().iter().filter(|foot| foot.x > 5.0);
        assert!(far.into_iter().all(|foot| (foot.y - 4.0).abs() < 1e-3));
        assert!(canopy.feet().iter().any(|foot| (foot.y - 3.2).abs() < 1e-3));
    }

    #[test]
    fn posts_along_the_back_carry_an_arm_each_from_edge_to_edge() {
        let spec = CanopySpec {
            pier: Some((0.1, 0.1)),
            pitch: 1.4,
            beam: None,
            // Less than half its narrower end, where a corner is cut.
            aside: Vec2::new(0.0, 2.0),
            arm: Some((0.1, 0.3)),
            make: Make::Steel,
            ..SPEC
        };
        let canopy = Canopy::new(spec, &roof(), 3.0).expect("a canopy");
        let arms = canopy.arms();
        assert_eq!((canopy.feet().len(), arms.len()), (34, 34));
        for (foot, (from, to)) in canopy.feet().iter().zip(arms) {
            assert!((foot.x - from.x).abs() < 1e-3 && (to.x - from.x).abs() < 1e-3);
            assert!(from.y.min(to.y) < 0.01, "from the front edge");
        }
        // Behind the roof they carry nothing.
        let aside = Vec2::new(0.0, 5.0);
        let outside = Canopy::new(CanopySpec { aside, ..spec }, &roof(), 3.0);
        assert_eq!(outside, Err(CanopyError::Outside));
        // An arm needs room under it as a beam does.
        let arm = Some((0.1, 1.0));
        let low = Canopy::new(CanopySpec { arm, ..spec }, &roof(), 3.0);
        assert_eq!(low, Err(CanopyError::Slab));
    }

    #[test]
    fn eaves_hang_from_their_wall_and_slope_away_from_it() {
        let eaves = CanopySpec {
            pier: None,
            beam: None,
            arm: Some((0.3, 0.4)),
            fall: Vec2::new(0.0, -0.3),
            ..SPEC
        };
        let canopy = Canopy::new(eaves, &roof(), 5.0).expect("the eaves");
        assert!(canopy.feet().is_empty() && canopy.pier().is_none());
        assert_eq!(canopy.arms().len(), 10);
        // Eight metres across: 1.2 m lower at one side than in the middle.
        assert!((canopy.drop_at(Vec2::new(20.0, 0.0)) - 1.2).abs() < 1e-3);
        assert!((canopy.drop_at(Vec2::new(20.0, 8.0)) + 1.2).abs() < 1e-3);
        // The lowest side has to leave room for a head.
        assert_eq!(Canopy::new(eaves, &roof(), 3.6), Err(CanopyError::Slab));
        let floating = CanopySpec { arm: None, ..eaves };
        assert_eq!(
            Canopy::new(floating, &roof(), 5.0),
            Err(CanopyError::Nothing)
        );
    }

    #[test]
    fn measures_that_leave_no_room_are_not_those_of_a_canopy() {
        let with = |change: &dyn Fn(&mut CanopySpec)| {
            let mut spec = SPEC;
            change(&mut spec);
            Canopy::new(spec, &roof(), 4.0)
        };
        assert_eq!(with(&|spec| spec.pitch = 1.2), Err(CanopyError::Piers));
        assert_eq!(
            with(&|spec| spec.pier = Some((1.0, 0.0))),
            Err(CanopyError::Piers)
        );
        assert_eq!(with(&|spec| spec.slab = 0.0), Err(CanopyError::Slab));
        let deep = with(&|spec| spec.beam = Some((0.6, 1.9)));
        assert_eq!(deep, Err(CanopyError::Slab));
        assert!(with(&|spec| spec.beam = None).is_ok());
    }
}
