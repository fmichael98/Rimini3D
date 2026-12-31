//! What is in the walls of a castle: windows, doors walled up, slabs of
//! pale stone, arches somebody closed, the holes of the scaffolding, the
//! corbels that carry nothing any more.

use core::f32::consts::PI;

use glam::Vec3;
use rimini_domain::castle::{Closure, Feature, Head, Side, Span, Work};
use rimini_domain::math::sin_cos;
use rimini_domain::rng::DetRng;

use super::{BRICK, DARK, Site, before, colours, laid, laid_quad, level, on};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};
use crate::monuments::facing;
use crate::patina::noise::noise;

/// Straight pieces the head of an opening is made of.
const PIECES: usize = 10;
/// The bars of a grate: how far apart, how thick, how far behind the wall.
const BARS: (f32, f32, f32) = (0.17, 0.022, 0.12);
/// The squares of a door that is shut or walled up.
const SQUARE: f32 = 0.24;
/// Iron, the wood of the doors, and pale stone.
const IRON: Tint = [0.05, 0.045, 0.045, 1.0];
const WOOD: Tint = [0.2, 0.1, 0.055, 1.0];
pub(super) const STONE: Tint = [0.86, 0.79, 0.69, 1.0];
/// What is left of old plaster.
const PLASTER: Tint = [0.74, 0.62, 0.52, 1.0];
/// The tiles: blue and white, under dust.
const TILES: [Tint; 2] = [[0.13, 0.155, 0.25, 1.0], [0.55, 0.53, 0.5, 1.0]];
/// A slab: how far out it is, how wide its frame, how far that is out of it.
const SLAB: (f32, f32, f32) = (0.05, 0.1, 0.05);

/// The outline of an opening from its left foot around, counter-clockwise
/// for who looks at the wall: across, and up.
pub(super) fn outline(x: Span, y: Span, springing: f32, head: Head) -> Vec<(f32, f32)> {
    let mut around = vec![(x.0, y.0), (x.1, y.0)];
    let (middle, half) = (f32::midpoint(x.0, x.1), (x.1 - x.0) * 0.5);
    let rise = y.1 - springing;
    match head {
        Head::Flat => around.extend([(x.1, y.1), (x.0, y.1)]),
        Head::Round => around.extend((0..=PIECES).map(|piece| {
            let (sin, cos) = sin_cos(piece as f32 * PI / PIECES as f32);
            (middle + half * cos, springing + rise * sin)
        })),
        Head::Pointed => {
            // Each half is an arc with its middle on the springing line.
            let radius = (half * half + rise * rise) / (2.0 * half).max(1e-3);
            let whole = rimini_domain::math::asin(rise / radius);
            let turn = if rise > radius { PI * 0.5 } else { whole };
            let arc = |piece: usize| {
                let (sin, cos) = sin_cos(turn * piece as f32 / (PIECES / 2) as f32);
                (radius * cos - (radius - half), radius * sin)
            };
            around.extend((0..=PIECES / 2).map(|piece| {
                let (out, up) = arc(piece);
                (middle + out, springing + up)
            }));
            around.extend((0..PIECES / 2).rev().map(|piece| {
                let (out, up) = arc(piece);
                (middle - out, springing + up)
            }));
        }
    }
    around
}

/// Where the head of an opening that is only as high as `y` springs.
fn springing(x: Span, y: Span, head: Head) -> f32 {
    let half = (x.1 - x.0) * 0.5;
    match head {
        Head::Flat => y.1,
        Head::Round | Head::Pointed => y.1 - half.min((y.1 - y.0) * 0.35),
    }
}

/// The hole a feature makes in its wall, if it makes one.
pub(super) fn hole(feature: &Feature) -> Option<Vec<(f32, f32)>> {
    let Feature::Opening { x, y, head, .. } = feature else {
        return None;
    };
    Some(outline(*x, *y, springing(*x, *y, *head), *head))
}

