//! One house inside a block the map draws whole.
//!
//! In an old town the map often draws all the houses between two side
//! streets as a single outline. Somebody who looked at one of them (on a
//! photograph, or standing in front of it) can say where it is with two
//! points on the wall along the street, the two ends of its front, and then
//! what it looks like: how many floors, what colour, which shutters. A
//! [`Lot`] is that house, fitted to the outline of its block: the stretch
//! of wall between the two ends, and how far behind the wall it goes.
//!
//! What cannot be a house is not a lot: ends that are not on the wall, a
//! front too narrow to live behind, a front that turns a corner, measures
//! that are not numbers. Two lots of one block never share a piece of wall
//! (see [`fitted`]).

use glam::Vec2;
use thiserror::Error;

use crate::city::{Colour, RoofShape, WallFinish};
use crate::hung::RoofEdge;
use crate::shape::{Polygon, closest_on_segment, ray_to_segment};

/// How far from the wall an end of a front may be written, in metres: it is
/// then moved onto the wall.
pub const ON_THE_WALL: f32 = 1.5;
/// The narrowest front a house has, in metres.
pub const NARROWEST: f32 = 2.5;
/// How far the wall may stray from the straight line between the two ends
/// of a front, in metres: further than this, it turns a corner.
pub const BEND: f32 = 2.0;
/// The shallowest and the deepest a house goes behind its front, in metres.
pub const DEPTH: (f32, f32) = (3.0, 40.0);
/// How deep a house goes when nobody says: the usual house of an old town.
pub const USUAL_DEPTH: f32 = 12.0;
/// Less than this left behind a house of the usual depth is not another
/// building, in metres: the house takes it.
pub const LEAST_BEHIND: f32 = 4.0;
/// The most floors a house has.
pub const MOST_LEVELS: u8 = 30;
/// The lowest and the highest eaves a house has, in metres above the ground.
pub const EAVES: (f32, f32) = (2.2, 120.0);
/// The most window axes somebody counts on one front.
pub const MOST_BAYS: u8 = 40;
/// The least wall one window axis takes, in metres: a window and the piers
/// that part it from the next.
pub const NARROWEST_BAY: f32 = 1.2;
/// How much wall two fronts may share before they overlap, in metres.
const SHARED: f32 = 0.3;
/// How far to each side the ground of a house opens, for a metre of depth,
/// when it goes as far as the sides of its block.
const ASKEW: f32 = 0.6;
/// Where the wall turns more than this it goes round a corner, onto
/// another street (the cosine of the turn).
const CORNER: f32 = 0.8;

/// The shutters of the windows of a house, as far as somebody saw them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shutters {
    /// Nobody said: whoever draws the house decides.
    #[default]
    Unknown,
    /// The windows have none.
    Absent,
    /// The windows have shutters; nobody said what colour.
    Present,
    /// Shutters painted this colour.
    Painted(Colour),
}

/// The street door of a house, as far as somebody saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Door {
    /// Nobody said: whoever draws the house decides.
    #[default]
    Unknown,
    /// The front has none: the house is entered from somewhere else.
    Absent,
    /// In this window axis of the front, counted from the left of who
    /// looks at it, starting from one.
    InBay(u8),
}

/// What the ground floor of a house is, as far as somebody saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroundFloor {
    /// Nobody said: whoever draws the house decides.
    #[default]
    Unknown,
    /// Windows like upstairs: people live there.
    Homes,
    /// Shop windows.
    Shops,
}

/// Something a front has or has not, as far as somebody saw it: string
/// courses, stone frames around the windows, a plinth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Feature {
    /// Nobody said: whoever draws the house decides.
    #[default]
    Unknown,
    /// The front has none.
    Absent,
    /// The front has it.
    Present,
}

impl Feature {
    /// What somebody saw, or else what whoever draws the house decided.
    pub fn or(self, decided: bool) -> bool {
        match self {
            Self::Unknown => decided,
            Self::Absent => false,
            Self::Present => true,
        }
    }
}

/// Where the two sides of a house run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flanks {
    /// Square with the front.
    #[default]
    Square,
    /// Along the sides of the block, though they leave the front askew: for
    /// a house that has the whole width of its block.
    OfTheBlock,
}

