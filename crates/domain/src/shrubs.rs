//! Masses of shrubs: a hedge wider than a line, the bushes of a flower bed.
//!
//! A hedge along a path is a [`Barrier`](crate::city::Barrier): a line with
//! a thickness. Where leaves fill a piece of ground (a hedge the map draws
//! as an area, the low plants around a square) it is its outline that says
//! where they are. One wades through low ones; high ones give way a little
//! and then stop ([`sinks`]).

use glam::Vec2;

use crate::city::{Colour, ElementId};
use crate::shape::Polygon;

/// The lowest and the highest shrubs, in metres: less is grass, more is a
/// tree.
pub const HEIGHTS: (f32, f32) = (0.1, 6.0);

/// Leaves up to here, in metres, are waded through: they reach the waist.
pub const WAIST: f32 = 1.15;
/// How far one sinks into higher ones before their branches stop, in metres.
pub const SINKS: f32 = 0.22;

/// How deep one sinks into leaves of a height before they stop: `None` if
/// they are low and one goes through.
pub fn sinks(height: f32) -> Option<f32> {
    (height > WAIST).then_some(SINKS)
}

/// How the shrubs of a mass grow, all together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShrubHabit {
    /// Clipped level, close together: a hedge.
    Clipped,
    /// Each as it likes: round bushes side by side, some higher than others.
    Loose,
    /// Upright tufts with a little ground between them: grasses, lavender.
    Tufts,
    /// Algae adrift on still water: they lie on it, in shreds, and are not
    /// on the ground.
    Algae,
    /// Leaves flat on a wall, small and close together: ivy, Virginia
    /// creeper. The outline is the strip they take before it.
    Climbing,
}

impl ShrubHabit {
    /// How high they usually are, in metres, where nobody measured them.
    pub fn usual_height(self) -> f32 {
        match self {
            Self::Clipped => 1.3,
            Self::Loose => 0.7,
            Self::Tufts => 0.45,
            Self::Algae => HEIGHTS.0,
            Self::Climbing => 2.5,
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

    /// How deep one sinks into them before their branches stop whoever
    /// walks: `None` if one goes through. (Where algae are it is the water
    /// that stops.)
    pub fn sinks(&self) -> Option<f32> {
        (self.habit != ShrubHabit::Algae)
            .then(|| sinks(self.height))
            .flatten()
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
