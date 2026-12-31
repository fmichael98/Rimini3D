//! What a wall or a fence is made of, where somebody looked at it.
//!
//! The map says that there is a wall, and sometimes how high it is. A
//! parapet along a river that people sit on, the brick wall between two
//! houses, the railing of a boardwalk are all walls and fences, and none of
//! them looks like another: a [`BarrierMake`] is what somebody saw or
//! measured of one. A barrier with none is drawn as they usually are.

use thiserror::Error;

use crate::city::Colour;

/// The thinnest and the thickest a barrier is, in metres.
pub const THICKNESS: (f32, f32) = (0.02, 3.0);
/// The thinnest and the thickest slab on top of a wall, in metres.
pub const COPING: (f32, f32) = (0.03, 0.5);
/// The lowest and the highest end of a barrier that is not level, in metres.
pub const END_HEIGHT: (f32, f32) = (0.1, 40.0);
/// How much lower than its height the crest of a worn wall may be, in metres.
pub const WORN: (f32, f32) = (0.0, 0.8);
/// The most tufts that grow on ten metres of a wall.
pub const GROWTH: (f32, f32) = (0.0, 20.0);
/// How far apart the posts of a railing may be, in metres.
pub const POSTS: (f32, f32) = (0.3, 6.0);

/// What the body of a wall is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Masonry {
    /// Bare brick.
    #[default]
    Brick,
    /// Brick centuries old, of many reds, with lime on it.
    OldBrick,
    /// Dressed stone.
    Stone,
    /// Polished stone, in slabs.
    Marble,
    /// Smooth concrete.
    Concrete,
    /// Plaster.
    Plaster,
    /// Sheets of metal: the fence of a yard.
    Sheet,
    /// Plates of steel left to rust, two metres long: the risers of a
    /// terraced lawn.
    Corten,
}

/// What a fence is made of.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Railing {
    /// Upright bars close together under a rail.
    #[default]
    Bars,
    /// Posts this far apart, a rail at the top and one half way, thin wires
    /// between them.
    Posts(f32),
    /// Short posts of white stone this far apart, and between them panels of
    /// iron with a cross in each: the side of a street over a river.
    Crossed(f32),
    /// Upright blades of steel this far apart, thin rods between them and
    /// two handrails of bright steel, the lower one on the left of the line:
    /// a terrace over the water.
    Bladed(f32),
}

/// What lies on top of a wall.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Coping {
    /// Nobody said: a thin slab, as walls usually have.
    #[default]
    Usual,
    /// Nothing: the wall ends with its last course.
    None,
    /// A slab of stone this thick, in metres; the height of the wall is
    /// that of its top.
    Slab(f32),
}

/// What somebody saw of a barrier, as it is written.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BarrierMakeSpec {
    /// How thick it is, in metres.
    pub thickness: Option<f32>,
    /// What its body is made of, if it is a wall.
    pub masonry: Option<Masonry>,
    /// What lies on top of it, if it is a wall.
    pub coping: Coping,
    /// How it is made, if it is a fence.
    pub railing: Railing,
    /// Its colour.
    pub colour: Option<Colour>,
    /// How high it is at the end of its line, where that is not as high as
    /// at the start: it goes evenly from one to the other.
    pub end_height: Option<f32>,
    /// How uneven its crest is, if it is a wall the weather has eaten: here
    /// and there it is lower than its height by as much as this, in metres.
    pub worn: f32,
    /// How many tufts grow on it, every ten metres.
    pub growth: f32,
}

/// Why a spec is not what a barrier is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BarrierError {
    /// A measure is not a number, or no barrier has it.
    #[error("the measures of a barrier must be numbers a barrier can have")]
    Measure,
}

/// What a barrier is made of: measures a barrier can have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarrierMake(BarrierMakeSpec);

impl BarrierMake {
    /// Checks a spec.
    pub fn new(spec: BarrierMakeSpec) -> Result<Self, BarrierError> {
        let within = |measure: Option<f32>, (low, high): (f32, f32)| {
            measure.is_none_or(|measure| (low..=high).contains(&measure))
        };
        let coping = match spec.coping {
            Coping::Slab(thick) => Some(thick),
            Coping::Usual | Coping::None => None,
        };
        let posts = match spec.railing {
            Railing::Posts(apart) | Railing::Crossed(apart) | Railing::Bladed(apart) => Some(apart),
            Railing::Bars => None,
        };
        let sound = within(spec.thickness, THICKNESS)
            && within(coping, COPING)
            && within(posts, POSTS)
            && within(spec.end_height, END_HEIGHT)
            && within(Some(spec.worn), WORN)
            && within(Some(spec.growth), GROWTH);
        if sound {
            Ok(Self(spec))
        } else {
            Err(BarrierError::Measure)
        }
    }

    /// How thick it is, where somebody measured it.
    pub fn thickness(&self) -> Option<f32> {
        self.0.thickness
    }

    /// What the body of the wall is made of; bare brick, if nobody said.
    pub fn masonry(&self) -> Masonry {
        self.0.masonry.unwrap_or_default()
    }

    /// What lies on top of the wall.
    pub fn coping(&self) -> Coping {
        self.0.coping
    }

    /// How the fence is made.
    pub fn railing(&self) -> Railing {
        self.0.railing
    }

    /// Its colour, where somebody saw it.
    pub fn colour(&self) -> Option<Colour> {
        self.0.colour
    }

    /// How high it is at the end of its line, where that differs.
    pub fn end_height(&self) -> Option<f32> {
        self.0.end_height
    }

    /// How much lower than its height its crest is where it is lowest.
    pub fn worn(&self) -> f32 {
        self.0.worn
    }

    /// How many tufts grow on it, every ten metres.
    pub fn growth(&self) -> f32 {
        self.0.growth
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_barrier_is_made_of_what_a_barrier_can_be() {
        let parapet = BarrierMakeSpec {
            thickness: Some(0.8),
            coping: Coping::Slab(0.15),
            ..BarrierMakeSpec::default()
        };
        let made = BarrierMake::new(parapet).expect("a parapet");
        assert_eq!(made.thickness(), Some(0.8));
        assert_eq!(made.masonry(), Masonry::Brick);
        assert_eq!(made.coping(), Coping::Slab(0.15));
        let wrong = [
            BarrierMakeSpec {
                thickness: Some(f32::NAN),
                ..parapet
            },
            BarrierMakeSpec {
                thickness: Some(12.0),
                ..parapet
            },
            BarrierMakeSpec {
                coping: Coping::Slab(0.0),
                ..parapet
            },
            BarrierMakeSpec {
                railing: Railing::Posts(0.0),
                ..parapet
            },
            BarrierMakeSpec {
                end_height: Some(-1.0),
                ..parapet
            },
            BarrierMakeSpec {
                worn: 2.0,
                ..parapet
            },
            BarrierMakeSpec {
                growth: f32::NAN,
                ..parapet
            },
        ];
        for spec in wrong {
            assert_eq!(BarrierMake::new(spec), Err(BarrierError::Measure));
        }
    }
}
