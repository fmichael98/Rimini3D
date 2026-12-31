//! A side wall the portico goes round to ([`rimini_domain::front::Flank`]):
//! the same storey of arches on piers with their pilasters, the same
//! windows above. What runs along the front — its entablature, its courses,
//! its cornice, the balcony at the corner — is run around the corner with
//! it, not here.

use rimini_domain::front::{Beyond, Hand, Turned};

use super::moulding::{Bed, CAPITAL, scaled, sweep};
use super::wall::{Hole, pierced, window};
use super::{CUSHION, PEDESTAL, Parts, STRIP, Site, boxed, dress, fittings, rect};
use crate::mesh::shade;
use crate::monuments::{Frame, curve, intrados};

/// How thick the wall is at the far end of an arm of the portico, and the
/// middles of the piers of a flank that have a pilaster: shared with who
/// walks there.
pub(super) use rimini_domain::floor::portico::{FAR_WALL, flank_piers as piers};

/// Where the entablature steps forward along a flank, from the corner on:
/// over the column at the corner and over every pilaster.
pub(super) fn forward(site: &Site, hand: Hand) -> Vec<(f32, f32, f32)> {
    let strip = STRIP.0 * 0.5;
    piers(site.front, hand)
        .into_iter()
        .map(|middle| (middle - strip, middle + strip, STRIP.1))
        .collect()
}

/// Builds the stretch of a flank `site` is laid along, from `bottom` up
/// (the ground, or the top of what stands against it).
pub(super) fn build(site: &Site, turned: &Turned, bottom: f32, parts: &mut Parts) {
    let stands = bottom <= site.ground + 0.1;
    if stands {
        arcade(site, turned, parts);
        dressing(site, turned, parts);
    }
    let low = if stands { site.top } else { bottom };
    if site.eaves - low < 0.2 {
        return;
    }
    let front = site.front;
    let shown = || {
        front
            .rows()
            .iter()
            .filter(|row| site.floor + row.sill >= low)
            .flat_map(|row| turned.windows.iter().map(move |axis| (row, *axis)))
    };
    let holes: Vec<Hole> = shown()
        .map(|(row, axis)| Hole {
            x: (axis - row.width * 0.5, axis + row.width * 0.5),
            y: (site.floor + row.sill, site.floor + row.lintel),
            round: false,
        })
        .collect();
    let face = ((0.0, site.length), (low, site.eaves));
    let wall = &mut parts.wall;
    pierced(wall, &site.frame, (-1.0, 0.0), face, &holes, site.brick);
    for (row, axis) in shown() {
        window(site, row, axis, parts);
    }
    for pipe in &turned.pipes {
        fittings::down_the_wall(site, *pipe, &mut parts.iron);
    }
}

/// How far inside the wall one sees its inner face: as deep as the portico
/// is before it ends, or all along an arm of it.
fn inside(site: &Site, turned: &Turned) -> (f32, f32) {
    if turned.beyond == Beyond::Street {
        return (0.0, site.length);
    }
    let depth = site.front.depth();
    if turned.hand == Hand::Left {
        (turned.corner - depth, turned.corner)
    } else {
        (turned.corner, turned.corner + depth)
    }
}

/// The storey of the arches: the piers on their plinths, the wall over
/// each arch, the inside of the arches.
fn arcade(site: &Site, turned: &Turned, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let thick = front.thick();
    let within = inside(site, turned);
    let mut edges = vec![0.0];
    edges.extend(turned.arches.iter().flat_map(|arch| [arch.0, arch.1]));
    edges.push(site.length);
    for solid in edges.chunks(2) {
        let (from, to) = (solid[0], solid[1]);
        if to - from < 0.02 {
            continue;
        }
        // The pier at the corner is of stone, like its other face.
        let at_the_corner = (turned.corner - from).abs() < 0.1 || (turned.corner - to).abs() < 0.1;
        let (mesh, colour) = if at_the_corner {
            (&mut parts.stone, site.stone)
        } else {
            (&mut parts.wall, site.brick)
        };
        let foot = site.under(frame, (from, to), (0.0, thick));
        frame.upright(mesh, -1.0, 0.0, &rect((from, to), (foot, site.top)), colour);
        let seen = (from.max(within.0), to.min(within.1));
        if seen.1 > seen.0 {
            let face = rect(seen, (foot, site.top));
            frame.upright(mesh, 1.0, thick, &face, shade(colour, 0.85));
        }
        let (x, z) = ((from - 0.04, to + 0.04), (-0.06, thick + 0.04));
        let plinth = [x, (site.under(frame, x, z), site.floor + PEDESTAL.0), z];
        boxed(&mut parts.stone, frame, plinth, false, site.stone);
    }
    let springing = site.floor + front.springing();
    let rise = front.crown() - front.springing();
    for &(from, to) in &turned.arches {
        let half = (to - from) * 0.5;
        let arch = curve(from + half, half, springing, rise);
        let foot = site.under(frame, (from, to), (0.0, thick));
        through(site, &arch, (foot, site.top), thick, parts);
    }
}

