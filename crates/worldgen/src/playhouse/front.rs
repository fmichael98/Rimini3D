//! The main front: the steps, the two orders with their entablatures, the
//! wall of the arches behind the columns, the great windows of the loggia,
//! the band that carries an inscription in the real one (here a tablet
//! with nothing written on it), and the attic over the eaves.

use rimini_domain::floor::theatre;
use rimini_domain::playhouse::Storey;

use super::orders::{Capital, column};
use super::{
    GLASS, Hole, JOINERY, Parts, Site, Span, archivolt, block, brick_tile, filled, floor, lining,
    pierced, wall,
};
use crate::arcade::moulding::{BAND, Bed, scaled, sweep};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, curve};

/// How far a window hangs behind the face of its wall.
const SET_BACK: f32 = 0.3;
/// How wide the band around the arches is, and how far it stands out.
const RING: (f32, f32) = (0.42, 0.05);
/// How far the pilasters behind the columns stand out of their wall.
const PILASTER: f32 = theatre::PILASTER;
/// How long the ends of the attic are along the flanks, and how thick it is.
const ATTIC: (f32, f32) = (2.9, 0.4);

/// Builds the front.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let facade = &site.measures.facade;
    steps(site, parts);
    for x in site.house.columns() {
        column(site, x, &facade.lower, Capital::Ionic, parts);
        column(site, x, &facade.upper, Capital::Corinthian, parts);
    }
    for storey in [&facade.lower, &facade.upper] {
        beam(site, storey, parts);
        behind_the_columns(site, storey, parts);
    }
    loggia(site, parts);
    band(site, parts);
    attic(site, parts);
}

/// The steps between the columns, and the pedestals these stand on: blocks
/// of white stone from the piazza to the floor of the portico.
fn steps(site: &Site, parts: &mut Parts) {
    let (measures, frame) = (site.measures, &site.frame);
    let rise = measures.floor / f32::from(measures.steps.0);
    let pale = shade(site.stone, 0.92);
    let tile = Surface::Marble.tile_metres();
    let edge = theatre::floor_edge(site.house);
    let between = theatre::steps_across(site.house);
    // The two ends of the flight, closed from the piazza to the floor.
    for (across, depth) in theatre::cheeks(site.house) {
        let foot = site.lowest([across.0, across.1], [depth.0, depth.1]);
        let cheek = [across, (foot, 0.0), (depth.0, depth.1 + 0.02)];
        block(&mut parts.stone, frame, cheek, tile, pale);
    }
    // The very steps one climbs.
    for step in theatre::steps(site.house, site.land) {
        let top = step.top - measures.floor;
        let slab = [between, (top - rise, top), step.depth];
        block(&mut parts.stone, frame, slab, tile, pale);
    }
    let last = [between, (-rise, 0.0), (edge, edge + 0.5)];
    block(&mut parts.stone, frame, last, tile, pale);
    for x in site.house.columns() {
        let (across, depth) = theatre::pedestal(site.house, x);
        // A die on a plinth a little wider, down to the ground at its foot.
        let foot = (site.land)(site.house.at(x, depth.0)).min(0.0) - measures.floor;
        let grown = |(low, high): (f32, f32), by: f32| (low - by, high + by);
        let die = [across, (foot - crate::DUG_IN, -0.002), depth];
        block(&mut parts.stone, frame, die, tile, site.stone);
        let plinth = [
            grown(across, 0.04),
            (foot - crate::DUG_IN, foot + 0.16),
            grown(depth, 0.04),
        ];
        block(
            &mut parts.stone,
            frame,
            plinth,
            tile,
            shade(site.stone, 0.94),
        );
    }
}

/// What the columns of a storey carry: a beam of brick from the front back
/// to the wall behind them, with a moulding along it.
fn beam(site: &Site, storey: &Storey, parts: &mut Parts) {
    let (frame, half) = (&site.frame, site.half());
    let deep = site.measures.facade.wall;
    let y = (storey.head, storey.cornice);
    wall(&mut parts.brick, frame, (-half, half), y, 0.0, site.brick);
    for side in [-1.0, 1.0] {
        let end = site.flank(side);
        let x = end.stretch((0.0, deep));
        wall(&mut parts.brick, &end.frame, x, y, 0.0, site.brick);
    }
    let under = ((-half, half), (0.0, deep));
    let dark = shade(site.brick, 0.8);
    let look = (false, brick_tile());
    floor(&mut parts.brick, frame, under, storey.head, look, dark);
    let bed = Bed::level(frame, storey.beam + 0.03);
    let path = [(-half, deep), (-half, 0.0), (half, 0.0), (half, deep)];
    let fillet = scaled(&BAND, 0.07, (0.0, 0.12));
    let colour = shade(site.brick, 0.88);
    sweep(&mut parts.brick, &bed, &path, &fillet, false, colour);
}

