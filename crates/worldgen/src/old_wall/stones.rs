//! The dressed stones of an old wall: each with the outline somebody drew on
//! a photograph, its edges worn round, its face uneven, its own shade and its
//! own piece of the texture. One stone goes through the arch: its back is as
//! worn as its face.

use glam::{Vec2, Vec3};
use rimini_domain::math::to_world;
use rimini_domain::old_wall::{OldWall, Shade, Stone, StoneKind, across};
use rimini_domain::rng::DetRng;

use super::toned;
use crate::mesh::{MeshBuffer, Surface, Tint};
use crate::plan::{Region, difference, grown, triangles};

/// The yellow-grey sandstone of the arch of Porta Galliana, against the
/// surface it is drawn on.
const SAND: Tint = [0.66, 0.525, 0.36, 1.0];
/// What is between two stones: mortar in the shade.
const JOINT: Tint = [0.3, 0.235, 0.17, 1.0];
/// How far a joint lies behind the face of its stones, and behind the inside
/// of the arch.
const BACK: (f32, f32) = (0.035, 0.012);
/// A stone thinner than this is set on the wall, not through it.
const THROUGH: f32 = 0.2;
/// How far inside its outline the flat of a face begins, and how far behind
/// it its rim is.
const ROUND: (f32, f32) = (0.024, 0.02);
/// The points of a rim are this far apart, at most.
const APART: f32 = 0.17;
/// How far a rim wavers inwards, and a face goes in.
const WORN: (f32, f32) = (0.009, 0.012);

/// The rim of a stone as it wore: more points, none of them quite in line.
fn worn(outline: &[Vec2], rng: &mut DetRng) -> Vec<Vec2> {
    let count = outline.len();
    let mut rim = Vec::with_capacity(count * 3);
    for at in 0..count {
        let (here, next) = (outline[at], outline[(at + 1) % count]);
        let ahead = next - here;
        let inwards = Vec2::new(-ahead.y, ahead.x).normalize_or_zero();
        let pieces = (ahead.length() / APART).ceil().max(1.0) as u16;
        for piece in 0..pieces {
            let share = f32::from(piece) / f32::from(pieces);
            let by = if piece == 0 { 0.4 } else { 1.0 } * rng.unit() * WORN.0;
            rim.push(here + ahead * share + inwards * by);
        }
    }
    rim
}

/// The rim drawn in by the round of the edge.
fn drawn_in(rim: &[Vec2]) -> Vec<Vec2> {
    let count = rim.len();
    (0..count)
        .map(|at| {
            let (before, here, after) = (
                rim[(at + count - 1) % count],
                rim[at],
                rim[(at + 1) % count],
            );
            let normal = |way: Vec2| Vec2::new(-way.y, way.x).normalize_or_zero();
            let (a, b) = (normal(here - before), normal(after - here));
            here + (a + b) / (1.0 + a.dot(b)).max(0.6) * ROUND.0
        })
        .collect()
}

/// The mortar between the stones that go through a wall: without it one sees
/// the sky through their joints.
pub(super) fn joints(wall: &OldWall, mesh: &mut MeshBuffer) {
    let whole = |outline: &[Vec2]| -> Region { vec![outline.iter().map(Vec2::to_array).collect()] };
    let open: Vec<Region> = wall.openings().iter().map(|open| whole(open)).collect();
    let open = grown(&open, BACK.1);
    for stone in wall.stones() {
        let through = stone.depth.0 - stone.depth.1 > THROUGH;
        let inside: Vec<(Vec2, Vec2)> = sides_in_the_arch(wall, stone);
        // One set on the wall, or before a jamb, has its own edges.
        if stone.kind != StoneKind::Sandstone || !through || inside.is_empty() {
            continue;
        }
        let around = grown(&[whole(&stone.outline)], BACK.1 * 2.0);
        plate(wall, stone, &difference(&around, &open), mesh);
        for side in inside {
            lining(wall, stone, side, mesh);
        }
    }
}

/// The sides of a stone that one sees from under the arch.
fn sides_in_the_arch(wall: &OldWall, stone: &Stone) -> Vec<(Vec2, Vec2)> {
    let next = stone.outline.iter().cycle().skip(1);
    let sides = stone.outline.iter().zip(next);
    let in_the_arch = |place: Vec2| {
        let spans = wall.openings().iter();
        let mut spans = spans.flat_map(|open| across(open, place.y));
        spans.any(|(from, to)| (from..to).contains(&place.x))
    };
    sides
        .filter(|(a, b)| {
            let way = (**b - **a).normalize_or_zero();
            in_the_arch(a.midpoint(**b) + Vec2::new(way.y, -way.x) * 0.04)
        })
        .map(|(a, b)| (*a, *b))
        .collect()
}

