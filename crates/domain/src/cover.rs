//! What is let into a paving: the lid of a manhole, the grate of a drain.
//!
//! Small things, and yet they are what tells a street from a drawing of
//! one. A map does not have them: each was found on a photograph, where it
//! lies to a hand's breadth, or it is not there at all.

use glam::Vec2;

/// How large a lid can be, in metres: from a tap to the hatch of a cellar.
pub const SIZES: (f32, f32) = (0.08, 2.0);

/// Why a lid makes no sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CoverError {
    /// Too small, too large, or not a number.
    #[error("a lid is between {} and {} m across", SIZES.0, SIZES.1)]
    Size,
    /// It lies nowhere, or no way.
    #[error("a lid lies at a place, and one with corners in a direction")]
    Place,
}

/// A piece of iron in the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cover {
    /// A round lid.
    Round {
        /// Its middle.
        centre: Vec2,
        /// How far across, frame and all, in metres.
        diameter: f32,
    },
    /// The grate of a drain, its bars across.
    Grate {
        /// Its middle.
        centre: Vec2,
        /// The unit direction of its length.
        along: Vec2,
        /// How long and how wide it is, in metres.
        size: (f32, f32),
    },
}

fn sized(size: f32) -> Result<f32, CoverError> {
    if (SIZES.0..=SIZES.1).contains(&size) {
        Ok(size)
    } else {
        Err(CoverError::Size)
    }
}

impl Cover {
    /// A round lid.
    ///
    /// # Errors
    ///
    /// If its size or its place are none.
    pub fn round(centre: Vec2, diameter: f32) -> Result<Self, CoverError> {
        if !centre.is_finite() {
            return Err(CoverError::Place);
        }
        Ok(Self::Round {
            centre,
            diameter: sized(diameter)?,
        })
    }

    /// A grate as long as it says `along`, and as wide.
    ///
    /// # Errors
    ///
    /// If its size, its place or its direction are none.
    pub fn grate(centre: Vec2, along: Vec2, size: (f32, f32)) -> Result<Self, CoverError> {
        if !centre.is_finite() {
            return Err(CoverError::Place);
        }
        Ok(Self::Grate {
            centre,
            along: along.try_normalize().ok_or(CoverError::Place)?,
            size: (sized(size.0)?, sized(size.1)?),
        })
    }

    /// Its middle.
    pub fn centre(&self) -> Vec2 {
        match self {
            Self::Round { centre, .. } | Self::Grate { centre, .. } => *centre,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lid_has_a_place_and_a_size_and_a_grate_a_direction() {
        let at = Vec2::new(3.0, -2.0);
        let lid = Cover::round(at, 0.6).expect("a lid");
        assert_eq!(lid.centre(), at);
        let grate = Cover::grate(at, Vec2::new(0.0, 5.0), (0.5, 0.4)).expect("a grate");
        assert!(matches!(grate, Cover::Grate { along, .. } if along == Vec2::Y));
        for size in [0.0, 3.0, f32::NAN] {
            assert_eq!(Cover::round(at, size), Err(CoverError::Size));
            assert_eq!(
                Cover::grate(at, Vec2::X, (0.4, size)),
                Err(CoverError::Size)
            );
        }
        assert_eq!(
            Cover::grate(at, Vec2::ZERO, (0.4, 0.4)),
            Err(CoverError::Place)
        );
        assert_eq!(Cover::round(Vec2::NAN, 0.6), Err(CoverError::Place));
    }
}
