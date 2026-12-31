//! A market hall somebody measured: a long room open on every side between
//! two rows of piers, under one roof, behind a front like a triumphal arch
//! that is wider than the room and spans the lanes beside it as well.
//!
//! A map draws such a building as a closed block. Here it is told the way
//! it was measured, and what does not hold together is refused. Whatever
//! stands in it is a plan ([`Loggia::stands`]): the world draws it there and
//! the walker stops there.
//!
//! Two pairs of numbers place everything, because the front is a little
//! askew of the room behind it. In the room, `x` runs across it from its
//! axis and `s` along the axis from the foot of the front; on the front,
//! `x` runs along it from the same foot and `z` into the building. For who
//! looks at the front from the square `x` is positive on the right. Heights
//! are above the ground at the foot of the front.

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;
use crate::math::sin_cos;
use crate::shape::Polygon;

/// How many arches a side may have.
pub const BAYS: (u8, u8) = (2, 30);
/// How long the hall may be, in metres.
pub const LENGTHS: (f32, f32) = (8.0, 120.0);
/// The least room an arch must leave to walk through it.
pub const NARROWEST: f32 = 1.2;
/// How far the outer pilasters of the sides stand out of the wall.
pub const PILASTER: f32 = 0.15;
/// The same for the inner ones, which carry the impost only.
pub const INNER_PILASTER: f32 = 0.1;
/// How far back from the edges of its pier a pilaster of the sides stops.
pub const PILASTER_BACK: f32 = 0.15;
/// How far the pilasters of the rear stand out of its wall.
pub const REAR_PILASTER: f32 = 0.3;
/// How far from the edge of the rear arch its pilasters start.
pub const REAR_ORDER: f32 = 0.45;
/// The fountains: how far their niche cuts the corner, along the wall of the
/// end and along the side; the radius of the bowl; how high its rim is.
pub const FOUNTAIN: (f32, f32, f32, f32) = (0.62, 0.62, 0.52, 0.5);
/// The posts before the rear arch that keep carts out: how far from its
/// axis, how far from the wall, half their foot, how high.
pub const POSTS: (f32, f32, f32, f32) = (0.92, 1.2, 0.18, 1.04);
/// The round posts at the corners of the rear: how far from the axis and
/// from the wall, their radius, how high.
pub const DRUMS: (f32, f32, f32, f32) = (4.4, 0.6, 0.26, 1.05);

/// From where to where.
pub type Span = (f32, f32);

/// A round arch: half its width, and the height its half circle starts at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arch {
    /// Half its width.
    pub radius: f32,
    /// Where its half circle starts.
    pub springing: f32,
}

impl Arch {
    /// The top of its half circle.
    pub fn crown(&self) -> f32 {
        self.springing + self.radius
    }
}

/// The front on the square: three arches, the middle one between two
/// pilasters on a part that stands forward.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Front {
    /// Half its width, from house to house.
    pub half: f32,
    /// How thick its wall is at the two sides.
    pub thick: f32,
    /// Half the width of the part that stands forward, and how far it does.
    pub forward: (f32, f32),
    /// The pilasters: from where to where from the axis, and how far they
    /// stand out of the part that stands forward.
    pub order: (Span, f32),
    /// The arch in the middle.
    pub middle: Arch,
    /// The arches at the sides, and how far from the axis theirs is.
    pub side: (f32, Arch),
}

/// The two rows of piers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hall {
    /// Half its width, to the outer face of the wall over the piers.
    pub half: f32,
    /// How thick that wall is.
    pub wall: f32,
    /// How many arches each side has.
    pub bays: u8,
    /// How wide a pier is.
    pub pier: f32,
    /// How long the wall is before the first arch and after the last.
    pub end: f32,
}

/// The heights of the hall and of its front.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heights {
    /// The top of the imposts of all the arches.
    pub impost: f32,
    /// The capitals of the pilasters: from where to where.
    pub capital: Span,
    /// The cornice of the front: from where to where.
    pub cornice: Span,
    /// The cornice of the hall behind it, along its sides and its rear.
    pub eaves: Span,
    /// The ridge of the roof.
    pub ridge: f32,
    /// The cornice of the attic of the front: from where to where.
    pub attic: Span,
    /// The top of the curved gable over it.
    pub top: f32,
}

