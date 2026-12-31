//! The front on the square: three arches under one cornice, the middle bay
//! forward between two pilasters, an attic with its tablet under a curved
//! gable, and a scroll on each side of it.

use core::f32::consts::PI;

use glam::Vec3;

use super::{ISTRIAN, Parts, Site, mirrored, moulded, plinth};
use crate::arcade::moulding::{BAND, Bed, CAPITAL, CORNICE, ears, scaled};
use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::{Frame, facing};
use crate::playhouse::{Hole, Span, archivolt, block, brick_tile, filled, lining, pierced, sheet};

/// How wide the ring of bricks round an arch is, and how far it stands out.
const RING: Span = (0.35, 0.05);
/// The attic: half its width, and its pilasters.
const ATTIC: (f32, Span) = (3.01, (1.86, 2.77));
/// How far the pilasters of the attic stand out.
const ATTIC_PROUD: f32 = 0.11;
/// The sunk panel of the attic: half its width, how far below the cornice
/// it ends, how deep it is.
const PANEL: (f32, f32, f32) = (1.41, 0.35, 0.06);
/// The tablet: half its width, and from where to where over the main
/// cornice. A smooth slab: what is written on the real one is not here.
const TABLET: (f32, Span) = (0.94, (0.4, 2.07));
/// The top of a scroll beside the attic, from it outwards: how far from the
/// axis, how high over the main cornice.
const SCROLL: [Span; 11] = [
    (3.01, 2.12),
    (3.12, 1.98),
    (3.35, 1.72),
    (3.71, 1.36),
    (4.08, 1.14),
    (4.46, 1.03),
    (4.84, 1.0),
    (5.17, 0.88),
    (5.42, 0.62),
    (5.62, 0.4),
    (5.76, 0.22),
];
/// The eye a scroll ends in: where its middle is, and its radius.
const EYE: (Span, f32) = ((6.02, 0.42), 0.37);

/// Builds the front.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    walls(site, parts);
    bases_and_imposts(site, parts);
    cornices(site, parts);
    slabs(site, parts);
    attic(site, parts);
    gable(site, parts);
    for side in [-1.0, 1.0] {
        scroll(site, side, parts);
    }
}

/// The arches of the front as holes in its wall.
fn holes(site: &Site) -> [Hole; 3] {
    let front = &site.measures.front;
    let (axis, side) = front.side;
    [(-axis, side), (0.0, front.middle), (axis, side)]
        .map(|(x, arch)| Hole::arched(x, arch.radius, site.low, arch.springing))
}

fn walls(site: &Site, parts: &mut Parts) {
    let front = &site.measures.front;
    let (frame, brick) = (&site.front, site.brick);
    let ((wide, forward), thick) = (front.forward, front.thick);
    let y = (site.low, site.measures.heights.cornice.1);
    let [left, middle, right] = holes(site);
    let mesh = &mut parts.brick;
    pierced(
        mesh,
        frame,
        (-1.0, 0.0),
        ((-front.half, -wide), y),
        &[left],
        brick,
    );
    pierced(
        mesh,
        frame,
        (-1.0, 0.0),
        ((wide, front.half), y),
        &[right],
        brick,
    );
    pierced(
        mesh,
        frame,
        (-1.0, -forward),
        ((-wide, wide), y),
        &[middle],
        brick,
    );
    let all = [left, middle, right];
    pierced(
        mesh,
        frame,
        (1.0, thick),
        ((-front.half, front.half), y),
        &all,
        brick,
    );
    lining(mesh, frame, &left, (0.0, thick), brick);
    lining(mesh, frame, &right, (0.0, thick), brick);
    lining(mesh, frame, &middle, (-forward, thick), brick);
    archivolt(mesh, frame, &left, RING, 0.0, brick);
    archivolt(mesh, frame, &right, RING, 0.0, brick);
    archivolt(mesh, frame, &middle, RING, -forward, brick);
    returns(mesh, frame, wide, (-forward, 0.0), y, brick);
    let ((from, to), proud) = front.order;
    for x in [(-to, -from), (from, to)] {
        let z = (-forward - proud, -forward);
        block(mesh, frame, [x, y, z], brick_tile(), brick);
    }
    // The top of the wall behind the cornice, at the foot of attic and scrolls.
    let lid = [
        (-front.half, 0.0),
        (front.half, 0.0),
        (front.half, thick),
        (-front.half, thick),
    ];
    let lid = lid.map(|(x, z)| frame.at(x, y.1, z));
    sheet(mesh, &lid, (Vec3::Y, frame.x), brick_tile(), brick);
}

