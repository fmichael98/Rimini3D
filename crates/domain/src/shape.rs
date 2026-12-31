//! Outlines and lines on the plan, and the questions asked about them.

use glam::Vec2;

/// Points closer than this (metres) are the same point.
pub const MERGE_DISTANCE: f32 = 0.02;

/// Why some points are not a usable outline or line.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
pub enum ShapeError {
    /// A coordinate is infinite or not a number.
    #[error("a coordinate is not a finite number")]
    NotFinite,
    /// After merging duplicates, too few points are left.
    #[error("only {0} distinct points")]
    TooFewPoints(usize),
    /// The outline encloses (almost) nothing.
    #[error("an area of {0} m² is too small")]
    TooSmall(f32),
    /// Two sides of the outline cross each other.
    #[error("the outline crosses itself")]
    SelfIntersecting,
}

/// An axis-aligned rectangle on the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// South-west corner.
    pub min: Vec2,
    /// North-east corner.
    pub max: Vec2,
}

impl Aabb {
    /// The smallest rectangle around some points; `None` if there are none.
    pub fn around(points: impl IntoIterator<Item = Vec2>) -> Option<Self> {
        let mut points = points.into_iter();
        let first = points.next()?;
        Some(points.fold(
            Self {
                min: first,
                max: first,
            },
            |all, point| Self {
                min: all.min.min(point),
                max: all.max.max(point),
            },
        ))
    }

    /// Whether a point lies inside or on the border.
    pub fn contains(&self, point: Vec2) -> bool {
        point.cmpge(self.min).all() && point.cmple(self.max).all()
    }

    /// Whether two rectangles share at least a point.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.min.cmple(other.max).all() && other.min.cmple(self.max).all()
    }

    /// The rectangle made larger by `margin` on every side.
    #[must_use]
    pub fn grown(&self, margin: f32) -> Self {
        Self {
            min: self.min - Vec2::splat(margin),
            max: self.max + Vec2::splat(margin),
        }
    }

    /// The smallest rectangle containing both.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Width (east–west) and height (north–south).
    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    /// The middle.
    pub fn centre(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }
}

/// The point of segment `a`–`b` closest to `point`.
pub fn closest_on_segment(point: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let side = b - a;
    let length_squared = side.length_squared();
    if length_squared < 1e-12 {
        return a;
    }
    a + side * ((point - a).dot(side) / length_squared).clamp(0.0, 1.0)
}

/// Distance from `point` to segment `a`–`b`.
pub fn distance_to_segment(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    point.distance(closest_on_segment(point, a, b))
}