/// What somebody saw of a house: everything is optional but, where it is
/// said, it is said of this house alone.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HouseLook {
    /// Floors above ground.
    pub levels: Option<u8>,
    /// Height of the eaves above the ground, in metres.
    pub eaves: Option<f32>,
    /// What the walls are made of.
    pub finish: Option<WallFinish>,
    /// Colour of the walls.
    pub wall_colour: Option<Colour>,
    /// Roof shape.
    pub roof: Option<RoofShape>,
    /// Colour of the roof, as seen from above.
    pub roof_colour: Option<Colour>,
    /// The shutters of its windows.
    pub shutters: Shutters,
    /// How many window axes its front has, side by side.
    pub bays: Option<u8>,
    /// Its street door.
    pub door: Door,
    /// Its ground floor.
    pub ground_floor: GroundFloor,
    /// String courses between its floors and a cornice of stone under its
    /// eaves.
    pub courses: Feature,
    /// Frames of stone around its windows.
    pub surrounds: Feature,
    /// A plinth along the foot of its walls.
    pub plinth: Feature,
    /// Whether the front is a gable end: the ridge of the roof runs from
    /// the front to the back, and the front goes up to it.
    pub gable: Feature,
    /// Where its two sides run.
    pub flanks: Flanks,
    /// Whether its front goes round, following its wall from one street into
    /// the next: what is on it is then measured along the wall
    /// ([`crate::bent::FrontLine`]).
    pub curved: bool,
    /// The edge of its roof, as one sees it from the street.
    pub edge: Option<RoofEdge>,
    /// The colour of its street door.
    pub door_colour: Option<Colour>,
    /// The colour of the railing round the terrace on its roof.
    pub terrace_rail: Option<Colour>,
}

/// What is written of a house before it is fitted to its block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LotSpec {
    /// One end of the front, on the wall along the street.
    pub from: Vec2,
    /// The other end.
    pub to: Vec2,
    /// How far behind the front the house goes, where somebody measured it.
    pub depth: Option<f32>,
    /// What the house looks like.
    pub look: HouseLook,
}

/// Why a spec is not a house of its block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LotError {
    /// A measure is not a number, or is out of range.
    #[error("the measures of a house must be numbers a house can have")]
    Measure,
    /// An end of the front is not on the wall of the block.
    #[error("the two ends of a front must be on the wall of the block")]
    OffTheWall,
    /// The front is too narrow.
    #[error("a front is at least 2.5 m wide")]
    TooNarrow,
    /// The wall between the two ends is not one front.
    #[error("the wall between the two ends of a front turns a corner")]
    AroundACorner,
    /// The front is too short for the windows counted on it.
    #[error("a front has room for a window axis every 1.2 m at most")]
    Crowded,
    /// Another house of the block already has part of this wall.
    #[error("another house already stands on part of this wall")]
    Overlap,
}

/// One house of a block: its front on the wall and how deep it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lot {
    from: Vec2,
    to: Vec2,
    depth: f32,
    /// The depth somebody measured, if anybody did.
    stated_depth: Option<f32>,
    /// Where the front starts along the outline, and how long the wall is
    /// from there to its end, going round counter-clockwise.
    start: f32,
    wall: f32,
    /// The length of the whole outline.
    around: f32,
    look: HouseLook,
}

/// A point on an outline: where it is and how far along the outline.
#[derive(Debug, Clone, Copy)]
struct OnWall {
    point: Vec2,
    along: f32,
}

/// The point of the outline closest to `point`, with how far the two are.
fn onto_wall(outline: &Polygon, point: Vec2) -> (OnWall, f32) {
    let mut best = (OnWall { point, along: 0.0 }, f32::INFINITY);
    let mut walked = 0.0;
    for (a, b) in outline.edges() {
        let closest = closest_on_segment(point, a, b);
        let distance = closest.distance(point);
        if distance < best.1 {
            best = (
                OnWall {
                    point: closest,
                    along: walked + a.distance(closest),
                },
                distance,
            );
        }
        walked += a.distance(b);
    }
    best
}

/// The point of an outline `along` metres from its first corner, going
/// round counter-clockwise (and round again, past the end).
fn point_at(outline: &Polygon, along: f32) -> Vec2 {
    let mut left = along.rem_euclid(outline.perimeter());
    for (a, b) in outline.edges() {
        let side = a.distance(b);
        if left <= side {
            return a + (b - a) * (left / side.max(1e-6));
        }
        left -= side;
    }
    outline.points()[0]
}

