//! The ground measured from the air: how high it is.
//!
//! `scripts/istantanea_regione.py` writes the terrain model of the Region
//! (see `docs/DATI.md`): heights of the bare ground above the sea, on a grid
//! of cells of two metres that runs along meridians and parallels, first
//! cell at the north-west corner. Here it becomes the terrain of the city: a
//! lattice on the plan, coarser and calmer than the survey (see [`lattice`]
//! and `docs/adr/0008`).

use glam::Vec2;
use rimini_domain::geo::{LatLon, Projection};
use rimini_domain::shape::{Aabb, Polygon, Polyline, closest_on_segment};
use rimini_domain::terrain::Terrain;
use serde::Deserialize;

use crate::ImportError;
use crate::raw::opened;

/// A grid larger than this is not the file the script writes.
const MOST_CELLS: usize = 64_000_000;
/// Stands for "nothing measured here" among the centimetres.
const NOTHING: i32 = i32::MIN;

#[derive(Debug, Deserialize)]
struct File {
    #[serde(rename = "ovest")]
    west: f64,
    #[serde(rename = "nord")]
    north: f64,
    #[serde(rename = "est")]
    east: f64,
    #[serde(rename = "sud")]
    south: f64,
    #[serde(rename = "colonne")]
    columns: usize,
    #[serde(rename = "righe")]
    rows: usize,
    /// Centimetres above the sea, row after row; `null` where nothing was measured.
    #[serde(rename = "quote_cm")]
    centimetres: Vec<Option<i32>>,
}

/// The height of the bare ground over an area, one per cell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Survey {
    west: f64,
    north: f64,
    /// Cells per degree, going east and going south.
    per_degree: (f64, f64),
    columns: usize,
    rows: usize,
    centimetres: Vec<i32>,
}

impl Survey {
    /// Reads the file the script writes, gzipped or not.
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, ImportError> {
        let wrong = |what: &str| ImportError::Measures(format!("terrain: {what}"));
        let text = opened(bytes)?;
        let file: File =
            serde_json::from_slice(&text).map_err(|problem| wrong(&problem.to_string()))?;
        let cells = file
            .columns
            .checked_mul(file.rows)
            .filter(|cells| (1..=MOST_CELLS).contains(cells))
            .ok_or_else(|| wrong("a grid of no cells, or of too many"))?;
        if file.centimetres.len() != cells {
            return Err(wrong("as many heights as cells are expected"));
        }
        let corners = [file.west, file.north, file.east, file.south];
        if corners.iter().any(|value| !value.is_finite())
            || file.east <= file.west
            || file.north <= file.south
        {
            return Err(wrong("the corners of the grid are not an area"));
        }
        Ok(Self {
            west: file.west,
            north: file.north,
            per_degree: (
                file.columns as f64 / (file.east - file.west),
                file.rows as f64 / (file.north - file.south),
            ),
            columns: file.columns,
            rows: file.rows,
            centimetres: file
                .centimetres
                .into_iter()
                // No ground of this planet is a hundred kilometres from the sea's level.
                .map(|value| value.filter(|cm| cm.abs() < 10_000_000).unwrap_or(NOTHING))
                .collect(),
        })
    }

    /// The height of the ground at a place, in metres above the sea: nothing
    /// outside the grid, or where the survey has a hole.
    pub(crate) fn at(&self, place: LatLon) -> Option<f32> {
        let across = ((place.lon() - self.west) * self.per_degree.0).floor();
        let down = ((self.north - place.lat()) * self.per_degree.1).floor();
        if !(across >= 0.0 && down >= 0.0) {
            return None;
        }
        let (across, down) = (across as usize, down as usize);
        if across >= self.columns || down >= self.rows {
            return None;
        }
        let centimetres = *self.centimetres.get(down * self.columns + across)?;
        (centimetres != NOTHING).then_some(centimetres as f32 * 0.01)
    }
}

/// Side of the cells of the lattice, in metres: five cells of the survey.
/// Everything laid on the ground is cut along the lattice: finer, and the
/// streets of a whole town would be millions of triangles more; and a town
/// on a plain has no slope shorter than this.
pub(crate) const STEP: f32 = 10.0;
/// How far beyond the map the lattice reaches, in metres: the city keeps
/// some empty ground around its outermost elements.
const BEYOND: f32 = 48.0;
/// Around each corner of the lattice the survey is read here (metres east
/// and north of it): five by five, the cells nearest to the corner.
const AROUND: [f32; 5] = [-4.0, -2.0, 0.0, 2.0, 4.0];
/// How many times the lattice is smoothed.
const SMOOTHINGS: usize = 1;

/// The middle one of some heights.
fn middle(heights: &mut [f32]) -> Option<f32> {
    heights.sort_by(f32::total_cmp);
    heights.get(heights.len() / 2).copied()
}

