//! A long church of brick that somebody wrapped in marble and never
//! finished: a front like a triumphal arch with half columns and three
//! arches, two flanks of deep arches on piers over a high plinth, and
//! behind them the old church, its apse and its bell tower. The Tempio
//! Malatestiano of Rimini is one.
//!
//! A map draws it as one block. Here it is told the way it was measured,
//! and what does not hold together is refused; what is carved on it is the
//! business of whoever draws it.
//!
//! Plans are pairs `(x, z)` from the middle of the wall of the front: for
//! who looks at it from the square `x` is positive on the right, and `z`
//! comes towards him. Heights are above the ground at that point.

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;
use crate::math::{FRAC_PI_2, PI, asin, sin_cos};

/// How wide and how long the whole of it may be, in metres.
pub const SIZE: (f32, f32) = (10.0, 150.0);
/// How many arches a flank may have.
pub const BAYS: (u8, u8) = (1, 20);
/// How many straight pieces the apse is drawn with.
pub const APSE_SIDES: u8 = 14;
/// How high the step before the doorway is, between the two ends of the
/// plinth, and the sill it leads to.
pub const STEPS: (f32, f32) = (0.14, 0.3);
/// How far before the back of the great arch the sill comes.
pub const SILL: f32 = 0.27;
/// The round steps before the side door, the lowest first: how far from the
/// middle of the door each reaches, and how high it is. The last one is the
/// landing.
pub const SIDE_STEPS: [Span; 5] = [
    (3.25, -0.54),
    (2.85, -0.39),
    (2.45, -0.24),
    (2.17, -0.09),
    (1.85, 0.06),
];
/// How far behind the end of the marble the middle of the side door is.
pub const SIDE_DOOR: f32 = 0.8;

/// From where to where.
pub type Span = (f32, f32);

/// The marble around the old church, seen from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shell {
    /// Half the width of the front.
    pub half: f32,
    /// How long its flanks are.
    pub deep: f32,
    /// How far its plinth stands out of the front.
    pub plinth: f32,
    /// How far it stands out of the flanks.
    pub ledge: f32,
    /// Half the width of the way in, between the two ends of the plinth.
    pub way_in: f32,
    /// How far behind the front the wall with the doorway is.
    pub recess: f32,
}

/// A round arch in a wall: its axis, half its width, how wide the band
/// around it is, and where its half circle starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Round {
    /// Its axis along the wall.
    pub axis: f32,
    /// Half its width.
    pub radius: f32,
    /// How wide the band around it is.
    pub band: f32,
    /// Where its half circle starts.
    pub springing: f32,
}

impl Round {
    /// Half its width at a height: whole under the springing, nothing over
    /// the crown. `more` metres further out than its edge.
    pub fn half_at(&self, height: f32, more: f32) -> f32 {
        let reach = self.radius + more;
        let over = (height - self.springing).max(0.0);
        (reach * reach - over * over).max(0.0).sqrt()
    }
}

/// The front: its four half columns and its three arches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Front {
    /// The axes of the half columns, from left to right.
    pub columns: [f32; 4],
    /// Their radius at the foot.
    pub column: f32,
    /// The arches, from left to right: the one in the middle is deep and
    /// has the doorway in it, the others are blind.
    pub arches: [Round; 3],
}

/// A flank: arches all alike on piers one goes behind, but not down from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flank {
    /// How far from the front the first arch starts.
    pub first: f32,
    /// How wide an arch is.
    pub wide: f32,
    /// From the start of one arch to the start of the next.
    pub step: f32,
    /// How many there are.
    pub count: u8,
    /// How deep the piers are.
    pub pier: f32,
    /// How wide the band around an arch is, and where its half circle starts.
    pub arch: (f32, f32),
}

/// The old church: half its width, how far behind the front it ends, how
/// far its low wings go beyond the high roof, and its apse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Old {
    /// Half its width.
    pub half: f32,
    /// How far behind the front its high roof ends.
    pub high: f32,
    /// How far behind the front its end wall is.
    pub deep: f32,
    /// The radius of the apse beyond it.
    pub apse: f32,
}

/// The heights of the church.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heights {
    /// The top of the plinth.
    pub plinth: f32,
    /// The top of the mouldings the arches stand on.
    pub impost: f32,
    /// Where the entablature starts, its frieze, its cornice, and where it
    /// ends.
    pub entablature: [f32; 4],
    /// The edge of the roof, and its ridge.
    pub roof: Span,
    /// The edges of the low roofs behind, at the walls and at the apse, and
    /// the ridge between them.
    pub low: [f32; 3],
}

