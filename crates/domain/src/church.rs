//! A church somebody measured whose hall is one room with many sides under a
//! steep roof and a lantern of glass, a porch and two low wings against its
//! front: San Francesco di Paola in piazza Tre Martiri is one.
//!
//! A map draws it as one block, or as a stack of plain ones. Here it is told
//! the way it was measured, and what does not hold together is refused.
//!
//! Plans are pairs `(x, z)` from the middle of the front on the ground: for
//! who looks at the front from the square `x` is positive on the right, and
//! `z` comes towards him. Heights are above the ground at that point.

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;

/// How many sides the hall may have.
pub const SIDES: (usize, usize) = (6, 12);
/// How wide and how deep the whole of it may be, in metres.
pub const SIZE: (f32, f32) = (6.0, 60.0);

/// From where to where.
pub type Span = (f32, f32);

/// The heights of a church, each over the one before.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heights {
    /// Where the frieze starts under the cornice of the hall.
    pub frieze: f32,
    /// The gutter of the hall.
    pub eaves: f32,
    /// Where the roof ends against the platform of the lantern.
    pub roof: f32,
    /// The floor of the lantern, where its railing stands.
    pub floor: f32,
    /// The head of its panes.
    pub glass: f32,
    /// Its own gutter.
    pub crown: f32,
    /// The tip of its roof.
    pub tip: f32,
    /// The top of the cross.
    pub cross: f32,
}

impl Heights {
    /// All of them, from the ground up.
    fn climb(&self) -> [f32; 8] {
        [
            self.frieze,
            self.eaves,
            self.roof,
            self.floor,
            self.glass,
            self.crown,
            self.tip,
            self.cross,
        ]
    }
}

/// The lantern on top, with eight sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lantern {
    /// Its middle.
    pub at: (f32, f32),
    /// How far from it the panes are, square to them.
    pub glass: f32,
    /// The same of the platform it stands on.
    pub platform: f32,
}

/// The round window of the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rose {
    /// Its middle: across the front, up.
    pub at: (f32, f32),
    /// The radius of its glass.
    pub glass: f32,
    /// The radius of the hollow ring of stone around it.
    pub rim: f32,
}

/// The porch with the bronze doors, before the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Porch {
    /// From where to where along the front.
    pub across: Span,
    /// How far it comes out.
    pub out: f32,
    /// How high its roof is, at the edge.
    pub high: f32,
}

/// The two low wings that go on with the front to each side of the hall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wings {
    /// How far to the left and to the right they go.
    pub ends: Span,
    /// How high their walls are.
    pub high: f32,
    /// How high their roofs lean against the hall.
    pub roof: f32,
}

/// What was measured of a church, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct ChurchSpec {
    /// The middle of the front on the ground.
    pub foot: Vec2,
    /// Where the front looks.
    pub towards: Vec2,
    /// The corners of the hall, from the left end of the front around its
    /// back to the right end.
    pub walls: Vec<(f32, f32)>,
    /// The heights.
    pub heights: Heights,
    /// The lantern.
    pub lantern: Lantern,
    /// The round window.
    pub rose: Rose,
    /// The porch.
    pub porch: Porch,
    /// The wings.
    pub wings: Wings,
    /// The stone of its walls.
    pub stone: Colour,
    /// The copper of its roofs.
    pub copper: Colour,
}

/// Why what was measured is not such a church.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ChurchError {
    /// Its front looks nowhere.
    #[error("the front of the church looks nowhere")]
    Place,
    /// The corners of the hall do not go around it.
    #[error("the walls of the hall do not go around a room behind the front")]
    Walls,
    /// A height is below the one it stands on.
    #[error("the heights of the church do not stand one on the other")]
    Heights,
    /// The round window, the porch, the wings or the lantern are not where
    /// there is room for them.
    #[error("a part of the church does not fit where it is")]
    Parts,
}

/// A church whose measures hold together.
#[derive(Debug, Clone, PartialEq)]
pub struct Church {
    spec: ChurchSpec,
}

fn within(value: f32, (low, high): Span) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

impl Church {
    /// Checks what was measured.
    pub fn new(mut spec: ChurchSpec) -> Result<Self, ChurchError> {
        use ChurchError as E;
        spec.towards = spec.towards.try_normalize().ok_or(E::Place)?;
        if !spec.foot.is_finite() {
            return Err(E::Place);
        }
        let church = Self { spec };
        church.walls_go_around()?;
        let climb = church.spec.heights.climb();
        let climbs = climb.windows(2).all(|pair| pair[1] > pair[0] + 0.1);
        if !(climbs && within(climb[0], (4.0, 60.0)) && within(climb[7], (4.0, 120.0))) {
            return Err(E::Heights);
        }
        church.parts_fit()?;
        Ok(church)
    }

