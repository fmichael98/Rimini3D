//! What smoke comes out of: stacks of masonry with their caps, pipes with
//! their hats.

use glam::Vec3;
use rimini_domain::matter::Matter;
use rimini_domain::on_roof::Cap;

use super::{STEEL, Stand, wall_of};
use crate::building::Style;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};

/// Soot: what one sees inside a chimney.
const SOOT: Tint = [0.035, 0.032, 0.03, 1.0];
/// The slab over a chimney nobody saw.
const CONCRETE: Tint = [0.58, 0.56, 0.53, 1.0];
/// The slab over a chimney: how thick, how far out.
const SLAB: (f32, f32) = (0.08, 0.09);
/// How high the smoke comes out under the cap.
const MOUTH: f32 = 0.2;
/// How far the small roof of tiles over a chimney reaches out.
const LITTLE_EAVES: f32 = 0.08;
/// How steep that small roof is.
const LITTLE_PITCH: f32 = 0.7;
/// The crown of a chimney nothing closes: how high, how far out.
const CROWN: (f32, f32) = (0.14, 0.05);

/// A stack of masonry: as the walls below it, unless somebody saw its
/// colour.
pub(super) fn chimney(stand: &Stand, cap: Cap, style: &Style, tiles: Tint, chunk: &mut Chunk) {
    let (foot, top) = (stand.foot(), stand.top());
    let wall = wall_of(stand, style);
    // Weathered more than a wall: nobody paints a chimney.
    let colour = shade(stand.thing.colour().map_or(style.wall_tint, tint), 0.93);
    // A low one keeps some stack under its cap.
    let room = stand.thing.kind().rises();
    let mouth = MOUTH.min(room * 0.3);
    let shaft = |chunk: &mut Chunk, high: f32| {
        stand.block(
            chunk.surface(wall),
            (foot, high),
            0.0,
            wall.tile_metres(),
            colour,
        );
    };
    match cap {
        Cap::Slab => {
            let thick = SLAB.0.min(room * 0.2);
            let shoulder = top - thick - mouth;
            shaft(chunk, shoulder);
            soot(stand, (shoulder, top - thick), chunk);
            // Smooth: the courses of `Stone` would be boards on so small a slab.
            chunk.made_of(Surface::Plaster, Matter::Stone).slab(
                stand.middle(top - thick),
                stand.along(),
                stand.size(thick, SLAB.1),
                Surface::Plaster.tile_metres(),
                // What was seen from above is this.
                stand.thing.colour().map_or(CONCRETE, tint),
            );
        }
        Cap::Tiles => {
            let half = stand.thing.wide().min(stand.thing.deep()) * 0.5 + LITTLE_EAVES;
            let rise = (half * LITTLE_PITCH).min(room * 0.4);
            let shoulder = top - rise - mouth;
            shaft(chunk, shoulder);
            soot(stand, (shoulder, top - rise), chunk);
            little_roof(
                stand,
                (top - rise, top),
                chunk.surface(Surface::RoofTiles),
                tiles,
            );
        }
        Cap::Open => {
            let thick = CROWN.0.min(room * 0.3);
            // The crown covers the top of the stack: only the sides of that.
            sides(
                stand,
                (foot, top - thick),
                0.0,
                (chunk.surface(wall), wall.tile_metres(), colour),
            );
            chunk.surface(wall).slab(
                stand.middle(top - thick),
                stand.along(),
                stand.size(thick, CROWN.1),
                wall.tile_metres(),
                shade(colour, 0.95),
            );
            let hole = stand.thing.wide().min(stand.thing.deep()) * -0.22;
            let mesh = chunk.surface(Surface::Plaster);
            let size = stand.size(0.0, hole) * 0.5;
            let (along, across) = (stand.along() * size.x, across(stand) * size.z);
            let middle = stand.middle(top + 0.012);
            super::face(
                mesh,
                [
                    middle - along + across,
                    middle + along + across,
                    middle + along - across,
                    middle - along - across,
                ],
                Surface::Plaster.tile_metres(),
                SOOT,
            );
        }
    }
}

