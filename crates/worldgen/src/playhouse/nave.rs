//! The nave: the walls that rise out of the low roofs, its own two slopes
//! of tiles, and over the front its gable, with half-round windows, a
//! clock and three figures of stone.

use glam::Vec3;
use rimini_domain::playhouse::Nave;

use super::figures;
use super::flank::half_round;
use super::front::glazed;
use super::{Hole, Parts, Site, archivolt, brick_tile, corbels, lining, pierced, raised, sheet};
use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{Surface, Tint, shade};
use crate::monuments::{Frame, curve};
use crate::roof::tiled;

/// How far the roof reaches beyond the walls: at the eaves, at the gables.
const REACH: (f32, f32) = (0.5, 0.35);
/// How thick the roof is at its edges.
const THICK: f32 = 0.16;
/// The pale face of the clock, and what is drawn on it.
const DIAL: Tint = [0.62, 0.76, 0.74, 1.0];
const INK: Tint = [0.05, 0.05, 0.055, 1.0];
/// Where the hands of a clock nobody can read stand, in turns from twelve,
/// and how long they are against the dial: ten past ten.
const HANDS: [(f32, f32, f32); 2] = [
    (10.0 / 12.0 + 1.0 / 72.0, 0.5, 0.035),
    (1.0 / 6.0, 0.78, 0.025),
];

/// Builds the nave, stretch by stretch.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let naves = &site.measures.naves;
    for (index, nave) in naves.iter().enumerate() {
        let body = site
            .measures
            .bodies
            .iter()
            .position(|body| nave.along.0 < body.to - 1e-3)
            .unwrap_or(0);
        let brick = site.upper_brick(body);
        sides(site, nave, brick, parts);
        let fronts = raised(
            site.house.at(0.0, nave.along.0),
            site.house.along(),
            site.measures.floor,
        );
        let back = raised(
            site.house.at(0.0, nave.along.1),
            -site.house.along(),
            site.measures.floor,
        );
        let lights = if index == 0 {
            lunettes(site)
        } else {
            Vec::new()
        };
        gable(site, nave, &fronts, &lights, brick, parts);
        let behind = if index + 1 == naves.len() {
            super::rear::in_the_gable(site)
        } else {
            Vec::new()
        };
        gable(site, nave, &back, &behind, brick, parts);
        slopes(site, nave, parts);
        if index == 0 {
            crown(site, nave, &fronts, parts);
        }
    }
}

/// The half-round windows of the gable over the front.
fn lunettes(site: &Site) -> Vec<Hole> {
    let gable = &site.measures.gable;
    let first = -gable.pitch * (f32::from(gable.lunettes) - 1.0) * 0.5;
    (0..gable.lunettes)
        .map(|light| {
            let axis = first + gable.pitch * f32::from(light);
            half_round(axis, gable.radius, gable.crown - gable.radius)
        })
        .collect()
}

/// The walls along the nave, their corbels under the eaves.
fn sides(site: &Site, nave: &Nave, brick: Tint, parts: &mut Parts) {
    let half = nave.width * 0.5;
    let (near, far) = nave.along;
    let foot = site.measures.facade.upper.top;
    let (up, down) = (nave.eaves, nave.eaves - foot);
    for (side, ends) in [
        (1.0, [(half, near), (half, far)]),
        (-1.0, [(-half, far), (-half, near)]),
    ] {
        let corners = ends.map(|(x, z)| site.frame.at(x, foot, z));
        let wall = [
            corners[0],
            corners[1],
            corners[1] + Vec3::Y * down,
            corners[0] + Vec3::Y * down,
        ];
        let look = (site.frame.x * side, site.frame.z);
        sheet(&mut parts.brick, &wall, look, brick_tile(), brick);
        let pale = shade(site.stone, 0.8);
        corbels(&mut parts.stone, &site.frame, ends, up - THICK - 0.04, pale);
    }
}

/// How high the roof of the nave is at a distance from its ridge.
fn roof_at(nave: &Nave, x: f32) -> f32 {
    nave.ridge - (nave.ridge - nave.eaves) * x.abs() / (nave.width * 0.5)
}

/// An end of the nave: the wall up to the eaves, open at its lights, and
/// the triangle under the slopes, with a cornice along all three sides.
fn gable(site: &Site, nave: &Nave, frame: &Frame, lights: &[Hole], brick: Tint, parts: &mut Parts) {
    let half = nave.width * 0.5;
    let foot = site.measures.facade.upper.top;
    let whole = ((-half, half), (foot, nave.eaves));
    pierced(&mut parts.brick, frame, (-1.0, 0.0), whole, lights, brick);
    for light in lights {
        lining(
            &mut parts.brick,
            frame,
            light,
            (0.0, 0.3),
            shade(brick, 0.85),
        );
        archivolt(
            &mut parts.brick,
            frame,
            light,
            (0.42, 0.04),
            0.0,
            shade(brick, 1.06),
        );
        glazed(parts, frame, light, 0.3, (1, 1));
    }
    let top = nave.ridge - THICK * 0.5;
    let triangle = [(-half, nave.eaves), (half, nave.eaves), (0.0, top)];
    let triangle = triangle.map(|(x, y)| frame.at(x, y, 0.0));
    let look = (-frame.z, frame.x);
    sheet(&mut parts.brick, &triangle, look, brick_tile(), brick);
    // Along the slopes what is out of the path is below it; the level one
    // hangs under the eaves.
    let dark = shade(brick, 0.86);
    let moulding = [
        (0.0, 0.0),
        (0.0, 0.3),
        (0.12, 0.3),
        (0.18, 0.18),
        (0.3, 0.12),
        (0.34, 0.0),
    ];
    let bed = Bed::upright(frame, 0.0);
    let (edge, under) = (half + REACH.0 * 0.6, THICK + 0.01);
    let slope = [
        (-edge, roof_at(nave, edge) - under),
        (0.0, nave.ridge - under),
        (edge, roof_at(nave, edge) - under),
    ];
    sweep(&mut parts.brick, &bed, &slope, &moulding, false, dark);
    let level = [(-half, nave.eaves - 0.02), (half, nave.eaves - 0.02)];
    sweep(&mut parts.brick, &bed, &level, &moulding, false, dark);
}