/// The wall behind the columns of a storey, open at its arches, with a
/// pilaster behind each column.
fn behind_the_columns(site: &Site, storey: &Storey, parts: &mut Parts) {
    let (facade, frame, half) = (&site.measures.facade, &site.frame, site.half());
    let below = storey.foot < facade.upper.foot;
    let arches = if below {
        &facade.arches
    } else {
        &facade.windows
    };
    let holes: Vec<Hole> = site
        .house
        .axes()
        .map(|axis| Hole::arched(axis, arches.width * 0.5, arches.sill, arches.springing))
        .collect();
    let y = (storey.foot, storey.head);
    let whole = ((-half, half), y);
    let face = facade.wall;
    pierced(
        &mut parts.brick,
        frame,
        (-1.0, face),
        whole,
        &holes,
        site.brick,
    );
    let through = if below { facade.thick } else { SET_BACK };
    for hole in &holes {
        let lined = (face, face + through);
        lining(
            &mut parts.brick,
            frame,
            hole,
            lined,
            shade(site.brick, 0.84),
        );
        let warm = shade(site.brick, 1.08);
        archivolt(&mut parts.brick, frame, hole, RING, face, warm);
    }
    // The pilasters, and between them and the arches what the arches spring from.
    let wide = storey.diameter * 0.46;
    let tile = Surface::Marble.tile_metres();
    for x in site.house.columns() {
        let reach = |grow: f32| {
            let reach = wide * grow;
            ((x - reach).max(-half), (x + reach).min(half))
        };
        let shaft = [
            reach(1.0),
            (storey.foot, storey.capital),
            (face - PILASTER, face),
        ];
        let lit = shade(site.brick, 1.06);
        block(&mut parts.brick, frame, shaft, brick_tile(), lit);
        let neck = storey.head - (storey.head - storey.capital) * 0.3;
        let pale = shade(site.stone, 0.94);
        for (grow, y, out) in [
            (1.08, (storey.capital, neck), 1.25),
            (1.3, (neck, storey.head), 1.7),
            (1.25, (storey.foot, storey.foot + 0.35), 1.5),
        ] {
            let piece = [reach(grow), y, (face - PILASTER * out, face)];
            block(&mut parts.stone, frame, piece, tile, pale);
        }
    }
    let mut edges = vec![-half];
    edges.extend(holes.iter().flat_map(|hole| [hole.x.0, hole.x.1]));
    edges.push(half);
    let impost = (arches.springing - 0.26, arches.springing);
    for pier in edges.chunks(2) {
        let x = (pier[0].max(-half), pier[1].min(half));
        let cushion = [x, impost, (face - 0.09, face)];
        block(
            &mut parts.brick,
            frame,
            cushion,
            brick_tile(),
            shade(site.brick, 0.82),
        );
    }
}

/// The floor of the loggia and its great windows.
fn loggia(site: &Site, parts: &mut Parts) {
    let (facade, frame, half) = (&site.measures.facade, &site.frame, site.half());
    let deck = ((-half, half), (0.0, facade.wall));
    let look = (true, Surface::Marble.tile_metres());
    floor(
        &mut parts.stone,
        frame,
        deck,
        facade.windows.sill,
        look,
        site.stone,
    );
    let windows = &facade.windows;
    for axis in site.house.axes() {
        let hole = Hole::arched(axis, windows.width * 0.5, windows.sill, windows.springing);
        glazed(parts, frame, &hole, facade.wall + SET_BACK, (6, 7));
    }
}

