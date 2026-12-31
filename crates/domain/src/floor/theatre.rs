//! How one walks into the portico of a theatre ([`Playhouse`]): up the
//! steps along its front, between its columns, through the arches behind
//! them as far as the doors at the back, and out through the open arches at
//! its two ends. Along its flanks every blind arch is a recess one steps
//! into, and a door in it is a step further in.
//!
//! The steps and the floor are drawn from here ([`steps`]); the columns and
//! the walls are where `rimini-worldgen` draws them for the same measures.

use glam::Vec2;

use super::{Access, Floor, Gap, Obstacle, Reach, Solid, Under};
use crate::front::MOST_ADDED_STEPS;
use crate::math::{TAU, sin_cos};
use crate::matter::Matter;
use crate::playhouse::{Bay, Ground, Playhouse};
use crate::shape::Polygon;

/// How far the axis of a column stands behind the edge of the front, more
/// than half its thickness.
pub const COLUMN_BACK: f32 = 0.03;
/// How far the pilasters behind the columns stand out of their wall.
pub const PILASTER: f32 = 0.2;
/// How wide a pilaster is and how much its base sticks out, against the
/// thickness of a column and against how far it stands out.
const PILASTER_FOOT: (f32, f32) = (0.575, 1.5);
/// How much wider than the shaft the base of a column is, where it is too
/// high to step on.
const BASE: f32 = 1.2;
/// The pedestal of a column of the front, against the thickness of the
/// column: half its side. It comes down to the piazza, and the steps climb
/// between one and the next (seen on photographs of the Teatro Galli).
pub const PEDESTAL: f32 = 0.72;
/// How far before the line of the front the lowest step begins, in metres:
/// a hand behind the face of the pedestals.
const FIRST_RISER: f32 = 0.1;
/// How deep a blind arch of a flank is sunk into its wall.
pub const RECESS: f32 = 0.36;
/// How far behind the back of its arch the leaf of a door is.
pub const LEAF: f32 = 0.12;
/// How wide a door of a flank is, and how high above the floor its head.
const DOOR: (f32, f32) = (1.9, 2.75);
/// The same for a door that has a small window over it.
const LOW_DOOR: (f32, f32) = (1.3, 2.2);
/// How many corners the plan of a round column has.
const SIDES: u8 = 12;

type Span = (f32, f32);

/// The door in a bay of a flank, if it has one: how wide it is, and how
/// high its head is above the floor of the portico. It starts at the ground.
pub fn door_of(bay: Ground) -> Option<Span> {
    match bay {
        Ground::Door => Some(DOOR),
        Ground::DoorAndSmall => Some(LOW_DOOR),
        Ground::Open | Ground::Blank | Ground::Window | Ground::Small => None,
    }
}

/// A step along the whole front, or the floor of the portico: from where to
/// where into the building, and how high it is above the ground at the front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// From its riser to where the next one covers it.
    pub depth: Span,
    /// How high its top is.
    pub top: f32,
}

/// Where the floor of the portico begins, behind its steps: these start at
/// the front of the pedestals and climb between them, short of the
/// pilasters on the wall.
pub fn floor_edge(house: &Playhouse) -> f32 {
    let measures = house.measures();
    let (count, tread) = measures.steps;
    let radius = measures.facade.lower.diameter * 0.5;
    let last = measures.facade.wall - PILASTER * PILASTER_FOOT.1;
    (tread * (f32::from(count) - 1.0) - FIRST_RISER)
        .min(last)
        .max(radius)
}

/// The pedestal of a column at `x` along the front: from where to where
/// along it and into the building. Its top is the floor.
pub fn pedestal(house: &Playhouse, x: f32) -> (Span, Span) {
    let diameter = house.measures().facade.lower.diameter;
    let (side, axis) = (diameter * PEDESTAL, diameter * 0.5 + COLUMN_BACK);
    let front = (axis - side).min(-FIRST_RISER - 0.04);
    ((x - side, x + side), (front, axis + side))
}

/// From where to where along the front the steps go: they end against the
/// inner faces of the pedestals of the two corner columns, a finger in.
pub fn steps_across(house: &Playhouse) -> Span {
    const INTO: f32 = 0.03;
    let half = house.width_at(0.0) * 0.5;
    let mut columns = house.columns();
    let first = columns.next().unwrap_or(-half);
    let last = columns.last().unwrap_or(half);
    let side = house.measures().facade.lower.diameter * PEDESTAL - INTO;
    (first + side, last - side)
}

