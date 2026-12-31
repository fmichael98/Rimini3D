//! How the stones of a square are laid where somebody looked: which way the
//! arcs of its cubes face in one part of it and in another, where the joints
//! were filled with mortar (around a bollard, a drain, a trench dug and
//! closed), what place the courses of its slabs go round.
//!
//! The map says that a square is laid in arcs, not which way they face; a
//! square is not always laid all one way. Here is what somebody saw on
//! photographs, as shapes on the plan. Where nobody looked, a square is laid
//! along its longer side.

use glam::Vec2;

use crate::math::{TAU, sin_cos};
use crate::shape::{Polygon, ShapeError};

/// The largest circle of fans, as a radius in metres.
pub const LARGEST: f32 = 60.0;
/// The fewest and the most fans around a place.
pub const FANS: (u16, u16) = (3, 128);
/// How many sides the circle of a ring of fans has for each of them.
const SIDES: u16 = 4;

/// The numbers do not describe a bed.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum BedError {
    /// The outline is not one.
    #[error(transparent)]
    Outline(#[from] ShapeError),
    /// Arcs that face nowhere.
    #[error("the arcs must face somewhere: the direction is not a direction")]
    Direction,
    /// Fans around a point, or as far as another square.
    #[error("the circle of the fans must have a radius of up to {LARGEST} m")]
    Radius,
    /// Too few to go round, or too many to be fans.
    #[error("between 3 and 128 fans go round a place")]
    Count,
}

/// How wide the courses of a floor of slabs are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Courses {
    /// Where the carts went: 47 cm.
    Wide,
    /// Everywhere else: 37.5 cm.
    Narrow,
}

/// A stretch of paving laid its own way.
#[derive(Debug, Clone, PartialEq)]
pub enum Bed {
    /// Laid facing its own way.
    Turned {
        /// The part of the paving.
        outline: Polygon,
        /// Unit direction the crowns of the arcs point in.
        towards: Vec2,
    },
    /// Laid in fans around a place (a fountain, a statue): arc beside arc
    /// all round it, every crown facing out.
    Fans {
        /// The circle they fill.
        outline: Polygon,
        /// What they are laid around.
        centre: Vec2,
        /// How many go round.
        count: u16,
        /// Unit direction the crown of one of them points in.
        towards: Vec2,
    },
    /// Slabs in courses that go round a place, square inside square: the
    /// corners of the squares are on two lines that cross there, and the
    /// courses run at forty-five degrees to both.
    Squares {
        /// The part of the paving.
        outline: Polygon,
        /// Where the two lines cross.
        centre: Vec2,
        /// Unit direction of one of them.
        towards: Vec2,
        /// How wide the courses are.
        courses: Courses,
    },
    /// Cubes in rows that go round a place, circle inside circle.
    Rounds {
        /// The circle they fill.
        outline: Polygon,
        /// What they go round.
        centre: Vec2,
        /// How far the outermost row reaches, in metres.
        reach: f32,
    },
    /// Laid like the paving around it, its joints filled with mortar.
    Pointed {
        /// The part of the paving.
        outline: Polygon,
    },
}

impl Bed {
    /// A part of a paving whose arcs face a direction of their own.
    pub fn turned(
        outline: impl IntoIterator<Item = Vec2>,
        towards: Vec2,
    ) -> Result<Self, BedError> {
        Ok(Self::Turned {
            outline: Polygon::new(outline)?,
            towards: towards.try_normalize().ok_or(BedError::Direction)?,
        })
    }

    /// `count` fans around a place, out to a radius, the crown of one of
    /// them facing `towards`.
    pub fn fans(centre: Vec2, radius: f32, count: u16, towards: Vec2) -> Result<Self, BedError> {
        if !(0.5..=LARGEST).contains(&radius) {
            return Err(BedError::Radius);
        }
        if !(FANS.0..=FANS.1).contains(&count) {
            return Err(BedError::Count);
        }
        let towards = towards.try_normalize().ok_or(BedError::Direction)?;
        // The sides of the circle meet where two fans do.
        let sides = count * SIDES;
        let corner = |side: u16| {
            let (sin, cos) = sin_cos(TAU * (f32::from(side) / f32::from(sides)));
            centre + (towards * cos + towards.perp() * sin) * radius
        };
        Ok(Self::Fans {
            outline: Polygon::new((0..sides).map(corner))?,
            centre,
            count,
            towards,
        })
    }

    /// A part of a paving of slabs whose courses go round a place in squares,
    /// two of their corners in the direction `towards` and opposite to it.
    pub fn squares(
        outline: impl IntoIterator<Item = Vec2>,
        centre: Vec2,
        towards: Vec2,
        courses: Courses,
    ) -> Result<Self, BedError> {
        if !centre.is_finite() {
            return Err(BedError::Direction);
        }
        Ok(Self::Squares {
            outline: Polygon::new(outline)?,
            centre,
            towards: towards.try_normalize().ok_or(BedError::Direction)?,
            courses,
        })
    }