/// The eight corners around one of a lattice, and the corner itself.
fn around(index: usize, columns: usize, rows: usize) -> impl Iterator<Item = usize> {
    let (column, row) = (index % columns, index / columns);
    (row.saturating_sub(1)..(row + 2).min(rows)).flat_map(move |row| {
        (column.saturating_sub(1)..(column + 2).min(columns))
            .map(move |column| row * columns + column)
    })
}

/// The roadway of a bridge that does not go level from bank to bank: its
/// heights above the sea at equal distances from one end to the other.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Roadway {
    from: Vec2,
    to: Vec2,
    heights: Vec<f32>,
    /// How far beyond its two ends the ground is still as high as they are.
    ashore: f32,
    /// Half its width, in metres.
    half: f32,
}

impl Roadway {
    /// How far from the middle of the roadway the ground takes its height:
    /// every cell of the lattice the roadway crosses has all its corners
    /// within this.
    const REACH: f32 = STEP * 1.6;
    /// How long the slope is from the head of a bridge to the street, in
    /// metres; how far beside the bridge it is as high as in the middle,
    /// and in how many metres more it becomes the ground there is.
    const APPROACH: f32 = 20.0;
    const BESIDE: f32 = 4.0;
    const FADES: f32 = 10.0;
    /// How far beside a bridge its survey is still made up, in metres.
    const HIDDEN: f32 = 2.0;

    /// A roadway between two ends a way apart, with heights that are
    /// heights of this town; nothing otherwise.
    pub(crate) fn new(from: Vec2, to: Vec2, heights: Vec<f32>) -> Option<Self> {
        let real = |height: &f32| height.is_finite() && (-50.0..=1000.0).contains(height);
        (from.distance(to) > 1.0 && !heights.is_empty() && heights.iter().all(real)).then_some(
            Self {
                from,
                to,
                heights,
                ashore: 0.0,
                half: 0.0,
            },
        )
    }

    /// The same roadway, with its two heads going on level for some metres:
    /// the street comes to the bridge as high as its ends are.
    #[must_use]
    pub(crate) fn ashore(self, metres: f32) -> Self {
        Self {
            ashore: metres,
            ..self
        }
    }

    /// The same roadway, as wide as it is, in metres.
    #[must_use]
    pub(crate) fn wide(self, metres: f32) -> Self {
        Self {
            half: metres * 0.5,
            ..self
        }
    }

    /// Whether a place is under the bridge: there an aeroplane saw no
    /// ground, and the survey goes from the bank to the water as it can.
    fn covers(&self, at: Vec2) -> bool {
        let span = self.to - self.from;
        let along = (at - self.from).dot(span) / span.length_squared();
        let aside = span.normalize_or_zero().perp_dot(at - self.from).abs();
        (0.0..=1.0).contains(&along) && aside < self.half + Self::HIDDEN
    }

    /// How high the street is before the bridge at a place, if the place is
    /// before one of its heads, and how much that counts there: the street
    /// goes from the height of the head to that of the `town` farther on in
    /// one gentle slope, with everything that lies beside it: the pavement,
    /// the cycle path, the island in the middle.
    fn approach(&self, at: Vec2, town: &dyn Fn(Vec2) -> Option<f32>) -> Option<(f32, f32)> {
        let ahead = (self.to - self.from).normalize_or_zero();
        let heads = [
            (self.from, -ahead, self.heights.first()),
            (self.to, ahead, self.heights.last()),
        ];
        heads.into_iter().find_map(|(end, out, height)| {
            let head = end + out * self.ashore;
            let gone = (at - head).dot(out) / Self::APPROACH;
            let aside = out.perp_dot(at - head).abs() - self.half - Self::BESIDE;
            let counts = 1.0 - (aside / Self::FADES).clamp(0.0, 1.0);
            if !(0.0..1.0).contains(&gone) || counts <= 0.0 {
                return None;
            }
            let (high, low) = (height?, town(head + out * Self::APPROACH)?);
            let part = gone * gone * (3.0 - 2.0 * gone);
            Some((high + (low - high) * part, counts))
        })
    }

    /// The height of the roadway beside a place: where the place is
    /// between the two ends, and no farther from the roadway than
    /// [`Self::REACH`].
    fn height_near(&self, at: Vec2) -> Option<f32> {
        let span = self.to - self.from;
        let along = (at - self.from).dot(span) / span.length_squared();
        let beyond = self.ashore / span.length();
        let near = (-beyond..=1.0 + beyond).contains(&along);
        let along = along.clamp(0.0, 1.0);
        if !near || at.distance(self.from + span * along) > Self::REACH {
            return None;
        }
        let place = along * (self.heights.len() - 1) as f32;
        let before = (place.floor() as usize).min(self.heights.len() - 1);
        let after = (before + 1).min(self.heights.len() - 1);
        let (low, high) = (self.heights.get(before)?, self.heights.get(after)?);
        Some(low + (high - low) * (place - before as f32))
    }
}

