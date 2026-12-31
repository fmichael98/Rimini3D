//! What stands in the hall: the two counters of stone on their feet, a
//! fountain in every corner with its dolphin (an animal of stone like any
//! other, not a portrait of those there), the posts at the rear.

use core::f32::consts::PI;

use glam::{Vec2, Vec3};
use rimini_domain::loggia::{DRUMS, FOUNTAIN, POSTS};
use rimini_domain::rng::DetRng;

use super::{ISTRIAN, Parts, Site};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, facing};
use crate::playhouse::{Hole, Span, block, brick_tile, lining, pierced, sheet};

/// How long a slab of a counter is, and how thick.
const SLAB: Span = (3.1, 0.2);
/// The distance from a pier under a counter to the next.
const PITCH: f32 = 1.5;
/// The foot of a counter: how thick along it, how far back from its edges.
const FOOT: Span = (0.42, 0.09);
/// The niche of a fountain: how far from the edges of its wall, where its
/// curved head starts, how much that rises, how deep it is.
const NICHE: (f32, f32, f32, f32) = (0.05, 1.5, 0.2, 0.07);
/// Plaster of the niches.
const PLASTER: Tint = [0.62, 0.55, 0.46, 1.0];

/// Builds everything that stands there.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    counters(site, parts);
    for corner in site.hall.corners() {
        fountain(site, corner, parts);
    }
    posts(site, parts);
}

fn counters(site: &Site, parts: &mut Parts) {
    let Some(counters) = site.measures.counters else {
        return;
    };
    for side in [-1.0, 1.0] {
        let across = (counters.across.0 * side, counters.across.1 * side);
        for row in site.hall.rows(&counters) {
            counter(site, across, counters.height, row, parts);
        }
    }
}

/// A row of slabs, each worn in its own way, on its piers of brick.
fn counter(site: &Site, (near, far): Span, (high, low): Span, (from, to): Span, parts: &mut Parts) {
    let room = &site.room;
    let middle = f32::midpoint(near, far);
    let count = ((to - from) / SLAB.0).round().max(1.0) as usize;
    let step = (to - from) / count as f32;
    let mut dice =
        DetRng::new(site.seed ^ u64::from((near + 40.0) as u32) ^ (u64::from(from as u32) << 8));
    let ground = |s: f32| site.ground(room, middle, s);
    for piece in 0..count {
        let s = (
            from + step * piece as f32,
            from + step * (piece as f32 + 1.0),
        );
        let level = ground(f32::midpoint(s.0, s.1)) + dice.range(-0.003, 0.003);
        let ends = (
            // One against the other: from the aisle it is one long table.
            s.0 + dice.range(0.0005, 0.0015),
            s.1 - dice.range(0.0005, 0.0015),
        );
        let edge = (near + dice.range(-0.004, 0.004), level + low);
        let colour = shade(site.stone, dice.range(0.92, 1.0));
        top(
            &mut parts.stone,
            room,
            (edge, (far, level + high)),
            ends,
            colour,
        );
    }
    let piers = ((to - from) / PITCH).round().max(1.0) as usize;
    for pier in 0..=piers {
        let part = pier as f32 / piers as f32;
        let s = from + 0.3 + (to - from - 0.6) * part;
        foot(site, (near, far), s, ground(s) + low - SLAB.1 + 0.02, parts);
    }
}

/// A slab of a counter, which leans towards the aisle.
fn top(mesh: &mut MeshBuffer, room: &Frame, (near, far): (Span, Span), s: Span, colour: Tint) {
    let down = |(x, y): Span| (x, y - SLAB.1);
    let at = |(x, y): Span, s: f32| room.at(x, y, s);
    let faces = [
        ([near, far], Vec3::Y),
        ([down(near), down(far)], -Vec3::Y),
        ([near, down(near)], room.x * (near.0 - far.0)),
        ([far, down(far)], room.x * (far.0 - near.0)),
    ];
    for ([a, b], toward) in faces {
        let corners = [at(a, s.0), at(b, s.0), at(b, s.1), at(a, s.1)];
        sheet(mesh, &corners, (toward, room.z), 2.4, colour);
    }
    for (s, side) in [(s.0, -1.0), (s.1, 1.0)] {
        let corners = [at(near, s), at(far, s), at(down(far), s), at(down(near), s)];
        sheet(mesh, &corners, (room.z * side, room.x), 2.4, colour);
    }
}

