//! Smooth slabs of pale stone, laid one by one in the strips of a quay
//! ([`Quay`]): each of its own length, its own shade and its own piece of
//! the stone, a hair apart from the next, their joints never in line with
//! those of the course beside. Where a strip widens or climbs the slabs do.
//!
//! [`Quay`]: rimini_domain::quay::Quay

use glam::Vec2;
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::quay::Facet;
use rimini_domain::rng::DetRng;

use crate::mesh::{MeshBuffer, Surface, Tint, World, shade};

/// How wide a course is when a strip holds more than one, and how long a
/// slab: the shortest and the longest.
const COURSE: f32 = 0.55;
const LONG: (f32, f32) = (0.7, 1.55);
/// Half the width of a joint, and how deep it is.
const JOINT: (f32, f32) = (0.0035, 0.007);
/// How near to a joint of the course beside a joint may be.
const APART: f32 = 0.14;

/// A four-sided piece of a strip between two stations: the two corners of
/// the first, then of the second, each from the first line to the last.
#[derive(Clone, Copy)]
pub(super) struct Piece([(Vec2, f32); 4]);

impl Piece {
    /// The two facets of a strip between two stations as one piece; nothing
    /// if they are not two of the same.
    pub(super) fn of(first: &Facet, second: &Facet) -> Option<Self> {
        let ([a, b, c], [d, e, f]) = (first.corners(), second.corners());
        (a.0 == d.0 && c.0 == e.0 && first.laid() == second.laid()).then_some(Self([a, f, b, c]))
    }

    /// The place at some part of its length and of its width.
    fn at(&self, along: f32, across: f32) -> (Vec2, f32) {
        let [a, d, b, c] = self.0;
        let mix =
            |p: (Vec2, f32), q: (Vec2, f32), t: f32| (p.0.lerp(q.0, t), p.1 + (q.1 - p.1) * t);
        mix(mix(a, b, along), mix(d, c, along), across)
    }

    /// How long it is and how wide, in the middle.
    fn size(&self) -> (f32, f32) {
        let span = |p: (f32, f32), q: (f32, f32)| self.at(p.0, p.1).0.distance(self.at(q.0, q.1).0);
        (span((0.0, 0.5), (1.0, 0.5)), span((0.5, 0.0), (0.5, 1.0)))
    }
}

/// Lays a piece of a strip.
pub(super) fn lay(piece: &Piece, tint: Tint, world: &mut World) {
    let (long, wide) = piece.size();
    if long < 0.05 || wide < 0.05 {
        return;
    }
    let start = piece.at(0.0, 0.0).0;
    let seed = u64::from(start.x.to_bits()) << 32 | u64::from(start.y.to_bits());
    let mut rng = DetRng::new(seed ^ 0xF1A6);
    let courses = (wide / COURSE).round().max(1.0);
    let middle = piece.at(0.5, 0.5).0;
    let mesh = world
        .chunk_at(middle)
        .made_of(Surface::Marble, Matter::Paving);
    // What one sees in the joints.
    let bed = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    quad(mesh, piece, bed, JOINT.1, (shade(tint, 0.26), Vec2::ZERO));
    let mut before: Vec<f32> = Vec::new();
    let mut course = 0.0;
    while course < courses {
        let (near, far) = (course / courses, (course + 1.0) / courses);
        course += 1.0;
        let mut joints = Vec::new();
        let mut at = 0.0;
        while at < long {
            let mut next = at + rng.range(LONG.0, LONG.1);
            for _ in 0..5 {
                if before.iter().all(|joint| (joint - next).abs() > APART) {
                    break;
                }
                next = at + rng.range(LONG.0, LONG.1);
            }
            let end = if long - next < LONG.0 * 0.6 {
                long
            } else {
                next
            };
            let gap = (JOINT.0 / long, JOINT.0 / wide);
            let (from, to) = (at / long + gap.0, end / long - gap.0);
            let (low, high) = (near + gap.1, far - gap.1);
            let light = 0.93 + 0.12 * rng.unit() - if rng.unit() < 0.08 { 0.1 } else { 0.0 };
            let warm = rng.range(0.955, 1.02);
            let [r, g, b, a] = shade(tint, light);
            let own = [r, g * (0.5 + 0.5 * warm), b * warm, a];
            let place = Vec2::new(rng.unit(), rng.unit());
            let corners = [(from, low), (to, low), (to, high), (from, high)];
            quad(mesh, piece, corners, 0.0, (own, place));
            joints.push(end);
            at = end;
        }
        before = joints;
    }
}

/// A slab, or what lies under all of them: `down` metres lower.
fn quad(
    mesh: &mut MeshBuffer,
    piece: &Piece,
    corners: [(f32, f32); 4],
    down: f32,
    (tint, place): (Tint, Vec2),
) {
    let (long, wide) = piece.size();
    let tile = Surface::Marble.tile_metres();
    let mut points = corners.map(|(along, across)| {
        let (at, height) = piece.at(along, across);
        let uv = place + Vec2::new(along * long, across * wide) / tile;
        (to_world(at, height - down), uv)
    });
    // Whichever way the strip runs, it is looked at from above.
    let normal = (points[1].0 - points[0].0).cross(points[2].0 - points[0].0);
    if normal.y < 0.0 {
        points.reverse();
    }
    mesh.quad(
        points.map(|point| point.0),
        points.map(|point| point.1),
        tint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(wide: f32) -> Piece {
        let at = |x: f32, y: f32| (Vec2::new(x, y), 3.0 + x * 0.01);
        Piece([at(0.0, 0.0), at(0.0, wide), at(9.0, 0.0), at(9.0, wide)])
    }

    #[test]
    fn a_strip_is_covered_by_slabs_that_climb_with_it_and_are_not_alike() {
        let mut world = World::default();
        lay(&piece(1.7), [0.8, 0.8, 0.8, 1.0], &mut world);
        let (_, chunk) = world.chunks().next().expect("laid");
        let (_, mesh) = chunk.surfaces().next().expect("stone");
        assert!(mesh.normals.iter().all(|normal| normal[1] > 0.99));
        let quads = mesh.triangle_count() / 2;
        assert!((18..45).contains(&quads), "{quads}");
        let area: f32 = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .skip(2)
            .map(|three| {
                let [a, b, c] = three.map(|at| glam::Vec3::from(mesh.positions[at as usize]));
                (b - a).cross(c - a).length() * 0.5
            })
            .sum();
        assert!((14.6..15.3).contains(&area), "{area}");
        let shades: std::collections::BTreeSet<u32> = mesh
            .colours
            .iter()
            .map(|colour| colour[0].to_bits())
            .collect();
        assert!(shades.len() > 12);
    }

    #[test]
    fn a_narrow_band_is_one_course() {
        let mut world = World::default();
        lay(&piece(0.4), [0.8, 0.8, 0.8, 1.0], &mut world);
        let (_, chunk) = world.chunks().next().expect("laid");
        let (_, mesh) = chunk.surfaces().next().expect("stone");
        assert!((6..15).contains(&(mesh.triangle_count() / 2)));
    }
}
