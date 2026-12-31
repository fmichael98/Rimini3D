//! A ground floor open on piers: the portico with a flat lintel that runs
//! under a house somebody measured, along its front and round its corners.
//!
//! The map draws the path under such a portico and nothing else; whoever
//! measured the house ([`crate::seen`]) knows where each pier stands, how
//! high the beam on them is, where one climbs from the street and where a
//! railing keeps one in. A [`Colonnade`] is that: an [`Arm`] for every side
//! of the house it runs along, with its piers, its floor (level, or the
//! ground as it goes) and the wall at its back.
//!
//! It says itself how one walks there ([`Colonnade::access`]): between the
//! piers one passes, piers and railings stop, the floor carries. The world
//! draws the same piers, floors and walls from the same measures.
//!
//! Distances run along each side from its corner with the front (along the
//! front itself from its left end, for who looks at it), heights from the
//! ground at the foot of the house.

mod ends;

use glam::Vec2;
use thiserror::Error;

use crate::city::Colour;
use crate::floor::{self, Access, Floor, Gap, Obstacle, Reach, Solid, Under};
use crate::lot::Lot;
use crate::matter::Matter;
use crate::seen::{OpeningSpec, Side};
use crate::shape::Polygon;
use crate::walk::BODY_RADIUS;

pub use ends::ArmEnd;

/// From where to where something goes along a wall, in metres.
pub type Span = (f32, f32);

/// The lowest and the highest a beam on piers is, in metres.
pub const HEIGHTS: (f32, f32) = (2.2, 12.0);
/// The shallowest and the deepest a portico is, in metres.
pub const DEPTHS: (f32, f32) = (1.5, 9.0);
/// The thinnest and the thickest pier, in metres.
pub const PIERS: (f32, f32) = (0.12, 2.0);
/// How far behind the line of the wall piers may stand, in metres.
pub const SET_BACK: f32 = 1.5;
/// The most piers of an arm.
pub const MOST_PIERS: usize = 60;
/// Half the side of the plinth of a column, as a part of its width.
pub const PLINTH: f32 = 0.66;
/// How high a railing is over the floor, in metres.
pub const RAIL: f32 = 1.0;
/// A step of a stair nobody measured: at most so high, and so deep.
pub const STEP: (f32, f32) = (0.17, 0.3);
/// Less than this between the floor and the ground needs no steps.
const FLUSH: f32 = 0.05;
/// How far from the corner of a house its outline may turn, in metres.
const NEAR: f32 = 0.6;
/// How near the corner an arm that reaches it starts or ends, in metres.
const CORNER: f32 = 0.3;
/// A wall goes on as long as it turns less than this (the cosine).
const STRAIGHT: f32 = 0.995;

/// What stands under the beam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PierShape {
    /// Square piers.
    #[default]
    Square,
    /// Round columns, each on its plinth and under its capital. The last one
    /// at an end of an arm, where two houses or two streets meet, is as a
    /// rule a pier: who saw one there writes it with [`ArmSpec::square`].
    Round,
}

/// How a portico ends at one end of an arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum End {
    /// Nobody said: a wall across it, until somebody who knows what stands
    /// beyond opens it ([`Colonnade::open_where_free`]).
    #[default]
    Unsaid,
    /// A wall across it, that somebody saw.
    Walled,
    /// One walks out of it.
    Open,
    /// Open to the air, with a railing across: the street is lower there.
    Railed,
}

/// One side of a house on piers, as it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ArmSpec {
    /// The side it runs along.
    pub side: Side,
    /// From where to where; the whole side when nobody says.
    pub extent: Option<Span>,
    /// The middle of every pier.
    pub piers: Vec<f32>,
    /// Those of them that are square piers in a row of columns.
    pub square: Vec<f32>,
    /// Where a railing closes it.
    pub rails: Vec<Span>,
    /// Where steps climb to it from the street.
    pub steps: Vec<Span>,
    /// How high its floor is, if it is level; else it is the ground.
    pub floor: Option<f32>,
    /// What closes its start and its end.
    pub ends: (End, End),
    /// How high the way out is at its start and at its end, where it is lower
    /// than the portico: the wall goes on over it.
    pub ways: (Option<f32>, Option<f32>),
    /// What somebody saw in the wall at its back.
    pub back: Vec<OpeningSpec>,
}

impl ArmSpec {
    /// An arm along the whole of a side, with nothing in it yet.
    pub fn along(side: Side) -> Self {
        Self {
            side,
            extent: None,
            piers: Vec::new(),
            square: Vec::new(),
            rails: Vec::new(),
            steps: Vec::new(),
            floor: None,
            ends: (End::Unsaid, End::Unsaid),
            ways: (None, None),
            back: Vec::new(),
        }
    }
}