/// The counters of stone, one along each side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Counters {
    /// From where to where from the axis.
    pub across: Span,
    /// How high they are along the wall and along the aisle.
    pub height: (f32, f32),
    /// How far from the two ends of the hall they stop.
    pub ends: f32,
    /// How wide the way through half way along them is; 0 where there is none.
    pub gap: f32,
}

/// What was measured of a market hall, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct LoggiaSpec {
    /// The middle of the front on the ground.
    pub foot: Vec2,
    /// Where the front looks.
    pub towards: Vec2,
    /// Where the axis of the hall goes, from the front to the rear.
    pub axis: Vec2,
    /// How long it is, from the front to the outer face of the rear wall.
    pub length: f32,
    /// The front.
    pub front: Front,
    /// The two sides.
    pub hall: Hall,
    /// The arch at the rear, and how thick its wall is.
    pub rear: (Arch, f32),
    /// The heights.
    pub heights: Heights,
    /// The counters, where somebody saw them.
    pub counters: Option<Counters>,
    /// The pale stone of counters, floor, bowls and posts.
    pub stone: Colour,
    /// The bricks of the hall behind the front, where somebody saw that they
    /// are not of its colour.
    pub bricks: Option<Colour>,
}

/// Why what was measured is not a market hall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LoggiaError {
    /// It looks nowhere, or its axis does not go in behind its front.
    #[error("the front looks nowhere, or the hall is not behind it")]
    Place,
    /// The arches of the front do not stand side by side between its ends.
    #[error("the arches of the front do not fit it")]
    Front,
    /// The arches of the sides do not fit their length.
    #[error("the arches of the sides do not fit the hall")]
    Sides,
    /// The arch of the rear does not fit its wall.
    #[error("the arch of the rear does not fit its wall")]
    Rear,
    /// A height is below the one it stands on, or an arch rises into what
    /// is over it.
    #[error("the heights do not stand one on the other")]
    Heights,
    /// The counters leave no aisle, or stand in the piers.
    #[error("the counters leave no room to walk")]
    Counters,
}

/// What stands in a market hall, each thing with its plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Brick up to the roof: a pier, a pilaster, the end of a wall.
    Pier,
    /// A counter.
    Counter,
    /// The bowl of a fountain.
    Bowl,
    /// A post of stone.
    Post,
}

/// A market hall whose measures hold together.
#[derive(Debug, Clone, PartialEq)]
pub struct Loggia {
    spec: LoggiaSpec,
}

fn within(value: f32, (low, high): Span) -> bool {
    value.is_finite() && (low..=high).contains(&value)
}

impl Loggia {
    /// Checks what was measured.
    pub fn new(mut spec: LoggiaSpec) -> Result<Self, LoggiaError> {
        use LoggiaError as E;
        spec.towards = spec.towards.try_normalize().ok_or(E::Place)?;
        spec.axis = spec.axis.try_normalize().ok_or(E::Place)?;
        // More than half an hour of the clock askew it is another building.
        let behind = spec.axis.dot(-spec.towards) > 0.96;
        if !behind || !spec.foot.is_finite() || !within(spec.length, LENGTHS) {
            return Err(E::Place);
        }
        let hall = Self { spec };
        hall.front_fits()?;
        hall.sides_fit()?;
        hall.heights_stand()?;
        hall.counters_leave_room()?;
        Ok(hall)
    }

    fn front_fits(&self) -> Result<(), LoggiaError> {
        let front = &self.spec.front;
        let ((from, to), proud) = front.order;
        let (axis, side) = front.side;
        let in_order = [
            NARROWEST * 0.5,
            front.middle.radius,
            from,
            to,
            front.forward.0,
            axis - side.radius,
            axis + side.radius,
            front.half,
        ];
        let stands = in_order.iter().all(|x| x.is_finite())
            && in_order.windows(2).all(|pair| pair[0] <= pair[1])
            && side.radius * 2.0 >= NARROWEST
            && within(front.thick, (0.3, 3.0))
            && within(front.forward.1, (0.0, 1.0))
            && within(proud, (0.0, 1.0))
            && front.half <= 40.0;
        stands.then_some(()).ok_or(LoggiaError::Front)
    }

