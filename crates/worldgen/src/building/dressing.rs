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
/// standing `out` of the wall: bricks on end, or a moulding.
pub(super) fn ring(
    plane: &WallPlane,
    mesh: &mut MeshBuffer,
    x: (f32, f32),
    top: f32,
    (wide, out): (f32, f32),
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
    for piece in 0..PIECES {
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
        // Its edge over the wall, and the one one sees from below.
        let over = [
            on(piece, half + wide, out),
            on(piece + 1, half + wide, out),
            on(piece + 1, half + wide, 0.0),
            on(piece, half + wide, 0.0),
        ];
        mesh.quad_mapped(over, plane.along, plane.normal, tile, tint);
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