/// Builds one of the things in a side.
pub(super) fn feature(site: &Site, work: &Work, side: &Side, what: &Feature, chunk: &mut Chunk) {
    let (wall, scarp) = colours(work);
    match what {
        Feature::Opening {
            x,
            y,
            head,
            closure,
        } => {
            let around = outline(*x, *y, springing(*x, *y, *head), *head);
            let colour = if y.0 >= side.belt { wall } else { scarp };
            opening(site, side, (&around, *x, *y), *closure, colour, chunk);
        }
        Feature::Slab { x, y, carved } => slab(side, (*x, *y), *carved, chunk),
        Feature::Walled {
            middle,
            springing,
            half,
            ring,
        } => walled(side, (*middle, *springing), (*half, *ring), wall, chunk),
        Feature::Putlogs { y, side: wide, at } => {
            let half = wide * 0.5;
            let mesh = chunk.surface(BRICK);
            for middle in at {
                let corners = [
                    (middle - half, y - half),
                    (middle + half, y - half),
                    (middle + half, y + half),
                    (middle - half, y + half),
                ];
                plate(
                    mesh,
                    BRICK,
                    corners.map(|at| on(side, at, 0.007)),
                    level(side.out),
                    DARK,
                );
            }
        }
        Feature::Stumps { x, y, pitch, out } => {
            stumps(site, side, (*x, *y), *pitch, *out, wall, chunk);
        }
        Feature::Patch { x, y } => patch(site, side, *x, *y, chunk),
        // Leaves are laid when the masonry stands: `super::weeds`.
        Feature::Weeds { .. } => {}
        Feature::Tiles { x, y } => {
            let mesh = chunk.surface(Surface::Marble);
            let (wide, step) = (0.17, 0.21);
            let count = ((x.1 - x.0) / step).floor() as usize;
            for tile in 0..count {
                let (left, half) = (x.0 + tile as f32 * step, wide * 0.5);
                let corners = [
                    (left, y - half),
                    (left + wide, y - half),
                    (left + wide, y + half),
                    (left, y + half),
                ];
                let corners = corners.map(|at| on(side, at, 0.012));
                plate(
                    mesh,
                    Surface::Marble,
                    corners,
                    level(side.out),
                    TILES[tile % 2],
                );
            }
        }
    }
}

/// A flat face with four corners in a surface of its own.
pub(super) fn plate(
    mesh: &mut MeshBuffer,
    surface: Surface,
    [a, b, c, d]: [Vec3; 4],
    toward: Vec3,
    colour: Tint,
) {
    let along = (b - a).normalize_or(Vec3::X);
    let tile = surface.tile_metres();
    facing(mesh, [a, b, c], toward, along, tile, colour);
    facing(mesh, [a, c, d], toward, along, tile, colour);
}

/// An opening: the sides of the hole through the bricks, and what closes it.
fn opening(
    site: &Site,
    side: &Side,
    (around, x, y): (&[(f32, f32)], Span, Span),
    closure: Closure,
    colour: Tint,
    chunk: &mut Chunk,
) {
    let back = side.back(y, closure);
    let middle = before(
        side,
        (f32::midpoint(x.0, x.1), f32::midpoint(y.0, y.1)),
        back,
    );
    let mesh = chunk.surface(BRICK);
    for (index, &here) in around.iter().enumerate() {
        let next = around[(index + 1) % around.len()];
        // Cut where the scarp begins, or its edge would leave the wall.
        let mut stops = vec![here];
        if (here.1 - side.belt) * (next.1 - side.belt) < -1e-4 {
            let share = (side.belt - here.1) / (next.1 - here.1);
            stops.push((here.0 + (next.0 - here.0) * share, side.belt));
        }
        stops.push(next);
        for pair in stops.windows(2) {
            let corners = [
                on(side, pair[0], 0.0),
                on(side, pair[1], 0.0),
                before(side, pair[1], back),
                before(side, pair[0], back),
            ];
            let inwards = middle - (corners[2] + corners[3]) * 0.5;
            let inwards = inwards - level(side.out) * inwards.dot(level(side.out));
            laid_quad(mesh, site.seed, corners, inwards, shade(colour, 0.8));
        }
    }
    let behind: Vec<Vec3> = around.iter().map(|at| before(side, *at, back)).collect();
    let (surface, tone) = match closure {
        Closure::Dark | Closure::Grate => (Surface::Metal, DARK),
        Closure::Glass => (Surface::Glass, [0.35, 0.42, 0.5, 1.0]),
        Closure::Door | Closure::Lattice => (Surface::Wood, WOOD),
    };
    let mesh = chunk.surface(surface);
    for pair in behind.windows(2).skip(1) {
        let corners = [behind[0], pair[0], pair[1]];
        facing(
            mesh,
            corners,
            level(side.out),
            level(side.along),
            surface.tile_metres(),
            tone,
        );
    }
    match closure {
        Closure::Grate => grate(side, x, y, side.out_at(y.1) - BARS.2, chunk),
        Closure::Lattice | Closure::Door => squares(side, x, y, back, chunk),
        Closure::Dark | Closure::Glass => {}
    }
}