/// The wall over the cornice of the front, where it stopped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unfinished {
    /// How high its two slopes are at the ends of the front.
    pub low: f32,
    /// How far from the axis they stop, and how high they are there.
    pub high: Span,
    /// How high the two stumps of the upper order are, left and right.
    pub stumps: Span,
    /// How far the gable of the old church is behind them, how high its top
    /// is, how much it falls for a metre.
    pub gable: (f32, f32, f32),
}

/// The bell tower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bell {
    /// Its middle.
    pub at: (f32, f32),
    /// Its side.
    pub side: f32,
    /// The string under the cell of the bells, the sill of its windows,
    /// their crown, the cornice, the drum, the dome, the tip, the cross.
    pub heights: [f32; 8],
}

/// What was measured, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct BasilicaSpec {
    /// The middle of the wall of the front, on the ground.
    pub foot: Vec2,
    /// Where the front looks.
    pub towards: Vec2,
    /// The marble around the church.
    pub shell: Shell,
    /// Its front.
    pub front: Front,
    /// Its flanks.
    pub flank: Flank,
    /// The church in it.
    pub old: Old,
    /// The heights.
    pub heights: Heights,
    /// What stands over the cornice of the front.
    pub unfinished: Unfinished,
    /// The bell tower.
    pub bell: Bell,
    /// The stone of the front and of the flanks.
    pub stone: Colour,
    /// The brick of the old church.
    pub brick: Colour,
}

/// Why what was measured is not such a church.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BasilicaError {
    /// Its front looks nowhere.
    #[error("the front of the church looks nowhere")]
    Place,
    /// The old church is not inside the marble, or is not behind the front.
    #[error("the plan of the church does not hold together")]
    Plan,
    /// The columns and the arches of the front are in each other's way.
    #[error("the arches and the columns do not stand side by side in the front")]
    Front,
    /// The arches of the flanks do not fit in them.
    #[error("the arches of the flanks do not fit in them")]
    Flank,
    /// A height is below the one it stands on.
    #[error("the heights of the church do not stand one on the other")]
    Heights,
    /// The bell tower does not stand beside the nave.
    #[error("the bell tower does not stand on the church")]
    Bell,
}

/// A church whose measures hold together.
#[derive(Debug, Clone, PartialEq)]
pub struct Basilica {
    spec: BasilicaSpec,
}

fn within(value: f32, (low, high): Span) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

fn climbs(levels: &[f32]) -> bool {
    levels.iter().all(|level| level.is_finite()) && levels.windows(2).all(|two| two[1] > two[0])
}

impl Basilica {
    /// Checks what was measured.
    pub fn new(mut spec: BasilicaSpec) -> Result<Self, BasilicaError> {
        use BasilicaError as E;
        spec.towards = spec.towards.try_normalize().ok_or(E::Place)?;
        if !spec.foot.is_finite() {
            return Err(E::Place);
        }
        let church = Self { spec };
        church.plan_holds().then_some(()).ok_or(E::Plan)?;
        church.heights_climb().then_some(()).ok_or(E::Heights)?;
        church.front_fits().then_some(()).ok_or(E::Front)?;
        church.flank_fits().then_some(()).ok_or(E::Flank)?;
        church.bell_stands().then_some(()).ok_or(E::Bell)?;
        Ok(church)
    }

    fn plan_holds(&self) -> bool {
        let (shell, old) = (&self.spec.shell, &self.spec.old);
        within(shell.half * 2.0, SIZE)
            && within(shell.plinth, (0.05, 3.0))
            && within(shell.ledge, (0.0, 1.0))
            && within(shell.way_in, (0.8, shell.half - 1.0))
            && within(shell.recess, (0.5, 4.0))
            && within(shell.deep, (shell.recess + 2.0, SIZE.1))
            && within(old.half, (3.0, shell.half))
            && within(old.apse, (1.0, old.half))
            && within(old.high, (shell.deep, SIZE.1))
            && within(old.deep, (old.high, SIZE.1))
    }

    fn heights_climb(&self) -> bool {
        let Heights {
            plinth,
            impost,
            entablature: [architrave, frieze, cornice, top],
            roof: (eaves, ridge),
            low: [walls, apse, hip],
        } = self.spec.heights;
        let over = &self.spec.unfinished;
        climbs(&[0.5, plinth, impost, architrave, frieze, cornice, top, 80.0])
            && climbs(&[impost, eaves, ridge, 80.0])
            && climbs(&[2.0, walls, apse, hip, ridge])
            && climbs(&[top, over.low, over.high.1, over.stumps.0.min(over.stumps.1)])
            && within(over.high.0, (0.5, self.spec.shell.half - 0.5))
            && within(over.gable.0, (0.1, 10.0))
            && within(over.gable.1, (top, 80.0))
            && within(over.gable.2, (0.05, 2.0))
    }

