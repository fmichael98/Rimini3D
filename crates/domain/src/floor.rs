//! What one walks on besides the ground, and what stops a body: floors,
//! steps, and stretches of wall that fill some of the air above them.
//!
//! The rule of the game is that **only what is drawn stops**: under an arch
//! one passes, on a floor one stands, a step is climbed, a wall is a wall.
//! So the things of the city say themselves what they are to somebody on
//! foot, in two kinds of pieces:
//!
//! * an [`Obstacle`] is a stretch of something upright, with a foot and a
//!   top ([`Reach`]): a body passes under its foot and over its top;
//! * a [`Floor`] is a level surface with an outline: one stands on the
//!   highest floor under the feet that a step reaches
//!   ([`STEP_RISE`](crate::walk::STEP_RISE)), and its sides stop the feet
//!   of who cannot climb it. Steps are floors one on the other
//!   ([`flight`]).
//!
//! A building that lets people in (under its portico, through an opening)
//! says so with an [`Access`]: the stretches of its outline that are open,
//! the walls and the floors inside. The city lifts everything to where the
//! building stands and answers the questions of the walker
//! ([`City::support`](crate::city::City::support),
//! [`City::push_out`](crate::city::City::push_out)).

pub mod ascent;
pub mod basilica;
pub mod loggia;
pub mod portico;
pub mod theatre;

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;

#[cfg(test)]
mod walking;

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;
use crate::matter::Matter;
use crate::shape::{Polygon, Polyline, ShapeError};
use crate::walk::{BODY_HEIGHT, STEP_RISE};

/// The shallowest step one climbs, in metres: with less under the foot the
/// next riser is already against the toes.
pub const NARROWEST_TREAD: f32 = 0.2;
/// The most steps of one flight.
pub const MOST_STEPS: u8 = 60;

/// The heights something fills, from its foot to its top, in metres. What
/// stands on the ground has no foot to pass under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    foot: f32,
    top: f32,
}

impl Reach {
    /// From the ground up, whatever flies: a bank of the water, the edge of
    /// the world.
    pub const SKY: Self = Self {
        foot: f32::NEG_INFINITY,
        top: f32::INFINITY,
    };

    /// From the ground (and below it) up to `top`.
    pub fn from_the_ground(top: f32) -> Self {
        Self {
            foot: f32::NEG_INFINITY,
            top: if top.is_nan() { f32::INFINITY } else { top },
        }
    }

    /// From `foot` to `top`, with air below: a lintel, a vault, a balcony.
    /// `None` when the top is not above the foot.
    pub fn between(foot: f32, top: f32) -> Option<Self> {
        (foot < top).then_some(Self { foot, top })
    }

    /// Where it begins: under it one passes.
    pub fn foot(self) -> f32 {
        self.foot
    }

    /// Where it ends: over it one passes.
    pub fn top(self) -> f32 {
        self.top
    }

    /// The same, `by` metres higher.
    #[must_use]
    pub fn lifted(self, by: f32) -> Self {
        Self {
            foot: self.foot + by,
            top: self.top + by,
        }
    }

    /// Whether it stops a body whose feet are at `feet` (measured from the
    /// same level as the reach): not what a step climbs, not what begins
    /// above the head.
    pub fn stops(self, feet: f32) -> bool {
        feet + STEP_RISE < self.top && self.foot < feet + BODY_HEIGHT
    }
}

/// Where the heights of an obstacle are measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Datum {
    /// From the ground under whoever comes against it: what follows the
    /// ground (a fence, a hedge, a trunk).
    Ground,
    /// From the sea: what was built level and stands where it stands (the
    /// piers of a portico, the side of a floor).
    Sea,
}

/// What of a body an obstacle stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Against {
    /// The whole body, as wide as it is.
    Body,
    /// The feet: the side of a floor too high to step on. The toes come
    /// right against it ([`TOE`](crate::walk::TOE)).
    Feet,
}

/// A stretch of something one cannot walk through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    /// One end.
    pub a: Vec2,
    /// The other end.
    pub b: Vec2,
    /// Unit normal towards the side one can stand on.
    pub normal: Vec2,
    /// Whether one can stand on both sides (a wall) or only on the side of
    /// the normal (the outline of a building).
    pub two_sided: bool,
    /// The heights it fills.
    pub reach: Reach,
    /// Where those heights are measured from.
    pub datum: Datum,
    /// What of a body it stops.
    pub against: Against,
    /// What it is made of: for whatever hits it.
    pub matter: Matter,
}