/// What was built on the ground and changes what the survey says of it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Built<'a> {
    /// The roadways of the old bridges somebody measured.
    pub(crate) roadways: &'a [Roadway],
    /// The platforms of the railway: from the air they are ground, but the
    /// model builds them on it.
    pub(crate) platforms: &'a [&'a Polygon],
    /// The tracks: they lie lower than the platforms and the station beside
    /// them, in a trench too narrow for a calm lattice to keep.
    pub(crate) tracks: &'a [&'a Polyline],
    /// The shores nobody built a wall on: the ground comes down to the water
    /// as it was surveyed.
    pub(crate) shores: &'a [Polygon],
    /// The quays, with the slopes behind them: ground of its own, that says
    /// nothing of how high the town beside it is.
    pub(crate) quays: &'a [Polygon],
}

impl Built<'_> {
    /// How far from a platform a cell of the survey may still be part of it.
    const BESIDE: f32 = 1.4;
    /// How far from a track the ground takes its level, in metres: a corner
    /// of the lattice nearer than this shapes the ground under it.
    const LEVEL_WITH_IT: f32 = 6.5;
    /// How far aside of its line on the map a track may be, in metres.
    const ASIDE: f32 = 1.2;
    /// A track much higher or lower than the ground beside it is on a bank
    /// or on a bridge: the ground stays what it was.
    const NOT_A_BANK: f32 = 1.0;

    /// Whether what the survey saw at a place is a platform, or its edge.
    fn is_raised(&self, at: Vec2) -> bool {
        self.platforms.iter().any(|platform| {
            platform.bounds().grown(Self::BESIDE).contains(at)
                && (platform.contains(at) || platform.distance_to_edge(at) < Self::BESIDE)
        })
    }
}

impl Built<'_> {
    /// How far from a quay the ground is read again, in metres.
    const BY_A_QUAY: f32 = 12.0;
    /// So near to the wall of a quay the survey is half wall, half ground.
    const BY_THE_WALL: f32 = 1.5;
    /// How far around a corner the town is looked for, at most, and how
    /// many cells of it are enough.
    const TOWN: (f32, usize) = (16.0, 8);
    /// A cell so much higher or lower than one beside it is on the slope of
    /// a bank, or half a wall: it does not say how high the town is.
    const ON_A_BANK: f32 = 0.7;

    /// How high the town is at a corner of the lattice near a quay: the
    /// middle one of what the survey saw around it that is neither quay nor
    /// water, as near as it is found. With the quay told apart, the street
    /// on the bank keeps its own height up to the very wall.
    fn town_by_a_quay(
        &self,
        at: Vec2,
        wet: &dyn Fn(Vec2) -> bool,
        seen: &dyn Fn(Vec2) -> Option<f32>,
    ) -> Option<f32> {
        let near = |quay: &&Polygon| quay.bounds().grown(Self::BY_A_QUAY).contains(at);
        if !self.quays.iter().any(|quay| near(&quay)) {
            return None;
        }
        let far = |place: Vec2| {
            let away = |quay: &Polygon| {
                if quay.contains(place) {
                    0.0
                } else {
                    quay.distance_to_edge(place)
                }
            };
            self.quays.iter().map(away).fold(f32::INFINITY, f32::min)
        };
        if far(at) > Self::BY_A_QUAY {
            return None;
        }
        let dry = |place: Vec2| !wet(place) && far(place) > Self::BY_THE_WALL;
        self.level_around(at, &dry, seen)
    }

    /// The heights of the corners before the heads of the bridges and on
    /// their roadways, where somebody measured them: `node` is where a corner
    /// is.
    fn bridge(
        &self,
        heights: &mut [f32],
        node: &dyn Fn(usize) -> Vec2,
        wet: &dyn Fn(Vec2) -> bool,
        seen: &dyn Fn(Vec2) -> Option<f32>,
    ) {
        let dry = |at: Vec2| !wet(at) && !self.quays.iter().any(|quay| quay.contains(at));
        let town = |at: Vec2| self.level_around(at, &dry, seen);
        for (index, height) in heights.iter_mut().enumerate() {
            let at = node(index);
            let mut bridges = self.roadways.iter();
            if let Some((slope, counts)) = bridges.find_map(|bridge| bridge.approach(at, &town)) {
                *height += (slope - *height) * counts;
            }
            let mut bridges = self.roadways.iter();
            if let Some(roadway) = bridges.find_map(|bridge| bridge.height_near(at)) {
                *height = roadway;
            }
        }
    }

    /// The middle one of what the survey saw around a place on `dry` ground,
    /// as near as there is enough of it: not under a bridge, and not on the
    /// slope of a bank.
    fn level_around(
        &self,
        at: Vec2,
        dry: &dyn Fn(Vec2) -> bool,
        seen: &dyn Fn(Vec2) -> Option<f32>,
    ) -> Option<f32> {
        let level = |place: Vec2| {
            let here = seen(place)?;
            let beside = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y];
            let steep = beside
                .iter()
                .filter_map(|step| seen(place + *step * 2.0))
                .any(|there| (there - here).abs() > Self::ON_A_BANK);
            (!steep).then_some(here)
        };
        let hidden = |place: Vec2| self.roadways.iter().any(|bridge| bridge.covers(place));
        let mut reach = 4.0;
        while reach <= Self::TOWN.0 {
            let cells = (reach * 0.5) as i16;
            let around = (-cells..=cells)
                .flat_map(|north| (-cells..=cells).map(move |east| (east, north)))
                .map(|(east, north)| Vec2::new(f32::from(east), f32::from(north)) * 2.0)
                .filter(|offset| offset.length() <= reach)
                .map(|offset| at + offset)
                .filter(|place| dry(*place) && !hidden(*place));
            let mut read: Vec<f32> = around.filter_map(level).collect();
            if read.len() >= Self::TOWN.1 {
                return middle(&mut read);
            }
            reach += 4.0;
        }
        None
    }

    /// The level of the track nearest to a corner of the lattice: the middle
    /// one of what the survey saw on the track there, a few metres either way.
    fn track_level(&self, at: Vec2, seen: &dyn Fn(Vec2) -> Option<f32>) -> Option<f32> {
        let near = |track: &&&Polyline| {
            let around = track.bounds().grown(Self::LEVEL_WITH_IT);
            around.contains(at).then(|| track.distance_to(at))
        };
        let (track, _) = self
            .tracks
            .iter()
            .filter_map(|track| Some((track, near(&track)?)))
            .filter(|(_, distance)| *distance < Self::LEVEL_WITH_IT)
            .min_by(|a, b| a.1.total_cmp(&b.1))?;
        let (place, along) = track
            .segments()
            .map(|(a, b)| (closest_on_segment(at, a, b), (b - a).normalize_or_zero()))
            .min_by(|a, b| {
                a.0.distance_squared(at)
                    .total_cmp(&b.0.distance_squared(at))
            })?;
        // The lowest across the track: the map may draw it a metre aside,
        // where a cell already saw the edge of a platform.
        let across = |at: Vec2| {
            [-Self::ASIDE, 0.0, Self::ASIDE]
                .into_iter()
                .filter_map(|aside| seen(at + along.perp() * aside))
                .reduce(f32::min)
        };
        let mut read: Vec<f32> = AROUND
            .iter()
            .filter_map(|step| across(place + along * *step))
            .collect();
        middle(&mut read)
    }
}