/// Whether two segments cross at a point inside both (touching ends do not count).
pub fn segments_cross(a1: Vec2, a2: Vec2, b1: Vec2, b2: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let (d1, d2) = (side(a1, a2, b1), side(a1, a2, b2));
    let (d3, d4) = (side(b1, b2, a1), side(b1, b2, a2));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// How far along a ray (from `origin`, unit `direction`) it meets segment
/// `a`–`b`, if it does.
pub fn ray_to_segment(origin: Vec2, direction: Vec2, a: Vec2, b: Vec2) -> Option<f32> {
    let side = b - a;
    let denominator = direction.perp_dot(side);
    if denominator.abs() < 1e-9 {
        return None;
    }
    let offset = a - origin;
    let along_ray = offset.perp_dot(side) / denominator;
    let along_side = offset.perp_dot(direction) / denominator;
    (along_ray >= 0.0 && (0.0..=1.0).contains(&along_side)).then_some(along_ray)
}

/// Drops points that repeat the previous one; with `closed`, also a last
/// point that repeats the first.
fn distinct(points: impl IntoIterator<Item = Vec2>, closed: bool) -> Result<Vec<Vec2>, ShapeError> {
    let mut kept: Vec<Vec2> = Vec::new();
    for point in points {
        if !point.is_finite() {
            return Err(ShapeError::NotFinite);
        }
        if kept
            .last()
            .is_none_or(|last| last.distance(point) > MERGE_DISTANCE)
        {
            kept.push(point);
        }
    }
    while closed
        && kept.len() > 1
        && kept
            .first()
            .zip(kept.last())
            .is_some_and(|(a, b)| a.distance(*b) <= MERGE_DISTANCE)
    {
        kept.pop();
    }
    Ok(kept)
}

/// Twice the signed area of a ring: positive when counter-clockwise.
fn doubled_area(points: &[Vec2]) -> f32 {
    let Some(&first) = points.first() else {
        return 0.0;
    };
    // From a corner and not from the middle of the city: far from there the
    // products of the coordinates are too large to tell a post from nothing.
    points
        .windows(2)
        .map(|pair| (pair[0] - first).perp_dot(pair[1] - first))
        .sum()
}

/// A simple closed outline: at least three corners, counter-clockwise, sides
/// that never cross, an area worth having.
#[derive(Debug, Clone, PartialEq)]
pub struct Polygon {
    points: Vec<Vec2>,
    area: f32,
    /// Kept, not computed at every question: lookups ask for it all the time.
    bounds: Aabb,
}

impl Polygon {
    /// The smallest area (m²) an outline may enclose.
    pub const MIN_AREA: f32 = 0.2;
    /// The smallest plan (m²) of something that stands on the ground: a post.
    pub const MIN_PLAN: f32 = 1e-3;

    /// Cleans the points (repeated points, a repeated closing point, the
    /// direction) and checks that what is left is a real outline.
    pub fn new(points: impl IntoIterator<Item = Vec2>) -> Result<Self, ShapeError> {
        Self::larger_than(Self::MIN_AREA, points)
    }

    /// The same for the plan of something small: a post, a trunk, a step.
    /// An outline of the map that small is a mistake; a post is not.
    pub fn plan(points: impl IntoIterator<Item = Vec2>) -> Result<Self, ShapeError> {
        Self::larger_than(Self::MIN_PLAN, points)
    }

    fn larger_than(
        smallest: f32,
        points: impl IntoIterator<Item = Vec2>,
    ) -> Result<Self, ShapeError> {
        let mut points = distinct(points, true)?;
        if points.len() < 3 {
            return Err(ShapeError::TooFewPoints(points.len()));
        }
        let mut area = doubled_area(&points) * 0.5;
        if area < 0.0 {
            points.reverse();
            area = -area;
        }
        if area < smallest {
            return Err(ShapeError::TooSmall(area));
        }
        let count = points.len();
        for first in 0..count {
            for second in first + 2..count {
                // The last side touches the first one: not a crossing.
                if first == 0 && second == count - 1 {
                    continue;
                }
                if segments_cross(
                    points[first],
                    points[first + 1],
                    points[second],
                    points[(second + 1) % count],
                ) {
                    return Err(ShapeError::SelfIntersecting);
                }
            }
        }
        let bounds = Aabb::around(points.iter().copied()).ok_or(ShapeError::TooFewPoints(0))?;
        Ok(Self {
            points,
            area,
            bounds,
        })
    }

    /// A rectangle given its centre, the unit direction of its length and
    /// its half sizes.
    pub fn rectangle(
        centre: Vec2,
        along: Vec2,
        half_length: f32,
        half_width: f32,
    ) -> Result<Self, ShapeError> {
        let along = along.normalize_or(Vec2::X) * half_length;
        let across = Vec2::new(-along.y, along.x).normalize_or(Vec2::Y) * half_width;
        Self::new([
            centre - along - across,
            centre + along - across,
            centre + along + across,
            centre - along + across,
        ])
    }

    /// The corners, counter-clockwise, without repeating the first at the end.
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    /// The sides, each from one corner to the next. Walking along a side,
    /// the inside is on the left.
    pub fn edges(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let count = self.points.len();
        (0..count).map(move |index| (self.points[index], self.points[(index + 1) % count]))
    }

    /// The enclosed area in m².
    pub fn area(&self) -> f32 {
        self.area
    }

    /// The length of the outline in metres.
    pub fn perimeter(&self) -> f32 {
        self.edges().map(|(a, b)| a.distance(b)).sum()
    }

    /// The centre of gravity (it can fall outside a bent outline).
    pub fn centroid(&self) -> Vec2 {
        // Relative to the first corner: with coordinates of hundreds of
        // metres the plain formula loses the small numbers.
        let origin = self.points[0];
        let mut sum = Vec2::ZERO;
        for (a, b) in self.edges() {
            let (a, b) = (a - origin, b - origin);
            sum += (a + b) * a.perp_dot(b);
        }
        origin + sum / (6.0 * self.area)
    }

    /// The rectangle around the outline.
    pub fn bounds(&self) -> Aabb {
        self.bounds
    }

    /// Whether a point is inside the outline.
    pub fn contains(&self, point: Vec2) -> bool {
        let mut inside = false;
        for (a, b) in self.edges() {
            if (a.y > point.y) != (b.y > point.y)
                && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x)
            {
                inside = !inside;
            }
        }
        inside
    }

    /// Distance from a point to the nearest side.
    pub fn distance_to_edge(&self, point: Vec2) -> f32 {
        self.edges()
            .map(|(a, b)| distance_to_segment(point, a, b))
            .fold(f32::INFINITY, f32::min)
    }

    /// A point that is certainly inside (the centroid may not be).
    pub fn interior_point(&self) -> Vec2 {
        let centroid = self.centroid();
        if self.contains(centroid) {
            return centroid;
        }
        // Just inside the middle of the longest side.
        let (a, b) = self
            .edges()
            .max_by(|x, y| {
                x.0.distance_squared(x.1)
                    .total_cmp(&y.0.distance_squared(y.1))
            })
            .unwrap_or((self.points[0], self.points[1]));
        let inward = Vec2::new(-(b - a).y, (b - a).x).normalize_or(Vec2::Y);
        (a + b) * 0.5 + inward * 0.05
    }

    /// Where a line across the outline through a point enters and leaves it:
    /// its first and its last crossing from right to left, for who looks
    /// `along` (a unit direction). Nothing where the line misses it.
    pub fn crossed(&self, through: Vec2, along: Vec2) -> Option<(Vec2, Vec2)> {
        let across = along.perp();
        let mut ends: Option<(f32, f32)> = None;
        for (a, b) in self.edges() {
            let (before, after) = ((a - through).dot(along), (b - through).dot(along));
            // Half open: a corner on the line belongs to one of its two sides.
            if (before <= 0.0) == (after <= 0.0) {
                continue;
            }
            let at = (a.lerp(b, before / (before - after)) - through).dot(across);
            ends = Some(ends.map_or((at, at), |(low, high)| (low.min(at), high.max(at))));
        }
        ends.map(|(low, high)| (through + across * low, through + across * high))
    }

    /// The smallest rectangle, however turned, that contains the outline.
    pub fn oriented_box(&self) -> OrientedBox {
        let hull = convex_hull(&self.points);
        let mut best: Option<(f32, OrientedBox)> = None;
        for index in 0..hull.len() {
            let along = (hull[(index + 1) % hull.len()] - hull[index]).normalize_or_zero();
            if along == Vec2::ZERO {
                continue;
            }
            let across = Vec2::new(-along.y, along.x);
            let (mut low, mut high) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
            for point in &hull {
                let local = Vec2::new(point.dot(along), point.dot(across));
                low = low.min(local);
                high = high.max(local);
            }
            let size = high - low;
            let middle = (low + high) * 0.5;
            let centre = along * middle.x + across * middle.y;
            let candidate = if size.x >= size.y {
                OrientedBox {
                    centre,
                    axis: along,
                    half_length: size.x * 0.5,
                    half_width: size.y * 0.5,
                }
            } else {
                OrientedBox {
                    centre,
                    axis: across,
                    half_length: size.y * 0.5,
                    half_width: size.x * 0.5,
                }
            };
            if best
                .as_ref()
                .is_none_or(|(area, _)| size.x * size.y < *area)
            {
                best = Some((size.x * size.y, candidate));
            }
        }
        best.map_or(
            OrientedBox {
                centre: self.centroid(),
                axis: Vec2::X,
                half_length: 0.5,
                half_width: 0.5,
            },
            |(_, found)| found,
        )
    }
}