/// The two short walls where a part `wide` to each side of the axis stands
/// forward.
fn returns(mesh: &mut MeshBuffer, frame: &Frame, wide: f32, z: Span, y: Span, colour: Tint) {
    for side in [-1.0, 1.0] {
        let x = wide * side;
        let corners = [(z.0, y.0), (z.1, y.0), (z.1, y.1), (z.0, y.1)];
        let corners = corners.map(|(z, y)| frame.at(x, y, z));
        sheet(
            mesh,
            &corners,
            (frame.x * side, frame.z),
            brick_tile(),
            colour,
        );
    }
}

/// The face of the front on the right of the axis, from the arch in the
/// middle to the one at the side: along it and into the wall.
fn stepped(site: &Site, from: f32, to: f32) -> Vec<Span> {
    let front = &site.measures.front;
    let ((near, far), proud) = front.order;
    let (wide, forward) = front.forward;
    let all = [
        (from, -forward),
        (near, -forward),
        (near, -forward - proud),
        (far, -forward - proud),
        (far, -forward),
        (wide, -forward),
        (wide, 0.0),
        (to, 0.0),
    ];
    all.to_vec()
}

fn bases_and_imposts(site: &Site, parts: &mut Parts) {
    let front = &site.measures.front;
    let (frame, brick, thick) = (&site.front, site.brick, front.thick);
    let (wide, forward) = front.forward;
    let (middle, (axis, side)) = (front.middle.radius, front.side);
    let (inner, outer) = (axis - side.radius, axis + side.radius);
    let level = Bed::level(frame, 0.0);
    let top = site.measures.heights.impost;
    let impost = scaled(&CAPITAL, 0.13, (top - 0.63, 0.63));
    let ((from, _), _) = front.order;
    // The two sides of the pier between two arches, and the pier at the end.
    let runs: [Vec<Span>; 3] = [
        vec![(middle, thick), (middle, -forward), (from, -forward)],
        vec![(wide, 0.0), (inner, 0.0), (inner, thick)],
        vec![(outer, thick), (outer, 0.0), (front.half, 0.0)],
    ];
    for run in &runs {
        for path in [run.clone(), mirrored(run)] {
            moulded(&mut parts.brick, &level, &path, &impost, false, brick);
        }
    }
    let mut pier = vec![(middle, thick)];
    pier.extend(stepped(site, middle, inner));
    pier.push((inner, thick));
    let end = vec![(outer, thick), (outer, 0.0), (front.half, 0.0)];
    let foot = plinth(site.low);
    for (path, closed) in [(pier, true), (end, false)] {
        for path in [path.clone(), mirrored(&path)] {
            moulded(&mut parts.brick, &level, &path, &foot, closed, brick);
        }
    }
}

fn cornices(site: &Site, parts: &mut Parts) {
    let front = &site.measures.front;
    let heights = &site.measures.heights;
    let level = Bed::level(&site.front, 0.0);
    // From one house to the other, round everything that stands forward.
    let right = stepped(site, 0.0, front.half);
    let mut whole = mirrored(&right);
    whole.pop();
    whole.extend(right.into_iter().skip(1));
    let (low, top) = heights.cornice;
    let cornice = scaled(&CORNICE, 0.38, (low, top - low));
    let mesh = &mut parts.brick;
    moulded(mesh, &level, &whole, &cornice, false, site.brick);
    let (foot, head) = heights.capital;
    for fillet in [head - 0.07, head + 0.25] {
        let fillet = scaled(&BAND, 0.045, (fillet, 0.055));
        moulded(mesh, &level, &whole, &fillet, false, site.brick);
    }
    // The capitals: round the pilaster and the wall it stands on.
    let ((from, _), _) = front.order;
    let mut around = stepped(site, from - 0.02, front.forward.0);
    around.pop();
    let capital = scaled(&CAPITAL, 0.15, (foot, head - foot));
    let necking = scaled(&BAND, 0.045, (foot - 0.33, 0.07));
    for path in [around.clone(), mirrored(&around)] {
        moulded(mesh, &level, &path, &capital, false, site.brick);
        moulded(mesh, &level, &path, &necking, false, site.brick);
    }
}

