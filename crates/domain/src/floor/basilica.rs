//! How one comes to the doorways of a church wrapped in marble
//! ([`Basilica`]): over the step between the two ends of its plinth, up to
//! the sill; and up the round steps of its side door.
//!
//! The world draws the same slabs ([`Basilica::steps`],
//! [`Basilica::side_steps`]).

use super::{Access, Floor, Under};
use crate::basilica::Basilica;
use crate::matter::Matter;

/// The way to the doorways.
pub fn access(church: &Basilica) -> Access {
    let front = church.steps().map(|(slab, height)| (slab.to_vec(), height));
    let all = front.into_iter().chain(church.side_steps());
    let floors = all.filter_map(|(slab, height)| {
        let floor = Floor::new(slab, height, Under::Solid, Matter::Stone).ok()?;
        Some(floor.toned(church.measures().stone))
    });
    Access {
        floors: floors.collect(),
        ..Access::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basilica::example;
    use crate::walk::STEP_RISE;

    #[test]
    fn a_leg_climbs_from_the_square_to_the_sill() {
        let church = Basilica::new(example()).expect("a church");
        let access = access(&church);
        let heights: Vec<f32> = access.floors.iter().map(Floor::height).collect();
        assert_eq!(heights.len(), 7);
        assert!(heights[0] < STEP_RISE && heights[1] - heights[0] < STEP_RISE);
        // The side door: five steps, none too high for a leg.
        let side = &heights[2..];
        assert!(side.windows(2).all(|two| two[1] - two[0] < STEP_RISE));
        assert!(access.gaps.is_empty(), "the leaves of the doorway are shut");
    }
}
