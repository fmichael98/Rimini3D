//! What the years left on a surface: the rain that runs down from the
//! sills, the black under the cornices, the damp that climbs from the
//! ground, moss, salts, stains, a coat that comes off in flakes, courses
//! mended with other bricks.
//!
//! A [`Patina`] belongs to one element of the city (a building, a monument,
//! a wall) or to a piece of its ground ([`Subject`]) and says *what* is on it, *how much* and *between which
//! heights*, never where each streak goes: that follows from the shape of
//! the thing and is for whoever builds it. A surface nobody wrote a patina
//! for has none: the same dirt all over the town is seen to be false at
//! once. Of each mark it is known whether somebody saw it there or it is an
//! estimate ([`Known`]).

use glam::Vec2;
use thiserror::Error;

use crate::city::{Colour, ElementId};
use crate::math::sin_cos;
use crate::matter::Matter;
use crate::on_roof::Known;
use crate::shape::Polygon;

/// How far a mark may run down or climb, in metres.
pub const REACHES: (f32, f32) = (0.05, 8.0);
/// The most marks one element has: more than this is a slip of the pen.
pub const MOST_MARKS: usize = 24;
/// A wall looks the way a mark asks for when the two are within this of each
/// other: the cosine of 45 degrees, so that a square house has one such side.
const SAME_WAY: f32 = 0.708;

/// What it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wear {
    /// What the rain washes down from whatever stands out of a wall (sills,
    /// string courses, hoods, cornices): how far down it goes, at most.
    Runs {
        /// In metres.
        down: f32,
    },
    /// The black crust where the rain never washes: under what stands out,
    /// so far down, and on its underside; and on its top, where dust lies.
    Crust {
        /// In metres.
        down: f32,
    },
    /// Damp climbing from the ground: how far up it goes, at most.
    Damp {
        /// In metres.
        up: f32,
    },
    /// Moss and algae at the foot, or above the water.
    Moss {
        /// In metres.
        up: f32,
    },
    /// The pale bloom of salts that the damp leaves when it dries.
    Salt {
        /// In metres.
        up: f32,
    },
    /// Stains in small patches.
    Blotches,
    /// The coat has come off in flakes: what is under it shows.
    Flaked {
        /// What that is.
        beneath: Beneath,
    },
    /// Bricks of another making among the others: courses mended, holes
    /// closed.
    Mended,
}

impl Wear {
    /// How far it runs from where it starts; nothing for what lies all over.
    pub fn reach(self) -> Option<f32> {
        match self {
            Self::Runs { down } | Self::Crust { down } => Some(down),
            Self::Damp { up } | Self::Moss { up } | Self::Salt { up } => Some(up),
            Self::Blotches | Self::Flaked { .. } | Self::Mended => None,
        }
    }

    /// Whether it hangs from what stands out of the wall.
    pub fn hangs(self) -> bool {
        matches!(self, Self::Runs { .. } | Self::Crust { .. })
    }
}

/// What shows where a coat has come off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beneath {
    /// An older coat: only the paint has gone, in small flakes.
    Coat,
    /// The bricks of the wall: the plaster has fallen, in large patches.
    Brick,
}

/// The longest sill, in metres: what stands out for longer is a string
/// course, a cornice, a gutter.
pub const LONGEST_SILL: f32 = 2.5;

/// What a mark hangs from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ledges {
    /// Whatever stands out of the wall.
    Any,
    /// Sills and hoods, no longer than [`LONGEST_SILL`].
    Sills,
    /// String courses and cornices, longer than that.
    Cornices,
}

impl Ledges {
    /// Whether something so long, in metres, is one of these.
    pub fn holds(self, length: f32) -> bool {
        match self {
            Self::Any => true,
            Self::Sills => length <= LONGEST_SILL,
            Self::Cornices => length > LONGEST_SILL,
        }
    }
}

/// Which faces of an element a mark is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faces {
    /// Those that stand up.
    Upright,
    /// Those one walks on.
    Floors,
}

/// What is told of a mark, before anybody checks it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkSpec {
    /// What it is.
    pub wear: Wear,
    /// How much of it: from nothing (left out) to 1, as much as there can be.
    pub strength: f32,
    /// Between which heights above the ground, in metres.
    pub heights: (f32, f32),
    /// The bearing the wall looks at, in degrees from north towards east;
    /// `None` for every wall.
    pub looks: Option<f32>,
    /// Which faces it is on.
    pub faces: Faces,
    /// What it hangs from, if it hangs from anything.
    pub ledges: Ledges,
    /// What it is on, where it is not on all there is: the bricks of a pier
    /// and not the marble post beside it.
    pub matter: Option<Matter>,
    /// Its colour, where somebody told it from the usual one.
    pub colour: Option<Colour>,
    /// Whether somebody saw it.
    pub known: Known,
}

