use glam::{Vec2, Vec3};
use rimini_domain::basilica::{Basilica, example};
use rimini_domain::math::to_plan;

use super::build;
use crate::mesh::{Chunk, MeshBuffer, Surface};

fn built(seed: u64) -> (Basilica, Chunk) {
    let church = Basilica::new(example()).expect("a church");
    let mut chunk = Chunk::default();
    build(&church, seed, &mut chunk);
    (church, chunk)
}

/// The corners of a mesh in the plan of the church and their heights.
fn corners<'a>(church: &'a Basilica, mesh: &'a MeshBuffer) -> impl Iterator<Item = Vec3> + 'a {
    let foot = church.at((0.0, 0.0));
    let (x, z) = (church.along(), church.measures().towards);
    mesh.positions.iter().map(move |&point| {
        let point = Vec3::from_array(point);
        let from = to_plan(point) - foot;
        Vec3::new(from.dot(x), point.y, from.dot(z))
    })
}

#[test]
fn it_stands_where_it_was_measured_and_is_as_high() {
    let (church, chunk) = built(7);
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (_, mesh) in chunk.surfaces() {
        for corner in corners(&church, mesh) {
            (low, high) = (low.min(corner), high.max(corner));
        }
    }
    // As wide as its cornice, as long as from the plinth to the apse.
    assert!(
        (high.x - 15.9).abs() < 0.15 && (low.x + 15.9).abs() < 0.15,
        "{low} {high}"
    );
    assert!((0.8..1.3).contains(&high.z), "{high}");
    assert!((-69.6..-68.6).contains(&low.z), "{low}");
    // The cross of the bell tower.
    assert!((high.y - 42.5).abs() < 0.1, "{high}");
}

#[test]
fn it_costs_what_was_reckoned_and_comes_out_the_same_twice() {
    let (_, chunk) = built(7);
    let count = chunk.triangle_count();
    assert!((40_000..110_000).contains(&count), "{count} triangles");
    let (_, again) = built(7);
    let same = chunk.surfaces().zip(again.surfaces()).all(|(a, b)| a == b);
    assert!(same);
    let (_, other) = built(8);
    assert!(chunk.surfaces().zip(other.surfaces()).any(|(a, b)| a != b));
}

#[test]
fn every_corner_is_a_number_and_every_face_has_a_side() {
    let (_, chunk) = built(3);
    for (surface, mesh) in chunk.surfaces() {
        let whole = mesh.positions.iter().flatten().all(|n| n.is_finite());
        assert!(
            whole && mesh.uvs.iter().flatten().all(|n| n.is_finite()),
            "{surface:?}"
        );
        assert!(
            crate::turned::tests::wound_like_its_normals(mesh),
            "{surface:?}"
        );
    }
}

/// Whether a line from one point to another meets a face that looks back.
fn meets(chunk: &Chunk, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    chunk.surfaces().any(|(_, mesh)| {
        mesh.indices.as_chunks::<3>().0.iter().any(|three| {
            let [a, b, c] = [three[0], three[1], three[2]]
                .map(|at| Vec3::from_array(mesh.positions[at as usize]));
            let normal = (b - a).cross(c - a);
            let facing = normal.dot(way);
            if facing >= -1e-9 {
                return false;
            }
            let part = normal.dot(a - from) / facing;
            let point = from + way * part;
            (0.0..=1.0).contains(&part)
                && [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|(p, q)| (*q - *p).cross(point - *p).dot(normal) >= -1e-7)
        })
    })
}

#[test]
fn from_the_square_one_never_looks_through_the_front() {
    let (church, chunk) = built(5);
    let at = |x: f32, y: f32, z: f32| {
        let plan: Vec2 = church.at((x, z));
        Vec3::new(plan.x, y, -plan.y)
    };
    let mut x: f32 = -15.0;
    while x < 15.1 {
        let mut y = 0.2;
        while y < 15.0 {
            assert!(meets(&chunk, at(x, y, 6.0), at(x, y, -4.0)), "{x} {y}");
            y += 0.43;
        }
        x += 0.37;
    }
}

#[test]
fn the_flanks_are_open_between_the_piers_down_to_the_old_wall() {
    let (church, chunk) = built(5);
    let at = |x: f32, y: f32, z: f32| {
        let plan: Vec2 = church.at((x, z));
        Vec3::new(plan.x, y, -plan.y)
    };
    let half = church.measures().shell.half;
    for hand in [-1.0, 1.0] {
        for (from, to) in church.openings() {
            let z = -f32::midpoint(from, to);
            // Nothing where the marble would be, brick further in.
            let through = (at(20.0 * hand, 6.0, z), at((half - 1.0) * hand, 6.0, z));
            assert!(!meets(&chunk, through.0, through.1), "{hand} {z}");
            assert!(
                meets(&chunk, through.0, at(12.0 * hand, 6.0, z)),
                "{hand} {z}"
            );
        }
        for z in [-1.7, -7.8, -13.0, -40.5] {
            let into = (at(20.0 * hand, 6.0, z), at((half - 0.2) * hand, 6.0, z));
            assert!(meets(&chunk, into.0, into.1), "a pier at {z}");
        }
    }
}

#[test]
fn no_blocks_are_as_many_as_a_picture_would_repeat() {
    let (_, chunk) = built(7);
    let marble = chunk
        .surfaces()
        .find(|(surface, _)| *surface == Surface::Marble)
        .map(|(_, mesh)| mesh)
        .expect("marble");
    let shades: std::collections::BTreeSet<_> =
        marble.colours.iter().map(|c| c.map(f32::to_bits)).collect();
    assert!(shades.len() > 900, "{} shades", shades.len());
}