/// Square to its width, in the world: to the right of who looks along it.
fn across(stand: &Stand) -> Vec3 {
    stand.along().cross(Vec3::Y)
}

/// The dark between the stack and its cap.
fn soot(stand: &Stand, between: (f32, f32), chunk: &mut Chunk) {
    let within = stand.thing.wide().min(stand.thing.deep()) * -0.16;
    sides(
        stand,
        between,
        within,
        (
            chunk.surface(Surface::Plaster),
            Surface::Plaster.tile_metres(),
            SOOT,
        ),
    );
}

/// The four sides of a box around the middle of a thing, larger than it by
/// `out`: no top, for what something else covers.
fn sides(
    stand: &Stand,
    (low, high): (f32, f32),
    out: f32,
    (mesh, tile, colour): (&mut MeshBuffer, f32, Tint),
) {
    let half = stand.size(0.0, out) * 0.5;
    let (along, across) = (stand.along() * half.x, across(stand) * half.z);
    let middle = stand.middle(low);
    let up = Vec3::Y * (high - low);
    let ring = [
        middle - along - across,
        middle + along - across,
        middle + along + across,
        middle - along + across,
    ];
    for index in 0..4 {
        let (a, b) = (ring[(index + 1) % 4], ring[index]);
        super::face(mesh, [a, b, b + up, a + up], tile, colour);
    }
}

/// Two rows of tiles leaning on each other over a chimney, the ridge along
/// its longer side.
fn little_roof(stand: &Stand, (low, high): (f32, f32), mesh: &mut MeshBuffer, tiles: Tint) {
    let half = stand.size(0.0, LITTLE_EAVES) * 0.5;
    let (mut ridge, mut slope) = (stand.along() * half.x, across(stand) * half.z);
    if half.z > half.x {
        // The same turned by a quarter: outside stays outside.
        (ridge, slope) = (across(stand) * half.z, -stand.along() * half.x);
    }
    let (eaves, top) = (stand.middle(low), stand.middle(high));
    let tile = Surface::RoofTiles.tile_metres();
    let [a, b, c, d] = [
        eaves - ridge + slope,
        eaves + ridge + slope,
        eaves + ridge - slope,
        eaves - ridge - slope,
    ];
    let (start, end) = (top - ridge, top + ridge);
    super::face(mesh, [a, b, end, start], tile, tiles);
    super::face(mesh, [c, d, start, end], tile, tiles);
    let along = ridge.normalize_or(Vec3::X);
    let dark = shade(tiles, 0.6);
    mesh.triangle_mapped([b, c, end], along.cross(Vec3::Y), -Vec3::Y, tile, dark);
    mesh.triangle_mapped([d, a, start], along.cross(Vec3::Y), -Vec3::Y, tile, dark);
    super::face(mesh, [d, c, b, a], tile, dark);
}

/// A single pipe of metal (or of the colour it was seen in) and its hat.
pub(super) fn flue(stand: &Stand, chunk: &mut Chunk) {
    const SIDES: u32 = 6;
    const HAT: (f32, f32) = (0.1, 1.7);
    let (foot, top) = (stand.foot(), stand.top());
    let radius = stand.thing.wide().max(stand.thing.deep()) * 0.5;
    let colour = stand.thing.colour().map_or(STEEL, tint);
    let tile = Surface::Metal.tile_metres();
    let mesh = chunk.surface(Surface::Metal);
    let rim = top - HAT.0;
    mesh.post(
        stand.middle(foot),
        (radius, radius),
        rim - foot,
        SIDES,
        tile,
        colour,
    );
    mesh.post(
        stand.middle(rim),
        (radius * HAT.1, radius * 0.1),
        HAT.0,
        SIDES,
        tile,
        shade(colour, 0.85),
    );
}
