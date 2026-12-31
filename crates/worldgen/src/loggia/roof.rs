//! The roof: two slopes of tiles over open timber, which one sees from
//! below: a truss over every pier, purlins from one to the next, common
//! rafters, and the flat bricks they carry.

use glam::Vec3;

use super::{IRON, Parts, Site, TIMBER, beam};
use crate::mesh::{Surface, shade};
use crate::playhouse::{Span, brick_tile, sheet};

/// How far the tiles reach beyond the outer face of the walls.
const EAVES: f32 = 0.72;
/// How far they reach beyond the rear.
const BEYOND: f32 = 0.36;
/// How thick tiles and bricks are together.
pub(super) const THICK: f32 = 0.15;
/// How far the tiles over the eaves are above the cornice.
const OVER: f32 = 0.3;
/// Purlins, common rafters and the timbers of a truss: how wide, how high.
const PURLIN: Span = (0.18, 0.2);
const RAFTER: Span = (0.07, 0.08);
const TRUSS: Span = (0.24, 0.28);
/// The distance from a common rafter to the next.
const PITCH: f32 = 0.55;
/// How far over the crown of the arches the tie of a truss is.
const TIE: f32 = 0.7;

/// How much the roof rises for every metre towards the ridge.
pub(super) fn slope(site: &Site) -> f32 {
    let heights = &site.measures.heights;
    (heights.ridge - heights.eaves.1 - OVER) / (site.measures.hall.half + EAVES)
}

/// The height of the tiles so far from the axis.
pub(super) fn line(site: &Site, x: f32) -> f32 {
    site.measures.heights.ridge - slope(site) * x.abs()
}

/// Builds the roof.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let eaves = site.measures.hall.half + EAVES;
    let start = |x: f32| site.hall.behind_the_front(x) - 0.02;
    let end = site.measures.length + BEYOND;
    let room = &site.room;
    for side in [-1.0, 1.0] {
        let at = |x: f32, down: f32, s: f32| room.at(x * side, line(site, x) - down, s);
        let near = start(eaves * side);
        let tiles = [
            at(eaves, 0.0, near),
            at(eaves, 0.0, end),
            at(0.0, 0.0, end),
            at(0.0, 0.0, start(0.0)),
        ];
        let tile = Surface::RoofTiles.tile_metres();
        sheet(
            &mut parts.tiles,
            &tiles,
            (Vec3::Y, room.z),
            tile,
            site.tiles,
        );
        let edges = [
            (
                [
                    (eaves, 0.0, near),
                    (eaves, THICK, near),
                    (eaves, THICK, end),
                    (eaves, 0.0, end),
                ],
                room.x * side,
            ),
            (
                [
                    (eaves, 0.0, end),
                    (eaves, THICK, end),
                    (0.0, THICK, end),
                    (0.0, 0.0, end),
                ],
                room.z,
            ),
        ];
        for (edge, toward) in edges {
            let edge = edge.map(|(x, down, s)| at(x, down, s));
            let colour = shade(site.tiles, 0.8);
            sheet(&mut parts.tiles, &edge, (toward, room.z), tile, colour);
        }
        // The flat bricks one sees between the rafters, from below.
        let below = [
            at(eaves, THICK, near),
            at(eaves, THICK, end),
            at(0.0, THICK, end),
            at(0.0, THICK, start(0.0)),
        ];
        let bricks = shade(site.brick, 0.75);
        sheet(
            &mut parts.brick,
            &below,
            (-Vec3::Y, room.x),
            brick_tile(),
            bricks,
        );
        timbers(site, side, parts);
        let gutter = [near, end - BEYOND]
            .map(|s| room.at((eaves + 0.05) * side, line(site, eaves) - 0.1, s));
        beam(&mut parts.iron, (gutter[0], gutter[1]), (0.13, 0.13), IRON);
    }
    let ridge = [start(0.0), end].map(|s| room.at(0.0, line(site, 0.0) + 0.02, s));
    beam(
        &mut parts.tiles,
        (ridge[0], ridge[1]),
        (0.24, 0.12),
        shade(site.tiles, 0.95),
    );
    for (from, to) in site.hall.piers() {
        truss(site, f32::midpoint(from, to), parts);
    }
}

/// The purlins and the common rafters of a slope.
fn timbers(site: &Site, side: f32, parts: &mut Parts) {
    let room = &site.room;
    let inside = site.inside() + 0.2;
    let from = site.hall.behind_the_front(0.0) - 0.05;
    let to = site.measures.length - site.measures.rear.1 + 0.05;
    let under = THICK + RAFTER.1;
    for part in [0.0, 0.27, 0.53, 0.8] {
        // The ridge beam belongs to both slopes: it is laid once.
        if part == 0.0 && side < 0.0 {
            continue;
        }
        let x = inside * part;
        let y = line(site, x) - under - PURLIN.1 * 0.5 - 0.02;
        let ends = [from, to].map(|s| room.at(x * side, y, s));
        beam(&mut parts.timber, (ends[0], ends[1]), PURLIN, TIMBER);
    }
    let count = ((to - from) / PITCH).floor() as usize;
    for step in 1..count {
        let s = from + (to - from) * step as f32 / count as f32;
        let ends =
            [0.0, inside].map(|x| room.at(x * side, line(site, x) - THICK - RAFTER.1 * 0.5, s));
        beam(
            &mut parts.timber,
            (ends[0], ends[1]),
            RAFTER,
            shade(TIMBER, 1.2),
        );
    }
}

/// A truss: the tie from wall to wall, two principals, the post that hangs
/// from their head, two struts.
fn truss(site: &Site, s: f32, parts: &mut Parts) {
    let room = &site.room;
    let wall = site.inside() + 0.15;
    let (arch, _) = site.measures.rear;
    let tie = arch.crown() + TIE - 0.1;
    let deep = THICK + RAFTER.1 + PURLIN.1 + TRUSS.1 * 0.5 + 0.02;
    let head = line(site, 0.0) - deep;
    let mesh = &mut parts.timber;
    let across = [-wall, wall].map(|x| room.at(x, tie, s));
    beam(mesh, (across[0], across[1]), TRUSS, TIMBER);
    for side in [-1.0, 1.0] {
        let foot = room.at(wall * side, (line(site, wall) - deep).max(tie), s);
        beam(mesh, (foot, room.at(0.0, head, s)), (0.2, 0.22), TIMBER);
        let knee = room.at(wall * 0.5 * side, line(site, wall * 0.5) - deep, s);
        beam(
            mesh,
            (room.at(0.0, tie + 0.4, s), knee),
            (0.16, 0.16),
            TIMBER,
        );
    }
    let size = Vec3::new(0.2, head - tie - 0.2, 0.2);
    let tile = Surface::Wood.tile_metres();
    mesh.slab(room.at(0.0, tie + 0.2, s), room.x, size, tile, TIMBER);
}