    fn front_fits(&self) -> bool {
        let front = &self.spec.front;
        let half = self.spec.shell.half;
        let top = self.spec.heights.entablature[0];
        let column = |at: usize| {
            let axis = front.columns[at];
            (axis - front.column, axis + front.column)
        };
        // From left to right: a column, an arch with its band, a column…
        let line = [0, 1, 2].map(|at| {
            let arch = &front.arches[at];
            let out = arch.radius + arch.band;
            (arch.axis - out, arch.axis + out)
        });
        let mut edges = vec![-half];
        for (at, span) in line.iter().enumerate() {
            edges.extend([column(at).0, column(at).1, span.0, span.1]);
        }
        edges.extend([column(3).0, column(3).1]);
        edges.push(half);
        within(front.column, (0.1, 2.0))
            && climbs(&edges)
            && front.arches.iter().all(|arch| {
                within(arch.band, (0.05, 2.0))
                    && arch.radius > 0.5
                    && arch.springing >= self.spec.heights.impost
                    && arch.springing + arch.radius + arch.band < top
            })
    }

    fn flank_fits(&self) -> bool {
        let flank = &self.spec.flank;
        let (band, springing) = flank.arch;
        let last = flank.first + flank.step * f32::from(flank.count.saturating_sub(1)) + flank.wide;
        (BAYS.0..=BAYS.1).contains(&flank.count)
            && flank.first > band
            && flank.wide > 0.8
            && flank.step > flank.wide + band * 2.0
            && last + band < self.spec.shell.deep
            && within(
                flank.pier,
                (0.3, self.spec.shell.half - self.spec.old.half + 0.01),
            )
            && within(band, (0.05, 2.0))
            && springing >= self.spec.heights.impost
            && springing + flank.wide * 0.5 + band < self.spec.heights.entablature[0]
    }

    fn bell_stands(&self) -> bool {
        let bell = &self.spec.bell;
        let (x, z) = bell.at;
        let half = bell.side * 0.5;
        within(bell.side, (2.0, 15.0))
            && within(x.abs() + half, (half, self.spec.shell.half))
            && within(-z, (half, self.spec.old.deep - half))
            && climbs(&bell.heights)
            && bell.heights[0] > self.spec.heights.roof.0
            && bell.heights[7] < 120.0
    }

    /// What was measured.
    pub fn measures(&self) -> &BasilicaSpec {
        &self.spec
    }

    /// Unit direction along the front, to the right of who looks at it.
    pub fn along(&self) -> Vec2 {
        self.spec.towards.perp()
    }

    /// A point of its plan on the ground of the town.
    pub fn at(&self, (x, z): (f32, f32)) -> Vec2 {
        self.spec.foot + self.along() * x + self.spec.towards * z
    }

    /// Everything it covers on the ground, from the left end of the plinth
    /// of the front around the way in, the right flank, the apse and the
    /// left flank.
    pub fn plan(&self) -> Vec<(f32, f32)> {
        let BasilicaSpec { shell, old, .. } = &self.spec;
        let side = shell.half + shell.ledge;
        let mut plan = vec![
            (-side, shell.plinth),
            (-shell.way_in, shell.plinth),
            (-shell.way_in, -shell.recess),
            (shell.way_in, -shell.recess),
            (shell.way_in, shell.plinth),
            (side, shell.plinth),
            (side, -shell.deep),
            (old.half, -shell.deep),
            (old.half, -old.deep),
        ];
        plan.extend(self.apse(old.apse));
        plan.extend([
            (-old.half, -old.deep),
            (-old.half, -shell.deep),
            (-side, -shell.deep),
        ]);
        plan
    }

