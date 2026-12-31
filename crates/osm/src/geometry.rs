//! Plane geometry the import needs: cutting at the edge of the map, closing
//! rings out of pieces, opening gaps in walls.

use glam::Vec2;
use rimini_domain::shape::Aabb;

/// The part of a segment inside a window, as the two fractions of its length
/// where it enters and leaves.
fn inside_span(a: Vec2, b: Vec2, window: Aabb) -> Option<(f32, f32)> {
    let delta = b - a;
    let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
    let edges = [
        (-delta.x, a.x - window.min.x),
        (delta.x, window.max.x - a.x),
        (-delta.y, a.y - window.min.y),
        (delta.y, window.max.y - a.y),
    ];
    for (push, room) in edges {
        if push == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else {
            let at = room / push;
            if push < 0.0 {
                enter = enter.max(at);
            } else {
                leave = leave.min(at);
            }
        }
    }
    (enter <= leave).then_some((enter, leave))
}

/// The pieces of a line that fall inside a window.
pub(crate) fn clip_line(points: &[Vec2], window: Aabb) -> Vec<Vec<Vec2>> {
    let mut pieces: Vec<Vec<Vec2>> = Vec::new();
    let mut open = false;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let Some((enter, leave)) = inside_span(a, b, window) else {
            open = false;
            continue;
        };
        let (from, to) = (a.lerp(b, enter), a.lerp(b, leave));
        match pieces.last_mut() {
            Some(piece) if open && enter == 0.0 => piece.push(to),
            _ => pieces.push(vec![from, to]),
        }
        open = leave == 1.0;
    }
    pieces.retain(|piece| piece.len() >= 2 && piece.first() != piece.last());
    pieces
}

/// The part of a ring that falls inside a window (Sutherland–Hodgman).
pub(crate) fn clip_ring(points: &[Vec2], window: Aabb) -> Vec<Vec2> {
    // Each edge of the window: a point is kept when `side` is not negative.
    type Side = fn(Vec2, Aabb) -> f32;
    let sides: [Side; 4] = [
        |p, w| p.x - w.min.x,
        |p, w| w.max.x - p.x,
        |p, w| p.y - w.min.y,
        |p, w| w.max.y - p.y,
    ];
    let mut ring = points.to_vec();
    for side in sides {
        let mut kept = Vec::with_capacity(ring.len() + 4);
        for index in 0..ring.len() {
            let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
            let (da, db) = (side(a, window), side(b, window));
            if da >= 0.0 {
                kept.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                kept.push(a.lerp(b, da / (da - db)));
            }
        }
        ring = kept;
        if ring.len() < 3 {
            return Vec::new();
        }
    }
    ring
}

/// Twice the signed area: positive when the ring turns anticlockwise.
fn doubled_area(ring: &[Vec2]) -> f32 {
    (0..ring.len())
        .map(|index| ring[index].perp_dot(ring[(index + 1) % ring.len()]))
        .sum()
}

/// The area a ring encloses.
pub(crate) fn area(ring: &[Vec2]) -> f32 {
    doubled_area(ring).abs() * 0.5
}

/// Whether a point is inside a ring (crossing rule).
pub(crate) fn inside(ring: &[Vec2], point: Vec2) -> bool {
    let mut inside = false;
    for index in 0..ring.len() {
        let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x)
        {
            inside = !inside;
        }
    }
    inside
}

/// The middle of a ring, weighted by area (of its points, if it has no area).
pub(crate) fn centroid(ring: &[Vec2]) -> Vec2 {
    let doubled = doubled_area(ring);
    if doubled.abs() < 1e-4 {
        return ring.iter().sum::<Vec2>() / ring.len().max(1) as f32;
    }
    let mut sum = Vec2::ZERO;
    for index in 0..ring.len() {
        let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
        sum += (a + b) * a.perp_dot(b);
    }
    sum / (3.0 * doubled)
}

