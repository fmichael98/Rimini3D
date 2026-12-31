//! The steps up to the floor of a portico, one by one, and everything
//! level one treads on there: where each is on the plan and how high.
//! They are drawn from here, and whoever walks up them climbs these.
//!
//! The front stands level, the square before it does not. A flight between
//! two piers climbs from the ground at its own foot, in steps all as high
//! as one another; steps as long as the front are level from end to end,
//! and go on down as far as the ground does.

use glam::Vec2;

use super::{ArcadeFront, FrontError, Hand, Stair};
use crate::math::sin_cos;

/// The steps between the piers of a portico: how deep each is, and how far
/// in front of the face the lowest of the measured ones starts.
pub const TREAD: (f32, f32) = (0.32, 0.26);
/// The top step between the piers leaves at least this much of the
/// thickness of the wall to the floor.
pub const LAST_TREAD: f32 = 0.1;
/// The most steps added below the measured ones where the ground lies lower.
pub const MOST_ADDED_STEPS: i16 = 12;
/// A step whose top is less than this above the ground is not there.
const SUNK: f32 = 0.02;
/// The shallowest and the deepest terrace in front of a portico, in metres.
pub const TERRACE: (f32, f32) = (0.3, 20.0);
/// The farthest a terrace reaches past an end of its front.
const PAST_THE_FRONT: f32 = 60.0;

/// A platform before the whole front, level with the floor of its portico:
/// the steps along the front go down from its edge, on three sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Terrace {
    /// How far it reaches out of the face of the front.
    pub depth: f32,
    /// Where it starts and ends, along the front from its left end; it may
    /// go on past the front, or stop short of its end.
    pub from: f32,
    /// See [`Terrace::from`].
    pub to: f32,
    /// Whether its end at `from`, and the one at `to`, turn back to the wall
    /// in a quarter of a circle as wide as the terrace is deep.
    pub round: (bool, bool),
}

/// Where the ground was measured from, for a front that stands on the
/// terrace of its neighbour: the foot of the steps down from it. Two fronts
/// that name the same line stand at the same height, floor to floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommonFoot {
    /// How far out of the face of this front the line is.
    pub out: f32,
    /// Where it starts and ends, along the front from its left end; it may
    /// go on past it.
    pub from: f32,
    /// See [`CommonFoot::from`].
    pub to: f32,
}

/// A stair of two flights along a front, one from each side, up to a
/// landing before its door, and the steps from there to the threshold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ramps {
    /// How much each flight climbs. What it stands on is as far below the
    /// floor of the front as the flights and the last steps climb.
    pub rise: f32,
    /// How long each flight is, along the front.
    pub run: f32,
    /// How far landing and flights stand out of the front.
    pub depth: f32,
    /// How far the landing reaches beyond each end of the front.
    pub beyond: f32,
    /// How much higher the threshold is than the landing.
    pub up: f32,
}

/// The highest a step of a stair of two flights rises, and how deep the
/// steps before its door are.
const FLIGHT_STEP: (f32, f32) = (0.19, 0.3);
/// How far past the jambs of the door the steps before it go.
const PAST_THE_DOOR: f32 = 0.15;
/// How many pieces a round end of a terrace is made of, each of two sides.
const SECTORS: u8 = 4;

impl Ramps {
    /// How many times one steps up to climb by `rise`.
    fn risers(rise: f32) -> f32 {
        (rise / FLIGHT_STEP.0 - 0.01).ceil().clamp(0.0, 60.0)
    }

    /// Whether they are steps one can climb, up to a floor as high as `floor`.
    pub(super) fn climb_to(&self, floor: f32) -> bool {
        (0.2..=6.0).contains(&self.rise)
            && (0.0..=1.5).contains(&self.up)
            && self.rise + self.up <= floor + 0.001
            // No steeper than a step as high as it is deep.
            && (self.rise..=12.0).contains(&self.run)
            && (0.6..=6.0).contains(&self.depth)
            && self.depth >= Self::risers(self.up) * FLIGHT_STEP.1
            && (0.0..=3.0).contains(&self.beyond)
    }
}

/// What a level piece of stone is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreadKind {
    /// One of the steps.
    Step,
    /// The terrace before the front.
    Terrace,
    /// The floor of the portico, or of one of its arches.
    Floor,
}