/// Where the wall of an outline turns a corner: how far along it each is.
fn corners(outline: &Polygon) -> Vec<f32> {
    let points = outline.points();
    let mut found = Vec::new();
    let mut walked = 0.0;
    for (index, corner) in points.iter().enumerate() {
        let before = points[(index + points.len() - 1) % points.len()];
        let after = points[(index + 1) % points.len()];
        let (arriving, leaving) = (
            (*corner - before).normalize_or_zero(),
            (after - *corner).normalize_or_zero(),
        );
        if arriving.dot(leaving) < CORNER {
            found.push(walked);
        }
        walked += corner.distance(after);
    }
    found
}

/// How much of two stretches of a line overlaps.
fn shared(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.1.min(b.1) - a.0.max(b.0)).max(0.0)
}

impl Lot {
    /// Checks a spec and fits it to the wall of `outline`; `yards` are the
    /// courtyards of the block, where a house that nobody measured stops.
    pub fn new(spec: LotSpec, outline: &Polygon, yards: &[Polygon]) -> Result<Self, LotError> {
        let look = spec.look;
        let sound = spec.from.is_finite()
            && spec.to.is_finite()
            && spec
                .depth
                .is_none_or(|depth| (DEPTH.0..=DEPTH.1).contains(&depth))
            && look
                .levels
                .is_none_or(|levels| (1..=MOST_LEVELS).contains(&levels))
            && look
                .eaves
                .is_none_or(|eaves| (EAVES.0..=EAVES.1).contains(&eaves))
            && look.bays.is_none_or(|bays| (1..=MOST_BAYS).contains(&bays))
            // A door is in one of the axes of the front.
            && match look.door {
                Door::Unknown | Door::Absent => true,
                Door::InBay(bay) => (1..=look.bays.unwrap_or(MOST_BAYS)).contains(&bay),
            };
        if !sound {
            return Err(LotError::Measure);
        }
        let ((one, off_one), (other, off_other)) =
            (onto_wall(outline, spec.from), onto_wall(outline, spec.to));
        if off_one > ON_THE_WALL || off_other > ON_THE_WALL {
            return Err(LotError::OffTheWall);
        }
        // The front is the shorter way round between the two ends, taken
        // counter-clockwise: so that the inside of the block is on its left.
        let around = outline.perimeter();
        let forwards = (other.along - one.along).rem_euclid(around);
        let (start, wall) = if forwards <= around - forwards {
            (one.along, forwards)
        } else {
            (other.along, around - forwards)
        };
        Self::between(outline, yards, (start, wall), spec.depth, look)
    }

    /// The house on the stretch of wall that starts `start` metres along
    /// the outline and goes on for `wall` metres, if that is one front.
    fn between(
        outline: &Polygon,
        yards: &[Polygon],
        (start, wall): (f32, f32),
        depth: Option<f32>,
        look: HouseLook,
    ) -> Result<Self, LotError> {
        let around = outline.perimeter();
        let (from, to) = (point_at(outline, start), point_at(outline, start + wall));
        let width = from.distance(to);
        if width < NARROWEST {
            return Err(LotError::TooNarrow);
        }
        if look
            .bays
            .is_some_and(|bays| f32::from(bays) * NARROWEST_BAY > width)
        {
            return Err(LotError::Crowded);
        }
        let along = (to - from) / width;
        let strays = |corner: Vec2| !look.curved && (corner - from).perp_dot(along).abs() > BEND;
        let mut walked = 0.0;
        for (a, b) in outline.edges() {
            let on_front = (walked - start).rem_euclid(around) < wall;
            if on_front && strays(a) {
                return Err(LotError::AroundACorner);
            }
            walked += a.distance(b);
        }
        // A wall that goes out and comes back between the two ends is not
        // one front either.
        if wall > width * 1.5 + 2.0 * BEND {
            return Err(LotError::AroundACorner);
        }
        let mut lot = Self {
            from,
            to,
            depth: USUAL_DEPTH,
            stated_depth: depth,
            start: start.rem_euclid(around),
            wall,
            around,
            look,
        };
        lot.depth = depth.unwrap_or_else(|| lot.usual_depth(outline, yards));
        Ok(lot)
    }