/// A portico on piers, as it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ColonnadeSpec {
    /// Where the beam starts: under it one walks.
    pub height: f32,
    /// Where the beam ends and the walls above start.
    pub beam: f32,
    /// How far the wall at the back is from the line of the walls above.
    pub depth: f32,
    /// How wide a pier is along the wall, and across it.
    pub pier: (f32, f32),
    /// Square piers or round columns.
    pub shape: PierShape,
    /// Where the arches from pier to pier spring, if it has arches: their
    /// crown is where the beam starts.
    pub springing: Option<f32>,
    /// How far behind the line of the walls above the piers stand.
    pub set_back: f32,
    /// The colour of the piers.
    pub stone: Option<Colour>,
    /// The colour of the beam, if it is not that of the walls.
    pub lintel: Option<Colour>,
    /// The colour of the wall at the back, if it is not that of the walls.
    pub inside: Option<Colour>,
    /// The sides it runs along.
    pub arms: Vec<ArmSpec>,
}

/// Why a portico on piers does not fit its house.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ColonnadeError {
    /// A measure is not a number, or no portico has it.
    #[error("the measures of a portico on piers must be numbers a portico can have")]
    Measure,
    /// It runs along a wall the house has not, or twice along one.
    #[error("a portico runs once along the front or a side of its house")]
    NoWall,
    /// Its piers are not in it, or stand one against the other.
    #[error("the piers of a portico stand in it, one apart from the other")]
    Piers,
    /// There is no room to walk between the piers and the wall at the back.
    #[error("a portico is deep enough to walk behind its piers")]
    Narrow,
    /// A railing, a stair or an opening is not in its place.
    #[error("railings, steps and doors of a portico stay in it, each in its place")]
    OutOfPlace,
}

/// The line of a wall: its corner with the front, the way it runs from
/// there and the way into the house.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    corner: Vec2,
    along: Vec2,
    inwards: Vec2,
    length: f32,
}

impl Line {
    fn at(&self, along: f32, in_by: f32) -> Vec2 {
        self.corner + self.along * along + self.inwards * in_by
    }

    /// How far along this wall, `mine` metres behind it, one meets the line
    /// `theirs` metres behind another wall.
    fn meets(&self, mine: f32, other: &Self, theirs: f32) -> Option<f32> {
        let (from, towards) = (self.at(0.0, mine), other.at(0.0, theirs));
        let turn = self.along.perp_dot(other.along);
        (turn.abs() > 0.2).then(|| (towards - from).perp_dot(other.along) / turn)
    }
}

/// One side of the house on piers, with its measures against the walls.
#[derive(Debug, Clone, PartialEq)]
pub struct Arm {
    spec: ArmSpec,
    line: Line,
    /// Where it is open along the line of the wall.
    front: Span,
    /// Where its floor starts and ends: along the line of the wall, and
    /// along the wall at the back (they differ where it goes round a corner
    /// that is not square).
    floor: (Span, Span),
    /// From where to where the wall at its back goes.
    back: Span,
    /// Where its two ends come, at the wall at the back: the sides of a
    /// house need not be square with its front.
    ends: Span,
}

impl Arm {
    /// The side of the house it runs along.
    pub fn side(&self) -> Side {
        self.spec.side
    }

    /// The point `along` metres from the corner with the front and `in_by`
    /// metres behind the line of the wall.
    pub fn at(&self, along: f32, in_by: f32) -> Vec2 {
        self.line.at(along, in_by)
    }

    /// The way it runs from the corner with the front.
    pub fn along(&self) -> Vec2 {
        self.line.along
    }

    /// The way into the house.
    pub fn inwards(&self) -> Vec2 {
        self.line.inwards
    }

    /// From where to where it is open.
    pub fn span(&self) -> Span {
        self.front
    }

    /// From where to where the wall at its back goes.
    pub fn back_span(&self) -> Span {
        self.back
    }

    /// How high its floor is, if it is level.
    pub fn floor(&self) -> Option<f32> {
        self.spec.floor
    }

    /// The middle of every pier.
    pub fn piers(&self) -> &[f32] {
        &self.spec.piers
    }

    /// Where railings run between its piers.
    pub fn railed(&self) -> &[Span] {
        &self.spec.rails
    }

    /// Where steps climb to its floor.
    pub fn steps(&self) -> &[Span] {
        &self.spec.steps
    }

    /// What somebody saw in the wall at its back.
    pub fn back(&self) -> &[OpeningSpec] {
        &self.spec.back
    }

    /// The ground it covers from the line of the wall to the wall at the
    /// back, from `from` (at the two depths) to `to`, beginning `in_by`
    /// metres behind the line.
    fn cell(&self, from: Span, to: Span, in_by: f32, depth: f32) -> [Vec2; 4] {
        let share = in_by / depth;
        let near = |ends: Span| ends.0 + (ends.1 - ends.0) * share;
        [
            self.at(near(from), in_by),
            self.at(near(to), in_by),
            self.at(to.1, depth),
            self.at(from.1, depth),
        ]
    }

    /// Its whole ground, from the line of the wall to the wall at the back
    /// `depth` metres behind it, beginning `in_by` metres behind the line.
    pub fn ground(&self, depth: f32, in_by: f32) -> [Vec2; 4] {
        self.cell(self.floor.0, self.floor.1, in_by, depth)
    }