impl Obstacle {
    /// A wall between two points that stands on the ground and stops the
    /// body from both sides, up to `top` metres above the ground.
    pub fn wall(a: Vec2, b: Vec2, top: f32, matter: Matter) -> Self {
        let side = (b - a).normalize_or(Vec2::X);
        Self {
            a,
            b,
            normal: Vec2::new(side.y, -side.x),
            two_sided: true,
            reach: Reach::from_the_ground(top),
            datum: Datum::Ground,
            against: Against::Body,
            matter,
        }
    }

    /// The same obstacle filling other heights.
    #[must_use]
    pub fn reaching(self, reach: Reach) -> Self {
        Self { reach, ..self }
    }

    /// The same obstacle, its heights measured from the sea and `level`
    /// metres higher: what was built level, lifted to where it stands.
    #[must_use]
    pub fn standing_at(self, level: f32) -> Self {
        Self {
            reach: self.reach.lifted(level),
            datum: Datum::Sea,
            ..self
        }
    }

    /// Whether it stops a body whose feet are `above` the ground, on ground
    /// that is `ground` metres above the sea.
    pub fn stops(&self, above: f32, ground: f32) -> bool {
        match self.datum {
            Datum::Ground => self.reach.stops(above),
            Datum::Sea => self.reach.stops(ground + above),
        }
    }
}

/// Something with a plan that fills some heights: a pier, a trunk, the rim
/// of a basin. Its sides stop who comes against them; in the middle of it
/// nobody stands, however large it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    plan: Polygon,
    reach: Reach,
    datum: Datum,
    matter: Matter,
}

impl Solid {
    /// Something with this plan, its heights measured from the ground.
    pub fn new(plan: Polygon, reach: Reach, matter: Matter) -> Self {
        Self {
            plan,
            reach,
            datum: Datum::Ground,
            matter,
        }
    }

    /// The same, its heights measured from the sea and `level` metres
    /// higher: built level, lifted to where it stands.
    #[must_use]
    pub fn standing_at(self, level: f32) -> Self {
        Self {
            reach: self.reach.lifted(level),
            datum: Datum::Sea,
            ..self
        }
    }

    /// Its plan.
    pub fn plan(&self) -> &Polygon {
        &self.plan
    }

    /// Whether a body with the feet `above` the ground, on ground `ground`
    /// metres above the sea, is in the middle of it at a point of the plan.
    pub fn holds(&self, point: Vec2, above: f32, ground: f32) -> bool {
        let feet = match self.datum {
            Datum::Ground => above,
            Datum::Sea => ground + above,
        };
        self.reach.stops(feet) && self.plan.bounds().contains(point) && self.plan.contains(point)
    }

    /// Its sides, each looking out of it.
    pub fn sides(&self) -> impl Iterator<Item = Obstacle> + '_ {
        self.plan.edges().map(|(a, b)| Obstacle {
            two_sided: false,
            reach: self.reach,
            datum: self.datum,
            ..Obstacle::wall(a, b, 0.0, self.matter)
        })
    }
}

/// The sides of an outline as obstacles that stop the body, from the ground
/// to `top`: one stands outside (`outward`) or inside the ring, never on
/// the other side.
pub fn ring(ring: &Polygon, outward: bool, top: f32, matter: Matter, into: &mut Vec<Obstacle>) {
    for (a, b) in ring.edges() {
        let wall = Obstacle::wall(a, b, top, matter);
        // Counter-clockwise ring: the outside is on the right of each side.
        into.push(Obstacle {
            normal: if outward { wall.normal } else { -wall.normal },
            two_sided: false,
            ..wall
        });
    }
}

/// What is under a floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
    /// Stone down to the ground: a step, a podium, the floor of a portico.
    Solid,
    /// Air, from this height down: a balcony, a gallery, a footbridge. The
    /// height is measured like the floor's own.
    Open(f32),
}

/// Why something is not a floor one can walk on.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum FloorError {
    /// Its outline is not one.
    #[error("the outline of a floor: {0}")]
    Outline(#[from] ShapeError),
    /// A height is not a number, or the underside is not under the floor.
    #[error("a floor has a height, and its underside is below it")]
    Height,
    /// A step is higher than a leg lifts.
    #[error("a step rises at most 0.3 m, this one {0}")]
    TooHigh(f32),
    /// A step is too shallow to stand on, or a flight has no steps or too many.
    #[error("a flight has from 1 to 60 steps, each at least 0.2 m deep")]
    Steps,
}

