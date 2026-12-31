//! What one climbs to a portico and walks on there, drawn from the treads
//! of the front ([`rimini_domain::front::Tread`]): each a slab of stone,
//! solid down to the ground where the ground is.

use glam::{Vec2, Vec3};
use rimini_domain::front::{Tread, TreadKind};

use super::{Parts, Site, boxed};
use crate::mesh::{Tint, shade};
use crate::monuments::Frame;

/// The slab of stone along the edge of a terrace: how wide it is before
/// the cobbles start.
const EDGE: f32 = 0.45;
/// How far the cobbles of a terrace stand over the bed they are laid in.
const LAID: f32 = 0.012;
/// Cobbles nobody drives on: grey and pale.
const COBBLES: Tint = [0.86, 0.85, 0.82, 1.0];

/// The stone of steps: the dressed stone of the front, greyer from the
/// feet and the rain (the slabs it is drawn with are warm).
pub(super) fn worn(stone: Tint) -> Tint {
    let [red, green, blue, alpha] = stone;
    [red * 0.86, green * 0.92, (blue * 1.02).min(1.0), alpha]
}

/// Builds the steps, the terrace and the floor of a portico.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    // The front counts from the foot of its walls.
    let ground = |point: Vec2| (site.land)(point) - site.ground;
    for tread in site.front.treads(&ground) {
        let (x, z) = extent(site, &tread);
        let top = site.ground + tread.top;
        let square = squarely(site, &tread);
        let colour = match tread.kind {
            TreadKind::Step | TreadKind::Terrace => worn(site.stone),
            // The floor is a shade darker than the steps that climb to it.
            TreadKind::Floor => shade(worn(site.stone), 0.95),
        };
        let foot = site.under(&site.frame, x, z).min(top - 0.05);
        if !square {
            sector(site, &tread, (foot, top), colour, parts);
            continue;
        }
        let block = [x, (foot, top), z];
        boxed(&mut parts.paving, &site.frame, block, false, colour);
        if tread.kind == TreadKind::Terrace && x.1 - x.0 > 3.0 * EDGE && z.1 - z.0 > 2.0 * EDGE {
            let at = |x: f32, z: f32| site.frame.at(x, top + LAID, z);
            let bed = [
                at(x.0 + EDGE, z.0 + EDGE),
                at(x.1 - EDGE, z.0 + EDGE),
                at(x.1 - EDGE, z.1),
                at(x.0 + EDGE, z.1),
            ];
            Frame::panel(&mut parts.setts, bed, Vec3::Y, site.frame.x, COBBLES);
        }
    }
}

/// Whether a tread is a rectangle that runs along the front.
fn squarely(site: &Site, tread: &Tread) -> bool {
    let [a, b, c, _] = tread.plan;
    let along = site.front.along();
    (b - a).perp_dot(along).abs() < 1e-3 && (c - b).dot(along).abs() < 1e-3
}

/// A piece of a round end: from the middle of the circle, its first corner,
/// to two sides of the edge. Between it and the next nothing shows.
fn sector(site: &Site, tread: &Tread, (foot, top): (f32, f32), colour: Tint, parts: &mut Parts) {
    let world = |point: Vec2, y: f32| Vec3::new(point.x, y, -point.y);
    let level = |points: [Vec2; 4], y: f32| points.map(|point| world(point, y));
    let [middle, a, b, c] = tread.plan;
    let along = site.frame.x;
    let paving = &mut parts.paving;
    Frame::panel(paving, level(tread.plan, top), Vec3::Y, along, colour);
    for (from, to) in [(a, b), (b, c)] {
        let side = [
            world(from, foot),
            world(to, foot),
            world(to, top),
            world(from, top),
        ];
        let out = world(from.midpoint(to) - middle, 0.0);
        let edge = world(to - from, 0.0).normalize_or(along);
        Frame::panel(paving, side, out, edge, colour);
    }
    let radius = a.distance(middle);
    if tread.kind == TreadKind::Terrace && radius > 2.0 * EDGE {
        let inside = (radius - EDGE) / radius;
        let bed = tread.plan.map(|point| middle + (point - middle) * inside);
        Frame::panel(
            &mut parts.setts,
            level(bed, top + LAID),
            Vec3::Y,
            along,
            COBBLES,
        );
    }
}

/// From where to where a tread goes along the front and into the building.
fn extent(site: &Site, tread: &Tread) -> ((f32, f32), (f32, f32)) {
    let front = site.front;
    let span = |along: Vec2| {
        tread
            .plan
            .iter()
            .map(|corner| (*corner - front.from()).dot(along))
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            })
    };
    (span(front.along()), span(-front.towards()))
}