impl MarkSpec {
    /// A mark on every wall, from the ground to the top.
    pub fn new(wear: Wear, strength: f32, known: Known) -> Self {
        Self {
            wear,
            strength,
            heights: (0.0, f32::INFINITY),
            looks: None,
            faces: Faces::Upright,
            ledges: Ledges::Any,
            matter: None,
            colour: None,
            known,
        }
    }
}

/// Why what is told is no patina.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PatinaError {
    /// No marks at all, or too many to be meant.
    #[error("a patina has between 1 and {MOST_MARKS} marks")]
    Count,
    /// Less than nothing, nothing, or more than everything.
    #[error("how much there is of a mark is more than 0 and at most 1")]
    Strength,
    /// It runs too little or too far to be what it says.
    #[error("a mark runs between {} and {} metres", REACHES.0, REACHES.1)]
    Reach,
    /// It ends below where it starts.
    #[error("the heights of a mark are not in order")]
    Heights,
    /// The bearing is no number.
    #[error("the wall looks nowhere")]
    Bearing,
    /// It hangs from something and is nothing that hangs.
    #[error("only streaks and crusts hang from a sill or a cornice")]
    Ledge,
    /// Only stains lie on a floor.
    #[error("on a floor there are stains, nothing that runs or climbs")]
    Floor,
}

/// One thing the years left, checked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    spec: MarkSpec,
    looks: Option<Vec2>,
}

impl Mark {
    /// Checks what is told of a mark.
    pub fn new(spec: MarkSpec) -> Result<Self, PatinaError> {
        if !(spec.strength > 0.0 && spec.strength <= 1.0) {
            return Err(PatinaError::Strength);
        }
        if let Some(reach) = spec.wear.reach()
            && !(REACHES.0..=REACHES.1).contains(&reach)
        {
            return Err(PatinaError::Reach);
        }
        // Written so that a height that is no number is refused too.
        let (low, high) = spec.heights;
        if !(low.is_finite() && low < high) {
            return Err(PatinaError::Heights);
        }
        if spec.faces == Faces::Floors && spec.wear != Wear::Blotches {
            return Err(PatinaError::Floor);
        }
        if spec.ledges != Ledges::Any && !spec.wear.hangs() {
            return Err(PatinaError::Ledge);
        }
        let looks = match spec.looks {
            None => None,
            Some(bearing) if bearing.is_finite() => {
                let (east, north) = sin_cos(bearing.to_radians());
                Some(Vec2::new(east, north))
            }
            Some(_) => return Err(PatinaError::Bearing),
        };
        Ok(Self { spec, looks })
    }

    /// What it is.
    pub fn wear(&self) -> Wear {
        self.spec.wear
    }

    /// How much of it there is: more than 0, at most 1.
    pub fn strength(&self) -> f32 {
        self.spec.strength
    }

    /// Between which heights above the ground it is, in metres; the second
    /// may be infinite.
    pub fn heights(&self) -> (f32, f32) {
        self.spec.heights
    }

    /// Which faces it is on.
    pub fn faces(&self) -> Faces {
        self.spec.faces
    }

    /// What it hangs from, if it hangs from anything.
    pub fn ledges(&self) -> Ledges {
        self.spec.ledges
    }

    /// Its colour, if it is not the usual one.
    pub fn colour(&self) -> Option<Colour> {
        self.spec.colour
    }

    /// Whether somebody saw it.
    pub fn known(&self) -> Known {
        self.spec.known
    }

    /// Whether it is on what is made of this.
    pub fn sticks_to(&self, matter: Matter) -> bool {
        self.spec.matter.is_none_or(|only| only == matter)
    }

    /// Whether it is on a wall that looks this way (a unit vector on the
    /// plan, out of the wall).
    pub fn is_on(&self, outward: Vec2) -> bool {
        self.looks.is_none_or(|way| way.dot(outward) >= SAME_WAY)
    }
}

/// What the years left on one element: at least one mark.
#[derive(Debug, Clone, PartialEq)]
pub struct Patina {
    marks: Vec<Mark>,
}

impl Patina {
    /// Checks the marks of an element, in the order they lie: the last is on
    /// top.
    pub fn new(marks: impl IntoIterator<Item = MarkSpec>) -> Result<Self, PatinaError> {
        let marks: Vec<Mark> = marks.into_iter().map(Mark::new).collect::<Result<_, _>>()?;
        if (1..=MOST_MARKS).contains(&marks.len()) {
            Ok(Self { marks })
        } else {
            Err(PatinaError::Count)
        }
    }

