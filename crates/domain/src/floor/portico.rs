//! How one walks into the portico of a front on an arcade
//! ([`ArcadeFront`]): through its arches, up its steps, around its piers,
//! as far as the wall at the back, around the corner where it goes on along
//! a flank, up the stair built against a side and into the doorway it
//! leads to, as far as the dark in it.
//!
//! Which steps and which floors there are the front says itself
//! ([`ArcadeFront::treads`], [`Flight::climb`](crate::front::Flight::climb)):
//! they are drawn from there too, so what carries is what one sees. Here is
//! what stops: the piers, the pedestals and the columns before them, the
//! walls. The measures this shares with the drawing are constants of this
//! module.

use glam::Vec2;

use super::{Access, Floor, Gap, Obstacle, Reach, Solid, Under};
use crate::front::climb::{COPING, Climb, PARAPET, Slab, Turn};
use crate::front::{ArcadeFront, Beyond, Filling, FlankArch, Hand, Order, Ramps, Stair};
use crate::matter::Matter;
use crate::shape::Polygon;

/// How much of a column at the end of a front stands clear of the wall, as
/// a share of its diameter.
pub const COLUMN_CLEAR: f32 = 0.78;
/// How much wider than the shaft the pedestal of such a column is, on each side.
pub const PEDESTAL_MARGIN: f32 = 0.14;
/// The pedestal of a pilaster on the face of a pier: where it starts and
/// ends above the floor, how wide it is, how far out it stands.
pub const PEDESTAL: (f32, f32, f32, f32) = (0.23, 1.39, 1.26, 0.24);
/// How much wider the plinth under it is on each side, and how much further
/// out: it goes down to the ground.
pub const PEDESTAL_FOOT: (f32, f32) = (0.05, 0.06);
/// How much of a half column stands out of its pier, as a share of its
/// diameter: the rest of it is in the pier.
pub const RESPOND_CLEAR: f32 = 0.3;
/// The plinth under a pier with its half columns: how far it reaches past
/// them into the arch, and out of the two faces of the wall.
pub const RESPOND_PLINTH: (f32, f32) = (0.35, 0.15);
/// How much of an arch a plinth takes on each side, at most, as a share of
/// half its span: a narrow door stays one that is walked through.
const PLINTH_SHARE: f32 = 0.16;
/// A pier wider than the first is a piece of wall: it has a plinth only
/// under its half columns, as wide as the second.
pub const PIECE_OF_WALL: (f32, f32) = (2.0, 0.6);
/// The rail of a stair of two flights: how high its top is above the steps,
/// how high and how wide it is.
pub const RAIL: (f32, f32, f32) = (0.97, 0.15, 0.24);
/// How wide such a pilaster is.
pub const PILASTER: f32 = 0.96;
/// How thick the wall is at the far end of an arm of the portico.
pub const FAR_WALL: f32 = 0.9;
/// The pier at the corner of the two walls at the back, where a portico
/// turns: how wide its two faces are, how far it stands out of them, how
/// high the stone at its foot goes above the floor of the portico.
pub const CORNER: (f32, f32, f32) = (1.1, 0.12, 1.35);
/// How far behind the face of the wall the dark of a doorway is: as far as
/// one steps into it.
pub const DOORWAY: f32 = 0.8;
/// How far before the wall the threshold of a doorway begins.
const LAP: f32 = 0.05;
/// The cap of the pier of a stair, and the plinth of the beast on it: how
/// high they are.
pub const PIER_CAP: f32 = 0.18;
/// See [`PIER_CAP`].
pub const BEAST_PLINTH: f32 = 0.16;
/// How far inside the pier the beast ends, along it and across it.
const BEAST_IN: Span = (-0.08, 0.05);
/// How far from the line of the front the middle of a stretch of outline
/// may be and still be the front, in metres.
const ON_THE_FRONT: f32 = 0.3;
/// How far from the direction of the front a stretch of outline may turn
/// and still be the front (cosine).
const PARALLEL: f32 = 0.99;
/// A stretch of wall shorter than this is not there, in metres.
const NOTHING: f32 = 0.02;

type Span = (f32, f32);

/// Whether the stretch `a`–`b` of the outline of a building is part of its
/// front on an arcade: built as the front, not as a plain wall.
pub fn lies_on(front: &ArcadeFront, a: Vec2, b: Vec2) -> bool {
    let from_the_left = a.midpoint(b) - front.from();
    let direction = (b - a).normalize_or_zero();
    from_the_left.dot(front.towards()).abs() < ON_THE_FRONT
        && direction.dot(front.along()).abs() > PARALLEL
        && (-0.1..=front.length() + 0.1).contains(&from_the_left.dot(front.along()))
}

