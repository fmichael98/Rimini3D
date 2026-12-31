//! What hangs on a house besides its openings: the edge of its roof as one
//! sees it from the street, the gutter and its downpipes, the patches of a
//! wall that are of another stuff or another paint, the boxes of flowers
//! under the windows.
//!
//! In a street of small houses these are what one tells a house by: four
//! metres from wall to wall, the eye is under the eaves.
//!
//! Measures as in [`crate::seen`]: along the wall from the corner with the
//! front (the front itself from its left end), up from the ground.

use crate::city::{Colour, WallFinish};

/// How far a roof may reach past a wall, in metres.
pub const REACHES: (f32, f32) = (0.05, 1.2);
/// The longest box of flowers, in metres.
const LONGEST_BOX: f32 = 6.0;

/// What one sees of the edge of a roof from below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Soffit {
    /// Boards on rafters.
    Rafters,
    /// Boards alone, or a smooth face, all in one plane.
    Smooth,
}

/// The edge of the roof of a house, as somebody saw it from the street.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoofEdge {
    reach: f32,
    sides: (f32, f32),
    soffit: Soffit,
    colour: Colour,
    gutter: Option<Colour>,
}

impl RoofEdge {
    /// A roof that reaches `reach` metres past the front and the back, and
    /// `sides` past the left side and the right one for who looks at the
    /// front (a hand, where the next house stands against it). Nothing if
    /// no roof does.
    pub fn new(reach: f32, sides: (f32, f32), soffit: Soffit, colour: Colour) -> Option<Self> {
        let sound = |reach: f32| (REACHES.0..=REACHES.1).contains(&reach);
        (sound(reach) && sound(sides.0) && sound(sides.1)).then_some(Self {
            reach,
            sides,
            soffit,
            colour,
            gutter: None,
        })
    }

    /// The same with a gutter along it.
    #[must_use]
    pub fn guttered(self, colour: Option<Colour>) -> Self {
        Self {
            gutter: colour,
            ..self
        }
    }

    /// How far it reaches past the front and the back, in metres.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// How far it reaches past the left side and the right one.
    pub fn sides(&self) -> (f32, f32) {
        self.sides
    }

    /// What it is from below.
    pub fn soffit(&self) -> Soffit {
        self.soffit
    }

    /// Its colour from below.
    pub fn colour(&self) -> Colour {
        self.colour
    }

    /// The colour of its gutter, if it has one.
    pub fn gutter(&self) -> Option<Colour> {
        self.gutter
    }
}

/// A pipe that takes the rain from the gutter down along a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Downpipe {
    /// Where along the wall it comes down.
    pub axis: f32,
    /// How far above the ground it ends.
    pub foot: f32,
    /// How high it comes out to its gutter; under the edge of the roof where
    /// nobody said.
    pub head: Option<f32>,
    /// Its colour; that of old iron where nobody said.
    pub colour: Option<Colour>,
}

/// A piece of a wall that is not like the rest: bare bricks at the foot, a
/// ground floor in another paint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// Where it starts and ends above the ground, in metres.
    pub heights: (f32, f32),
    /// How wide it is, in metres.
    pub width: f32,
    /// What it is of.
    pub finish: WallFinish,
    /// Its colour.
    pub colour: Colour,
}

/// A box of flowers on the wall, under a window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlowerBox {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// How high its bottom is.
    pub foot: f32,
    /// How wide it is along the wall.
    pub width: f32,
    /// The colour of its flowers; green alone where nobody said.
    pub flowers: Option<Colour>,
}

/// A great blind arch of stone on a wall, as on the front of a church: a
/// band that goes up straight at the two sides and round at the top, and the
/// wall within it of the same stone, around its openings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlindArch {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// Where its band starts above the ground, and how high its top is.
    pub heights: (f32, f32),
    /// How wide it is in all, in metres.
    pub width: f32,
    /// How wide its band is.
    pub band: f32,
    /// How wide the ring around a round window in it is; no ring if nothing.
    pub ring: f32,
    /// The colour of its stone.
    pub colour: Colour,
}

/// One of the things that hang on a wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hung {
    /// See [`Downpipe`].
    Pipe(Downpipe),
    /// See [`Patch`].
    Patch(Patch),
    /// See [`FlowerBox`].
    Flowers(FlowerBox),
    /// See [`BlindArch`].
    Arch(BlindArch),
}

impl Hung {
    /// Where it starts and ends along its wall.
    pub fn span(&self) -> (f32, f32) {
        let (axis, half) = match self {
            Self::Pipe(pipe) => (pipe.axis, 0.0),
            Self::Patch(patch) => (patch.axis, patch.width * 0.5),
            Self::Flowers(row) => (row.axis, row.width * 0.5),
            Self::Arch(arch) => (arch.axis, arch.width * 0.5),
        };
        (axis - half, axis + half)
    }

