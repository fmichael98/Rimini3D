//! The street lamp of the piazzas outside the walls: a fluted column of cast
//! iron on an octagonal foot, and on top a lantern like that of a carriage,
//! four panes that lean out under a little roof.

use glam::{Vec2, Vec3};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;

use crate::mesh::{Chunk, Surface, Tint, shade};
use crate::turned::{Level, Shading, around, bar, face, sweep};

/// How high it was measured, in metres: any other is the same, larger or
/// smaller.
const MEASURED: f32 = 4.13;
/// Cast iron painted grey, where the sun has been on it for years.
const GREY_IRON: Tint = [0.13, 0.135, 0.14, 1.0];
/// The panes: frosted, and dusty.
const PANES: Tint = [0.74, 0.75, 0.72, 1.0];
/// The foot, with eight sides.
const FOOT: [Level; 3] = [(0.16, 0.0), (0.16, 0.17), (0.145, 0.2)];
/// The column over it, turned: rings, a bulb with leaves, a collar half way,
/// a small capital.
const COLUMN: [Level; 26] = [
    (0.165, 0.2),
    (0.165, 0.24),
    (0.135, 0.28),
    (0.125, 0.56),
    (0.155, 0.6),
    (0.155, 0.64),
    (0.095, 0.69),
    (0.085, 0.74),
    (0.108, 0.8),
    (0.102, 0.88),
    (0.07, 1.02),
    (0.088, 1.05),
    (0.088, 1.09),
    (0.066, 1.11),
    (0.058, 2.0),
    (0.074, 2.03),
    (0.074, 2.06),
    (0.05, 2.09),
    (0.044, 3.06),
    (0.068, 3.09),
    (0.068, 3.12),
    (0.045, 3.15),
    (0.06, 3.24),
    (0.042, 3.3),
    (0.074, 3.36),
    (0.0, 3.4),
];
/// Half the side of the lantern at its foot and under its roof, and where
/// the two are.
const LANTERN: (Level, Level) = ((0.15, 3.47), (0.235, 3.87));
/// The roof over it: half its side, how high.
const ROOF: [Level; 4] = [(0.262, 3.87), (0.262, 3.9), (0.12, 3.99), (0.0, 4.0)];
/// The vent and the knob on top.
const KNOB: [Level; 6] = [
    (0.085, 3.97),
    (0.085, 4.03),
    (0.1, 4.05),
    (0.05, 4.09),
    (0.018, 4.11),
    (0.0, 4.13),
];
/// How thick the irons of the lantern are.
const IRONS: f32 = 0.011;

/// Builds one on level ground.
pub(crate) fn carriage_lamp(at: Vec2, high: f32, chunk: &mut Chunk) {
    let share = high / MEASURED;
    let sized = |levels: &[Level]| -> Vec<Level> {
        levels
            .iter()
            .map(|&(out, up)| (out * share, up * share))
            .collect()
    };
    let mesh = chunk.surface(Surface::Metal);
    let eight = around(Vec2::X, 8, core::f32::consts::PI / 8.0);
    sweep(mesh, at, &eight, &sized(&FOOT), Shading::Flat, GREY_IRON);
    let round = around(Vec2::X, 10, 0.0);
    sweep(mesh, at, &round, &sized(&COLUMN), Shading::Round, GREY_IRON);
    sweep(mesh, at, &round, &sized(&KNOB), Shading::Round, GREY_IRON);

    // The corners of a square plan are farther out than its sides.
    let corners = around(Vec2::X, 4, core::f32::consts::FRAC_PI_4);
    let point = |corner: usize, (half, up): Level| {
        let out = corners[corner % 4] * half * core::f32::consts::SQRT_2 * share;
        to_world(at + out, up * share)
    };
    let (low, high) = LANTERN;
    for corner in 0..4 {
        let (foot, top) = (point(corner, low), point(corner, high));
        let iron = (IRONS * share, IRONS * share);
        bar(mesh, foot, top, iron, 4, GREY_IRON);
        bar(mesh, foot, point(corner + 1, low), iron, 4, GREY_IRON);
        // What it stands on: a curl of iron from the capital to its corner.
        let from = to_world(at, 3.36 * share) + (foot - to_world(at, low.1 * share)) * 0.3;
        bar(mesh, from, foot, iron, 4, GREY_IRON);
    }
    let square: Vec<Vec2> = corners
        .iter()
        .map(|corner| *corner * core::f32::consts::SQRT_2)
        .collect();
    sweep(mesh, at, &square, &sized(&ROOF), Shading::Flat, GREY_IRON);
    let glass = chunk.made_of(Surface::Plaster, Matter::Glass);
    let middle = to_world(at, f32::midpoint(low.1, high.1) * share);
    for corner in 0..4 {
        let pane = [
            point(corner, low),
            point(corner + 1, low),
            point(corner + 1, high),
            point(corner, high),
        ];
        let out = (pane[0] + pane[2]) * 0.5 - middle;
        face(glass, &pane, out, PANES);
    }
    let under = [0, 1, 2, 3].map(|corner| point(corner, low));
    face(glass, &under, -Vec3::Y, shade(PANES, 0.7));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_as_high_as_it_was_measured_and_its_lantern_opens_upwards() {
        for high in [4.1_f32, 4.6] {
            let mut chunk = Chunk::default();
            carriage_lamp(Vec2::new(3.0, 2.0), high, &mut chunk);
            let points = |wanted: Surface| -> Vec<Vec3> {
                let found = chunk.surfaces().filter(|(surface, _)| *surface == wanted);
                found
                    .flat_map(|(_, mesh)| mesh.positions.iter().map(|point| Vec3::from(*point)))
                    .collect()
            };
            let iron = points(Surface::Metal);
            let top = iron.iter().map(|point| point.y).fold(f32::MIN, f32::max);
            let foot = iron.iter().map(|point| point.y).fold(f32::MAX, f32::min);
            assert!(
                (top - high).abs() < 0.01 && foot.abs() < 1e-4,
                "{foot} {top}"
            );
            let out = |point: &Vec3| Vec2::new(point.x - 3.0, -point.z - 2.0).length();
            let glass = points(Surface::Plaster);
            let highest = glass.iter().map(|point| point.y).fold(f32::MIN, f32::max);
            let (mut wide, mut narrow) = (0.0_f32, 0.0_f32);
            for point in &glass {
                if (point.y - highest).abs() < 0.01 {
                    wide = wide.max(out(point));
                } else {
                    narrow = narrow.max(out(point));
                }
            }
            assert!(wide > narrow * 1.3, "{narrow} {wide}");
            assert!(chunk.triangle_count() < 900, "{}", chunk.triangle_count());
        }
    }
}
