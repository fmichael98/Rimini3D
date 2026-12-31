//! The columns: brick shafts on bases of stone, Ionic capitals below and
//! Corinthian ones above, and over each the wedge of stone from which the
//! brick entablature springs.

use core::f32::consts::PI;

use glam::{Vec2, Vec3};
use rimini_domain::math::to_world;
use rimini_domain::playhouse::Storey;

use super::{Parts, Site, block, sheet};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::turned::{Shading, around, bar, sweep};

/// How many faces a shaft has.
const SIDES: u8 = 16;
/// How high a base is, against the thickness of its column.
const BASE: f32 = 0.47;
/// How thin a shaft is at its top.
const THIN: f32 = 0.86;

/// How a capital is carved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Capital {
    /// Two scrolls under a slab.
    Ionic,
    /// A bell in two rows of leaves.
    Corinthian,
}

/// How far behind the front the axes of the columns are.
pub(super) fn axis_depth(storey: &Storey) -> f32 {
    storey.diameter * 0.5 + rimini_domain::floor::theatre::COLUMN_BACK
}

/// A whole column.
pub(super) fn column(site: &Site, x: f32, storey: &Storey, capital: Capital, parts: &mut Parts) {
    let centre = site.house.at(x, axis_depth(storey));
    let radius = storey.diameter * 0.5;
    let spokes = around(site.measures.towards, SIDES, 0.0);
    let base = storey.diameter * BASE;
    let up = |height: f32| site.up(height);
    // The base: a square slab, two rounds with a hollow between them.
    let slab = storey.diameter * 0.17;
    let depth = axis_depth(storey);
    let side = radius * 1.36;
    let square = [
        (x - side, x + side),
        (storey.foot, storey.foot + slab),
        (depth - side, depth + side),
    ];
    let tile = Surface::Marble.tile_metres();
    block(&mut parts.stone, &site.frame, square, tile, site.stone);
    let rounds = [
        (1.34, slab),
        (1.4, slab + base * 0.12),
        (1.32, slab + base * 0.28),
        (1.14, slab + base * 0.34),
        (1.12, slab + base * 0.42),
        (1.2, slab + base * 0.5),
        (1.18, slab + base * 0.6),
        (1.0, base),
    ];
    let turned: Vec<(f32, f32)> = rounds
        .iter()
        .map(|&(reach, height)| (reach * radius, up(storey.foot + height)))
        .collect();
    sweep(
        &mut parts.stone,
        centre,
        &spokes,
        &turned,
        Shading::Round,
        site.stone,
    );
    // The shaft swells and thins as it rises.
    let (low, high) = (up(storey.foot + base), up(storey.capital));
    let shaft: Vec<(f32, f32)> = [(0.0, 1.0), (0.35, 0.99), (0.7, 0.94), (1.0, THIN)]
        .iter()
        .map(|&(at, reach)| (radius * reach, low + (high - low) * at))
        .collect();
    sweep(
        &mut parts.brick,
        centre,
        &spokes,
        &shaft,
        Shading::Round,
        site.column,
    );
    match capital {
        Capital::Ionic => ionic(site, x, storey, parts),
        Capital::Corinthian => corinthian(site, x, storey, parts),
    }
    wedge(site, x, storey, parts);
}

/// The scrolls of an Ionic capital, the round under them, the slab above.
fn ionic(site: &Site, x: f32, storey: &Storey, parts: &mut Parts) {
    let (radius, high) = (storey.diameter * 0.5, storey.head - storey.capital);
    let (depth, frame) = (axis_depth(storey), &site.frame);
    let centre = site.house.at(x, depth);
    let stone = &mut parts.stone;
    let tile = Surface::Marble.tile_metres();
    let foot = site.up(storey.capital);
    let necking = [
        (radius * THIN, foot),
        (radius * 0.95, foot + high * 0.08),
        (radius * 0.9, foot + high * 0.22),
        (radius * 1.2, foot + high * 0.5),
        (radius * 1.2, foot + high * 0.6),
    ];
    let spokes = around(site.measures.towards, SIDES, 0.0);
    sweep(stone, centre, &spokes, &necking, Shading::Round, site.stone);
    let scroll = high * 0.38;
    let (reach, level) = (radius * 1.72 - scroll, storey.capital + high * 0.46);
    let (near, far) = (depth - radius * 1.05, depth + radius * 1.05);
    for side in [-1.0, 1.0] {
        let eye = x + side * reach;
        let ends = (frame.at(eye, level, near), frame.at(eye, level, far));
        bar(stone, ends.0, ends.1, (scroll, scroll), 12, site.stone);
        for (end, out) in [(ends.0, -frame.z), (ends.1, frame.z)] {
            disc(stone, end, (frame.x, out), scroll, site.stone);
            // The turn of the scroll, and its eye.
            disc(
                stone,
                end + out * 0.02,
                (frame.x, out),
                scroll * 0.66,
                shade(site.stone, 0.72),
            );
            disc(
                stone,
                end + out * 0.04,
                (frame.x, out),
                scroll * 0.42,
                site.stone,
            );
        }
    }
    let across = [
        (x - reach, x + reach),
        (level + scroll * 0.2, level + scroll),
        (near + 0.02, far - 0.02),
    ];
    block(stone, frame, across, tile, shade(site.stone, 0.95));
    let slab = [
        (x - radius * 1.55, x + radius * 1.55),
        (level + scroll, storey.head),
        (near - 0.03, far + 0.03),
    ];
    block(stone, frame, slab, tile, site.stone);
}

