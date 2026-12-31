//! The arm of a portico that goes on along a flank, on the level of the
//! street: its paving, laid on the ground as it goes, the wall at its back
//! with the pier at the corner, its vaults and their ties. What one sees
//! from the street of the same arches is in [`super::flank`].

use glam::{Vec2, Vec3};
use rimini_domain::front::{ArcadeFront, Ceiling, FlankArch, Hand};
use rimini_materials::Surface;

use super::flank::{FAR_WALL, piers};
use super::moulding::{BASE, Bed, CAPITAL, scaled, wrapped};
use super::portico::{OCHRE, Span, barrel, groin};
use super::{IRON, Parts, Site, boxed, rect, treads};
use crate::mesh::shade;
use crate::monuments::Frame;

/// The slabs of the paving: about this long, so that they follow the ground.
const SLAB: f32 = 1.5;
/// How far the paving lies over the ground the terrain gives there.
const LAID: f32 = 0.02;
/// The pier at the corner of the two walls at the back, where one walks
/// around it.
const CORNER: (f32, f32, f32) = rimini_domain::floor::portico::CORNER;

/// Builds the arm behind the flank at an end of the front.
pub(super) fn build(site: &Site, hand: Hand, parts: &mut Parts) {
    let front = site.front;
    let Some((_, length)) = front.flank(hand) else {
        return;
    };
    // Laid along the flank with the building on its left: from the corner
    // on the right flank, from the far end on the left one.
    let from = match hand {
        Hand::Left => front.beside(hand, length, 0.0),
        Hand::Right => front.beside(hand, 0.0, 0.0),
    };
    let along = match hand {
        Hand::Left => front.towards(),
        Hand::Right => -front.towards(),
    };
    let arm = Site {
        frame: Frame::new(from, along),
        length,
        ..*site
    };
    let place = |at: f32| match hand {
        Hand::Left => length - at,
        Hand::Right => at,
    };
    let span = |from: f32, to: f32| {
        let (a, b) = (place(from), place(to));
        (a.min(b), a.max(b))
    };
    paving(&arm, parts);
    let (thick, depth) = (front.thick(), front.depth());
    let far = length - FAR_WALL;
    let ceiling = arm.floor + front.crown() + 0.15;
    // The wall at the back, from the corner to the far end. Nobody has seen
    // what opens in it: it is left whole.
    let back = span(depth, far);
    let foot = arm.under(&arm.frame, back, (depth, depth));
    let wall = rect(back, (foot, ceiling));
    let plaster = &mut parts.stone;
    arm.frame.upright(plaster, -1.0, depth, &wall, OCHRE);
    corner(&arm, span(depth, depth + CORNER.0), parts);
    let behind: Vec<f32> = piers(front, hand)
        .into_iter()
        .filter(|middle| *middle > depth + CORNER.0 + 0.3 && *middle < far - 0.4)
        .map(place)
        .collect();
    pilasters(&arm, &behind, parts);
    let bays = bays(front, hand, far);
    if let Ceiling::Vaults { tied } = front.ceiling() {
        let across = (f32::midpoint(thick, depth), (depth - thick) * 0.5);
        for bay in &bays {
            groin(&arm, Span::of(span(bay.0, bay.1)), across, parts);
        }
        for strip in between(&bays, far) {
            barrel(&arm, span(strip.0, strip.1), across, &mut parts.stone);
        }
        if tied {
            ties(&arm, hand, &bays, parts);
        }
    } else {
        let at = |x: f32, z: f32| arm.frame.at(x, ceiling, z);
        let (from, to) = span(thick, far);
        let lid = [
            at(from, thick),
            at(to, thick),
            at(to, depth),
            at(from, depth),
        ];
        let colour = shade(arm.stone, 0.95);
        Frame::panel(&mut parts.stone, lid, -Vec3::Y, arm.frame.x, colour);
    }
}

/// The bays of the arm from the corner on, one behind every arch, the first
/// as wide as the portico is deep.
fn bays(front: &ArcadeFront, hand: Hand, far: f32) -> Vec<(f32, f32)> {
    let (thick, depth) = (front.thick(), front.depth());
    let mut bays = vec![(thick, depth)];
    if let Some((flank, _)) = front.flank(hand) {
        let beyond = flank.arches.iter().map(FlankArch::span);
        bays.extend(beyond.filter(|(from, to)| *from >= depth && *to <= far));
    }
    bays
}

/// What is left between one bay and the next, and after the last.
fn between(bays: &[(f32, f32)], far: f32) -> Vec<(f32, f32)> {
    let starts = bays.iter().skip(1).map(|bay| bay.0).chain([far]);
    bays.iter()
        .zip(starts)
        .map(|(bay, start)| (bay.1, start))
        .collect()
}