    /// Whether its start is where it goes round the corner of the house
    /// from the arm along the front.
    pub fn is_joined(&self) -> bool {
        self.floor.0.0 > self.front.0 + 0.01
    }
}

/// A portico on piers under a house: every pier in its arm, room to walk
/// behind them, a beam under the walls it carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Colonnade {
    spec: ColonnadeSpec,
    arms: Vec<Arm>,
}

/// Whether an end is closed by a wall.
fn is_walled(end: End) -> bool {
    matches!(end, End::Walled | End::Unsaid)
}

fn within(range: Span, value: f32) -> bool {
    (range.0..=range.1).contains(&value)
}

/// The wall of a side of a house, from its corner with the front on as long
/// as it goes straight. `corners` is the outline, counter-clockwise.
fn line_of(lot: &Lot, corners: &[Vec2], side: Side) -> Option<Line> {
    let left = |along: Vec2| Vec2::new(-along.y, along.x);
    if side == Side::Front {
        let along = lot.along();
        return Some(Line {
            corner: lot.from(),
            along,
            inwards: left(along),
            length: lot.width(),
        });
    }
    let (corner, forwards) = match side {
        Side::Right => (lot.to(), true),
        Side::Left => (lot.from(), false),
        Side::Front | Side::Back => return None,
    };
    let count = corners.len();
    let start = (0..count).min_by(|a, b| {
        let off = |index: usize| corners[index].distance_squared(corner);
        off(*a).total_cmp(&off(*b))
    })?;
    if corners[start].distance(corner) > NEAR {
        return None;
    }
    let next = |index: usize| {
        if forwards {
            (index + 1) % count
        } else {
            (index + count - 1) % count
        }
    };
    let (mut at, mut end) = (next(start), next(start));
    let first = (corners[end] - corners[start]).try_normalize()?;
    while at != start {
        let ahead = next(at);
        let way = (corners[ahead] - corners[at]).normalize_or_zero();
        if way.dot(first) < STRAIGHT {
            break;
        }
        (at, end) = (ahead, ahead);
    }
    let along = (corners[end] - corners[start]).try_normalize()?;
    // Going round with the house on the left, or the other way.
    let inwards = if forwards { left(along) } else { -left(along) };
    (inwards.dot(lot.inwards()).abs() < 0.8).then_some(Line {
        corner: corners[start],
        along,
        inwards,
        length: corners[start].distance(corners[end]),
    })
}

/// Where the two sides of a house meet the line `depth` metres behind its
/// front, for the arm along it; square with the arm
/// where it stops before them.
fn sides_of(lot: &Lot, corners: &[Vec2], line: &Line, front: Span, depth: f32) -> Span {
    let meet = |side: Side, at: f32, corner: f32| {
        let reaches = (at - corner).abs() < CORNER;
        let wall = reaches.then(|| line_of(lot, corners, side)).flatten();
        // A side as short as the portico is deep says nothing of its slant.
        wall.filter(|wall| wall.length >= depth)
            .and_then(|wall| line.meets(depth, &wall, 0.0))
            .unwrap_or(at)
    };
    (
        meet(Side::Left, front.0, 0.0),
        meet(Side::Right, front.1, line.length),
    )
}

impl ColonnadeSpec {
    /// Whether its measures are those of a portico under walls that go up
    /// to `eaves`.
    fn check(&self, eaves: f32) -> Result<(), ColonnadeError> {
        let sound = within(HEIGHTS, self.height)
            && self.beam >= self.height
            && self.beam < eaves
            && within(DEPTHS, self.depth)
            && within(PIERS, self.pier.0)
            && within(PIERS, self.pier.1)
            && within((0.0, SET_BACK), self.set_back)
            && self
                .springing
                .is_none_or(|from| from >= HEIGHTS.0 - 0.4 && from < self.height - 0.2)
            && self
                .arms
                .iter()
                .all(|arm| arm.floor.is_none_or(|floor| within((-1.0, 3.0), floor)));
        if !sound {
            return Err(ColonnadeError::Measure);
        }
        let walkway = self.depth - self.set_back - self.pier.1;
        if walkway < 4.0 * BODY_RADIUS {
            return Err(ColonnadeError::Narrow);
        }
        let sides: Vec<Side> = self.arms.iter().map(|arm| arm.side).collect();
        let twice = (0..sides.len()).any(|index| sides[..index].contains(&sides[index]));
        if sides.is_empty() || twice {
            return Err(ColonnadeError::NoWall);
        }
        Ok(())
    }