    /// The half circle of the apse at some distance from its middle, from
    /// its right end to its left one.
    pub fn apse(&self, radius: f32) -> impl Iterator<Item = (f32, f32)> + '_ {
        (0..=APSE_SIDES).map(move |side| {
            let (sin, cos) = sin_cos(PI * f32::from(side) / f32::from(APSE_SIDES));
            (radius * cos, -self.spec.old.deep - radius * sin)
        })
    }

    /// The same as [`Self::plan`], on the ground of the town.
    pub fn outline(&self) -> Vec<Vec2> {
        self.plan().into_iter().map(|at| self.at(at)).collect()
    }

    /// Where the arches of a flank start and end, as distances from the
    /// front, the nearest first.
    pub fn openings(&self) -> impl Iterator<Item = Span> + '_ {
        let flank = self.spec.flank;
        (0..flank.count).map(move |at| {
            let from = flank.first + flank.step * f32::from(at);
            (from, from + flank.wide)
        })
    }

    /// How high its walls are near a point of the ground: under the high
    /// roof, or behind it.
    pub fn top_near(&self, point: Vec2) -> f32 {
        let behind = (self.spec.foot - point).dot(self.spec.towards);
        if behind > self.spec.old.high {
            self.spec.heights.low[0]
        } else {
            self.spec.heights.entablature[3]
        }
    }

    /// The corners of the step between the ends of the plinth, and of the
    /// sill before the doorway.
    pub fn steps(&self) -> [([Vec2; 4], f32); 2] {
        let shell = &self.spec.shell;
        let back = -shell.recess;
        let slab = |front: f32| {
            [
                (-shell.way_in, back),
                (shell.way_in, back),
                (shell.way_in, front),
                (-shell.way_in, front),
            ]
            .map(|at| self.at(at))
        };
        [(slab(shell.plinth), STEPS.0), (slab(back + SILL), STEPS.1)]
    }

    /// The edge of a round step of the side door, as far as `reach` from its
    /// middle: `pieces` straight pieces from the end of the marble, which
    /// cuts it, round to the wall behind. As distances along the front and
    /// out of it.
    pub fn side_edge(&self, reach: f32, pieces: u8) -> Vec<Span> {
        let (x, z) = (self.spec.old.half, -self.spec.shell.deep - SIDE_DOOR);
        let from = asin((SIDE_DOOR / reach).min(1.0));
        (0..=pieces)
            .map(|at| {
                let part = f32::from(at) / f32::from(pieces.max(1));
                let (sin, cos) = sin_cos(from + (-FRAC_PI_2 - from) * part);
                (x + reach * cos, z + reach * sin)
            })
            .collect()
    }

    /// The plans of the round steps of the side door and their heights, the
    /// lowest first.
    pub fn side_steps(&self) -> [(Vec<Vec2>, f32); 5] {
        SIDE_STEPS.map(|(reach, height)| {
            let corner = (self.spec.old.half, -self.spec.shell.deep);
            let edge = self.side_edge(reach, 9);
            let plan = core::iter::once(corner).chain(edge);
            (plan.map(|at| self.at(at)).collect(), height)
        })
    }
}