    /// How deep the house goes when nobody says: the usual depth, or as far
    /// as the other side of the block (or a courtyard) when little would be
    /// left behind.
    fn usual_depth(&self, outline: &Polygon, yards: &[Polygon]) -> f32 {
        let (inwards, middle) = (self.inwards(), self.from.midpoint(self.to));
        // From a little outside the wall, wherever it bends: what is met
        // first is the wall itself, then whatever is behind the house.
        let origin = middle - inwards * (BEND + 0.5);
        let mut met: Vec<f32> = core::iter::once(outline)
            .chain(yards)
            .flat_map(Polygon::edges)
            .filter_map(|(a, b)| ray_to_segment(origin, inwards, a, b))
            .collect();
        met.sort_by(f32::total_cmp);
        let Some(front) = met.first().copied() else {
            return USUAL_DEPTH;
        };
        let through = met
            .iter()
            .find(|distance| **distance > front + 0.5)
            .map_or(USUAL_DEPTH, |behind| behind - front);
        if through < USUAL_DEPTH + LEAST_BEHIND {
            through.clamp(DEPTH.0, DEPTH.1)
        } else {
            USUAL_DEPTH
        }
    }

    /// Where the front starts: its left end for who looks at it.
    pub fn from(&self) -> Vec2 {
        self.from
    }

    /// Where the front ends: its right end for who looks at it.
    pub fn to(&self) -> Vec2 {
        self.to
    }

    /// The unit direction along the front, from its left end to its right.
    pub fn along(&self) -> Vec2 {
        (self.to - self.from).normalize_or(Vec2::X)
    }

    /// The unit direction from the front into the house.
    pub fn inwards(&self) -> Vec2 {
        self.along().perp()
    }

    /// How wide the front is, in a straight line from end to end.
    pub fn width(&self) -> f32 {
        self.from.distance(self.to)
    }

    /// How far behind the front the house goes.
    pub fn depth(&self) -> f32 {
        self.depth
    }

    /// What the house looks like.
    pub fn look(&self) -> &HouseLook {
        &self.look
    }

    /// The ground the house may stand on, before it is cut to the shape of
    /// its block: a rectangle from a little outside the wall (the wall may
    /// bend) to the depth of the house, counter-clockwise. If its sides are
    /// those of the block it opens towards the back, for the block to cut it.
    pub fn ground(&self) -> [Vec2; 4] {
        let (out, back) = (self.inwards() * -(BEND + 0.5), self.inwards() * self.depth);
        let wider = match self.look.flanks {
            Flanks::Square => Vec2::ZERO,
            Flanks::OfTheBlock => self.along() * (self.depth * ASKEW),
        };
        [
            self.from + out,
            self.to + out,
            self.to + back + wider,
            self.from + back - wider,
        ]
    }

    /// A point just behind the middle of the front: inside the house.
    pub fn doorstep(&self, outline: &Polygon) -> Vec2 {
        let middle = if self.look.curved {
            // The middle of the chord of a round front is far from its wall.
            point_at(outline, self.start + self.wall * 0.5)
        } else {
            onto_wall(outline, self.from.midpoint(self.to)).0.point
        };
        middle + self.inwards() * 0.6
    }

    /// Whether two houses of the same block stand on the same piece of wall.
    pub fn shares_wall_with(&self, other: &Self) -> bool {
        let (mine, theirs) = (
            (self.start, self.start + self.wall),
            (other.start, other.start + other.wall),
        );
        // The outline closes on itself: a front may run across its start.
        [-self.around, 0.0, self.around]
            .iter()
            .any(|turn| shared(mine, (theirs.0 + turn, theirs.1 + turn)) > SHARED)
    }
}