/// A window closed by glass in a frame of wood: `panes` across and up, and
/// over them, if its head is round, a fan of rays round a small half circle.
pub(super) fn glazed(
    parts: &mut Parts,
    frame: &Frame,
    hole: &Hole,
    z: f32,
    (across, up): (u8, u8),
) {
    let look = (Surface::Glass.tile_metres(), GLASS);
    filled(&mut parts.glass, frame, hole, z, look);
    let bars = z - 0.03;
    let wood = &mut parts.joinery;
    let springing = hole.springing();
    let radius = hole.radius();
    let axis = f32::midpoint(hole.x.0, hole.x.1);
    let thin = 0.035;
    let mut bar = |x: Span, y: Span| wall(wood, frame, x, y, bars, JOINERY);
    if springing - hole.y.0 > 0.3 {
        for pane in 0..=across {
            let at = hole.x.0 + (hole.x.1 - hole.x.0) * f32::from(pane) / f32::from(across);
            let x = ((at - thin).max(hole.x.0), (at + thin).min(hole.x.1));
            bar(x, (hole.y.0, springing));
        }
        for row in 0..up {
            let at = hole.y.0 + (springing - hole.y.0) * f32::from(row) / f32::from(up);
            bar(hole.x, (at, at + 2.0 * thin));
        }
    }
    bar(hole.x, (springing - 2.5 * thin, springing + 1.5 * thin));
    if !hole.round {
        return;
    }
    // Along the head, round the little half circle, and the rays between.
    for (outer, wide) in [(radius, 0.1), (radius * 0.34, 0.06)] {
        arc(wood, frame, (axis, springing), (outer - wide, outer), bars);
    }
    let rays = if radius > 1.6 { 9_u8 } else { 7 };
    for ray in 1..rays {
        let turn = core::f32::consts::PI * f32::from(ray) / f32::from(rays);
        let (sin, cos) = turn.sin_cos();
        let point = |reach: f32, side: f32| {
            let x = axis + reach * cos - side * thin * 0.7 * sin;
            frame.at(x, springing + reach * sin + side * thin * 0.7 * cos, bars)
        };
        let (near, far) = (radius * 0.32, radius);
        let corners = [
            point(near, -1.0),
            point(far, -1.0),
            point(far, 1.0),
            point(near, 1.0),
        ];
        super::sheet(wood, &corners, (-frame.z, frame.x), 1.0, JOINERY);
    }
}

/// A half ring on the face of a window.
fn arc(mesh: &mut MeshBuffer, frame: &Frame, centre: (f32, f32), reach: Span, z: f32) {
    let ring = |radius: f32| curve(centre.0, radius, centre.1, radius);
    let (inner, outer) = (ring(reach.0), ring(reach.1));
    for step in 1..inner.len() {
        let corners = [inner[step - 1], inner[step], outer[step], outer[step - 1]];
        let corners = corners.map(|(x, y)| frame.at(x, y, z));
        super::sheet(mesh, &corners, (-frame.z, frame.x), 1.0, JOINERY);
    }
}

/// The band between the two orders, its coping of stone, and the tablet
/// where the real one carries its inscription.
fn band(site: &Site, parts: &mut Parts) {
    let (facade, frame, half) = (&site.measures.facade, &site.frame, site.half());
    let y = (facade.lower.top, facade.windows.sill);
    wall(&mut parts.brick, frame, (-half, half), y, 0.0, site.brick);
    for side in [-1.0, 1.0] {
        let end = site.flank(side);
        let x = end.stretch((0.0, facade.wall));
        wall(&mut parts.brick, &end.frame, x, y, 0.0, site.brick);
    }
    let high = y.1 - y.0;
    let tablet = [
        (-half * 0.86, half * 0.86),
        (y.0 + high * 0.3, y.0 + high * 0.76),
        (-0.025, 0.0),
    ];
    let pale = shade(site.brick, 1.06);
    block(&mut parts.brick, frame, tablet, brick_tile(), pale);
    let bed = Bed::level(frame, y.1 - 0.16);
    let deep = facade.wall;
    let path = [(-half, deep), (-half, 0.0), (half, 0.0), (half, deep)];
    let coping = scaled(&BAND, 0.09, (0.0, 0.16));
    sweep(&mut parts.stone, &bed, &path, &coping, false, site.stone);
}

/// The attic: a low wall of brick over the eaves of the front, turning a
/// little way along the flanks, under its coping of stone.
fn attic(site: &Site, parts: &mut Parts) {
    let facade = &site.measures.facade;
    let (set, _, top) = facade.attic;
    let (frame, half) = (&site.frame, site.half() - set);
    // It goes down into the roof it stands on.
    let foot = facade.upper.top - 0.3;
    let (long, thick) = ATTIC;
    let walls = [
        ((-half, half), (set, set + thick)),
        ((-half, -half + thick), (set + thick, set + long)),
        ((half - thick, half), (set + thick, set + long)),
    ];
    let tile = Surface::Marble.tile_metres();
    let raise = |mesh: &mut MeshBuffer, grow: f32, y: Span, tile: f32, colour: Tint| {
        for ((x0, x1), (z0, z1)) in walls {
            let body = [(x0 - grow, x1 + grow), y, (z0 - grow, z1 + grow)];
            block(mesh, frame, body, tile, colour);
        }
    };
    let coping = top - 0.14;
    raise(
        &mut parts.brick,
        0.0,
        (foot, coping),
        brick_tile(),
        site.brick,
    );
    raise(&mut parts.stone, 0.07, (coping, top), tile, site.stone);
}
