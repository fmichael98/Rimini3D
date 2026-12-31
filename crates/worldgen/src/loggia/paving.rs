//! The floor: square slabs of pale stone laid askew, corner to corner with
//! the hall, on the ground as it goes; plain sills between the piers; and
//! the two channels under the counters.

use glam::{Vec2, Vec3};
use rimini_domain::loggia::Counters;

use super::{Parts, Site};
use crate::mesh::shade;
use crate::monuments::{Frame, facing};
use crate::patina::noise::noise;

/// How far the floor lies over the ground.
const LAID: f32 = 0.02;
/// The longest piece, so that they follow the ground.
const PIECE: f32 = 1.0;
/// The side of a slab, and the joint left between two.
const SLAB: (f32, f32) = (0.45, 0.008);
/// How far the slabs lie over the bed that shows in their joints.
const PROUD: f32 = 0.005;
/// How wide a channel is.
const CHANNEL: f32 = 0.24;

/// Builds the floor.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let (half, length) = (site.measures.hall.half, site.measures.length);
    let inside = site.inside();
    let rows = (length / PIECE).ceil().max(1.0) as usize;
    let bed = shade(site.stone, 0.32);
    // The bed of the slabs in the room, plain sills under the arches.
    let mut strips = vec![(-half, -inside, false), (inside, half, false)];
    let across = (inside * 2.0 / PIECE).ceil() as usize;
    strips.extend((0..across).map(|step| {
        let at = |step: usize| inside * (2.0 * step as f32 / across as f32 - 1.0);
        (at(step), at(step + 1), true)
    }));
    for (from, to, slabbed) in strips {
        for row in 0..rows {
            let at = |x: f32, row: usize| {
                let start = site.hall.behind_the_front(x);
                (x, start + (length - start) * row as f32 / rows as f32)
            };
            let corners = [
                at(from, row),
                at(to, row),
                at(to, row + 1),
                at(from, row + 1),
            ];
            let colour = if slabbed {
                bed
            } else {
                shade(site.stone, 0.85)
            };
            piece(site, &site.room, corners, (LAID, colour), parts);
        }
    }
    slabs(site, parts);
    channels(site, parts);
    // The sill under the three arches of the front.
    let front = &site.measures.front;
    let count = (front.half * 2.0 / PIECE).ceil() as usize;
    for step in 0..count {
        let x = [step, step + 1].map(|step| front.half * (2.0 * step as f32 / count as f32 - 1.0));
        let corners = [
            (x[0], 0.0),
            (x[1], 0.0),
            (x[1], front.thick),
            (x[0], front.thick),
        ];
        piece(
            site,
            &site.front,
            corners,
            (LAID, shade(site.stone, 0.85)),
            parts,
        );
    }
}

/// The slabs, each a square on its corner, cut at the walls.
fn slabs(site: &Site, parts: &mut Parts) {
    let (side, joint) = SLAB;
    let reach = side * core::f32::consts::FRAC_1_SQRT_2;
    let inside = site.inside();
    let near = site
        .hall
        .behind_the_front(-inside)
        .max(site.hall.behind_the_front(inside));
    let far = site.measures.length;
    let (columns, rows) = (
        (inside / reach).ceil() as i32,
        ((far - near) / reach).ceil() as i32,
    );
    for row in 0..=rows {
        for column in -columns..=columns {
            if (row + column).rem_euclid(2) != 0 {
                continue;
            }
            let middle = Vec2::new(column as f32 * reach, near + row as f32 * reach);
            let half = reach - joint;
            let slab = [
                middle + Vec2::X * half,
                middle + Vec2::Y * half,
                middle - Vec2::X * half,
                middle - Vec2::Y * half,
            ];
            let cut = cut_to(&slab, (-inside, inside), (near, far));
            // No two slabs are worn alike.
            let worn = 0.8 + 0.022 * ((row * 5 + column * 3).rem_euclid(7)) as f32;
            let corners: Vec<Vec3> = cut
                .iter()
                .map(|point| laid(site, &site.room, *point, LAID + PROUD))
                .collect();
            let tints: Vec<[f32; 4]> = cut
                .iter()
                .map(|point| stained(site, *point, shade(site.stone, worn)))
                .collect();
            for at in 2..corners.len() {
                // Seen from above.
                let mut ear = [0, at - 1, at];
                let way = (corners[at - 1] - corners[0]).cross(corners[at] - corners[0]);
                if way.y < 0.0 {
                    ear.swap(1, 2);
                }
                let points = ear.map(|at| corners[at]);
                let uvs = points.map(|point| Vec2::new(point.x, point.z) / 2.4);
                parts
                    .slabs
                    .triangle_tinted(points, uvs, ear.map(|at| tints[at]));
            }
        }
    }
}

