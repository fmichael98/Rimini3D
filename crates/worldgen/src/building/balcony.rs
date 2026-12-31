//! The balconies somebody saw on the wall of a house: a slab that sticks
//! out, and what keeps who stands on it from falling.

use glam::Vec3;
use rimini_domain::matter::Matter;
use rimini_domain::seen::{BalconySpec, Parapet};

use super::{WallPlane, dressing};
use crate::mesh::{Chunk, Surface, Tint, shade, tint};

/// How thick a slab is.
const SLAB: f32 = 0.2;
/// How high a parapet is.
const HIGH: f32 = 1.0;
/// The bars of a railing: how wide, how far apart.
const BARS: (f32, f32) = (0.02, 0.13);
/// Its two rails: how high each starts over the slab, and how high it is.
const RAILS: [(f32, f32); 2] = [(0.08, 0.03), (HIGH - 0.05, 0.05)];
/// How thick a parapet of masonry is.
const WALL: f32 = 0.12;
/// The brackets under a slab of stone: how far from its ends, how far apart,
/// how wide.
const BRACKETS: (f32, f32, f32) = (0.35, 2.4, 0.2);
/// Bare stone in the open air.
const BARE: Tint = [0.46, 0.44, 0.39, 1.0];
/// Iron painted dark, and the glass of a parapet.
const IRON: Tint = [0.05, 0.05, 0.055, 1.0];
const PANE: Tint = [0.2, 0.26, 0.26, 1.0];

/// Something upright that is seen from both of its sides.
fn screen(
    plane: &WallPlane,
    chunk: &mut Chunk,
    surface: Surface,
    (x, y): ((f32, f32), (f32, f32)),
    colour: Tint,
) {
    let mesh = chunk.surface(surface);
    let tile = surface.tile_metres();
    plane.rect(mesh, tile, x, y, 0.0, colour);
    // The same from behind: the plane turned about its own upright.
    let behind = WallPlane {
        along: -plane.along,
        normal: -plane.normal,
        ..*plane
    };
    behind.rect(mesh, tile, (-x.1, -x.0), y, 0.0, colour);
}

/// The brackets under a slab, near its ends and every so far between: each a
/// curve from the edge of the slab back to the wall.
fn brackets(plane: &WallPlane, x: (f32, f32), under: f32, out: f32, chunk: &mut Chunk) {
    let (inset, apart, wide) = BRACKETS;
    let long = (x.1 - x.0 - 2.0 * inset).max(0.0);
    let count = (long / apart).round().max(1.0) as usize;
    let surface = Surface::Plaster;
    let mesh = chunk.made_of(surface, Matter::Stone);
    for index in 0..=count {
        let at = x.0 + inset + long * index as f32 / count as f32;
        let mut top = under;
        for (reach, high) in [
            (0.82, 0.1),
            (0.62, 0.1),
            (0.4, 0.12),
            (0.26, 0.16),
            (0.2, 0.12),
        ] {
            let deep = out * reach;
            let size = Vec3::new(wide, high, deep);
            let base = plane.at(at, top - high, deep * 0.5);
            mesh.slab(base, plane.along, size, surface.tile_metres(), BARE);
            top -= high;
        }
    }
}

/// Builds a balcony on a stretch of wall: `x` is where it starts and ends
/// along the plane, `floor` how high one stands on it.
pub(super) fn balcony(
    plane: &WallPlane,
    x: (f32, f32),
    floor: f32,
    seen: &BalconySpec,
    trim: Tint,
    chunk: &mut Chunk,
) {
    let (long, out) = (x.1 - x.0, seen.out);
    let middle = f32::midpoint(x.0, x.1);
    let stone = Surface::Plaster;
    let iron = seen.rail.map_or(IRON, tint);
    chunk.made_of(stone, Matter::Stone).slab(
        plane.at(middle, floor - SLAB, out * 0.5),
        plane.along,
        Vec3::new(long, SLAB, out),
        stone.tile_metres(),
        if seen.bracketed { BARE } else { trim },
    );
    if seen.bracketed {
        brackets(plane, x, floor - SLAB, out, chunk);
    }
    // The front of the parapet and its two ends, each a plane of its own.
    let turned = |origin: Vec3, along: Vec3, normal: Vec3| WallPlane {
        origin,
        along,
        normal,
        offset: 0.0,
    };
    let sides = [
        (
            turned(plane.at(x.0, 0.0, out - 0.02), plane.along, plane.normal),
            long,
        ),
        (
            turned(plane.at(x.0 + 0.02, 0.0, 0.0), plane.normal, -plane.along),
            out,
        ),
        (
            turned(plane.at(x.1 - 0.02, 0.0, 0.0), plane.normal, plane.along),
            out,
        ),
    ];
    for (side, length) in sides {
        match seen.parapet {
            Parapet::Railing => {
                let bars = (length / BARS.1).round().max(1.0) as usize;
                for bar in 0..=bars {
                    let at = (length - BARS.0) * bar as f32 / bars as f32;
                    let up = (floor + RAILS[0].0, floor + RAILS[1].0);
                    screen(&side, chunk, Surface::Metal, ((at, at + BARS.0), up), iron);
                }
                for (from, high) in RAILS {
                    let up = (floor + from, floor + from + high);
                    screen(&side, chunk, Surface::Metal, ((0.0, length), up), iron);
                }
            }
            Parapet::Glass => {
                let up = (floor + RAILS[0].0, floor + RAILS[1].0);
                screen(&side, chunk, Surface::Glass, ((0.0, length), up), PANE);
                let (from, high) = RAILS[1];
                let rail = (floor + from, floor + from + high);
                screen(&side, chunk, Surface::Metal, ((0.0, length), rail), iron);
            }
            Parapet::Balusters => {
                dressing::balustrade(&side, length, (floor, HIGH), trim, chunk);
            }
            Parapet::Masonry => {
                let mesh = chunk.made_of(stone, Matter::Stone);
                mesh.block(
                    side.at(length * 0.5, floor, 0.02 - WALL * 0.5),
                    side.along,
                    Vec3::new(length, HIGH, WALL),
                    stone.tile_metres(),
                    shade(trim, 0.97),
                );
            }
        }
    }
}