/// A level surface one can stand on, above the ground or at it.
#[derive(Debug, Clone, PartialEq)]
pub struct Floor {
    outline: Polygon,
    height: f32,
    under: Under,
    matter: Matter,
    tone: Colour,
    top: Top,
}

/// What the top of a floor is like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Top {
    /// Whole: a slab, a sheet, boards side by side.
    #[default]
    Whole,
    /// A grating in its frame.
    Grated,
    /// Plates of steel left to rust, sides and all.
    Rusted,
}

/// The stone of a floor nobody said the colour of.
pub const PALE_STONE: Colour = Colour([222, 218, 206]);

impl Floor {
    /// A floor with this outline at this height. The height is measured
    /// from the level the thing it belongs to stands at, until the city
    /// lifts it ([`Floor::lifted`]); from then on, from the sea.
    pub fn new(
        outline: impl IntoIterator<Item = Vec2>,
        height: f32,
        under: Under,
        matter: Matter,
    ) -> Result<Self, FloorError> {
        let below = match under {
            Under::Solid => f32::NEG_INFINITY,
            Under::Open(below) => below,
        };
        if !height.is_finite() || below.is_nan() || below >= height {
            return Err(FloorError::Height);
        }
        Ok(Self {
            outline: Polygon::plan(outline)?,
            height,
            under,
            matter,
            tone: PALE_STONE,
            top: Top::Whole,
        })
    }

    /// The same floor with another top.
    #[must_use]
    pub fn topped(mut self, top: Top) -> Self {
        self.top = top;
        self
    }

    /// What its top is like.
    pub fn top(&self) -> Top {
        self.top
    }

    /// The same floor in another colour.
    #[must_use]
    pub fn toned(mut self, tone: Colour) -> Self {
        self.tone = tone;
        self
    }

    /// Its colour.
    pub fn tone(&self) -> Colour {
        self.tone
    }

    /// Its outline on the plan.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// How high its surface is.
    pub fn height(&self) -> f32 {
        self.height
    }

    /// What is under it.
    pub fn under(&self) -> Under {
        self.under
    }

    /// What it is made of.
    pub fn matter(&self) -> Matter {
        self.matter
    }

    /// The heights it fills: from the ground, or from its underside, to
    /// its surface.
    pub fn reach(&self) -> Reach {
        Reach {
            foot: match self.under {
                Under::Solid => f32::NEG_INFINITY,
                Under::Open(below) => below,
            },
            top: self.height,
        }
    }

    /// Whether a point of the plan is on it.
    pub fn covers(&self, point: Vec2) -> bool {
        self.outline.bounds().contains(point) && self.outline.contains(point)
    }

    /// Whether somebody with the feet at `feet` stands on it, or steps up
    /// onto it: it is not more than a step above the feet.
    pub fn carries(&self, feet: f32) -> bool {
        self.height <= feet + STEP_RISE
    }

    /// The same floor, `by` metres higher.
    #[must_use]
    pub fn lifted(mut self, by: f32) -> Self {
        self.height += by;
        if let Under::Open(below) = &mut self.under {
            *below += by;
        }
        self
    }

    /// Its sides as obstacles for the feet of who cannot step onto it,
    /// their heights measured as the floor's own, from the sea.
    pub fn sides(&self, into: &mut Vec<Obstacle>) {
        for (a, b) in self.outline.edges() {
            let wall = Obstacle::wall(a, b, 0.0, self.matter);
            into.push(Obstacle {
                two_sided: false,
                reach: self.reach(),
                datum: Datum::Sea,
                against: Against::Feet,
                ..wall
            });
        }
    }
}

