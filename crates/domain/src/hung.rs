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
/// How far a block may stand out of its wall, and how long it may be, in
/// metres.
const FURTHEST_BLOCK: f32 = 1.5;
/// How far out of the wall an awning may reach, and the lowest the edge of
/// one may hang, in metres.
const FURTHEST_AWNING: f32 = 4.0;
/// See [`FURTHEST_AWNING`].
const OVER_THE_HEAD: f32 = 1.7;
/// See [`FURTHEST_BLOCK`].
const LONGEST_BLOCK: f32 = 40.0;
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

/// What a piece set on a wall is faced with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Facing {
    /// What a wall can be of.
    Wall(WallFinish),
    /// Travertine: pale slabs, their veins level.
    Travertine,
    /// Plaster thrown on and scratched while it was wet.
    Roughcast,
    /// Painted metal: the empty box of a sign, the door of a meter.
    Metal,
    /// Boards.
    Timber,
}

/// A block set against a wall: the stones around a portal, a shelf, the
/// empty board of a shop, a box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Block {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// Where it starts and ends above the ground, in metres.
    pub heights: (f32, f32),
    /// How wide it is, in metres.
    pub width: f32,
    /// From how far out of the wall to how far it goes: the first is less
    /// than nothing where it stands in a recess.
    pub out: (f32, f32),
    /// What it is of.
    pub facing: Facing,
    /// Its colour.
    pub colour: Colour,
}

/// How an awning is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AwningShape {
    /// A cloth on two arms, down to a bar.
    Sloped,
    /// Rolled up in its box against the wall.
    Rolled,
    /// A bonnet on hoops: round, closed at its two ends.
    Bonnet,
    /// A barrel over a door: one sees its arch from the street, and from the
    /// arch it goes straight back to the wall.
    Barrel,
}

/// An awning over a shop or a balcony.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Awning {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// How high it is fixed to the wall.
    pub top: f32,
    /// How wide it is along the wall.
    pub width: f32,
    /// How far out of the wall it reaches, and how much lower it is there.
    pub out: f32,
    /// See `out`.
    pub drop: f32,
    /// How high the strip of cloth is that hangs from its edge; none is 0.
    pub valance: f32,
    /// How it is made.
    pub shape: AwningShape,
    /// The colour of its cloth.
    pub colour: Colour,
}

/// A cable that runs along a wall, on its hooks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wire {
    /// Where along the wall it starts and ends.
    pub along: (f32, f32),
    /// How high it is there.
    pub heights: (f32, f32),
    /// How far it hangs between one hook and the next.
    pub sag: f32,
    /// Its colour; dark grey where nobody said.
    pub colour: Option<Colour>,
}

/// A piece of wall of rough blocks in courses, a groove around each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rustic {
    /// The middle of it along the wall, in metres.
    pub axis: f32,
    /// Where it starts and ends above the ground, in metres.
    pub heights: (f32, f32),
    /// How wide it is, in metres.
    pub width: f32,
    /// How high a course is, and how long a block of it about.
    pub course: f32,
    /// See `course`.
    pub block: f32,
    /// What the blocks are of, and their colour.
    pub facing: Facing,
    /// See `facing`.
    pub colour: Colour,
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
    /// How far its band stands out of the wall, and how far into the wall
    /// what is within the arch goes back, where somebody measured it; else
    /// it is a face of stone laid on the wall.
    pub deep: Option<(f32, f32)>,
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
    /// See [`Block`].
    Block(Block),
    /// See [`Awning`].
    Awning(Awning),
    /// See [`Wire`].
    Wire(Wire),
    /// See [`Rustic`].
    Rustic(Rustic),
}

impl Hung {
    /// Where it starts and ends along its wall.
    pub fn span(&self) -> (f32, f32) {
        let (axis, half) = match self {
            Self::Pipe(pipe) => (pipe.axis, 0.0),
            Self::Patch(patch) => (patch.axis, patch.width * 0.5),
            Self::Flowers(row) => (row.axis, row.width * 0.5),
            Self::Arch(arch) => (arch.axis, arch.width * 0.5),
            Self::Block(block) => (block.axis, block.width * 0.5),
            Self::Awning(cloth) => (cloth.axis, cloth.width * 0.5),
            Self::Wire(wire) => (
                f32::midpoint(wire.along.0, wire.along.1),
                (wire.along.1 - wire.along.0) * 0.5,
            ),
            Self::Rustic(wall) => (wall.axis, wall.width * 0.5),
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
            Self::Block(block) => block.heights.0,
            Self::Awning(cloth) => cloth.top - cloth.drop - cloth.valance,
            Self::Wire(wire) => wire.heights.0.min(wire.heights.1),
            Self::Rustic(wall) => wall.heights.0,
        }
    }

