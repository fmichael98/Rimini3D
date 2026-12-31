//! The railway: the tracks and the platforms beside them.
//!
//! A track is the line its middle follows; rails and sleepers are the same
//! everywhere and whoever draws it knows them from the measures below. A
//! platform is a raised pavement with an outline: the map draws some as
//! areas, some as the line down their middle, some as their two edges. Its
//! surface is not one level from end to end: it comes down in a ramp where
//! people cross the tracks, and an old stretch is lower than a new one. So
//! a platform knows how high it is along its length, and gives itself as
//! [`Slice`]s: short trapezoids, one behind the other, each nearly level.
//! What is walked on and what is drawn come from the same slices.
//!
//! Where a road crosses the tracks it is raised to their rails: that too is
//! a platform, a very low one ([`Platform::crossing`]).

use glam::Vec2;

use crate::city::{ElementError, ElementId};
use crate::shape::{Polygon, Polyline, ShapeError};
use crate::terrain::Terrain;

/// The distance between the inner faces of the two rails, in metres.
pub const GAUGE: f32 = 1.435;
/// How wide the head of a rail is.
pub const RAIL: f32 = 0.07;
/// How high the head of a rail stands over the ballast between the sleepers.
/// Low enough to be stepped over without a thought: a rail stops nobody and
/// carries nobody.
pub const RAIL_HEIGHT: f32 = 0.16;
/// How wide the bed of ballast with the sleepers is.
pub const BED_WIDTH: f32 = 3.0;
/// How high a platform stands over the ground when nobody measured it: the
/// height of the new Italian platforms over the rails (55 cm), on rails that
/// stand on ballast.
pub const PLATFORM: f32 = 0.71;
/// How high the way across the tracks lies over the ballast: a hair below
/// the head of the rails that run through it.
const CROSSING: f32 = RAIL_HEIGHT - 0.005;
/// How high a platform may be over the ground.
pub const PLATFORM_HEIGHTS: (f32, f32) = (0.2, 1.6);
/// How wide a platform drawn as a line may be.
pub const PLATFORM_WIDTHS: (f32, f32) = (1.0, 20.0);
/// The shortest stretch of track worth laying, and the shortest platform.
pub const SHORTEST: f32 = 2.0;
/// The steepest a platform goes up or down along its length.
pub const STEEPEST: f32 = 0.15;

/// How much the surface of a slice rises at most from one end to the other.
/// A floor is level: half of this is how far it is at most from what is drawn.
const RISE: f32 = 0.025;
/// The longest slice, in metres.
const LONGEST: f32 = 12.0;
/// How often the height of a platform is asked along its length, in metres.
const LOOK: f32 = 0.4;
/// The ends of a platform are looked at this far inside it: its outline may
/// come to a point there.
const TIP: f32 = 0.005;
/// Two corners of the outline nearer than this along the platform are one cut.
const SAME: f32 = 0.05;

fn shape_error(what: &'static str, id: ElementId) -> impl Fn(ShapeError) -> ElementError {
    move |error| ElementError::Shape { what, id, error }
}

/// A railway track: the line its middle follows.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    id: ElementId,
    line: Polyline,
}

impl Track {
    /// A track along a line at least two metres long.
    pub fn new(
        id: ElementId,
        points: impl IntoIterator<Item = Vec2>,
    ) -> Result<Self, ElementError> {
        let line = Polyline::new(points).map_err(shape_error("track", id))?;
        if line.length() < SHORTEST {
            return Err(ElementError::Railway {
                id,
                problem: "a track shorter than two metres",
            });
        }
        Ok(Self { id, line })
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// The line the middle of the track follows.
    pub fn line(&self) -> &Polyline {
        &self.line
    }
}

/// How high the pavement of a platform is.
#[derive(Debug, Clone, PartialEq)]
enum Top {
    /// So many metres over the ground beside it: nobody measured it.
    OverTheGround(f32),
    /// Heights above the sea at distances from its near end, in order; it
    /// runs straight from one to the next, and level before the first and
    /// after the last.
    Surveyed(Vec<(f32, f32)>),
}

/// What a raised pavement of the railway is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Use {
    /// People wait on it, beside the tracks.
    Platform,
    /// It takes a road or a path across the tracks.
    Crossing,
}

