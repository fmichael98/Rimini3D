//! The round columns of a portico, and the arches from one pier to the next.

use glam::{Vec2, Vec3};
use rimini_domain::colonnade::{Arm, Colonnade, PLINTH};
use rimini_domain::math::{sin_cos, to_world};
use rimini_domain::matter::Matter;

use super::{Painter, WallPlane};
use crate::mesh::{Surface, Tint, shade};
use crate::turned::{Shading, around, sweep};

/// How many faces a column has around its axis.
const FACES: u8 = 14;
/// In how many pieces an arch is.
const PIECES: usize = 12;
/// How high the plinth of a column is, as a part of the width the column is
/// written with (its side is [`PLINTH`]).
const PLINTH_HIGH: f32 = 0.24;
/// The profile of its base, its shaft and its capital, as parts of that
/// width: how far from the axis, how high over the plinth (from the foot) or
/// under the slab on top (from the head).
const BASE: [(f32, f32); 6] = [
    (0.0, 0.0),
    (0.64, 0.0),
    (0.66, 0.09),
    (0.6, 0.17),
    (0.53, 0.2),
    (0.5, 0.27),
];
const HEAD: [(f32, f32); 7] = [
    (0.43, 0.42),
    (0.48, 0.4),
    (0.48, 0.34),
    (0.43, 0.32),
    (0.44, 0.22),
    (0.58, 0.06),
    (0.6, 0.0),
];
/// The slab on the capital: half its side, and how high it is.
const SLAB: (f32, f32) = (0.64, 0.14);

/// A column up to `top`, `wide` metres across at the foot of its shaft,
/// square with `along`: its plinth comes out of the ground at `ground`, and
/// starts under it, at `foot`.
pub(super) fn column(
    painter: &mut Painter,
    at: Vec2,
    along: Vec2,
    (foot, ground, top): (f32, f32, f32),
    wide: f32,
    stone: Tint,
) {
    let tile = Surface::Marble.tile_metres();
    let mesh = painter.chunk.made_of(Surface::Marble, Matter::Stone);
    let (low, high) = (ground + PLINTH_HIGH * wide, top - SLAB.1 * wide);
    for (half, from, to) in [(PLINTH, foot, low), (SLAB.0, high, top)] {
        let size = Vec3::new(half * 2.0 * wide, to - from, half * 2.0 * wide);
        let along = Vec3::new(along.x, 0.0, -along.y);
        mesh.slab(to_world(at, from), along, size, tile, stone);
    }
    let profile: Vec<(f32, f32)> = BASE
        .iter()
        .map(|(out, up)| (out * wide, low + up * wide))
        .chain(
            HEAD.iter()
                .map(|(out, down)| (out * wide, high - down * wide)),
        )
        .collect();
    sweep(
        mesh,
        at,
        &around(Vec2::X, FACES, 0.0),
        &profile,
        Shading::Round,
        stone,
    );
}

/// What fills the wall over an arch, from both sides, and the arch itself
/// from below: `x` where it springs along the plane of the front face, `y`
/// where it springs and where its crown is; the wall is `deep` metres deep.
pub(super) fn arch(
    painter: &mut Painter,
    plane: &WallPlane,
    x: (f32, f32),
    y: (f32, f32),
    deep: f32,
    colour: Tint,
) {
    let (surface, tile) = (Surface::Plaster, Surface::Plaster.tile_metres());
    let (half, middle) = ((x.1 - x.0) * 0.5, f32::midpoint(x.0, x.1));
    let on = |piece: usize| {
        let turn = core::f32::consts::PI * (1.0 - piece as f32 / PIECES as f32);
        let (sin, cos) = sin_cos(turn);
        (middle + half * cos, y.0 + (y.1 - y.0) * sin)
    };
    let mut behind = plane.turned(x.0 + x.1);
    behind.origin = behind.at(0.0, 0.0, deep);
    let mesh = painter.chunk.surface(surface);
    for piece in 0..PIECES {
        let (a, b) = (on(piece), on(piece + 1));
        plane.sloped(mesh, tile, (a.0, b.0), (a.1, b.1), (y.1, y.1), colour);
        let back = |x_of: f32| x.0 + x.1 - x_of;
        behind.sloped(
            mesh,
            tile,
            (back(b.0), back(a.0)),
            (b.1, a.1),
            (y.1, y.1),
            colour,
        );
        let corners = [
            plane.at(a.0, a.1, -deep),
            plane.at(b.0, b.1, -deep),
            plane.at(b.0, b.1, 0.0),
            plane.at(a.0, a.1, 0.0),
        ];
        mesh.quad_mapped(
            corners,
            plane.along,
            plane.normal,
            tile,
            shade(colour, 0.86),
        );
    }
}

/// The arches of an arm, from each pier to the next.
pub(super) fn arches(painter: &mut Painter, portico: &Colonnade, arm: &Arm, colour: Tint) {
    let Some(springing) = portico.springing() else {
        return;
    };
    let (near, far) = portico.pier_line();
    let half = portico.pier_width() * 0.5;
    // The face of the beam, looking out: along it to the right of who
    // stands inside.
    let (along, flipped) = {
        let along = arm.along();
        let outward = Vec2::new(along.y, -along.x);
        if outward.dot(arm.inwards()) < 0.0 {
            (along, false)
        } else {
            (-along, true)
        }
    };
    let plane = WallPlane::new(arm.at(0.0, near), along, 0.0);
    for pair in arm.piers().windows(2) {
        let (a, b) = (pair[0] + half, pair[1] - half);
        let x = if flipped { (-b, -a) } else { (a, b) };
        let y = (springing, portico.height());
        arch(painter, &plane, x, y, far - near, colour);
    }
}