    /// How high its lowest point is.
    pub fn foot(&self) -> f32 {
        match self {
            Self::Pipe(pipe) => pipe.foot,
            Self::Patch(patch) => patch.heights.0,
            Self::Flowers(row) => row.foot,
            Self::Arch(arch) => arch.heights.0,
        }
    }

    /// Whether its measures are such as a thing on a wall that high has.
    pub fn is_sound(&self, eaves: f32) -> bool {
        let (from, to) = self.span();
        let up = match self {
            Self::Pipe(pipe) => {
                let head = pipe.head.unwrap_or(eaves);
                pipe.foot >= 0.0 && pipe.foot < head && head <= eaves
            }
            Self::Patch(patch) => {
                let (low, high) = patch.heights;
                low >= 0.0 && high > low && high <= eaves && patch.width > 0.05
            }
            Self::Flowers(row) => {
                row.foot > 0.2 && row.foot < eaves && (0.2..=LONGEST_BOX).contains(&row.width)
            }
            Self::Arch(arch) => {
                let (low, high) = arch.heights;
                let round = high - low > arch.width * 0.5 && high <= eaves && low >= 0.0;
                round && arch.band > 0.05 && arch.width > arch.band * 3.0 && arch.ring >= 0.0
            }
        };
        from.is_finite() && to.is_finite() && up
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BROWN: Colour = Colour([90, 60, 50]);

    #[test]
    fn a_roof_reaches_as_far_past_its_walls_as_roofs_do() {
        let edge = RoofEdge::new(0.6, (0.1, 0.5), Soffit::Rafters, BROWN).expect("an edge");
        assert_eq!((edge.reach(), edge.sides()), (0.6, (0.1, 0.5)));
        assert_eq!(edge.gutter(), None);
        assert_eq!(edge.guttered(Some(BROWN)).gutter(), Some(BROWN));
        for (reach, sides) in [
            (0.0, (0.1, 0.1)),
            (3.0, (0.1, 0.1)),
            (0.5, (0.0, 0.1)),
            (f32::NAN, (0.1, 0.1)),
        ] {
            assert_eq!(RoofEdge::new(reach, sides, Soffit::Smooth, BROWN), None);
        }
    }

    #[test]
    fn what_hangs_on_a_wall_is_on_it() {
        let pipe = |foot, head| {
            Hung::Pipe(Downpipe {
                axis: 1.0,
                foot,
                head,
                colour: None,
            })
        };
        assert!((pipe(0.2, None).foot() - 0.2).abs() < 1e-6);
        assert!(pipe(0.2, None).is_sound(5.0) && !pipe(6.0, None).is_sound(5.0));
        assert!(pipe(0.2, Some(4.0)).is_sound(5.0));
        assert!(!pipe(0.2, Some(5.1)).is_sound(5.0) && !pipe(4.2, Some(4.0)).is_sound(5.0));
        assert!(!pipe(f32::NAN, None).is_sound(5.0));
        let patch = |heights, width| {
            Hung::Patch(Patch {
                axis: 2.0,
                heights,
                width,
                finish: WallFinish::Brick,
                colour: BROWN,
            })
        };
        assert_eq!(patch((0.0, 1.0), 3.0).span(), (0.5, 3.5));
        assert!(patch((0.0, 1.0), 3.0).is_sound(5.0));
        assert!(!patch((1.0, 1.0), 3.0).is_sound(5.0) && !patch((0.0, 6.0), 3.0).is_sound(5.0));
        let row = |foot, width| {
            Hung::Flowers(FlowerBox {
                axis: 2.0,
                foot,
                width,
                flowers: None,
            })
        };
        let arch = |heights, width, band| {
            Hung::Arch(BlindArch {
                axis: 3.0,
                heights,
                width,
                band,
                ring: 0.0,
                colour: BROWN,
            })
        };
        assert_eq!(arch((0.0, 4.5), 4.0, 0.4).span(), (1.0, 5.0));
        assert!(arch((0.0, 4.5), 4.0, 0.4).is_sound(5.0));
        // Higher than the wall, flatter than half a circle, all band.
        assert!(!arch((0.0, 5.5), 4.0, 0.4).is_sound(5.0));
        assert!(!arch((3.0, 4.5), 4.0, 0.4).is_sound(5.0));
        assert!(!arch((0.0, 4.5), 4.0, 1.6).is_sound(5.0));
        assert!(row(3.6, 1.1).is_sound(5.0) && !row(0.0, 1.1).is_sound(5.0));
        assert!(!row(3.6, 9.0).is_sound(5.0));
    }
}