/// Where each pier of a front starts and ends along it: the two at the
/// ends and those between the arches.
pub fn piers(front: &ArcadeFront) -> Vec<Span> {
    let radius = front.radius();
    between(
        front
            .axes()
            .map(|axis| (axis - radius, axis + radius))
            .collect(),
        (0.0, front.length()),
    )
}

/// Where the plinths under a pier with half columns start and end along the
/// front, for a pier `from`–`to` with an arch on its left, on its right
/// (`arches`) or not.
pub fn plinths(front: &ArcadeFront, (from, to): Span, arches: (bool, bool)) -> Vec<Span> {
    let into = RESPOND_PLINTH.0.min(front.radius() * PLINTH_SHARE);
    let past = |arch: bool| if arch { into } else { 0.04 };
    let (left, right) = (from - past(arches.0), to + past(arches.1));
    if to - from <= PIECE_OF_WALL.0 {
        return vec![(left, right)];
    }
    let under = [
        arches.0.then_some((left, from + PIECE_OF_WALL.1)),
        arches.1.then_some((to - PIECE_OF_WALL.1, right)),
    ];
    under.into_iter().flatten().collect()
}

/// The middles of the piers of a flank that have a pilaster, from the
/// corner on: those between two arches and, where the portico goes on
/// behind them, the one the last arch rests on.
pub fn flank_piers(front: &ArcadeFront, hand: Hand) -> Vec<f32> {
    let Some((flank, length)) = front.flank(hand) else {
        return Vec::new();
    };
    let mut middles: Vec<f32> = flank
        .arches
        .windows(2)
        .map(|pair| f32::midpoint(pair[0].span().1, pair[1].span().0))
        .collect();
    let last = flank
        .arches
        .last()
        .map(|arch| arch.span().1 + front.pier() * 0.5)
        .filter(|at| flank.beyond == Beyond::Street && at + PILASTER * 0.5 <= length);
    middles.extend(last);
    middles
}

/// What is left of `whole` between the open stretches.
fn between(open: Vec<Span>, whole: Span) -> Vec<Span> {
    let (mut solid, mut from) = (Vec::with_capacity(open.len() + 1), whole.0);
    for (start, end) in open {
        solid.push((from, start));
        from = end;
    }
    solid.push((from, whole.1));
    solid.retain(|(from, to)| to - from > NOTHING);
    solid
}

/// How one walks into the portico of `front`, a front of the building with
/// this `outline` that begins `base` metres above the level it stands at:
/// the arches are open, piers and walls stop up to `top`, the steps and
/// the floor carry, and the stairs against its sides. `wall` is what the
/// walls of the building are made of; `ground` says how high the ground is
/// at a point of the plan, measured from the level the building stands at.
pub fn access(
    front: &ArcadeFront,
    outline: &Polygon,
    (base, top): (f32, f32),
    wall: Matter,
    ground: &dyn Fn(Vec2) -> f32,
) -> Access {
    let mut site = Site {
        front,
        base,
        top,
        wall,
        access: Access::default(),
    };
    if !front.is_walled() {
        site.arcade(outline);
        for hand in [Hand::Left, Hand::Right] {
            site.end(hand);
        }
        site.back();
        let above = |point: Vec2| ground(point) - base;
        for tread in front.treads(&above) {
            site.floor(tread.plan, tread.top + base);
        }
    }
    for (from, to) in outline.edges() {
        site.stair((from, to), ground);
        site.doorways((from, to));
    }
    site.access
}

/// The front an access is worked out for, and what was found so far.
struct Site<'a> {
    front: &'a ArcadeFront,
    base: f32,
    top: f32,
    wall: Matter,
    access: Access,
}