    /// Whether what is in an arm stays in it.
    fn check_arm(&self, arm: &ArmSpec, span: Span) -> Result<(), ColonnadeError> {
        let half = self.pier.0 * 0.5;
        let inside = |&(from, to): &Span| {
            from.is_finite() && to > from && from >= span.0 - 0.05 && to <= span.1 + 0.05
        };
        let apart = |pair: &[f32]| pair[1] - pair[0] >= self.pier.0 + 2.0 * BODY_RADIUS;
        let piers = arm.piers.len() <= MOST_PIERS
            && arm
                .piers
                .iter()
                .all(|pier| inside(&(pier - half + 0.05, pier + half - 0.05)))
            && arm.piers.windows(2).all(apart);
        if !piers {
            return Err(ColonnadeError::Piers);
        }
        let clash = arm.steps.iter().any(|stair| {
            arm.rails
                .iter()
                .any(|rail| stair.1.min(rail.1) - stair.0.max(rail.0) > 0.05)
        });
        let lower = |way: Option<f32>| way.is_none_or(|way| within((2.0, self.height), way));
        let in_place = !clash
            && lower(arm.ways.0)
            && lower(arm.ways.1)
            && arm.rails.iter().chain(&arm.steps).all(inside)
            && (arm.steps.is_empty() || arm.floor.is_some())
            && arm
                .back
                .iter()
                .all(|opening| inside(&opening.span()) && opening.heights.1 <= self.height);
        if in_place {
            Ok(())
        } else {
            Err(ColonnadeError::OutOfPlace)
        }
    }
}

impl Colonnade {
    /// Checks a spec against the house: `lot` is where its front is,
    /// `corners` its outline (counter-clockwise), `eaves` how high its
    /// walls go.
    pub fn new(
        spec: ColonnadeSpec,
        lot: &Lot,
        corners: &[Vec2],
        eaves: f32,
    ) -> Result<Self, ColonnadeError> {
        spec.check(eaves)?;
        let mut arms = Vec::with_capacity(spec.arms.len());
        for arm in &spec.arms {
            let line = line_of(lot, corners, arm.side).ok_or(ColonnadeError::NoWall)?;
            let whole = (0.0, line.length);
            let front = arm.extent.unwrap_or(whole);
            let fits = front.0 >= -0.05 && front.1 <= line.length + 0.3 && front.1 - front.0 > 1.0;
            if !fits {
                return Err(ColonnadeError::OutOfPlace);
            }
            let front = (front.0.max(0.0), front.1.min(line.length));
            spec.check_arm(arm, front)?;
            let ends = if arm.side == Side::Front {
                sides_of(lot, corners, &line, front, spec.depth)
            } else {
                front
            };
            arms.push(Arm {
                spec: arm.clone(),
                line,
                front,
                // Where the sides of the house are askew the ground and the
                // wall at the back go as far as they do.
                floor: ((front.0, ends.0), (front.1, ends.1)),
                back: ends,
                ends,
            });
        }
        let mut colonnade = Self { spec, arms };
        colonnade.join();
        Ok(colonnade)
    }

    /// Where the arms along the sides leave the one along the front, their
    /// floors start behind its own and the walls at the back meet.
    fn join(&mut self) {
        let depth = self.spec.depth;
        let Some(front) = self
            .arms
            .iter()
            .position(|arm| arm.spec.side == Side::Front)
        else {
            return;
        };
        let along = self.arms[front].clone();
        let mut back = along.back;
        for arm in &mut self.arms {
            let at_the_corner = match arm.spec.side {
                Side::Left => along.front.0 < depth,
                Side::Right => along.front.1 > along.line.length - depth,
                Side::Front | Side::Back => false,
            };
            if !at_the_corner || arm.front.0 > 0.3 {
                continue;
            }
            let start = (
                arm.line.meets(0.0, &along.line, depth),
                arm.line.meets(depth, &along.line, depth),
                along.line.meets(depth, &arm.line, depth),
            );
            let (Some(outer), Some(inner), Some(corner)) = start else {
                continue;
            };
            arm.floor.0 = (outer, inner);
            arm.back.0 = inner;
            if arm.spec.side == Side::Left {
                back.0 = corner;
            } else {
                back.1 = corner;
            }
        }
        self.arms[front].back = back;
    }

    /// Where the beam starts: under it one walks.
    pub fn height(&self) -> f32 {
        self.spec.height
    }

    /// Where the beam ends and the walls above start.
    pub fn beam(&self) -> f32 {
        self.spec.beam
    }

    /// How far the wall at the back is from the line of the walls above.
    pub fn depth(&self) -> f32 {
        self.spec.depth
    }

    /// How far behind the line of the walls above the piers start and end.
    pub fn pier_line(&self) -> Span {
        (self.spec.set_back, self.spec.set_back + self.spec.pier.1)
    }

    /// Where the arches from pier to pier spring, if it has arches.
    pub fn springing(&self) -> Option<f32> {
        self.spec.springing
    }

    /// What stands at `middle` along an arm.
    pub fn stands_on(&self, arm: &Arm, middle: f32) -> PierShape {
        let square = arm.spec.square.iter().any(|at| (at - middle).abs() < 0.01);
        if square {
            PierShape::Square
        } else {
            self.spec.shape
        }
    }

    /// How wide a pier is along the wall.
    pub fn pier_width(&self) -> f32 {
        self.spec.pier.0
    }