/// The two slabs of Istrian stone let into the cornice over the pilasters.
fn slabs(site: &Site, parts: &mut Parts) {
    let front = &site.measures.front;
    let ((from, to), proud) = front.order;
    let face = -front.forward.1 - proud - 0.385;
    let top = site.measures.heights.cornice.1;
    for x in [(-to, -from), (from, to)] {
        let slab = [x, (top - 0.13, top - 0.01), (face, face + 0.2)];
        block(&mut parts.stone, &site.front, slab, 2.4, ISTRIAN);
    }
}

fn attic(site: &Site, parts: &mut Parts) {
    let front = &site.measures.front;
    let heights = &site.measures.heights;
    let (frame, brick, thick) = (&site.front, site.brick, front.thick);
    let forward = front.forward.1;
    let (half, (from, to)) = ATTIC;
    let y = (heights.cornice.1, heights.attic.1);
    let mesh = &mut parts.brick;
    let (wide, below, deep) = PANEL;
    let panel = Hole::square(0.0, wide * 2.0, (y.0 + 0.1, heights.attic.0 - below));
    pierced(
        mesh,
        frame,
        (-1.0, -forward),
        ((-half, half), y),
        &[panel],
        brick,
    );
    lining(mesh, frame, &panel, (-forward, deep - forward), brick);
    filled(mesh, frame, &panel, deep - forward, (brick_tile(), brick));
    pierced(mesh, frame, (1.0, thick), ((-half, half), y), &[], brick);
    returns(mesh, frame, half, (-forward, thick), y, brick);
    for x in [(-to, -from), (from, to)] {
        let z = (-forward - ATTIC_PROUD, -forward);
        block(
            mesh,
            frame,
            [x, (y.0, heights.attic.0), z],
            brick_tile(),
            brick,
        );
    }
    let out = -forward - ATTIC_PROUD;
    let right = [
        (0.0, -forward),
        (from, -forward),
        (from, out),
        (to, out),
        (to, -forward),
        (half, -forward),
        (half, thick),
    ];
    let mut path = mirrored(&right);
    path.pop();
    path.extend(right.into_iter().skip(1));
    let (low, top) = heights.attic;
    let cornice = scaled(&CORNICE, 0.3, (low, top - low));
    let level = Bed::level(frame, 0.0);
    moulded(mesh, &level, &path, &cornice, false, brick);
    let (wide, (low, high)) = TABLET;
    let z = (deep - forward - 0.05, deep - forward);
    let slab = [(-wide, wide), (y.0 + low, y.0 + high), z];
    block(&mut parts.stone, frame, slab, 2.4, ISTRIAN);
}

/// The curved gable over the attic: what it closes, and its cornice.
fn gable(site: &Site, parts: &mut Parts) {
    const THICK: f32 = 0.25;
    let front = &site.measures.front;
    let heights = &site.measures.heights;
    let (frame, brick) = (&site.front, site.brick);
    let (forward, foot) = (front.forward.1, heights.attic.1 - 0.02);
    let half = ATTIC.0 + 0.12;
    let rise = heights.top - THICK - foot;
    let radius = (half * half + rise * rise) / (2.0 * rise);
    let turn = (half / radius).asin();
    let arc: Vec<Span> = (0..=16)
        .map(|step| {
            let angle = turn * (1.0 - step as f32 / 8.0);
            let (sin, cos) = angle.sin_cos();
            (radius * sin, foot + rise - radius * (1.0 - cos))
        })
        .collect();
    for (side, z) in [(-1.0, -forward), (1.0, front.thick)] {
        let face: Vec<Vec3> = arc.iter().map(|&(x, y)| frame.at(x, y, z)).collect();
        let look = (frame.z * side, frame.x * -side);
        sheet(&mut parts.brick, &face, look, brick_tile(), brick);
    }
    let back = -forward - front.thick;
    let profile = [
        (0.0, back),
        (0.0, 0.1),
        (0.07, 0.13),
        (0.11, 0.28),
        (0.19, 0.33),
        (THICK, 0.35),
        (THICK, back),
    ];
    let bed = Bed::upright(frame, -forward);
    moulded(&mut parts.brick, &bed, &arc, &profile, false, brick);
}

