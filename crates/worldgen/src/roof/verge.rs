//! Under the edge of a roof with a ridge: the soffit and the board that
//! follow the slopes, up to the ridge on the gable ends.

use glam::{Vec2, Vec3};
use rimini_domain::matter::Matter;

use super::{EAVES_BOX, lifted};
use crate::building::WallPlane;
use crate::mesh::{Chunk, Surface, Tint, shade};
use crate::plan::{Region, difference};

/// An edge closer than this to the ridge, in metres, is the cut between
/// the two slopes: nothing hangs there.
const ON_THE_RIDGE: f32 = 0.02;

/// Closes the overhang of the slopes from below and at its edge. Each of
/// `slopes` is one flat face of the roof on the plan; `height` is how high
/// the tiles are at a point, `from_ridge` how far a point is from the ridge.
pub(super) fn closed(
    footprint: &Region,
    slopes: &[Vec<Region>],
    height: impl Fn(Vec2) -> f32,
    from_ridge: impl Fn(Vec2) -> f32,
    (surface, tint): (Surface, Tint),
    chunk: &mut Chunk,
) {
    let mesh = chunk.made_of(surface, Matter::Wood);
    let tile = surface.tile_metres();
    let walls = [footprint.clone()];
    for slope in slopes {
        lifted(
            &difference(slope, &walls),
            |point| height(point) - EAVES_BOX,
            |corners| {
                // Seen from below.
                let [a, b, c] = corners;
                mesh.triangle_mapped([a, c, b], Vec3::X, Vec3::Z, tile, tint);
            },
        );
        for ring in slope.iter().flatten() {
            for index in 0..ring.len() {
                let (a, b) = (
                    Vec2::from_array(ring[index]),
                    Vec2::from_array(ring[(index + 1) % ring.len()]),
                );
                let cut = from_ridge(a) < ON_THE_RIDGE && from_ridge(b) < ON_THE_RIDGE;
                let Some(direction) = (b - a).try_normalize().filter(|_| !cut) else {
                    continue;
                };
                WallPlane::new(a, direction, 0.0).sloped(
                    mesh,
                    tile,
                    (0.0, a.distance(b)),
                    (height(a) - EAVES_BOX, height(b) - EAVES_BOX),
                    (height(a), height(b)),
                    shade(tint, 0.8),
                );
            }
        }
    }
}