/// The paving: slabs from the flank to the wall at the back and as long as
/// the flank, each corner on the ground.
fn paving(site: &Site, parts: &mut Parts) {
    let depth = site.front.depth();
    let cuts = |length: f32| {
        let count = (length / SLAB).ceil().max(1.0);
        let mut at = Vec::new();
        let mut step = 0.0;
        while step <= count {
            at.push(length * step / count);
            step += 1.0;
        }
        at
    };
    let colour = treads::slabs(site);
    let tile = Surface::SawnSlabs.tile_metres();
    let at = |x: f32, z: f32| {
        let point = site.frame.at(x, 0.0, z);
        let ground = (site.land)(Vec2::new(point.x, -point.z));
        site.frame.at(x, ground + LAID, z)
    };
    for x in cuts(site.length).windows(2) {
        for z in cuts(depth).windows(2) {
            let slab = [
                at(x[0], z[0]),
                at(x[1], z[0]),
                at(x[1], z[1]),
                at(x[0], z[1]),
            ];
            Frame::panel_by(tile, &mut parts.floor, slab, Vec3::Y, site.frame.x, colour);
        }
    }
}

/// The pier where the wall at the back of the front meets that of the arm:
/// white above, stone at its foot, with a cap and a base.
fn corner(site: &Site, x: (f32, f32), parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (wide, proud, high) = CORNER;
    let depth = front.depth();
    // It stands out of the wall of the arm and, past the corner, of the other.
    let beyond = if x.0 > depth - 0.01 {
        (x.0 - proud, x.1)
    } else {
        (x.0, x.1 + proud)
    };
    let z = (depth - proud, depth + wide);
    let springing = site.floor + front.springing();
    let stone = &mut parts.stone;
    let shaft = [beyond, (site.floor + high, springing), z];
    boxed(stone, frame, shaft, false, site.stone);
    let (wider, deeper) = ((beyond.0 - 0.1, beyond.1 + 0.1), (z.0 - 0.1, z.1 + 0.1));
    let foot = site.under(frame, wider, deeper);
    let grey = shade(site.stone, 0.9);
    let base = [wider, (foot, site.floor + high), deeper];
    boxed(stone, frame, base, false, grey);
    let level = Bed::level(frame, 0.0);
    let cap = scaled(&CAPITAL, 0.08, (site.floor + high - 0.18, 0.18));
    let round = (z.1, z.1 - deeper.0);
    wrapped(stone, &level, wider, round, &cap, grey);
    let skirting = scaled(&BASE, 0.06, (site.floor + PLINTH, 0.18));
    wrapped(stone, &level, wider, round, &skirting, grey);
    let head = scaled(&CAPITAL, 0.12, (springing - 0.56, 0.45));
    let round = (z.1, z.1 - z.0);
    wrapped(stone, &level, beyond, round, &head, shade(site.stone, 0.8));
}

/// Where the moulding at the foot of the corner pier starts, above the floor.
const PLINTH: f32 = 0.23;

/// The white pilasters on the wall at the back, behind the piers.
fn pilasters(site: &Site, middles: &[f32], parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (depth, half) = (front.depth(), front.pier() * 0.5);
    let under = site.floor + front.springing() - 0.56;
    let level = Bed::level(frame, 0.0);
    let capital = scaled(&CAPITAL, 0.12, (under, 0.45));
    for middle in middles {
        let x = (middle - half, middle + half);
        let z = (depth - 0.06, depth);
        let foot = site.under(frame, x, z);
        let stone = &mut parts.stone;
        boxed(stone, frame, [x, (foot, under), z], false, site.stone);
        let grey = shade(site.stone, 0.8);
        wrapped(stone, &level, x, (depth, 0.06), &capital, grey);
    }
}

/// The iron ties of the arm: one across every arch of the flank, one from
/// every pier to the wall at the back.
fn ties(site: &Site, hand: Hand, bays: &[(f32, f32)], parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (thick, depth) = (front.thick(), front.depth());
    let level = site.floor + front.springing() + 0.1;
    let y = (level, level + 0.04);
    let place = |at: f32| match hand {
        Hand::Left => site.length - at,
        Hand::Right => at,
    };
    let Some((flank, _)) = front.flank(hand) else {
        return;
    };
    let iron = &mut parts.iron;
    for arch in &flank.arches {
        let (from, to) = arch.span();
        let (a, b) = (place(from), place(to));
        let middle = (thick * 0.5 - 0.02, thick * 0.5 + 0.02);
        boxed(iron, frame, [(a.min(b), a.max(b)), y, middle], true, IRON);
    }
    // Between one bay and the next, from the pier to the back.
    for pair in bays.windows(2) {
        let at = place(f32::midpoint(pair[0].1, pair[1].0));
        let across = [(at - 0.02, at + 0.02), y, (thick, depth)];
        boxed(iron, frame, across, true, IRON);
    }
}