    /// The colours of piers, beam and wall at the back, where somebody saw
    /// them.
    pub fn colours(&self) -> [Option<Colour>; 3] {
        [self.spec.stone, self.spec.lintel, self.spec.inside]
    }

    /// The sides it runs along.
    pub fn arms(&self) -> &[Arm] {
        &self.arms
    }

    /// The stretches of the outline it leaves open, and how high: up to the
    /// walls above along its arms, up to the beam where one walks out of an
    /// end.
    pub fn open(&self) -> Vec<(Vec2, Vec2, f32)> {
        let depth = self.spec.depth;
        self.arms
            .iter()
            .flat_map(|arm| {
                let (from, to) = arm.front;
                let end = |end: End, at: f32, far: f32, way: Option<f32>| {
                    let high = way.unwrap_or(self.spec.height);
                    (!is_walled(end)).then(|| (arm.at(at, 0.0), arm.at(far, depth), high))
                };
                [
                    Some((arm.at(from, 0.0), arm.at(to, 0.0), self.spec.beam)),
                    end(arm.spec.ends.0, from, arm.ends.0, arm.spec.ways.0),
                    end(arm.spec.ends.1, to, arm.ends.1, arm.spec.ways.1),
                ]
            })
            .flatten()
            .collect()
    }

    /// Whether a point of the outline is on a stretch it leaves open.
    pub fn opens_at(&self, point: Vec2) -> bool {
        self.open()
            .iter()
            .any(|(a, b, _)| crate::shape::distance_to_segment(point, *a, *b) < floor::ON_THE_WALL)
    }

    /// The two ends of an arm, where they are walled across: nobody walks
    /// out of them, and the portico does not go round a corner there.
    pub fn closed_ends(&self, arm: &Arm) -> [Option<(Vec2, Vec2)>; 2] {
        let depth = self.spec.depth;
        let goes_on = |side: Side| {
            arm.spec.side == Side::Front
                && self
                    .arms
                    .iter()
                    .any(|other| other.spec.side == side && other.is_joined())
        };
        let (from, to) = arm.front;
        let (first, last) = arm.spec.ends;
        let across =
            |closed: bool, at: f32, far: f32| closed.then(|| (arm.at(at, 0.0), arm.at(far, depth)));
        [
            across(
                is_walled(first) && !arm.is_joined() && !goes_on(Side::Left),
                from,
                arm.ends.0,
            ),
            across(is_walled(last) && !goes_on(Side::Right), to, arm.ends.1),
        ]
    }

    /// The wall over the way out of an arm, at each of its two ends, where
    /// that is lower than the portico: its foot is as high as the way.
    pub fn over_the_ends(&self, arm: &Arm) -> [Option<(Vec2, Vec2, f32)>; 2] {
        let depth = self.spec.depth;
        let over = |way: Option<f32>, at: f32, far: f32| {
            way.filter(|way| *way < self.spec.height - 0.02)
                .map(|way| (arm.at(at, 0.0), arm.at(far, depth), way))
        };
        [
            over(arm.spec.ways.0, arm.front.0, arm.ends.0),
            over(arm.spec.ways.1, arm.front.1, arm.ends.1),
        ]
    }

    /// The railings of an arm, from end to end: those between its piers, and
    /// those across its ends.
    pub fn railings(&self, arm: &Arm) -> Vec<(Vec2, Vec2)> {
        let (near, far) = self.pier_line();
        let line = f32::midpoint(near, far);
        let (from, to) = arm.front;
        let inside = self.spec.pier.0 * 0.5;
        let across = |end: End, at: f32| {
            (end == End::Railed).then(|| (arm.at(at, far), arm.at(at, self.spec.depth)))
        };
        let along = arm.spec.rails.iter();
        along
            .map(|(from, to)| (arm.at(*from, line), arm.at(*to, line)))
            .chain(across(arm.spec.ends.0, from + inside))
            .chain(across(arm.spec.ends.1, to - inside))
            .collect()
    }

    /// The plan of a pier: for a column, the square of its plinth.
    pub fn pier(&self, arm: &Arm, middle: f32) -> [Vec2; 4] {
        if self.stands_on(arm, middle) == PierShape::Round {
            let (near, far) = self.pier_line();
            let (half, deep) = (self.spec.pier.0 * PLINTH, f32::midpoint(near, far));
            return [
                arm.at(middle - half, deep - half),
                arm.at(middle + half, deep - half),
                arm.at(middle + half, deep + half),
                arm.at(middle - half, deep + half),
            ];
        }
        let (half, (near, far)) = (self.spec.pier.0 * 0.5, self.pier_line());
        [
            arm.at(middle - half, near),
            arm.at(middle + half, near),
            arm.at(middle + half, far),
            arm.at(middle - half, far),
        ]
    }

