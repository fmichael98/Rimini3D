//! The portico behind the arches: the wall at the back with its doors and
//! windows, and its cover — a flat ceiling, or a groin vault over every bay
//! with the iron ties that hold the arches. (Its steps and its floor are in
//! [`super::treads`].)

use core::f32::consts::PI;

use glam::Vec3;
use rimini_domain::front::{BackOpening, Ceiling, Hand, Opening, Order};

use super::moulding::{Bed, CAPITAL, scaled, sweep, wrapped};
use super::wall::{Hole, pierced, reveals};
use super::{IRON, Parts, Site, boxed, rect};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::{Frame, curve, facing, intrados};

/// The plaster of the wall at the back of a portico: yellow ochre.
pub(super) const OCHRE: Tint = [0.9, 0.66, 0.3, 1.0];
/// The plaster of the vaults: ivory.
const VAULT: Tint = [0.93, 0.9, 0.82, 1.0];
/// The glass of a door in the shade of a portico.
const DARK: Tint = [0.16, 0.2, 0.22, 1.0];
/// The leaves of an old door.
const OAK: Tint = [0.42, 0.27, 0.15, 1.0];
/// Pieces each way a bay of vault is made of: as many as an arch has, so
/// that the vault starts where the arch ends, and the same number both
/// ways, so that the groins run along their diagonals.
const PIECES: usize = 16;
/// The capital of a pilaster at the back, under the springing: how far
/// below it ends, how high it is.
const BRACKET: (f32, f32) = (0.11, 0.45);
/// How far in the leaf of a door or the glass of a window is, by kind.
const SET_BACK: (f32, f32) = (0.3, 0.12);
/// The beams of a ceiling nobody saw, under an old hall: dark timber.
const TIMBER: Tint = [0.33, 0.24, 0.17, 1.0];

/// What lines the portico: plaster in a palace with its order of
/// pilasters, the brick of the walls in a loggia on bare piers.
fn lining<'a>(site: &Site, parts: &'a mut Parts) -> (&'a mut MeshBuffer, Tint) {
    match site.front.order() {
        Order::Pilasters => (&mut parts.stone, OCHRE),
        Order::Responds(_) => (&mut parts.wall, shade(site.brick, 0.8)),
    }
}

/// Builds the portico.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let (front, frame) = (site.front, &site.frame);
    let (thick, depth, floor) = (front.thick(), front.depth(), site.floor);
    // Where it is raised: beyond, an arm of the portico is on the street.
    let (start, end) = front.raised();
    let at = |x: f32, y: f32, z: f32| frame.at(x, y, z);
    let ceiling = floor + front.crown() + 0.15;
    let holes: Vec<Hole> = front
        .back()
        .iter()
        .map(|opening| Hole {
            x: (
                opening.axis - opening.width * 0.5,
                opening.axis + opening.width * 0.5,
            ),
            y: (floor + opening.sill, floor + opening.head),
            round: opening.kind == Opening::Portal,
        })
        .collect();
    let whole = ((start, end), (floor, ceiling));
    let (walls, colour) = lining(site, parts);
    pierced(walls, frame, (-1.0, depth), whole, &holes, colour);
    for opening in front.back() {
        match opening.kind {
            Opening::Portal => portal(site, opening, parts),
            Opening::Door | Opening::Window => framed(site, opening, parts),
        }
    }
    for (hand, end, inwards) in [(Hand::Left, start, frame.x), (Hand::Right, end, -frame.x)] {
        // Where the portico goes round, the wall there has its arches.
        if front.flank(hand).is_some() {
            continue;
        }
        let side = [
            at(end, floor, thick),
            at(end, floor, depth),
            at(end, ceiling, depth),
            at(end, ceiling, thick),
        ];
        let (walls, colour) = lining(site, parts);
        Frame::panel(walls, side, inwards, frame.z, colour);
    }
    match front.ceiling() {
        Ceiling::Flat => {
            let over = [
                at(start, ceiling, thick),
                at(end, ceiling, thick),
                at(end, ceiling, depth),
                at(start, ceiling, depth),
            ];
            let (cover, colour) = match front.order() {
                Order::Pilasters => (&mut parts.stone, shade(site.stone, 0.95)),
                Order::Responds(_) => (&mut parts.wood, TIMBER),
            };
            Frame::panel(cover, over, -Vec3::Y, frame.x, colour);
        }
        Ceiling::Vaults { tied } => {
            vaults(site, parts);
            pilasters(site, &mut parts.stone);
            if tied {
                ties(site, &mut parts.iron);
            }
        }
    }
}