/// Joins pieces end to end into closed rings. The closing point is not
/// repeated. Pieces that never close are counted and left out.
pub(crate) fn stitch<P: Copy + PartialEq>(mut pieces: Vec<Vec<P>>) -> (Vec<Vec<P>>, usize) {
    let mut rings = Vec::new();
    let mut unclosed = 0;
    pieces.retain(|piece| piece.len() >= 2);
    while let Some(mut ring) = pieces.pop() {
        loop {
            if ring.len() >= 4 && ring.first() == ring.last() {
                ring.pop();
                rings.push(ring);
                break;
            }
            let Some(end) = ring.last().copied() else {
                break;
            };
            let next = pieces
                .iter()
                .position(|piece| piece.first() == Some(&end) || piece.last() == Some(&end));
            let Some(next) = next else {
                unclosed += 1;
                break;
            };
            let mut piece = pieces.swap_remove(next);
            if piece.first() != Some(&end) {
                piece.reverse();
            }
            ring.extend(piece.into_iter().skip(1));
        }
    }
    (rings, unclosed)
}

/// Opens gaps in a line: `gaps` are (distance along the line, width).
/// Returns what is left, piece by piece.
pub(crate) fn open_gaps(points: &[Vec2], gaps: &[(f32, f32)]) -> Vec<Vec<Vec2>> {
    /// A stump of wall shorter than this is not worth keeping.
    const SHORTEST: f32 = 0.6;
    // Whole as somebody drew it, however short: a planter, a pillar.
    if gaps.is_empty() {
        return vec![points.to_vec()];
    }
    let total: f32 = points
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    // The stretches to keep, as (from, to) along the line.
    let mut cuts: Vec<(f32, f32)> = gaps
        .iter()
        .map(|(at, width)| (at - width * 0.5, at + width * 0.5))
        .collect();
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut keep = Vec::new();
    let mut from = 0.0;
    for (start, end) in cuts {
        if start - from >= SHORTEST {
            keep.push((from, start));
        }
        from = from.max(end);
    }
    if total - from >= SHORTEST {
        keep.push((from, total));
    }

    let mut pieces = Vec::new();
    for (start, end) in keep {
        let mut piece = Vec::new();
        let mut walked = 0.0;
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let length = a.distance(b);
            let (near, far) = (walked, walked + length);
            walked = far;
            if length <= 0.0 || far <= start || near >= end {
                continue;
            }
            let at = |distance: f32| a.lerp(b, ((distance - near) / length).clamp(0.0, 1.0));
            if piece.is_empty() {
                piece.push(at(start.max(near)));
            }
            piece.push(at(end.min(far)));
        }
        if piece.len() >= 2 {
            pieces.push(piece);
        }
    }
    pieces
}