/// A rectangle turned any way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrientedBox {
    /// The middle.
    pub centre: Vec2,
    /// Unit direction of the longer side.
    pub axis: Vec2,
    /// Half of the longer side.
    pub half_length: f32,
    /// Half of the shorter side.
    pub half_width: f32,
}

impl OrientedBox {
    /// Unit direction of the shorter side (to the left of [`Self::axis`]).
    pub fn across(&self) -> Vec2 {
        Vec2::new(-self.axis.y, self.axis.x)
    }
}

/// Convex hull, counter-clockwise (Andrew's monotone chain).
fn convex_hull(points: &[Vec2]) -> Vec<Vec2> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut hull: Vec<Vec2> = Vec::with_capacity(sorted.len() + 1);
    for pass in 0..2 {
        let floor = hull.len() + 1;
        let walk: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 {
            Box::new(sorted.iter())
        } else {
            Box::new(sorted.iter().rev())
        };
        for point in walk {
            while hull.len() > floor
                && (hull[hull.len() - 1] - hull[hull.len() - 2])
                    .perp_dot(*point - hull[hull.len() - 2])
                    <= 0.0
            {
                hull.pop();
            }
            hull.push(*point);
        }
        hull.pop();
    }
    hull
}

/// An open line through at least two distinct points.
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline {
    points: Vec<Vec2>,
    length: f32,
    bounds: Aabb,
}