    fn sides_fit(&self) -> Result<(), LoggiaError> {
        let (hall, (arch, thick)) = (&self.spec.hall, self.spec.rear);
        let fits = (BAYS.0..=BAYS.1).contains(&hall.bays)
            && within(hall.wall, (0.3, 2.0))
            && within(hall.pier, (2.0 * PILASTER_BACK + 0.2, 6.0))
            && within(hall.half, (1.5, self.spec.front.half))
            && within(hall.end, (self.spec.front.thick, self.spec.length * 0.5))
            && self.opening() >= NARROWEST;
        if !fits {
            return Err(LoggiaError::Sides);
        }
        let rear = within(arch.radius, (NARROWEST * 0.5, hall.half - hall.wall))
            && within(thick, (0.3, hall.end));
        rear.then_some(()).ok_or(LoggiaError::Rear)
    }

    fn heights_stand(&self) -> Result<(), LoggiaError> {
        let high = &self.spec.heights;
        let up = [
            2.0,
            high.impost,
            high.capital.0,
            high.capital.1,
            high.eaves.0,
            high.eaves.1,
            high.ridge,
        ];
        let front = [
            high.capital.1,
            high.cornice.0,
            high.cornice.1,
            high.attic.0,
            high.attic.1,
            high.top,
        ];
        let rises = |heights: &[f32]| {
            heights.iter().all(|height| height.is_finite())
                && heights.windows(2).all(|pair| pair[0] < pair[1])
        };
        let (front_arches, rear) = (self.spec.front, self.spec.rear.0);
        let arches = [front_arches.middle, front_arches.side.1, rear, self.arch()];
        let under = arches.iter().all(|arch| {
            within(
                arch.springing,
                (high.impost - 0.5, high.eaves.0 - arch.radius),
            )
        });
        (rises(&up) && rises(&front) && under)
            .then_some(())
            .ok_or(LoggiaError::Heights)
    }

    fn counters_leave_room(&self) -> Result<(), LoggiaError> {
        let Some(counters) = self.spec.counters else {
            return Ok(());
        };
        let inside = self.spec.hall.half - self.spec.hall.wall - INNER_PILASTER;
        let (near, far) = counters.across;
        let room = within(near, (NARROWEST * 0.5, far - 0.2))
            && within(far, (near, inside))
            && within(counters.height.0, (0.35, 1.3))
            && within(counters.height.1, (0.35, counters.height.0))
            && within(
                counters.ends,
                (self.spec.front.thick, self.spec.length * 0.4),
            )
            && within(counters.gap, (0.0, self.spec.length * 0.2));
        room.then_some(()).ok_or(LoggiaError::Counters)
    }

    /// Everything that was measured.
    pub fn measures(&self) -> &LoggiaSpec {
        &self.spec
    }

    /// A point of the room: across it, along it.
    pub fn at(&self, x: f32, s: f32) -> Vec2 {
        self.spec.foot + self.across() * x + self.spec.axis * s
    }

    /// Where `x` grows across the room.
    pub fn across(&self) -> Vec2 {
        // The right of who walks in along the axis.
        Vec2::new(self.spec.axis.y, -self.spec.axis.x)
    }

    /// A point of the front: along it, into the building.
    pub fn on_the_front(&self, x: f32, z: f32) -> Vec2 {
        self.spec.foot + self.along() * x - self.spec.towards * z
    }

    /// Where `x` grows along the front: the right of who looks at it.
    pub fn along(&self) -> Vec2 {
        Vec2::new(-self.spec.towards.y, self.spec.towards.x)
    }

    /// How far along the room the back of the front is, at `x` across it.
    pub fn behind_the_front(&self, x: f32) -> f32 {
        let into = -self.spec.towards;
        (self.spec.front.thick - self.across().dot(into) * x) / self.spec.axis.dot(into)
    }

    /// How wide the arches of the sides are.
    pub fn opening(&self) -> f32 {
        let (hall, bays) = (&self.spec.hall, f32::from(self.spec.hall.bays));
        (self.spec.length - 2.0 * hall.end - (bays - 1.0) * hall.pier) / bays
    }

    /// The arch of the sides.
    pub fn arch(&self) -> Arch {
        let radius = self.opening() * 0.5;
        // All the arches spring from imposts at one height; a wider one from
        // right over it.
        Arch {
            radius,
            springing: self.spec.heights.impost - 0.03,
        }
    }

