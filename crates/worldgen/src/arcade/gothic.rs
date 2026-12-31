//! What a medieval loggia has that a palace with its order of pilasters
//! has not: arches of two arcs that meet in a point, a band of stone
//! around each, half columns against the sides of the piers.

use glam::Vec3;
use rimini_domain::front::{ArchShape, Respond};
use rimini_domain::math::{atan2, sin_cos};

use super::{Parts, Site, boxed, rect};
use crate::mesh::{MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::{Frame, curve};

/// How many straight pieces each of the two arcs of a pointed arch is drawn with.
const PIECES: u8 = 10;
/// How far the band around an arch stands out of the wall.
const BAND_OUT: f32 = 0.05;
/// How many flat sides a half column shows.
const SIDES: u8 = 8;

/// The line of an arch from its left foot to its right one: `half` is half
/// its span, `grown` moves the line outwards by that much (the outer edge
/// of the band around it).
pub(super) fn line(
    shape: ArchShape,
    axis: f32,
    half: f32,
    springing: f32,
    grown: f32,
) -> Vec<(f32, f32)> {
    let (radius, beyond) = shape.arcs(half);
    let radius = radius + grown;
    if beyond < 1e-3 {
        return curve(axis, radius, springing, radius);
    }
    // The left arc is drawn from a centre to the right of the axis, from
    // its foot up to the point; the right arc mirrors it.
    let top = (radius * radius - beyond * beyond).max(0.0).sqrt();
    let reach = atan2(top, -beyond);
    let left: Vec<(f32, f32)> = (0..=PIECES)
        .map(|piece| {
            let angle = std::f32::consts::PI
                - (std::f32::consts::PI - reach) * f32::from(piece) / f32::from(PIECES);
            let (sin, cos) = sin_cos(angle);
            (axis + beyond + radius * cos, springing + radius * sin)
        })
        .collect();
    let right = left.iter().rev().skip(1).map(|&(x, y)| (2.0 * axis - x, y));
    left.iter().copied().chain(right).collect()
}

/// The band around an arch, `wide` beyond its edge: of stone, or of the
/// brick somebody saw. Around a doorway somebody saw closely it widens
/// towards the point.
pub(super) fn archivolt(site: &Site, axis: f32, wide: f32, parts: &mut Parts) {
    let (mesh, colour) = match site.front.gothic().brick_bands {
        Some(brick) => (&mut parts.wall, tint(brick)),
        None => (&mut parts.stone, site.stone),
    };
    let front = site.front;
    let springing = site.floor + front.springing();
    let inner = line(front.arch(), axis, front.radius(), springing, 0.0);
    let mut outer = line(front.arch(), axis, front.radius(), springing, wide);
    if inner.len() != outer.len() {
        return;
    }
    if let Some(portal) = front.gothic().portal.filter(|_| wide > 0.01) {
        let rise = front.arch().rise(front.radius());
        for (near, far) in inner.iter().zip(&mut outer) {
            let grown = wide + (portal.band - wide) * ((near.1 - springing) / rise).clamp(0.0, 1.0);
            // No further than the ends of the front it is on.
            far.0 = (near.0 + (far.0 - near.0) * grown / wide).clamp(0.0, site.length);
            far.1 = near.1 + (far.1 - near.1) * grown / wide;
        }
    }
    for (near, far) in inner.windows(2).zip(outer.windows(2)) {
        let piece = [near[0], near[1], far[1], far[0]];
        site.frame.upright(mesh, -1.0, -BAND_OUT, &piece, colour);
        // Its two edges, back to the wall.
        for (edge, outwards) in [(near, -1.0_f32), (far, 1.0)] {
            let (a, b) = (edge[0], edge[1]);
            let side = [
                site.frame.at(a.0, a.1, -BAND_OUT),
                site.frame.at(b.0, b.1, -BAND_OUT),
                site.frame.at(b.0, b.1, 0.0),
                site.frame.at(a.0, a.1, 0.0),
            ];
            let away = site.frame.x * (f32::midpoint(a.0, b.0) - axis)
                + Vec3::Y * (f32::midpoint(a.1, b.1) - springing + 0.2);
            let along = site.frame.z;
            Frame::panel(mesh, side, away * outwards, along, shade(colour, 0.8));
        }
    }
}

/// How much of a half column stands out of its pier, and how far the plinth
/// under the two reaches: shared with who walks around them.
const CLEAR: f32 = rimini_domain::floor::portico::RESPOND_CLEAR;
const PLINTH: (f32, f32) = rimini_domain::floor::portico::RESPOND_PLINTH;
/// A pier wider than this is a piece of wall: it goes down to the ground.
const WALL: f32 = rimini_domain::floor::portico::PIECE_OF_WALL.0;
/// How far the slab of a capital stands out over the shaft, into the arch.
const ABACUS: f32 = 0.06;
/// How much of a capital is its slab; the rest widens up to it.
const SLAB: f32 = 0.45;

/// A pier between `from` and `to`, with an arch on its left and on its
/// right (`arches`) or not. Above the springing it is as wide as the wall
/// between two arches; below, the half columns take its edges.
pub(super) fn pier(
    site: &Site,
    (from, to): (f32, f32),
    arches: (bool, bool),
    respond: Respond,
    parts: &mut Parts,
) {
    let (front, frame) = (site.front, &site.frame);
    let (thick, springing) = (front.thick(), site.floor + front.springing());
    let plinth = site.floor + respond.plinth;
    let given = |arch: bool, much: f32| if arch { much } else { 0.0 };
    let recess = respond.diameter * CLEAR;
    let core = (from + given(arches.0, recess), to - given(arches.1, recess));
    // A stretch of wall between two arches, or at an end of the front, goes
    // down to the ground by itself.
    let wide = to - from > WALL;
    let foot = if wide {
        site.under(frame, (from, to), (0.0, 0.0))
    } else {
        plinth
    };
    let wall = &mut parts.wall;
    for ((x0, x1), low, high) in [(core, foot, springing), ((from, to), springing, site.top)] {
        let face = rect((x0, x1), (low, high));
        frame.upright(wall, -1.0, 0.0, &face, site.brick);
        frame.upright(wall, 1.0, thick, &face, shade(site.brick, 0.85));
    }
    // The sides of the core behind the half columns, and what the wall
    // above oversails beside their capitals.
    for (arch, edge, inner, outwards) in [
        (arches.0, from, core.0, -frame.x),
        (arches.1, to, core.1, frame.x),
    ] {
        if !arch {
            continue;
        }
        let side = [
            frame.at(inner, plinth, 0.0),
            frame.at(inner, plinth, thick),
            frame.at(inner, springing, thick),
            frame.at(inner, springing, 0.0),
        ];
        Frame::panel(wall, side, outwards, frame.z, shade(site.brick, 0.9));
        let under = [
            frame.at(inner, springing, 0.0),
            frame.at(edge, springing, 0.0),
            frame.at(edge, springing, thick),
            frame.at(inner, springing, thick),
        ];
        Frame::panel(wall, under, -Vec3::Y, frame.x, shade(site.brick, 0.8));
    }
    // The plinth carries the half columns too.
    let z = (-PLINTH.1, thick + PLINTH.1);
    for x in rimini_domain::floor::portico::plinths(front, (from, to), arches) {
        let block = [x, (site.under(frame, x, z), plinth), z];
        boxed(&mut parts.stone, frame, block, false, site.stone);
    }
}

/// A piece of a round wall against a pier, between two heights: the half
/// column of radius `radii.0` at its foot and `radii.1` at its top.
fn round(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (axis, into): ((f32, f32), f32),
    reach: f32,
    (radii, heights): ((f32, f32), (f32, f32)),
    colour: Tint,
) {
    let point = |side: u8, radius: f32| {
        let angle = reach * (f32::from(side) / f32::from(SIDES) * 2.0 - 1.0);
        let (sin, cos) = sin_cos(angle);
        (axis.0 + into * radius * cos, axis.1 + radius * sin)
    };
    for side in 0..SIDES {
        let low = (point(side, radii.0), point(side + 1, radii.0));
        let high = (point(side, radii.1), point(side + 1, radii.1));
        let face = [
            frame.at(low.0.0, heights.0, low.0.1),
            frame.at(low.1.0, heights.0, low.1.1),
            frame.at(high.1.0, heights.1, high.1.1),
            frame.at(high.0.0, heights.1, high.0.1),
        ];
        let out = (
            f32::midpoint(low.0.0, low.1.0) - axis.0,
            f32::midpoint(low.0.1, low.1.1) - axis.1,
        );
        let outwards = frame.x * out.0 + frame.z * out.1;
        // Lit as a round thing is: darker where it turns away.
        let turned = 1.0 - 0.22 * (out.1 / radii.0).abs();
        Frame::panel(mesh, face, outwards, frame.z, shade(colour, turned));
    }
}

/// The half columns that carry every arch: one against each side of each
/// pier, of the brick of the wall, from the plinth to a capital of stone
/// as deep as the wall. The arch springs from the edge of the capital's
/// slab: the shaft reaches as far into the opening as the arch does.
pub(super) fn responds(site: &Site, respond: Respond, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (half, thick) = (front.radius(), front.thick());
    let springing = site.floor + front.springing();
    let (foot, head) = (site.floor + respond.plinth, springing - respond.capital);
    let radius = respond.diameter * 0.5;
    let clear = respond.diameter * CLEAR;
    // From where to where the shaft is out of the pier, as half an angle.
    let deep = radius - clear;
    let reach = atan2((radius * radius - deep * deep).max(0.0).sqrt(), deep);
    let slab = springing - respond.capital * SLAB;
    for axis in front.axes() {
        for (jamb, into) in [(axis - half, 1.0_f32), (axis + half, -1.0)] {
            if front.gothic().carved {
                impost(site, (jamb, into), respond.capital, parts);
            }
            let at = ((jamb - into * radius, thick * 0.5), into);
            let shaft = ((radius, radius), (foot, head));
            round(&mut parts.wall, frame, at, reach, shaft, site.brick);
            let bell = ((radius, radius + ABACUS), (head, slab));
            round(&mut parts.stone, frame, at, reach, bell, site.stone);
            let (inner, outer) = (jamb - into * clear, jamb + into * ABACUS);
            let block = [
                (inner.min(outer), inner.max(outer)),
                (slab, springing),
                (0.02, thick - 0.02),
            ];
            boxed(&mut parts.stone, frame, block, true, site.stone);
        }
    }
}

/// The levels of a carved impost, from its foot up: how far up it (as a part
/// of its height) and how far out of the wall. A fillet, a hollow that
/// opens under the slab, the slab. Read on the photographs.
const IMPOST: [(f32, f32); 7] = [
    (0.0, 0.03),
    (0.14, 0.03),
    (0.15, 0.005),
    (0.45, 0.015),
    (0.7, 0.055),
    (0.78, 0.075),
    (1.0, 0.075),
];
/// How far along the face of the pier it goes from the edge of the arch.
const ALONG: f32 = 0.46;
/// The leaf that turns over at its corner: how large each of its lobes is,
/// as a part of the height of the impost.
const LOBE: f32 = 0.2;

/// The stone an arch springs from, carved: a hollow moulding round the
/// corner of the pier, with a leaf at the corner that turns over under the
/// slab. `into` is which way the arch is.
fn impost(site: &Site, (jamb, into): (f32, f32), high: f32, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (thick, foot) = (front.thick(), site.floor + front.springing() - high);
    let stone = &mut parts.stone;
    let back = jamb - into * ALONG;
    for pair in IMPOST.windows(2) {
        let ((from, low), (to, up)) = (pair[0], pair[1]);
        let (y0, y1) = (foot + from * high, foot + to * high);
        // Out of the face of the wall, and into the arch.
        let level = to - from < 0.03;
        let tint = shade(site.stone, if up > low + 0.02 { 0.88 } else { 1.0 });
        let face = [
            frame.at(back, y0, -low),
            frame.at(jamb + into * low, y0, -low),
            frame.at(jamb + into * up, y1, -up),
            frame.at(back, y1, -up),
        ];
        let tilt = if level {
            Vec3::Y * (low - up).signum() * 4.0
        } else {
            Vec3::ZERO
        };
        Frame::panel(stone, face, -frame.z + tilt, frame.x, tint);
        let side = [
            frame.at(jamb + into * low, y0, -low),
            frame.at(jamb + into * low, y0, thick * 0.5),
            frame.at(jamb + into * up, y1, thick * 0.5),
            frame.at(jamb + into * up, y1, -up),
        ];
        Frame::panel(stone, side, frame.x * into + tilt, frame.z, tint);
    }
    // The top of the slab, the underside of the fillet, and where it ends
    // along the face.
    let (top, reach) = (foot + high, IMPOST[6].1);
    for (y, out, toward) in [(top, reach, Vec3::Y), (foot, IMPOST[0].1, -Vec3::Y)] {
        let lid = [
            frame.at(back, y, -out),
            frame.at(jamb + into * out, y, -out),
            frame.at(jamb + into * out, y, 0.0),
            frame.at(back, y, 0.0),
        ];
        Frame::panel(stone, lid, toward, frame.x, shade(site.stone, 0.95));
    }
    for pair in IMPOST.windows(2) {
        let ((from, low), (to, up)) = (pair[0], pair[1]);
        let (y0, y1) = (foot + from * high, foot + to * high);
        let end = [
            frame.at(back, y0, 0.0),
            frame.at(back, y0, -low),
            frame.at(back, y1, -up),
            frame.at(back, y1, 0.0),
        ];
        Frame::panel(stone, end, -frame.x * into, frame.z, shade(site.stone, 0.9));
    }
    // The leaf: a rib up the corner and three lobes that turn over.
    let lobe = LOBE * high;
    let tile = Surface::Marble.tile_metres();
    for (aside, up, large) in [(0.0, 0.6, 1.25), (0.32, 0.5, 0.9), (0.64, 0.42, 0.7)] {
        let y = foot + up * high;
        let radii = Vec3::splat(lobe * large * 0.5);
        let spots = if aside > 0.0 {
            vec![
                frame.at(jamb - into * aside * high, y, -0.03),
                frame.at(jamb + into * 0.03, y, aside * high),
            ]
        } else {
            vec![frame.at(jamb + into * 0.03, y, -0.03)]
        };
        for spot in spots {
            stone.blob(spot, radii, tile, site.stone, 0.7);
        }
    }
}