/// A foot of a counter: a pier of bricks, and at its foot a small arch of
/// pale stone through which the channel runs.
fn foot(site: &Site, (near, far): Span, s: f32, top: f32, parts: &mut Parts) {
    /// The arch: half its opening, its stone, how high both are.
    const ARCH: (f32, f32, f32, f32) = (0.12, 0.05, 0.13, 0.19);
    let (thick, back) = FOOT;
    let (low, high) = (near.min(far) + back, near.max(far) - back);
    let middle = f32::midpoint(low, high);
    let along = (s - thick * 0.5, s + thick * 0.5);
    let ground = site.ground(&site.room, middle, s);
    let (open, wide, under, over) = ARCH;
    let brick = shade(site.brick, 0.62);
    let over = ground + over;
    let mesh = &mut parts.brick;
    block(
        mesh,
        &site.room,
        [(low, high), (over, top), along],
        brick_tile(),
        brick,
    );
    let stone = shade(site.stone, 0.95);
    let proud = (along.0 - 0.015, along.1 + 0.015);
    let head = [
        (middle - open - wide, middle + open + wide),
        (ground + under, over),
        proud,
    ];
    block(&mut parts.stone, &site.room, head, 2.4, stone);
    for side in [-1.0, 1.0] {
        let (a, b) = (middle + open * side, middle + (open + wide) * side);
        let jamb = [(a.min(b), a.max(b)), (ground - 0.03, ground + under), proud];
        block(&mut parts.stone, &site.room, jamb, 2.4, stone);
        let end = if side < 0.0 { low } else { high };
        let rest = [(b.min(end), b.max(end)), (ground - 0.03, over), along];
        block(&mut parts.brick, &site.room, rest, brick_tile(), brick);
    }
}

fn fountain(site: &Site, [a, b, corner]: [Vec2; 3], parts: &mut Parts) {
    let middle = a.midpoint(b);
    let mut along = (b - a).normalize_or(Vec2::X);
    // The frame looks into the room, away from the corner.
    let behind = Vec2::new(-along.y, along.x);
    if behind.dot(corner - middle) < 0.0 {
        along = -along;
    }
    let frame = Frame::new(middle, along);
    let half = a.distance(b) * 0.5;
    let ground = (site.land)(middle);
    let (edge, spring, rise, deep) = NICHE;
    let wide = half - edge;
    let brick = site.brick;
    let y = (site.low, site.measures.heights.eaves.1);
    let hole = Hole::square(0.0, wide * 2.0, (ground, ground + spring + rise));
    let mesh = &mut parts.brick;
    pierced(
        mesh,
        &frame,
        (-1.0, 0.0),
        ((-half, half), y),
        &[hole],
        brick,
    );
    lining(mesh, &frame, &hole, (0.0, deep), brick);
    // The bricks over the curved head of the niche.
    let crown = |x: f32| ground + spring + rise * (1.0 - (x / wide).powi(2));
    for step in 0..8 {
        let x = [step, step + 1].map(|step| wide * (step as f32 / 4.0 - 1.0));
        let head = ground + spring + rise;
        let piece = [
            (x[0], crown(x[0])),
            (x[1], crown(x[1])),
            (x[1], head),
            (x[0], head),
        ];
        let corners = piece.map(|(x, y)| frame.at(x, y, 0.0));
        sheet(mesh, &corners, (-frame.z, frame.x), brick_tile(), brick);
    }
    // Plaster: black and green where the water splashes, damp above it.
    let moss = [0.035, 0.045, 0.02, 1.0];
    let damp = [0.3, 0.27, 0.22, 1.0];
    let bands = [
        (0.0, moss),
        (FOUNTAIN.3 + 0.1, moss),
        (FOUNTAIN.3 + 0.2, damp),
        (FOUNTAIN.3 + 0.45, PLASTER),
        (spring + rise, PLASTER),
    ];
    for pair in bands.windows(2) {
        let ((low, below), (high, above)) = (pair[0], pair[1]);
        let at = |x: f32, y: f32| frame.at(x, ground + y, deep);
        let corners = [
            at(-wide, low),
            at(wide, low),
            at(wide, high),
            at(-wide, high),
        ];
        blended(
            &mut parts.plaster,
            corners,
            (-frame.z, frame.x),
            [below, below, above, above],
        );
    }
    bowl(&frame, ground, parts);
    dolphin(&frame, ground, deep, site.stone, parts);
}