/// The church the tests of the workspace use: measures like the real ones,
/// in another place.
#[doc(hidden)]
pub fn example() -> BasilicaSpec {
    let blind = |axis: f32| Round {
        axis,
        radius: 2.42,
        band: 0.6,
        springing: 8.2,
    };
    BasilicaSpec {
        foot: Vec2::new(10.0, 5.0),
        towards: Vec2::Y,
        shell: Shell {
            half: 15.17,
            deep: 42.3,
            plinth: 0.78,
            ledge: 0.08,
            way_in: 3.42,
            recess: 1.27,
        },
        front: Front {
            columns: [-13.5, -5.2, 5.13, 13.5],
            column: 0.5,
            arches: [
                blind(-9.33),
                Round {
                    axis: -0.04,
                    radius: 3.42,
                    band: 0.6,
                    springing: 8.24,
                },
                blind(9.28),
            ],
        },
        flank: Flank {
            first: 3.48,
            wide: 3.43,
            step: 5.28,
            count: 7,
            pier: 1.5,
            arch: (0.52, 8.3),
        },
        old: Old {
            half: 12.6,
            high: 55.5,
            deep: 62.3,
            apse: 6.6,
        },
        heights: Heights {
            plinth: 2.5,
            impost: 7.95,
            entablature: [12.4, 13.02, 13.55, 14.33],
            roof: (14.4, 20.2),
            low: [13.0, 15.5, 17.7],
        },
        unfinished: Unfinished {
            low: 15.45,
            high: (6.8, 19.3),
            stumps: (20.2, 22.65),
            gable: (1.75, 20.66, 0.35),
        },
        bell: Bell {
            at: (-11.0, -41.0),
            side: 6.0,
            heights: [23.7, 25.8, 29.2, 31.4, 33.9, 37.3, 39.8, 42.5],
        },
        stone: Colour([226, 219, 205]),
        brick: Colour([188, 148, 118]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Polygon;

    #[test]
    fn it_covers_the_church_and_leaves_the_way_in_open() {
        let church = Basilica::new(example()).expect("a church");
        let plan = Polygon::new(church.outline()).expect("a plan");
        for inside in [(0.0, -10.0), (-14.0, 0.5), (11.0, -60.0), (0.0, -68.0)] {
            assert!(plan.contains(church.at(inside)), "{inside:?}");
        }
        for outside in [
            (0.0, -0.5),
            (0.0, 2.0),
            (14.0, -50.0),
            (9.0, -66.0),
            (0.0, -70.0),
        ] {
            assert!(!plan.contains(church.at(outside)), "{outside:?}");
        }
        // For who looks at it from the north its right is west.
        assert!(church.at((5.0, 0.0)).x < church.at((0.0, 0.0)).x);
    }

    #[test]
    fn the_arches_of_a_flank_are_all_in_it_one_after_the_other() {
        let church = Basilica::new(example()).expect("a church");
        let openings: Vec<Span> = church.openings().collect();
        assert_eq!(openings.len(), 7);
        assert!(openings.windows(2).all(|two| two[1].0 - two[0].1 > 1.5));
        assert!(openings[6].1 < church.measures().shell.deep - 3.0);
    }

    #[test]
    fn a_step_and_a_sill_lead_to_the_doorway() {
        let church = Basilica::new(example()).expect("a church");
        let [(step, low), (sill, high)] = church.steps();
        assert!(low < high && high - low < 0.25);
        let between = Polygon::new(step.to_vec()).expect("a step");
        assert!(between.contains(church.at((0.0, 0.5))));
        assert!(!between.contains(church.at((0.0, 1.0))));
        let sill = Polygon::new(sill.to_vec()).expect("a sill");
        assert!(sill.contains(church.at((0.0, -1.1))) && !sill.contains(church.at((0.0, -0.5))));
    }

    #[test]
    fn five_round_steps_lead_to_the_side_door_beside_the_end_of_the_marble() {
        let church = Basilica::new(example()).expect("a church");
        let (half, end) = (church.spec.old.half, -church.spec.shell.deep);
        let steps = church.side_steps();
        assert!(steps.windows(2).all(|two| two[0].1 < two[1].1));
        for (plan, _) in &steps {
            let plan = Polygon::new(plan.clone()).expect("a step");
            assert!(plan.contains(church.at((half + 1.0, end - SIDE_DOOR))));
            assert!(!plan.contains(church.at((half + 1.0, end + 0.1))));
            assert!(!plan.contains(church.at((half - 0.1, end - SIDE_DOOR))));
        }
        let widest = Polygon::new(steps[0].0.clone()).expect("a step");
        assert!(widest.contains(church.at((half + 0.3, end - SIDE_DOOR - 3.1))));
    }

    #[test]
    fn what_does_not_hold_together_is_refused() {
        use BasilicaError as E;
        let wrong = |change: &dyn Fn(&mut BasilicaSpec)| {
            let mut spec = example();
            change(&mut spec);
            Basilica::new(spec).expect_err("refused")
        };
        assert_eq!(wrong(&|spec| spec.towards = Vec2::ZERO), E::Place);
        assert_eq!(wrong(&|spec| spec.old.half = 16.0), E::Plan);
        assert_eq!(wrong(&|spec| spec.heights.impost = 13.0), E::Heights);
        assert_eq!(wrong(&|spec| spec.front.columns[1] = -9.0), E::Front);
        assert_eq!(wrong(&|spec| spec.flank.count = 8), E::Flank);
        assert_eq!(wrong(&|spec| spec.bell.at.1 = 3.0), E::Bell);
        assert_eq!(wrong(&|spec| spec.bell.heights[3] = 20.0), E::Bell);
        assert_eq!(wrong(&|spec| spec.unfinished.high.0 = f32::NAN), E::Heights);
    }

    #[test]
    fn behind_the_high_roof_the_walls_are_lower() {
        let church = Basilica::new(example()).expect("a church");
        let front = church.top_near(church.at((15.0, -20.0)));
        let behind = church.top_near(church.at((12.0, -60.0)));
        assert!(front > 14.0 && behind < 13.5);
    }

    #[test]
    fn an_arch_is_whole_under_its_springing_and_closes_at_its_crown() {
        let arch = example().front.arches[1];
        assert!((arch.half_at(2.0, 0.0) - 3.42).abs() < 1e-5);
        assert!(arch.half_at(10.0, 0.0) < 3.42 && arch.half_at(20.0, 0.0) == 0.0);
        assert!(arch.half_at(10.0, 0.5) > arch.half_at(10.0, 0.0));
    }
}