/// A door or a window at the back: the sides of the opening, a stone
/// frame, dark glass a little way in.
fn framed(site: &Site, opening: &BackOpening, parts: &mut Parts) {
    let (frame, depth) = (&site.frame, site.front.depth());
    let half = opening.width * 0.5;
    let (x, y) = (
        (opening.axis - half, opening.axis + half),
        (site.floor + opening.sill, site.floor + opening.head),
    );
    let stone = shade(site.stone, 0.97);
    reveals(
        &mut parts.stone,
        frame,
        (x, y),
        (depth, depth + SET_BACK.1),
        stone,
    );
    frame.upright(
        &mut parts.glass,
        -1.0,
        depth + SET_BACK.1,
        &rect(x, y),
        DARK,
    );
    let face = Bed::upright(frame, depth);
    let around = [(x.1, y.0), (x.1, y.1), (x.0, y.1), (x.0, y.0)];
    // A door's frame stands on the floor; a window's goes all around.
    let (wide, all_around) = match opening.kind {
        Opening::Window => (0.15, true),
        Opening::Door | Opening::Portal => (0.3, false),
    };
    let band = [
        (0.0, 0.0),
        (0.0, 0.05),
        (wide - 0.03, 0.05),
        (wide, 0.02),
        (wide, 0.0),
    ];
    sweep(&mut parts.stone, &face, &around, &band, all_around, stone);
}

/// A portal: a doorway with a round head, its leaves of wood well inside
/// a surround of rusticated stone — courses beside it, wedges around the arch.
fn portal(site: &Site, opening: &BackOpening, parts: &mut Parts) {
    let (front, depth) = (site.front, site.front.depth());
    let (frame, floor) = (&site.frame, site.floor);
    let radius = opening.width * 0.5;
    let springing = floor + opening.head - radius;
    let arch = curve(opening.axis, radius, springing, radius);
    let grey = shade(site.stone, 0.78);
    // Through the wall, around the middle of the reveal.
    let middle = depth + SET_BACK.0 * 0.5;
    let through = Frame::new(front.from() - front.towards() * middle, front.along());
    intrados(
        &through,
        &mut parts.stone,
        &arch,
        floor,
        SET_BACK.0 * 0.5,
        grey,
    );
    let mut leaf = vec![(opening.axis - radius, floor)];
    leaf.extend(arch.iter().copied());
    leaf.push((opening.axis + radius, floor));
    // A fan from the middle of the threshold: the outline is convex.
    leaf.insert(0, (opening.axis, floor));
    frame.upright(&mut parts.wood, -1.0, depth + SET_BACK.0, &leaf, OAK);
    // The courses beside the opening, long and short in turn.
    let stone = &mut parts.stone;
    let (course, proud) = (0.36, 0.1);
    let (mut low, mut long) = (floor, true);
    while low + course <= springing + 0.01 {
        let reach = if long { 0.72 } else { 0.52 };
        for side in [-1.0, 1.0] {
            let edge = opening.axis + side * radius;
            let x = (edge.min(edge + side * reach), edge.max(edge + side * reach));
            let block = [x, (low + 0.03, low + course), (depth - proud, depth)];
            boxed(stone, frame, block, true, grey);
        }
        (low, long) = (low + course, !long);
    }
    // The wedges of the arch, the one at the top taller.
    let wedges = 9_usize;
    let face = depth - proud;
    for wedge in 0..wedges {
        let (from, to) = (
            PI - (wedge as f32 + 0.04) * PI / wedges as f32,
            PI - (wedge as f32 + 0.96) * PI / wedges as f32,
        );
        let long = if wedge == wedges / 2 { 1.05 } else { 0.8 };
        let point = |turn: f32, reach: f32| {
            let (sin, cos) = turn.sin_cos();
            (opening.axis + reach * cos, springing + reach * sin)
        };
        let outline = [
            point(from, radius),
            point(to, radius),
            point(to, radius + long),
            point(from, radius + long),
        ];
        frame.upright(stone, -1.0, face, &outline, grey);
        // Its sides, back to the wall: the two joints and its back.
        for (a, b) in [(0, 3), (2, 1), (3, 2)] {
            let (near, far) = (outline[a], outline[b]);
            let side = [
                frame.at(near.0, near.1, face),
                frame.at(far.0, far.1, face),
                frame.at(far.0, far.1, depth),
                frame.at(near.0, near.1, depth),
            ];
            let heart = frame.at(
                f32::midpoint(outline[0].0, outline[2].0),
                f32::midpoint(outline[0].1, outline[2].1),
                f32::midpoint(face, depth),
            );
            let out = (side[0] + side[2]) * 0.5 - heart;
            Frame::panel(stone, side, out, frame.x, shade(grey, 0.85));
        }
    }
}

