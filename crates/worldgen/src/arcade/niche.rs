//! A niche in the wall above the portico: a round hollow under a shell,
//! in a stone frame on a shelf; a figure of bronze stands in it, and a
//! canopy of bronze may hang over it.

use core::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;
use rimini_domain::front::Niche;

use super::moulding::{Bed, CORNICE, scaled, sweep, wrapped};
use super::{Parts, Site, boxed};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, curve};

/// Bronze gone green in the open air.
const BRONZE: Tint = [0.12, 0.22, 0.2, 1.0];
/// The ribs of the shell, and the stretches of the round wall under it.
const RIBS: usize = 8;
/// The rings of the shell, from its hinge at the back to the face.
const RINGS: usize = 4;
/// The stone frame of the niche: how wide, how far out.
const FRAME: (f32, f32) = (0.15, 0.06);

/// Builds a niche: hollow, frame, shelf, figure and canopy.
pub(super) fn build(site: &Site, niche: &Niche, parts: &mut Parts) {
    let frame = &site.frame;
    let radius = niche.width * 0.5;
    let (sill, head) = (site.floor + niche.sill, site.floor + niche.head);
    let springing = head - radius;
    hollow(site, niche, &mut parts.stone);
    // The frame: up one side, around the head, down the other.
    let mut around = vec![(niche.axis + radius, sill)];
    around.extend(
        curve(niche.axis, radius, springing, radius)
            .into_iter()
            .rev(),
    );
    around.push((niche.axis - radius, sill));
    let (wide, out) = FRAME;
    let band = [
        (0.0, 0.0),
        (0.0, out),
        (wide - 0.03, out),
        (wide, out - 0.03),
        (wide, 0.0),
    ];
    let face = Bed::upright(frame, 0.0);
    sweep(&mut parts.stone, &face, &around, &band, false, site.stone);
    // The shelf the figure stands on.
    let shelf = (niche.axis - radius - wide, niche.axis + radius + wide);
    let profile = scaled(&CORNICE, 0.14, (sill - 0.2, 0.2));
    let level = Bed::level(frame, 0.0);
    wrapped(
        &mut parts.stone,
        &level,
        shelf,
        (0.0, 0.08),
        &profile,
        site.stone,
    );
    // The figure and the canopy are matt, like bronze long in the open air:
    // they go with the plaster, in their own colour.
    figure(
        frame.at(niche.axis, sill, radius * 0.4),
        (head - sill) * 0.75,
        radius,
        &mut parts.stone,
    );
    if let Some(top) = niche.canopy {
        canopy(site, niche, site.floor + top, &mut parts.stone);
    }
}

/// A standing figure, `tall` from its feet: a long robe that narrows to
/// the waist, shoulders, a head. No more than a volume: who it is, the
/// place says.
fn figure(foot: Vec3, tall: f32, radius: f32, bronze: &mut MeshBuffer) {
    let tile = Surface::Stone.tile_metres();
    let waist = foot + Vec3::Y * (tall * 0.52);
    bronze.post(
        foot,
        (radius * 0.52, radius * 0.3),
        tall * 0.52,
        8,
        tile,
        BRONZE,
    );
    bronze.post(
        waist,
        (radius * 0.3, radius * 0.4),
        tall * 0.24,
        8,
        tile,
        BRONZE,
    );
    let shoulders = foot + Vec3::Y * (tall * 0.76);
    let broad = Vec3::new(radius * 0.4, tall * 0.07, radius * 0.4);
    bronze.blob(shoulders, broad, tile, BRONZE, 0.7);
    let head = foot + Vec3::Y * (tall * 0.91);
    bronze.blob(
        head,
        Vec3::splat(tall * 0.085),
        tile,
        shade(BRONZE, 1.1),
        0.7,
    );
}

/// The hollow of a niche: half a drum, and over it a quarter of a ball
/// ribbed like a shell, its hinge at the back.
fn hollow(site: &Site, niche: &Niche, stone: &mut MeshBuffer) {
    let frame = &site.frame;
    let radius = niche.width * 0.5;
    let (sill, head) = (site.floor + niche.sill, site.floor + niche.head);
    let springing = head - radius;
    let inside = frame.at(niche.axis, f32::midpoint(sill, springing), 0.0);
    // The round wall: `turn` goes from the left edge of the opening to the right.
    let wall = |turn: f32, height: f32| {
        let (sin, cos) = (turn * PI).sin_cos();
        frame.at(niche.axis - radius * cos, height, radius * sin)
    };
    let floor = frame.at(niche.axis, sill, 0.0);
    for step in 0..2 * RINGS {
        let (from, to) = (
            step as f32 / (2 * RINGS) as f32,
            (step + 1) as f32 / (2 * RINGS) as f32,
        );
        let corners = [
            wall(from, sill),
            wall(to, sill),
            wall(to, springing),
            wall(from, springing),
        ];
        let middle = (corners[0] + corners[2]) * 0.5;
        Frame::panel(
            stone,
            corners,
            inside - middle,
            frame.x,
            shade(site.stone, 0.9),
        );
        let ground = [floor, wall(from, sill), wall(to, sill), floor];
        Frame::panel(stone, ground, Vec3::Y, frame.x, shade(site.stone, 0.8));
    }
    // The shell: `rib` goes around the head, `ring` from the hinge to the face.
    let shell = |rib: usize, ring: usize| {
        let (sin_rib, cos_rib) = (rib as f32 * PI / RIBS as f32).sin_cos();
        let (sin_ring, cos_ring) = (ring as f32 * FRAC_PI_2 / RINGS as f32).sin_cos();
        frame.at(
            niche.axis - radius * cos_rib * sin_ring,
            springing + radius * sin_rib * sin_ring,
            radius * cos_ring,
        )
    };
    let heart = frame.at(niche.axis, springing, 0.0);
    for rib in 0..RIBS {
        // One rib light, the next in shade.
        let colour = shade(site.stone, if rib % 2 == 0 { 0.98 } else { 0.8 });
        for ring in 0..RINGS {
            let corners = [
                shell(rib, ring),
                shell(rib + 1, ring),
                shell(rib + 1, ring + 1),
                shell(rib, ring + 1),
            ];
            let middle = (corners[1] + corners[3]) * 0.5;
            Frame::panel(stone, corners, heart - middle, frame.x, colour);
        }
    }
}