/// Where a line crosses another, as distances along the first.
pub(crate) fn crossings(line: &[Vec2], other: &[Vec2]) -> Vec<f32> {
    let mut found = Vec::new();
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let step = b - a;
        for cross in other.windows(2) {
            let (c, d) = (cross[0], cross[1]);
            let other_step = d - c;
            let denominator = step.perp_dot(other_step);
            if denominator.abs() < 1e-9 {
                continue;
            }
            let along = (c - a).perp_dot(other_step) / denominator;
            let across = (c - a).perp_dot(step) / denominator;
            if (0.0..=1.0).contains(&along) && (0.0..=1.0).contains(&across) {
                found.push(walked + along * step.length());
            }
        }
        walked += step.length();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Aabb {
        Aabb {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(10.0, 10.0),
        }
    }

    #[test]
    fn a_line_is_cut_where_it_leaves_the_map() {
        // In, out through the right edge, back in from the top.
        let line = [
            Vec2::new(2.0, 5.0),
            Vec2::new(8.0, 5.0),
            Vec2::new(14.0, 5.0),
            Vec2::new(14.0, 14.0),
            Vec2::new(5.0, 14.0),
            Vec2::new(5.0, 8.0),
        ];
        let pieces = clip_line(&line, window());
        assert_eq!(pieces.len(), 2);
        assert_eq!(
            pieces[0],
            vec![
                Vec2::new(2.0, 5.0),
                Vec2::new(8.0, 5.0),
                Vec2::new(10.0, 5.0)
            ]
        );
        assert_eq!(pieces[1], vec![Vec2::new(5.0, 10.0), Vec2::new(5.0, 8.0)]);
        // Entirely outside: nothing. Entirely inside: itself.
        assert_eq!(
            clip_line(&[Vec2::new(20.0, 0.0), Vec2::new(30.0, 5.0)], window()),
            [] as [Vec<Vec2>; 0]
        );
        let inside = [
            Vec2::new(1.0, 1.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(3.0, 1.0),
        ];
        assert_eq!(clip_line(&inside, window()), vec![inside.to_vec()]);
    }

    #[test]
    fn a_ring_is_cut_to_the_map() {
        let square = [
            Vec2::new(5.0, 5.0),
            Vec2::new(15.0, 5.0),
            Vec2::new(15.0, 15.0),
            Vec2::new(5.0, 15.0),
        ];
        let cut = clip_ring(&square, window());
        assert!((area(&cut) - 25.0).abs() < 1e-4);
        assert_eq!(
            clip_ring(
                &[
                    Vec2::new(20.0, 20.0),
                    Vec2::new(30.0, 20.0),
                    Vec2::new(30.0, 30.0)
                ],
                window()
            ),
            [] as [Vec2; 0]
        );
        let inside = [
            Vec2::new(1.0, 1.0),
            Vec2::new(4.0, 1.0),
            Vec2::new(4.0, 4.0),
        ];
        assert_eq!(clip_ring(&inside, window()), inside.to_vec());
    }

    #[test]
    fn middles_and_insides() {
        let square = [
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(0.0, 4.0),
        ];
        assert_eq!(centroid(&square), Vec2::new(2.0, 2.0));
        assert!(inside(&square, Vec2::new(1.0, 3.0)));
        assert!(!inside(&square, Vec2::new(5.0, 3.0)));
        // A ring with no area still has a middle.
        assert_eq!(
            centroid(&[Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0)]),
            Vec2::new(1.0, 0.0)
        );
    }

    #[test]
    fn pieces_are_joined_into_rings_whatever_their_direction() {
        // A square in three pieces, one backwards; a ring already closed; a stray piece.
        let pieces = vec![
            vec![1, 2, 3],
            vec![1, 4],
            vec![3, 4],
            vec![10, 11, 12, 10],
            vec![20, 21],
        ];
        let (mut rings, unclosed) = stitch(pieces);
        rings.sort_by_key(Vec::len);
        assert_eq!(unclosed, 1);
        assert_eq!(rings.len(), 2);
        assert_eq!(rings[0], vec![10, 11, 12]);
        assert_eq!(rings[1].len(), 4);
        let mut corners = rings[1].clone();
        corners.sort_unstable();
        assert_eq!(corners, vec![1, 2, 3, 4]);
    }

    #[test]
    fn gaps_are_opened_where_asked() {
        let wall = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
        ];
        let pieces = open_gaps(&wall, &[(5.0, 2.0), (15.0, 4.0)]);
        assert_eq!(pieces.len(), 3);
        assert_eq!(pieces[0], vec![Vec2::new(0.0, 0.0), Vec2::new(4.0, 0.0)]);
        assert_eq!(
            pieces[1],
            vec![
                Vec2::new(6.0, 0.0),
                Vec2::new(10.0, 0.0),
                Vec2::new(10.0, 3.0)
            ]
        );
        assert_eq!(pieces[2], vec![Vec2::new(10.0, 7.0), Vec2::new(10.0, 10.0)]);
        // No gaps: the wall stays whole. A gap at the end leaves no stump.
        assert_eq!(open_gaps(&wall, &[]), vec![wall.to_vec()]);
        // A planter is no stump: nobody cut it.
        let planter = [Vec2::ZERO, Vec2::new(0.4, 0.0)];
        assert_eq!(open_gaps(&planter, &[]), vec![planter.to_vec()]);
        assert_eq!(open_gaps(&planter, &[(0.0, 0.2)]).len(), 0);
        assert_eq!(open_gaps(&wall, &[(19.8, 1.0)]).len(), 1);
        assert_eq!(open_gaps(&wall, &[(10.0, 30.0)]).len(), 0);
    }

    #[test]
    fn crossings_are_found_along_the_first_line() {
        let wall = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
        ];
        let street = [
            Vec2::new(3.0, -5.0),
            Vec2::new(3.0, 5.0),
            Vec2::new(15.0, 5.0),
        ];
        let found = crossings(&wall, &street);
        assert_eq!(found.len(), 2);
        assert!((found[0] - 3.0).abs() < 1e-5);
        assert!((found[1] - 15.0).abs() < 1e-5);
        assert_eq!(
            crossings(&wall, &[Vec2::new(0.0, 1.0), Vec2::new(9.0, 1.0)]),
            [] as [f32; 0]
        );
    }
}
