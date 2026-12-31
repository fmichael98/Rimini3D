//! The portico: its floor, a groin vault over each bay, the wall at its
//! back with a door in every bay and a half-round light over it.

use core::f32::consts::PI;

use glam::Vec3;

use super::flank::half_round;
use super::front::glazed;
use super::{DOORS, Hole, Parts, Site, Span, VAULT, block, filled, floor, lining, pierced, wall};
use crate::mesh::{MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::facing;

/// Straight pieces in a half circle of the vaults.
const PIECES: usize = 10;
/// How wide the strip of vault between two bays is.
const RIB: f32 = 1.2;
/// How far into the wall at the back a door stands.
const DOOR_IN: f32 = 0.35;
/// The two frames of a door: the inner one of red wood, the outer one of
/// pale plaster; how wide each.
const FRAMES: (f32, f32) = (0.3, 0.42);
/// The red wood round the doors.
const RED: Tint = [0.2, 0.045, 0.03, 1.0];

/// Builds the portico.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let (facade, frame, half) = (&site.measures.facade, &site.frame, site.half());
    let ground = (
        (-half, half),
        (
            rimini_domain::floor::theatre::floor_edge(site.house),
            facade.back,
        ),
    );
    let look = (true, Surface::Slabs.tile_metres());
    floor(
        &mut parts.paving,
        frame,
        ground,
        0.0,
        look,
        [0.86, 0.82, 0.76, 1.0],
    );
    // The inner face of the wall of the arches.
    let holes: Vec<Hole> = site
        .house
        .axes()
        .map(|axis| {
            let arches = &facade.arches;
            Hole::arched(axis, arches.width * 0.5, arches.sill, arches.springing)
        })
        .collect();
    let inside = (-half + facade.thick, half - facade.thick);
    let whole = (inside, (0.0, facade.lower.head));
    let inner = (1.0, facade.wall + facade.thick);
    pierced(
        &mut parts.brick,
        frame,
        inner,
        whole,
        &holes,
        shade(site.brick, 0.95),
    );
    at_the_back(site, inside, parts);
    vaults(site, inside, &mut parts.plaster);
}

/// The wall at the back, its doors and the lights over them.
fn at_the_back(site: &Site, inside: Span, parts: &mut Parts) {
    let (facade, frame) = (&site.measures.facade, &site.frame);
    let (doors, z) = (&facade.doors, facade.back);
    let middle = facade.bays / 2;
    let openings: Vec<(Hole, Hole)> = site
        .house
        .axes()
        .zip(0_u8..)
        .map(|(axis, bay)| {
            let in_the_middle = facade.bays % 2 == 1 && bay == middle;
            let (wide, high) = if in_the_middle {
                doors.middle
            } else {
                doors.size
            };
            let door = Hole::square(axis, wide, (0.0, high));
            (door, half_round(axis, doors.light.0, doors.light.1))
        })
        .collect();
    // Brick up to where the lights begin, plaster like the vaults above.
    let below: Vec<Hole> = openings.iter().map(|(door, _)| *door).collect();
    let over: Vec<Hole> = openings.iter().map(|(_, light)| *light).collect();
    let springing = doors.light.1;
    let warm = tint(VAULT);
    let low = (inside, (0.0, springing));
    pierced(
        &mut parts.brick,
        frame,
        (-1.0, z),
        low,
        &below,
        shade(site.brick, 0.9),
    );
    let high = (inside, (springing, facade.lower.head));
    pierced(
        &mut parts.plaster,
        frame,
        (-1.0, z),
        high,
        &over,
        shade(warm, 0.95),
    );
    let ledge = [inside, (springing - 0.2, springing), (z - 0.1, z)];
    block(
        &mut parts.brick,
        frame,
        ledge,
        super::brick_tile(),
        shade(site.brick, 0.8),
    );
    for (door, light) in &openings {
        lining(&mut parts.plaster, frame, light, (z, z + 0.3), warm);
        glazed(parts, frame, light, z + 0.3, (1, 1));
        lining(&mut parts.wood, frame, door, (z, z + DOOR_IN), RED);
        let leaf = (Surface::Wood.tile_metres(), DOORS);
        filled(&mut parts.wood, frame, door, z + DOOR_IN, leaf);
        let axis = f32::midpoint(door.x.0, door.x.1);
        let joint = (axis - 0.02, axis + 0.02);
        wall(
            &mut parts.wood,
            frame,
            joint,
            door.y,
            z + DOOR_IN - 0.01,
            shade(DOORS, 0.4),
        );
        surround(site, door, z, parts);
    }
}

