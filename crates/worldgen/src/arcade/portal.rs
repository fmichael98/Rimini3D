//! The doorway of a narrow front, as somebody saw it from near: blocks of
//! stone at its jambs, white stones in the band around its arch, a flat arch
//! of bricks from end to end of the front over it, a gate of iron bars that
//! is shut ([`Portal`]).

use glam::Vec3;
use rimini_domain::front::{Hood, Portal};
use rimini_domain::math::{atan2, sin_cos};

use super::{IRON, Parts, Site, boxed, rect};
use crate::mesh::{shade, tint};
use crate::monuments::Frame;

/// How proud of the wall the blocks at the jambs, the white stones over the
/// band and the flat arch are.
const PROUD: (f32, f32, f32) = (0.02, 0.06, 0.03);
/// The slab on top of each jamb: how high, how far out.
const CAP: (f32, f32) = (0.07, 0.04);
/// The moulding under the flat arch: how high, how proud.
const ROLL: (f32, f32) = (0.05, 0.07);
/// The bars of the gate: how far apart, how wide; the rails that hold them:
/// how high, and how far under the top one the second is.
const BARS: (f32, f32) = (0.13, 0.024);
/// See [`BARS`].
const RAILS: (f32, f32) = (0.045, 0.13);
/// How many pieces the flat arch is drawn with.
const PIECES: u8 = 12;

pub(super) fn build(site: &Site, portal: &Portal, parts: &mut Parts) {
    jambs(site, portal.jambs, parts);
    white_stones(site, portal, parts);
    if let Some(hood) = portal.hood {
        flat_arch(site, hood, parts);
    }
    if let Some(high) = portal.gate {
        gate(site, high, parts);
    }
}

/// The blocks at the two sides of the opening, up to where the arch springs.
fn jambs(site: &Site, wide: f32, parts: &mut Parts) {
    let (front, frame, stone) = (site.front, &site.frame, site.stone);
    let (half, deep) = (front.radius(), front.thick() * 0.5);
    let top = site.floor + front.springing();
    for axis in front.axes() {
        for (jamb, into) in [(axis - half, 1.0_f32), (axis + half, -1.0)] {
            let span = |outer: f32, inner: f32| {
                let (a, b) = (jamb - into * outer, jamb + into * inner);
                (a.min(b), a.max(b))
            };
            // Four blocks one on the other, no two of the same grey.
            let blocks = 4_u8;
            let high = (top - CAP.0 - site.floor) / f32::from(blocks);
            for block in 0..blocks {
                let low = site.floor + high * f32::from(block);
                let worn = [0.97, 0.9, 1.0, 0.93][usize::from(block)];
                let body = [span(wide, 0.01), (low, low + high), (-PROUD.0, deep)];
                boxed(&mut parts.stone, frame, body, false, shade(stone, worn));
            }
            let cap = [
                span(wide, CAP.1),
                (top - CAP.0, top),
                (-PROUD.0 - CAP.1, deep),
            ];
            boxed(&mut parts.stone, frame, cap, true, stone);
        }
    }
}

/// The white stones in the band around the arch: one astride its point,
/// through the whole band, one half way up each side as deep as the band is
/// where the arch springs.
fn white_stones(site: &Site, portal: &Portal, parts: &mut Parts) {
    let front = site.front;
    let half = front.radius();
    if portal.stones < 0.02 {
        return;
    }
    let (radius, beyond) = front.arch().arcs(half);
    let (springing, rise) = (site.floor + front.springing(), front.arch().rise(half));
    // How far round its arc the point of the arch is from the springing.
    let point = atan2(rise, beyond);
    let wide = front.archivolt().unwrap_or(0.0).max(0.3);
    let half_turn = portal.stones * 0.5 / radius;
    for axis in front.axes() {
        for side in [-1.0_f32, 1.0] {
            // A place on the band: how far round, how far out.
            let at = |turn: f32, out: f32| {
                let (sin, cos) = sin_cos(turn);
                let reach = radius + out;
                (
                    axis + side * (reach * cos - beyond),
                    springing + reach * sin,
                )
            };
            // Half of the stone at the point, as wide at its top as below.
            let foot = at(point - half_turn, 0.0);
            let top = springing + rise + portal.band;
            let shoulder = top - (foot.0 - axis).abs() * beyond / rise;
            let keystone = [
                (axis, springing + rise),
                foot,
                (foot.0, shoulder),
                (axis, top),
            ];
            let quarter = point * 0.55;
            let (low, high) = (quarter - half_turn, quarter + half_turn);
            let haunch = [at(low, 0.0), at(high, 0.0), at(high, wide), at(low, wide)];
            for piece in [keystone, haunch] {
                let white = tint(front.stone());
                site.frame
                    .upright(&mut parts.stone, -1.0, -PROUD.1, &piece, white);
            }
        }
    }
}