/// A flat face whose colour flows from corner to corner.
fn blended(
    mesh: &mut MeshBuffer,
    corners: [Vec3; 4],
    (toward, along): (Vec3, Vec3),
    tints: [Tint; 4],
) {
    for mut turn in [[0, 1, 2], [0, 2, 3]] {
        let [a, b, c] = turn.map(|at| corners[at]);
        if (b - a).cross(c - a).dot(toward) < 0.0 {
            turn.swap(1, 2);
        }
        let points = turn.map(|at| corners[at]);
        let uvs = points.map(|point| Vec2::new(point.dot(along), -point.y) / 3.0);
        mesh.triangle_tinted(points, uvs, turn.map(|at| tints[at]));
    }
}

/// Half a bowl against the wall, on its foot, with water in it.
fn bowl(frame: &Frame, ground: f32, parts: &mut Parts) {
    const PARTS: usize = 20;
    let (radius, rim) = (FOUNTAIN.2, FOUNTAIN.3);
    let profile = [
        (0.4, -0.03),
        (0.4, 0.1),
        (0.3, 0.13),
        (0.31, 0.2),
        (radius - 0.06, rim - 0.12),
        (radius, rim - 0.09),
        (radius, rim),
        (radius - 0.08, rim),
        (radius - 0.13, rim - 0.12),
    ];
    let round = |step: usize, (r, y): Span| {
        let (sin, cos) = (PI * step as f32 / PARTS as f32).sin_cos();
        frame.at(r * cos, ground + y, -r * sin)
    };
    let grey = [0.3, 0.3, 0.29, 1.0];
    let green = [0.07, 0.09, 0.035, 1.0];
    for step in 0..PARTS {
        for (at, pair) in profile.windows(2).enumerate() {
            let colour = if at == 7 { green } else { grey };
            let corners = [
                round(step, pair[0]),
                round(step + 1, pair[0]),
                round(step + 1, pair[1]),
                round(step, pair[1]),
            ];
            let out = round(step, (1.0, 0.0)) + round(step + 1, (1.0, 0.0))
                - round(step, (0.0, 0.0)) * 2.0;
            // The side of the stone: out of the bowl on its outside, up on
            // the rim, inwards within it.
            let (dr, dy) = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
            let toward = out.normalize_or(Vec3::Y) * dy - Vec3::Y * dr;
            sheet(&mut parts.stone, &corners, (toward, frame.x), 2.4, colour);
        }
        let water = (radius - 0.12, rim - 0.11);
        let corners = [
            frame.at(0.0, ground + water.1, 0.0),
            round(step, water),
            round(step + 1, water),
        ];
        let tile = Surface::Water.tile_metres();
        facing(
            &mut parts.water,
            corners,
            Vec3::Y,
            frame.x,
            tile,
            [0.3, 0.17, 0.08, 1.0],
        );
    }
}