/// A round face on `out`, `across` one of its directions.
fn disc(mesh: &mut MeshBuffer, centre: Vec3, (across, out): (Vec3, Vec3), radius: f32, tint: Tint) {
    let corners: Vec<Vec3> = (0..12_u8)
        .map(|step| {
            let (sin, cos) = (f32::from(step) * PI / 6.0).sin_cos();
            centre + (across * cos + Vec3::Y * sin) * radius
        })
        .collect();
    let tile = Surface::Marble.tile_metres();
    sheet(mesh, &corners, (out, across), tile, tint);
}

/// A bell in two rows of leaves under a slab, a small scroll at each corner.
fn corinthian(site: &Site, x: f32, storey: &Storey, parts: &mut Parts) {
    let (radius, high) = (storey.diameter * 0.5, storey.head - storey.capital);
    let (depth, frame) = (axis_depth(storey), &site.frame);
    let centre = site.house.at(x, depth);
    let stone = &mut parts.stone;
    let foot = site.up(storey.capital);
    let bell = [
        (radius * THIN, foot),
        (radius * 0.96, foot + high * 0.03),
        (radius * 0.88, foot + high * 0.08),
        (radius * 0.95, foot + high * 0.6),
        (radius * 1.3, foot + high * 0.87),
    ];
    let spokes = around(site.measures.towards, 12, 0.0);
    let dark = shade(site.stone, 0.7);
    sweep(stone, centre, &spokes, &bell, Shading::Round, dark);
    for (row, turn, top) in [(0.05, 0.0, 0.42), (0.1, PI / 8.0, 0.7)] {
        for out in around(site.measures.towards, 8, turn) {
            let rise = (foot + high * row, foot + high * top);
            leaf(stone, centre, out, (radius * 0.92, rise), site.stone);
        }
    }
    for out in around(site.measures.towards, 4, PI * 0.25) {
        let at = |reach: f32, up: f32| to_world(centre + out * radius * reach, foot + high * up);
        bar(
            stone,
            at(1.0, 0.62),
            at(1.62, 0.86),
            (0.05, 0.08),
            5,
            site.stone,
        );
    }
    let side = radius * 1.45;
    let slab = [
        (x - side, x + side),
        (storey.head - high * 0.13, storey.head),
        (depth - side, depth + side),
    ];
    let tile = Surface::Marble.tile_metres();
    block(stone, frame, slab, tile, site.stone);
}

/// A leaf that climbs the bell and curls out at its tip.
fn leaf(
    mesh: &mut MeshBuffer,
    centre: Vec2,
    out: Vec2,
    (radius, rise): (f32, (f32, f32)),
    tint: Tint,
) {
    let across = Vec2::new(-out.y, out.x);
    let high = rise.1 - rise.0;
    // How far out, how high, how wide.
    let steps = [
        (0.02, 0.0, 0.3),
        (0.04, 0.55, 0.33),
        (0.1, 0.88, 0.28),
        (0.2, 1.0, 0.2),
        (0.24, 0.86, 0.08),
    ];
    let at = |(reach, up, wide): (f32, f32, f32), side: f32| {
        let plan = centre + out * (radius + reach) + across * (wide * 0.5 * side);
        to_world(plan, rise.0 + high * up)
    };
    let toward = Vec3::new(out.x, 0.0, -out.y);
    let along = Vec3::new(across.x, 0.0, -across.y);
    let tile = Surface::Marble.tile_metres();
    for pair in steps.windows(2) {
        let corners = [
            at(pair[0], -1.0),
            at(pair[0], 1.0),
            at(pair[1], 1.0),
            at(pair[1], -1.0),
        ];
        // The tip hangs over: what is seen of it from below is its back.
        sheet(mesh, &corners, (toward, along), tile, tint);
    }
}

/// The wedge of stone in the face of the entablature over a capital.
fn wedge(site: &Site, x: f32, storey: &Storey, parts: &mut Parts) {
    let (narrow, wide) = (storey.diameter * 0.8, storey.diameter * 1.16);
    let outline = [
        (x - narrow, storey.head),
        (x + narrow, storey.head),
        (x + wide, storey.beam),
        (x - wide, storey.beam),
    ];
    let half = site.half();
    let corners = outline.map(|(x, y)| site.frame.at(x.clamp(-half, half), y, -0.02));
    let tile = Surface::Marble.tile_metres();
    sheet(
        &mut parts.stone,
        &corners,
        (-site.frame.z, site.frame.x),
        tile,
        site.stone,
    );
}
