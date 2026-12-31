//! Quays: ground lower than the town beside it, that no lattice can show.
//!
//! The ground of a city is a lattice of cells ten metres wide
//! ([`Terrain`]): a strip of stone five metres wide at the foot of a wall,
//! half a metre above the sea while the street behind it is at four, is lost
//! in it. Here such a strip is told as it was measured: a few lines along
//! the water, the first over the water and the last at the foot of the wall,
//! each with its places and their heights, station by station; what lies
//! between two lines is laid in something. Where there is no wall but a
//! slope, one more line says where the slope meets the town (its *brink*).
//!
//! Between two stations everything is planes: triangles with a height at
//! each corner ([`Facet`]). They take the place of the lattice wherever they
//! are, for whoever asks how high the ground is, and what is drawn is what
//! carries. Where the ground beside a quay is higher or lower there is a
//! [`Fall`]: a wall, drawn and stopping whoever stands at its foot; from
//! above, one falls.
//!
//! A footbridge that floats is a quay too, one that lies on the water
//! ([`QuaySpec::afloat`]): no wall around it, the bridge has its own sides.

use glam::Vec2;

use crate::barrier::{GROWTH, Masonry};
use crate::city::{Colour, ElementError, ElementId, Paving};
use crate::shape::{Aabb, Polygon};
use crate::terrain::Terrain;

#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
#[cfg(test)]
mod tests;

/// The most stations a quay has, and the most lines.
pub const MOST: (usize, usize) = (400, 6);
/// The narrowest a strip is at a station, in metres.
pub const NARROWEST: f32 = 0.1;
/// Nearer to the foot of the slope than this, in metres, its brink is the
/// foot itself: at that station there is a wall.
pub const NO_SLOPE: f32 = 0.3;
/// The steepest a facet may be, metres up for each metre along: steeper is
/// a wall, and is to be told as one.
pub const STEEPEST: f32 = 2.0;
/// A fall lower than this is no fall: two surfaces that meet, in metres.
pub const LEVEL: f32 = 0.01;
/// A fall is told in pieces no longer than this, in metres.
const PIECE: f32 = 3.0;
/// How far outside its rim the ground beside a quay is looked at.
const BESIDE: f32 = 0.03;
/// A place this near to a side of a facet, in metres, is still on it.
const ON_THE_SIDE: f32 = 1e-3;
/// A facet smaller than this, in m², is three corners in a line.
const SPLINTER: f32 = 1e-4;

/// What a strip of a quay is laid in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Laid {
    /// A paving, and its colour if somebody saw it.
    Paved(Paving, Option<Colour>),
    /// Earth with grass on it.
    Grass,
}

/// One of the lines along a quay: a place for every station, each with its
/// height above the sea.
#[derive(Debug, Clone, PartialEq)]
pub struct QuayLine {
    /// The places, in order along the quay.
    pub places: Vec<Vec2>,
    /// The height of each.
    pub heights: Vec<f32>,
}

/// What was measured of a quay, before it is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct QuaySpec {
    /// Its name.
    pub id: ElementId,
    /// The lines along it, from the water inland.
    pub lines: Vec<QuayLine>,
    /// Where the slope behind it meets the town, station by station: the
    /// foot again where there is a wall. Nothing: a wall all along.
    pub brink: Option<Vec<Vec2>>,
    /// What each strip between two lines is laid in, then the slope.
    pub strips: Vec<Laid>,
    /// What the wall behind it is made of.
    pub wall: (Masonry, Option<Colour>),
    /// What the walls across its two ends are made of, if not the same.
    pub ends: Option<(Masonry, Option<Colour>)>,
    /// How many tufts grow on ten metres of its walls.
    pub growth: f32,
    /// Whether it floats: a landing stage, a footbridge on the water.
    pub afloat: bool,
}

/// A piece of a quay: a triangle in one plane.
#[derive(Debug, Clone, PartialEq)]
pub struct Facet {
    corners: [(Vec2, f32); 3],
    laid: Laid,
    bounds: Aabb,
    /// How much it rises for each metre east and north.
    rise: Vec2,
}

impl Facet {
    /// A facet with its corners counter-clockwise; nothing if they are in a
    /// line or turn the other way.
    fn new(corners: [(Vec2, f32); 3], laid: Laid) -> Option<Self> {
        let [a, b, c] = corners;
        let (along, aside) = (b.0 - a.0, c.0 - a.0);
        let turn = along.perp_dot(aside);
        if turn * 0.5 <= SPLINTER {
            return None;
        }
        let (up, over) = (b.1 - a.1, c.1 - a.1);
        let rise = Vec2::new(up * aside.y - over * along.y, over * along.x - up * aside.x) / turn;
        Some(Self {
            corners,
            laid,
            bounds: Aabb::around(corners.map(|(place, _)| place))?.grown(ON_THE_SIDE),
            rise,
        })
    }