    fn walls_go_around(&self) -> Result<(), ChurchError> {
        let walls = &self.spec.walls;
        let count = walls.len();
        let ends = walls.first().zip(walls.last());
        let front = ends.is_some_and(|(left, right)| {
            left.1.abs() < 0.05 && right.1.abs() < 0.05 && left.0 < 0.0 && right.0 > 0.0
        });
        let wide = walls
            .iter()
            .all(|&(x, z)| within(x.abs(), (0.0, SIZE.1 * 0.5)) && within(z, (-SIZE.1, 0.05)));
        // The corners go round one way only: every one of them sticks out.
        let point = |at: usize| Vec2::from(walls[at % count]);
        let round = count >= 3
            && (0..count).all(|at| {
                let (a, b, c) = (point(at), point(at + 1), point(at + 2));
                (b - a).perp_dot(c - b) > 0.01
            });
        let fits = (SIDES.0..=SIDES.1).contains(&count) && front && wide && round;
        fits.then_some(()).ok_or(ChurchError::Walls)
    }

    fn parts_fit(&self) -> Result<(), ChurchError> {
        let ChurchSpec {
            heights,
            lantern,
            rose,
            porch,
            wings,
            ..
        } = &self.spec;
        let (left, right) = self.front();
        let (x, y) = rose.at;
        let window = rose.glass > 0.3
            && rose.rim > rose.glass
            && x - rose.rim > left
            && x + rose.rim < right
            && y - rose.rim > porch.high
            && y + rose.rim < heights.frieze;
        let door = porch.across.0 >= left - 0.1
            && porch.across.1 <= right + 0.1
            && porch.across.1 - porch.across.0 > 2.0
            && within(porch.out, (0.5, 8.0))
            && within(porch.high, (3.0, heights.frieze));
        let low = wings.ends.0 < left - 0.5
            && wings.ends.1 > right + 0.5
            && within(wings.ends.1 - wings.ends.0, SIZE)
            && within(wings.high, (2.5, heights.frieze))
            && within(wings.roof, (wings.high, heights.frieze));
        let deepest = self.spec.walls.iter().map(|wall| wall.1);
        let back = deepest.fold(0.0, f32::min);
        let above = lantern.glass > 0.4
            && lantern.platform > lantern.glass
            && within(lantern.at.1, (back + lantern.platform, -lantern.platform))
            && within(
                lantern.at.0,
                (
                    left * 2.0 + lantern.platform,
                    right * 2.0 - lantern.platform,
                ),
            );
        let fits = window && door && low && above;
        fits.then_some(()).ok_or(ChurchError::Parts)
    }

    /// What was measured.
    pub fn measures(&self) -> &ChurchSpec {
        &self.spec
    }

    /// Where the front of the hall starts and ends.
    pub fn front(&self) -> Span {
        let walls = &self.spec.walls;
        (walls[0].0, walls[walls.len() - 1].0)
    }

    /// Unit direction along the front, to the right of who looks at it.
    pub fn along(&self) -> Vec2 {
        self.spec.towards.perp()
    }

    /// A point of its plan.
    pub fn at(&self, (x, z): (f32, f32)) -> Vec2 {
        self.spec.foot + self.along() * x + self.spec.towards * z
    }

    /// How high its walls are near a point of the ground: the hall is high,
    /// the porch and the wings against it are not.
    pub fn top_near(&self, point: Vec2) -> f32 {
        let from = point - self.spec.foot;
        let at = Vec2::new(from.dot(self.along()), from.dot(self.spec.towards));
        let walls = &self.spec.walls;
        let inside = (0..walls.len()).all(|index| {
            let here = Vec2::from(walls[index]);
            let next = Vec2::from(walls[(index + 1) % walls.len()]);
            (next - here).perp_dot(at - here) >= -0.05
        });
        if inside {
            self.spec.heights.eaves
        } else {
            self.spec.wings.high
        }
    }

    /// Everything it covers on the ground: porch, front, wings and hall.
    pub fn plan(&self) -> Vec<(f32, f32)> {
        let ChurchSpec {
            walls,
            porch,
            wings,
            ..
        } = &self.spec;
        let mut plan = vec![
            (porch.across.0, 0.0),
            (porch.across.0, porch.out),
            (porch.across.1, porch.out),
            (porch.across.1, 0.0),
            (wings.ends.1, 0.0),
        ];
        // Around the back, from the corner behind the right wing.
        plan.extend(walls[1..walls.len() - 1].iter().rev());
        plan.push((wings.ends.0, 0.0));
        plan
    }