    /// The same thing `by` metres higher: what is there floor over floor.
    #[must_use]
    pub fn raised(mut self, by: f32) -> Self {
        let up = |heights: &mut (f32, f32)| {
            heights.0 += by;
            heights.1 += by;
        };
        match &mut self {
            Self::Pipe(pipe) => {
                pipe.foot += by;
                pipe.head = pipe.head.map(|head| head + by);
            }
            Self::Patch(patch) => up(&mut patch.heights),
            Self::Flowers(row) => row.foot += by,
            Self::Arch(arch) => up(&mut arch.heights),
            Self::Block(block) => up(&mut block.heights),
            Self::Awning(cloth) => cloth.top += by,
            Self::Wire(wire) => up(&mut wire.heights),
            Self::Rustic(wall) => up(&mut wall.heights),
        }
        self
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
                let deep = arch.deep.is_none_or(|(out, within)| {
                    (0.0..=FURTHEST_BLOCK).contains(&out) && (0.02..=1.2).contains(&within)
                });
                deep && round
                    && arch.band > 0.05
                    && arch.width > arch.band * 3.0
                    && arch.ring >= 0.0
            }
            Self::Block(block) => {
                let ((low, high), (from, to)) = (block.heights, block.out);
                low >= 0.0
                    && high > low
                    && high <= eaves
                    && (0.02..=LONGEST_BLOCK).contains(&block.width)
                    && (-1.2..=FURTHEST_BLOCK).contains(&from)
                    && to > from
                    && to <= FURTHEST_BLOCK
            }
            Self::Awning(cloth) => {
                (0.05..=FURTHEST_AWNING).contains(&cloth.out)
                    && (0.3..=LONGEST_BLOCK).contains(&cloth.width)
                    && (0.0..=2.5).contains(&cloth.drop)
                    && (0.0..=1.0).contains(&cloth.valance)
                    && cloth.top <= eaves
                    // One walks under it.
                    && self.foot() >= OVER_THE_HEAD
            }
            Self::Wire(wire) => {
                let (low, high) = (self.foot(), wire.heights.0.max(wire.heights.1));
                wire.along.1 > wire.along.0
                    && low >= 0.0
                    && high <= eaves
                    && (0.0..=1.0).contains(&wire.sag)
            }
            Self::Rustic(wall) => {
                let (low, high) = wall.heights;
                low >= 0.0
                    && high > low
                    && high <= eaves
                    && (0.1..=LONGEST_BLOCK).contains(&wall.width)
                    && (0.12..=2.0).contains(&wall.course)
                    && (0.2..=4.0).contains(&wall.block)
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
                deep: None,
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

    #[test]
    fn a_block_stands_on_its_wall_or_in_a_recess_of_it() {
        let block = |heights, width, out| {
            Hung::Block(Block {
                axis: 3.0,
                heights,
                width,
                out,
                facing: Facing::Travertine,
                colour: BROWN,
            })
        };
        let lintel = block((4.0, 4.6), 3.4, (-0.35, 0.05));
        assert_eq!((lintel.span(), lintel.foot()), ((1.3, 4.7), 4.0));
        assert!(lintel.is_sound(5.0) && !lintel.is_sound(4.5));
        // As thin as nothing, wrong way round, out over the street.
        for (width, out) in [(0.0, (0.0, 0.1)), (1.0, (0.1, 0.1)), (1.0, (0.0, 4.0))] {
            assert!(!block((1.0, 2.0), width, out).is_sound(5.0));
        }
    }

    #[test]
    fn a_deep_arch_goes_into_its_wall_as_far_as_one_can_measure() {
        let arch = |deep| {
            Hung::Arch(BlindArch {
                axis: 3.0,
                heights: (0.0, 4.5),
                width: 4.0,
                band: 0.4,
                ring: 0.0,
                deep,
                colour: BROWN,
            })
        };
        assert!(arch(Some((0.25, 0.35))).is_sound(5.0));
        assert!(!arch(Some((-0.1, 0.35))).is_sound(5.0) && !arch(Some((0.2, 9.0))).is_sound(5.0));
    }

    #[test]
    fn awnings_wires_and_rough_blocks_have_the_measures_of_such_things() {
        let cloth = |top, drop, out| {
            Hung::Awning(Awning {
                axis: 3.0,
                top,
                width: 3.0,
                out,
                drop,
                valance: 0.2,
                shape: AwningShape::Sloped,
                colour: BROWN,
            })
        };
        assert!(cloth(3.4, 0.6, 1.4).is_sound(5.0));
        // On one's head, as far as the other side of the street.
        assert!(!cloth(2.2, 0.6, 1.4).is_sound(5.0) && !cloth(3.4, 0.6, 9.0).is_sound(5.0));
        let wire = |along, heights| {
            Hung::Wire(Wire {
                along,
                heights,
                sag: 0.05,
                colour: None,
            })
        };
        assert_eq!(wire((1.0, 5.0), (4.0, 4.2)).span(), (1.0, 5.0));
        assert!(wire((1.0, 5.0), (4.0, 4.2)).is_sound(5.0));
        assert!(!wire((5.0, 1.0), (4.0, 4.2)).is_sound(5.0));
        assert!(!wire((1.0, 5.0), (4.0, 6.2)).is_sound(5.0));
        let rough = |course| {
            Hung::Rustic(Rustic {
                axis: 1.0,
                heights: (0.6, 3.4),
                width: 1.6,
                course,
                block: 0.9,
                facing: Facing::Roughcast,
                colour: BROWN,
            })
        };
        assert!(rough(0.4).is_sound(5.0) && !rough(0.0).is_sound(5.0));
    }
}