/// The two frames round a door, the red one inside the pale one.
fn surround(site: &Site, door: &Hole, z: f32, parts: &mut Parts) {
    let frame = &site.frame;
    let top = site.measures.facade.doors.light.1 - 0.22;
    let ring = |mesh: &mut MeshBuffer, near: f32, wide: f32, proud: f32, colour: Tint| {
        let (x0, x1, y) = (door.x.0 - near, door.x.1 + near, (door.y.1 + near).min(top));
        let head = (y + wide).min(top);
        let deep = (z - proud, z);
        let pieces = [
            [(x0 - wide, x0), (0.0, head), deep],
            [(x1, x1 + wide), (0.0, head), deep],
            [(x0, x1), (y, head), deep],
        ];
        for piece in pieces {
            block(mesh, frame, piece, 1.2, colour);
        }
    };
    ring(&mut parts.wood, 0.0, FRAMES.0, 0.07, RED);
    let pale = shade(tint(VAULT), 0.98);
    ring(&mut parts.plaster, FRAMES.0, FRAMES.1, 0.05, pale);
}

/// A groin vault over every bay — two barrels that cross, as high as one
/// another — and between two bays a strip of the barrel that goes from the
/// pier to the wall at the back.
fn vaults(site: &Site, inside: Span, plaster: &mut MeshBuffer) {
    let (facade, frame) = (&site.measures.facade, &site.frame);
    let radius = (site.house.spacing() - RIB) * 0.5;
    let (near, far) = (facade.wall + facade.thick, facade.back);
    let (middle, half) = (f32::midpoint(near, far), (far - near) * 0.5);
    let springing = facade.arches.springing;
    // Just under what the entablature stands on, whatever the bays are.
    let rise = radius.min(facade.lower.head - springing - 0.05);
    let turn = |piece: usize| (piece as f32 * PI / PIECES as f32).sin_cos();
    let warm = tint(VAULT);
    let tile = Surface::Plaster.tile_metres();
    let mut lay = |corners: [Vec3; 3], heart: Vec3| {
        let centre = (corners[0] + corners[1] + corners[2]) / 3.0;
        let away = (centre - heart).normalize_or(Vec3::Y);
        // The light comes in from the arches: the web that looks away is dimmer.
        let light = 0.9 + 0.1 * away.dot(frame.z).abs() - 0.06 * away.y;
        facing(
            plaster,
            corners,
            heart - centre,
            frame.x,
            tile,
            shade(warm, light),
        );
    };
    let mut edges = vec![inside.0];
    for axis in site.house.axes() {
        edges.extend([axis - radius, axis + radius]);
        let point = |across: usize, inwards: usize| {
            let ((sin_x, cos_x), (sin_z, cos_z)) = (turn(across), turn(inwards));
            frame.at(
                axis - radius * cos_x,
                springing + rise * sin_x.max(sin_z),
                middle - half * cos_z,
            )
        };
        let heart = frame.at(axis, springing - 1.0, middle);
        for across in 0..PIECES {
            for inwards in 0..PIECES {
                let (a, b) = (point(across, inwards), point(across + 1, inwards));
                let (c, d) = (point(across + 1, inwards + 1), point(across, inwards + 1));
                // Each piece is cut along the groin that crosses it, if one does.
                if across + inwards + 1 == PIECES {
                    lay([a, b, d], heart);
                    lay([b, c, d], heart);
                } else {
                    lay([a, b, c], heart);
                    lay([a, c, d], heart);
                }
            }
        }
    }
    edges.push(inside.1);
    for strip in edges.chunks(2) {
        let (from, to) = (strip[0], strip[1]);
        if to - from < 1e-3 {
            continue;
        }
        let heart = frame.at(f32::midpoint(from, to), springing - 1.0, middle);
        for piece in 0..PIECES {
            let at = |x: f32, piece: usize| {
                let (sin, cos) = turn(piece);
                frame.at(x, springing + rise * sin, middle - half * cos)
            };
            let (a, b) = (at(from, piece), at(to, piece));
            let (c, d) = (at(to, piece + 1), at(from, piece + 1));
            lay([a, b, c], heart);
            lay([a, c, d], heart);
        }
    }
}
