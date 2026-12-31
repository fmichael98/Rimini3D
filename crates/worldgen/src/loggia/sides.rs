//! The two long sides: arches between piers, a pilaster on each pier, the
//! entablature they carry, and inside the lower pilasters under the impost.

use glam::Vec3;
use rimini_domain::loggia::{INNER_PILASTER, PILASTER, PILASTER_BACK};

use super::{IRON, Parts, Site, around, moulded, plinth};
use crate::arcade::moulding::{BAND, Bed, CAPITAL, scaled};
use crate::mesh::Surface;
use crate::monuments::Frame;
use crate::playhouse::{Hole, Span, block, brick_tile, lining, pierced};

/// How thick a downpipe is, and how far it stands out of the wall.
const PIPE: (f32, f32) = (0.045, 0.1);

/// Builds both sides.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    for side in [-1.0, 1.0] {
        wall(site, side, parts);
        pilasters(site, side, parts);
        piers(site, side, parts);
        pipes(site, side, parts);
    }
}

/// The frame of a side for who stands in the lane and looks at it, and
/// where a point along the room is in it.
fn seen(site: &Site, side: f32) -> (Frame, impl Fn(Span) -> Span) {
    let (half, length) = (site.measures.hall.half, site.measures.length);
    let axis = site.measures.axis;
    let start = if side > 0.0 { 0.0 } else { length };
    let frame = Frame::new(site.hall.at(half * side, start), axis * side);
    let place = move |(from, to): Span| {
        if side > 0.0 {
            (from, to)
        } else {
            (length - to, length - from)
        }
    };
    (frame, place)
}

fn wall(site: &Site, side: f32, parts: &mut Parts) {
    let (hall, heights) = (&site.measures.hall, &site.measures.heights);
    let (frame, place) = seen(site, side);
    let arch = site.hall.arch();
    let start = site.hall.behind_the_front(hall.half * side) - 0.05;
    let along = place((start, site.measures.length));
    let y = (site.low, heights.eaves.1);
    let holes: Vec<Hole> = site
        .hall
        .openings()
        .map(|opening| {
            let (from, to) = place(opening);
            Hole::arched(f32::midpoint(from, to), arch.radius, y.0, arch.springing)
        })
        .collect();
    let mesh = &mut parts.brick;
    let wall = (along, y);
    pierced(mesh, &frame, (-1.0, 0.0), wall, &holes, site.brick);
    pierced(mesh, &frame, (1.0, hall.wall), wall, &holes, site.brick);
    let tie = arch.springing + 0.42;
    for hole in &holes {
        lining(mesh, &frame, hole, (0.0, hall.wall), site.brick);
        let middle = hall.wall * 0.3;
        let bar = [hole.x, (tie, tie + 0.03), (middle, middle + 0.03)];
        block(&mut parts.iron, &frame, bar, 1.2, IRON);
    }
    // Up to the tiles, behind the gutter.
    let head = super::roof::line(site, hall.half) - super::roof::THICK;
    let top = [along, (y.1, head), (0.0, hall.wall)];
    block(&mut parts.brick, &frame, top, brick_tile(), site.brick);
    // What the pilasters carry, over the arches.
    let band = [
        along,
        (heights.capital.1, heights.eaves.0),
        (-PILASTER, 0.0),
    ];
    block(&mut parts.brick, &frame, band, brick_tile(), site.brick);
    let level = Bed::level(&frame, 0.0);
    let path = [(along.0, -PILASTER), (along.1, -PILASTER)];
    let fillet = scaled(&BAND, 0.04, (heights.capital.1 + 0.1, 0.055));
    moulded(&mut parts.brick, &level, &path, &fillet, false, site.brick);
}