/// A flight of steps: floors one on the other, each a riser higher and a
/// tread further in than the one below.
///
/// `foot` is the line of the lowest riser, from its left end to its right
/// one for who stands below and looks up the steps; `low` is the height
/// the flight starts from, and the top of the last step is `steps * rise`
/// above it. Every step goes on to the far end of the flight, one `tread`
/// behind the last riser: the floor it leads to begins there.
pub fn flight(
    foot: (Vec2, Vec2),
    steps: u8,
    tread: f32,
    rise: f32,
    low: f32,
    matter: Matter,
) -> Result<Vec<Floor>, FloorError> {
    let finite = tread.is_finite() && rise.is_finite() && low.is_finite();
    if !finite || !(1..=MOST_STEPS).contains(&steps) || tread < NARROWEST_TREAD || rise <= 0.0 {
        return Err(FloorError::Steps);
    }
    // A hair of slack: four steps in a metre are steps of 0.25, not 0.25000003.
    if rise > STEP_RISE - 1e-3 {
        return Err(FloorError::TooHigh(rise));
    }
    let (left, right) = foot;
    let along = (right - left)
        .try_normalize()
        .ok_or(FloorError::Outline(ShapeError::TooFewPoints(1)))?;
    // Looking up the steps with the left end on the left: up is ahead.
    let up = Vec2::new(-along.y, along.x);
    let far = up * (f32::from(steps) * tread);
    (1..=steps)
        .map(|step| {
            let near = up * (f32::from(step - 1) * tread);
            Floor::new(
                [left + near, right + near, right + far, left + far],
                low + f32::from(step) * rise,
                Under::Solid,
                matter,
            )
        })
        .collect()
}

/// What somebody saw of a railing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailLook {
    /// Its colour.
    pub colour: Colour,
    /// How many wires are stretched between its posts, in place of the rail
    /// half way up.
    pub wires: u8,
}

/// A railing on steps or on a floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Rail {
    /// Where each post stands, and how high its foot is over the ground of
    /// its floors.
    pub posts: Vec<(Vec2, f32)>,
    /// What it is like, where somebody looked.
    pub look: Option<RailLook>,
}

/// Floors that stand on their own on the ground, and that nothing else
/// draws: a flight of steps somebody saw, a platform, a podium. Their
/// heights are measured from the ground at one point (`at`); the city puts
/// them there and the world draws them as slabs of stone.
#[derive(Debug, Clone, PartialEq)]
pub struct Walkway {
    at: Vec2,
    floors: Vec<Floor>,
    rails: Vec<Rail>,
}

/// How far apart the posts of a railing on a walkway are, at most, and the
/// shortest railing, in metres.
const RAIL_BAY: f32 = 1.2;
const RAIL_LEAST: f32 = 0.5;

impl Walkway {
    /// A flight of steps (see [`flight`]): it starts from the ground at
    /// the middle of the line of its lowest riser.
    pub fn steps(
        foot: (Vec2, Vec2),
        steps: u8,
        (tread, rise): (f32, f32),
        tone: Colour,
    ) -> Result<Self, FloorError> {
        let floors = flight(foot, steps, tread, rise, 0.0, Matter::Paving)?;
        Ok(Self {
            at: foot.0.midpoint(foot.1),
            floors: floors.into_iter().map(|floor| floor.toned(tone)).collect(),
            rails: Vec::new(),
        })
    }

    /// A floor `height` metres above the ground at a point inside its
    /// outline (and `under`, when it has air below, measured the same way).
    pub fn platform(floor: Floor) -> Self {
        Self {
            at: floor.outline().interior_point(),
            floors: vec![floor],
            rails: Vec::new(),
        }
    }

    /// The same, in another colour and with another top.
    #[must_use]
    pub fn looking(mut self, tone: Colour, top: Top) -> Self {
        for floor in &mut self.floors {
            (floor.tone, floor.top) = (tone, top);
        }
        self
    }

    /// The same, made of something else than the stone it was.
    #[must_use]
    pub fn made_of(mut self, matter: Matter) -> Self {
        for floor in &mut self.floors {
            floor.matter = matter;
        }
        self
    }

    /// Puts a railing along a line of the plan as somebody saw it: see
    /// [`Self::railed`].
    pub fn railed_as(&mut self, line: &Polyline, look: RailLook) -> bool {
        let before = self.rails.len();
        let railed = self.railed(line);
        for rail in &mut self.rails[before..] {
            rail.look = Some(look);
        }
        railed
    }

