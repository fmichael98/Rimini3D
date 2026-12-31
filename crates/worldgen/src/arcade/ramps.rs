//! The balustrade of a stair of two flights along a front: a rail of stone
//! on its little pillars, on the open side of the landing and down both
//! flights, between posts. Landing and steps are treads of the front
//! ([`super::treads`]).

use glam::Vec3;
use rimini_domain::front::Ramps;

use super::{Parts, Site, boxed};
use crate::mesh::shade;
use crate::monuments::Frame;

/// The rail: how high its top is above the steps, how high and how wide it is.
/// Who climbs stops at it.
const RAIL: (f32, f32, f32) = rimini_domain::floor::portico::RAIL;
/// A post at each end of a stretch: how wide it is along the stair.
const POST: f32 = 0.4;
/// A pillar under the rail: how thick, how far from the next.
const PILLAR: (f32, f32) = (0.13, 0.38);

/// The wall that closes the side of the stair, under the balustrade: how far
/// its top is over the line of the steps (it hides them), how far it stands
/// out of them.
const STRING: (f32, f32) = (0.24, 0.03);

/// The outer side of the stair, seen from the square: one wall of stone from
/// the ground up to the foot of the balustrade, up one flight, along the
/// landing and down the other. The steps end behind it.
fn side(site: &Site, line: &[(f32, f32); 4], out: f32, parts: &mut Parts) {
    let frame = &site.frame;
    // The real one is of old Istrian stone, yellowed: darker than the rail.
    let [red, green, blue, alpha] = shade(site.stone, 0.84);
    let stone = [red, green * 0.97, blue * 0.9, alpha];
    let (over, proud) = STRING;
    let (near, far) = (out - proud, out + RAIL.2 + 0.02);
    for pair in line.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let low = site.under(frame, (x0, x1), (near, far));
        let top = [(x0, y0 + over), (x1, y1 + over)];
        let face = [(x0, low), (x1, low), top[1], top[0]];
        frame.upright(&mut parts.ashlar, -1.0, near, &face, stone);
        // Its top, under the pillars, and its inner face over the steps.
        let lid = [
            frame.at(top[0].0, top[0].1, near),
            frame.at(top[1].0, top[1].1, near),
            frame.at(top[1].0, top[1].1, far),
            frame.at(top[0].0, top[0].1, far),
        ];
        Frame::panel(&mut parts.stone, lid, Vec3::Y, frame.x, stone);
        let inner = [(x0, y0 - 0.1), (x1, y1 - 0.1), top[1], top[0]];
        frame.upright(&mut parts.stone, 1.0, far, &inner, shade(stone, 0.88));
    }
    // Its two ends, where one starts to climb.
    for (end, towards) in [(line[0], -frame.x), (line[3], frame.x)] {
        let low = site.under(frame, (end.0, end.0), (near, far));
        let corners = [
            frame.at(end.0, low, near),
            frame.at(end.0, low, far),
            frame.at(end.0, end.1 + over, far),
            frame.at(end.0, end.1 + over, near),
        ];
        Frame::panel(&mut parts.stone, corners, towards, frame.z, stone);
    }
}

/// Builds the balustrade: over the landing, and down each flight.
pub(super) fn build(site: &Site, ramps: &Ramps, parts: &mut Parts) {
    let landing = site.floor - ramps.up;
    let foot = landing - ramps.rise;
    let (left, right) = (-ramps.beyond, site.length + ramps.beyond);
    let out = -ramps.depth;
    let line = [
        (left - ramps.run, foot),
        (left, landing),
        (right, landing),
        (right + ramps.run, foot),
    ];
    side(site, &line, out, parts);
    stretch(site, (left, landing), (right, landing), out, parts);
    stretch(site, (left - ramps.run, foot), (left, landing), out, parts);
    stretch(
        site,
        (right, landing),
        (right + ramps.run, foot),
        out,
        parts,
    );
}

/// A stretch of balustrade whose outer face is at `out`, over steps that go
/// from `from` to `to` along the front and up: a post inside each end, the
/// rail from one to the other, and the pillars that carry it.
fn stretch(site: &Site, from: (f32, f32), to: (f32, f32), out: f32, parts: &mut Parts) {
    let frame = &site.frame;
    let stone = shade(site.stone, 0.92);
    let (high, thick, wide) = RAIL;
    let slope = (to.1 - from.1) / (to.0 - from.0).max(0.01);
    let step = |x: f32| from.1 + slope * (x - from.0);
    let mesh = &mut parts.stone;
    for post in [(from.0, from.0 + POST), (to.0 - POST, to.0)] {
        let (low, top) = (
            step(post.0).min(step(post.1)),
            step(post.0).max(step(post.1)),
        );
        let block = [
            post,
            (low - 0.05, top + high - thick),
            (out - 0.02, out + wide + 0.02),
        ];
        boxed(mesh, frame, block, false, stone);
    }
    let (first, last) = (from.0 + POST, to.0 - POST);
    let count = ((last - first) / PILLAR.1).floor().clamp(1.0, 60.0);
    let mut pillar = 0.5;
    while pillar < count {
        let at = first + (last - first) * pillar / count;
        let block = [
            (at - PILLAR.0 * 0.5, at + PILLAR.0 * 0.5),
            (step(at) - 0.2, step(at) + high - thick),
            (out + 0.05, out + 0.05 + PILLAR.0),
        ];
        boxed(mesh, frame, block, false, shade(stone, 1.04));
        pillar += 1.0;
    }
    // The rail: its two faces, its top, its underside, its ends.
    let side = [
        (from.0, step(from.0) + high - thick),
        (to.0, step(to.0) + high - thick),
        (to.0, step(to.0) + high),
        (from.0, step(from.0) + high),
    ];
    let z = (out - 0.05, out + wide + 0.05);
    frame.upright(mesh, -1.0, z.0, &side, stone);
    frame.upright(mesh, 1.0, z.1, &side, shade(stone, 0.88));
    for (a, b, towards, light) in [
        (3, 2, Vec3::Y, 1.05),
        (0, 1, -Vec3::Y, 0.7),
        (0, 3, -frame.x, 0.92),
        (1, 2, frame.x, 0.92),
    ] {
        let across = [
            frame.at(side[a].0, side[a].1, z.0),
            frame.at(side[b].0, side[b].1, z.0),
            frame.at(side[b].0, side[b].1, z.1),
            frame.at(side[a].0, side[a].1, z.1),
        ];
        Frame::panel(mesh, across, towards, frame.z, shade(stone, light));
    }
}
