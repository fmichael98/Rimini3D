//! What stands on a roof: chimneys, flues, dormers, skylights, terraces
//! raised over the tiles or let into them, the heads of stairs and lifts.
//!
//! An [`OnRoof`] is one of them with measures it can have; it goes on a
//! building with [`Building::put_on_roof`](crate::city::Building::put_on_roof),
//! which only takes what stands on that very roof and in nobody's place. How
//! high the roof is under it is for whoever builds the roof to say: here a
//! thing says how much it rises above the tiles.
//!
//! Of each it is known whether somebody saw it there or it was put where one
//! usually is ([`Known`]): the first is a fact of the town, the second makes
//! a roof look like a roof, and nobody must take it for the first.

mod usual;

use glam::Vec2;

use crate::city::Colour;
use crate::shape::Polygon;

pub use usual::usual_stacks;

/// How far past the edge of its roof a thing may stick out, in metres: a
/// chimney built into a wall is flush with it, and plaster has a thickness.
pub const OVER_THE_EDGE: f32 = 0.15;
/// Two things may share this much of their sides, in metres: measured from
/// the air, a chimney leaning on a dormer comes out a little inside it.
pub const SHARED: f32 = 0.1;

/// What closes the top of a chimney.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cap {
    /// A slab on short piers, the smoke coming out under it.
    Slab,
    /// Two rows of tiles leaning on each other.
    Tiles,
    /// Nothing: a crown of masonry around the mouth.
    Open,
}

/// How a dormer is covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DormerRoof {
    /// Two small slopes, a gable over the window.
    Gabled,
    /// One slope, coming down over the window.
    Lean,
}

/// What goes round a terrace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    /// Bars of iron.
    Railing,
    /// A low wall.
    Parapet,
}

/// What stands on a roof. `rises` is how far its top is above the roof under
/// its middle, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OnRoofKind {
    /// A stack of masonry.
    Chimney {
        /// How high it is.
        rises: f32,
        /// What closes it.
        cap: Cap,
    },
    /// A single pipe with its hat.
    Flue {
        /// How high it is.
        rises: f32,
    },
    /// A window standing up out of the slope, with a roof of its own.
    Dormer {
        /// How high its top is.
        rises: f32,
        /// How it is covered.
        roof: DormerRoof,
    },
    /// A pane lying in the tiles.
    Skylight,
    /// Solar panels: rows of dark panes a hand above the roof, along its slope.
    Panels,
    /// A terrace raised above the tiles (an *altana*).
    Deck {
        /// How high its floor is.
        rises: f32,
        /// What goes round it.
        edge: Edge,
    },
    /// A terrace let into the slope.
    Pocket,
    /// The head of a staircase or of a lift: a small room.
    Hut {
        /// How high it is.
        rises: f32,
    },
    /// A machine, or a box of metal over one.
    Plant {
        /// How high it is.
        rises: f32,
    },
}

/// What a kind of thing can measure, in metres.
struct Limits {
    /// Its sides on the plan.
    side: (f32, f32),
    /// How far it rises above the roof.
    rises: (f32, f32),
}

impl OnRoofKind {
    /// How far its top is above the roof under its middle: nothing for what
    /// lies in the roof.
    pub fn rises(self) -> f32 {
        match self {
            Self::Chimney { rises, .. }
            | Self::Flue { rises }
            | Self::Dormer { rises, .. }
            | Self::Deck { rises, .. }
            | Self::Hut { rises }
            | Self::Plant { rises } => rises,
            Self::Skylight | Self::Panels | Self::Pocket => 0.0,
        }
    }