/// The two ends of the front, behind the corner pedestals: solid from the
/// ground to the floor, back to the wall of the arches. From where to where
/// along the front and into the building.
pub fn cheeks(house: &Playhouse) -> [(Span, Span); 2] {
    /// How far behind the face of the pedestal its flank goes on.
    const BEHIND: f32 = 0.15;
    let half = house.width_at(0.0) * 0.5;
    let (first, last) = steps_across(house);
    let depth = (
        pedestal(house, 0.0).1.0 + BEHIND,
        house.measures().facade.wall,
    );
    [((-half, first), depth), ((last, half), depth)]
}

/// The steps along the front from the ground up; the floor is not one.
/// `ground` says how high the ground is at a point of the plan, above the
/// level the theatre stands at: the front is level and the piazza is not,
/// so where it lies lower the steps go on down to it.
pub fn steps(house: &Playhouse, ground: &dyn Fn(Vec2) -> f32) -> Vec<Step> {
    /// A step whose top is less than this above the ground is not there.
    const SUNK: f32 = 0.02;
    let measures = house.measures();
    let (count, tread) = measures.steps;
    let rise = measures.floor / f32::from(count);
    let edge = floor_edge(house);
    let half = house.width_at(0.0) * 0.5;
    let count = i16::from(count);
    let step = |step: i16| Step {
        // The first one from the ground is the longest way out.
        depth: (edge - tread * f32::from(count - step), edge),
        top: f32::from(step) * rise,
    };
    let shows = |step: &Step| {
        let lowest = (0..=8_u8)
            .map(|part| house.at(half * (f32::from(part) / 4.0 - 1.0), step.depth.0))
            .map(ground)
            .fold(f32::INFINITY, f32::min);
        step.top > lowest + SUNK
    };
    let mut added: Vec<Step> = (1 - MOST_ADDED_STEPS..=0)
        .rev()
        .map(step)
        .take_while(shows)
        .collect();
    added.reverse();
    added.into_iter().chain((1..count).map(step)).collect()
}

/// How one walks into the portico of a theatre whose walls, made of `wall`,
/// stop up to `top`. Heights above the level it stands at: the ground at
/// the middle of its front.
pub fn access(house: &Playhouse, top: f32, wall: Matter, ground: &dyn Fn(Vec2) -> f32) -> Access {
    let mut site = Site {
        house,
        half: house.width_at(0.0) * 0.5,
        top,
        wall,
        access: Access::default(),
    };
    site.floors(ground);
    site.colonnade();
    site.arches();
    for (side, bays) in [
        (-1.0, &house.measures().flanks.left),
        (1.0, &house.measures().flanks.right),
    ] {
        site.end(side, bays);
        for bay in bays.iter().filter(|bay| bay.ground != Ground::Open) {
            site.recess(side, *bay);
        }
    }
    site.back();
    site.access
}

struct Site<'a> {
    house: &'a Playhouse,
    /// Half the width of the front.
    half: f32,
    top: f32,
    wall: Matter,
    access: Access,
}