/// The bars of a grate, upright and level.
fn grate(side: &Side, x: Span, y: Span, out: f32, chunk: &mut Chunk) {
    let mesh = chunk.surface(Surface::Metal);
    let toward = level(side.out);
    let mut bar = |a: (f32, f32), b: (f32, f32)| {
        let corners = [a, (b.0, a.1), b, (a.0, b.1)].map(|at| before(side, at, out));
        plate(mesh, Surface::Metal, corners, toward, IRON);
    };
    let half = BARS.1 * 0.5;
    let upright = ((x.1 - x.0) / BARS.0).round().max(2.0) as usize;
    for step in 1..upright {
        let at = x.0 + (x.1 - x.0) * step as f32 / upright as f32;
        bar((at - half, y.0), (at + half, y.1 - 0.05));
    }
    let across = ((y.1 - y.0) / (BARS.0 * 1.4)).round().max(2.0) as usize;
    for step in 1..across {
        let at = y.0 + (y.1 - y.0) * step as f32 / across as f32;
        bar((x.0, at - half), (x.1, at + half));
    }
}

/// A door woven in squares, one out and the next in, each across the other.
fn squares(side: &Side, x: Span, y: Span, back: f32, chunk: &mut Chunk) {
    let mesh = chunk.surface(Surface::Wood);
    let columns = ((x.1 - x.0) / SQUARE).round().max(2.0) as usize;
    let rows = ((y.1 - y.0) / SQUARE).round().max(2.0) as usize;
    let (wide, high) = ((x.1 - x.0) / columns as f32, (y.1 - y.0) / rows as f32);
    for column in 0..columns {
        // The head of the door is cut round, or it is flat: either way the
        // last row stays under it.
        for row in 0..rows.saturating_sub(1) {
            if (column + row) % 2 == 1 {
                continue;
            }
            let (left, low) = (x.0 + column as f32 * wide, y.0 + row as f32 * high);
            let base = before(side, (left + wide * 0.5, low), back + 0.015);
            let size = Vec3::new(wide * 0.94, high * 0.94, 0.05);
            let tone = shade(WOOD, if row % 2 == 0 { 1.7 } else { 1.35 });
            mesh.block(base, level(side.along), size, 1.2, tone);
        }
    }
}

/// A slab of pale stone in its frame. What is carved is only hinted: a
/// shield under a crest on an upright one, folds hanging on a level one.
fn slab(side: &Side, (x, y): (Span, Span), carved: bool, chunk: &mut Chunk) {
    let (out, frame, rim) = SLAB;
    let mesh = chunk.surface(Surface::Marble);
    let tile = Surface::Marble.tile_metres();
    let along = level(side.along);
    let toward = level(side.out);
    let mut boxed = |x: Span, y: Span, out: Span, tone: Tint| {
        let base = before(
            side,
            (f32::midpoint(x.0, x.1), y.0),
            f32::midpoint(out.0, out.1),
        );
        let size = Vec3::new(x.1 - x.0, y.1 - y.0, out.1 - out.0);
        mesh.slab(base + toward * side.out_at(y.0), along, size, tile, tone);
    };
    boxed(x, y, (-0.05, out), shade(STONE, 0.93));
    let far = (-0.05, out + rim);
    boxed((x.0, x.1), (y.1 - frame, y.1), far, STONE);
    boxed((x.0, x.1), (y.0, y.0 + frame), far, STONE);
    boxed((x.0, x.0 + frame), (y.0 + frame, y.1 - frame), far, STONE);
    boxed((x.1 - frame, x.1), (y.0 + frame, y.1 - frame), far, STONE);
    if !carved {
        return;
    }
    let (wide, high) = (x.1 - x.0 - frame * 2.0, y.1 - y.0 - frame * 2.0);
    if wide > high {
        let folds = (wide / 0.13).floor().max(1.0) as usize;
        for fold in 0..folds {
            let left = x.0 + frame + wide * (fold as f32 + 0.3) / folds as f32;
            let foot = y.0 + frame + high * 0.12;
            boxed(
                (left, left + wide / folds as f32 * 0.45),
                (foot, y.1 - frame - high * 0.12),
                (0.0, out + 0.03),
                shade(STONE, 0.97),
            );
        }
        return;
    }
    let middle = f32::midpoint(x.0, x.1);
    let lump = |mesh: &mut MeshBuffer, at: (f32, f32), radii: (f32, f32)| {
        let centre = before(side, at, out + side.out_at(at.1));
        // Flat against the slab: thin out of the wall.
        let size = along.abs() * radii.0 + toward.abs() * 0.035 + Vec3::Y * radii.1;
        mesh.blob(centre, size, tile, shade(STONE, 0.99), 0.9);
    };
    lump(
        mesh,
        (middle, y.0 + frame + high * 0.36),
        (wide * 0.36, high * 0.3),
    );
    lump(
        mesh,
        (middle, y.0 + frame + high * 0.7),
        (wide * 0.26, high * 0.2),
    );
}