/// A dolphin of stone, head down, its body in a curve and its tail in the
/// air.
fn dolphin(frame: &Frame, ground: f32, deep: f32, stone: Tint, parts: &mut Parts) {
    /// Along the body: how far aside, how high, how far out, how thick.
    const BODY: [[f32; 4]; 10] = [
        [0.0, 0.93, 0.24, 0.03],
        [0.0, 0.95, 0.2, 0.075],
        [0.0, 1.0, 0.15, 0.11],
        [0.0, 1.06, 0.12, 0.12],
        [-0.01, 1.13, 0.11, 0.105],
        [-0.02, 1.2, 0.1, 0.085],
        [0.0, 1.27, 0.09, 0.066],
        [0.025, 1.33, 0.08, 0.05],
        [0.03, 1.38, 0.075, 0.036],
        [0.02, 1.42, 0.07, 0.02],
    ];
    let colour = shade(stone, 0.85);
    let line = BODY.map(|[x, y, out, thick]| (frame.at(x, ground + y, deep - out), thick));
    tube(&mut parts.stone, &line, frame.x, colour);
    let mut fin = |x: f32, y: f32, out: f32, size: [f32; 3]| {
        let centre = frame.at(x, ground + y, deep - out);
        let size = Vec3::from_array(size);
        parts.stone.blob(centre, size, 2.4, colour, 0.85);
    };
    // Its fins, and the two lobes of its tail.
    fin(-0.14, 1.03, 0.08, [0.07, 0.075, 0.05]);
    fin(0.14, 1.03, 0.08, [0.07, 0.075, 0.05]);
    fin(-0.06, 1.43, 0.07, [0.085, 0.035, 0.05]);
    fin(0.1, 1.45, 0.07, [0.085, 0.04, 0.05]);
    // The jet, from the mouth to the bowl.
    let mouth = frame.at(0.0, ground + FOUNTAIN.3 - 0.11, deep - 0.25);
    let fall = 0.93 - FOUNTAIN.3 + 0.11;
    let jet = &mut parts.jet;
    jet.post(mouth, (0.009, 0.006), fall, 5, 2.4, [0.8, 0.86, 0.9, 1.0]);
}

/// A round body along a line of points, each so thick; `aside` is never
/// along it.
fn tube(mesh: &mut MeshBuffer, line: &[(Vec3, f32)], aside: Vec3, colour: Tint) {
    const ROUND: usize = 12;
    let mut before: Option<Vec<u32>> = None;
    for (at, &(middle, thick)) in line.iter().enumerate() {
        let ahead = line[(at + 1).min(line.len() - 1)].0 - line[at.saturating_sub(1)].0;
        let ahead = ahead.normalize_or(Vec3::Y);
        let across = (aside - ahead * aside.dot(ahead)).normalize_or(Vec3::X);
        let up = ahead.cross(across);
        let ring: Vec<u32> = (0..=ROUND)
            .map(|step| {
                let (sin, cos) = (2.0 * PI * step as f32 / ROUND as f32).sin_cos();
                let out = across * cos + up * sin;
                let uv = Vec2::new(step as f32 * 0.05, at as f32 * 0.04);
                mesh.vertex(middle + out * thick, out, uv, colour)
            })
            .collect();
        if let Some(before) = before {
            for step in 0..ROUND {
                mesh.face(before[step], before[step + 1], ring[step + 1]);
                mesh.face(before[step], ring[step + 1], ring[step]);
            }
        }
        before = Some(ring);
    }
}

/// The two posts that keep carts out of the rear arch, on a square foot
/// with the shaft cut to eight sides, and the round ones at the corners.
fn posts(site: &Site, parts: &mut Parts) {
    let room = &site.room;
    let length = site.measures.length;
    let stone = ISTRIAN;
    let mesh = &mut parts.stone;
    for side in [-1.0, 1.0] {
        let (x, out, half, high) = POSTS;
        let (x, s) = (x * side, length + out);
        let ground = site.ground(room, x, s);
        let square = [
            (x - half, x + half),
            (ground - 0.05, ground + 0.3),
            (s - half, s + half),
        ];
        block(mesh, room, square, 2.4, stone);
        let mut foot = ground + 0.3;
        for (low, wide, tall) in [
            (half, half * 0.86, 0.1),
            (half * 0.86, half * 0.82, high - 0.61),
            (half * 0.86, half * 0.74, 0.05),
            (half * 0.62, half * 0.58, 0.06),
            (half * 0.58, half * 0.4, 0.06),
            (half * 0.4, 0.01, 0.04),
        ] {
            mesh.post(room.at(x, foot, s), (low, wide), tall, 8, 2.4, stone);
            foot += tall;
        }
        let (x, out, radius, high) = DRUMS;
        let (x, s) = (x * side, length + out);
        let ground = site.ground(room, x, s);
        let drum = room.at(x, ground - 0.05, s);
        mesh.post(drum, (radius, radius * 0.94), high - 0.1, 14, 2.4, stone);
        let cap = room.at(x, ground + high - 0.15, s);
        mesh.post(cap, (radius * 1.06, radius), 0.12, 14, 2.4, stone);
        let lid = room.at(x, ground + high - 0.03, s);
        mesh.post(lid, (radius, 0.02), 0.03, 14, 2.4, stone);
    }
}