    /// Puts a railing along a line of the plan, where that is on its floors:
    /// posts on the steps, each as high as the step it stands on. Whether
    /// any of the line was on them.
    pub fn railed(&mut self, line: &Polyline) -> bool {
        const LOOK: f32 = 0.1;
        let height = |along: f32| {
            let at = line.point_at(along).0;
            let under = self.floors.iter().filter(|it| it.outline().contains(at));
            under.map(Floor::height).fold(None, |top: Option<f32>, it| {
                Some(top.map_or(it, |top| top.max(it)))
            })
        };
        let mut corners = vec![0.0];
        for (a, b) in line.segments() {
            corners.push(corners.last().copied().unwrap_or(0.0) + a.distance(b));
        }
        let looks = (line.length() / LOOK).ceil() as usize;
        let mut runs: Vec<(f32, f32)> = Vec::new();
        let mut on = false;
        for look in 0..=looks {
            let along = (look as f32 * LOOK).min(line.length());
            let here = height(along).is_some();
            match runs.last_mut() {
                Some(run) if on && here => run.1 = along,
                _ if here => runs.push((along, along)),
                _ => {}
            }
            on = here;
        }
        runs.retain(|(from, to)| to - from >= RAIL_LEAST);
        let railed = !runs.is_empty();
        for (from, to) in runs {
            let mut stops = vec![from];
            let turns = corners
                .iter()
                .filter(|at| **at > from + 0.2 && **at < to - 0.2);
            stops.extend(turns.copied());
            stops.push(to);
            let mut posts = Vec::new();
            for pair in stops.windows(2) {
                let bays = ((pair[1] - pair[0]) / RAIL_BAY).ceil().max(1.0) as usize;
                let first = usize::from(!posts.is_empty());
                posts.extend((first..=bays).filter_map(|bay| {
                    let along = pair[0] + (pair[1] - pair[0]) * bay as f32 / bays as f32;
                    Some((line.point_at(along).0, height(along)?))
                }));
            }
            self.rails.push(Rail { posts, look: None });
        }
        railed
    }

    /// Its railings, each from post to post: where a post stands, and how
    /// high its foot is above the ground at [`Self::at`].
    pub fn rails(&self) -> &[Rail] {
        &self.rails
    }

    /// The point whose ground its heights are measured from.
    pub fn at(&self) -> Vec2 {
        self.at
    }

    /// Its floors, heights above the ground at [`Self::at`].
    pub fn floors(&self) -> &[Floor] {
        &self.floors
    }
}

/// A stretch of the outline of a building that is not walled: one walks
/// through it, under whatever closes it above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    /// One end, on the outline.
    pub a: Vec2,
    /// The other end, on the same wall.
    pub b: Vec2,
    /// How high it is open above the level the building stands at; `None`
    /// when what closes it above is said elsewhere (the arches of a
    /// portico have their own walls).
    pub head: Option<f32>,
}

/// How far from the line of a wall an end of a gap may be, in metres.
pub const ON_THE_WALL: f32 = 0.3;

impl Gap {
    /// The part of the wall `from`–`to` this gap opens, as distances along
    /// the wall; `None` when the gap is on another wall.
    pub fn opens(&self, from: Vec2, to: Vec2) -> Option<(f32, f32)> {
        let length = from.distance(to);
        let along = (to - from).try_normalize()?;
        let off = |point: Vec2| (point - from).perp_dot(along).abs();
        if off(self.a) > ON_THE_WALL || off(self.b) > ON_THE_WALL {
            return None;
        }
        let (start, end) = ((self.a - from).dot(along), (self.b - from).dot(along));
        let (start, end) = (start.min(end).max(0.0), start.max(end).min(length));
        (end - start > 0.05).then_some((start, end))
    }
}

/// How a building lets people in: what of its outline is open, and the
/// walls and floors inside. Heights are measured from the level the
/// building stands at.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Access {
    /// The stretches of the outline that are not walled.
    pub gaps: Vec<Gap>,
    /// What stops inside: the wall at the back, lintels.
    pub walls: Vec<Obstacle>,
    /// What stands inside and before it: piers, columns, parapets.
    pub solids: Vec<Solid>,
    /// What one stands on inside, and on the way in.
    pub floors: Vec<Floor>,
    /// Where one stands on the ground inside the outline: an arm of a
    /// portico on the level of the street.
    pub grounds: Vec<Polygon>,
}

impl Access {
    /// Whether it opens nothing and holds nothing.
    pub fn is_empty(&self) -> bool {
        self.gaps.is_empty()
            && self.walls.is_empty()
            && self.solids.is_empty()
            && self.floors.is_empty()
            && self.grounds.is_empty()
    }

    /// Adds everything of another access.
    pub fn extend(&mut self, other: Self) {
        self.gaps.extend(other.gaps);
        self.walls.extend(other.walls);
        self.solids.extend(other.solids);
        self.floors.extend(other.floors);
        self.grounds.extend(other.grounds);
    }