/// The terrain of a map from the survey of its ground. `wet` says where
/// the water is.
///
/// The survey is the ground as an aeroplane saw it, cell by cell: with the
/// ramp of every garage, the trench of every underpass, and the level of the
/// water where there is water. A city wants calmer ground:
///
/// 1. each corner of the lattice takes the middle height of the cells
///    around it: one odd cell does not count, nor does one that saw a
///    platform of the railway;
/// 2. the corners on the water, and those beside it, are forgotten: the
///    banks are walls, and the model draws them as slopes;
/// 3. a hollow narrower than two cells is filled (the ramps, the trenches:
///    until underpasses are built, a street does not dip into one);
/// 4. the forgotten corners take the height of the land nearest to them, so
///    the ground goes on level from bank to bank, where the bridges are;
/// 5. the whole is smoothed a little; then, beside a quay somebody measured
///    ([`crate::quays`]), the corners take the height of the town behind its
///    wall: there it is known what is bank and what is not;
/// 6. the corners near a bridge whose roadway was measured take its
///    height: such a bridge rises above its banks, and nothing an
///    aeroplane saw of the ground says so; and before its heads the ground
///    goes from their height to that of the street in one gentle slope;
/// 7. the corners near a railway track take the level of the track, which
///    the calm of the steps before had filled up to that of the platforms;
/// 8. the corners on a shore somebody said is no wall take back what the
///    survey says of them, on the water and beside it too: there the banks
///    are the slopes they look like.
///
/// Nothing if the survey does not reach the map at all.
pub(crate) fn lattice(
    survey: &Survey,
    projection: &Projection,
    window: Aabb,
    wet: &dyn Fn(Vec2) -> bool,
    built: Built,
) -> Option<Terrain> {
    let origin = ((window.min - BEYOND) / STEP).floor() * STEP;
    let cells = ((window.max + BEYOND - origin) / STEP).ceil();
    let (columns, rows) = (cells.x as usize + 1, cells.y as usize + 1);
    let node = |index: usize| {
        origin + Vec2::new((index % columns) as f32, (index / columns) as f32) * STEP
    };

    // 1 and 2: the middle of what the survey says around each corner, and
    // nothing on the water.
    let surveyed = |index: usize| {
        let mut read: Vec<f32> = AROUND
            .iter()
            .flat_map(|north| AROUND.iter().map(move |east| Vec2::new(*east, *north)))
            .map(|offset| node(index) + offset)
            .filter(|at| !built.is_raised(*at))
            .filter_map(|at| survey.at(projection.to_geo(at)))
            .collect();
        middle(&mut read)
    };
    let on_water: Vec<bool> = (0..columns * rows).map(|index| wet(node(index))).collect();
    let mut heights: Vec<Option<f32>> = (0..columns * rows)
        .map(|index| {
            let beside_water = around(index, columns, rows).any(|near| on_water[near]);
            (!beside_water).then(|| surveyed(index)).flatten()
        })
        .collect();
    if heights.iter().all(Option::is_none) {
        return None;
    }

    // 3: up to the highest corner around, then down to the lowest of those:
    // what was a narrow hollow stays filled, everything else comes back.
    let extreme = |from: &[Option<f32>], pick: fn(f32, f32) -> f32| -> Vec<Option<f32>> {
        (0..from.len())
            .map(|index| {
                from[index]?;
                around(index, columns, rows)
                    .filter_map(|near| from[near])
                    .reduce(pick)
            })
            .collect()
    };
    heights = extreme(&extreme(&heights, f32::max), f32::min);

    // 4: the land spreads over what was forgotten, ring after ring.
    while heights.iter().any(Option::is_none) {
        let spread: Vec<Option<f32>> = (0..heights.len())
            .map(|index| {
                heights[index].or_else(|| {
                    let known: Vec<f32> = around(index, columns, rows)
                        .filter_map(|near| heights[near])
                        .collect();
                    (!known.is_empty()).then(|| known.iter().sum::<f32>() / known.len() as f32)
                })
            })
            .collect();
        heights = spread;
    }
    let mut heights: Vec<f32> = heights.into_iter().flatten().collect();

    // 5: each corner counts for four, its neighbours for two, the corners
    // across for one.
    for _ in 0..SMOOTHINGS {
        heights = (0..heights.len())
            .map(|index| {
                let (column, row) = (index % columns, index / columns);
                let (mut sum, mut weights) = (0.0, 0.0);
                for near in around(index, columns, rows) {
                    let apart = (near % columns).abs_diff(column) + (near / columns).abs_diff(row);
                    let weight = [4.0, 2.0, 1.0][apart.min(2)];
                    sum += heights[near] * weight;
                    weights += weight;
                }
                sum / weights
            })
            .collect();
    }
    let seen = |at: Vec2| survey.at(projection.to_geo(at));
    for (index, height) in heights.iter_mut().enumerate() {
        if let Some(town) = built.town_by_a_quay(node(index), wet, &seen) {
            *height = town;
        }
    }
    // 6: the slopes before the heads of the bridges, then the roadways,
    // where somebody measured them.
    built.bridge(&mut heights, &node, wet, &seen);
    // 7: the tracks, lower than what stands beside them.
    for (index, height) in heights.iter_mut().enumerate() {
        if let Some(track) = built.track_level(node(index), &seen)
            && (track - *height).abs() < Built::NOT_A_BANK
        {
            *height = track;
        }
    }
    // 8: the shores that are no walls.
    for (index, height) in heights.iter_mut().enumerate() {
        if built.shores.iter().any(|shore| shore.contains(node(index)))
            && let Some(seen) = surveyed(index)
        {
            *height = seen;
        }
    }
    Terrain::new(origin, STEP, columns, heights).ok()
}

