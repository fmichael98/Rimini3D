//! What a measured wall wears: flat pilasters, the brackets under its eaves,
//! the wall that comes down at the two sides of a round-headed opening, the
//! balustrade of a balcony.

use glam::{Vec2, Vec3};
use rimini_domain::math::sin_cos;
use rimini_domain::matter::Matter;
use rimini_domain::seen::Brackets;

use super::WallPlane;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};

/// A flat pilaster: how far it stands out, how high its foot and its head
/// are, and how much further out they go.
const LESENE: (f32, f32, f32) = (0.07, 0.24, 0.05);
/// How much of the room between two brackets a bracket takes.
const BRACKET: f32 = 0.4;
/// Rays of iron: where their hub ends, in shares of the radius, and how
/// thick they are, in metres.
const RAYS: (f32, f32) = (0.3, 0.018);
/// In how many pieces a round head is.
const PIECES: usize = 12;
/// A balustrade: how thick, how high its rail and its foot are, how far
/// apart its balusters are, how thick they are at the neck and at the belly.
const BALUSTRADE: (f32, f32, f32, f32, f32) = (0.18, 0.13, 0.22, 0.045, 0.085);

/// A flat pilaster on a stretch of wall.
pub(super) fn lesene(
    plane: &WallPlane,
    x: (f32, f32),
    y: (f32, f32),
    tint: Tint,
    chunk: &mut Chunk,
) {
    let (surface, (out, high, more)) = (Surface::Plaster, LESENE);
    let mesh = chunk.surface(surface);
    let mut strip = |x: (f32, f32), y: (f32, f32), out: f32| {
        let base = plane.at(f32::midpoint(x.0, x.1), y.0, out * 0.5 - 0.02);
        let size = Vec3::new(x.1 - x.0, y.1 - y.0, out + 0.04);
        mesh.slab(base, plane.along, size, surface.tile_metres(), tint);
    };
    let high = high.min((y.1 - y.0) * 0.2);
    strip(x, y, out);
    let wider = (x.0 - more, x.1 + more);
    strip(wider, (y.0, y.0 + high), out + more);
    strip(wider, (y.1 - high, y.1), out + more);
}

/// A strip of the wall itself that stands `out` of it, from the ground up:
/// no foot and no head, the bricks go on over it.
pub(super) fn strip_of_wall(
    plane: &WallPlane,
    (surface, tint): (Surface, Tint),
    x: (f32, f32),
    y: (f32, f32),
    out: f32,
    chunk: &mut Chunk,
) {
    let mesh = chunk.surface(surface);
    let tile = surface.tile_metres();
    plane.rect(mesh, tile, x, y, out, tint);
    let sides = shade(tint, 0.93);
    let p = |s: f32, y: f32, out: f32| plane.at(s, y, out);
    for (corners, way) in [
        (
            [
                p(x.0, y.0, 0.0),
                p(x.0, y.0, out),
                p(x.0, y.1, out),
                p(x.0, y.1, 0.0),
            ],
            plane.normal,
        ),
        (
            [
                p(x.1, y.0, out),
                p(x.1, y.0, 0.0),
                p(x.1, y.1, 0.0),
                p(x.1, y.1, out),
            ],
            -plane.normal,
        ),
        (
            [
                p(x.0, y.1, out),
                p(x.1, y.1, out),
                p(x.1, y.1, 0.0),
                p(x.0, y.1, 0.0),
            ],
            plane.along,
        ),
    ] {
        mesh.quad_mapped(corners, way, -Vec3::Y, tile, sides);
    }
}