    /// Rows of cubes round a place, out to a radius.
    pub fn rounds(centre: Vec2, reach: f32) -> Result<Self, BedError> {
        if !(0.5..=LARGEST).contains(&reach) {
            return Err(BedError::Radius);
        }
        // Around the circle, never inside it: what is drawn round the rows
        // cuts them.
        let sides = 96_u8;
        let out = reach / sin_cos(TAU * 0.5 / f32::from(sides)).1;
        let corner = |side: u8| {
            let (sin, cos) = sin_cos(TAU * (f32::from(side) / f32::from(sides)));
            centre + Vec2::new(cos, sin) * out
        };
        Ok(Self::Rounds {
            outline: Polygon::new((0..sides).map(corner))?,
            centre,
            reach,
        })
    }

    /// A part of a paving with mortar in its joints.
    pub fn pointed(outline: impl IntoIterator<Item = Vec2>) -> Result<Self, BedError> {
        Ok(Self::Pointed {
            outline: Polygon::new(outline)?,
        })
    }

    /// The part of the paving it is about.
    pub fn outline(&self) -> &Polygon {
        match self {
            Self::Turned { outline, .. }
            | Self::Fans { outline, .. }
            | Self::Squares { outline, .. }
            | Self::Rounds { outline, .. }
            | Self::Pointed { outline } => outline,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YARD: [Vec2; 4] = [
        Vec2::new(0.0, 0.0),
        Vec2::new(8.0, 0.0),
        Vec2::new(8.0, 5.0),
        Vec2::new(0.0, 5.0),
    ];

    #[test]
    fn a_bed_has_an_outline_and_its_arcs_face_somewhere() {
        let bed = Bed::turned(YARD, Vec2::new(0.0, -3.0)).expect("a bed");
        assert!((bed.outline().area() - 40.0).abs() < 1e-3);
        assert!(matches!(bed, Bed::Turned { towards, .. } if towards == Vec2::NEG_Y));
        for nowhere in [Vec2::ZERO, Vec2::new(f32::NAN, 1.0)] {
            assert_eq!(Bed::turned(YARD, nowhere), Err(BedError::Direction));
        }
        assert!(matches!(
            Bed::turned([Vec2::ZERO, Vec2::X], Vec2::Y),
            Err(BedError::Outline(_))
        ));
        assert!(matches!(
            Bed::pointed([Vec2::ZERO, Vec2::X, Vec2::X * 2.0]),
            Err(BedError::Outline(_))
        ));
    }

    #[test]
    fn slabs_go_round_a_place_in_squares_and_cubes_in_circles() {
        let middle = Vec2::new(4.0, 2.0);
        let bed = Bed::squares(YARD, middle, Vec2::new(0.0, 9.0), Courses::Narrow);
        assert!(matches!(bed, Ok(Bed::Squares { towards, .. }) if towards == Vec2::Y));
        assert_eq!(
            Bed::squares(YARD, middle, Vec2::ZERO, Courses::Wide),
            Err(BedError::Direction)
        );
        assert_eq!(
            Bed::squares(YARD, Vec2::NAN, Vec2::Y, Courses::Wide),
            Err(BedError::Direction)
        );
        let rows = Bed::rounds(middle, 5.0).expect("rows");
        // All of the circle is inside.
        assert!(rows.outline().area() >= core::f32::consts::PI * 25.0);
        assert!(rows.outline().area() < core::f32::consts::PI * 25.2);
        assert_eq!(Bed::rounds(middle, 0.0), Err(BedError::Radius));
    }

    #[test]
    fn fans_go_round_a_place() {
        let middle = Vec2::new(3.0, -2.0);
        let bed = Bed::fans(middle, 4.0, 15, Vec2::Y * 2.0).expect("fans");
        let circle = bed.outline();
        // A circle, near enough.
        assert!((circle.area() - 50.0).abs() < 0.5, "{}", circle.area());
        assert!(circle.centroid().distance(middle) < 1e-3);
        assert!(matches!(bed, Bed::Fans { towards, count: 15, .. } if towards == Vec2::Y));
        assert_eq!(Bed::fans(middle, 0.1, 15, Vec2::Y), Err(BedError::Radius));
        assert_eq!(
            Bed::fans(middle, f32::NAN, 15, Vec2::Y),
            Err(BedError::Radius)
        );
        assert_eq!(Bed::fans(middle, 4.0, 2, Vec2::Y), Err(BedError::Count));
        assert_eq!(
            Bed::fans(middle, 4.0, 15, Vec2::ZERO),
            Err(BedError::Direction)
        );
    }
}