impl Polyline {
    /// Drops repeated points and checks that a line is left.
    pub fn new(points: impl IntoIterator<Item = Vec2>) -> Result<Self, ShapeError> {
        let points = distinct(points, false)?;
        if points.len() < 2 {
            return Err(ShapeError::TooFewPoints(points.len()));
        }
        let length = points
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
        let bounds = Aabb::around(points.iter().copied()).ok_or(ShapeError::TooFewPoints(0))?;
        Ok(Self {
            points,
            length,
            bounds,
        })
    }

    /// The points, in order.
    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    /// The pieces between consecutive points.
    pub fn segments(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        self.points.windows(2).map(|pair| (pair[0], pair[1]))
    }

    /// Total length in metres.
    pub fn length(&self) -> f32 {
        self.length
    }

    /// The rectangle around the line.
    pub fn bounds(&self) -> Aabb {
        self.bounds
    }

    /// Distance from a point to the line.
    pub fn distance_to(&self, point: Vec2) -> f32 {
        self.segments()
            .map(|(a, b)| distance_to_segment(point, a, b))
            .fold(f32::INFINITY, f32::min)
    }

    /// The point at a distance from the start (clamped to the line) and the
    /// unit direction of the line there.
    pub fn point_at(&self, distance: f32) -> (Vec2, Vec2) {
        let mut left = distance.clamp(0.0, self.length);
        let mut last = (self.points[0], Vec2::X);
        for (a, b) in self.segments() {
            let step = a.distance(b);
            let direction = (b - a) / step;
            if left <= step {
                return (a + direction * left, direction);
            }
            left -= step;
            last = (b, direction);
        }
        last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: f32) -> Polygon {
        Polygon::new([
            Vec2::ZERO,
            Vec2::new(size, 0.0),
            Vec2::splat(size),
            Vec2::new(0.0, size),
        ])
        .expect("a square")
    }

    #[test]
    fn an_outline_is_cleaned_and_made_counter_clockwise() {
        // Clockwise, with a doubled corner and the first point repeated at the end.
        let messy = Polygon::new([
            Vec2::ZERO,
            Vec2::new(0.0, 4.0),
            Vec2::new(0.0, 4.001),
            Vec2::new(4.0, 4.0),
            Vec2::new(4.0, 0.0),
            Vec2::ZERO,
        ])
        .expect("valid after cleaning");
        assert_eq!(messy.points().len(), 4);
        assert!((messy.area() - 16.0).abs() < 0.01);
        // Inside on the left of every side.
        let centre = messy.centroid();
        assert!(
            messy
                .edges()
                .all(|(a, b)| (b - a).perp_dot(centre - a) > 0.0)
        );
    }

    #[test]
    fn bad_outlines_are_refused_with_the_reason() {
        assert_eq!(
            Polygon::new([Vec2::ZERO, Vec2::X]),
            Err(ShapeError::TooFewPoints(2))
        );
        assert_eq!(
            Polygon::new([Vec2::ZERO, Vec2::new(f32::NAN, 1.0), Vec2::ONE]),
            Err(ShapeError::NotFinite)
        );
        assert!(matches!(
            Polygon::new([Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(2.0, 0.001)]),
            Err(ShapeError::TooSmall(_))
        ));
        // A bow tie.
        assert_eq!(
            Polygon::new([
                Vec2::ZERO,
                Vec2::new(6.0, 4.0),
                Vec2::new(6.0, 0.0),
                Vec2::new(0.0, 2.0)
            ]),
            Err(ShapeError::SelfIntersecting)
        );
    }