impl Site<'_> {
    fn plan(&self, x: Span, depth: Span) -> [Vec2; 4] {
        [
            self.house.at(x.0, depth.0),
            self.house.at(x.1, depth.0),
            self.house.at(x.1, depth.1),
            self.house.at(x.0, depth.1),
        ]
    }

    /// A height above the floor of the portico as one above the ground.
    fn up(&self, height: f32) -> f32 {
        self.house.measures().floor + height
    }

    fn solid(&mut self, plan: impl IntoIterator<Item = Vec2>, matter: Matter) {
        if let Ok(plan) = Polygon::plan(plan) {
            let solid = Solid::new(plan, Reach::from_the_ground(self.top), matter);
            self.access.solids.push(solid);
        }
    }

    /// What is over an opening between two points, from a height above the
    /// floor up.
    fn lintel(&mut self, from: Vec2, to: Vec2, head: f32) {
        let whole = Obstacle::wall(from, to, self.top, self.wall);
        let over = Reach::between(self.up(head), self.top);
        self.access
            .walls
            .extend(over.map(|reach| whole.reaching(reach)));
    }

    fn floors(&mut self, ground: &dyn Fn(Vec2) -> f32) {
        let across = (-self.half, self.half);
        let facade = &self.house.measures().facade;
        let edge = floor_edge(self.house);
        let floor = Step {
            depth: (edge, facade.back),
            top: self.up(0.0),
        };
        let steps = steps(self.house, ground);
        let whole = cheeks(self.house).map(|(x, depth)| {
            let top = floor.top;
            (x, Step { depth, top })
        });
        let between = steps_across(self.house);
        let laid = steps.into_iter().map(|step| (between, step));
        for (across, step) in laid.chain([(across, floor)]).chain(whole) {
            let plan = self.plan(across, step.depth);
            self.access
                .floors
                .extend(Floor::new(plan, step.top, Under::Solid, Matter::Stone));
        }
    }

    /// The front: open between the columns, under the beam they carry.
    fn colonnade(&mut self) {
        let facade = &self.house.measures().facade;
        let (half, wall) = (self.half, facade.wall);
        let at = |x: f32, depth: f32| self.house.at(x, depth);
        let open = [
            (at(-half, 0.0), at(half, 0.0)),
            (at(-half, wall), at(-half, 0.0)),
            (at(half, 0.0), at(half, wall)),
        ];
        for (a, b) in open {
            self.access.gaps.push(Gap { a, b, head: None });
            self.lintel(a, b, facade.lower.head);
        }
        let radius = facade.lower.diameter * 0.5;
        let axis = radius + COLUMN_BACK;
        let columns: Vec<f32> = self.house.columns().collect();
        for x in columns {
            let round = (0..SIDES).map(|side| {
                let (sin, cos) = sin_cos(TAU * f32::from(side) / f32::from(SIDES));
                self.house
                    .at(x + radius * BASE * cos, axis + radius * BASE * sin)
            });
            self.solid(round.collect::<Vec<_>>(), Matter::Stone);
            let (across, depth) = pedestal(self.house, x);
            if let Ok(plan) = Polygon::plan(self.plan(across, depth)) {
                let reach = Reach::from_the_ground(self.up(0.0));
                let foot = Solid::new(plan, reach, Matter::Stone);
                self.access.solids.push(foot);
            }
        }
    }

    /// The wall behind the columns, open at its arches, with a pilaster
    /// behind each column.
    fn arches(&mut self) {
        let facade = &self.house.measures().facade;
        let (half, near, far) = (self.half, facade.wall, facade.wall + facade.thick);
        let radius = facade.arches.width * 0.5;
        let mut from = -half;
        let axes: Vec<f32> = self.house.axes().collect();
        for axis in axes {
            self.solid(self.plan((from, axis - radius), (near, far)), self.wall);
            let middle = f32::midpoint(near, far);
            self.lintel(
                self.house.at(axis - radius, middle),
                self.house.at(axis + radius, middle),
                facade.arches.springing,
            );
            from = axis + radius;
        }
        self.solid(self.plan((from, half), (near, far)), self.wall);
        let reach = facade.lower.diameter * PILASTER_FOOT.0;
        let out = PILASTER * PILASTER_FOOT.1;
        let columns: Vec<f32> = self.house.columns().collect();
        for x in columns {
            let across = ((x - reach).max(-half), (x + reach).min(half));
            self.solid(self.plan(across, (near - out, near)), self.wall);
        }
    }

    /// An end of the portico, behind the wall of the arches: walled, but for
    /// the arch one walks through.
    fn end(&mut self, side: f32, bays: &[Bay]) {
        let measures = self.house.measures();
        let (facade, flanks) = (&measures.facade, &measures.flanks);
        let (near, far) = (facade.wall + facade.thick, facade.back);
        let (outer, inner) = (side * self.half, side * (self.half - facade.thick));
        let across = (outer.min(inner), outer.max(inner));
        let at = |depth: f32| self.house.at(outer, depth);
        let (a, b) = (at(facade.wall), at(far));
        self.access.gaps.push(Gap { a, b, head: None });
        let radius = flanks.width * 0.5;
        let mut from = near;
        for bay in bays.iter().filter(|bay| bay.ground == Ground::Open) {
            let (start, end) = (bay.at - radius, bay.at + radius);
            self.solid(self.plan(across, (from, start.max(from))), self.wall);
            let middle = f32::midpoint(across.0, across.1);
            self.lintel(
                self.house.at(middle, start),
                self.house.at(middle, end),
                flanks.impost,
            );
            from = end;
        }
        self.solid(self.plan(across, (from, far.max(from))), self.wall);
    }

    /// A blind arch of a flank: one steps into it as far as the wall at its
    /// back, and at a door as far as its leaf, which is shut.
    fn recess(&mut self, side: f32, bay: Bay) {
        let radius = self.house.measures().flanks.width * 0.5;
        let head = self.up(self.house.measures().flanks.impost);
        let outer = side * self.house.width_at(bay.at) * 0.5;
        let at = |along: f32, deep: f32| self.house.at(outer - side * deep, bay.at + along);
        let gap = Gap {
            a: at(-radius, 0.0),
            b: at(radius, 0.0),
            head: Some(head),
        };
        let face = |from: Vec2, to: Vec2, normal: Vec2| Obstacle {
            normal,
            two_sided: false,
            ..Obstacle::wall(from, to, self.top, self.wall)
        };
        let out = self.house.along() * side;
        let ahead = -self.house.measures().towards;
        let mut walls = vec![
            face(at(-radius, 0.0), at(-radius, RECESS), ahead),
            face(at(radius, 0.0), at(radius, RECESS), -ahead),
        ];
        let mut grounds = vec![[
            at(-radius, 0.0),
            at(radius, 0.0),
            at(radius, RECESS),
            at(-radius, RECESS),
        ]];
        match door_of(bay.ground) {
            None => walls.push(face(at(-radius, RECESS), at(radius, RECESS), out)),
            Some((width, high)) => {
                let (half, leaf) = (width * 0.5, RECESS + LEAF);
                let shut = face(at(-half, leaf), at(half, leaf), out);
                let over = Reach::between(self.up(high), self.top);
                let lintel = face(at(-half, RECESS), at(half, RECESS), out);
                walls.extend(over.map(|reach| lintel.reaching(reach)));
                walls.extend([
                    face(at(-radius, RECESS), at(-half, RECESS), out),
                    face(at(half, RECESS), at(radius, RECESS), out),
                    face(at(-half, RECESS), at(-half, leaf), ahead),
                    face(at(half, RECESS), at(half, leaf), -ahead),
                    Obstacle {
                        matter: Matter::Wood,
                        ..shut
                    },
                ]);
                grounds.push([
                    at(-half, 0.0),
                    at(half, 0.0),
                    at(half, leaf),
                    at(-half, leaf),
                ]);
            }
        }
        let grounds = grounds.into_iter().map(Polygon::plan);
        self.access.grounds.extend(grounds.flatten());
        self.access.gaps.push(gap);
        self.access.walls.extend(walls);
    }

    /// The wall at the back, with its doors shut.
    fn back(&mut self) {
        let facade = &self.house.measures().facade;
        let inside = self.half - facade.thick;
        let (a, b) = (
            self.house.at(-inside, facade.back),
            self.house.at(inside, facade.back),
        );
        self.access.walls.push(Obstacle {
            normal: self.house.measures().towards,
            two_sided: false,
            ..Obstacle::wall(a, b, self.top, self.wall)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::small_theatre;

    fn theatre() -> Playhouse {
        Playhouse::new(small_theatre()).expect("a theatre")
    }

    /// The highest floor of the access at a point of the theatre, if any.
    fn floor_at(access: &Access, point: Vec2) -> Option<f32> {
        access
            .floors
            .iter()
            .filter(|floor| floor.covers(point))
            .map(Floor::height)
            .reduce(f32::max)
    }

    /// Whether a wall stops a body there, its feet that high.
    fn stopped(access: &Access, point: Vec2, feet: f32) -> bool {
        access.inside().any(|wall| {
            wall.reach.stops(feet)
                && crate::shape::distance_to_segment(point, wall.a, wall.b)
                    < crate::walk::BODY_RADIUS
        })
    }

    #[test]
    fn one_climbs_to_the_portico_between_its_columns_and_through_its_arches() {
        let house = theatre();
        let measures = house.measures();
        let access = access(&house, 30.0, Matter::Brick, &|_| 0.0);
        let axis = house.axes().next().expect("an arch");
        // Every step is one a leg climbs, and the last is the floor.
        let ends = cheeks(&house).len();
        let climbed = access.floors.len() - ends;
        let tops: Vec<f32> = access
            .floors
            .iter()
            .take(climbed)
            .map(Floor::height)
            .collect();
        // At both ends of the flight it is solid up to the floor.
        for (across, depth) in cheeks(&house) {
            let at = house.at(f32::midpoint(across.0, across.1), depth.0 + 0.05);
            assert_eq!(floor_at(&access, at), Some(measures.floor));
        }
        assert_eq!(tops.len(), usize::from(measures.steps.0));
        let mut feet = 0.0;
        for top in tops {
            assert!(
                (0.01..=crate::walk::STEP_RISE).contains(&(top - feet)),
                "{top}"
            );
            feet = top;
        }
        assert!((feet - measures.floor).abs() < 1e-5);
        // On a piazza that lies half a metre lower at one end, more steps of
        // the same height go down to it.
        let falling = |point: Vec2| {
            if point.distance(house.at(0.0, 0.0)) > 3.0 {
                -0.5
            } else {
                0.0
            }
        };
        let more = steps(&house, &falling);
        let rise = measures.floor / f32::from(measures.steps.0);
        assert_eq!(
            more.len(),
            steps(&house, &|_| 0.0).len() + ((0.5 - 0.02) / rise).ceil() as usize
        );
        assert!(more[0].top <= -0.5 + rise && more[0].depth.0 < more[1].depth.0);
        // From the piazza to the door at the back nothing is in the way.
        let mut depth = -3.0;
        while depth < measures.facade.back - 0.4 {
            let at = house.at(axis, depth);
            let feet = floor_at(&access, at).unwrap_or(0.0);
            assert!(!stopped(&access, at, feet), "{depth} m in");
            depth += 0.1;
        }
        assert!(stopped(
            &access,
            house.at(axis, measures.facade.back - 0.2),
            measures.floor
        ));
        // A column stops, and so does the pier behind it.
        let column = house.columns().nth(1).expect("a column");
        for depth in [0.2, measures.facade.wall + 0.2] {
            assert!(stopped(&access, house.at(column, depth), measures.floor));
        }
    }

    #[test]
    fn one_steps_into_a_blind_arch_of_a_flank_and_at_a_door_as_far_as_its_leaf() {
        let house = theatre();
        let measures = house.measures();
        let access = access(&house, 30.0, Matter::Brick, &|_| 0.0);
        let radius = measures.flanks.width * 0.5;
        // How near the axis of the bay somebody against it comes: the
        // distance of the first place that stops him, from outside in.
        let reached = |side: f32, bay: &Bay, along: f32| {
            let outer = side * house.width_at(bay.at) * 0.5;
            let at = |deep: f32| house.at(outer - side * deep, bay.at + along);
            (-100..100_i16)
                .map(|step| f32::from(step) * 0.01)
                .take_while(|deep| !stopped(&access, at(*deep), 0.0))
                .last()
                .expect("free outside")
        };
        let near = |found: f32, wanted: f32| (found - wanted).abs() < 0.02;
        let body = crate::walk::BODY_RADIUS;
        for (side, bays) in [(-1.0, &measures.flanks.left), (1.0, &measures.flanks.right)] {
            for bay in bays.iter().filter(|bay| bay.ground != Ground::Open) {
                let wide = door_of(bay.ground);
                let deep = if wide.is_some() {
                    RECESS + LEAF
                } else {
                    RECESS
                };
                let found = reached(side, bay, 0.0);
                assert!(near(found, deep - body), "{:?}: {found}", bay.ground);
                // Beside the door, as far as the back of the arch.
                let found = reached(side, bay, radius - body - 0.05);
                assert!(near(found, RECESS - body), "{:?}: {found}", bay.ground);
                // Beside the arch, as far as the wall: the corner of a jamb
                // is not in the way of who stands a body from it.
                let outer = side * house.width_at(bay.at) * 0.5;
                let gap = access
                    .gaps
                    .iter()
                    .find(|gap| gap.a.midpoint(gap.b).distance(house.at(outer, bay.at)) < 1e-3);
                let gap = gap.expect("the arch is open");
                assert!((gap.a.distance(gap.b) - 2.0 * radius).abs() < 1e-3);
                assert_eq!(gap.head, Some(measures.floor + measures.flanks.impost));
                // The ground goes on into it, as deep as one can be.
                let inside = house.at(outer - side * (deep - 0.01), bay.at);
                assert!(access.grounds.iter().any(|ground| ground.contains(inside)));
                let beyond = house.at(outer - side * (deep + 0.01), bay.at);
                assert!(!access.grounds.iter().any(|ground| ground.contains(beyond)));
            }
        }
    }
}