impl Site<'_> {
    /// How high the arches spring: under it one walks, over it is wall.
    fn springing(&self) -> f32 {
        self.base + self.front.floor() + self.front.springing()
    }

    /// Something solid on the plan, from the ground to `top`.
    fn solid(&mut self, plan: impl IntoIterator<Item = Vec2>, top: f32, matter: Matter) {
        if let Ok(plan) = Polygon::plan(plan) {
            let solid = Solid::new(plan, Reach::from_the_ground(top), matter);
            self.access.solids.push(solid);
        }
    }

    /// The wall over an opening between two points.
    fn lintel(&mut self, from: Vec2, to: Vec2) {
        let whole = Obstacle::wall(from, to, self.top, self.wall);
        let over = Reach::between(self.springing(), self.top);
        self.access
            .walls
            .extend(over.map(|reach| whole.reaching(reach)));
    }

    fn floor(&mut self, plan: [Vec2; 4], height: f32) {
        self.access
            .floors
            .extend(Floor::new(plan, height, Under::Solid, Matter::Paving));
    }

    /// The front itself: open between its piers, with what stands before them.
    fn arcade(&mut self, outline: &Polygon) {
        let front = self.front;
        let place = |x: f32, z: f32| front.at(x, z);
        self.access.gaps.extend(
            outline
                .edges()
                .filter(|&(a, b)| lies_on(front, a, b))
                .map(|(a, b)| Gap { a, b, head: None }),
        );
        let piers = piers(front);
        let last = piers.len().saturating_sub(1);
        for (index, &pier) in piers.iter().enumerate() {
            let plan = pier_plan(front, pier, (index > 0, index < last));
            let plan: Vec<Vec2> = plan.into_iter().map(|(x, z)| place(x, z)).collect();
            self.solid(plan, self.top, self.wall);
            match front.order() {
                Order::Pilasters if index > 0 && index < last => {
                    self.pedestal(&place, f32::midpoint(pier.0, pier.1));
                }
                Order::Pilasters => {}
                Order::Responds(respond) => {
                    let z = (-RESPOND_PLINTH.1, front.thick() + RESPOND_PLINTH.1);
                    let top = self.base + front.floor() + respond.plinth;
                    for x in plinths(front, pier, (index > 0, index < last)) {
                        let plinth = corners(x, z).map(|(x, z)| place(x, z));
                        self.solid(plinth, top, Matter::Stone);
                    }
                }
            }
        }
        let (radius, middle) = (front.radius(), front.thick() * 0.5);
        for axis in front.axes() {
            let (left, right) = (place(axis - radius, middle), place(axis + radius, middle));
            self.lintel(left, right);
            // Behind bars one sees the hall, and does not walk into it.
            if front.gothic().grate.is_some() {
                let bars = Obstacle::wall(left, right, self.top, Matter::Iron);
                self.access.walls.push(bars);
            }
            // A gate is shut: one looks over it and stays outside.
            if let Some(high) = front.gothic().portal.and_then(|portal| portal.gate) {
                let top = self.base + front.floor() + high;
                self.access
                    .walls
                    .push(Obstacle::wall(left, right, top, Matter::Iron));
            }
        }
        if let Stair::Ramps(ramps) = front.stair() {
            self.balustrade(&ramps);
        }
        self.columns();
    }

    /// The balustrade of a stair of two flights: along the landing, and
    /// down each flight on its open side.
    fn balustrade(&mut self, ramps: &Ramps) {
        let front = self.front;
        let landing = self.base + front.floor() - ramps.up;
        let foot = landing - ramps.rise;
        let (left, right) = (-ramps.beyond, front.length() + ramps.beyond);
        let (out, inside) = (-ramps.depth, (0.0, 1.0));
        let line = [
            (left - ramps.run, out, foot),
            (left, out, landing),
            (right, out, landing),
            (right + ramps.run, out, foot),
        ];
        let place = |x: f32, z: f32| front.at(x, z);
        for pair in line.windows(2) {
            self.rising(
                (pair[0], pair[1], inside),
                (RAIL.0, RAIL.2),
                Matter::Stone,
                &place,
            );
        }
    }

    /// The pedestal of a pilaster, before the pier it stands against.
    fn pedestal(&mut self, place: &dyn Fn(f32, f32) -> Vec2, middle: f32) {
        let half = PEDESTAL.2 * 0.5 + PEDESTAL_FOOT.0;
        let out = PEDESTAL.3 + PEDESTAL_FOOT.1;
        let plan = corners((middle - half, middle + half), (-out, 0.0));
        let top = self.base + self.front.floor() + PEDESTAL.1;
        self.solid(plan.map(|(x, z)| place(x, z)), top, Matter::Stone);
    }

    /// The columns on their pedestals against the piers at the two ends, and
    /// around the corner where the building turns square.
    fn columns(&mut self) {
        let front = self.front;
        let Some(column) = front.column() else {
            return;
        };
        let half = column.diameter * 0.5 + PEDESTAL_MARGIN + PEDESTAL_FOOT.0;
        // From the wall to the front of the pedestal.
        let proud = column.diameter * COLUMN_CLEAR - column.diameter * 0.5 + half;
        let ((first, last), length) = (front.corners(), front.length());
        let (left, right) = front.square_ends();
        let across = |pier: f32| (pier * 0.5 - half, pier * 0.5 + half);
        let mut plans = vec![
            corners(across(first), (-proud, 0.0)),
            corners(
                (length - across(last).1, length - across(last).0),
                (-proud, 0.0),
            ),
        ];
        if left {
            plans.push(corners((-proud, 0.0), across(first)));
        }
        if right {
            plans.push(corners((length, length + proud), across(last)));
        }
        for plan in plans {
            let plan = plan.map(|(x, z)| front.at(x, z));
            self.solid(plan, self.top, Matter::Stone);
        }
    }

    /// An end of the portico: walled, or turned to a flank of the building.
    fn end(&mut self, hand: Hand) {
        let front = self.front;
        let place = |along: f32, deep: f32| front.beside(hand, along, deep);
        let (thick, depth) = (front.thick(), front.depth());
        let Some((flank, length)) = front.flank(hand) else {
            let wall = Obstacle::wall(place(thick, 0.0), place(depth, 0.0), self.top, self.wall);
            self.access.walls.push(wall);
            return;
        };
        let street = flank.beyond == Beyond::Street;
        // As far as one sees its inner face from the portico.
        let far = if street { length } else { depth };
        let (a, b) = (place(0.0, 0.0), place(far, 0.0));
        self.access.gaps.push(Gap { a, b, head: None });
        let arches: Vec<Span> = flank
            .arches
            .iter()
            .map(FlankArch::span)
            .filter(|(_, to)| *to <= far)
            .collect();
        for &(from, to) in &arches {
            self.lintel(place(from, thick * 0.5), place(to, thick * 0.5));
        }
        // The pier at the corner is the last of the front.
        for solid in between(arches, (thick, far)) {
            let plan = corners(solid, (0.0, thick));
            self.solid(plan.map(|(x, z)| place(x, z)), self.top, self.wall);
        }
        for middle in flank_piers(front, hand) {
            self.pedestal(&place, middle);
        }
        if street {
            self.arm(hand, length);
        }
    }

    /// The arm of the portico along a flank, on the level of the street: the
    /// wall at its back, the pier where that wall turns, the arch at its end.
    fn arm(&mut self, hand: Hand, length: f32) {
        let front = self.front;
        let place = |along: f32, deep: f32| front.beside(hand, along, deep);
        let (thick, depth, radius) = (front.thick(), front.depth(), front.radius());
        let inside = corners((0.0, length), (0.0, depth)).map(|(x, z)| place(x, z));
        self.access.grounds.extend(Polygon::new(inside));
        self.back_wall(
            place(depth, depth),
            place(length, depth),
            place(length, 0.0),
        );
        let (wide, proud, _) = CORNER;
        let pier = corners((depth - proud, depth + wide), (depth - proud, depth + wide));
        self.solid(pier.map(|(x, z)| place(x, z)), self.top, Matter::Stone);
        // The way out, half way between the piers and the wall at the back.
        let middle = f32::midpoint(thick, depth);
        let open = (middle - radius, middle + radius);
        let (a, b) = (place(length, open.0), place(length, open.1));
        let head = Some(self.springing());
        self.access.gaps.push(Gap { a, b, head });
        let far = (length - FAR_WALL, length);
        for solid in between(vec![open], (thick, depth)) {
            let plan = corners(far, solid);
            self.solid(plan.map(|(x, z)| place(x, z)), self.top, self.wall);
        }
    }

    /// The wall at the back of the portico, with its doors shut.
    fn back(&mut self) {
        let front = self.front;
        let ((from, to), depth) = (front.raised(), front.depth());
        self.back_wall(
            front.at(from, depth),
            front.at(to, depth),
            front.at(from, 0.0),
        );
    }

    /// A wall with the inside of the building behind it: one stands only on
    /// the side `before` is.
    fn back_wall(&mut self, from: Vec2, to: Vec2, before: Vec2) {
        let wall = Obstacle::wall(from, to, self.top, self.wall);
        let faces = (before - from).dot(wall.normal) >= 0.0;
        self.access.walls.push(Obstacle {
            normal: if faces { wall.normal } else { -wall.normal },
            two_sided: false,
            ..wall
        });
    }

    /// The stair built against a side wall of the building, if there is one:
    /// its steps, and the parapet on its open side.
    fn stair(&mut self, (from, to): (Vec2, Vec2), ground: &dyn Fn(Vec2) -> f32) {
        let Some(along) = (to - from).try_normalize() else {
            return;
        };
        let seen = self
            .front
            .openings_along(from, along, from.distance(to))
            .stair;
        let Some(flight) = seen else { return };
        let inwards = Vec2::new(-along.y, along.x);
        let place = |x: f32, z: f32| from + along * x + inwards * z;
        let floor = self.base + self.front.floor();
        let Some(climb) = flight.climb(floor, &|x, z| ground(place(x, z))) else {
            return;
        };
        for slab in &climb.slabs {
            let plan = corners(slab.x, slab.z).map(|(x, z)| place(x, z));
            let under = slab.under.map_or(Under::Solid, Under::Open);
            self.access
                .floors
                .extend(Floor::new(plan, slab.top, under, Matter::Paving));
        }
        self.parapet(&climb, &place);
        if let (Some(high), Some(pier)) = (flight.trim.beast, climb.pier()) {
            // On the pier, between the feet and the head of who flies by.
            let (x, z) = beast_on(&pier);
            let foot = pier.top + PIER_CAP + BEAST_PLINTH;
            let plan = corners(x, z).map(|(x, z)| place(x, z));
            if let (Ok(plan), Some(reach)) =
                (Polygon::plan(plan), Reach::between(pier.top, foot + high))
            {
                let beast = Solid::new(plan, reach, Matter::Marble);
                self.access.solids.push(beast);
            }
        }
        if let Some(arch) = climb.arch {
            // The two ends of the arch: walls from the ground to its curve.
            for (x, inwards) in [(arch.from, 1.0), (arch.to, -1.0)] {
                let top = arch.open_at(x).unwrap_or(arch.crown);
                let jamb = Obstacle::wall(place(x, -flight.width), place(x, 0.0), top, self.wall);
                self.access.walls.push(Obstacle {
                    normal: along * inwards,
                    two_sided: false,
                    ..jamb
                });
            }
        }
    }

    /// The doorways somebody saw in a wall: one stands on the threshold,
    /// between the jambs, before the dark at its end. Under a doorway up in
    /// the wall, at the top of a stair, the wall goes on.
    fn doorways(&mut self, (from, to): (Vec2, Vec2)) {
        let Some(along) = (to - from).try_normalize() else {
            return;
        };
        let seen = self.front.openings_along(from, along, from.distance(to));
        let doorways = seen
            .arched
            .iter()
            .filter(|opening| opening.filling == Filling::Doorway);
        let inwards = Vec2::new(-along.y, along.x);
        let place = |x: f32, z: f32| from + along * x + inwards * z;
        for opening in doorways {
            let (left, right) = opening.span();
            let floor = self.base + self.front.floor();
            let (sill, springing) = (
                floor + opening.sill,
                floor + opening.head - opening.width * 0.5,
            );
            let (a, b) = (place(left, 0.0), place(right, 0.0));
            let face = |from: Vec2, to: Vec2, normal: Vec2, top: f32| Obstacle {
                normal,
                two_sided: false,
                ..Obstacle::wall(from, to, top, self.wall)
            };
            let (c, d) = (place(left, DOORWAY), place(right, DOORWAY));
            self.access.gaps.push(Gap {
                a,
                b,
                head: Some(springing),
            });
            self.access.walls.extend([
                face(a, c, along, self.top),
                face(b, d, -along, self.top),
                face(c, d, -inwards, self.top),
                face(a, b, -inwards, sill),
            ]);
            // It starts a hand before the wall: between the last step of a
            // stair and it there is no slit to fall through.
            let (e, f) = (place(left, -LAP), place(right, -LAP));
            self.floor([e, f, d, c], sill);
        }
    }

    /// The parapet of a stair, and the pier at its foot.
    fn parapet(&mut self, climb: &Climb, place: &dyn Fn(f32, f32) -> Vec2) {
        let size = (PARAPET.0 + COPING.0, PARAPET.1);
        for stretch in climb.parapet() {
            for (stretch, over) in climb.over_the_arch(stretch) {
                if over {
                    self.hanging(stretch, size, climb, place);
                } else {
                    self.rising(stretch, size, self.wall, place);
                }
            }
        }
        if let Some(Slab { x, z, top, .. }) = climb.pier() {
            self.solid(corners(x, z).map(|(x, z)| place(x, z)), top, self.wall);
        }
    }

    /// A stretch of something that goes along a stair, so high above its
    /// steps and so thick towards them: where it rises with them it is cut
    /// into pieces short enough for one top each.
    fn rising(
        &mut self,
        (from, to, inwards): (Turn, Turn, (f32, f32)),
        (high, thick): (f32, f32),
        matter: Matter,
        place: &dyn Fn(f32, f32) -> Vec2,
    ) {
        let inner = |turn: Turn| (turn.0 + inwards.0 * thick, turn.1 + inwards.1 * thick);
        for (a, b) in pieces_of(from, to) {
            let plan = [(a.0, a.1), (b.0, b.1), inner(b), inner(a)];
            let top = f32::midpoint(a.2, b.2) + high;
            self.solid(plan.map(|(x, z)| place(x, z)), top, matter);
        }
    }

    /// The same over the arch of a stair: one passes under it.
    fn hanging(
        &mut self,
        (from, to, inwards): (Turn, Turn, (f32, f32)),
        (high, thick): (f32, f32),
        climb: &Climb,
        place: &dyn Fn(f32, f32) -> Vec2,
    ) {
        let open = |turn: Turn| climb.arch.and_then(|arch| arch.open_at(turn.0));
        let inner = |turn: Turn| (turn.0 + inwards.0 * thick, turn.1 + inwards.1 * thick);
        for (a, b) in pieces_of(from, to) {
            let plan = [(a.0, a.1), (b.0, b.1), inner(b), inner(a)];
            let top = f32::midpoint(a.2, b.2) + high;
            let foot = open(a).zip(open(b)).map(|(a, b)| f32::midpoint(a, b));
            let reach = foot.and_then(|foot| Reach::between(foot, top));
            let plan = Polygon::plan(plan.map(|(x, z)| place(x, z)));
            if let (Ok(plan), Some(reach)) = (plan, reach) {
                let piece = Solid::new(plan, reach, self.wall);
                self.access.solids.push(piece);
            }
        }
    }
}

