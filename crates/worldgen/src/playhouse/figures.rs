//! The figures of stone on the gable: a lyre at its top, a winged beast at
//! each end. Shapes that read from the square, not portraits of the real
//! ones: from down there nobody has photographed them closely enough.

use glam::Vec3;

use super::{Parts, Site, block, brick_tile, sheet};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::Frame;
use crate::turned::bar;

/// A pedestal of brick with a slab of stone on it; returns its top.
fn pedestal(
    site: &Site,
    frame: &Frame,
    (x, y): (f32, f32),
    (half, high): (f32, f32),
    parts: &mut Parts,
) -> f32 {
    let deep = (0.05, 0.05 + half * 1.6);
    let body = [(x - half, x + half), (y - 0.9, y + high), deep];
    block(&mut parts.brick, frame, body, brick_tile(), site.brick);
    let slab = [
        (x - half - 0.08, x + half + 0.08),
        (y + high, y + high + 0.12),
        (deep.0 - 0.08, deep.1 + 0.08),
    ];
    block(&mut parts.stone, frame, slab, 1.0, site.stone);
    y + high + 0.12
}

/// A lyre: a base of leaves, two arms that curve out and back, the bar
/// across them and the strings.
pub(super) fn lyre(site: &Site, frame: &Frame, place: (f32, f32), high: f32, parts: &mut Parts) {
    let foot = pedestal(site, frame, place, (0.75, 0.35), parts);
    let stone = &mut parts.stone;
    let tint = site.stone;
    let tile = Surface::Marble.tile_metres();
    let deep = 0.6;
    let at = |x: f32, up: f32| frame.at(place.0 + x * high, foot + up * high, deep);
    // The leaves it stands on.
    for (x, wide, up) in [(-0.24, 0.15, 0.13), (0.0, 0.2, 0.16), (0.24, 0.15, 0.13)] {
        let radii = Vec3::new(wide, up, 0.12) * high;
        stone.blob(at(x, up * 0.8), radii, tile, tint, 0.8);
    }
    let arm = [
        (0.07, 0.24, 0.045),
        (0.25, 0.4, 0.05),
        (0.27, 0.56, 0.045),
        (0.17, 0.74, 0.04),
        (0.2, 0.9, 0.035),
        (0.27, 0.98, 0.03),
    ];
    for side in [-1.0, 1.0] {
        for pair in arm.windows(2) {
            let ((x0, y0, r0), (x1, y1, r1)) = (pair[0], pair[1]);
            let radii = (r0 * high, r1 * high);
            bar(stone, at(x0 * side, y0), at(x1 * side, y1), radii, 7, tint);
        }
        let tip = Vec3::splat(0.045 * high);
        stone.blob(at(0.27 * side, 0.98), tip, tile, tint, 0.85);
    }
    let thin = 0.03 * high;
    bar(
        stone,
        at(-0.27, 0.86),
        at(0.27, 0.86),
        (thin, thin),
        6,
        tint,
    );
    for string in [-1.5, -0.5, 0.5, 1.5] {
        let x = string * 0.06;
        let thin = 0.009 * high;
        bar(
            stone,
            at(x, 0.26),
            at(x, 0.86),
            (thin, thin),
            4,
            shade(tint, 0.9),
        );
    }
}

/// A winged beast lying on its pedestal, its head towards the end of the
/// gable (`side`).
pub(super) fn beast(
    site: &Site,
    frame: &Frame,
    place: (f32, f32),
    (high, side): (f32, f32),
    parts: &mut Parts,
) {
    let foot = pedestal(site, frame, place, (0.62, 0.45), parts);
    let stone = &mut parts.stone;
    let tint = site.stone;
    let deep = 0.55;
    let at = |x: f32, up: f32, z: f32| {
        frame.at(place.0 + x * side * high, foot + up * high, deep + z * high)
    };
    let lump = |mesh: &mut MeshBuffer, (x, up): (f32, f32), radii: [f32; 3]| {
        let [along, tall, across] = radii;
        // The beast lies along the front: its length follows the frame.
        let way = frame.x.abs() * along + frame.z.abs() * across;
        let radii = Vec3::new(way.x.max(0.02), tall, way.z.max(0.02)) * high;
        mesh.blob(
            at(x, up, 0.0),
            radii,
            Surface::Marble.tile_metres(),
            tint,
            0.75,
        );
    };
    // Haunches, chest, neck, head.
    lump(stone, (-0.28, 0.2), [0.26, 0.2, 0.17]);
    lump(stone, (0.16, 0.3), [0.24, 0.26, 0.17]);
    lump(stone, (0.34, 0.86), [0.13, 0.12, 0.1]);
    bar(
        stone,
        at(0.22, 0.4, 0.0),
        at(0.33, 0.84, 0.0),
        (0.15 * high, 0.09 * high),
        8,
        tint,
    );
    bar(
        stone,
        at(0.4, 0.86, 0.0),
        at(0.54, 0.8, 0.0),
        (0.06 * high, 0.015 * high),
        6,
        tint,
    );
    for z in [-0.1, 0.1] {
        bar(
            stone,
            at(0.2, 0.07, z),
            at(0.56, 0.05, z),
            (0.06 * high, 0.05 * high),
            6,
            tint,
        );
    }
    // The wings, a plate at each flank that rises behind the neck.
    for z in [-0.19, 0.19] {
        wing(stone, &|x, up| at(x, up, z), frame.z * z.signum(), tint);
    }
    bar(
        stone,
        at(-0.5, 0.16, 0.0),
        at(-0.62, 0.52, 0.0),
        (0.05 * high, 0.03 * high),
        6,
        tint,
    );
}

/// A wing seen from both sides.
fn wing(mesh: &mut MeshBuffer, at: &dyn Fn(f32, f32) -> Vec3, out: Vec3, tint: Tint) {
    let outline: [(f32, f32); 6] = [
        (0.2, 0.3),
        (0.12, 0.62),
        (-0.12, 0.92),
        (-0.42, 0.98),
        (-0.5, 0.7),
        (-0.3, 0.36),
    ];
    let corners = outline.map(|(x, up)| at(x, up));
    let tile = Surface::Marble.tile_metres();
    let along = (corners[3] - corners[0]).normalize_or(Vec3::X);
    for (toward, tint) in [(out, tint), (-out, shade(tint, 0.85))] {
        sheet(mesh, &corners, (toward, along), tile, tint);
    }
}
