//! What lies along a street beside its carriageway, strip by strip, out to
//! the houses.
//!
//! A street of the old town is not one carpet of stone. The Corso has its
//! flagstones in the middle; beside them a course of long stones, a band of
//! cubes with the drains in it, another course, and then what one walks on
//! up to the doors. A map has a word for the first of these and for the
//! last; the rest is measured on photographs and written down. Here it is
//! said once for a street, the same on both sides of it: strips have a
//! width and are of stone, and whatever is left reaches the walls.

use crate::city::{Colour, Paving};
use crate::inlay::Stone;

/// The narrowest strip there is, in metres: a hand.
pub const NARROWEST: f32 = 0.08;
/// The widest: more than this is a street of its own.
pub const WIDEST: f32 = 6.0;
/// The most strips on each side of a street.
pub const MOST: usize = 8;

/// Why what was said of the sides of a street makes no sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StripError {
    /// The width is not a width.
    #[error("a strip must be between {NARROWEST} and {WIDEST} m wide")]
    Width,
    /// Strips are laid stone by stone.
    #[error("a strip is of stone, not of asphalt or gravel")]
    NotOfStone,
    /// Too many.
    #[error("no street has more than {MOST} strips on a side")]
    TooMany,
    /// Neither a strip nor what comes after them.
    #[error("nothing is said of the sides of the street")]
    Nothing,
}

/// What a strip is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Make {
    /// Long stones laid end to end along the street, one course of them.
    Course(Stone),
    /// A paving of its own.
    Paved(Paving),
}

/// A strip along a street.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    make: Make,
    width: f32,
}

impl Strip {
    /// A strip `width` metres wide.
    ///
    /// # Errors
    ///
    /// If the width is no width, or it is not of stone.
    pub fn new(make: Make, width: f32) -> Result<Self, StripError> {
        if !(NARROWEST..=WIDEST).contains(&width) {
            return Err(StripError::Width);
        }
        match make {
            Make::Paved(paving) if !paving.is_stone() => Err(StripError::NotOfStone),
            Make::Course(_) | Make::Paved(_) => Ok(Self { make, width }),
        }
    }

    /// What it is made of.
    pub fn make(&self) -> Make {
        self.make
    }

    /// How wide it is, in metres.
    pub fn width(&self) -> f32 {
        self.width
    }
}

/// What lies on each side of a street: some strips, from the edge of the
/// carriageway outwards, and what goes on from there to the houses.
#[derive(Debug, Clone, PartialEq)]
pub struct Beside {
    strips: Vec<Strip>,
    rest: Option<Paving>,
    tone: Option<Colour>,
}

impl Beside {
    /// The strips from the inside out, and what comes after them (none:
    /// nobody said).
    ///
    /// # Errors
    ///
    /// If nothing is said at all, or there are too many strips.
    pub fn new(strips: Vec<Strip>, rest: Option<Paving>) -> Result<Self, StripError> {
        if strips.is_empty() && rest.is_none() {
            return Err(StripError::Nothing);
        }
        if strips.len() > MOST {
            return Err(StripError::TooMany);
        }
        Ok(Self {
            strips,
            rest,
            tone: None,
        })
    }

    /// The same, with the colour of what goes on to the houses, as it was
    /// seen from the air.
    #[must_use]
    pub fn in_colour(self, tone: Option<Colour>) -> Self {
        Self { tone, ..self }
    }

    /// The colour of what goes on to the houses, if anybody said.
    pub fn tone(&self) -> Option<Colour> {
        self.tone
    }

    /// The strips, each with how far from the edge of the carriageway it
    /// ends, in metres: the first is the one beside it.
    pub fn strips(&self) -> impl Iterator<Item = (Strip, f32)> + '_ {
        self.strips.iter().scan(0.0, |out, strip| {
            *out += strip.width;
            Some((*strip, *out))
        })
    }

    /// How far from the edge of the carriageway the last strip ends.
    pub fn reach(&self) -> f32 {
        self.strips.iter().map(Strip::width).sum()
    }

    /// What goes on from the last strip to the houses, if anybody said.
    pub fn rest(&self) -> Option<Paving> {
        self.rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_has_a_width_and_is_of_stone() {
        let cubes = Strip::new(Make::Paved(Paving::Sett), 0.45).expect("a strip");
        assert_eq!(
            (cubes.make(), cubes.width()),
            (Make::Paved(Paving::Sett), 0.45)
        );
        for width in [0.0, -1.0, 7.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                Strip::new(Make::Course(Stone::Grey), width),
                Err(StripError::Width)
            );
        }
        for paving in [Paving::Asphalt, Paving::Gravel] {
            assert_eq!(
                Strip::new(Make::Paved(paving), 1.0),
                Err(StripError::NotOfStone)
            );
        }
    }

    #[test]
    fn strips_follow_one_another_from_the_carriageway_to_the_houses() {
        let course = Strip::new(Make::Course(Stone::Grey), 0.42).expect("a course");
        let cubes = Strip::new(Make::Paved(Paving::Sett), 0.46).expect("cubes");
        let beside = Beside::new(vec![course, cubes], Some(Paving::Slabs)).expect("two sides");
        let ends: Vec<f32> = beside.strips().map(|(_, end)| end).collect();
        assert_eq!(ends, [0.42, 0.42 + 0.46]);
        assert_eq!(beside.reach(), 0.42 + 0.46);
        assert_eq!(beside.rest(), Some(Paving::Slabs));
        assert_eq!(beside.tone(), None);
        let pale = Some(Colour([189, 189, 183]));
        assert_eq!(beside.in_colour(pale).tone(), pale);
        // Only what is beyond, as the map says it: no strips at all.
        let pavement = Beside::new(Vec::new(), Some(Paving::Sett)).expect("a pavement");
        assert_eq!((pavement.strips().count(), pavement.reach()), (0, 0.0));
        assert_eq!(Beside::new(Vec::new(), None), Err(StripError::Nothing));
        assert_eq!(
            Beside::new(vec![course; MOST + 1], None),
            Err(StripError::TooMany)
        );
    }
}