/// A canopy over a niche: half a dome with its valance, a finial with a
/// cross, and a drape hanging at each side.
fn canopy(site: &Site, niche: &Niche, top: f32, bronze: &mut MeshBuffer) {
    const AROUND: usize = 8;
    const UP: usize = 3;
    let frame = &site.frame;
    let radius = niche.width * 0.5;
    let head = site.floor + niche.head;
    let rise = top - head;
    // Where the dome starts, how wide it is, how high, how far out.
    let (base, wide, high, out) = (
        head + rise * 0.12,
        radius + 0.16,
        rise * 0.42,
        radius * 0.9 + 0.1,
    );
    let valance = base - rise * 0.16;
    let dome = |turn: usize, lift: f32, height: f32| {
        let (sin, cos) = (turn as f32 * PI / AROUND as f32).sin_cos();
        let (sin_up, cos_up) = (lift * FRAC_PI_2).sin_cos();
        frame.at(
            niche.axis - wide * cos * cos_up,
            height + high * sin_up,
            -out * sin * cos_up,
        )
    };
    let heart = frame.at(niche.axis, base, 0.0);
    let under = frame.at(niche.axis, valance, 0.0);
    for turn in 0..AROUND {
        for ring in 0..UP {
            let (low, up) = (ring as f32 / UP as f32, (ring + 1) as f32 / UP as f32);
            let corners = [
                dome(turn, low, base),
                dome(turn + 1, low, base),
                dome(turn + 1, up, base),
                dome(turn, up, base),
            ];
            let middle = (corners[0] + corners[1]) * 0.5;
            Frame::panel(bronze, corners, middle - heart, frame.x, BRONZE);
        }
        let hem = [
            dome(turn, 0.0, valance),
            dome(turn + 1, 0.0, valance),
            dome(turn + 1, 0.0, base),
            dome(turn, 0.0, base),
        ];
        let middle = (hem[0] + hem[2]) * 0.5;
        Frame::panel(bronze, hem, middle - heart, frame.x, shade(BRONZE, 0.85));
        let below = [under, hem[0], hem[1], under];
        Frame::panel(bronze, below, -Vec3::Y, frame.x, shade(BRONZE, 0.5));
    }
    // The finial: a stem, a knob, a cross.
    let tile = Surface::Stone.tile_metres();
    let tip = frame.at(niche.axis, base + high, -out * 0.1);
    let stem = (top - base - high).max(0.1);
    bronze.post(
        tip - Vec3::Y * 0.05,
        (0.09, 0.04),
        stem * 0.5,
        6,
        tile,
        BRONZE,
    );
    bronze.blob(
        tip + Vec3::Y * (stem * 0.5),
        Vec3::splat(0.08),
        tile,
        BRONZE,
        0.7,
    );
    let cross = top - stem * 0.4;
    let z = (-out * 0.1 - 0.02, -out * 0.1 + 0.02);
    let upright = [(niche.axis - 0.02, niche.axis + 0.02), (cross, top), z];
    boxed(bronze, frame, upright, true, BRONZE);
    let arms = [
        (niche.axis - stem * 0.16, niche.axis + stem * 0.16),
        (top - stem * 0.18, top - stem * 0.1),
        z,
    ];
    boxed(bronze, frame, arms, true, BRONZE);
    // The drapes: they hang from the valance, are gathered half way down
    // and fall fuller below the knot.
    let sill = site.floor + niche.sill;
    let knot = sill + (valance - sill) * 0.45;
    for side in [-1.0, 1.0] {
        let hung = |height: f32| frame.at(niche.axis + side * (wide - 0.06), height, -0.07);
        bronze.post(hung(knot), (0.05, 0.1), valance - knot, 6, tile, BRONZE);
        bronze.post(
            hung(sill + 0.3),
            (0.12, 0.05),
            knot - sill - 0.3,
            6,
            tile,
            BRONZE,
        );
        bronze.blob(hung(knot), Vec3::splat(0.07), tile, BRONZE, 0.7);
    }
}