    /// Its corners on the plan, counter-clockwise, each with its height
    /// above the sea.
    pub fn corners(&self) -> [(Vec2, f32); 3] {
        self.corners
    }

    /// What it is laid in.
    pub fn laid(&self) -> Laid {
        self.laid
    }

    /// The height of its plane at a point of the plan.
    pub fn height_at(&self, at: Vec2) -> f32 {
        let (place, height) = self.corners[0];
        height + self.rise.dot(at - place)
    }

    /// Whether a point of the plan is on it (or on one of its sides).
    pub fn holds(&self, at: Vec2) -> bool {
        self.bounds.contains(at)
            && (0..3).all(|side| {
                let (from, to) = (self.corners[side].0, self.corners[(side + 1) % 3].0);
                (to - from).perp_dot(at - from) >= -ON_THE_SIDE * from.distance(to)
            })
    }
}

/// A side of a quay: from a place to a place, each with its height, the quay
/// on the left.
pub type Side = ((Vec2, f32), (Vec2, f32));

/// A quay: facets that fit one another, and its sides.
#[derive(Debug, Clone, PartialEq)]
pub struct Quay {
    id: ElementId,
    facets: Vec<Facet>,
    outline: Polygon,
    /// Each side, and whether it is across one of the two ends.
    rim: Vec<(Side, bool)>,
    wall: (Masonry, Option<Colour>),
    ends: (Masonry, Option<Colour>),
    growth: f32,
    afloat: bool,
    along: Vec2,
}

/// The stations of a quay, each a row of places from the water inland.
type Rows = Vec<Vec<(Vec2, f32)>>;

impl Quay {
    /// Checks the lines against one another and lays the facets between
    /// them; the slope behind goes up to the lattice of `terrain`.
    pub fn new(spec: &QuaySpec, terrain: &Terrain) -> Result<Self, ElementError> {
        let problem = |problem| ElementError::Quay {
            id: spec.id,
            problem,
        };
        let mut rows = rows_of(spec, terrain).map_err(problem)?;
        // The town on the left of who walks along it.
        let turned: f32 = rows
            .windows(2)
            .map(|pair| {
                let (from, to) = (pair[0][0].0, pair[1][0].0);
                let inland = pair[0].last().map_or(from, |(place, _)| *place);
                (to - from).perp_dot(inland - from)
            })
            .sum();
        if turned < 0.0 {
            rows.reverse();
        }
        if spec.brink.is_some() {
            rows = bent_with(terrain, &rows);
        }
        let mut facets = Vec::new();
        for pair in rows.windows(2) {
            for (strip, laid) in spec.strips.iter().enumerate() {
                let [a, b] = [pair[0][strip], pair[1][strip]];
                let [d, c] = [pair[0][strip + 1], pair[1][strip + 1]];
                for corners in [[a, b, c], [a, c, d]] {
                    let [p, q, r] = corners.map(|(place, _)| place);
                    if (q - p).perp_dot(r - p) * 0.5 < -SPLINTER {
                        return Err(problem("its lines cross one another"));
                    }
                    facets.extend(Facet::new(corners, *laid));
                }
            }
        }
        if facets
            .iter()
            .any(|facet| facet.rise.length() > STEEPEST || !facet.rise.is_finite())
        {
            return Err(problem("a strip of it is as steep as a wall"));
        }
        let rim = rim_of(&rows);
        let front = rows.iter().filter_map(|row| row.first().copied());
        let ring = front.chain(rim.iter().skip(1).map(|((from, _), _)| *from));
        let outline =
            Polygon::new(ring.map(|(place, _)| place)).map_err(|error| ElementError::Shape {
                what: "quay",
                id: spec.id,
                error,
            })?;
        let ends = rows.first().zip(rows.last());
        let along = ends.map_or(Vec2::X, |(first, last)| {
            (last[0].0 - first[0].0).normalize_or(Vec2::X)
        });
        Ok(Self {
            id: spec.id,
            facets,
            outline,
            rim,
            wall: spec.wall,
            ends: spec.ends.unwrap_or(spec.wall),
            growth: spec.growth,
            afloat: spec.afloat,
            along,
        })
    }

    /// Its name.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// Its pieces.
    pub fn facets(&self) -> &[Facet] {
        &self.facets
    }