/// A platform: a pavement raised beside the tracks, or across them.
#[derive(Debug, Clone, PartialEq)]
pub struct Platform {
    id: ElementId,
    outline: Polygon,
    /// Its near end, on the line `along` which its length is measured.
    start: Vec2,
    along: Vec2,
    length: f32,
    top: Top,
    used: Use,
}

impl Platform {
    /// A platform with this outline, as high over the ground as platforms
    /// are unless somebody says how much.
    pub fn new(
        id: ElementId,
        outline: impl IntoIterator<Item = Vec2>,
        height: Option<f32>,
    ) -> Result<Self, ElementError> {
        let wrong = |problem| ElementError::Railway { id, problem };
        let outline = Polygon::new(outline).map_err(shape_error("platform", id))?;
        let height = height.unwrap_or(PLATFORM);
        if !height.is_finite() || !(PLATFORM_HEIGHTS.0..=PLATFORM_HEIGHTS.1).contains(&height) {
            return Err(wrong("a platform too low or too high"));
        }
        let shape = outline.oriented_box();
        if shape.half_length * 2.0 < SHORTEST {
            return Err(wrong("a platform shorter than two metres"));
        }
        Ok(Self {
            id,
            start: shape.centre - shape.axis * shape.half_length,
            along: shape.axis,
            length: shape.half_length * 2.0,
            outline,
            top: Top::OverTheGround(height),
            used: Use::Platform,
        })
    }

    /// A platform drawn as a line: it reaches so far to the left of the line
    /// and so far to its right, for who walks along it (as far on both
    /// sides, if the line is its middle).
    pub fn beside(
        id: ElementId,
        line: &[Vec2],
        (left, right): (f32, f32),
        height: Option<f32>,
    ) -> Result<Self, ElementError> {
        let middle = Polyline::new(line.iter().copied()).map_err(shape_error("platform", id))?;
        let width = left + right;
        let wide = width.is_finite() && (PLATFORM_WIDTHS.0..=PLATFORM_WIDTHS.1).contains(&width);
        if !wide || left < 0.0 || right < 0.0 {
            return Err(ElementError::Railway {
                id,
                problem: "a platform too narrow or too wide",
            });
        }
        let points = middle.points();
        // At every point, across the line: square to the stretches that meet there.
        let across = |index: usize| {
            let before = points[index] - points[index.saturating_sub(1)];
            let after = points[(index + 1).min(points.len() - 1)] - points[index];
            let along =
                (before.normalize_or_zero() + after.normalize_or_zero()).normalize_or_zero();
            Vec2::new(-along.y, along.x)
        };
        // Counter-clockwise: out along the right side, back along the left.
        let out = (0..points.len()).map(|index| points[index] - across(index) * right);
        let back = (0..points.len())
            .rev()
            .map(|index| points[index] + across(index) * left);
        Self::new(id, out.chain(back).collect::<Vec<_>>(), height)
    }

    /// The way across the tracks along a line, so wide: raised to their
    /// rails, wherever they are.
    pub fn crossing(id: ElementId, line: &[Vec2], width: f32) -> Result<Self, ElementError> {
        let half = width * 0.5;
        Ok(Self {
            top: Top::OverTheGround(CROSSING),
            used: Use::Crossing,
            ..Self::beside(id, line, (half, half), None)?
        })
    }

    /// The same platform with the heights somebody measured: metres above
    /// the sea at distances from its near end, in order.
    pub fn surveyed(self, heights: Vec<(f32, f32)>) -> Result<Self, ElementError> {
        let wrong = |problem| ElementError::Railway {
            id: self.id,
            problem,
        };
        let real =
            |&(at, height): &(f32, f32)| at.is_finite() && (-50.0..=1000.0).contains(&height);
        if heights.is_empty() || !heights.iter().all(real) {
            return Err(wrong("a platform with no heights, or impossible ones"));
        }
        let gentle = heights.windows(2).all(|pair| {
            let (run, rise) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
            run > 0.0 && rise.abs() <= run * STEEPEST + 1e-3
        });
        if !gentle {
            return Err(wrong("the heights of a platform are out of order or steep"));
        }
        Ok(Self {
            top: Top::Surveyed(heights),
            ..self
        })
    }