/// The wall over an arch on its two faces, and the inside of the arch.
fn through(
    site: &Site,
    arch: &[(f32, f32)],
    (foot, top): (f32, f32),
    thick: f32,
    parts: &mut Parts,
) {
    let frame = &site.frame;
    for pair in arch.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let over = [(x0, y0), (x1, y1), (x1, top), (x0, top)];
        frame.upright(&mut parts.wall, -1.0, 0.0, &over, site.brick);
        let inner = shade(site.brick, 0.85);
        frame.upright(&mut parts.wall, 1.0, thick, &over, inner);
    }
    let middle = Frame {
        origin: frame.origin + frame.z * (thick * 0.5),
        x: frame.x,
        z: frame.z,
    };
    let inner = shade(site.brick, 0.9);
    intrados(&middle, &mut parts.wall, arch, foot, thick * 0.5, inner);
}

/// The pilasters on the piers and the cushions the arches spring from.
fn dressing(site: &Site, turned: &Turned, parts: &mut Parts) {
    let front = site.front;
    let half = front.pier() * 0.5;
    let way = if turned.hand == Hand::Left { -1.0 } else { 1.0 };
    let middles: Vec<f32> = piers(front, turned.hand)
        .into_iter()
        .map(|middle| turned.corner + way * middle)
        .filter(|middle| (0.0..site.length).contains(middle))
        .collect();
    for &middle in &middles {
        // As wide as the pier is between the two arches beside it.
        let reach = turned
            .arches
            .iter()
            .flat_map(|arch| [arch.0, arch.1])
            .map(|jamb| (jamb - middle).abs())
            .filter(|away| *away < half * 2.0)
            .fold(half, f32::min);
        dress(site, middle, reach, parts);
    }
    // The jambs no pilaster stands beside: a cushion that turns a little
    // onto the two faces of the wall.
    let thick = front.thick();
    let springing = site.floor + front.springing();
    let cushion = scaled(&CAPITAL, CUSHION.1, (springing - CUSHION.0, CUSHION.0));
    let level = Bed::level(&site.frame, 0.0);
    for &(from, to) in &turned.arches {
        for (jamb, path) in [
            (
                from,
                [
                    (from - 0.25, 0.0),
                    (from, 0.0),
                    (from, thick),
                    (from - 0.6, thick),
                ],
            ),
            (
                to,
                [(to + 0.6, thick), (to, thick), (to, 0.0), (to + 0.25, 0.0)],
            ),
        ] {
            if middles
                .iter()
                .any(|middle| (middle - jamb).abs() < half * 2.0)
            {
                continue;
            }
            sweep(&mut parts.stone, &level, &path, &cushion, false, site.stone);
        }
    }
}

/// The arch an arm of the portico opens with at its far end, through the
/// wall `site` is laid along: its hole.
pub(super) fn way_out(site: &Site, (from, to): (f32, f32)) -> Hole {
    let foot = site.under(&site.frame, (from, to), (0.0, FAR_WALL));
    Hole {
        x: (from, to),
        y: (foot, site.floor + site.front.crown()),
        round: true,
    }
}

/// What that hole goes through: the inside of the arch, and the wall
/// around it seen from the portico.
pub(super) fn out(site: &Site, hole: &Hole, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let half = (hole.x.1 - hole.x.0) * 0.5;
    let axis = hole.x.0 + half;
    let arch = curve(axis, half, site.floor + front.springing(), half);
    let wide = (front.depth() - front.thick()) * 0.5;
    for (from, to) in [(axis - wide, hole.x.0), (hole.x.1, axis + wide)] {
        let face = rect((from, to), (hole.y.0, site.top));
        let inner = shade(site.brick, 0.85);
        frame.upright(&mut parts.wall, 1.0, FAR_WALL, &face, inner);
    }
    for pair in arch.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let over = [(x0, y0), (x1, y1), (x1, site.top), (x0, site.top)];
        let inner = shade(site.brick, 0.85);
        frame.upright(&mut parts.wall, 1.0, FAR_WALL, &over, inner);
    }
    let middle = Frame {
        origin: frame.origin + frame.z * (FAR_WALL * 0.5),
        x: frame.x,
        z: frame.z,
    };
    let inner = shade(site.brick, 0.9);
    let deep = FAR_WALL * 0.5;
    intrados(&middle, &mut parts.wall, &arch, hole.y.0, deep, inner);
}