    /// Its outline, a stretch of the water taken in.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// What the wall behind it is made of.
    pub fn wall(&self) -> (Masonry, Option<Colour>) {
        self.wall
    }

    /// Whether it lies on the water.
    pub fn is_afloat(&self) -> bool {
        self.afloat
    }

    /// Unit direction it runs along, from its first station to its last.
    pub fn along(&self) -> Vec2 {
        self.along
    }

    /// The height of the quay at a point of the plan, if it is there.
    pub fn height_at(&self, at: Vec2) -> Option<f32> {
        let bounds = self.outline.bounds();
        if !bounds.grown(ON_THE_SIDE).contains(at) {
            return None;
        }
        let under = self.facets.iter().find(|facet| facet.holds(at));
        under.map(|facet| facet.height_at(at))
    }

    /// The walls around it, where the ground beside it is higher or lower.
    /// `wet` gives the parts of a stretch, as shares of it, that are over
    /// water: there the bank is the wall.
    pub fn falls(
        &self,
        terrain: &Terrain,
        wet: &dyn Fn(Vec2, Vec2) -> Vec<(f32, f32)>,
    ) -> Vec<Fall> {
        let mut falls = Vec::new();
        if self.afloat {
            return falls;
        }
        for &(((a, low_a), (b, low_b)), end) in &self.rim {
            let wall = if end { self.ends } else { self.wall };
            let mut dry = Vec::new();
            let mut from = 0.0;
            for (start, end) in wet(a, b) {
                dry.push((from, start));
                from = end;
            }
            dry.push((from, 1.0));
            for (start, end) in dry {
                let at = |share: f32| (a.lerp(b, share), low_a + (low_b - low_a) * share);
                if (end - start) * a.distance(b) > NARROWEST * 0.5 {
                    self.fall_along((at(start), at(end)), wall, terrain, &mut falls);
                }
            }
        }
        falls
    }

    /// The walls along one dry stretch of the rim.
    fn fall_along(
        &self,
        (from, to): Side,
        wall: (Masonry, Option<Colour>),
        terrain: &Terrain,
        falls: &mut Vec<Fall>,
    ) {
        let Some(along) = (to.0 - from.0).try_normalize() else {
            return;
        };
        let (length, outwards) = (from.0.distance(to.0), Vec2::new(along.y, -along.x));
        for stretch in terrain.along(from.0, to.0).windows(2) {
            let pieces = (stretch[0].distance(stretch[1]) / PIECE).ceil().max(1.0);
            let mut piece = 0.0;
            while piece < pieces {
                let ends = [piece / pieces, (piece + 1.0) / pieces]
                    .map(|share| stretch[0].lerp(stretch[1], share));
                piece += 1.0;
                let own = ends.map(|end| {
                    let share = end.distance(from.0) / length;
                    from.1 + (to.1 - from.1) * share
                });
                let middle = ends[0].midpoint(ends[1]);
                let other = |end: Vec2| {
                    let look = end.lerp(middle, 0.02) + outwards * BESIDE;
                    let beside = terrain
                        .quays()
                        .iter()
                        .filter(|quay| *quay != self)
                        .find_map(|quay| quay.height_at(look));
                    beside.map_or((terrain.lattice_at(end), false), |height| (height, true))
                };
                let beside = ends.map(other);
                let over = [0, 1].map(|end| beside[end].0 - own[end]);
                let fall = |from: usize, to: usize, low: [f32; 2], high: [f32; 2]| Fall {
                    from: ends[from],
                    to: ends[to],
                    low: (low[from], low[to]),
                    high: (high[from], high[to]),
                    wall,
                    growth: self.growth,
                };
                if over[0].max(over[1]) > LEVEL {
                    // The quay, the lower side, on the right.
                    let high = [0, 1].map(|end| beside[end].0.max(own[end]));
                    falls.push(fall(1, 0, own, high));
                }
                // Lower ground that is another quay tells its own walls.
                if over[0].min(over[1]) < -LEVEL && !beside.iter().any(|(_, quay)| *quay) {
                    let low = [0, 1].map(|end| beside[end].0.min(own[end]));
                    falls.push(fall(0, 1, low, own));
                }
            }
        }
    }
}

/// A wall where the ground falls: from a place to a place with the lower
/// side on the right, from the lower ground to the higher at each end, in
/// metres above the sea.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fall {
    /// One end.
    pub from: Vec2,
    /// The other.
    pub to: Vec2,
    /// The ground at its foot, at the two ends.
    pub low: (f32, f32),
    /// The ground at its top.
    pub high: (f32, f32),
    /// What it is made of.
    pub wall: (Masonry, Option<Colour>),
    /// How many tufts grow on ten metres of it.
    pub growth: f32,
}