    /// A short lower-case name: for data files and reports.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Chimney { .. } => "comignolo",
            Self::Flue { .. } => "canna",
            Self::Dormer { .. } => "abbaino",
            Self::Skylight => "lucernario",
            Self::Panels => "pannelli",
            Self::Deck { .. } => "altana",
            Self::Pocket => "terrazzino",
            Self::Hut { .. } => "torrino",
            Self::Plant { .. } => "impianto",
        }
    }

    fn limits(self) -> Limits {
        let limits = |side, rises| Limits { side, rises };
        match self {
            Self::Chimney { .. } => limits((0.25, 4.0), (0.3, 6.0)),
            Self::Flue { .. } => limits((0.08, 0.7), (0.2, 6.0)),
            Self::Dormer { .. } => limits((0.6, 9.0), (0.4, 4.5)),
            Self::Skylight => limits((0.3, 25.0), (0.0, 0.0)),
            Self::Panels => limits((0.6, 25.0), (0.0, 0.0)),
            Self::Deck { .. } => limits((1.0, 20.0), (0.1, 6.0)),
            Self::Pocket => limits((1.0, 15.0), (0.0, 0.0)),
            Self::Hut { .. } => limits((0.8, 12.0), (0.5, 7.0)),
            Self::Plant { .. } => limits((0.3, 12.0), (0.2, 5.0)),
        }
    }
}

/// How it is known that a thing is on a roof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Known {
    /// Somebody saw it there.
    Seen,
    /// Nobody did: it is where one usually is.
    Estimated,
}

/// What is told of a thing on a roof, before anybody checks it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnRoofSpec {
    /// What it is.
    pub kind: OnRoofKind,
    /// The middle of it, on the plan.
    pub at: Vec2,
    /// The way it looks, on the plan: for a dormer the way its window does.
    pub towards: Vec2,
    /// How wide it is, square to the way it looks, in metres.
    pub wide: f32,
    /// How deep it is, along the way it looks, in metres.
    pub deep: f32,
    /// Its colour, where somebody saw it.
    pub colour: Option<Colour>,
    /// Whether somebody saw it at all.
    pub known: Known,
}

/// Why something cannot stand on a roof.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum OnRoofError {
    /// Its place or the way it looks is not one.
    #[error("it is nowhere, or looks in no direction")]
    Nowhere,
    /// No such thing has these measures.
    #[error("nothing of the kind is {0} m wide, {1} m deep and {2} m high")]
    Measures(f32, f32, f32),
    /// Part of it would hang in the air.
    #[error("it sticks out of its roof")]
    OffTheRoof,
    /// Another thing is already there.
    #[error("it stands in the place of another")]
    Taken,
    /// The building has no roof things stand on: a roof on posts.
    #[error("nothing stands on a roof on posts")]
    OnPosts,
}

/// Something that stands on a roof, with measures it can have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnRoof(OnRoofSpec);

impl OnRoof {
    /// Checks the measures of a thing; the way it looks comes back one metre
    /// long.
    pub fn new(spec: OnRoofSpec) -> Result<Self, OnRoofError> {
        let towards = spec
            .towards
            .is_finite()
            .then(|| spec.towards.try_normalize())
            .flatten()
            .filter(|_| spec.at.is_finite())
            .ok_or(OnRoofError::Nowhere)?;
        let (limits, rises) = (spec.kind.limits(), spec.kind.rises());
        let within = |value: f32, (least, most): (f32, f32)| (least..=most).contains(&value);
        if !within(spec.wide, limits.side)
            || !within(spec.deep, limits.side)
            || !within(rises, limits.rises)
        {
            return Err(OnRoofError::Measures(spec.wide, spec.deep, rises));
        }
        Ok(Self(OnRoofSpec { towards, ..spec }))
    }

    /// What it is.
    pub fn kind(&self) -> OnRoofKind {
        self.0.kind
    }

    /// The middle of it, on the plan.
    pub fn at(&self) -> Vec2 {
        self.0.at
    }

    /// The way it looks, one metre long.
    pub fn towards(&self) -> Vec2 {
        self.0.towards
    }

    /// How wide it is, square to the way it looks.
    pub fn wide(&self) -> f32 {
        self.0.wide
    }