    /// Everything that stops inside and before it: walls, and the sides of
    /// what stands there.
    pub fn inside(&self) -> impl Iterator<Item = Obstacle> + '_ {
        let sides = self.solids.iter().flat_map(Solid::sides);
        self.walls.iter().copied().chain(sides)
    }

    /// The walls of a side of the outline, `from`–`to`, once its gaps are
    /// open: what is left of the wall up to `top`, and a lintel over every
    /// gap that says how high it is. The wall keeps people out on the side
    /// of `normal`; where a floor of this building comes near it, it holds
    /// from both sides (somebody stands behind it too).
    pub fn wall(&self, (from, to): (Vec2, Vec2), top: f32, matter: Matter) -> Vec<Obstacle> {
        let length = from.distance(to);
        let mut open: Vec<(f32, f32, Option<f32>)> = self
            .gaps
            .iter()
            .filter_map(|gap| {
                gap.opens(from, to)
                    .map(|(start, end)| (start, end, gap.head))
            })
            .collect();
        open.sort_by(|a, b| a.0.total_cmp(&b.0));
        let whole = Obstacle {
            two_sided: self.is_behind(from, to),
            ..Obstacle::wall(from, to, top, matter)
        };
        let piece = |start: f32, end: f32| Obstacle {
            a: from.lerp(to, start / length),
            b: from.lerp(to, end / length),
            ..whole
        };
        let (mut walls, mut done) = (Vec::new(), 0.0_f32);
        for (start, end, head) in open {
            if start - done > 0.05 {
                walls.push(piece(done, start));
            }
            let lintel = head.and_then(|head| Reach::between(head, top));
            if let Some(reach) = lintel
                && end > done
            {
                walls.push(piece(start.max(done), end).reaching(reach));
            }
            done = done.max(end);
        }
        if length - done > 0.05 {
            walls.push(piece(done, length));
        }
        walls
    }

    /// Whether a floor of this access lies right behind the wall `from`–`to`.
    fn is_behind(&self, from: Vec2, to: Vec2) -> bool {
        // As near as somebody inside comes to the wall.
        let near = 2.0 * crate::walk::BODY_RADIUS;
        // A recess in the wall itself (a blind arch, a doorway) is not
        // behind it: nobody goes further in than its depth.
        let deep = |ground: &&Polygon| ground.oriented_box().half_width >= crate::walk::BODY_RADIUS;
        let grounds = self.grounds.iter().filter(deep);
        let inside = self.floors.iter().map(Floor::outline).chain(grounds);
        inside.flat_map(Polygon::edges).any(|(a, b)| {
            crate::shape::distance_to_segment(a, from, to) < near
                || crate::shape::distance_to_segment(from, a, b) < near
                || crate::shape::distance_to_segment(to, a, b) < near
                || crate::shape::segments_cross(a, b, from, to)
        })
    }
}