/// A groin vault over every bay — two barrels that cross, both as high as
/// the arches — and between two bays the barrel that goes from each pier
/// to the wall at the back.
fn vaults(site: &Site, parts: &mut Parts) {
    let front = site.front;
    let (radius, thick, depth) = (front.radius(), front.thick(), front.depth());
    let across = (f32::midpoint(thick, depth), (depth - thick) * 0.5);
    let (start, end) = front.raised();
    let axes: Vec<f32> = front
        .axes()
        .filter(|axis| (start..end).contains(axis))
        .collect();
    for &axis in &axes {
        let bay = Span {
            middle: axis,
            half: radius,
        };
        groin(site, bay, across, parts);
    }
    // Over the piers, and over the two ends: from inside the wall of the
    // end, where that is open.
    let wall = |hand: Hand| {
        let open = front.flank(hand).is_some() && !front.comes_down(hand);
        if open { thick } else { 0.0 }
    };
    let mut edges = vec![start + wall(Hand::Left)];
    edges.extend(axes.iter().flat_map(|axis| [axis - radius, axis + radius]));
    edges.push(end - wall(Hand::Right));
    for pair in edges.chunks(2) {
        barrel(site, (pair[0], pair[1]), across, &mut parts.stone);
    }
}

/// A stretch along a wall by its middle and half its length.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    pub(super) middle: f32,
    pub(super) half: f32,
}

impl Span {
    /// The stretch between two points.
    pub(super) fn of((from, to): (f32, f32)) -> Self {
        Self {
            middle: f32::midpoint(from, to),
            half: (to - from) * 0.5,
        }
    }
}

/// The groin vault over one bay, `bay` along the wall and from the piers to
/// the wall at the back (`across`: its middle, half its depth).
pub(super) fn groin(site: &Site, bay: Span, (middle, half): (f32, f32), parts: &mut Parts) {
    let frame = &site.frame;
    let (springing, rise) = (site.floor + site.front.springing(), site.front.radius());
    let tile = Surface::Stone.tile_metres();
    // Equal turns of the two half circles: the groins fall on the diagonals.
    let turn = |piece: usize| (piece as f32 * PI / PIECES as f32).sin_cos();
    let point = |across: usize, inwards: usize| {
        let ((sin_x, cos_x), (sin_z, cos_z)) = (turn(across), turn(inwards));
        frame.at(
            bay.middle - bay.half * cos_x,
            springing + rise * sin_x.max(sin_z),
            middle - half * cos_z,
        )
    };
    let heart = frame.at(bay.middle, springing - 1.0, middle);
    for across in 0..PIECES {
        for inwards in 0..PIECES {
            let corners = [
                point(across, inwards),
                point(across + 1, inwards),
                point(across + 1, inwards + 1),
                point(across, inwards + 1),
            ];
            // Cut each piece along the groin that crosses it, if one does.
            let cut = if across + inwards + 1 == PIECES {
                [[0, 1, 3], [1, 2, 3]]
            } else {
                [[0, 1, 2], [0, 2, 3]]
            };
            for [a, b, c] in cut {
                let piece = [corners[a], corners[b], corners[c]];
                let centre = (piece[0] + piece[1] + piece[2]) / 3.0;
                let light = web(frame, centre - heart, (bay.half, half), rise);
                let colour = shade(VAULT, light);
                let plaster = &mut parts.stone;
                facing(plaster, piece, heart - centre, frame.x, tile, colour);
            }
        }
    }
}