/// The two slopes of the nave, tiled above, boarded underneath.
fn slopes(site: &Site, nave: &Nave, parts: &mut Parts) {
    let edge = nave.width * 0.5 + REACH.0;
    let (near, far) = (nave.along.0 - REACH.1, nave.along.1 + REACH.1);
    let at = |x: f32, z: f32, down: f32| site.frame.at(x, roof_at(nave, x) - down, z);
    let boards = [0.2, 0.17, 0.14, 1.0];
    let tile = Surface::Wood.tile_metres();
    for side in [-1.0, 1.0] {
        let out = side * edge;
        let corners = |down: f32| {
            [
                at(out, near, down),
                at(out, far, down),
                at(0.0, far, down),
                at(0.0, near, down),
            ]
        };
        let [a, b, c, d] = corners(0.0);
        tiled(&mut parts.tiles, [a, b, c], site.tiles);
        tiled(&mut parts.tiles, [a, c, d], site.tiles);
        let below = corners(THICK);
        let look = (-Vec3::Y, site.frame.z);
        sheet(&mut parts.wood, &below, look, tile, boards);
        // The gutter along the eaves, the edge of the roof at the two ends.
        let gutter = [a, b, below[1], below[0]];
        let look = (site.frame.x * side, site.frame.z);
        sheet(&mut parts.iron, &gutter, look, tile, super::IRON);
        for (edge, toward) in [
            ([d, a, below[0], below[3]], -site.frame.z),
            ([c, b, below[1], below[2]], site.frame.z),
        ] {
            sheet(&mut parts.wood, &edge, (toward, site.frame.x), tile, boards);
        }
    }
}

/// What crowns the gable over the front: the clock in its middle, a lyre
/// at the top, a winged beast at each end.
fn crown(site: &Site, nave: &Nave, frame: &Frame, parts: &mut Parts) {
    let gable = &site.measures.gable;
    clock(site, frame, gable.clock, parts);
    if gable.figures < 0.3 {
        return;
    }
    figures::lyre(site, frame, (0.0, nave.ridge), gable.figures, parts);
    let end = nave.width * 0.5 - 0.5;
    for side in [-1.0, 1.0] {
        let place = (side * end, roof_at(nave, end));
        figures::beast(site, frame, place, (gable.figures * 0.68, side), parts);
    }
}

/// The clock: a rim of stone, a pale dial with a mark for every hour and no
/// numbers, two hands.
fn clock(site: &Site, frame: &Frame, (wide, middle): (f32, f32), parts: &mut Parts) {
    let radius = wide * 0.5;
    let circle = |reach: f32, z: f32| -> Vec<Vec3> {
        let upper = curve(0.0, reach, middle, reach);
        let lower = curve(0.0, reach, middle, -reach);
        let lower = lower.into_iter().rev().skip(1);
        upper
            .into_iter()
            .chain(lower)
            .map(|(x, y)| frame.at(x, y, z))
            .collect()
    };
    let look = (-frame.z, frame.x);
    let (rim, dial) = (circle(radius * 1.14, -0.08), circle(radius, -0.1));
    let behind = circle(radius * 1.14, 0.0);
    sheet(&mut parts.stone, &rim, look, 1.0, shade(site.stone, 0.9));
    for step in 1..rim.len() {
        let edge = [rim[step - 1], rim[step], behind[step], behind[step - 1]];
        let out = rim[step] - frame.at(0.0, middle, -0.08);
        sheet(
            &mut parts.stone,
            &edge,
            (out, frame.z),
            1.0,
            shade(site.stone, 0.75),
        );
    }
    sheet(&mut parts.plaster, &dial, look, 1.0, DIAL);
    let mut mark = |turn: f32, (from, to): (f32, f32), wide: f32| {
        let (sin, cos) = (turn * core::f32::consts::TAU).sin_cos();
        let point = |reach: f32, side: f32| {
            let (up, across) = (reach * radius, side * wide * radius);
            frame.at(
                up * sin + across * cos,
                middle + up * cos - across * sin,
                -0.115,
            )
        };
        let corners = [
            point(from, -1.0),
            point(from, 1.0),
            point(to, 1.0),
            point(to, -1.0),
        ];
        sheet(&mut parts.iron, &corners, look, 1.0, INK);
    };
    for hour in 0..12_u8 {
        let from = if hour % 3 == 0 { 0.74 } else { 0.8 };
        mark(f32::from(hour) / 12.0, (from, 0.93), 0.025);
    }
    for (turn, long, wide) in HANDS {
        mark(turn, (-0.1, long), wide);
    }
}
