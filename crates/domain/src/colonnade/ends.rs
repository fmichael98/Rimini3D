//! The ends of a portico nobody saw closed.
//!
//! A portico is there to be walked through: where it ends on a street, on a
//! lane or on the portico of the house next door, one walks on. So an end
//! whoever measured the house said nothing of ([`End::Unsaid`]) is a way
//! out, unless something stands right behind it. What stands around a house
//! only the map knows: it is asked here, end by end.

use glam::Vec2;

use super::{Colonnade, End};

/// How far beyond an end one looks whether there is a way on, in metres:
/// right outside, and a body further.
const BEYOND: [f32; 2] = [0.4, 1.1];

/// An end of an arm of a portico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmEnd {
    arm: usize,
    last: bool,
    /// The way out of the portico there.
    outwards: Vec2,
    /// Its two corners: on the line of the wall, and at the wall at the back.
    across: (Vec2, Vec2),
}

impl ArmEnd {
    /// The middle of it.
    pub fn at(&self) -> Vec2 {
        self.across.0.midpoint(self.across.1)
    }

    /// Whether one walks on beyond it: `free` says of a point of the plan
    /// whether nothing stands there.
    fn leads_on(&self, free: &dyn Fn(Vec2) -> bool) -> bool {
        let (outer, inner) = self.across;
        BEYOND.iter().all(|far| {
            [0.35, 0.5, 0.65]
                .iter()
                .all(|share| free(outer.lerp(inner, *share) + self.outwards * *far))
        })
    }
}

impl Colonnade {
    /// The ends nobody said anything of, but for those where the portico
    /// goes round a corner of the house.
    pub fn unsaid_ends(&self) -> Vec<ArmEnd> {
        let mut found = Vec::new();
        for (index, arm) in self.arms.iter().enumerate() {
            let written = [arm.spec.ends.0, arm.spec.ends.1];
            for (which, across) in self.closed_ends(arm).into_iter().enumerate() {
                let (Some(across), End::Unsaid) = (across, written[which]) else {
                    continue;
                };
                let last = which == 1;
                found.push(ArmEnd {
                    arm: index,
                    last,
                    outwards: if last { arm.along() } else { -arm.along() },
                    across,
                });
            }
        }
        found
    }

    /// Opens every end nobody saw closed and beyond which nothing stands,
    /// and says which they are.
    pub fn open_where_free(&mut self, free: &dyn Fn(Vec2) -> bool) -> Vec<ArmEnd> {
        let mut ends = self.unsaid_ends();
        ends.retain(|end| end.leads_on(free));
        for end in &ends {
            if let Some(arm) = self.arms.get_mut(end.arm) {
                let written = &mut arm.spec.ends;
                let which = if end.last {
                    &mut written.1
                } else {
                    &mut written.0
                };
                *which = End::Open;
            }
        }
        ends
    }

    /// Whether a point of the plan is under it.
    pub fn is_over(&self, point: Vec2) -> bool {
        self.arms.iter().any(|arm| {
            crate::shape::Polygon::plan(arm.ground(self.depth(), 0.0))
                .is_ok_and(|ground| ground.contains(point))
        })
    }
}
