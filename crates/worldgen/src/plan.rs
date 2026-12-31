//! Cutting, joining, growing and triangulating outlines on the plan.
//!
//! A thin layer over `i_overlay` / `i_triangle`, which do the hard part with
//! integer arithmetic: real footprints are full of almost-parallel sides and
//! almost-touching corners, and naive floating-point code falls over them.

use glam::Vec2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::stroke::offset::StrokeOffset;
use i_overlay::mesh::float::style::{LineCap, LineJoin, OutlineStyle, StrokeStyle};
use i_triangle::float::triangulatable::Triangulatable;
use i_triangle::float::uniform::UniformTriangulatable;
use rimini_domain::shape::Polygon;

/// A closed ring of points.
pub type Ring = Vec<[f32; 2]>;
/// An outline with its holes: the first ring is the outside
/// (counter-clockwise), the others are holes (clockwise).
pub type Region = Vec<Ring>;

/// Sharpest corner (radians) that still gets a pointed join when growing.
const SHARPEST_MITER: f32 = 0.35;
/// The same for the edge of a roof: over a corner sharper than this the
/// tiles would go on for metres past the walls, in the middle of the air.
const SHARPEST_EAVES: f32 = 0.9;

/// The ring of a polygon, counter-clockwise.
pub fn ring_of(polygon: &Polygon) -> Ring {
    polygon.points().iter().map(Vec2::to_array).collect()
}

/// A polygon with holes as a region.
pub fn region_of(outline: &Polygon, holes: &[Polygon]) -> Region {
    let mut region = vec![ring_of(outline)];
    region.extend(holes.iter().map(|hole| {
        let mut ring = ring_of(hole);
        ring.reverse();
        ring
    }));
    region
}

/// Everything covered by at least one of the regions.
pub fn union(regions: &[Region]) -> Vec<Region> {
    if regions.is_empty() {
        return Vec::new();
    }
    let nothing: Vec<Region> = Vec::new();
    regions
        .to_vec()
        .overlay(&nothing, OverlayRule::Subject, FillRule::NonZero)
}

/// What is left of `from` after removing `cut`.
pub fn difference(from: &[Region], cut: &[Region]) -> Vec<Region> {
    if from.is_empty() || cut.is_empty() {
        return from.to_vec();
    }
    from.to_vec()
        .overlay(&cut.to_vec(), OverlayRule::Difference, FillRule::NonZero)
}

/// The part of `a` that is also in `b`.
pub fn intersection(a: &[Region], b: &[Region]) -> Vec<Region> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    a.to_vec()
        .overlay(&b.to_vec(), OverlayRule::Intersect, FillRule::NonZero)
}

/// The regions grown by `distance` metres (shrunk if negative), with
/// pointed corners. Shrinking can split a region in several or make it
/// vanish.
pub fn grown(regions: &[Region], distance: f32) -> Vec<Region> {
    if regions.is_empty() || distance == 0.0 {
        return regions.to_vec();
    }
    let style = OutlineStyle::new(distance).line_join(LineJoin::Miter(SHARPEST_MITER));
    regions.to_vec().outline(&style)
}

/// The regions with an overhang all around, as the edge of a roof goes past
/// the walls: pointed corners, but for those as sharp as a blade, cut off.
pub fn overhung(regions: &[Region], distance: f32) -> Vec<Region> {
    if regions.is_empty() || distance <= 0.0 {
        return regions.to_vec();
    }
    let style = OutlineStyle::new(distance).line_join(LineJoin::Miter(SHARPEST_EAVES));
    regions.to_vec().outline(&style)
}

/// The band `width` metres wide along a line, with rounded bends and ends.
pub fn band(line: &[Vec2], width: f32) -> Vec<Region> {
    if line.len() < 2 || width <= 0.0 {
        return Vec::new();
    }
    let path: Ring = line.iter().map(Vec2::to_array).collect();
    let style = StrokeStyle::new(width)
        .line_join(LineJoin::Round(0.5))
        .start_cap(LineCap::Round(0.5))
        .end_cap(LineCap::Round(0.5));
    path.stroke(style, false)
}

