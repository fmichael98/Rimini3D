//! Terraces on the roofs: raised above the tiles on posts, or let into the
//! slope.

use rimini_domain::math::to_world;
use rimini_domain::on_roof::Edge;

use super::{STEEL, SUNK, Stand, face, wall_of};
use crate::building::{Style, WallPlane};
use crate::mesh::{Chunk, Mark, Surface, Tint, shade, tint};

/// How high what goes round a terrace is.
const GUARD: f32 = 1.0;
/// How thick the floor of a raised terrace is; its posts; a low wall.
const FLOOR: f32 = 0.16;
const POST: f32 = 0.14;
const PARAPET: f32 = 0.14;
/// How thick a bar is, and how high the two of a railing run.
const BAR: f32 = 0.045;
const BARS: [f32; 2] = [0.5, 1.0];
/// How far below the tiles in front the floor of a terrace let into them
/// lies: they are its parapet.
pub(super) const LET_IN: f32 = 0.9;
/// What a terrace is paved with, seen from above.
const TILED: Tint = [0.78, 0.6, 0.5, 1.0];

/// A terrace above the tiles.
pub(super) fn deck(stand: &Stand, edge: Edge, style: &Style, chunk: &mut Chunk) {
    // Clear of the tiles where they are highest under it.
    let highest = stand.under.into_iter().fold(f32::NEG_INFINITY, f32::max);
    let level = stand.top().max(highest + 0.06);
    let colour = stand.thing.colour().map_or(style.wall_tint, tint);
    chunk.surface(Surface::Slabs).slab(
        stand.middle(level - FLOOR),
        stand.along(),
        stand.size(FLOOR, 0.0),
        Surface::Slabs.tile_metres(),
        TILED,
    );
    let towards = stand.thing.towards();
    let across = glam::Vec2::new(towards.y, -towards.x);
    for (corner, under) in stand.corners.into_iter().zip(stand.under) {
        let from = corner - stand.thing.at();
        let inwards = towards * from.dot(towards).signum() + across * from.dot(across).signum();
        let foot = under - SUNK;
        chunk.surface(Surface::Plaster).block(
            to_world(corner - inwards * (POST * 0.5), foot),
            stand.along(),
            glam::Vec3::new(POST, (level - FLOOR - foot).max(0.02), POST),
            Surface::Plaster.tile_metres(),
            colour,
        );
    }
    guard(stand, edge, level, colour, chunk);
}

/// What goes round a terrace, on its four sides.
fn guard(stand: &Stand, edge: Edge, level: f32, colour: Tint, chunk: &mut Chunk) {
    for (index, from) in stand.corners.into_iter().enumerate() {
        let to = stand.corners[(index + 1) % 4];
        let Some(direction) = (to - from).try_normalize() else {
            continue;
        };
        // Inside the edge: the inside is on the left.
        let inwards = glam::Vec2::new(-direction.y, direction.x);
        let along = glam::Vec3::new(direction.x, 0.0, -direction.y);
        let length = from.distance(to);
        let middle = from.midpoint(to);
        match edge {
            Edge::Parapet => chunk.surface(Surface::Plaster).block(
                to_world(middle + inwards * (PARAPET * 0.5), level),
                along,
                glam::Vec3::new(length, GUARD, PARAPET),
                Surface::Plaster.tile_metres(),
                colour,
            ),
            Edge::Railing => {
                let mesh = chunk.surface(Surface::Metal);
                let tile = Surface::Metal.tile_metres();
                let bar = middle + inwards * (BAR * 0.5);
                for height in BARS {
                    mesh.slab(
                        to_world(bar, level + height - BAR),
                        along,
                        glam::Vec3::new(length, BAR, BAR),
                        tile,
                        STEEL,
                    );
                }
                mesh.block(
                    to_world(from + (inwards + direction) * (BAR * 0.5), level),
                    along,
                    glam::Vec3::new(BAR, GUARD, BAR),
                    tile,
                    STEEL,
                );
            }
        }
    }
}

/// A terrace let into the slope: the tiles over it go, four walls go down
/// to its floor. On a roof that is already a terrace there is nothing to
/// let it into.
pub(super) fn pocket(stand: &Stand, style: &Style, since: &Mark, chunk: &mut Chunk) {
    if stand.tile.slope.length() < 0.05 {
        return;
    }
    chunk.cut_since(since, Surface::RoofTiles, &stand.corners);
    let lowest = stand.under.into_iter().fold(f32::INFINITY, f32::min);
    let floor = lowest - LET_IN;
    let colour = stand.thing.colour().map_or(style.wall_tint, tint);
    let wall = wall_of(stand, style);
    face(
        chunk.surface(Surface::Slabs),
        stand.corners.map(|corner| to_world(corner, floor)),
        Surface::Slabs.tile_metres(),
        TILED,
    );
    for (index, from) in stand.corners.into_iter().enumerate() {
        let next = (index + 1) % 4;
        let to = stand.corners[next];
        // Seen from inside: walked the other way round.
        let Some(direction) = (from - to).try_normalize() else {
            continue;
        };
        WallPlane::new(to, direction, 0.0).sloped(
            chunk.surface(wall),
            wall.tile_metres(),
            (0.0, from.distance(to)),
            (floor, floor),
            (stand.under[next], stand.under[index]),
            shade(colour, 0.95),
        );
    }
}