    #[test]
    fn inside_and_outside_are_told_apart_even_for_a_bent_outline() {
        // An L: the centroid of its bounding box is outside.
        let bent = Polygon::new([
            Vec2::ZERO,
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 2.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(2.0, 10.0),
            Vec2::new(0.0, 10.0),
        ])
        .expect("an L");
        assert!(bent.contains(Vec2::new(1.0, 9.0)) && bent.contains(Vec2::new(9.0, 1.0)));
        assert!(!bent.contains(Vec2::new(5.0, 5.0)) && !bent.contains(Vec2::new(-1.0, 1.0)));
        assert!(bent.contains(bent.interior_point()));
        assert!((bent.area() - 36.0).abs() < 1e-3);
        assert!((bent.distance_to_edge(Vec2::new(5.0, 5.0)) - 3.0).abs() < 1e-4);
    }

    #[test]
    fn the_centroid_is_exact_far_from_the_origin() {
        let far = Polygon::new(
            square(10.0)
                .points()
                .iter()
                .map(|point| *point + Vec2::new(900.0, -700.0)),
        )
        .expect("a square");
        assert!(
            far.centroid().distance(Vec2::new(905.0, -695.0)) < 0.01,
            "{}",
            far.centroid()
        );
    }

    #[test]
    fn the_oriented_box_follows_a_turned_rectangle() {
        let along = Vec2::new(3.0, 4.0) / 5.0;
        let turned = Polygon::rectangle(Vec2::new(7.0, -2.0), along, 6.0, 2.0).expect("valid");
        let found = turned.oriented_box();
        assert!(found.centre.distance(Vec2::new(7.0, -2.0)) < 1e-3);
        assert!((found.half_length - 6.0).abs() < 1e-3 && (found.half_width - 2.0).abs() < 1e-3);
        assert!(found.axis.dot(along).abs() > 0.999);
        assert!(found.across().dot(found.axis).abs() < 1e-6);
    }

    #[test]
    fn segments_and_rays_meet_where_expected() {
        let (a, b) = (Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0));
        assert!(segments_cross(
            Vec2::new(-1.0, 0.0),
            Vec2::new(1.0, 0.0),
            a,
            b
        ));
        assert!(
            !segments_cross(Vec2::new(-1.0, 0.0), Vec2::new(0.0, 0.0), a, b),
            "touching only"
        );
        assert!(!segments_cross(
            Vec2::new(-1.0, 2.0),
            Vec2::new(1.0, 2.0),
            a,
            b
        ));
        assert_eq!(
            ray_to_segment(Vec2::new(-3.0, 0.0), Vec2::X, a, b),
            Some(3.0)
        );
        assert_eq!(
            ray_to_segment(Vec2::new(3.0, 0.0), Vec2::X, a, b),
            None,
            "behind the ray"
        );
        assert!(
            (distance_to_segment(Vec2::new(2.0, 5.0), a, b) - (4.0 + 16.0_f32).sqrt()).abs() < 1e-5
        );
    }

    #[test]
    fn a_line_knows_its_length_and_its_points() {
        let line = Polyline::new([
            Vec2::ZERO,
            Vec2::new(3.0, 0.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(3.0, 4.0),
        ])
        .expect("a line");
        assert_eq!(line.points().len(), 3);
        assert!((line.length() - 7.0).abs() < 1e-6);
        let (point, direction) = line.point_at(5.0);
        assert!(point.distance(Vec2::new(3.0, 2.0)) < 1e-5 && direction.distance(Vec2::Y) < 1e-5);
        assert!((line.distance_to(Vec2::new(5.0, 2.0)) - 2.0).abs() < 1e-5);
        assert_eq!(
            Polyline::new([Vec2::ONE, Vec2::ONE]),
            Err(ShapeError::TooFewPoints(1))
        );
    }

    #[test]
    fn rectangles_grow_and_overlap() {
        let small = Aabb {
            min: Vec2::ZERO,
            max: Vec2::ONE,
        };
        let far = Aabb {
            min: Vec2::splat(3.0),
            max: Vec2::splat(4.0),
        };
        assert!(!small.overlaps(&far) && small.grown(2.5).overlaps(&far));
        assert_eq!(small.union(&far).size(), Vec2::splat(4.0));
        assert!(small.contains(Vec2::splat(0.5)) && !small.contains(Vec2::splat(1.5)));
        assert_eq!(Aabb::around(std::iter::empty()), None);
    }
}