/// The ring of an arch that was walled up: bricks on end around it.
fn walled(
    side: &Side,
    (middle, springing): (f32, f32),
    (half, ring): (f32, f32),
    colour: Tint,
    chunk: &mut Chunk,
) {
    let mesh = chunk.surface(BRICK);
    let tile = BRICK.tile_metres();
    let toward = level(side.out);
    let bricks = (PI * half / 0.3).ceil().max(6.0) as usize;
    let at = |step: usize, radius: f32| {
        let (sin, cos) = sin_cos(PI * step as f32 / bricks as f32);
        (middle + radius * cos, springing + radius * sin)
    };
    for step in 0..bricks {
        let corners = [
            at(step, half),
            at(step, half + ring),
            at(step + 1, half + ring),
            at(step + 1, half),
        ]
        .map(|at| on(side, at, 0.02));
        // Its bricks stand on end: they run out from the middle.
        let along = (corners[1] - corners[0]).normalize_or(Vec3::Y);
        let tone = shade(colour, if step % 2 == 0 { 0.94 } else { 0.8 });
        facing(
            mesh,
            [corners[0], corners[1], corners[2]],
            toward,
            along,
            tile,
            tone,
        );
        facing(
            mesh,
            [corners[0], corners[2], corners[3]],
            toward,
            along,
            tile,
            tone,
        );
    }
}

/// A corbel: a rib that leaves the wall at its foot, is all the way out at
/// `y.1` and goes on upright to `top`. `lean` moves its two ends outwards
/// as it comes out: at a corner it goes both ways.
pub(super) struct Corbel {
    pub(super) x: Span,
    pub(super) y: Span,
    pub(super) top: f32,
    pub(super) out: f32,
    pub(super) lean: Span,
}

/// Builds a corbel.
pub(super) fn corbel(seed: u64, side: &Side, made: &Corbel, colour: Tint, mesh: &mut MeshBuffer) {
    let (low, high) = made.y;
    let left = |share: f32| made.x.0 - made.lean.0 * share;
    let right = |share: f32| made.x.1 + made.lean.1 * share;
    let toward = level(side.out);
    let slope = [
        before(side, (left(0.0), low), 0.0),
        before(side, (right(0.0), low), 0.0),
        before(side, (right(1.0), high), made.out),
        before(side, (left(1.0), high), made.out),
    ];
    laid_quad(mesh, seed, slope, toward, colour);
    if made.top > high + 0.01 {
        let front = [
            before(side, (left(1.0), high), made.out),
            before(side, (right(1.0), high), made.out),
            before(side, (right(1.0), made.top), made.out),
            before(side, (left(1.0), made.top), made.out),
        ];
        laid_quad(mesh, seed, front, toward, colour);
    }
    let sides = [
        (left(0.0), left(1.0), made.lean.0, -1.0),
        (right(0.0), right(1.0), made.lean.1, 1.0),
    ];
    for (foot, head, lean, hand) in sides {
        // At a corner the corbel of the next wall is there.
        if lean > 0.0 {
            continue;
        }
        let way = level(side.along) * hand;
        let shadow = shade(colour, 0.75);
        let out = before(side, (head, high), made.out);
        let (a, d) = (
            before(side, (foot, low), 0.0),
            before(side, (head, high), 0.0),
        );
        laid(mesh, seed, [a, out, d], way, shadow);
        if made.top > high + 0.01 {
            let up = before(side, (head, made.top), made.out);
            let corners = [d, out, up, before(side, (head, made.top), 0.0)];
            laid_quad(mesh, seed, corners, way, shadow);
        }
    }
}