    /// The same on the ground of the town.
    pub fn outline(&self) -> Vec<Vec2> {
        self.plan().into_iter().map(|at| self.at(at)).collect()
    }
}

/// The church the tests of the workspace use: not a real one.
#[doc(hidden)]
pub fn example() -> ChurchSpec {
    ChurchSpec {
        foot: Vec2::new(10.0, 5.0),
        towards: -Vec2::Y,
        walls: vec![
            (-3.8, 0.0),
            (-8.0, -4.5),
            (-8.4, -10.7),
            (-4.5, -15.6),
            (3.5, -15.8),
            (8.1, -10.8),
            (7.9, -4.8),
            (3.8, 0.0),
        ],
        heights: Heights {
            frieze: 19.8,
            eaves: 20.4,
            roof: 25.4,
            floor: 26.8,
            glass: 30.6,
            crown: 31.3,
            tip: 33.6,
            cross: 36.2,
        },
        lantern: Lantern {
            at: (0.0, -7.9),
            glass: 1.65,
            platform: 2.5,
        },
        rose: Rose {
            at: (-0.1, 13.5),
            glass: 1.5,
            rim: 1.9,
        },
        porch: Porch {
            across: (-3.1, 2.7),
            out: 2.4,
            high: 6.2,
        },
        wings: Wings {
            ends: (-7.8, 8.5),
            high: 6.0,
            roof: 6.7,
        },
        stone: Colour([224, 219, 208]),
        copper: Colour([127, 176, 156]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{Building, BuildingKind, BuildingSpec, ElementId};
    use crate::shape::Polygon;

    #[test]
    fn it_covers_porch_front_wings_and_hall() {
        let church = Church::new(example()).expect("a church");
        let ground = Polygon::new(church.outline()).expect("an outline");
        for at in [(-0.2, 2.2), (6.0, -0.3), (-6.5, -0.3), (0.0, -15.0)] {
            assert!(ground.contains(church.at(at)), "{at:?}");
        }
        for at in [(3.2, 1.0), (-5.0, 0.5), (9.0, -1.0), (0.0, -16.5)] {
            assert!(!ground.contains(church.at(at)), "{at:?}");
        }
        assert_eq!(church.top_near(church.at((0.0, -7.0))), 20.4);
        assert_eq!(church.top_near(church.at((8.3, -0.3))), 6.0);
        // It looks south: the right of who looks at it is the east.
        assert!((church.along() - Vec2::X).length() < 1e-6);
    }

    #[test]
    fn what_does_not_hold_together_is_refused() {
        use ChurchError as E;
        let refused = |change: &dyn Fn(&mut ChurchSpec)| {
            let mut spec = example();
            change(&mut spec);
            Church::new(spec).err()
        };
        assert_eq!(refused(&|spec| spec.towards = Vec2::ZERO), Some(E::Place));
        assert_eq!(refused(&|spec| spec.walls.truncate(5)), Some(E::Walls));
        assert_eq!(
            refused(&|spec| spec.walls[2] = (-1.0, -6.0)),
            Some(E::Walls)
        );
        assert_eq!(refused(&|spec| spec.walls.reverse()), Some(E::Walls));
        assert_eq!(refused(&|spec| spec.heights.floor = 25.0), Some(E::Heights));
        assert_eq!(
            refused(&|spec| spec.heights.tip = f32::NAN),
            Some(E::Heights)
        );
        assert_eq!(refused(&|spec| spec.rose.at.0 = 2.5), Some(E::Parts));
        assert_eq!(refused(&|spec| spec.porch.high = 12.0), Some(E::Parts));
        assert_eq!(refused(&|spec| spec.wings.ends.1 = 3.0), Some(E::Parts));
        assert_eq!(refused(&|spec| spec.lantern.at.1 = -1.0), Some(E::Parts));
    }

    #[test]
    fn a_building_that_is_one_takes_its_footprint_and_its_eaves() {
        let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
        let mut spec = BuildingSpec::new(ElementId(7), square.to_vec(), BuildingKind::Church);
        spec.church = Some(example());
        let building = Building::new(spec.clone()).expect("a building");
        assert!(building.church().is_some());
        assert_eq!(building.outline().points().len(), 12);
        assert!((building.eaves() - 20.4).abs() < 1e-4);
        spec.church.as_mut().expect("measured").walls.clear();
        assert!(Building::new(spec).is_err());
    }
}