/// The flat arch over the doorway, from end to end of the front, on a thin
/// moulding.
fn flat_arch(site: &Site, hood: Hood, parts: &mut Parts) {
    let (front, frame, length) = (site.front, &site.frame, site.length);
    let brick = front
        .gothic()
        .brick_bands
        .map_or(shade(site.brick, 0.9), tint);
    let middle = length * 0.5;
    let line: Vec<(f32, f32, f32)> = (0..=PIECES)
        .map(|piece| {
            let x = length * f32::from(piece) / f32::from(PIECES);
            let (low, high) = hood.edges(length, x - middle);
            (x, site.floor + low, site.floor + high)
        })
        .collect();
    for pair in line.windows(2) {
        let ((x0, low0, high0), (x1, low1, high1)) = (pair[0], pair[1]);
        let mut strip = |heights: [f32; 4], proud: f32, tint| {
            let [a, b, c, d] = heights;
            let face = [(x0, a), (x1, b), (x1, c), (x0, d)];
            frame.upright(&mut parts.wall, -1.0, -proud, &face, tint);
            // Its underside and its top, back to the wall.
            for (y0, y1, toward) in [(a, b, -Vec3::Y), (d, c, Vec3::Y)] {
                let edge = [
                    frame.at(x0, y0, -proud),
                    frame.at(x1, y1, -proud),
                    frame.at(x1, y1, 0.0),
                    frame.at(x0, y0, 0.0),
                ];
                Frame::panel(&mut parts.wall, edge, toward, frame.x, shade(tint, 0.75));
            }
        };
        strip([low0, low1, high1, high0], PROUD.2, brick);
        let roll = [low0 - ROLL.0, low1 - ROLL.0, low1, low0];
        strip(roll, ROLL.1, shade(brick, 0.7));
    }
}

/// The gate: upright bars between rails, in two leaves, half way through
/// the wall.
fn gate(site: &Site, high: f32, parts: &mut Parts) {
    let (front, frame, iron) = (site.front, &site.frame, &mut parts.iron);
    let (half, z) = (front.radius(), front.thick() * 0.5);
    let (foot, top) = (site.floor + 0.015, site.floor + high);
    for axis in front.axes() {
        let (left, right) = (axis - half + 0.02, axis + half - 0.02);
        for rail in [top - RAILS.0, top - RAILS.0 - RAILS.1, foot] {
            let bar = [(left, right), (rail, rail + RAILS.0), (z - 0.02, z + 0.02)];
            boxed(iron, frame, bar, true, IRON);
        }
        // Where the leaves hang and where they meet.
        for at in [left + 0.02, axis, right - 0.02] {
            let post = [
                (at - 0.025, at + 0.025),
                (foot, top),
                (z - 0.025, z + 0.025),
            ];
            boxed(iron, frame, post, true, IRON);
        }
        let mut x = left + BARS.0;
        while x < right - 0.05 {
            let bar = rect((x - BARS.1 * 0.5, x + BARS.1 * 0.5), (foot, top));
            for side in [-1.0, 1.0] {
                frame.upright(iron, side, z, &bar, IRON);
            }
            x += BARS.0;
        }
    }
}