/// Corbels that lost what they carried: each as long and as high as the
/// weather left it.
fn stumps(
    site: &Site,
    side: &Side,
    (x, y): (Span, Span),
    (pitch, wide): Span,
    out: f32,
    colour: Tint,
    chunk: &mut Chunk,
) {
    let count = ((x.1 - x.0) / pitch.max(0.1)).floor().max(1.0) as usize;
    let mut rng = DetRng::new(site.seed ^ u64::from(side.from.x.to_bits()) ^ 0xC0);
    let mesh = chunk.surface(BRICK);
    for step in 0..count {
        let middle = x.0 + (step as f32 + 0.5) * (x.1 - x.0) / count as f32;
        let half = wide * rng.range(0.4, 0.52);
        let top = y.1 - (y.1 - y.0) * rng.range(0.0, 0.1);
        let made = Corbel {
            x: (middle - half, middle + half),
            y: (y.0, y.0 + (top - y.0) * 0.8),
            top,
            out: out * rng.range(0.65, 1.0),
            lean: (0.0, 0.0),
        };
        corbel(
            site.seed,
            side,
            &made,
            shade(colour, rng.range(0.8, 1.1)),
            mesh,
        );
        // Its worn top.
        let corners = [
            before(side, (made.x.0, top), 0.0),
            before(side, (made.x.1, top), 0.0),
            before(side, (made.x.1, top), made.out),
            before(side, (made.x.0, top), made.out),
        ];
        laid_quad(mesh, site.seed, corners, Vec3::Y, shade(colour, 0.7));
    }
}

/// Plaster that is still there: flakes over the bricks, with ragged edges.
fn patch(site: &Site, side: &Side, x: Span, y: Span, chunk: &mut Chunk) {
    const FLAKE: f32 = 0.14;
    let mesh = chunk.surface(Surface::Plaster);
    let toward = level(side.out);
    let columns = ((x.1 - x.0) / FLAKE).ceil().max(1.0) as usize;
    let rows = ((y.1 - y.0) / FLAKE).ceil().max(1.0) as usize;
    let (middle, half) = (
        (f32::midpoint(x.0, x.1), f32::midpoint(y.0, y.1)),
        ((x.1 - x.0) * 0.5, (y.1 - y.0) * 0.5),
    );
    for column in 0..columns {
        for row in 0..rows {
            let (left, low) = (x.0 + column as f32 * FLAKE, y.0 + row as f32 * FLAKE);
            let at = on(side, (left, low), 0.0);
            let far = ((left - middle.0) / half.0).powi(2) + ((low - middle.1) / half.1).powi(2);
            if noise(site.seed ^ 0x9A, at, 0.45) < 0.25 + 0.4 * far {
                continue;
            }
            let corners = [
                (left, low),
                (left + FLAKE, low),
                (left + FLAKE, low + FLAKE),
                (left, low + FLAKE),
            ];
            let corners = corners.map(|at| on(side, at, 0.012));
            plate(mesh, Surface::Plaster, corners, toward, PLASTER);
        }
    }
}

/// The walls of a gallery of glass: brick piers and panes between them, on
/// every side.
pub(super) fn glazed(work: &Work, brick: Tint, (pitch, wide): Span, chunk: &mut Chunk) {
    let foot = work.measures().foot;
    for side in work.sides() {
        let top = side.tops.0.min(side.tops.1);
        let bays = (side.length / pitch.max(0.3)).round().max(1.0) as usize;
        let along = level(side.along);
        for bay in 0..=bays {
            let x = side.length * bay as f32 / bays as f32;
            let base = before(&side, (x, foot), -wide * 0.35);
            let size = Vec3::new(wide, top - foot, wide);
            chunk
                .surface(BRICK)
                .block(base, along, size, BRICK.tile_metres(), brick);
        }
        let pane = |y: Span, out: f32| {
            [
                (0.0, y.0),
                (side.length, y.0),
                (side.length, y.1),
                (0.0, y.1),
            ]
            .map(|at| before(&side, at, out))
        };
        let toward = level(side.out);
        let glass = chunk.surface(Surface::Glass);
        let corners = pane((foot, top), -wide * 0.35);
        plate(
            glass,
            Surface::Glass,
            corners,
            toward,
            [0.3, 0.36, 0.42, 1.0],
        );
        // The frame of the panes, at their foot and under the roof.
        let iron = chunk.surface(Surface::Metal);
        for y in [(foot, foot + 0.09), (top - 0.12, top)] {
            plate(iron, Surface::Metal, pane(y, -wide * 0.33), toward, IRON);
        }
    }
}