    /// The arches of a side, one after the other: from where to where along
    /// the room.
    pub fn openings(&self) -> impl Iterator<Item = Span> + '_ {
        let (wide, pier) = (self.opening(), self.spec.hall.pier);
        (0..self.spec.hall.bays).map(move |bay| {
            let from = self.spec.hall.end + f32::from(bay) * (wide + pier);
            (from, from + wide)
        })
    }

    /// The piers between them.
    pub fn piers(&self) -> Vec<Span> {
        let arches: Vec<Span> = self.openings().collect();
        arches
            .windows(2)
            .map(|pair| (pair[0].1, pair[1].0))
            .collect()
    }

    /// The pilasters of a side: one on every pier, half ones beside the
    /// first arch and the last, one at the corner of the rear.
    pub fn pilasters(&self) -> Vec<Span> {
        let back = PILASTER_BACK;
        let (length, end) = (self.spec.length, self.spec.hall.end);
        let half = (self.spec.hall.pier * 0.5).min((end - self.spec.front.thick) * 0.6);
        let mut found = vec![(end - half - back, end - back)];
        found.extend(
            self.piers()
                .iter()
                .map(|pier| (pier.0 + back, pier.1 - back)),
        );
        found.push((length - end + back, length - end + half + back));
        found.push((length - half * 0.9, length));
        found
    }

    /// The outline of the building: the front from house to house, and the
    /// hall behind it. Counter-clockwise.
    pub fn outline(&self) -> Vec<Vec2> {
        let (front, half) = (&self.spec.front, self.spec.hall.half);
        let into = |x: f32| self.at(x, self.behind_the_front(x));
        vec![
            self.on_the_front(-front.half, 0.0),
            self.on_the_front(-front.half, front.thick),
            into(-half),
            self.at(-half, self.spec.length),
            self.at(half, self.spec.length),
            into(half),
            self.on_the_front(front.half, front.thick),
            self.on_the_front(front.half, 0.0),
        ]
        .into_iter()
        .rev()
        .collect()
    }

    /// A box on the front.
    fn front_box(&self, x: Span, z: Span) -> Vec<Vec2> {
        [(x.0, z.0), (x.1, z.0), (x.1, z.1), (x.0, z.1)]
            .map(|(x, z)| self.on_the_front(x, z))
            .to_vec()
    }

    /// A box in the room.
    fn room_box(&self, x: Span, s: Span) -> Vec<Vec2> {
        [(x.0, s.0), (x.1, s.0), (x.1, s.1), (x.0, s.1)]
            .map(|(x, s)| self.at(x, s))
            .to_vec()
    }

    /// The four corners of the room where the fountains are: the two points
    /// the niche goes between, the one on the wall of the end first, and the
    /// corner behind it.
    pub fn corners(&self) -> [[Vec2; 3]; 4] {
        let hall = &self.spec.hall;
        let inside = hall.half - hall.wall;
        let (along_end, along_side, ..) = FOUNTAIN;
        let far = self.spec.length - self.spec.rear.1;
        let front = |side: f32| {
            let near = |x: f32| self.at(x * side, self.behind_the_front(x * side));
            let start = self.behind_the_front(inside * side);
            [
                near(inside - along_end),
                self.at(inside * side, start + along_side),
                near(inside),
            ]
        };
        let rear = |side: f32| {
            [
                self.at((inside - along_end) * side, far),
                self.at(inside * side, far - along_side),
                self.at(inside * side, far),
            ]
        };
        [front(-1.0), front(1.0), rear(-1.0), rear(1.0)]
    }

    /// From where to where along the room the counters go: once, or twice
    /// with a way through between.
    pub fn rows(&self, counters: &Counters) -> Vec<Span> {
        let (from, to) = (counters.ends, self.spec.length - counters.ends);
        if counters.gap <= 0.0 {
            return vec![(from, to)];
        }
        let middle = self.spec.length * 0.5;
        let half = counters.gap * 0.5;
        vec![(from, middle - half), (middle + half, to)]
    }

    /// Everything that stands there, with its plan and how high it stops a
    /// body; `None` is as high as the roof.
    pub fn stands(&self) -> Vec<(Standing, Polygon, Option<f32>)> {
        let mut found: Vec<(Standing, Vec<Vec2>, Option<f32>)> = self
            .front_piers()
            .into_iter()
            .chain(self.side_piers())
            .map(|plan| (Standing::Pier, plan, None))
            .collect();
        for corner in self.corners() {
            found.push((Standing::Pier, corner.to_vec(), None));
            found.push((Standing::Bowl, bowl(&corner), Some(FOUNTAIN.3)));
        }
        if let Some(counters) = self.spec.counters {
            let (near, far) = counters.across;
            for across in [(-far, -near), (near, far)] {
                for along in self.rows(&counters) {
                    let plan = self.room_box(across, along);
                    found.push((Standing::Counter, plan, Some(counters.height.0)));
                }
            }
        }
        for side in [-1.0, 1.0] {
            let (x, out, half, high) = POSTS;
            let (x, s) = (x * side, self.spec.length + out);
            let plan = self.room_box((x - half, x + half), (s - half, s + half));
            found.push((Standing::Post, plan, Some(high)));
            let (x, out, radius, high) = DRUMS;
            let middle = self.at(x * side, self.spec.length + out);
            let plan = (0..8).map(|step| {
                let (sin, cos) = sin_cos(crate::math::TAU * (step as f32) / 8.0);
                middle + Vec2::new(cos, sin) * radius
            });
            found.push((Standing::Post, plan.collect(), Some(high)));
        }
        found
            .into_iter()
            .filter_map(|(what, plan, top)| Some((what, Polygon::plan(plan).ok()?, top)))
            .collect()
    }

    fn front_piers(&self) -> Vec<Vec<Vec2>> {
        let front = &self.spec.front;
        let ((from, to), proud) = front.order;
        let (wide, forward) = front.forward;
        let (axis, arch) = front.side;
        let deep = (0.0, front.thick);
        let one = |side: f32| {
            let across = |a: f32, b: f32| ((a * side).min(b * side), (a * side).max(b * side));
            [
                self.front_box(across(axis + arch.radius, front.half), deep),
                self.front_box(across(front.middle.radius, axis - arch.radius), deep),
                self.front_box(across(front.middle.radius, wide), (-forward, 0.0)),
                self.front_box(across(from, to), (-forward - proud, -forward)),
            ]
        };
        one(-1.0).into_iter().chain(one(1.0)).collect()
    }

    fn side_piers(&self) -> Vec<Vec<Vec2>> {
        let (hall, length) = (&self.spec.hall, self.spec.length);
        let (arch, thick) = self.spec.rear;
        let (outer, inner) = (hall.half, hall.half - hall.wall);
        let mut found = Vec::new();
        for side in [-1.0_f32, 1.0] {
            let across = |a: f32, b: f32| ((a * side).min(b * side), (a * side).max(b * side));
            let start = self.behind_the_front(outer * side) - 0.05;
            let walls = self
                .piers()
                .into_iter()
                .chain([(start, hall.end), (length - hall.end, length)]);
            found.extend(walls.map(|along| self.room_box(across(inner, outer), along)));
            for along in self.pilasters() {
                found.push(self.room_box(across(outer, outer + PILASTER), along));
            }
            for (from, to) in self.piers() {
                let along = (from + PILASTER_BACK, to - PILASTER_BACK);
                found.push(self.room_box(across(inner - INNER_PILASTER, inner), along));
            }
            let rear = across(arch.radius, outer);
            found.push(self.room_box(rear, (length - thick, length)));
            let order = across(arch.radius + REAR_ORDER, outer + PILASTER);
            found.push(self.room_box(order, (length, length + REAR_PILASTER)));
        }
        found
    }
}