/// A slab as the water of the channels left it: black beside them, then
/// yellow, then clean, further here than there.
fn stained(site: &Site, point: Vec2, clean: [f32; 4]) -> [f32; 4] {
    // The whole floor is a little yellower than the counters.
    let clean = [clean[0], clean[1] * 0.9, clean[2] * 0.76, clean[3]];
    let Some(Counters { across, ends, .. }) = site.measures.counters else {
        return clean;
    };
    let length = site.measures.length;
    if point.y < ends - 0.3 || point.y > length - ends + 0.3 {
        return clean;
    }
    let far = (point.x.abs() - f32::midpoint(across.0, across.1)).abs();
    let uneven = noise(site.seed, Vec3::new(point.x, 0.0, point.y), 0.9);
    let black = (1.0 - (far - 0.15) / (0.4 + 0.5 * uneven)).clamp(0.0, 1.0);
    let yellow = (1.0 - (far - 0.4) / (0.5 + 0.8 * uneven)).clamp(0.0, 1.0);
    let [red, green, blue, all] = clean;
    [
        red * (1.0 - 0.75 * black),
        green * (1.0 - 0.1 * yellow) * (1.0 - 0.77 * black),
        blue * (1.0 - 0.35 * yellow) * (1.0 - 0.72 * black),
        all,
    ]
}

/// What of a convex outline is within two spans.
fn cut_to(outline: &[Vec2], x: (f32, f32), y: (f32, f32)) -> Vec<Vec2> {
    let sides = [
        (Vec2::X, -x.0),
        (-Vec2::X, x.1),
        (Vec2::Y, -y.0),
        (-Vec2::Y, y.1),
    ];
    sides.iter().fold(outline.to_vec(), |left, (way, off)| {
        let depth = |point: Vec2| point.dot(*way) + off;
        let mut kept = Vec::new();
        for (at, &here) in left.iter().enumerate() {
            let next = left[(at + 1) % left.len()];
            let (a, b) = (depth(here), depth(next));
            if a >= 0.0 {
                kept.push(here);
            }
            if (a > 0.0) != (b > 0.0) && (a - b).abs() > 1e-6 {
                kept.push(here.lerp(next, a / (a - b)));
            }
        }
        kept
    })
}

/// The channels the water ran in, under the middle of the counters.
fn channels(site: &Site, parts: &mut Parts) {
    let Some(Counters { across, ends, .. }) = site.measures.counters else {
        return;
    };
    let x = f32::midpoint(across.0, across.1);
    let (from, to) = (ends, site.measures.length - ends);
    let count = ((to - from) / PIECE).ceil() as usize;
    for x in [-x, x] {
        for step in 0..count {
            let s = [step, step + 1].map(|step| from + (to - from) * step as f32 / count as f32);
            let (low, high) = (x - CHANNEL * 0.5, x + CHANNEL * 0.5);
            let corners = [(low, s[0]), (high, s[0]), (high, s[1]), (low, s[1])];
            let dark = (LAID + PROUD + 0.002, shade(site.stone, 0.12));
            piece(site, &site.room, corners, dark, parts);
            // The two ribs of stone between its grooves.
            for rib in [-0.055, 0.055] {
                let (low, high) = (x + rib - 0.018, x + rib + 0.018);
                let corners = [(low, s[0]), (high, s[0]), (high, s[1]), (low, s[1])];
                let pale = (LAID + PROUD + 0.004, shade(site.stone, 0.75));
                piece(site, &site.room, corners, pale, parts);
            }
        }
    }
}

/// A point of a frame, so far over the ground there.
fn laid(site: &Site, frame: &Frame, point: Vec2, over: f32) -> Vec3 {
    frame.at(
        point.x,
        site.ground(frame, point.x, point.y) + over,
        point.y,
    )
}

fn piece(
    site: &Site,
    frame: &Frame,
    corners: [(f32, f32); 4],
    (over, colour): (f32, [f32; 4]),
    parts: &mut Parts,
) {
    let [a, b, c, d] = corners.map(|(x, z)| laid(site, frame, Vec2::new(x, z), over));
    for corners in [[a, b, c], [a, c, d]] {
        facing(&mut parts.slabs, corners, Vec3::Y, frame.x, 2.4, colour);
    }
}