    /// How deep it is, along the way it looks.
    pub fn deep(&self) -> f32 {
        self.0.deep
    }

    /// Its colour, where somebody saw it.
    pub fn colour(&self) -> Option<Colour> {
        self.0.colour
    }

    /// Whether somebody saw it there, or it is where one usually is.
    pub fn known(&self) -> Known {
        self.0.known
    }

    /// Its corners on the plan, counter-clockwise, from the one on the left
    /// of its front for who stands behind it and looks where it looks.
    pub fn corners(&self) -> [Vec2; 4] {
        self.corners_grown(0.0)
    }

    /// The corners of the same thing a little larger, or smaller.
    fn corners_grown(&self, by: f32) -> [Vec2; 4] {
        let ahead = self.0.towards * (self.0.deep * 0.5 + by).max(0.0);
        let left =
            Vec2::new(-self.0.towards.y, self.0.towards.x) * (self.0.wide * 0.5 + by).max(0.0);
        let at = self.0.at;
        [
            at + ahead + left,
            at - ahead + left,
            at - ahead - left,
            at + ahead - left,
        ]
    }

    /// Whether all of it is over a footprint and over none of its yards, or
    /// past an edge by no more than [`OVER_THE_EDGE`].
    pub fn stands_on(&self, outline: &Polygon, yards: &[Polygon]) -> bool {
        self.corners().into_iter().chain([self.0.at]).all(|corner| {
            let inside =
                outline.contains(corner) || outline.distance_to_edge(corner) <= OVER_THE_EDGE;
            let open = |yard: &Polygon| {
                yard.contains(corner) && yard.distance_to_edge(corner) > OVER_THE_EDGE
            };
            inside && !yards.iter().any(open)
        })
    }