/// Fits the houses written for a block to its outline, in the order they
/// are written. The first to come keeps its wall: one that would stand on
/// part of the wall of a house already fitted is refused.
///
/// A strip of wall narrower than a house, between two houses or between a
/// house and the corner of its block, is nobody else's: the ends of a front
/// are known to a couple of metres, and the house next to it takes it.
pub fn fitted(
    specs: impl IntoIterator<Item = LotSpec>,
    outline: &Polygon,
    yards: &[Polygon],
) -> Vec<Result<Lot, LotError>> {
    let mut standing: Vec<Lot> = Vec::new();
    let mut houses: Vec<Result<Lot, LotError>> = specs
        .into_iter()
        .map(|spec| {
            let lot = Lot::new(spec, outline, yards)?;
            if standing.iter().any(|other| lot.shares_wall_with(other)) {
                return Err(LotError::Overlap);
            }
            standing.push(lot);
            Ok(lot)
        })
        .collect();
    let turns = corners(outline);
    for index in 0..houses.len() {
        let Ok(lot) = houses[index] else { continue };
        let others = || {
            houses
                .iter()
                .enumerate()
                .filter(move |(other, _)| *other != index)
                .filter_map(|(_, house)| house.as_ref().ok())
        };
        // How far the nearest thing that stops a front is, each way.
        let gap = |stops: &mut dyn Iterator<Item = f32>| {
            stops
                .map(|stop| stop.rem_euclid(lot.around))
                .fold(f32::INFINITY, f32::min)
        };
        let end = lot.start + lot.wall;
        let ahead = gap(&mut turns
            .iter()
            .copied()
            .chain(others().map(|other| other.start))
            .map(|stop| stop - end));
        let behind = gap(&mut turns
            .iter()
            .copied()
            .chain(others().map(|other| other.start + other.wall))
            .map(|stop| lot.start - stop));
        let strip = |gap: f32| {
            if gap > 0.01 && gap < NARROWEST {
                gap
            } else {
                0.0
            }
        };
        let (ahead, behind) = (strip(ahead), strip(behind));
        if ahead + behind == 0.0 {
            continue;
        }
        let wider = Lot::between(
            outline,
            yards,
            (lot.start - behind, lot.wall + ahead + behind),
            // What was measured stays; what was not is found again.
            lot.stated_depth,
            lot.look,
        );
        if let Ok(wider) = wider
            && !others().any(|other| wider.shares_wall_with(other))
        {
            houses[index] = Ok(wider);
        }
    }
    houses
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block 40 m along the street (the south side, y = 0) and 30 m deep.
    fn block() -> Polygon {
        Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(40.0, 30.0),
            Vec2::new(0.0, 30.0),
        ])
        .expect("a rectangle")
    }

    fn spec(from: (f32, f32), to: (f32, f32)) -> LotSpec {
        LotSpec {
            from: Vec2::from(from),
            to: Vec2::from(to),
            depth: None,
            look: HouseLook::default(),
        }
    }

    #[test]
    fn a_house_as_wide_as_its_block_may_have_the_askew_sides_of_the_block() {
        // A strip of a block whose sides lean to the right going back.
        let strip = [(0.0, 0.0), (8.0, 0.0), (12.0, 20.0), (4.0, 20.0)];
        let block = Polygon::new(strip.map(|(x, y)| Vec2::new(x, y))).expect("a block");
        let ground = |flanks: Flanks| {
            let spec = LotSpec {
                from: Vec2::ZERO,
                to: Vec2::new(8.0, 0.0),
                depth: Some(6.0),
                look: HouseLook {
                    flanks,
                    ..HouseLook::default()
                },
            };
            let lot = Lot::new(spec, &block, &[]).expect("a house");
            Polygon::new(lot.ground()).expect("some ground")
        };
        // Just inside the right side of the block, five metres back.
        let by_the_side = Vec2::new(8.9, 5.0);
        assert!(block.contains(by_the_side));
        assert!(!ground(Flanks::Square).contains(by_the_side));
        assert!(ground(Flanks::OfTheBlock).contains(by_the_side));
        // It goes no deeper for that.
        assert!(!ground(Flanks::OfTheBlock).contains(Vec2::new(6.0, 6.5)));
    }

    #[test]
    fn a_house_is_fitted_to_the_wall_between_its_two_ends() {
        // Written a little off the wall, and from right to left.
        let lot = Lot::new(spec((18.0, -0.8), (10.0, 0.6)), &block(), &[]).expect("a house");
        assert!(lot.from().distance(Vec2::new(10.0, 0.0)) < 1e-4, "{lot:?}");
        assert!(lot.to().distance(Vec2::new(18.0, 0.0)) < 1e-4, "{lot:?}");
        assert!((lot.width() - 8.0).abs() < 1e-4);
        // The left end comes first for who stands in the street, and the
        // house is behind the wall.
        assert!(lot.along().distance(Vec2::X) < 1e-5);
        assert!(lot.inwards().distance(Vec2::Y) < 1e-5);
        assert!(block().contains(lot.doorstep(&block())));
    }

    #[test]
    fn ends_that_are_not_on_the_wall_are_refused() {
        let off = Lot::new(spec((10.0, -3.0), (18.0, 0.0)), &block(), &[]);
        assert_eq!(off, Err(LotError::OffTheWall));
        let inside = Lot::new(spec((10.0, 0.0), (18.0, 9.0)), &block(), &[]);
        assert_eq!(inside, Err(LotError::OffTheWall));
    }

    #[test]
    fn a_front_too_narrow_for_a_house_is_refused() {
        let narrow = Lot::new(spec((10.0, 0.0), (12.0, 0.0)), &block(), &[]);
        assert_eq!(narrow, Err(LotError::TooNarrow));
        assert!(Lot::new(spec((10.0, 0.0), (12.6, 0.0)), &block(), &[]).is_ok());
    }

    #[test]
    fn a_front_that_turns_a_corner_is_refused_and_a_wall_that_bends_a_little_is_not() {
        let corner = Lot::new(spec((30.0, 0.0), (40.0, 8.0)), &block(), &[]);
        assert_eq!(corner, Err(LotError::AroundACorner));
        // A street front with a knee of a metre in the middle.
        let bent = Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(20.0, -1.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(40.0, 30.0),
            Vec2::new(0.0, 30.0),
        ])
        .expect("an outline");
        let lot = Lot::new(spec((12.0, -0.6), (28.0, -0.6)), &bent, &[]).expect("one front");
        assert!((lot.width() - 16.0).abs() < 0.1, "{lot:?}");
    }

    #[test]
    fn measures_no_house_has_are_refused() {
        let mut wrong = spec((10.0, 0.0), (18.0, 0.0));
        wrong.depth = Some(1.0);
        assert_eq!(Lot::new(wrong, &block(), &[]), Err(LotError::Measure));
        wrong.depth = Some(f32::NAN);
        assert_eq!(Lot::new(wrong, &block(), &[]), Err(LotError::Measure));
        let mut wrong = spec((10.0, 0.0), (18.0, 0.0));
        wrong.look.levels = Some(0);
        assert_eq!(Lot::new(wrong, &block(), &[]), Err(LotError::Measure));
        wrong.look.levels = Some(3);
        wrong.look.eaves = Some(0.5);
        assert_eq!(Lot::new(wrong, &block(), &[]), Err(LotError::Measure));
        let nowhere = spec((f32::NAN, 0.0), (18.0, 0.0));
        assert_eq!(Lot::new(nowhere, &block(), &[]), Err(LotError::Measure));
    }

    #[test]
    fn the_windows_counted_on_a_front_have_room_on_it_and_the_door_is_in_one_of_them() {
        // Eight metres of front: six axes fit, seven do not.
        let mut counted = spec((10.0, 0.0), (18.0, 0.0));
        counted.look.bays = Some(6);
        counted.look.door = Door::InBay(6);
        let lot = Lot::new(counted, &block(), &[]).expect("a house");
        assert_eq!(
            (lot.look().bays, lot.look().door),
            (Some(6), Door::InBay(6))
        );
        counted.look.bays = Some(7);
        assert_eq!(Lot::new(counted, &block(), &[]), Err(LotError::Crowded));
        // A door in the fourth axis of three, or in none, is no door.
        counted.look.bays = Some(3);
        counted.look.door = Door::InBay(4);
        assert_eq!(Lot::new(counted, &block(), &[]), Err(LotError::Measure));
        counted.look.door = Door::InBay(0);
        assert_eq!(Lot::new(counted, &block(), &[]), Err(LotError::Measure));
        counted.look.bays = Some(0);
        counted.look.door = Door::Absent;
        assert_eq!(Lot::new(counted, &block(), &[]), Err(LotError::Measure));
        // A door alone says which axis without saying how many there are.
        let mut door = spec((10.0, 0.0), (18.0, 0.0));
        door.look.door = Door::InBay(2);
        assert!(Lot::new(door, &block(), &[]).is_ok());
    }

    #[test]
    fn what_somebody_saw_of_a_front_wins_over_what_was_decided_without_looking() {
        for decided in [false, true] {
            assert_eq!(Feature::Unknown.or(decided), decided);
            assert!(Feature::Present.or(decided));
            assert!(!Feature::Absent.or(decided));
        }
    }

    #[test]
    fn a_house_nobody_measured_is_as_deep_as_houses_are() {
        let lot = Lot::new(spec((10.0, 0.0), (18.0, 0.0)), &block(), &[]).expect("a house");
        assert!((lot.depth() - USUAL_DEPTH).abs() < 1e-5);
        // A depth somebody measured is kept.
        let mut measured = spec((10.0, 0.0), (18.0, 0.0));
        measured.depth = Some(7.5);
        let lot = Lot::new(measured, &block(), &[]).expect("a house");
        assert!((lot.depth() - 7.5).abs() < 1e-5);
        let ground = lot.ground();
        assert!(
            ground[0].distance(Vec2::new(10.0, -2.5)) < 1e-4,
            "{ground:?}"
        );
        assert!(
            ground[2].distance(Vec2::new(18.0, 7.5)) < 1e-4,
            "{ground:?}"
        );
    }

    #[test]
    fn a_house_takes_the_whole_block_or_stops_at_a_yard_when_little_is_left_behind() {
        // A block 14 m deep: two metres behind a house are nobody's.
        let thin = Polygon::new([
            Vec2::new(0.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(40.0, 14.0),
            Vec2::new(0.0, 14.0),
        ])
        .expect("a rectangle");
        let lot = Lot::new(spec((10.0, 0.0), (18.0, 0.0)), &thin, &[]).expect("a house");
        assert!((lot.depth() - 14.0).abs() < 1e-3, "{}", lot.depth());
        // A courtyard nine metres behind the front.
        let yard = Polygon::new([
            Vec2::new(8.0, 9.0),
            Vec2::new(20.0, 9.0),
            Vec2::new(20.0, 20.0),
            Vec2::new(8.0, 20.0),
        ])
        .expect("a rectangle");
        let lot = Lot::new(spec((10.0, 0.0), (18.0, 0.0)), &block(), &[yard]).expect("a house");
        assert!((lot.depth() - 9.0).abs() < 1e-3, "{}", lot.depth());
    }

    #[test]
    fn two_houses_never_share_a_piece_of_wall() {
        let houses = fitted(
            [
                spec((10.0, 0.0), (18.0, 0.0)),
                // Next door: the same party wall.
                spec((18.0, 0.0), (25.0, 0.0)),
                // Over both of them.
                spec((16.0, 0.0), (22.0, 0.0)),
                // On another street of the same block.
                spec((40.0, 10.0), (40.0, 20.0)),
            ],
            &block(),
            &[],
        );
        assert!(houses[0].is_ok() && houses[1].is_ok() && houses[3].is_ok());
        assert_eq!(houses[2], Err(LotError::Overlap));
    }

    #[test]
    fn a_strip_of_wall_too_narrow_for_a_house_goes_to_the_house_next_to_it() {
        let houses = fitted(
            [
                // Two metres short of the next house, and of the corner
                // of the block on the other side.
                spec((2.0, 0.0), (10.0, 0.0)),
                spec((12.0, 0.0), (20.0, 0.0)),
                // Three metres further on: room for a narrow house.
                spec((23.0, 0.0), (30.0, 0.0)),
            ],
            &block(),
            &[],
        );
        let ends = |index: usize| {
            let lot = houses[index].expect("a house");
            (lot.from().x, lot.to().x)
        };
        let close = |(from, to): (f32, f32), wanted: (f32, f32)| {
            (from - wanted.0).abs() < 1e-3 && (to - wanted.1).abs() < 1e-3
        };
        assert!(close(ends(0), (0.0, 12.0)), "{:?}", ends(0));
        assert!(close(ends(1), (12.0, 20.0)), "{:?}", ends(1));
        assert!(close(ends(2), (23.0, 30.0)), "{:?}", ends(2));
        assert!(houses[0].is_ok_and(|lot| lot.from().y.abs() < 1e-4));
    }

    #[test]
    fn a_front_across_the_first_corner_of_the_outline_overlaps_like_any_other() {
        // The outline starts in the middle of the street front.
        let outline = Polygon::new([
            Vec2::new(20.0, 0.0),
            Vec2::new(40.0, 0.0),
            Vec2::new(40.0, 30.0),
            Vec2::new(0.0, 30.0),
            Vec2::new(0.0, 0.0),
        ])
        .expect("an outline");
        let houses = fitted(
            [
                spec((16.0, 0.0), (24.0, 0.0)),
                spec((22.0, 0.0), (30.0, 0.0)),
                spec((8.0, 0.0), (16.0, 0.0)),
            ],
            &outline,
            &[],
        );
        let first = houses[0].expect("across the start");
        assert!((first.width() - 8.0).abs() < 1e-4);
        assert!(first.along().distance(Vec2::X) < 1e-5);
        assert_eq!(houses[1], Err(LotError::Overlap));
        assert!(houses[2].is_ok());
    }
}
