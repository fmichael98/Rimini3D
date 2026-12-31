//! Dormers: a wall with a window standing up out of the slope, two cheeks
//! that go back into it, and a small roof.

use glam::Vec3;
use rimini_domain::on_roof::DormerRoof;

use super::{SUNK, Stand, face, wall_of};
use crate::building::{Style, WallPlane};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade, tint};

/// How steep the small roof of a dormer is, on both sides or on one.
const PITCH: (f32, f32) = (0.42, 0.16);
/// How far it reaches over the window and past the cheeks.
const EAVES: (f32, f32) = (0.18, 0.1);
/// How thick it is.
const THICK: f32 = 0.07;
/// The least wall there is over the tiles in front, in metres.
const LEAST_WALL: f32 = 0.35;
/// The window: how much wall is left beside it, under it and over it, and
/// the narrowest and the widest pane.
const MARGINS: (f32, f32, f32) = (0.16, 0.12, 0.1);
const PANE: (f32, f32) = (0.3, 1.3);

/// The colours and surfaces a dormer is made of.
struct Look {
    wall: Surface,
    colour: Tint,
    tiles: Tint,
}

/// Builds a dormer that looks the way it is told.
pub(super) fn dormer(
    stand: &Stand,
    roof: DormerRoof,
    style: &Style,
    tiles: Tint,
    chunk: &mut Chunk,
) {
    let look = Look {
        wall: wall_of(stand, style),
        colour: stand.thing.colour().map_or(style.wall_tint, tint),
        tiles,
    };
    // The tiles in front of the window: the wall begins there.
    let sill = stand.under[0].max(stand.under[3]);
    let front = stand.front();
    let across = stand.thing.wide();
    let (low, high) = match roof {
        DormerRoof::Gabled => {
            let top = stand.top().max(sill + LEAST_WALL + PITCH.0 * across * 0.5);
            let eaves = top - PITCH.0 * across * 0.5;
            gabled(stand, (eaves, top), &look, chunk);
            (sill, eaves)
        }
        DormerRoof::Lean => {
            let back = stand
                .top()
                .max(sill + LEAST_WALL + PITCH.1 * stand.thing.deep());
            let eaves = back - PITCH.1 * stand.thing.deep();
            lean(stand, (eaves, back), &look, chunk);
            (sill, eaves)
        }
    };
    let (bottom, head) = (low + MARGINS.1, high - MARGINS.2);
    let room = across - 2.0 * MARGINS.0;
    if head - bottom < 0.2 || room < PANE.0 {
        return;
    }
    // One window, or a row of them.
    let count = (room / PANE.1).ceil().clamp(1.0, 8.0);
    let pitch = room / count;
    for index in 0..count as usize {
        let from = MARGINS.0 + pitch * index as f32;
        front.panel(
            chunk.surface(Surface::Window),
            (from + 0.03, from + pitch - 0.03),
            (bottom, head),
            0.02,
            style.frame_tint,
            false,
        );
    }
}

/// The wall between two corners from the foot of the dormer up to a height
/// at each end.
fn wall(mesh: &mut MeshBuffer, stand: &Stand, side: usize, high: (f32, f32), look: &Look) {
    let (from, to) = (stand.corners[side], stand.corners[(side + 1) % 4]);
    let Some(along) = (to - from).try_normalize() else {
        return;
    };
    let foot = stand.under[side].min(stand.under[(side + 1) % 4]) - SUNK;
    WallPlane::new(from, along, 0.0).sloped(
        mesh,
        look.wall.tile_metres(),
        (0.0, from.distance(to)),
        (foot.min(high.0), foot.min(high.1)),
        high,
        look.colour,
    );
}

/// A sheet of roof with its thickness: tiles over it, wood under it and at
/// its edges. The corners go counter-clockwise seen from above.
fn sheet(corners: [Vec3; 4], look: &Look, open: [bool; 4], chunk: &mut Chunk) {
    let down = Vec3::Y * THICK;
    face(
        chunk.surface(Surface::RoofTiles),
        corners,
        Surface::RoofTiles.tile_metres(),
        look.tiles,
    );
    let [a, b, c, d] = corners.map(|corner| corner - down);
    let (mesh, tile) = (chunk.surface(Surface::Wood), Surface::Wood.tile_metres());
    let wood = shade(look.colour, 0.7);
    face(mesh, [d, c, b, a], tile, wood);
    for (index, corner) in corners.into_iter().enumerate() {
        let next = corners[(index + 1) % 4];
        if open[index] {
            face(mesh, [corner - down, next - down, next, corner], tile, wood);
        }
    }
}

/// Two slopes and the gables they end in.
fn gabled(stand: &Stand, (eaves, top): (f32, f32), look: &Look, chunk: &mut Chunk) {
    let mesh = chunk.surface(look.wall);
    let level = (eaves, eaves);
    for side in 0..4 {
        wall(mesh, stand, side, level, look);
    }
    let up = |corner: glam::Vec2, height: f32| rimini_domain::math::to_world(corner, height);
    let [ahead_left, behind_left, behind_right, ahead_right] = stand.corners;
    let tile = look.wall.tile_metres();
    for (from, to) in [(ahead_right, ahead_left), (behind_left, behind_right)] {
        let peak = up(from.midpoint(to), top);
        let along = (up(to, 0.0) - up(from, 0.0)).normalize_or(Vec3::X);
        mesh.triangle_mapped(
            [up(from, eaves), up(to, eaves), peak],
            along,
            -Vec3::Y,
            tile,
            look.colour,
        );
    }
    // The roof goes out over the window and past the cheeks.
    let towards = stand.thing.towards();
    let left = (ahead_left - ahead_right).normalize_or(glam::Vec2::X);
    let (out, past) = (towards * EAVES.0, left * EAVES.1);
    let drop = PITCH.0 * EAVES.1;
    let (front_top, back_top) = (
        up(ahead_left.midpoint(ahead_right) + out, top + THICK),
        up(behind_left.midpoint(behind_right), top + THICK),
    );
    let low = eaves - drop + THICK;
    sheet(
        [
            up(ahead_left + out + past, low),
            up(behind_left + past, low),
            back_top,
            front_top,
        ],
        look,
        [true, false, false, true],
        chunk,
    );
    sheet(
        [
            up(behind_right - past, low),
            up(ahead_right + out - past, low),
            front_top,
            back_top,
        ],
        look,
        [true, true, false, false],
        chunk,
    );
}

/// One slope that comes down over the window.
fn lean(stand: &Stand, (eaves, back): (f32, f32), look: &Look, chunk: &mut Chunk) {
    let mesh = chunk.surface(look.wall);
    for (side, high) in [
        (0, (eaves, back)),
        (1, (back, back)),
        (2, (back, eaves)),
        (3, (eaves, eaves)),
    ] {
        wall(mesh, stand, side, high, look);
    }
    let up = |corner: glam::Vec2, height: f32| rimini_domain::math::to_world(corner, height);
    let [ahead_left, behind_left, behind_right, ahead_right] = stand.corners;
    let towards = stand.thing.towards();
    let left = (ahead_left - ahead_right).normalize_or(glam::Vec2::X);
    let (out, past) = (towards * EAVES.0, left * EAVES.1);
    let low = eaves - PITCH.1 * EAVES.0 + THICK;
    sheet(
        [
            up(ahead_right + out - past, low),
            up(ahead_left + out + past, low),
            up(behind_left + past, back + THICK),
            up(behind_right - past, back + THICK),
        ],
        look,
        [true, true, true, true],
        chunk,
    );
}