    /// Whether it and another thing want the same place, beyond the hand they
    /// may share ([`SHARED`]).
    pub fn meets(&self, other: &Self) -> bool {
        let (mine, theirs) = (
            self.corners_grown(-SHARED * 0.5),
            other.corners_grown(-SHARED * 0.5),
        );
        // Two rectangles are apart if they are along a side of either.
        let apart = |along: Vec2| {
            let reach = |corners: [Vec2; 4]| {
                corners
                    .map(|corner| corner.dot(along))
                    .into_iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                        (low.min(at), high.max(at))
                    })
            };
            let ((low, high), (other_low, other_high)) = (reach(mine), reach(theirs));
            high <= other_low || other_high <= low
        };
        let square = |along: Vec2| Vec2::new(-along.y, along.x);
        let (one, two) = (self.0.towards, other.0.towards);
        ![one, square(one), two, square(two)].into_iter().any(apart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{Building, BuildingKind, BuildingSpec, ElementId};

    fn chimney(x: f32, y: f32) -> OnRoofSpec {
        OnRoofSpec {
            kind: OnRoofKind::Chimney {
                rises: 1.2,
                cap: Cap::Slab,
            },
            at: Vec2::new(x, y),
            towards: Vec2::Y,
            wide: 0.8,
            deep: 0.5,
            colour: None,
            known: Known::Seen,
        }
    }

    /// A house of 20 x 10 m with a yard of 4 x 4 in the middle.
    fn house(kind: BuildingKind) -> Building {
        let ring = |west: f32, south: f32, east: f32, north: f32| {
            [(west, south), (east, south), (east, north), (west, north)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec()
        };
        let mut spec = BuildingSpec::new(ElementId(7), ring(0.0, 0.0, 20.0, 10.0), kind);
        spec.courtyards = vec![ring(8.0, 3.0, 12.0, 7.0)];
        Building::new(spec).expect("a house")
    }

    #[test]
    fn measures_nothing_on_a_roof_has_are_refused() {
        for (wide, rises) in [
            (0.0, 1.0),
            (30.0, 1.0),
            (0.8, 0.0),
            (0.8, 40.0),
            (f32::NAN, 1.0),
        ] {
            let spec = OnRoofSpec {
                wide,
                kind: OnRoofKind::Chimney {
                    rises,
                    cap: Cap::Open,
                },
                ..chimney(5.0, 5.0)
            };
            assert!(
                matches!(OnRoof::new(spec), Err(OnRoofError::Measures(..))),
                "{wide} {rises}"
            );
        }
        let lost = OnRoofSpec {
            towards: Vec2::ZERO,
            ..chimney(5.0, 5.0)
        };
        assert_eq!(OnRoof::new(lost), Err(OnRoofError::Nowhere));
        // A pipe is not a stack of masonry.
        let thick = OnRoofSpec {
            kind: OnRoofKind::Flue { rises: 1.0 },
            ..chimney(5.0, 5.0)
        };
        assert!(OnRoof::new(thick).is_err());
    }

    #[test]
    fn its_corners_follow_the_way_it_looks() {
        let thing = OnRoof::new(OnRoofSpec {
            towards: Vec2::new(5.0, 0.0),
            ..chimney(3.0, 4.0)
        })
        .expect("a chimney");
        assert_eq!(thing.towards(), Vec2::X);
        // Half a metre deep towards the east, 0.8 wide from north to south.
        let [ahead_left, behind_left, behind_right, ahead_right] = thing.corners();
        assert!(ahead_left.distance(Vec2::new(3.25, 4.4)) < 1e-5);
        assert!(behind_left.distance(Vec2::new(2.75, 4.4)) < 1e-5);
        assert!(behind_right.distance(Vec2::new(2.75, 3.6)) < 1e-5);
        assert!(ahead_right.distance(Vec2::new(3.25, 3.6)) < 1e-5);
    }

    #[test]
    fn a_roof_takes_what_stands_on_it_and_nothing_else() {
        let mut house = house(BuildingKind::House);
        assert_eq!(house.put_on_roof(chimney(5.0, 5.0)), Ok(()));
        // In the street, half over the wall, over the yard.
        for (x, y) in [(5.0, -3.0), (5.0, 0.0), (10.0, 5.0), (12.0, 5.0)] {
            assert_eq!(
                house.put_on_roof(chimney(x, y)),
                Err(OnRoofError::OffTheRoof),
                "{x} {y}"
            );
        }
        // Built into the wall, flush with it.
        assert_eq!(house.put_on_roof(chimney(5.0, 0.2)), Ok(()));
        // In the place of the first; beside it there is room.
        assert_eq!(
            house.put_on_roof(chimney(5.5, 5.2)),
            Err(OnRoofError::Taken)
        );
        assert_eq!(house.put_on_roof(chimney(5.8, 5.0)), Ok(()));
        assert_eq!(house.on_roof().len(), 3);
        // Nobody builds a chimney on a roof on posts.
        let mut canopy = self::house(BuildingKind::Canopy);
        assert_eq!(
            canopy.put_on_roof(chimney(5.0, 5.0)),
            Err(OnRoofError::OnPosts)
        );
    }

    #[test]
    fn things_turned_to_each_other_meet_only_where_they_touch() {
        let turned = |x: f32, y: f32| {
            OnRoof::new(OnRoofSpec {
                towards: Vec2::ONE,
                wide: 2.0,
                deep: 2.0,
                ..chimney(x, y)
            })
            .expect("a large chimney")
        };
        let straight = OnRoof::new(OnRoofSpec {
            wide: 2.0,
            deep: 2.0,
            ..chimney(0.0, 0.0)
        })
        .expect("a large chimney");
        // Their boxes overlap, they do not: a corner looks at a corner.
        assert!(!straight.meets(&turned(1.8, 1.8)));
        assert!(straight.meets(&turned(1.5, 0.0)));
        assert!(turned(1.5, 0.0).meets(&straight));
    }
}