/// A level piece of stone one treads on, solid down to the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tread {
    /// What it is.
    pub kind: TreadKind,
    /// Its corners on the plan. A step goes on under the ones above it.
    pub plan: [Vec2; 4],
    /// How high its top is, above the level the building stands at.
    pub top: f32,
}

impl Terrace {
    /// Whether its measures make a platform before a front `length` long.
    pub(super) fn fits(&self, length: f32) -> bool {
        (TERRACE.0..=TERRACE.1).contains(&self.depth)
            && self.from >= -PAST_THE_FRONT
            && self.to <= length + PAST_THE_FRONT
            && self.to - self.from >= 1.0
            // Where an end is round there is room for it.
            && f32::from(u8::from(self.round.0) + u8::from(self.round.1)) * self.depth
                <= self.to - self.from
    }
}

impl CommonFoot {
    /// Whether it is a line before a front `length` long.
    fn fits(&self, length: f32) -> bool {
        (0.0..=TERRACE.1 + 10.0).contains(&self.out)
            && self.from >= -PAST_THE_FRONT
            && self.to <= length + PAST_THE_FRONT
            && self.to - self.from >= 1.0
    }
}

impl ArcadeFront {
    /// The point of the plan `x` metres along the front from its left end
    /// and `z` metres behind its face (in front of it, when negative).
    pub fn at(&self, x: f32, z: f32) -> Vec2 {
        self.from + self.along() * x - self.towards() * z
    }

    fn rectangle(&self, x: (f32, f32), z: (f32, f32)) -> [Vec2; 4] {
        [
            self.at(x.0, z.0),
            self.at(x.1, z.0),
            self.at(x.1, z.1),
            self.at(x.0, z.1),
        ]
    }

    /// The terrace before the front and how deep the steps down from it
    /// are, when steps run along the front; a front nobody measured a
    /// terrace of has its top step for one.
    fn terraced(&self) -> Option<(Terrace, f32)> {
        let Stair::Along { tread } = self.stair() else {
            return None;
        };
        let top_step = Terrace {
            depth: tread,
            from: 0.0,
            to: self.length(),
            round: (false, false),
        };
        Some((self.spec.relief.terrace.unwrap_or(top_step), tread))
    }

    /// Where the lowest of the measured steps meets the ground, point after
    /// point along the front: the floor of the portico was measured from there.
    pub fn foot(&self) -> Vec<Vec2> {
        let line = self.spec.relief.common_foot.or_else(|| {
            let (terrace, tread) = self.terraced()?;
            Some(CommonFoot {
                out: terrace.depth + f32::from(self.steps().max(1) - 1) * tread,
                from: terrace.from,
                to: terrace.to,
            })
        });
        match line {
            Some(line) => (0..=8_u8)
                .map(|part| {
                    let x = line.from + (line.to - line.from) * f32::from(part) / 8.0;
                    self.at(x, -line.out)
                })
                .collect(),
            None => self
                .raised_axes()
                .map(|axis| self.at(axis, -TREAD.1))
                .collect(),
        }
    }

    /// Everything level one treads on, from the ground up to the floor of
    /// the portico: `ground` says how high the ground is at a point of the
    /// plan, above the level the building stands at.
    pub fn treads(&self, ground: &dyn Fn(Vec2) -> f32) -> Vec<Tread> {
        if self.is_walled() {
            return Vec::new();
        }
        let (floor, thick, depth) = (self.floor(), self.thick(), self.depth());
        let mut treads = Vec::new();
        let across = |axis: f32| (axis - self.radius(), axis + self.radius());
        let ramps = match self.stair() {
            Stair::Ramps(ramps) => Some(ramps),
            Stair::Between | Stair::Along { .. } => None,
        };
        if self.terraced().is_some() || self.steps() == 0 || ramps.is_some() {
            self.steps_along(ground, &mut treads);
            if let Some(ramps) = ramps {
                self.two_flights(&ramps, &mut treads);
            }
            treads.extend(self.raised_axes().map(|axis| Tread {
                kind: TreadKind::Floor,
                plan: self.rectangle(across(axis), (0.0, thick)),
                top: floor,
            }));
        } else {
            let edge = self.edge();
            for axis in self.raised_axes() {
                let place = |along: f32, deep: f32| self.at(along, deep);
                self.flight(&place, across(axis), (edge, thick), ground, &mut treads);
            }
        }
        // At the two ends: the inside of a wall, steps down through its
        // arches, or steps down to an arm of the portico on the street.
        let mut inside = self.raised();
        for (hand, end) in [(Hand::Left, &mut inside.0), (Hand::Right, &mut inside.1)] {
            let Some((flank, _)) = self.flank(hand) else {
                continue;
            };
            let back = if hand == Hand::Left { 1.0 } else { -1.0 };
            if self.comes_down(hand) {
                *end += back * self.flight_down(hand, ground, &mut treads);
                continue;
            }
            *end += back * thick;
            let place = |along: f32, deep: f32| self.beside(hand, along, deep);
            for arch in flank.arches.iter().filter(|arch| arch.span().1 <= depth) {
                let run = (self.edge(), thick);
                self.flight(&place, arch.span(), run, ground, &mut treads);
            }
        }
        treads.push(Tread {
            kind: TreadKind::Floor,
            plan: self.rectangle(inside, (thick, depth)),
            top: floor,
        });
        treads
    }