/// The barrel between two bays, from `x.0` to `x.1` along the wall.
pub(super) fn barrel(
    site: &Site,
    x: (f32, f32),
    (middle, half): (f32, f32),
    plaster: &mut MeshBuffer,
) {
    let frame = &site.frame;
    let (springing, rise) = (site.floor + site.front.springing(), site.front.radius());
    for inwards in 0..PIECES {
        let at = |x: f32, piece: usize| {
            let (sin, cos) = (piece as f32 * PI / PIECES as f32).sin_cos();
            frame.at(x, springing + rise * sin, middle - half * cos)
        };
        let corners = [
            at(x.0, inwards),
            at(x.1, inwards),
            at(x.1, inwards + 1),
            at(x.0, inwards + 1),
        ];
        let low = frame.at(f32::midpoint(x.0, x.1), springing - 1.0, middle);
        let centre = (corners[0] + corners[2]) * 0.5;
        Frame::panel(plaster, corners, low - centre, frame.x, shade(VAULT, 0.74));
    }
}

/// How light a piece of vault is, by where it is from the heart of its
/// bay: under a portico nothing casts a shadow, and without this the four
/// webs of a vault would be one colour and its groins would not show. The
/// web towards the arch takes the light of the square, the one at the
/// back less, the two at the sides least; all darken towards the springing.
fn web(frame: &Frame, from_heart: Vec3, (radius, half): (f32, f32), rise: f32) -> f32 {
    let (across, inwards) = (from_heart.dot(frame.x).abs(), from_heart.dot(frame.z));
    // The groins run where the two are equal, each as a share of its span.
    let side = if across / radius > inwards.abs() / half {
        0.8
    } else if inwards < 0.0 {
        1.0
    } else {
        0.9
    };
    // The heart is one metre under the springing.
    let height = ((from_heart.y - 1.0) / rise).clamp(0.0, 1.0);
    side * (0.86 + 0.14 * height)
}

/// On the wall at the back, behind every pier: a white pilaster and the
/// stone capital the vault springs from. A pilaster makes room for the
/// openings beside it.
fn pilasters(site: &Site, stone: &mut MeshBuffer) {
    let (front, frame) = (site.front, &site.frame);
    let (depth, half) = (front.depth(), front.pier() * 0.5);
    let springing = site.floor + front.springing();
    let level = Bed::level(frame, 0.0);
    let under = springing - BRACKET.0 - BRACKET.1;
    let capital = scaled(&CAPITAL, 0.12, (under, BRACKET.1));
    // The pier where the wall turns into an arm of the portico is the arm's.
    let (start, end) = front.raised();
    let whole = |middle: &f32| middle - half >= start && middle + half <= end;
    for middle in site.piers().into_iter().filter(whole) {
        // As wide as its pier, unless an opening and its frame come nearer.
        let room = front
            .back()
            .iter()
            .filter(|opening| opening.sill < under - site.floor)
            .map(|opening| {
                // A portal has its rusticated surround beside it, a door its frame.
                let beside = if opening.kind == Opening::Portal {
                    0.75
                } else {
                    0.35
                };
                (opening.axis - middle).abs() - opening.width * 0.5 - beside
            })
            .fold(half, f32::min);
        let x = (middle - half, middle + half);
        wrapped(
            stone,
            &level,
            x,
            (depth, 0.06),
            &capital,
            shade(site.stone, 0.8),
        );
        if room > 0.2 {
            let panel = [
                (middle - room, middle + room),
                (site.floor, under),
                (depth - 0.06, depth),
            ];
            boxed(stone, frame, panel, false, site.stone);
        }
    }
}

/// The iron ties: one across every arch where it springs, and one from
/// every pier to the wall at the back.
fn ties(site: &Site, iron: &mut MeshBuffer) {
    let (front, frame) = (site.front, &site.frame);
    let (radius, thick, depth) = (front.radius(), front.thick(), front.depth());
    let level = site.floor + front.springing() + 0.1;
    let y = (level, level + 0.04);
    for axis in front.axes() {
        let across = [
            (axis - radius, axis + radius),
            y,
            (thick * 0.5 - 0.02, thick * 0.5 + 0.02),
        ];
        boxed(iron, frame, across, true, IRON);
    }
    for middle in site.piers() {
        let back = [(middle - 0.02, middle + 0.02), y, (thick, depth)];
        boxed(iron, frame, back, true, IRON);
    }
}