    /// Id in the source.
    pub fn id(&self) -> ElementId {
        self.id
    }

    /// Whether people wait on it or cross the tracks on it.
    pub fn used(&self) -> Use {
        self.used
    }

    /// Its outline.
    pub fn outline(&self) -> &Polygon {
        &self.outline
    }

    /// How long it is, from its near end to its far one.
    pub fn length(&self) -> f32 {
        self.length
    }

    /// Whether somebody measured how high it is.
    pub fn is_surveyed(&self) -> bool {
        matches!(self.top, Top::Surveyed(_))
    }

    /// Its right and its left edge at a distance from its near end.
    pub fn edges_at(&self, distance: f32) -> Option<(Vec2, Vec2)> {
        let inside = distance.clamp(TIP, self.length - TIP);
        self.outline
            .crossed(self.start + self.along * inside, self.along)
    }

    /// How high its surface is above the sea at a distance from its near
    /// end. It is never below the ground beside it: where the ground is as
    /// high as the platform, one walks from one to the other.
    fn height_at(&self, distance: f32, terrain: &Terrain) -> f32 {
        let Some((right, left)) = self.edges_at(distance) else {
            return 0.0;
        };
        let ground = [right, right.midpoint(left), left].map(|point| terrain.height_at(point));
        let highest = ground.into_iter().fold(f32::NEG_INFINITY, f32::max);
        let height = match &self.top {
            // The rails a crossing is level with lie on the ground in its middle.
            Top::OverTheGround(over) if self.used == Use::Crossing => ground[1] + over,
            // Over the lower ground beside it: that is where the tracks are.
            Top::OverTheGround(over) => ground.into_iter().fold(f32::INFINITY, f32::min) + over,
            Top::Surveyed(heights) => read(heights, distance),
        };
        height.max(highest)
    }

    /// Where the surface has to be cut: at the corners of the outline, and
    /// where it bends.
    fn cuts(&self) -> Vec<f32> {
        let bends: &[(f32, f32)] = match &self.top {
            Top::OverTheGround(_) => &[],
            Top::Surveyed(heights) => heights,
        };
        let mut cuts: Vec<f32> = self
            .outline
            .points()
            .iter()
            .map(|corner| (*corner - self.start).dot(self.along))
            .chain(bends.iter().map(|(at, _)| *at))
            .filter(|at| (SAME..=self.length - SAME).contains(at))
            .collect();
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < SAME);
        cuts.push(self.length);
        cuts
    }

    /// The platform from its near end to its far one, in trapezoids that
    /// meet edge to edge: each as long as the surface stays level enough,
    /// and never longer than twelve metres.
    pub fn slices(&self, terrain: &Terrain) -> Vec<Slice> {
        let mut slices = Vec::new();
        let mut from = 0.0;
        for cut in self.cuts() {
            let looks = ((cut - from) / LOOK).ceil().max(1.0);
            let seen: Vec<(f32, f32)> = (0..=looks as usize)
                .map(|look| {
                    let at = from + (cut - from) * (look as f32 / looks);
                    (at, self.height_at(at, terrain))
                })
                .collect();
            let mut near = 0;
            for far in 1..seen.len() {
                // One look further would be too far, or there is none.
                let goes_on = seen.get(far + 1).is_some_and(|next| {
                    (next.1 - seen[near].1).abs() <= RISE && next.0 - seen[near].0 <= LONGEST
                });
                if !goes_on {
                    slices.extend(self.slice(seen[near], seen[far]));
                    near = far;
                }
            }
            from = cut;
        }
        slices
    }

    /// The piece between two distances, each with its height.
    fn slice(&self, near: (f32, f32), far: (f32, f32)) -> Option<Slice> {
        let (first, last) = (self.edges_at(near.0)?, self.edges_at(far.0)?);
        Some(Slice {
            right: [first.0, last.0],
            left: [first.1, last.1],
            heights: [near.1, far.1],
            ends: [near.0 <= 0.0, far.0 >= self.length],
        })
    }
}

