//! Masses of shrubs: a hedge wider than a line, the bushes of a flower bed.
//!
//! A hedge along a path is a [`Barrier`](crate::city::Barrier): a line with
//! a thickness. Where leaves fill a piece of ground (a hedge the map draws
//! as an area, the low plants around a square) it is its outline that says
//! where they are, and how high they grow that says whether one gets through.

use glam::Vec2;

use crate::city::{Colour, ElementId};
use crate::shape::Polygon;

/// The lowest and the highest shrubs, in metres: less is grass, more is a
/// tree.
pub const HEIGHTS: (f32, f32) = (0.1, 6.0);

/// Shrubs up to here, in metres, are stepped through: they reach the knee.
pub const KNEE: f32 = 0.6;

/// How the shrubs of a mass grow, all together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShrubHabit {
    /// Clipped level, close together: a hedge.
    Clipped,
    /// Each as it likes: round bushes side by side, some higher than others.
    Loose,
    /// Upright tufts with a little ground between them: grasses, lavender.
    Tufts,
    /// Reeds along a bank: they stand in the water, not on the ground.
    Reeds,
}

impl ShrubHabit {
    /// How high they usually are, in metres, where nobody measured them.
    pub fn usual_height(self) -> f32 {
        match self {
            Self::Clipped => 1.3,
            Self::Loose => 0.7,
            Self::Tufts => 0.45,
            Self::Reeds => 1.4,
        }
    }
}

/// A mass of shrubs as it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ShrubsSpec {
    /// Id in the source.
    pub id: ElementId,
    /// The ground they cover.
    pub outline: Vec<Vec2>,
    /// How they grow.
    pub habit: ShrubHabit,
    /// How high they are, in metres; as usual, if nobody said.
    pub height: Option<f32>,
    /// The colour of their leaves, where somebody saw it.
    pub colour: Option<Colour>,
}

/// Why a spec is not a mass of shrubs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ShrubsError {
    /// They cover no ground.
    #[error("shrubs grow inside an outline")]
    Outline,
    /// Too low, too high, or not a number.
    #[error("shrubs are between {} and {} m high", HEIGHTS.0, HEIGHTS.1)]
    Height,
}

/// A mass of shrubs: ground covered with leaves up to a height.
#[derive(Debug, Clone, PartialEq)]
pub struct Shrubs {
    id: ElementId,
    outline: Polygon,
    habit: ShrubHabit,
    height: f32,
    colour: Option<Colour>,
}

impl Shrubs {
    /// Checks a spec.
    ///
    /// # Errors
    ///
    /// If its outline covers no ground or its height is not one of shrubs.
    pub fn new(spec: ShrubsSpec) -> Result<Self, ShrubsError> {
        let height = spec.height.unwrap_or(spec.habit.usual_height());
        if !(HEIGHTS.0..=HEIGHTS.1).contains(&height) {
            return Err(ShrubsError::Height);
        }
        Ok(Self {
            id: spec.id,
            outline: Polygon::new(spec.outline).map_err(|_| ShrubsError::Outline)?,
            habit: spec.habit,
            height,
            colour: spec.colour,
        })
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// The ground they cover.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// How they grow.
    pub fn habit(&self) -> ShrubHabit {
        self.habit
    }

    /// How high they are, in metres.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// The colour of their leaves, where somebody saw it.
    pub fn colour(&self) -> Option<Colour> {
        self.colour
    }

    /// Whether they stop who walks: above the knee they do. (Where reeds
    /// stand it is the water that stops.)
    pub fn stops(&self) -> bool {
        self.height > KNEE && self.habit != ShrubHabit::Reeds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bed(habit: ShrubHabit, height: Option<f32>) -> ShrubsSpec {
        ShrubsSpec {
            id: ElementId(7),
            outline: vec![
                Vec2::ZERO,
                Vec2::X * 4.0,
                Vec2::new(4.0, 2.0),
                Vec2::Y * 2.0,
            ],
            habit,
            height,
            colour: None,
        }
    }

    #[test]
    fn shrubs_have_a_height_even_if_nobody_measured_them() {
        for habit in [ShrubHabit::Clipped, ShrubHabit::Loose, ShrubHabit::Tufts] {
            let usual = Shrubs::new(bed(habit, None)).expect("a bed");
            assert!((usual.height() - habit.usual_height()).abs() < 1e-6);
            let measured = Shrubs::new(bed(habit, Some(0.9))).expect("a bed");
            assert!((measured.height() - 0.9).abs() < 1e-6);
            assert!((measured.outline().area() - 8.0).abs() < 1e-3);
        }
    }

    #[test]
    fn what_reaches_the_knee_is_stepped_through_and_a_hedge_is_not() {
        let stops = |habit, height| Shrubs::new(bed(habit, height)).expect("a bed").stops();
        assert!(stops(ShrubHabit::Clipped, None) && stops(ShrubHabit::Loose, None));
        assert!(!stops(ShrubHabit::Tufts, None) && !stops(ShrubHabit::Clipped, Some(0.4)));
    }

    #[test]
    fn grass_trees_and_nothing_are_not_shrubs() {
        for height in [0.02, 14.0, f32::NAN, -1.0] {
            let found = Shrubs::new(bed(ShrubHabit::Loose, Some(height)));
            assert_eq!(found, Err(ShrubsError::Height));
        }
        let mut nowhere = bed(ShrubHabit::Loose, None);
        nowhere.outline.truncate(2);
        assert_eq!(Shrubs::new(nowhere), Err(ShrubsError::Outline));
    }
}