/// How a building lets people in, if it does (under the portico of its
/// front on an arcade, between the columns of a theatre, up a stair against
/// a side), and the level it stands at, in metres above the sea: the
/// heights of the access are measured from there. `top` is how high its
/// walls stop who flies.
///
/// Whoever teaches the world to draw another way into a building (an open
/// hall, a gallery, a doorway without leaves) adds it here, with the same
/// measures the drawing uses.
pub fn access_of(
    building: &crate::city::Building,
    top: f32,
    terrain: &crate::terrain::Terrain,
) -> Option<(Access, f32)> {
    let level = crate::standing::level(terrain, building);
    let wall = building.finish().matter();
    let ground = |point: Vec2| terrain.height_at(point) - level;
    let access = if let Some(house) = building.playhouse() {
        theatre::access(house, top, wall, &ground)
    } else if let Some(hall) = building.loggia() {
        loggia::access(hall, top, wall, &ground)
    } else if let Some(church) = building.basilica() {
        basilica::access(church)
    } else if let Some(portico) = building.seen().and_then(|(_, seen)| seen.portico()) {
        portico.access(wall, &ground)
    } else {
        let front = building.front()?;
        let heights = (building.base(), top);
        portico::access(front, building.outline(), heights, wall, &ground)
    };
    (!access.is_empty()).then_some((access, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32, side: f32) -> [Vec2; 4] {
        [
            Vec2::new(x, y),
            Vec2::new(x + side, y),
            Vec2::new(x + side, y + side),
            Vec2::new(x, y + side),
        ]
    }

    #[test]
    fn one_steps_over_what_is_low_and_passes_under_what_is_high() {
        // A kerb, a low wall, a fence: from the ground up.
        assert!(!Reach::from_the_ground(0.12).stops(0.0));
        assert!(!Reach::from_the_ground(STEP_RISE).stops(0.0));
        assert!(Reach::from_the_ground(0.45).stops(0.0));
        assert!(Reach::from_the_ground(1.1).stops(0.0));
        // Jumping, the same wall is under the feet.
        assert!(!Reach::from_the_ground(1.1).stops(0.85));
        // A lintel above the head, a beam at the height of the chest.
        let lintel = Reach::between(2.3, 9.0).expect("a reach");
        assert!(!lintel.stops(0.0));
        assert!(lintel.stops(0.6), "jumping, the head meets it");
        assert!(Reach::between(1.2, 1.4).expect("a reach").stops(0.0));
        // Nothing fills no height, or a height upside down.
        assert_eq!(Reach::between(2.0, 2.0), None);
        assert_eq!(Reach::between(3.0, 2.0), None);
        assert_eq!(Reach::between(f32::NAN, 2.0), None);
        assert!(Reach::SKY.stops(500.0));
    }

    #[test]
    fn an_obstacle_measures_its_heights_from_the_ground_or_from_the_sea() {
        let fence = Obstacle::wall(Vec2::ZERO, Vec2::X, 1.0, Matter::Iron);
        // Wherever the ground is, a fence is a metre above it.
        assert!(fence.stops(0.0, 0.0) && fence.stops(0.0, 40.0));
        assert!(!fence.stops(0.8, 40.0));
        // A wall built level: its top is where it is, whatever the ground does.
        let built = fence.standing_at(5.0);
        assert_eq!(built.datum, Datum::Sea);
        assert!(built.stops(0.0, 5.0) && !built.stops(0.0, 5.8));
        assert!(built.stops(0.0, 4.0), "from lower ground it is higher");
    }

    #[test]
    fn a_floor_carries_who_is_a_step_below_it_and_no_lower() {
        let step =
            Floor::new(square(0.0, 0.0, 2.0), 0.25, Under::Solid, Matter::Stone).expect("a floor");
        assert!(step.covers(Vec2::new(1.0, 1.0)) && !step.covers(Vec2::new(3.0, 1.0)));
        assert!(step.carries(0.0) && step.carries(0.25) && step.carries(2.0));
        let podium = step.clone().lifted(0.6);
        assert!((podium.height() - 0.85).abs() < 1e-6);
        assert!(!podium.carries(0.0) && podium.carries(0.6));
        // Its sides stop the feet, from the ground to its surface.
        let mut sides = Vec::new();
        podium.sides(&mut sides);
        assert_eq!(sides.len(), 4);
        for side in &sides {
            assert_eq!((side.against, side.datum), (Against::Feet, Datum::Sea));
            assert!(!side.two_sided);
            assert!(side.stops(0.0, 0.0) && !side.stops(0.0, 0.6));
            // The normal looks away from the floor.
            let middle = (side.a + side.b) * 0.5;
            assert!(!podium.covers(middle + side.normal * 0.1));
            assert!(podium.covers(middle - side.normal * 0.1));
        }
        // A balcony: one passes under it, and stands on it once up there.
        let balcony = Floor::new(square(0.0, 0.0, 2.0), 4.0, Under::Open(3.7), Matter::Stone)
            .expect("a balcony");
        assert!(!balcony.reach().stops(0.0) && balcony.reach().stops(3.0));
        assert!(balcony.carries(3.9));
        // What is not a floor.
        let upside_down = Floor::new(square(0.0, 0.0, 2.0), 1.0, Under::Open(1.5), Matter::Stone);
        assert_eq!(upside_down, Err(FloorError::Height));
        let nowhere = Floor::new(square(0.0, 0.0, 2.0), f32::NAN, Under::Solid, Matter::Stone);
        assert_eq!(nowhere, Err(FloorError::Height));
        let a_line = Floor::new([Vec2::ZERO, Vec2::X], 1.0, Under::Solid, Matter::Stone);
        assert!(matches!(a_line, Err(FloorError::Outline(_))));
    }

    #[test]
    fn a_flight_is_steps_one_on_the_other_and_none_too_high_to_climb() {
        // Four steps up to a metre, from a line on the x axis: they climb north.
        let foot = (Vec2::ZERO, Vec2::new(3.0, 0.0));
        let steps = flight(foot, 4, 0.4, 0.25, 0.0, Matter::Stone).expect("a flight");
        assert_eq!(steps.len(), 4);
        let height_at = |point: Vec2| {
            steps
                .iter()
                .filter(|step| step.covers(point))
                .map(Floor::height)
                .fold(0.0_f32, f32::max)
        };
        for (step, wanted) in [0.25, 0.5, 0.75, 1.0].into_iter().enumerate() {
            let on_it = Vec2::new(1.5, 0.2 + 0.4 * step as f32);
            assert!((height_at(on_it) - wanted).abs() < 1e-6, "step {step}");
        }
        assert_eq!(height_at(Vec2::new(1.5, -0.1)), 0.0);
        assert_eq!(height_at(Vec2::new(1.5, 1.7)), 0.0);
        // Each is a step above the one before: one climbs them all.
        let mut feet = 0.0;
        for step in &steps {
            assert!(step.carries(feet));
            feet = step.height();
        }
        // Steps nobody climbs are not a flight.
        let steep = flight(foot, 3, 0.4, 0.34, 0.0, Matter::Stone);
        assert!(matches!(steep, Err(FloorError::TooHigh(_))));
        for (count, tread) in [(0, 0.4), (4, 0.1), (61, 0.4)] {
            let wrong = flight(foot, count, tread, 0.2, 0.0, Matter::Stone);
            assert_eq!(wrong, Err(FloorError::Steps));
        }
        let no_line = flight((Vec2::ZERO, Vec2::ZERO), 3, 0.4, 0.2, 0.0, Matter::Stone);
        assert!(matches!(no_line, Err(FloorError::Outline(_))));
    }

    #[test]
    fn steps_and_platforms_on_their_own_start_from_the_ground_where_they_stand() {
        let foot = (Vec2::new(10.0, 4.0), Vec2::new(13.0, 4.0));
        let steps = Walkway::steps(foot, 3, (0.35, 0.17), PALE_STONE).expect("steps");
        assert_eq!(steps.at(), Vec2::new(11.5, 4.0));
        let tops: Vec<f32> = steps.floors().iter().map(Floor::height).collect();
        assert_eq!(tops.len(), 3);
        assert!((tops[2] - 0.51).abs() < 1e-5 && (tops[0] - 0.17).abs() < 1e-5);
        assert!(Walkway::steps(foot, 3, (0.35, 0.5), PALE_STONE).is_err());
        let floor =
            Floor::new(square(0.0, 0.0, 6.0), 0.55, Under::Solid, Matter::Paving).expect("a floor");
        let platform = Walkway::platform(floor.clone());
        assert!(floor.covers(platform.at()));
        assert_eq!(platform.floors(), &[floor]);
    }

    #[test]
    fn a_wall_with_a_gap_stops_beside_it_and_above_it() {
        let (from, to) = (Vec2::ZERO, Vec2::new(10.0, 0.0));
        let mut access = Access::default();
        assert!(access.is_empty());
        // Nothing open: the wall, whole, one-sided.
        let whole = access.wall((from, to), 9.0, Matter::Brick);
        assert_eq!(whole.len(), 1);
        assert!(!whole[0].two_sided && whole[0].matter == Matter::Brick);
        // A doorway 2 m wide and 3 m high, drawn a little off the wall; and
        // one on another wall, which is not of this one.
        access.gaps.push(Gap {
            a: Vec2::new(6.0, 0.1),
            b: Vec2::new(4.0, -0.1),
            head: Some(3.0),
        });
        access.gaps.push(Gap {
            a: Vec2::new(4.0, 5.0),
            b: Vec2::new(6.0, 5.0),
            head: None,
        });
        let walls = access.wall((from, to), 9.0, Matter::Brick);
        assert_eq!(walls.len(), 3);
        let spans: Vec<(f32, f32)> = walls.iter().map(|wall| (wall.a.x, wall.b.x)).collect();
        assert_eq!(spans, vec![(0.0, 4.0), (4.0, 6.0), (6.0, 10.0)]);
        assert!(walls[0].stops(0.0, 0.0) && walls[2].stops(0.0, 0.0));
        // Under the lintel one walks; flying at 5 m one meets it.
        assert!(!walls[1].stops(0.0, 0.0) && walls[1].stops(5.0, 0.0));
        // With a floor behind it the wall holds from both sides.
        access.floors.push(
            Floor::new(square(4.0, 0.0, 2.0), 0.0, Under::Solid, Matter::Paving).expect("a floor"),
        );
        assert!(access.wall((from, to), 9.0, Matter::Brick)[0].two_sided);
        let far = (Vec2::new(0.0, 30.0), Vec2::new(10.0, 30.0));
        assert!(!access.wall(far, 9.0, Matter::Brick)[0].two_sided);
    }
}