/// The mortar around a stone, a little behind its two faces.
fn plate(wall: &OldWall, stone: &Stone, regions: &[Region], mesh: &mut MeshBuffer) {
    let tile = Surface::Worn.tile_metres();
    let out = to_world(wall.towards(), 0.0);
    let along = to_world(wall.along(), 0.0);
    let (points, indices) = triangles(regions);
    for (depth, front) in [
        (stone.depth.0 - BACK.0, true),
        (stone.depth.1 + BACK.0, false),
    ] {
        let normal = if front { out } else { -out };
        let made: Vec<u32> = points
            .iter()
            .map(|point| {
                let place = to_world(wall.place(point.x, depth), point.y);
                mesh.vertex_along(place, (normal, along), *point / tile, JOINT)
            })
            .collect();
        for third in indices.as_chunks::<3>().0 {
            let [a, b, c] = third.map(|index| made[index as usize]);
            if front {
                mesh.face(a, b, c);
            } else {
                mesh.face(a, c, b);
            }
        }
    }
}

/// The mortar along the inside of the arch, a hair behind a stone.
fn lining(wall: &OldWall, stone: &Stone, (a, b): (Vec2, Vec2), mesh: &mut MeshBuffer) {
    let tile = Surface::Worn.tile_metres();
    let way = (b - a).normalize_or_zero();
    let inwards = Vec2::new(-way.y, way.x) * BACK.1;
    let (a, b) = (a - way * 0.02 + inwards, b + way * 0.02 + inwards);
    let (front, back) = (stone.depth.0 - BACK.0, stone.depth.1 + BACK.0);
    let corners = [(b, front), (a, front), (a, back), (b, back)];
    let corners = corners.map(|(place, deep)| to_world(wall.place(place.x, deep), place.y));
    let (long, deep) = (a.distance(b) / tile, (front - back) / tile);
    let uvs = [(0.0, 0.0), (long, 0.0), (long, deep), (0.0, deep)];
    mesh.quad(corners, uvs.map(|(u, v)| Vec2::new(u, v)), JOINT);
}

/// A stone.
pub(super) fn stone(wall: &OldWall, stone: &Stone, rng: &mut DetRng, mesh: &mut MeshBuffer) {
    let rim = worn(&stone.outline, rng);
    let flat = drawn_in(&rim);
    let middle = flat.iter().sum::<Vec2>() / flat.len() as f32;
    let (front, back) = stone.depth;
    let out = to_world(wall.towards(), 0.0);
    let along = to_world(wall.along(), 0.0);
    let tile = Surface::Worn.tile_metres();
    let from = Vec2::new(rng.unit(), rng.unit());
    let at = |plan: Vec2, depth: f32| to_world(wall.place(plan.x, depth), plan.y);
    let count = rim.len();
    let mut tint = |light: f32| {
        toned(
            SAND,
            Shade {
                light: stone.shade.light * light * rng.range(0.9, 1.08),
                warm: stone.shade.warm,
            },
        )
    };
    for (depth, sign) in [(front, 1.0), (back, -1.0_f32)] {
        let normal = out * sign;
        let edge: Vec<u32> = (0..count)
            .map(|index| {
                let away = rim[index] - flat[index];
                let away = along * away.x + Vec3::Y * away.y;
                let normal = normal + away.normalize_or_zero();
                let place = at(rim[index], depth - sign * ROUND.1);
                mesh.vertex_along(place, (normal, along), rim[index] / tile + from, tint(0.9))
            })
            .collect();
        let face: Vec<u32> = (0..count)
            .map(|index| {
                let place = at(flat[index], depth - sign * WORN.1 * 0.3);
                mesh.vertex_along(place, (normal, along), flat[index] / tile + from, tint(1.0))
            })
            .collect();
        let heart = at(middle, depth - sign * WORN.1);
        let heart = mesh.vertex_along(heart, (normal, along), middle / tile + from, tint(1.02));
        let mut third = |a: u32, b: u32, c: u32| {
            if sign > 0.0 {
                mesh.face(a, b, c);
            } else {
                mesh.face(a, c, b);
            }
        };
        for index in 0..count {
            let next = (index + 1) % count;
            third(edge[index], edge[next], face[next]);
            third(edge[index], face[next], face[index]);
            third(face[index], face[next], heart);
        }
    }
    // Around it, through the wall.
    for index in 0..count {
        let (a, b) = (rim[index], rim[(index + 1) % count]);
        let corners = [
            at(b, front - ROUND.1),
            at(a, front - ROUND.1),
            at(a, back + ROUND.1),
            at(b, back + ROUND.1),
        ];
        let long = a.distance(b) / tile;
        let deep = (front - back) / tile;
        let start = from + Vec2::new(index as f32 * 0.21, 0.4);
        let uvs = [(0.0, 0.0), (long, 0.0), (long, deep), (0.0, deep)];
        let uvs = uvs.map(|(u, v)| Vec2::new(u, v) + start);
        mesh.quad(corners, uvs, tint(0.94));
    }
}