    /// The floors of the arms that have one, and the steps that climb to
    /// them; `ground` gives the height of the ground over the level the
    /// house stands at.
    pub fn floors(&self, ground: &dyn Fn(Vec2) -> f32) -> Vec<Floor> {
        let tone = self.spec.stone.unwrap_or(floor::PALE_STONE);
        let mut floors = Vec::new();
        for arm in &self.arms {
            let Some(level) = arm.spec.floor else {
                continue;
            };
            let mut start = arm.floor.0;
            let mut stairs = arm.spec.steps.clone();
            stairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (from, to) in stairs {
                let foot = (arm.at(from, 0.0), arm.at(to, 0.0));
                let before = foot.0.midpoint(foot.1) - arm.line.inwards * 0.3;
                let climb = level - ground(before);
                if climb < FLUSH {
                    continue;
                }
                let count = (climb / STEP.0).ceil().clamp(1.0, 60.0);
                let run = (count - 1.0) * STEP.1;
                if run >= self.spec.depth - 2.0 * BODY_RADIUS {
                    continue;
                }
                self.lay(&mut floors, arm, (start, (from, from)), 0.0, level);
                self.lay(&mut floors, arm, ((from, from), (to, to)), run, level);
                let mut step = 1.0;
                while step < count {
                    let near = (step - 1.0) * STEP.1;
                    let height = level - climb + climb * step / count;
                    let plan = [
                        arm.at(from, near),
                        arm.at(to, near),
                        arm.at(to, run),
                        arm.at(from, run),
                    ];
                    floors.extend(Floor::new(plan, height, Under::Solid, Matter::Stone));
                    step += 1.0;
                }
                start = (to, to);
            }
            self.lay(&mut floors, arm, (start, arm.floor.1), 0.0, level);
        }
        floors.into_iter().map(|floor| floor.toned(tone)).collect()
    }

    /// Lays a piece of the floor of an arm.
    fn lay(&self, floors: &mut Vec<Floor>, arm: &Arm, ends: (Span, Span), in_by: f32, level: f32) {
        if ends.1.1 - ends.0.1 < 0.05 {
            return;
        }
        let plan = arm.cell(ends.0, ends.1, in_by, self.spec.depth);
        floors.extend(Floor::new(plan, level, Under::Solid, Matter::Paving));
    }