/// The plan of the bowl of a fountain before its niche: half a circle.
fn bowl([a, b, corner]: &[Vec2; 3]) -> Vec<Vec2> {
    let middle = a.midpoint(*b);
    let along = (*b - *a).normalize_or(Vec2::X);
    let mut out = Vec2::new(along.y, -along.x);
    if out.dot(*corner - middle) > 0.0 {
        out = -out;
    }
    (0..=8)
        .map(|step| {
            let (sin, cos) = sin_cos(crate::math::PI * (step as f32) / 8.0);
            middle + (along * cos + out * sin) * FOUNTAIN.2
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::small_hall;

    fn hall() -> Loggia {
        Loggia::new(small_hall()).expect("a hall")
    }

    #[test]
    fn its_outline_is_the_front_and_the_hall_behind_it() {
        let hall = hall();
        let outline = Polygon::new(hall.outline()).expect("an outline");
        let area = 13.0 * 0.65 + 6.1 * (21.0 - 0.65);
        assert!((outline.area() - area).abs() < 1.0, "{}", outline.area());
        // The front looks south: its right, for who looks at it, is east.
        assert_eq!(hall.on_the_front(6.5, 0.0), Vec2::new(6.5, 0.0));
        assert!(hall.at(3.0, 10.0).x > 3.0 && hall.at(3.0, 10.0).y > 9.5);
    }

    #[test]
    fn arches_and_piers_fill_a_side_from_one_end_to_the_other() {
        let hall = hall();
        let arches: Vec<Span> = hall.openings().collect();
        assert_eq!((arches.len(), hall.piers().len()), (4, 3));
        assert!((arches[0].0 - 2.17).abs() < 1e-5);
        assert!((arches[3].1 - (21.0 - 2.17)).abs() < 1e-4);
        // One pilaster on each pier, two half ones, one at the corner.
        assert_eq!(hall.pilasters().len(), 6);
    }

    #[test]
    fn nothing_stands_in_an_arch_or_in_the_aisle() {
        let hall = hall();
        let stands = hall.stands();
        let free = |point: Vec2| !stands.iter().any(|(_, plan, _)| plan.contains(point));
        for s in 0..20 {
            assert!(free(hall.at(0.0, s as f32)), "{s} m in");
        }
        for (from, to) in hall.openings() {
            for x in [-2.7, 2.7] {
                assert!(free(hall.at(x, f32::midpoint(from, to))));
            }
        }
        assert!(free(hall.on_the_front(4.91, 0.3)) && free(hall.on_the_front(-4.91, 0.3)));
        // The counters are where they were said to be.
        assert!(!free(hall.at(1.5, 10.0)) && !free(hall.at(-1.5, 10.0)));
        assert!(free(hall.at(2.1, 10.0)), "behind a counter");
    }

    fn refused(change: impl FnOnce(&mut LoggiaSpec)) -> LoggiaError {
        let mut spec = small_hall();
        change(&mut spec);
        Loggia::new(spec).expect_err("refused")
    }

    #[test]
    fn what_does_not_hold_together_is_refused() {
        use LoggiaError as E;
        assert_eq!(refused(|spec| spec.towards = Vec2::ZERO), E::Place);
        assert_eq!(refused(|spec| spec.axis = Vec2::X), E::Place);
        assert_eq!(refused(|spec| spec.length = f32::NAN), E::Place);
        // A side arch across a pilaster, one past the end of the front.
        assert_eq!(refused(|spec| spec.front.side.0 = 4.0), E::Front);
        assert_eq!(refused(|spec| spec.front.half = 6.0), E::Front);
        // More arches than the side has room for.
        assert_eq!(refused(|spec| spec.hall.bays = 8), E::Sides);
        assert_eq!(refused(|spec| spec.rear.0.radius = 2.5), E::Rear);
        // An arch into the cornice, a ridge under the eaves.
        assert_eq!(
            refused(|spec| spec.front.middle.springing = 6.5),
            E::Heights
        );
        assert_eq!(refused(|spec| spec.heights.ridge = 7.4), E::Heights);
        let no_aisle = |spec: &mut LoggiaSpec| {
            spec.counters = Some(Counters {
                across: (0.3, 1.0),
                height: (0.8, 0.7),
                ends: 3.0,
                gap: 0.0,
            });
        };
        assert_eq!(refused(no_aisle), E::Counters);
    }

    #[test]
    fn a_measured_hall_stands_where_it_was_measured_and_one_walks_through_it() {
        use crate::city::{BuildingKind, BuildingSpec, City, ElementId};
        use crate::fixtures;
        use crate::walk::BODY_RADIUS;

        let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
        let mut spec = BuildingSpec::new(ElementId(7), square.to_vec(), BuildingKind::Civic);
        let mut measures = small_hall();
        measures.foot = Vec2::new(300.0, 0.0);
        spec.loggia = Some(measures);
        let building = crate::city::Building::new(spec).expect("a building");
        assert!((building.eaves() - 7.42).abs() < 1e-5);
        let hall = building.loggia().expect("the hall").clone();
        let mut parts = fixtures::district_parts();
        parts.buildings.push(building);
        let city = City::new(parts).expect("a city");
        let free = |point: Vec2| city.is_free(point, BODY_RADIUS);
        // Down the aisle from the square to the lane behind.
        for step in 0..46 {
            let s = step as f32 * 0.5 - 1.0;
            assert!(free(hall.at(0.0, s)), "{s} m in");
        }
        // Through every arch, up to the counter; not through a pier.
        for (from, to) in hall.openings() {
            assert!(free(hall.at(2.7, f32::midpoint(from, to))));
        }
        for (from, to) in hall.piers() {
            assert!(!free(hall.at(2.7, f32::midpoint(from, to))));
        }
        assert!(!free(hall.at(1.5, 10.0)), "on a counter");
    }
}