/// Triangles covering the regions: corner points and indices, three per
/// triangle, counter-clockwise.
pub fn triangles(regions: &[Region]) -> (Vec<Vec2>, Vec<u32>) {
    if regions.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mesh = regions.to_vec().triangulate().to_triangulation::<u32>();
    (
        mesh.points.into_iter().map(Vec2::from_array).collect(),
        mesh.indices,
    )
}

/// Triangles covering the regions, none much larger than `side` metres
/// across: corners every `side` metres inside and along the edges, so that
/// something can change from corner to corner (a colour, one day a height).
/// Counter-clockwise, like [`triangles`].
pub fn fine_triangles(regions: &[Region], side: f32) -> (Vec<Vec2>, Vec<u32>) {
    let (mut points, mut indices) = (Vec::new(), Vec::new());
    for region in regions {
        let mesh = region.uniform_triangulate(side).to_triangulation::<u32>();
        let first = points.len() as u32;
        points.extend(mesh.points.into_iter().map(Vec2::from_array));
        indices.extend(mesh.indices.into_iter().map(|index| index + first));
    }
    (points, indices)
}

/// Area of a ring: positive when counter-clockwise.
pub fn signed_area(ring: &[[f32; 2]]) -> f32 {
    let mut doubled = 0.0;
    for (index, point) in ring.iter().enumerate() {
        let next = ring[(index + 1) % ring.len()];
        doubled += point[0] * next[1] - point[1] * next[0];
    }
    doubled * 0.5
}