    /// The middles of the arches that open on the raised floor.
    fn raised_axes(&self) -> impl Iterator<Item = f32> + '_ {
        let (from, to) = self.raised();
        self.axes().filter(move |axis| (from..to).contains(axis))
    }

    /// How far behind the face the floor starts, at the top of a flight.
    fn edge(&self) -> f32 {
        let steps = f32::from(self.steps().max(1));
        ((steps - 1.0) * TREAD.0 - TREAD.1).min(self.thick() - LAST_TREAD)
    }

    /// The steps from the raised floor down to the arm of the portico on the
    /// street, across the whole portico: they end where the arm starts.
    /// Returns how far from there the floor is whole.
    fn flight_down(
        &self,
        hand: Hand,
        ground: &dyn Fn(Vec2) -> f32,
        treads: &mut Vec<Tread>,
    ) -> f32 {
        // Read from the arm: `deep` goes on into the raised part.
        let place = |along: f32, deep: f32| self.beside(hand, along, self.depth() + deep);
        let across = (self.thick(), self.depth());
        let steps = f32::from(self.steps().max(1));
        let edge = (steps - 1.0) * TREAD.0;
        self.flight(&place, across, (edge, edge + TREAD.0), ground, treads);
        edge + TREAD.0
    }

    /// A flight that climbs away from the face of a wall, `across` wide:
    /// `place` puts on the plan a distance along the wall and one behind its
    /// face. However high the floor is above the ground at its foot, its
    /// steps are all equal, as near as can be to the measured ones; the last
    /// is the floor, from the edge `run.0` to `run.1`.
    fn flight(
        &self,
        place: &dyn Fn(f32, f32) -> Vec2,
        across: (f32, f32),
        (edge, end): (f32, f32),
        ground: &dyn Fn(Vec2) -> f32,
        treads: &mut Vec<Tread>,
    ) {
        let (floor, steps) = (self.floor(), f32::from(self.steps().max(1)));
        let usual = floor / steps;
        // The edge of the floor stays where it was measured: the flight
        // comes out as far as it needs.
        let middle = f32::midpoint(across.0, across.1);
        let climb = |count: f32| floor - ground(place(middle, edge - (count - 1.0) * TREAD.0));
        let count_for = |high: f32| (high / usual).round().clamp(1.0, 40.0);
        // Farther out the ground may lie lower: asked again from there.
        let count = count_for(climb(count_for(climb(steps))));
        let rise = climb(count) / count;
        let mut back = count - 1.0;
        while back >= 0.0 {
            let from = edge - back * TREAD.0;
            treads.push(Tread {
                kind: if back > 0.0 {
                    TreadKind::Step
                } else {
                    TreadKind::Floor
                },
                plan: [
                    place(across.0, from),
                    place(across.1, from),
                    place(across.1, end),
                    place(across.0, end),
                ],
                top: floor - back * rise,
            });
            back -= 1.0;
        }
    }

    /// A stair of two flights: each climbs along the front to the landing
    /// before the door, and from there the last steps go up to it.
    fn two_flights(&self, ramps: &Ramps, treads: &mut Vec<Tread>) {
        let landing = self.floor() - ramps.up;
        let out = (-ramps.depth, 0.0);
        let ends = (-ramps.beyond, self.length() + ramps.beyond);
        let risers = Ramps::risers(ramps.rise).max(1.0);
        let tread = ramps.run / (risers - 1.0).max(1.0);
        let mut down = 1.0;
        while down < risers {
            // Each goes on under the ones above it, as far as the landing.
            let (reach, top) = (tread * down, landing - ramps.rise * down / risers);
            for x in [(ends.0 - reach, ends.0), (ends.1, ends.1 + reach)] {
                treads.push(Tread {
                    kind: TreadKind::Step,
                    plan: self.rectangle(x, out),
                    top,
                });
            }
            down += 1.0;
        }
        treads.push(Tread {
            kind: TreadKind::Floor,
            plan: self.rectangle(ends, out),
            top: landing,
        });
        let last = Ramps::risers(ramps.up);
        let mut up = 1.0;
        while up < last {
            for axis in self.axes() {
                let half = self.radius() + PAST_THE_DOOR;
                treads.push(Tread {
                    kind: TreadKind::Step,
                    plan: self.rectangle(
                        (axis - half, axis + half),
                        (-(last - up) * FLIGHT_STEP.1, 0.0),
                    ),
                    top: landing + ramps.up * up / last,
                });
            }
            up += 1.0;
        }
    }

    /// A round end of a terrace or of a step below it: a quarter of a
    /// circle of radius `radius` around the point `centre` of the face of
    /// the wall, on its left (`way` -1) or on its right (1).
    fn round_end(&self, centre: f32, radius: f32, way: f32) -> impl Iterator<Item = [Vec2; 4]> {
        let point = |half: u8| {
            let turn = f32::from(half) * core::f32::consts::FRAC_PI_2 / f32::from(SECTORS * 2);
            let (sin, cos) = sin_cos(turn);
            self.at(centre + way * radius * cos, -radius * sin)
        };
        let middle = self.at(centre, 0.0);
        (0..SECTORS)
            .map(move |sector| {
                let from = sector * 2;
                [middle, point(from), point(from + 1), point(from + 2)]
            })
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// The terrace, and the steps down from its edge on its three free
    /// sides. They are level: where the ground lies lower than it was
    /// measured, more steps go on down to it.
    fn steps_along(&self, ground: &dyn Fn(Vec2) -> f32, treads: &mut Vec<Tread>) {
        let Some((terrace, tread)) = self.terraced().filter(|_| self.steps() > 0) else {
            return;
        };
        let steps = i16::from(self.steps());
        let rise = self.floor() / f32::from(steps);
        for down in 0..steps + MOST_ADDED_STEPS {
            let out = f32::from(down) * tread;
            let top = self.floor() - f32::from(down) * rise;
            let radius = terrace.depth + out;
            // Where an end is round, the straight part stops at its centre.
            let ends = (terrace.from + terrace.depth, terrace.to - terrace.depth);
            let x = (
                if terrace.round.0 {
                    ends.0
                } else {
                    terrace.from - out
                },
                if terrace.round.1 {
                    ends.1
                } else {
                    terrace.to + out
                },
            );
            let z = (-radius, 0.0);
            // Around its edge, corner by corner and in between.
            let lowest = (0..=8_u8)
                .map(|part| self.at(x.0 + (x.1 - x.0) * f32::from(part) / 8.0, z.0))
                .chain([self.at(x.0, z.1), self.at(x.1, z.1)])
                .map(ground)
                .fold(f32::INFINITY, f32::min);
            if down >= steps && top <= lowest + SUNK {
                break;
            }
            let kind = if down == 0 {
                TreadKind::Terrace
            } else {
                TreadKind::Step
            };
            let mut push = |plan| treads.push(Tread { kind, plan, top });
            push(self.rectangle(x, z));
            if terrace.round.0 {
                self.round_end(ends.0, radius, -1.0).for_each(&mut push);
            }
            if terrace.round.1 {
                self.round_end(ends.1, radius, 1.0).for_each(&mut push);
            }
        }
    }

    /// Checks the terrace: there is one only before steps along the front.
    pub(super) fn terrace_fits(&self) -> Result<(), FrontError> {
        let along = matches!(self.stair(), Stair::Along { .. });
        let fits = |terrace: Terrace| along && terrace.fits(self.length());
        let relief = &self.spec.relief;
        let line = |foot: CommonFoot| relief.terrace.is_none() && foot.fits(self.length());
        if relief.terrace.is_none_or(fits) && relief.common_foot.is_none_or(line) {
            Ok(())
        } else {
            Err(FrontError::Steps)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Colour;
    use crate::front::{ArcadeFrontSpec, ArchShape, Order, Relief};
    use crate::shape::Polygon;

    /// Seven arches along 41.7 m that look south, the floor 0.78 m up five steps.
    fn spec() -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            towards: Vec2::new(0.0, -1.0),
            bays: 7,
            floor: 0.78,
            steps: 5,
            stair: Stair::Between,
            arch: ArchShape::Round,
            springing: 5.56,
            pier: 1.77,
            corners: (1.97, 1.97),
            order: Order::Pilasters,
            thick: 1.4,
            depth: 6.0,
            cornice: 8.58,
            rows: Vec::new(),
            polifore: Vec::new(),
            course: None,
            stone: Colour::WHITE,
            blinds: Colour::WHITE,
            relief: Relief::default(),
        }
    }

    fn outline() -> Polygon {
        let corners = [(0.0, 0.0), (41.7, 0.0), (41.7, 20.0), (0.0, 20.0)];
        Polygon::new(corners.map(|(x, y)| Vec2::new(x, y))).expect("a rectangle")
    }

    fn fitted(spec: ArcadeFrontSpec) -> ArcadeFront {
        ArcadeFront::new(spec, &outline()).expect("a front")
    }

    fn along(terrace: Option<Terrace>) -> ArcadeFrontSpec {
        ArcadeFrontSpec {
            stair: Stair::Along { tread: 0.45 },
            steps: 4,
            floor: 1.0,
            relief: Relief {
                terrace,
                ..Relief::default()
            },
            ..spec()
        }
    }

    /// The highest tread over a point of the plan.
    fn top_at(treads: &[Tread], point: Vec2) -> Option<f32> {
        treads
            .iter()
            .filter(|tread| Polygon::new(tread.plan).is_ok_and(|plan| plan.contains(point)))
            .map(|tread| tread.top)
            .reduce(f32::max)
    }

    /// What one climbs walking straight in at `x`, from out in the square:
    /// the height of every rise, the first from the ground.
    fn rises(front: &ArcadeFront, ground: &dyn Fn(Vec2) -> f32, x: f32) -> Vec<f32> {
        let treads = front.treads(ground);
        let mut rises = Vec::new();
        let mut at = ground(front.at(x, -9.0));
        let mut z = -9.0;
        while z < front.thick() + 0.5 {
            let point = front.at(x, z);
            let here = top_at(&treads, point)
                .unwrap_or(f32::NEG_INFINITY)
                .max(ground(point));
            if here - at > 0.03 {
                rises.push(here - at);
            }
            at = here;
            z += 0.02;
        }
        rises
    }

    #[test]
    fn a_flight_between_two_piers_climbs_from_its_own_ground_in_equal_steps() {
        let front = fitted(spec());
        // The square falls 1 cm a metre towards the east: 0.2 m above the
        // level of the palace at one end, 0.2 m below it at the other.
        let ground = |point: Vec2| 0.2 - 0.01 * point.x;
        let axes: Vec<f32> = front.axes().collect();
        for &axis in &axes {
            let rises = rises(&front, &ground, axis);
            let (low, high) = rises
                .iter()
                .fold((f32::MAX, 0.0_f32), |(low, high), &rise| {
                    (low.min(rise), high.max(rise))
                });
            assert!(high - low < 0.01, "steps of {low} to {high} m at {axis}");
            assert!((0.12..0.19).contains(&high), "{high} at {axis}");
            let climbed: f32 = rises.iter().sum();
            assert!((climbed - (0.78 - ground(front.at(axis, 0.0)))).abs() < 0.01);
        }
        assert_eq!(rises(&front, &ground, axes[0]).len(), 4);
        assert_eq!(rises(&front, &ground, axes[3]).len(), 5);
        assert_eq!(rises(&front, &ground, axes[6]).len(), 6);
    }

    #[test]
    fn a_floor_level_with_the_ground_has_no_steps() {
        let front = fitted(ArcadeFrontSpec {
            floor: 0.0,
            ..spec()
        });
        let treads = front.treads(&|_| 0.0);
        assert!(treads.iter().all(|tread| tread.kind == TreadKind::Floor));
        assert_eq!(treads.len(), 8);
    }

    #[test]
    fn steps_along_a_front_go_down_from_its_terrace_on_three_sides() {
        let terrace = Terrace {
            depth: 4.2,
            from: 0.0,
            to: 36.5,
            round: (false, false),
        };
        let front = fitted(along(Some(terrace)));
        let level = |_: Vec2| 0.0;
        let treads = front.treads(&level);
        // On the terrace one is as high as in the portico, piers or not.
        for at in [(5.0, -0.1), (5.0, -4.1), (36.4, -2.0), (20.0, 3.0)] {
            assert_eq!(top_at(&treads, front.at(at.0, at.1)), Some(1.0), "{at:?}");
        }
        // Three steps down in front and at the ends, then the square.
        for (step, high) in [(0.2, 0.75), (0.65, 0.5), (1.1, 0.25)] {
            for at in [(20.0, -4.2 - step), (36.5 + step, -2.0), (-step, -2.0)] {
                let top = top_at(&treads, front.at(at.0, at.1)).expect("a step");
                assert!((top - high).abs() < 1e-5, "{top} at {at:?}");
            }
        }
        assert_eq!(top_at(&treads, front.at(20.0, -5.6)), None);
        // The square lower at one end: a step more, down to it.
        let lower = |point: Vec2| if point.x > 30.0 { -0.2 } else { 0.0 };
        let treads = front.treads(&lower);
        let top = top_at(&treads, front.at(33.0, -5.7)).expect("one step more");
        assert!(top.abs() < 1e-5, "{top}");
    }

    #[test]
    fn a_front_nobody_measured_a_terrace_of_has_its_steps_at_its_foot() {
        let front = fitted(along(None));
        let treads = front.treads(&|_| 0.0);
        assert_eq!(top_at(&treads, front.at(20.0, -0.4)), Some(1.0));
        assert_eq!(top_at(&treads, front.at(20.0, -1.9)), None);
    }

    #[test]
    fn a_terrace_that_is_no_platform_before_steps_is_refused() {
        let terrace = |depth: f32, from: f32, to: f32| {
            Some(Terrace {
                depth,
                from,
                to,
                round: (false, false),
            })
        };
        for wrong in [
            terrace(0.1, 0.0, 30.0),
            terrace(40.0, 0.0, 30.0),
            terrace(4.0, 30.0, 0.0),
            terrace(4.0, 0.0, f32::NAN),
        ] {
            let refused = ArcadeFront::new(along(wrong), &outline());
            assert_eq!(refused, Err(FrontError::Steps));
        }
        // Between the piers there is nowhere to put one.
        let mut between = spec();
        between.relief.terrace = terrace(4.0, 0.0, 30.0);
        assert_eq!(
            ArcadeFront::new(between, &outline()),
            Err(FrontError::Steps)
        );
    }

    #[test]
    fn a_terrace_turns_back_to_the_wall_in_a_quarter_of_a_circle() {
        let terrace = Terrace {
            depth: 4.0,
            from: -20.0,
            to: 36.5,
            round: (true, false),
        };
        let front = fitted(along(Some(terrace)));
        let treads = front.treads(&|_| 0.0);
        // Its corner is cut: a man on the diagonal walks off it sooner. The
        // middle of the round end is at -16 m, on the face of the wall.
        let on_the_diagonal =
            |far: f32| top_at(&treads, front.at(-16.0 - far * 0.766, -far * 0.643));
        assert_eq!(on_the_diagonal(3.8), Some(1.0));
        for (step, high) in [(0.2, 0.75), (0.65, 0.5), (1.1, 0.25)] {
            let top = on_the_diagonal(4.0 + step).expect("a step");
            assert!((top - high).abs() < 1e-5, "{top}");
        }
        assert_eq!(on_the_diagonal(5.5), None);
        // Along the wall and along its edge it is where it was measured.
        assert_eq!(top_at(&treads, front.at(-19.8, -0.05)), Some(1.0));
        assert_eq!(top_at(&treads, front.at(-10.0, -3.95)), Some(1.0));
        assert_eq!(top_at(&treads, front.at(-19.8, -3.8)), None);
        // The other end is square.
        assert_eq!(top_at(&treads, front.at(36.4, -3.9)), Some(1.0));
        // Nowhere to turn: shorter than it is deep.
        let short = Terrace {
            from: 0.0,
            to: 3.0,
            ..terrace
        };
        let refused = ArcadeFront::new(along(Some(short)), &outline());
        assert_eq!(refused, Err(FrontError::Steps));
    }

    #[test]
    fn a_front_on_the_terrace_of_its_neighbour_stands_where_the_neighbour_does() {
        let terrace = Terrace {
            depth: 4.0,
            from: -20.0,
            to: 36.5,
            round: (true, false),
        };
        let owner = fitted(along(Some(terrace)));
        // Three steps of 0.45 m below its edge.
        let foot = CommonFoot {
            out: 4.0 + 3.0 * 0.45,
            from: -20.0,
            to: 36.5,
        };
        let mut guest = spec();
        guest.steps = 0;
        guest.relief.common_foot = Some(foot);
        let guest = fitted(guest);
        for (one, other) in owner.foot().into_iter().zip(guest.foot()) {
            assert!(one.distance(other) < 1e-3, "{one} and {other}");
        }
        // The terrace is not built twice.
        let treads = guest.treads(&|_| 0.0);
        assert!(treads.iter().all(|tread| tread.kind == TreadKind::Floor));
        // One who has a terrace of his own measures from its steps.
        let mut both = along(Some(terrace));
        both.relief.common_foot = Some(foot);
        assert_eq!(ArcadeFront::new(both, &outline()), Err(FrontError::Steps));
    }

    /// The stair before the door between the Arengo and the Podestà, on a
    /// terrace a metre high.
    const FLIGHTS: Ramps = Ramps {
        rise: 1.5,
        run: 2.65,
        depth: 2.6,
        beyond: 0.3,
        up: 0.5,
    };

    fn door(ramps: Ramps) -> Result<ArcadeFront, FrontError> {
        let corners = [(0.0, 0.0), (2.69, 0.0), (2.69, 8.0), (0.0, 8.0)];
        let outline = Polygon::new(corners.map(|(x, y)| Vec2::new(x, y))).expect("a rectangle");
        let spec = ArcadeFrontSpec {
            bays: 1,
            floor: 3.0,
            stair: Stair::Ramps(ramps),
            springing: 2.07,
            pier: 0.5,
            corners: (0.41, 0.41),
            thick: 0.6,
            depth: 3.0,
            cornice: 5.0,
            ..spec()
        };
        ArcadeFront::new(spec, &outline)
    }

    #[test]
    fn two_flights_climb_to_a_landing_and_the_last_steps_to_the_door() {
        let front = door(FLIGHTS).expect("the door");
        let treads = front.treads(&|_| 0.0);
        let at = |x: f32, z: f32| top_at(&treads, front.at(x, z));
        // From the left foot, 1 m up, eight times up to the landing.
        let mut heights: Vec<f32> = vec![1.0];
        let mut x = -0.3 - 2.65 + 0.01;
        while x < 1.0 {
            let here = at(x, -2.0).expect("a step");
            if here - heights[heights.len() - 1] > 0.01 {
                heights.push(here);
            }
            x += 0.05;
        }
        assert_eq!(heights.len(), 9, "{heights:?}");
        assert!((heights[8] - 2.5).abs() < 1e-5);
        assert!(
            heights
                .windows(2)
                .all(|pair| (pair[1] - pair[0] - 0.1875).abs() < 1e-4)
        );
        // The right flight is its mirror; nothing beyond their feet.
        assert_eq!(at(1.345 - 2.5, -2.0), at(1.345 + 2.5, -2.0));
        assert_eq!((at(-3.0, -2.0), at(5.7, -2.0)), (None, None));
        assert_eq!(at(1.0, -2.65), None);
        // Three more times up, in front of the door, to its threshold.
        let climb = [-0.7, -0.5, -0.2, 0.3].map(|z| at(1.345, z).expect("a step"));
        for (top, high) in climb.into_iter().zip([2.5, 2.667, 2.833, 3.0]) {
            assert!((top - high).abs() < 1e-3, "{climb:?}");
        }
    }

    #[test]
    fn flights_nobody_can_climb_are_refused() {
        for wrong in [
            Ramps {
                rise: 2.6,
                ..FLIGHTS
            },
            Ramps {
                run: 1.0,
                ..FLIGHTS
            },
            Ramps {
                depth: 0.3,
                ..FLIGHTS
            },
            Ramps {
                beyond: 5.0,
                ..FLIGHTS
            },
            Ramps {
                up: f32::NAN,
                ..FLIGHTS
            },
        ] {
            assert_eq!(door(wrong), Err(FrontError::Steps), "{wrong:?}");
        }
    }
}