/// A scroll beside the attic: a wing of wall that comes down in a curve
/// under a course of bricks on edge, and ends in a spiral.
fn scroll(site: &Site, side: f32, parts: &mut Parts) {
    let (frame, brick) = (&site.front, site.brick);
    let thick = site.measures.front.thick * 0.8;
    let base = site.measures.heights.cornice.1;
    let mut outline: Vec<Span> = SCROLL.iter().map(|&(x, y)| (x * side, base + y)).collect();
    let last = SCROLL[SCROLL.len() - 1].0;
    let coping: Vec<Span> = if side > 0.0 {
        outline.iter().rev().copied().collect()
    } else {
        outline.clone()
    };
    outline.extend([(last * side, base), (SCROLL[0].0 * side, base)]);
    let mesh = &mut parts.brick;
    for (look, z) in [(-1.0, 0.0), (1.0, thick)] {
        for ear in ears(&outline) {
            let corners = ear.map(|at| frame.at(outline[at].0, outline[at].1, z));
            facing(mesh, corners, frame.z * look, frame.x, brick_tile(), brick);
        }
    }
    let edge = [(-0.1, -thick), (-0.1, 0.05), (0.03, 0.05), (0.03, -thick)];
    let bed = Bed::upright(frame, 0.0);
    moulded(mesh, &bed, &coping, &edge, false, shade(brick, 0.95));
    eye(frame, side, base, thick, mesh, brick);
}

/// The spiral a scroll ends in: a drum on its side, with a coil on its face.
fn eye(frame: &Frame, side: f32, base: f32, thick: f32, mesh: &mut MeshBuffer, brick: Tint) {
    let ((x, y), radius) = EYE;
    let middle = (x * side, base + y);
    let round = |turn: f32, radius: f32| {
        let (sin, cos) = turn.sin_cos();
        (middle.0 + side * radius * cos, middle.1 + radius * sin)
    };
    let count = 16;
    let ring: Vec<Span> = (0..count)
        .map(|step| round(step as f32 * 2.0 * PI / count as f32, radius))
        .collect();
    let face: Vec<Vec3> = ring.iter().map(|&(x, y)| frame.at(x, y, -0.04)).collect();
    let dark = shade(brick, 0.8);
    sheet(mesh, &face, (-frame.z, frame.x), brick_tile(), dark);
    for at in 0..ring.len() {
        let (a, b) = (ring[at], ring[(at + 1) % ring.len()]);
        let out = frame.x * (f32::midpoint(a.0, b.0) - middle.0)
            + Vec3::Y * (f32::midpoint(a.1, b.1) - middle.1);
        let corners = [(a, -0.04), (b, -0.04), (b, thick), (a, thick)];
        let corners = corners.map(|((x, y), z)| frame.at(x, y, z));
        sheet(mesh, &corners, (out, frame.z), brick_tile(), brick);
    }
    // One turn and a half, from the rim in: a rib of bricks.
    let coil: Vec<Span> = (0..=20)
        .map(|step| {
            let part = step as f32 / 20.0;
            round(PI * (1.0 - 3.0 * part), radius * (1.0 - 0.72 * part))
        })
        .collect();
    let path: Vec<Span> = if side > 0.0 {
        coil
    } else {
        coil.into_iter().rev().collect()
    };
    let rib = [(-0.035, 0.0), (-0.035, 0.05), (0.035, 0.05), (0.035, 0.0)];
    let bed = Bed::upright(frame, -0.04);
    moulded(mesh, &bed, &path, &rib, false, brick);
}