    /// How one walks there: open between the piers, closed at the back.
    pub fn access(&self, wall: Matter, ground: &dyn Fn(Vec2) -> f32) -> Access {
        let (height, depth) = (self.spec.height, self.spec.depth);
        let mut access = Access {
            gaps: self
                .open()
                .into_iter()
                .map(|(a, b, high)| Gap {
                    a,
                    b,
                    head: Some(high.min(height)),
                })
                .collect(),
            floors: self.floors(ground),
            ..Access::default()
        };
        for arm in &self.arms {
            let back = arm.back;
            access.walls.push(Obstacle::wall(
                arm.at(back.0, depth),
                arm.at(back.1, depth),
                height,
                wall,
            ));
            for (a, b) in self.closed_ends(arm).into_iter().flatten() {
                access.walls.push(Obstacle::wall(a, b, height, wall));
            }
            for middle in &arm.spec.piers {
                if let Ok(plan) = Polygon::plan(self.pier(arm, *middle)) {
                    let reach = Reach::from_the_ground(height);
                    access.solids.push(Solid::new(plan, reach, Matter::Stone));
                }
            }
            for (a, b) in self.railings(arm) {
                let foot = arm.spec.floor.unwrap_or_else(|| ground(a).max(ground(b)));
                access
                    .walls
                    .push(Obstacle::wall(a, b, foot + RAIL, Matter::Iron));
            }
            if arm.spec.floor.is_none() {
                access.grounds.extend(Polygon::plan(arm.ground(depth, 0.0)));
            }
        }
        access
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lot::{HouseLook, LotSpec};

    /// A house twenty metres wide and fourteen deep, its front to the south,
    /// its right side a little askew.
    fn house() -> (Lot, Vec<Vec2>) {
        let corners = [(0.0, 0.0), (20.0, 0.0), (20.5, 14.0), (0.0, 14.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(corners.clone()).expect("a block");
        let spec = LotSpec {
            from: Vec2::ZERO,
            to: Vec2::new(20.0, 0.0),
            depth: Some(14.0),
            look: HouseLook::default(),
        };
        (Lot::new(spec, &block, &[]).expect("a house"), corners)
    }

    fn spec() -> ColonnadeSpec {
        ColonnadeSpec {
            height: 4.0,
            beam: 4.5,
            depth: 4.0,
            pier: (0.6, 0.7),
            shape: PierShape::Square,
            springing: None,
            set_back: 0.2,
            stone: None,
            lintel: None,
            inside: None,
            arms: vec![
                ArmSpec {
                    piers: vec![0.5, 5.0, 9.5, 14.0, 19.5],
                    rails: vec![(5.3, 9.2)],
                    steps: vec![(10.5, 13.0)],
                    floor: Some(0.8),
                    ..ArmSpec::along(Side::Front)
                },
                ArmSpec {
                    piers: vec![5.0, 9.5, 13.5],
                    ends: (End::Walled, End::Open),
                    floor: Some(0.8),
                    ..ArmSpec::along(Side::Right)
                },
            ],
        }
    }

    fn built(spec: ColonnadeSpec) -> Result<Colonnade, ColonnadeError> {
        let (lot, corners) = house();
        Colonnade::new(spec, &lot, &corners, 12.0)
    }

    /// Whether a body with its feet at `feet` is stopped at a point.
    fn stopped(access: &Access, point: Vec2, feet: f32) -> bool {
        access.inside().any(|side| {
            side.stops(feet, 0.0)
                && crate::shape::distance_to_segment(point, side.a, side.b) < BODY_RADIUS
        })
    }

    fn floor_at(access: &Access, point: Vec2) -> Option<f32> {
        access
            .floors
            .iter()
            .filter(|floor| floor.covers(point))
            .map(Floor::height)
            .max_by(f32::total_cmp)
    }

    #[test]
    fn one_walks_between_the_piers_and_round_the_corner_but_not_through_them() {
        let access = built(spec())
            .expect("a portico")
            .access(Matter::Plaster, &|_| 0.0);
        // Behind the piers all along the front, round the corner, out of
        // the far end of the side.
        for point in [
            Vec2::new(2.0, 2.5),
            Vec2::new(12.0, 2.5),
            Vec2::new(18.0, 2.0),
            Vec2::new(18.4, 7.0),
            Vec2::new(18.4, 13.0),
        ] {
            assert_eq!(floor_at(&access, point), Some(0.8), "{point}");
            assert!(!stopped(&access, point, 0.8), "{point}");
        }
        // The piers, the wall at the back, the railing stop.
        for point in [
            Vec2::new(5.0, 0.5),
            Vec2::new(19.9, 5.0),
            Vec2::new(8.0, 4.0),
            Vec2::new(16.2, 9.0),
            Vec2::new(7.0, 0.55),
        ] {
            assert!(stopped(&access, point, 0.8), "{point}");
        }
        // Between two piers with no railing one passes.
        assert!(!stopped(&access, Vec2::new(2.7, 0.5), 0.8));
        // The floor of the front ends where that of the side starts.
        let covering = |point: Vec2| {
            let over = access.floors.iter().filter(|floor| floor.covers(point));
            over.filter(|floor| (floor.height() - 0.8).abs() < 1e-3)
                .count()
        };
        for x in 0..20 {
            for y in 0..14 {
                let point = Vec2::new(x as f32 + 0.33, y as f32 + 0.41);
                assert!(covering(point) <= 1, "{point}");
            }
        }
    }

    #[test]
    fn steps_climb_from_the_street_where_somebody_saw_them() {
        let colonnade = built(spec()).expect("a portico");
        let access = colonnade.access(Matter::Plaster, &|_| 0.0);
        let mut feet = 0.0;
        // From the street in front of the stair onto the floor.
        for step in 0..30 {
            let point = Vec2::new(12.0, step as f32 * 0.1);
            let here = floor_at(&access, point).unwrap_or(0.0);
            assert!(here - feet < crate::walk::STEP_RISE, "{point}: {here}");
            feet = here;
        }
        assert!((feet - 0.8).abs() < 1e-3);
        // Where the ground is level with the floor there are no steps.
        let flat = colonnade.floors(&|_| 0.79);
        assert!(flat.iter().all(|floor| (floor.height() - 0.8).abs() < 1e-3));
    }

    #[test]
    fn an_arm_with_no_floor_is_walked_on_the_ground() {
        let mut spec = spec();
        spec.arms.truncate(1);
        spec.arms[0].floor = None;
        spec.arms[0].steps.clear();
        spec.arms[0].ends = (End::Open, End::Railed);
        let colonnade = built(spec).expect("a portico");
        let access = colonnade.access(Matter::Plaster, &|_| 0.3);
        assert_eq!(access.floors.len(), 0);
        assert!(access.grounds[0].contains(Vec2::new(10.0, 3.0)));
        // The railing is as high as it is over the ground there.
        assert!(stopped(&access, Vec2::new(7.0, 0.55), 0.3));
        // Its two ends are open: the front and both ends, three gaps.
        assert_eq!(access.gaps.len(), 3);
        assert!(colonnade.opens_at(Vec2::new(0.0, 2.0)));
        assert!(!colonnade.opens_at(Vec2::new(0.0, 6.0)));
        // Out of the left one one walks; across the right one is a railing.
        assert!(!stopped(&access, Vec2::new(0.2, 2.5), 0.3));
        assert!(stopped(&access, Vec2::new(19.7, 2.5), 0.3));
    }

    #[test]
    fn an_open_end_opens_the_wall_the_house_has_there_even_a_slanting_one() {
        // Houses of a row part along the lines of the land register, which
        // need not be square with the street.
        let corners = [(0.0, 0.0), (10.0, 0.0), (18.0, 14.0), (8.0, 14.0)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec();
        let block = Polygon::new(corners.clone()).expect("a block");
        let house = LotSpec {
            from: Vec2::ZERO,
            to: Vec2::new(10.0, 0.0),
            depth: Some(14.0),
            look: HouseLook::default(),
        };
        let lot = Lot::new(house, &block, &[]).expect("a house");
        let mut spec = spec();
        spec.arms.truncate(1);
        spec.arms[0] = ArmSpec {
            piers: vec![3.0, 7.0],
            ends: (End::Open, End::Open),
            ..ArmSpec::along(Side::Front)
        };
        let colonnade = Colonnade::new(spec, &lot, &corners, 12.0).expect("a portico");
        let access = colonnade.access(Matter::Plaster, &|_| 0.0);
        for (from, to) in [(corners[1], corners[2]), (corners[3], corners[0])] {
            let open = access.gaps.iter().find_map(|gap| gap.opens(from, to));
            let (start, end) = open.expect("the side is open");
            let deep = 4.0 * from.distance(to) / 14.0;
            assert!((end - start - deep).abs() < 0.05, "{start} {end}");
        }
    }

    #[test]
    fn columns_stand_on_their_plinths_among_square_piers_and_arches_have_room() {
        let (lot, corners) = house();
        let mut round = spec();
        round.shape = PierShape::Round;
        round.arms[0].square = vec![0.5, 19.5];
        round.springing = Some(2.6);
        let portico = Colonnade::new(round.clone(), &lot, &corners, 12.0).expect("a portico");
        let front = &portico.arms()[0];
        assert_eq!(portico.stands_on(front, 0.5), PierShape::Square);
        assert_eq!(portico.stands_on(front, 5.0), PierShape::Round);
        let [a, b, ..] = portico.pier(front, 5.0);
        assert!((a.distance(b) - 2.0 * PLINTH * 0.6).abs() < 1e-4);
        assert_eq!(portico.springing(), Some(2.6));
        round.springing = Some(3.95);
        assert!(Colonnade::new(round, &lot, &corners, 12.0).is_err());
    }

    #[test]
    fn a_way_out_lower_than_the_portico_has_wall_over_it() {
        let (lot, corners) = house();
        let mut low = spec();
        low.arms[1].ways.1 = Some(2.8);
        let portico = Colonnade::new(low.clone(), &lot, &corners, 12.0).expect("a portico");
        let over = portico.over_the_ends(&portico.arms()[1]);
        assert!(over[0].is_none());
        assert!(over[1].is_some_and(|(_, _, way)| way == 2.8));
        assert!(portico.open().iter().any(|(_, _, high)| *high == 2.8));
        low.arms[1].ways.1 = Some(1.5);
        assert!(Colonnade::new(low, &lot, &corners, 12.0).is_err());
    }

    #[test]
    fn what_is_no_portico_is_refused() {
        type Slip = fn(&mut ColonnadeSpec);
        let slips: [(Slip, ColonnadeError); 10] = [
            (|spec| spec.height = f32::NAN, ColonnadeError::Measure),
            (|spec| spec.beam = 3.0, ColonnadeError::Measure),
            (|spec| spec.beam = 13.0, ColonnadeError::Measure),
            (|spec| spec.depth = 1.6, ColonnadeError::Narrow),
            (|spec| spec.arms.clear(), ColonnadeError::NoWall),
            (
                |spec| spec.arms[1].side = Side::Front,
                ColonnadeError::NoWall,
            ),
            (
                |spec| spec.arms[1].side = Side::Back,
                ColonnadeError::NoWall,
            ),
            (|spec| spec.arms[0].piers[1] = 0.9, ColonnadeError::Piers),
            (|spec| spec.arms[0].piers[4] = 20.4, ColonnadeError::Piers),
            (
                |spec| spec.arms[0].rails.push((12.0, 14.0)),
                ColonnadeError::OutOfPlace,
            ),
        ];
        for (index, (slip, error)) in slips.into_iter().enumerate() {
            let mut wrong = spec();
            slip(&mut wrong);
            assert_eq!(built(wrong), Err(error), "slip {index}");
        }
    }

    #[test]
    fn an_end_nobody_saw_is_a_way_out_unless_something_stands_beyond() {
        let with = |ends| {
            let mut spec = spec();
            spec.arms.truncate(1);
            spec.arms[0].ends = ends;
            built(spec).expect("a portico")
        };
        let closed = |portico: &Colonnade| {
            portico
                .closed_ends(&portico.arms()[0])
                .map(|end| end.is_some())
        };
        let mut house = with((End::Unsaid, End::Unsaid));
        assert_eq!(
            (house.unsaid_ends().len(), closed(&house)),
            (2, [true, true])
        );
        // A house right against its first end; a street at the other one.
        let (start, along) = (house.arms()[0].at(0.0, 0.0), house.arms()[0].along());
        let opened = house.open_where_free(&|at| (at - start).dot(along) > 0.0);
        assert_eq!((opened.len(), closed(&house)), (1, [true, false]));
        // One somebody saw closed stays closed.
        let mut seen = with((End::Walled, End::Walled));
        assert_eq!(seen.open_where_free(&|_| true).len(), 0);
        assert_eq!(closed(&seen), [true, true]);
    }
}