    /// Its marks, from the first laid to the last.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }
}

/// What a patina lies on.
#[derive(Debug, Clone, PartialEq)]
pub enum Subject {
    /// An element of the city: a building, a monument, a wall. Heights are
    /// above the ground at its foot.
    Element(ElementId),
    /// Whatever lies in an outline of the plan and is no element of its own:
    /// the wall of a bank, the paving of a square. There the ground is what
    /// the patina is on: heights are above the sea.
    Within(Polygon),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(strength: f32, down: f32) -> MarkSpec {
        MarkSpec::new(Wear::Runs { down }, strength, Known::Seen)
    }

    #[test]
    fn a_patina_has_marks_that_make_sense() {
        let patina = Patina::new([
            runs(0.6, 0.9),
            MarkSpec {
                heights: (0.0, 2.0),
                ..MarkSpec::new(Wear::Blotches, 1.0, Known::Estimated)
            },
        ])
        .expect("a patina");
        let marks = patina.marks();
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].wear().reach(), Some(0.9));
        assert_eq!((marks[0].strength(), marks[0].known()), (0.6, Known::Seen));
        assert_eq!(marks[0].heights(), (0.0, f32::INFINITY));
        assert_eq!(marks[1].wear().reach(), None);
        assert_eq!(marks[1].known(), Known::Estimated);
        assert_eq!(marks[1].faces(), Faces::Upright);
        assert_eq!(marks[1].colour(), None);
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        let refused = |spec| Patina::new([spec]).expect_err("refused");
        for strength in [0.0, -0.2, 1.01, f32::NAN] {
            assert_eq!(refused(runs(strength, 0.5)), PatinaError::Strength);
        }
        for reach in [0.0, 9.0, f32::NAN] {
            assert_eq!(refused(runs(0.5, reach)), PatinaError::Reach);
        }
        for heights in [(2.0, 1.0), (1.0, 1.0), (f32::NAN, 1.0), (0.0, f32::NAN)] {
            let spec = MarkSpec {
                heights,
                ..runs(0.5, 0.5)
            };
            assert_eq!(refused(spec), PatinaError::Heights);
        }
        let nowhere = MarkSpec {
            looks: Some(f32::NAN),
            ..runs(0.5, 0.5)
        };
        assert_eq!(refused(nowhere), PatinaError::Bearing);
        let on_the_floor = MarkSpec {
            faces: Faces::Floors,
            ..runs(0.5, 0.5)
        };
        assert_eq!(refused(on_the_floor), PatinaError::Floor);
        let hung = MarkSpec {
            ledges: Ledges::Sills,
            ..MarkSpec::new(Wear::Blotches, 0.5, Known::Seen)
        };
        assert_eq!(refused(hung), PatinaError::Ledge);
        assert_eq!(Patina::new([]), Err(PatinaError::Count));
        assert_eq!(
            Patina::new(vec![runs(0.5, 0.5); MOST_MARKS + 1]),
            Err(PatinaError::Count)
        );
    }

    #[test]
    fn a_sill_is_short_and_a_cornice_is_long() {
        assert!(Ledges::Any.holds(0.3) && Ledges::Any.holds(30.0));
        assert!(Ledges::Sills.holds(1.2) && !Ledges::Sills.holds(9.0));
        assert!(!Ledges::Cornices.holds(1.2) && Ledges::Cornices.holds(9.0));
        assert!(Wear::Runs { down: 1.0 }.hangs() && !Wear::Damp { up: 1.0 }.hangs());
    }

    #[test]
    fn a_mark_may_be_on_the_walls_that_look_one_way() {
        let north = MarkSpec {
            looks: Some(0.0),
            ..runs(0.5, 0.5)
        };
        let mark = Mark::new(north).expect("a mark");
        assert!(mark.is_on(Vec2::Y));
        assert!(mark.is_on(Vec2::new(0.6, 0.8)));
        assert!(!mark.is_on(Vec2::X) && !mark.is_on(-Vec2::Y));
        let on_brick = MarkSpec {
            matter: Some(Matter::Brick),
            ..runs(0.5, 0.5)
        };
        let on_brick = Mark::new(on_brick).expect("a mark");
        assert!(on_brick.sticks_to(Matter::Brick) && !on_brick.sticks_to(Matter::Stone));
        assert!(mark.sticks_to(Matter::Stone));
        let everywhere = Mark::new(runs(0.5, 0.5)).expect("a mark");
        assert!(everywhere.is_on(Vec2::X) && everywhere.is_on(-Vec2::Y));
    }
}