/// The inner sides of an opening with a round head: its two jambs and, over
/// them, the underside of the arch. With `whole` it is round at the foot too.
pub(super) fn arched_reveals(
    plane: &WallPlane,
    mesh: &mut MeshBuffer,
    (x, y): ((f32, f32), (f32, f32)),
    depth: f32,
    whole: bool,
    tile: f32,
    tint: Tint,
) {
    let (half, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let spring = (y.1 - half).max(y.0);
    let pieces = if whole { PIECES * 2 } else { PIECES };
    // From the right end of the arch over its top (and back under it).
    let on = |piece: usize| {
        let (sin, cos) = sin_cos(core::f32::consts::PI * piece as f32 / PIECES as f32);
        (middle + half * cos, spring + half * sin)
    };
    let mut quad = |a: (f32, f32), b: (f32, f32)| {
        // Seen from within the opening: from the face of the wall inwards.
        let corners = [
            plane.at(a.0, a.1, 0.0),
            plane.at(b.0, b.1, 0.0),
            plane.at(b.0, b.1, -depth),
            plane.at(a.0, a.1, -depth),
        ];
        let way = (corners[1] - corners[0]).normalize_or(Vec3::Y);
        mesh.quad_mapped(corners, plane.normal, way, tile, tint);
    };
    if !whole && spring > y.0 {
        quad((x.1, y.0), (x.1, spring));
    }
    for piece in 0..pieces {
        quad(on(piece), on(piece + 1));
    }
    if !whole {
        if spring > y.0 {
            quad((x.0, spring), (x.0, y.0));
        }
        quad((x.0, y.0), (x.1, y.0));
    }
}

/// Thin irons that go out like rays from the middle of a round head (or of a
/// round window, with `whole`), between a small ring and the edge.
pub(super) fn rays(
    plane: &WallPlane,
    mesh: &mut MeshBuffer,
    middle: Vec2,
    radius: f32,
    (whole, out): (bool, f32),
    tint: Tint,
) {
    let (hub, thick) = RAYS;
    let tile = Surface::Metal.tile_metres();
    let mut bar = |a: Vec2, b: Vec2| {
        let across = (b - a).perp().normalize_or(Vec2::X) * thick * 0.5;
        let corners = [b - across, b + across, a + across, a - across];
        let face = corners.map(|at| plane.at(at.x, at.y, out));
        mesh.quad_mapped(face, plane.along, -Vec3::Y, tile, tint);
    };
    let (count, turn) = if whole {
        (16_u8, core::f32::consts::TAU)
    } else {
        (8, core::f32::consts::PI)
    };
    let at = |step: f32, radius: f32| {
        let (sin, cos) = sin_cos(turn * step / f32::from(count));
        middle + Vec2::new(cos, sin) * radius
    };
    for ray in 0..=count {
        if whole && ray == count {
            continue;
        }
        bar(at(f32::from(ray), radius * hub), at(f32::from(ray), radius));
    }
    let rings: &[f32] = if whole { &[hub, 0.66] } else { &[hub] };
    for ring in rings {
        for piece in 0..count * 2 {
            let step = f32::from(piece) * 0.5;
            bar(at(step, radius * ring), at(step + 0.5, radius * ring));
        }
    }
}

/// The brackets that carry the eaves over a stretch of wall.
pub(super) fn brackets(
    plane: &WallPlane,
    x: (f32, f32),
    top: f32,
    seen: Brackets,
    tint: Tint,
    chunk: &mut Chunk,
) {
    let surface = Surface::Plaster;
    let mesh = chunk.surface(surface);
    let count = ((x.1 - x.0) / seen.apart).round().max(1.0);
    let step = (x.1 - x.0) / count;
    let mut index = 0.0;
    while index < count {
        let base = plane.at(
            x.0 + step * (index + 0.5),
            top - seen.height,
            seen.out * 0.5,
        );
        let size = Vec3::new(step * BRACKET, seen.height, seen.out);
        mesh.slab(base, plane.along, size, surface.tile_metres(), tint);
        index += 1.0;
    }
    // The board they carry.
    let base = plane.at(f32::midpoint(x.0, x.1), top - 0.04, seen.out * 0.5);
    let size = Vec3::new(x.1 - x.0, 0.04, seen.out + 0.04);
    mesh.slab(
        base,
        plane.along,
        size,
        surface.tile_metres(),
        shade(tint, 0.94),
    );
}

/// The wall at the two sides of a round head, in front of the square one of
/// its opening.
pub(super) fn round_head(
    plane: &WallPlane,
    mesh: &mut MeshBuffer,
    x: (f32, f32),
    top: f32,
    tile: f32,
    tint: Tint,
) {
    let (half, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let on = |piece: usize| {
        let turn = core::f32::consts::PI * (1.0 - piece as f32 / PIECES as f32);
        let (sin, cos) = sin_cos(turn);
        (middle + half * cos, top - half * (1.0 - sin))
    };
    for piece in 0..PIECES {
        let (a, b) = (on(piece), on(piece + 1));
        plane.sloped(mesh, tile, (a.0, b.0), (a.1, b.1), (top, top), tint);
    }
}

/// A ring round the head of a round-headed opening, `wide` metres of it,
/// standing `out` of the wall: bricks on end, or a moulding. A `whole` one
/// goes all round an opening that is round.
pub(super) fn ring(
    plane: &WallPlane,
    mesh: &mut MeshBuffer,
    (x, top): ((f32, f32), f32),
    (wide, out): (f32, f32),
    whole: bool,
    tile: f32,
    tint: Tint,
) {
    let (half, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let on = |piece: usize, radius: f32, out: f32| {
        let turn = core::f32::consts::PI * (1.0 - piece as f32 / PIECES as f32);
        let (sin, cos) = sin_cos(turn);
        plane.at(middle + radius * cos, top - half + radius * sin, out)
    };
    let around = core::f32::consts::PI * (half + wide * 0.5) / PIECES as f32;
    for piece in 0..if whole { PIECES * 2 } else { PIECES } {
        let face = [
            on(piece, half, out),
            on(piece + 1, half, out),
            on(piece + 1, half + wide, out),
            on(piece, half + wide, out),
        ];
        // The courses of a ring stand on end: the picture turns with it.
        let u = |step: usize| step as f32 * around / tile;
        let (a, b) = (u(piece), u(piece + 1));
        let uv = [
            Vec2::new(0.0, a),
            Vec2::new(0.0, b),
            Vec2::new(wide / tile, b),
            Vec2::new(wide / tile, a),
        ];
        mesh.quad(face, uv, tint);
        // Its edge over the wall, and the one towards the opening.
        for (radius, inner) in [(half + wide, false), (half, true)] {
            let mut edge = [
                on(piece, radius, out),
                on(piece + 1, radius, out),
                on(piece + 1, radius, 0.0),
                on(piece, radius, 0.0),
            ];
            if inner {
                edge.reverse();
            }
            mesh.quad_mapped(edge, plane.along, plane.normal, tile, tint);
        }
    }
}

/// The same under a round opening: the wall in its two lower corners.
pub(super) fn round_foot(
    plane: &WallPlane,
    mesh: &mut MeshBuffer,
    x: (f32, f32),
    bottom: f32,
    tile: f32,
    tint: Tint,
) {
    let (half, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let on = |piece: usize| {
        let turn = core::f32::consts::PI * (1.0 - piece as f32 / PIECES as f32);
        let (sin, cos) = sin_cos(turn);
        (middle + half * cos, bottom + half * (1.0 - sin))
    };
    for piece in 0..PIECES {
        let (a, b) = (on(piece), on(piece + 1));
        plane.sloped(mesh, tile, (a.0, b.0), (bottom, bottom), (a.1, b.1), tint);
    }
}

/// A balustrade of stone along a plane: `length` metres of it, from `foot`
/// up to `foot + high`, its outer face on the plane.
pub(crate) fn balustrade(
    plane: &WallPlane,
    length: f32,
    (foot, high): (f32, f32),
    tint: Tint,
    chunk: &mut Chunk,
) {
    let (thick, rail, apart, neck, belly) = BALUSTRADE;
    let (surface, tile) = (Surface::Marble, Surface::Marble.tile_metres());
    let mesh = chunk.made_of(surface, Matter::Stone);
    let mut course = |from: f32, high: f32| {
        let base = plane.at(length * 0.5, from, -thick * 0.5);
        let size = Vec3::new(length, high, thick);
        mesh.slab(base, plane.along, size, tile, tint);
    };
    course(foot, rail * 0.7);
    course(foot + high - rail, rail);
    let (low, up) = (foot + rail * 0.7, foot + high - rail);
    let count = (length / apart).floor().max(1.0);
    let step = length / count;
    let mut index = 0.0;
    while index < count {
        let at = |up: f32| plane.at(step * (index + 0.5), up, -thick * 0.5);
        let waist = low + (up - low) * 0.36;
        mesh.post(at(low), (neck, belly), waist - low, 6, tile, tint);
        mesh.post(at(waist), (belly, neck), up - waist, 6, tile, tint);
        index += 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> WallPlane {
        WallPlane::new(Vec2::ZERO, Vec2::X, 0.0)
    }

    /// The faces of a mesh: a corner each and the way they look.
    fn faces(mesh: &MeshBuffer) -> Vec<(Vec3, Vec3)> {
        mesh.indices
            .chunks(3)
            .map(|face| {
                let [a, b, c] = [0, 1, 2].map(|at| Vec3::from(mesh.positions[face[at] as usize]));
                ((a + b + c) / 3.0, (b - a).cross(c - a).normalize_or_zero())
            })
            .collect()
    }

    #[test]
    fn the_inner_sides_of_an_arch_look_into_it() {
        let mut mesh = MeshBuffer::default();
        let span = ((2.0, 4.0), (0.0, 3.0));
        arched_reveals(&wall(), &mut mesh, span, 0.4, false, 1.0, [1.0; 4]);
        let faces = faces(&mesh);
        assert!(faces.len() > 20);
        for (at, way) in faces {
            // Towards the axis from the jambs, down from over the head, up
            // from the threshold.
            let inwards = Vec2::new(3.0 - at.x, 1.2 - at.y);
            assert!(inwards.dot(Vec2::new(way.x, way.y)) > 0.0, "{at} {way}");
            assert!((-0.4..=0.0).contains(&at.z));
        }
    }

    #[test]
    fn rays_look_at_the_street_and_stay_in_their_arch() {
        for whole in [false, true] {
            let mut mesh = MeshBuffer::default();
            rays(
                &wall(),
                &mut mesh,
                Vec2::new(5.0, 4.0),
                1.0,
                (whole, -0.1),
                [1.0; 4],
            );
            let mut lowest = 4.0_f32;
            for (at, way) in faces(&mesh) {
                assert!(way.z > 0.99, "{way}");
                let from = Vec2::new(at.x - 5.0, at.y - 4.0);
                assert!(from.length() < 1.01);
                lowest = lowest.min(at.y);
            }
            assert_eq!(lowest < 3.5, whole);
        }
    }

    #[test]
    fn a_ring_has_a_face_and_two_edges_and_goes_all_round_only_if_told() {
        for whole in [false, true] {
            let mut mesh = MeshBuffer::default();
            let opening = ((4.0, 6.0), 5.0);
            ring(
                &wall(),
                &mut mesh,
                opening,
                (0.4, 0.05),
                whole,
                1.0,
                [1.0; 4],
            );
            let mut lowest = 5.0_f32;
            for (at, way) in faces(&mesh) {
                let from = Vec2::new(at.x - 5.0, at.y - 4.0);
                let (far, out) = (from.length(), from.dot(Vec2::new(way.x, way.y)));
                assert!((0.98..1.41).contains(&far), "{far}");
                // The face to the street, one edge away, the other within.
                let right = if way.z > 0.99 {
                    true
                } else if far > 1.2 {
                    out > 0.0
                } else {
                    out < 0.0
                };
                assert!(right, "{at} {way}");
                lowest = lowest.min(at.y);
            }
            assert_eq!(lowest < 3.0, whole);
        }
    }
}