/// The stations of a quay, row by row; the brink takes the height of the
/// town, or is the foot where there is a wall.
fn rows_of(spec: &QuaySpec, terrain: &Terrain) -> Result<Rows, &'static str> {
    let stations = spec.lines.first().map_or(0, |line| line.places.len());
    if stations < 2 || stations > MOST.0 || spec.lines.len() < 2 || spec.lines.len() > MOST.1 {
        return Err("at least two lines, each through at least two stations");
    }
    let whole = |line: &QuayLine| {
        line.places.len() == stations
            && line.heights.len() == stations
            && line.places.iter().all(|place| place.is_finite())
            && line.heights.iter().all(|height| height.abs() < 1000.0)
    };
    let brink = spec.brink.as_ref();
    if !spec.lines.iter().all(whole)
        || brink.is_some_and(|brink| {
            brink.len() != stations || brink.iter().any(|place| !place.is_finite())
        })
    {
        return Err("each of its lines has a place and a height at every station");
    }
    if spec.strips.len() + 1 != spec.lines.len() + usize::from(brink.is_some()) {
        return Err("each strip is laid in something");
    }
    if !(GROWTH.0..=GROWTH.1).contains(&spec.growth) {
        return Err("more grows on its walls than on any wall");
    }
    let mut rows = Rows::with_capacity(stations);
    for station in 0..stations {
        let mut row: Vec<(Vec2, f32)> = spec
            .lines
            .iter()
            .map(|line| (line.places[station], line.heights[station]))
            .collect();
        if row
            .windows(2)
            .any(|pair| pair[0].0.distance(pair[1].0) < NARROWEST)
        {
            return Err("a strip of it has no width");
        }
        if let (Some(brink), Some(foot)) = (brink, row.last().copied()) {
            let top = brink[station];
            row.push(if top.distance(foot.0) < NO_SLOPE {
                foot
            } else {
                (top, terrain.lattice_at(top))
            });
        }
        rows.push(row);
    }
    Ok(rows)
}

/// Whether a station has a slope behind the quay, and not a wall.
fn slopes(row: &[(Vec2, f32)]) -> bool {
    row.windows(2)
        .last()
        .is_some_and(|pair| pair[0].0 != pair[1].0)
}

/// One more station wherever the brink of a slope crosses a line of the
/// lattice: between two of them the town is straight, and the slope meets it
/// without a crack.
fn bent_with(terrain: &Terrain, rows: &Rows) -> Rows {
    let mut bent = Rows::with_capacity(rows.len());
    for pair in rows.windows(2) {
        let (here, next) = (&pair[0], &pair[1]);
        bent.push(here.clone());
        let ends = here.last().zip(next.last());
        let Some((from, to)) = ends.filter(|_| slopes(here) && slopes(next)) else {
            continue;
        };
        let length = from.0.distance(to.0).max(f32::EPSILON);
        let crossed = terrain.along(from.0, to.0);
        for place in crossed.iter().skip(1).take(crossed.len().saturating_sub(2)) {
            let share = place.distance(from.0) / length;
            let mut row: Vec<(Vec2, f32)> = here
                .iter()
                .zip(next)
                .map(|(a, b)| (a.0.lerp(b.0, share), a.1 + (b.1 - a.1) * share))
                .collect();
            if let Some(brink) = row.last_mut() {
                *brink = (*place, terrain.lattice_at(*place));
            }
            bent.push(row);
        }
    }
    bent.extend(rows.last().cloned());
    bent
}

/// The sides of a quay but the one over the water: across its last station,
/// back along the town, across its first. With each, whether it is across an
/// end.
fn rim_of(rows: &Rows) -> Vec<(Side, bool)> {
    let last = rows.last().into_iter().flatten().copied();
    let town = rows.iter().rev().filter_map(|row| row.last().copied());
    let first = rows.first().into_iter().flat_map(|row| row.iter().rev());
    // Every place with what leads to it: an end, or the town.
    let mut places: Vec<((Vec2, f32), bool)> = last.map(|place| (place, true)).collect();
    places.extend(town.skip(1).map(|place| (place, false)));
    places.extend(first.skip(1).map(|place| (*place, true)));
    places.dedup_by(|next, last| next.0.0 == last.0.0);
    places
        .windows(2)
        .map(|pair| ((pair[0].0, pair[1].0), pair[1].1))
        .collect()
}