/// Total area of some regions (holes count as negative).
pub fn area(regions: &[Region]) -> f32 {
    regions.iter().flatten().map(|ring| signed_area(ring)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f32, y: f32, size: f32) -> Region {
        vec![vec![
            [x, y],
            [x + size, y],
            [x + size, y + size],
            [x, y + size],
        ]]
    }

    #[test]
    fn fine_triangles_are_small_cover_the_same_ground_and_look_up() {
        // A long street with a hole in it (a stripe of paint), and a square.
        let street: Region = vec![
            vec![[0.0, 0.0], [61.0, 0.0], [61.0, 7.0], [0.0, 7.0]],
            vec![[20.0, 3.0], [20.0, 3.5], [23.0, 3.5], [23.0, 3.0]],
        ];
        let square: Region = vec![vec![[0.0, 10.0], [61.0, 10.0], [61.0, 43.0], [0.0, 43.0]]];
        let regions = [street, square];
        let (points, indices) = fine_triangles(&regions, 5.0);
        let mut covered = 0.0;
        for [a, b, c] in indices.as_chunks::<3>().0 {
            let [a, b, c] = [a, b, c].map(|index| points[*index as usize]);
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            assert!(longest <= 5.0 * 1.6, "a side of {longest} m");
            // Counter-clockwise: seen from above, it looks up.
            let doubled = (b - a).perp_dot(c - a);
            assert!(doubled >= 0.0);
            covered += doubled * 0.5;
        }
        assert!((covered - area(&regions)).abs() < 0.5, "{covered} m²");
        // Far fewer triangles than cutting every long side in two again and again would give.
        let count = indices.len() / 3;
        assert!((150..700).contains(&count), "{count} triangles");
        // The same ground, the same triangles.
        assert_eq!(fine_triangles(&regions, 5.0), (points, indices));
    }

    #[test]
    fn regions_are_joined_cut_and_intersected() {
        let (a, b) = (square(0.0, 0.0, 4.0), square(2.0, 2.0, 4.0));
        let joined = union(&[a.clone(), b.clone()]);
        assert_eq!(joined.len(), 1);
        assert!((area(&joined) - 28.0).abs() < 0.01, "{}", area(&joined));
        assert!(
            (area(&difference(
                std::slice::from_ref(&a),
                std::slice::from_ref(&b)
            )) - 12.0)
                .abs()
                < 0.01
        );
        assert!((area(&intersection(std::slice::from_ref(&a), &[b])) - 4.0).abs() < 0.01);
        // A hole stays a hole, wound the other way.
        let ring = difference(&[square(0.0, 0.0, 10.0)], &[square(3.0, 3.0, 4.0)]);
        assert_eq!(ring[0].len(), 2);
        assert!(signed_area(&ring[0][0]) > 0.0 && signed_area(&ring[0][1]) < 0.0);
        assert!((area(&ring) - 84.0).abs() < 0.01);
        assert!(union(&[]).is_empty() && difference(std::slice::from_ref(&a), &[]) == vec![a]);
    }

    #[test]
    fn growing_keeps_corners_pointed_and_shrinking_can_empty_or_split() {
        let grown_square = grown(&[square(0.0, 0.0, 4.0)], 1.0);
        assert!(
            (area(&grown_square) - 36.0).abs() < 0.05,
            "{}",
            area(&grown_square)
        );
        let shrunk = grown(&[square(0.0, 0.0, 4.0)], -1.0);
        assert!((area(&shrunk) - 4.0).abs() < 0.05, "{}", area(&shrunk));
        assert_eq!(
            grown(&[square(0.0, 0.0, 4.0)], -2.5),
            [] as [Vec<Vec<[f32; 2]>>; 0]
        );
        // A dumb-bell: two rooms joined by a corridor 1 m wide.
        let dumb_bell: Region = vec![vec![
            [0.0, 0.0],
            [6.0, 0.0],
            [6.0, 2.5],
            [10.0, 2.5],
            [10.0, 0.0],
            [16.0, 0.0],
            [16.0, 6.0],
            [10.0, 6.0],
            [10.0, 3.5],
            [6.0, 3.5],
            [6.0, 6.0],
            [0.0, 6.0],
        ]];
        assert_eq!(grown(&[dumb_bell], -1.0).len(), 2);
    }

    #[test]
    fn an_overhang_has_square_corners_and_no_blades() {
        let around = area(&overhung(&[square(0.0, 0.0, 4.0)], 0.5));
        assert!((around - 25.0).abs() < 1e-2, "{around}");
        // A sliver of a house, eight metres long, that ends in a point of
        // twenty-two degrees: the roof goes a step past it, not metres.
        let blade: Region = vec![vec![[0.0, 0.0], [8.0, 0.0], [8.0, 3.2]]];
        let tip = |regions: &[Region]| {
            let corners = regions.iter().flatten().flatten();
            corners
                .map(|corner| corner[0])
                .fold(f32::INFINITY, f32::min)
        };
        assert!(tip(&grown(std::slice::from_ref(&blade), 0.45)) < -2.0);
        let past = tip(&overhung(&[blade], 0.45));
        assert!(past > -1.1, "{past}");
    }

    #[test]
    fn a_band_follows_its_line() {
        let street = band(
            &[Vec2::ZERO, Vec2::new(20.0, 0.0), Vec2::new(20.0, 20.0)],
            6.0,
        );
        assert_eq!(street.len(), 1);
        // Two stretches of 20 x 6 m, sharing the bend, plus the round ends.
        let covered = area(&street);
        assert!(covered > 230.0 && covered < 275.0, "{covered}");
        assert_eq!(band(&[Vec2::ZERO], 6.0), [] as [Vec<Vec<[f32; 2]>>; 0]);
    }

    #[test]
    fn triangles_cover_exactly_the_region() {
        let ring = difference(&[square(0.0, 0.0, 10.0)], &[square(3.0, 3.0, 4.0)]);
        let (points, indices) = triangles(&ring);
        assert!(indices.len() >= 24 && indices.len() % 3 == 0);
        let mut covered = 0.0;
        for corner in indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|i| points[corner[i] as usize]);
            let doubled = (b - a).perp_dot(c - a);
            assert!(doubled > 0.0, "counter-clockwise");
            covered += doubled * 0.5;
            // No triangle fills the hole.
            let middle = (a + b + c) / 3.0;
            assert!(!(middle.x > 3.0 && middle.x < 7.0 && middle.y > 3.0 && middle.y < 7.0));
        }
        assert!((covered - 84.0).abs() < 0.01, "{covered}");
    }
}