/// Something that goes along a stair, cut where it rises into pieces short
/// enough for one top each.
fn pieces_of(from: Turn, to: Turn) -> impl Iterator<Item = (Turn, Turn)> {
    /// The longest of them, in metres.
    const PIECE: f32 = 0.5;
    let long = Vec2::new(to.0 - from.0, to.1 - from.1).length();
    let level = (to.2 - from.2).abs() < 1e-3;
    let pieces = if level { 1.0 } else { (long / PIECE).ceil() };
    let at = move |share: f32| -> Turn {
        (
            from.0 + (to.0 - from.0) * share,
            from.1 + (to.1 - from.1) * share,
            from.2 + (to.2 - from.2) * share,
        )
    };
    (0_u16..)
        .map(f32::from)
        .take_while(move |piece| *piece < pieces)
        .map(move |piece| (at(piece / pieces), at((piece + 1.0) / pieces)))
}

/// Where the beast of stone on the pier of a stair is, along the wall and
/// into the building: in the middle of the pier.
pub fn beast_on(pier: &Slab) -> (Span, Span) {
    let shrunk = |(low, high): Span, by: f32| (low + by, high - by);
    // It lies along the longer side of the pier, and goes past it.
    if pier.z.1 - pier.z.0 >= pier.x.1 - pier.x.0 {
        (shrunk(pier.x, BEAST_IN.1), shrunk(pier.z, BEAST_IN.0))
    } else {
        (shrunk(pier.x, BEAST_IN.0), shrunk(pier.z, BEAST_IN.1))
    }
}