/// The height of the surface of some water: what the survey says where
/// `inside` is true, among the lowest cells (an aeroplane measures water
/// badly, and too high where a boat or a bridge is). Nothing if the survey
/// says nothing there.
pub(crate) fn water_level(
    survey: &Survey,
    projection: &Projection,
    bounds: Aabb,
    inside: &dyn Fn(Vec2) -> bool,
) -> Option<f32> {
    /// A stretch of water is looked at in about this many places.
    const LOOKS: f32 = 600.0;
    let size = bounds.size();
    let step = (size.x * size.y / LOOKS).sqrt().max(2.0);
    let count = (size / step).ceil();
    let (across, up) = (count.x as usize + 1, count.y as usize + 1);
    let mut read: Vec<f32> = (0..across * up)
        .map(|cell| {
            bounds.min + (Vec2::new((cell % across) as f32, (cell / across) as f32) + 0.5) * step
        })
        .filter(|at| inside(*at))
        .filter_map(|at| survey.at(projection.to_geo(at)))
        .collect();
    read.sort_by(f32::total_cmp);
    read.get(read.len() / 5).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A survey of cells two metres wide over a square of four hundred
    /// around a corner of Rimini, with the height `ground` says at each
    /// place of the plan.
    fn surveyed(ground: impl Fn(Vec2) -> Option<f32>) -> (Survey, Projection) {
        let origin = LatLon::new(44.06, 12.57).expect("a place");
        let projection = Projection::around(origin);
        let (south_west, north_east) = (
            projection.to_geo(Vec2::splat(-200.0)),
            projection.to_geo(Vec2::splat(200.0)),
        );
        let cells = 200;
        let centimetres: Vec<String> = (0..cells * cells)
            .map(|cell| {
                // First row in the north.
                let at = Vec2::new(
                    -200.0 + ((cell % cells) as f32 + 0.5) * 2.0,
                    200.0 - ((cell / cells) as f32 + 0.5) * 2.0,
                );
                ground(at).map_or("null".to_owned(), |metres| {
                    ((metres * 100.0).round() as i32).to_string()
                })
            })
            .collect();
        let file = format!(
            r#"{{"ovest": {}, "nord": {}, "est": {}, "sud": {}, "colonne": {cells}, "righe": {cells},
                "passo_m": 2.0, "quote_cm": [{}]}}"#,
            south_west.lon(),
            north_east.lat(),
            north_east.lon(),
            south_west.lat(),
            centimetres.join(",")
        );
        (
            Survey::parse(file.as_bytes()).expect("a survey"),
            projection,
        )
    }

    const MAP: Aabb = Aabb {
        min: Vec2::splat(-100.0),
        max: Vec2::splat(100.0),
    };

    #[test]
    fn a_place_is_looked_up_from_the_north_west_corner() {
        let (survey, projection) = surveyed(|at| Some(at.x * 0.01 + at.y * 0.1));
        for at in [Vec2::new(-150.0, 30.0), Vec2::new(77.0, -181.0), Vec2::ZERO] {
            let found = survey.at(projection.to_geo(at)).expect("inside");
            // The height of the middle of the cell the place falls in.
            assert!(
                (found - (at.x * 0.01 + at.y * 0.1)).abs() < 0.12,
                "{at}: {found}"
            );
        }
        assert_eq!(survey.at(projection.to_geo(Vec2::new(300.0, 0.0))), None);
        assert_eq!(survey.at(projection.to_geo(Vec2::new(0.0, -300.0))), None);
        assert!(Survey::parse(br#"{"ovest": 1, "nord": 2, "est": 3, "sud": 1, "colonne": 2, "righe": 2, "quote_cm": [1]}"#).is_err());
    }

    #[test]
    fn a_platform_of_the_railway_is_not_part_of_the_ground_it_stands_on() {
        // Tracks at 2.7, and between them a platform as high as platforms are.
        let on_it = |at: Vec2| (16.5..23.5).contains(&at.y) && at.x.abs() < 90.0;
        let (survey, projection) = surveyed(|at| Some(if on_it(at) { 3.45 } else { 2.7 }));
        let corners = [(-90.0, 16.5), (90.0, 16.5), (90.0, 23.5), (-90.0, 23.5)];
        let platform = Polygon::new(corners.map(|(x, y)| Vec2::new(x, y))).expect("a platform");
        let level = |built: Built| {
            let ground = lattice(&survey, &projection, MAP, &|_| false, built).expect("a terrain");
            (0..17_u8)
                .map(|step| ground.height_at(Vec2::new(-80.0 + 10.0 * f32::from(step), 22.0)))
                .fold(f32::NEG_INFINITY, f32::max)
        };
        // Taken for ground, it makes a mound between the tracks.
        assert!(level(Built::default()) > 2.9);
        let known = Built {
            platforms: &[&platform],
            ..Built::default()
        };
        assert!((level(known) - 2.7).abs() < 0.01);
    }

    #[test]
    fn a_track_lies_as_low_as_it_was_seen_between_a_station_and_its_platforms() {
        // The square and the station at 3.2, the bed of one track, six
        // metres wide, half a metre lower; a second track on a high bank.
        let (survey, projection) = surveyed(|at| {
            Some(match at.y {
                y if (22.0..28.0).contains(&y) => 2.7,
                y if (-92.0..-88.0).contains(&y) => 6.0,
                _ => 3.2,
            })
        });
        let track =
            |y: f32| Polyline::new([Vec2::new(-90.0, y), Vec2::new(90.0, y)]).expect("a track");
        let (low, high) = (track(25.0), track(-90.0));
        let at = |built: Built, y: f32| {
            let ground = lattice(&survey, &projection, MAP, &|_| false, built).expect("a terrain");
            ground.height_at(Vec2::new(3.0, y))
        };
        assert!(at(Built::default(), 25.0) > 3.0, "the trench is filled");
        let known = Built {
            tracks: &[&low, &high],
            ..Built::default()
        };
        assert!((at(known, 25.0) - 2.7).abs() < 0.01);
        assert!((at(known, 0.0) - 3.2).abs() < 0.01);
        assert_eq!(at(known, -90.0), at(Built::default(), -90.0));
    }

    #[test]
    fn a_slope_of_the_survey_is_a_slope_of_the_lattice() {
        let slope = |at: Vec2| 5.0 + at.x * 0.02 - at.y * 0.01;
        let (survey, projection) = surveyed(|at| Some(slope(at)));
        let terrain =
            lattice(&survey, &projection, MAP, &|_| false, Built::default()).expect("a terrain");
        assert!((terrain.step() - STEP).abs() < 1e-6);
        // It reaches beyond the map on every side.
        let reach = terrain.origin()
            + Vec2::new(terrain.columns() as f32 - 1.0, terrain.rows() as f32 - 1.0) * STEP;
        assert!(
            terrain.origin().max_element() <= -100.0 - BEYOND
                && reach.min_element() >= 100.0 + BEYOND
        );
        for at in [Vec2::ZERO, Vec2::new(-90.0, 40.0), Vec2::new(63.0, -71.0)] {
            assert!((terrain.height_at(at) - slope(at)).abs() < 0.06, "{at}");
        }
    }

    #[test]
    fn ramps_and_trenches_are_filled_and_wide_hollows_stay() {
        // Flat at six metres, with the ramp of a garage (5 m by 16), an odd
        // cell, and an old river bed sixty metres wide and four deep.
        let ground = |at: Vec2| {
            let ramp = (at.x - 40.0).abs() < 2.5 && (at.y - 30.0).abs() < 8.0;
            let odd = (at.x + 51.0).abs() < 1.0 && (at.y - 53.0).abs() < 1.0;
            let bed = (at.y + 60.0).abs() < 30.0;
            Some(if ramp {
                3.0
            } else if odd {
                -20.0
            } else if bed {
                2.0
            } else {
                6.0
            })
        };
        let (survey, projection) = surveyed(ground);
        let terrain =
            lattice(&survey, &projection, MAP, &|_| false, Built::default()).expect("a terrain");
        assert!((terrain.height_at(Vec2::new(40.0, 30.0)) - 6.0).abs() < 0.05);
        assert!((terrain.height_at(Vec2::new(-51.0, 53.0)) - 6.0).abs() < 0.05);
        assert!((terrain.height_at(Vec2::new(0.0, -60.0)) - 2.0).abs() < 0.05);
        assert!((terrain.height_at(Vec2::new(0.0, 60.0)) - 6.0).abs() < 0.05);
        // The bank of the bed is a slope a few cells long, not a cliff of the survey.
        let on_the_bank = terrain.height_at(Vec2::new(0.0, -30.0));
        assert!((2.5..5.5).contains(&on_the_bank), "{on_the_bank}");
    }

    #[test]
    fn the_land_goes_on_level_over_the_water() {
        // A canal thirty metres wide between quays at five metres; the
        // survey saw its water, and the quays crumbling into it.
        let canal = |at: Vec2| at.x.abs() < 15.0;
        let ground = |at: Vec2| Some(if at.x.abs() < 17.0 { -0.2 } else { 5.0 });
        let (survey, projection) = surveyed(ground);
        let terrain =
            lattice(&survey, &projection, MAP, &canal, Built::default()).expect("a terrain");
        for east in [-40.0, -16.0, -8.0, 0.0, 11.0, 15.5, 60.0] {
            let found = terrain.height_at(Vec2::new(east, 20.0));
            assert!((found - 5.0).abs() < 0.05, "{east}: {found}");
        }
        // The water itself is where the survey saw it.
        let level = water_level(&survey, &projection, MAP, &canal).expect("water");
        assert!((level + 0.2).abs() < 0.01);
        assert_eq!(water_level(&survey, &projection, MAP, &|_| false), None);
    }

    #[test]
    fn a_shore_that_is_no_wall_comes_down_to_the_water_as_it_was_surveyed() {
        // A lake east of x = 0; west of it a slope of three metres in
        // twenty, then a meadow. Only its northern half is said to be so.
        let lake = |at: Vec2| at.x > 0.0;
        let meadow = |at: Vec2| (0.2 - at.x * 0.15).clamp(0.0, 3.2);
        let (survey, projection) = surveyed(|at| Some(meadow(at)));
        let shore =
            [(-60.0, 0.0), (20.0, 0.0), (20.0, 90.0), (-60.0, 90.0)].map(|(x, y)| Vec2::new(x, y));
        let built = Built {
            shores: &[Polygon::new(shore).expect("a shore")],
            ..Built::default()
        };
        let ground = lattice(&survey, &projection, MAP, &lake, built).expect("a terrain");
        for west in [-2.0, -7.0, -14.0, -30.0] {
            let (told, untold) = (Vec2::new(west, 50.0), Vec2::new(west, -50.0));
            let found = ground.height_at(told);
            assert!((found - meadow(told)).abs() < 0.35, "{west}: {found}");
            assert!(ground.height_at(untold) > 2.9, "elsewhere it is a wall");
        }
    }

    #[test]
    fn beside_a_quay_the_town_keeps_its_height_up_to_the_wall() {
        // A canal east of x = 0, a quay seven metres wide half a metre above
        // the sea, a street on a bank at 4.5 m ten metres wide, and
        // behind it gardens at three.
        let canal = |at: Vec2| at.x > 0.0;
        let bank = |at: Vec2| {
            Some(match at.x {
                x if x > 0.0 => -0.2,
                x if x > -7.0 => 0.5,
                x if x > -17.0 => 4.5,
                _ => 3.0,
            })
        };
        let (survey, projection) = surveyed(bank);
        let ring =
            [(-7.0, -60.0), (1.0, -60.0), (1.0, 60.0), (-7.0, 60.0)].map(|(x, y)| Vec2::new(x, y));
        let quays = [Polygon::new(ring).expect("a quay")];
        let ground = |quays: &[Polygon]| {
            let built = Built {
                quays,
                ..Built::default()
            };
            lattice(&survey, &projection, MAP, &canal, built).expect("a terrain")
        };
        let (told, untold) = (ground(&quays), ground(&[]));
        for (x, y) in [(-7.5, 0.0), (-10.0, 20.0), (-8.0, -33.0), (3.0, 10.0)] {
            let found = told.height_at(Vec2::new(x, y));
            assert!((found - 4.5).abs() < 0.05, "{x} {y}: {found}");
            // Else the bank is calmed down towards the gardens.
            let calm = untold.height_at(Vec2::new(x, y));
            assert!(x > 0.0 || calm < 4.4, "{x} {y}: {calm}");
        }
        // Far from the quay nothing changes.
        for at in [Vec2::new(-60.0, 0.0), Vec2::new(-10.0, 95.0)] {
            assert_eq!(told.height_at(at), untold.height_at(at));
        }
    }

    #[test]
    fn the_roadway_of_a_measured_bridge_rises_above_its_banks() {
        // The same canal between quays at five metres, and over it a
        // bridge sixty metres long from west to east: half a metre higher
        // than the quay at its western end, a metre in the middle, level
        // with the quay at the eastern end.
        let canal = |at: Vec2| at.x.abs() < 15.0;
        let ground = |at: Vec2| Some(if at.x.abs() < 17.0 { -0.2 } else { 5.0 });
        let (survey, projection) = surveyed(ground);
        let (from, to) = (Vec2::new(-30.0, 20.0), Vec2::new(30.0, 20.0));
        let roadway = Roadway::new(from, to, vec![5.5, 6.0, 5.0]).expect("a roadway");
        let built = Built {
            roadways: &[roadway],
            ..Built::default()
        };
        let terrain = lattice(&survey, &projection, MAP, &canal, built).expect("a terrain");
        for (east, height) in [
            (-30.0, 5.5),
            (-15.0, 5.75),
            (0.0, 6.0),
            (15.0, 5.5),
            (30.0, 5.0),
        ] {
            // On the axis and three metres to each side of it.
            for north in [17.0, 20.0, 23.0] {
                let found = terrain.height_at(Vec2::new(east, north));
                assert!((found - height).abs() < 0.02, "{east} {north}: {found}");
            }
        }
        // Far from the bridge the quays are where they were, and beyond
        // its ends too.
        for at in [
            Vec2::new(0.0, 60.0),
            Vec2::new(-60.0, 20.0),
            Vec2::new(55.0, 20.0),
        ] {
            assert!((terrain.height_at(at) - 5.0).abs() < 0.05, "{at}");
        }
        // The street comes up to its western head in one slope, as wide as
        // the bridge and more.
        for (east, height) in [(-35.0, 5.42), (-40.0, 5.25), (-45.0, 5.08), (-50.0, 5.0)] {
            let found = terrain.height_at(Vec2::new(east, 20.0));
            assert!((found - height).abs() < 0.06, "{east}: {found}");
        }
        // Heights that are no heights, or two ends in one place, are no roadway.
        assert_eq!(Roadway::new(from, to, vec![]), None);
        assert_eq!(Roadway::new(from, to, vec![5.0, f32::NAN]), None);
        assert_eq!(Roadway::new(from, from, vec![5.0]), None);
        // One height is a level roadway.
        let level = Roadway::new(from, to, vec![7.0]).expect("a roadway");
        assert_eq!(level.height_near(Vec2::new(10.0, 30.0)), Some(7.0));
        assert_eq!(level.height_near(Vec2::new(10.0, 40.0)), None);
        assert_eq!(level.height_near(Vec2::new(31.0, 20.0)), None);
        // Unless its heads are said to go on for a while.
        let level = level.ashore(6.0);
        assert_eq!(level.height_near(Vec2::new(35.0, 22.0)), Some(7.0));
        assert_eq!(level.height_near(Vec2::new(37.0, 20.0)), None);
    }

    #[test]
    fn where_the_survey_does_not_reach_the_ground_goes_on_from_where_it_does() {
        // Nothing measured east of the middle of the map.
        let (survey, projection) = surveyed(|at| (at.x < 0.0).then_some(4.0));
        let terrain =
            lattice(&survey, &projection, MAP, &|_| false, Built::default()).expect("a terrain");
        assert!((terrain.height_at(Vec2::new(90.0, 0.0)) - 4.0).abs() < 1e-3);
        // No survey over the map at all: no terrain.
        let (nowhere, projection) = surveyed(|_| None);
        assert_eq!(
            lattice(&nowhere, &projection, MAP, &|_| false, Built::default()),
            None
        );
    }
}