/// The height at a distance, of heights known at some distances.
fn read(heights: &[(f32, f32)], distance: f32) -> f32 {
    let after = heights.partition_point(|(at, _)| *at <= distance);
    match (
        after.checked_sub(1).map(|last| heights[last]),
        heights.get(after),
    ) {
        (Some((from, low)), Some(&(to, high))) => {
            low + (high - low) * ((distance - from) / (to - from).max(1e-3))
        }
        (Some((_, only)), None) => only,
        (None, first) => first.map_or(0.0, |(_, height)| *height),
    }
}

/// A piece of a platform across its whole width, nearly level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slice {
    /// Its right edge, from its near end to its far one.
    pub right: [Vec2; 2],
    /// Its left edge, the same way.
    pub left: [Vec2; 2],
    /// How high its surface is at the near end and at the far one, in
    /// metres above the sea.
    pub heights: [f32; 2],
    /// Whether its near end is that of the platform, and its far one.
    pub ends: [bool; 2],
}

impl Slice {
    /// Its corners, counter-clockwise.
    pub fn corners(&self) -> [Vec2; 4] {
        [self.right[0], self.right[1], self.left[1], self.left[0]]
    }

    /// The level somebody on it stands at.
    pub fn level(&self) -> f32 {
        f32::midpoint(self.heights[0], self.heights[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(drawn: &[(f32, f32)]) -> Vec<Vec2> {
        drawn.iter().map(|&(x, y)| Vec2::new(x, y)).collect()
    }

    /// A hundred metres by six.
    fn platform(height: Option<f32>) -> Platform {
        let drawn = points(&[(0.0, 0.0), (100.0, 0.0), (100.0, 6.0), (0.0, 6.0)]);
        Platform::new(ElementId(4), drawn, height).expect("a platform")
    }

    #[test]
    fn a_track_is_a_line_long_enough_to_lay() {
        let track = Track::new(
            ElementId(1),
            points(&[(0.0, 0.0), (30.0, 0.0), (60.0, 2.0)]),
        )
        .expect("one");
        assert!((track.line().length() - 60.07).abs() < 0.01);
        assert!(Track::new(ElementId(2), points(&[(0.0, 0.0), (1.0, 0.0)])).is_err());
        assert!(Track::new(ElementId(3), [Vec2::ZERO]).is_err());
    }

    #[test]
    fn a_platform_has_an_outline_and_a_height_whichever_way_the_map_draws_it() {
        assert!((platform(None).outline().area() - 600.0).abs() < 1e-2);
        // Along a line that bends: as wide as asked on either stretch.
        let line = points(&[(0.0, 0.0), (50.0, 0.0), (100.0, 5.0)]);
        let strip =
            Platform::beside(ElementId(5), &line, (2.0, 2.0), Some(0.55)).expect("a platform");
        let long = 50.0 + Vec2::new(50.0, 5.0).length();
        assert!((strip.outline().area() - long * 4.0).abs() < 2.0);
        assert!(strip.outline().contains(Vec2::new(25.0, 1.9)));
        assert!(!strip.outline().contains(Vec2::new(25.0, 2.1)));
        // Not its middle: two metres to the left of the line (north, going east), five to its right.
        let aside =
            Platform::beside(ElementId(9), &line[..2], (2.0, 5.0), None).expect("a platform");
        assert!((aside.outline().area() - 350.0).abs() < 1e-2);
        assert!(aside.outline().contains(Vec2::new(25.0, -4.9)));
        assert!(!aside.outline().contains(Vec2::new(25.0, 2.1)));
        assert!(Platform::beside(ElementId(10), &line, (-1.0, 5.0), None).is_err());
        // Too high, too wide, no line at all.
        let drawn = points(&[(0.0, 0.0), (100.0, 0.0), (100.0, 6.0), (0.0, 6.0)]);
        assert!(Platform::new(ElementId(6), drawn, Some(3.0)).is_err());
        assert!(Platform::beside(ElementId(7), &line, (20.0, 20.0), None).is_err());
        assert!(Platform::beside(ElementId(8), &line[..1], (2.0, 2.0), None).is_err());
    }

    #[test]
    fn a_road_across_the_tracks_is_level_with_their_rails() {
        let line = points(&[(0.0, 0.0), (0.0, 40.0)]);
        let way = Platform::crossing(ElementId(7), &line, 3.4).expect("a crossing");
        assert_eq!(
            (way.used(), platform(None).used()),
            (Use::Crossing, Use::Platform)
        );
        assert!((way.outline().area() - 136.0).abs() < 1e-2);
        for slice in way.slices(&Terrain::flat()) {
            let below = RAIL_HEIGHT - slice.level();
            assert!((0.0..0.03).contains(&below), "{below} m below the rails");
        }
        assert!(Platform::crossing(ElementId(8), &line, 0.5).is_err());
    }

    #[test]
    fn measured_heights_are_in_order_and_no_ramp_is_a_wall() {
        let measured = |heights: &[(f32, f32)]| platform(None).surveyed(heights.to_vec());
        let known = measured(&[(0.0, 3.1), (10.0, 3.45)]).expect("heights");
        assert!(known.is_surveyed() && !platform(None).is_surveyed());
        assert!(measured(&[]).is_err());
        assert!(measured(&[(10.0, 3.1), (0.0, 3.4)]).is_err());
        assert!(measured(&[(0.0, 3.1), (2.0, 3.6)]).is_err(), "too steep");
        assert!(measured(&[(0.0, f32::NAN)]).is_err());
    }

    #[test]
    fn a_platform_goes_from_end_to_end_in_nearly_level_slices() {
        let ramp = platform(None)
            .surveyed(vec![(0.0, 3.1), (10.0, 3.45), (90.0, 3.47)])
            .expect("heights");
        let slices = ramp.slices(&Terrain::flat());
        let size = |slice: &Slice| Polygon::plan(slice.corners()).expect("a slice").area();
        // Together they are the platform, up to the hair left at its tips.
        let whole: f32 = slices.iter().map(size).sum();
        assert!((whole - 600.0).abs() < 0.2, "{whole}");
        for pair in slices.windows(2) {
            assert_eq!(pair[0].right[1], pair[1].right[0]);
            assert!((pair[0].heights[1] - pair[1].heights[0]).abs() < 1e-6);
        }
        for slice in &slices {
            assert!((slice.heights[1] - slice.heights[0]).abs() <= RISE + 0.02);
            assert!(slice.right[0].distance(slice.right[1]) <= LONGEST + 0.6);
            // The right one is on the right of who walks along it.
            let along = slice.right[1] - slice.right[0];
            assert!(along.perp_dot(slice.left[0] - slice.right[0]) > 0.0);
        }
        assert!(slices[0].ends[0] && !slices[0].ends[1]);
        assert!(slices.last().is_some_and(|last| last.ends[1]));
        assert!((slices[0].heights[0] - 3.1).abs() < 1e-3);
        // The ramp is cut fine, the level part long.
        assert!((14..=40).contains(&slices.len()), "{}", slices.len());
    }

    #[test]
    fn a_platform_nobody_measured_stands_over_the_ground_and_never_in_it() {
        let flat = platform(Some(0.5)).slices(&Terrain::flat());
        assert!(flat.iter().all(|slice| (slice.level() - 0.5).abs() < 1e-5));
        // The ground beside it to the north is as high as a wall: a house
        // stands there on its own terrace. The platform is level with it.
        let steep = Terrain::new(
            Vec2::new(-10.0, -10.0),
            20.0,
            7,
            [vec![2.0; 7], vec![5.0; 7]].concat(),
        )
        .expect("a slope");
        let low = platform(None)
            .surveyed(vec![(0.0, 3.0)])
            .expect("heights")
            .slices(&steep);
        for slice in low {
            for (point, height) in slice.left.iter().zip(slice.heights) {
                assert!(height >= steep.height_at(*point) - 1e-3);
            }
        }
    }

    #[test]
    fn a_platform_that_narrows_to_a_slanted_end_is_all_there() {
        let drawn = points(&[(0.0, 0.0), (60.0, 0.0), (80.0, 5.0), (3.0, 6.0)]);
        let odd = Platform::new(ElementId(5), drawn, None).expect("a platform");
        let slices = odd.slices(&Terrain::flat());
        let whole: f32 = slices
            .iter()
            .filter_map(|slice| Polygon::plan(slice.corners()).ok())
            .map(|piece| piece.area())
            .sum();
        assert!((whole - odd.outline().area()).abs() < 1.0, "{whole}");
    }
}