fn pilasters(site: &Site, side: f32, parts: &mut Parts) {
    let heights = &site.measures.heights;
    let (frame, place) = seen(site, side);
    let level = Bed::level(&frame, 0.0);
    let (foot, head) = heights.capital;
    let capital = scaled(&CAPITAL, 0.13, (foot, head - foot));
    let necking = scaled(&BAND, 0.04, (foot - 0.3, 0.06));
    for pilaster in site.hall.pilasters() {
        let u = place(pilaster);
        let shaft = [u, (site.low, head), (-PILASTER, 0.0)];
        let mesh = &mut parts.brick;
        block(mesh, &frame, shaft, brick_tile(), site.brick);
        let path = [(u.0, 0.0), (u.0, -PILASTER), (u.1, -PILASTER), (u.1, 0.0)];
        for profile in [&capital[..], &necking[..], &plinth(site.low)[..]] {
            moulded(mesh, &level, &path, profile, false, site.brick);
        }
    }
}

/// The piers below the imposts: the pilaster inside, the impost and the
/// plinth that go round each.
fn piers(site: &Site, side: f32, parts: &mut Parts) {
    let hall = &site.measures.hall;
    let top = site.measures.heights.impost;
    let level = Bed::level(&site.room, 0.0);
    let impost = scaled(&CAPITAL, 0.12, (top - 0.55, 0.55));
    let (outer, inner) = (hall.half * side, site.inside() * side);
    let near = (site.inside() - INNER_PILASTER) * side;
    let ends = [
        (site.hall.behind_the_front(outer) - 0.05, hall.end),
        (site.measures.length - hall.end, site.measures.length - 0.1),
    ];
    let piers = site.hall.piers().into_iter().map(|pier| (pier, true));
    let ends = ends.into_iter().map(|end| (end, false));
    for ((from, to), whole) in piers.chain(ends) {
        let mut ring = vec![(outer, from), (outer, to), (inner, to)];
        let (start, stop) = (from + PILASTER_BACK, to - PILASTER_BACK);
        if whole {
            ring.extend([(inner, stop), (near, stop), (near, start), (inner, start)]);
            let across = (near.min(inner), near.max(inner));
            let shaft = [across, (site.low, top - 0.05), (start, stop)];
            let mesh = &mut parts.brick;
            block(mesh, &site.room, shaft, brick_tile(), site.brick);
        }
        ring.push((inner, from));
        let ring = around(ring);
        for profile in [&impost[..], &plinth(site.low)[..]] {
            moulded(&mut parts.brick, &level, &ring, profile, true, site.brick);
        }
        // The top of the impost, where the arches start back from its edge.
        let lid = [(outer, from), (outer, to), (inner, to), (inner, from)];
        let lid = lid.map(|(x, s)| site.room.at(x, top, s));
        Frame::panel(&mut parts.brick, lid, Vec3::Y, site.room.x, site.brick);
    }
}

/// The downpipes from the gutter: down the middle of every
/// other pilaster, beginning from the front, and one by the corner of the rear.
fn pipes(site: &Site, side: f32, parts: &mut Parts) {
    let (frame, place) = seen(site, side);
    let (radius, out) = PIPE;
    let top = site.measures.heights.eaves.1;
    let tile = Surface::Metal.tile_metres();
    let length = site.measures.length;
    let along = site.hall.piers().into_iter().step_by(2);
    let on = along.map(|pier| (f32::midpoint(pier.0, pier.1), PILASTER + out));
    for (s, out) in on.chain([(length - site.measures.hall.end * 0.52, out)]) {
        let (u, _) = place((s, s));
        let foot = frame.at(u, site.low, -out);
        let high = top - 0.55 - site.low;
        parts.iron.post(foot, (radius, radius), high, 8, tile, IRON);
        // Out under the cornice to the gutter.
        let from = frame.at(u, top - 0.6, -out);
        let to = frame.at(u, top - 0.05, -PILASTER - 0.4);
        super::beam(
            &mut parts.iron,
            (from, to),
            (radius * 2.0, radius * 2.0),
            IRON,
        );
    }
}