/// The corners of a rectangle of a frame.
fn corners(x: Span, z: Span) -> [(f32, f32); 4] {
    [(x.0, z.0), (x.1, z.0), (x.1, z.1), (x.0, z.1)]
}

/// The plan of a pier between `from` and `to` along the front: a rectangle
/// through the thickness of the wall; where half columns stand under the
/// arches (`arches`: on its left, on its right) its corners are theirs.
fn pier_plan(front: &ArcadeFront, (from, to): Span, arches: (bool, bool)) -> Vec<(f32, f32)> {
    let thick = front.thick();
    let Order::Responds(respond) = front.order() else {
        return corners((from, to), (0.0, thick)).to_vec();
    };
    let given = |arch: bool| {
        if arch {
            respond.diameter * RESPOND_CLEAR
        } else {
            0.0
        }
    };
    let core = (from + given(arches.0), to - given(arches.1));
    let (near, far) = (
        thick * 0.5 - respond.diameter * 0.25,
        thick * 0.5 + respond.diameter * 0.25,
    );
    let mut plan = vec![(core.0, 0.0), (core.1, 0.0)];
    if arches.1 {
        plan.extend([(to, near), (to, far)]);
    }
    plan.extend([(core.1, thick), (core.0, thick)]);
    if arches.0 {
        plan.extend([(from, far), (from, near)]);
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::floor::Against;
    use crate::floor::fixtures::{loggia, palace, tower_at};
    use crate::walk::STEP_RISE;

    /// The highest floor of an access at a point, if any.
    fn floor_at(access: &Access, point: Vec2) -> Option<f32> {
        access
            .floors
            .iter()
            .filter(|floor| floor.covers(point))
            .map(Floor::height)
            .reduce(f32::max)
    }

    fn access_of(building: &crate::city::Building) -> Access {
        let front = building.front().expect("its front");
        access(
            front,
            building.outline(),
            (building.base(), 30.0),
            Matter::Brick,
            &|_| 0.0,
        )
    }

    /// Whether a wall of the access stops a body standing at a point (feet
    /// at `feet`), within `radius` of it: as `City::push_out` judges it.
    fn stopped(access: &Access, point: Vec2, feet: f32, radius: f32) -> bool {
        access.inside().any(|wall| {
            let along = (wall.b - wall.a).normalize_or(Vec2::X);
            let beside = (0.0..=wall.a.distance(wall.b)).contains(&(point - wall.a).dot(along));
            let side = (point - wall.a).dot(wall.normal);
            let near = if !wall.two_sided && beside {
                side < radius && side > -crate::city::RESCUE_DEPTH
            } else {
                crate::shape::distance_to_segment(point, wall.a, wall.b) < radius
            };
            wall.reach.stops(feet) && near
        })
    }

    #[test]
    fn the_front_of_a_palace_is_open_and_its_other_walls_are_not() {
        let building = palace().expect("a palace");
        let access = access_of(&building);
        // The palace of the fixture looks south: its front is the wall at y = 0.
        assert_eq!(access.gaps.len(), 1);
        let gap = access.gaps[0];
        assert!(gap.a.y.abs() < 1e-4 && gap.b.y.abs() < 1e-4);
        assert!((gap.a.x - gap.b.x).abs() > 41.0);
        let front = building.front().expect("its front");
        for (a, b) in building.outline().edges() {
            let is_front = a.y.abs() < 1e-4 && b.y.abs() < 1e-4;
            assert_eq!(lies_on(front, a, b), is_front, "{a} {b}");
        }
    }

    #[test]
    fn one_climbs_the_steps_between_the_piers_onto_the_floor_of_the_portico() {
        let building = palace().expect("a palace");
        let access = access_of(&building);
        let front = building.front().expect("its front");
        let axis = front.axes().nth(3).expect("the middle arch");
        // Four steps of 19.5 cm: 26 cm in front of the face, then one every 32 cm.
        let rise = 0.78 / 4.0;
        assert!(rise < STEP_RISE);
        for (behind, step) in [(-0.2, 1.0), (0.1, 2.0), (0.5, 3.0), (0.8, 4.0), (1.3, 4.0)] {
            let height = floor_at(&access, Vec2::new(axis, behind)).expect("a step");
            assert!(
                (height - step * rise).abs() < 1e-5,
                "{behind} m in: {height}"
            );
        }
        assert_eq!(floor_at(&access, Vec2::new(axis, -0.3)), None, "the square");
        // The floor of the portico, from the piers to the wall at the back.
        for inside in [
            Vec2::new(axis, 3.0),
            Vec2::new(1.0, 5.9),
            Vec2::new(41.0, 1.5),
        ] {
            assert_eq!(floor_at(&access, inside), Some(0.78), "{inside}");
        }
        assert_eq!(
            floor_at(&access, Vec2::new(axis, 6.1)),
            None,
            "behind the wall"
        );
        // In front of a pier there are no steps: its plinth is not a floor.
        let pier = axis + front.spacing() * 0.5;
        assert_eq!(floor_at(&access, Vec2::new(pier, 0.5)), None);
        // Every floor is of stone down to the ground: its sides stop the feet.
        for floor in &access.floors {
            let mut sides = Vec::new();
            floor.sides(&mut sides);
            assert!(sides.iter().all(|side| side.against == Against::Feet));
            assert_eq!(floor.under(), Under::Solid);
        }
    }

    #[test]
    fn piers_columns_and_the_wall_at_the_back_stop_and_the_arches_do_not() {
        let building = palace().expect("a palace");
        let access = access_of(&building);
        let front = building.front().expect("its front");
        let axes: Vec<f32> = front.axes().collect();
        assert_eq!(piers(front).len(), 8);
        for &axis in &axes {
            // Through the arch, on its axis and near its jambs.
            for across in [0.0, front.radius() - 0.4, 0.4 - front.radius()] {
                for behind in [-1.0, 0.0, 0.7, 1.4, 3.0, 5.6] {
                    let point = Vec2::new(axis + across, behind);
                    assert!(!stopped(&access, point, 0.78, 0.32), "{point}");
                }
            }
            // Flying through an arch above where it springs, the wall is there.
            assert!(stopped(&access, Vec2::new(axis, 0.7), 7.5, 0.32));
        }
        // Against a pier between two arches, from the square and from inside.
        let pier = axes[2] + front.spacing() * 0.5;
        assert!(stopped(&access, Vec2::new(pier, -0.2), 0.0, 0.32));
        assert!(stopped(&access, Vec2::new(pier, 1.6), 0.78, 0.32));
        let middle = Vec2::new(pier, 0.7);
        assert!(
            access
                .solids
                .iter()
                .any(|solid| solid.holds(middle, 0.78, 0.0))
        );
        assert!(!stopped(&access, Vec2::new(pier, 2.0), 0.78, 0.32));
        // The wall at the back and the two ends of the portico.
        assert!(stopped(&access, Vec2::new(20.0, 5.8), 0.78, 0.32));
        assert!(stopped(&access, Vec2::new(0.2, 4.0), 0.78, 0.32));
        assert!(stopped(&access, Vec2::new(41.5, 4.0), 0.78, 0.32));
        // No column was measured on this palace: nothing stands before its end piers.
        assert!(!stopped(&access, Vec2::new(1.0, -0.6), 0.0, 0.32));
    }

    #[test]
    fn the_steps_of_a_loggia_run_along_its_front_and_half_columns_narrow_its_arches() {
        let building = loggia().expect("a loggia");
        let access = access_of(&building);
        let front = building.front().expect("its front");
        let axis = front.axes().next().expect("an arch");
        // Four steps of 25 cm, 45 cm deep, the lowest 1.8 m in front of the face.
        for (behind, height) in [(-1.7, 0.25), (-1.2, 0.5), (-0.7, 0.75), (-0.2, 1.0)] {
            // In front of an arch and in front of a pier alike.
            for along in [axis, axis + front.spacing() * 0.5, 0.2, 38.8] {
                let found = floor_at(&access, Vec2::new(along, behind)).expect("a step");
                assert!((found - height).abs() < 1e-5, "{along}, {behind}: {found}");
            }
        }
        assert_eq!(floor_at(&access, Vec2::new(axis, -1.9)), None);
        // The steps turn the corner a little: the lowest goes 1.35 m past each end.
        assert_eq!(floor_at(&access, Vec2::new(-0.8, -0.5)), Some(0.5));
        assert_eq!(floor_at(&access, Vec2::new(-1.2, -0.5)), Some(0.25));
        assert_eq!(floor_at(&access, Vec2::new(-1.4, -0.5)), None);
        // Through the arch and inside, the floor of the loggia.
        assert_eq!(floor_at(&access, Vec2::new(axis, 0.5)), Some(1.0));
        assert_eq!(floor_at(&access, Vec2::new(axis, 4.0)), Some(1.0));
        // The half columns stand on a plinth too high to step on, that
        // reaches into the arch and a hand out of the wall; over it the arch
        // is as wide as it was measured.
        let jamb = axis + front.radius();
        assert!(stopped(&access, Vec2::new(jamb - 0.37, 0.5), 1.0, 0.05));
        assert!(stopped(&access, Vec2::new(jamb + 0.4, -0.17), 1.0, 0.05));
        assert!(!stopped(&access, Vec2::new(jamb - 0.42, 0.5), 1.0, 0.05));
        assert!(!stopped(&access, Vec2::new(jamb - 0.3, 0.5), 1.5, 0.05));
        assert!(stopped(&access, Vec2::new(jamb - 0.03, 0.5), 1.5, 0.05));
        assert!(!stopped(&access, Vec2::new(axis, 0.5), 1.0, 0.32));
        // The pier at the end has no arch on its outer side: no plinth there.
        assert!(!stopped(&access, Vec2::new(-0.2, 0.5), 0.0, 0.05));
    }

    #[test]
    fn a_doorway_is_entered_as_far_as_the_dark_in_it_from_the_height_of_its_threshold() {
        // One doorway at the foot of the south wall, one 5.9 m up the east one.
        let tower = tower_at(Vec2::ZERO, 5.9).expect("a tower");
        let access = access_of(&tower);
        let far = DOORWAY - 0.32;
        for (feet, out, way) in [
            (0.0, Vec2::new(2.0, 0.0), Vec2::Y),
            (5.9, Vec2::new(4.0, 2.5), -Vec2::X),
        ] {
            for (deep, free) in [
                (-0.5, true),
                (0.0, true),
                (far - 0.01, true),
                (far + 0.02, false),
            ] {
                let at = out + way * deep;
                assert_eq!(!stopped(&access, at, feet, 0.32), free, "{at} at {feet}");
            }
            // On its threshold one stands; beside a jamb one does not pass.
            assert_eq!(floor_at(&access, out + way * 0.3), Some(feet));
            let aside = Vec2::new(-way.y, way.x);
            assert!(stopped(&access, out + way * 0.3 + aside * 0.75, feet, 0.32));
            assert!(!stopped(&access, out + way * 0.3 + aside * 0.6, feet, 0.32));
        }
        // From the ground, under the doorway up there, the wall is a wall.
        assert!(stopped(&access, Vec2::new(4.2, 2.5), 0.0, 0.32));
        assert!(!stopped(&access, Vec2::new(4.4, 2.5), 0.0, 0.32));
        // The outline is open at the two doorways and nowhere else.
        assert_eq!(access.gaps.len(), 2);
        assert!(
            access
                .gaps
                .iter()
                .all(|gap| (gap.a.distance(gap.b) - 2.0).abs() < 1e-4)
        );
    }
}
