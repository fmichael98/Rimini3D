//! Something round and thin along a line: a pipe, a cable, a wrought arm.

use glam::{Vec2, Vec3};

use crate::mesh::{MeshBuffer, Surface, Tint};

/// Runs a round bar `radius` thick through some points, with so many sides;
/// its two ends are open: nobody sees into them.
pub(crate) fn tube(
    mesh: &mut MeshBuffer,
    line: &[Vec3],
    radius: f32,
    sides: u32,
    surface: Surface,
    tint: Tint,
) {
    let (sides, tile) = (sides.max(3), surface.tile_metres());
    let way = |index: usize| {
        let before = line[index.saturating_sub(1)];
        let after = line[(index + 1).min(line.len() - 1)];
        (after - before).normalize_or(Vec3::Y)
    };
    if line.len() < 2 {
        return;
    }
    // One direction square to the line, carried along it without a twist.
    let first = way(0);
    let any = if first.y.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    };
    let mut aside = first.cross(any).normalize_or(Vec3::X);
    let mut run = 0.0;
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(line.len());
    for (index, point) in line.iter().enumerate() {
        let along = way(index);
        aside = (aside - along * aside.dot(along)).normalize_or(aside);
        let other = along.cross(aside);
        if index > 0 {
            run += point.distance(line[index - 1]);
        }
        let ring = (0..=sides).map(|side| {
            let turn = side as f32 / sides as f32;
            let (sin, cos) = (turn * core::f32::consts::TAU).sin_cos();
            let out = aside * cos + other * sin;
            let uv = Vec2::new(turn * core::f32::consts::TAU * radius, run) / tile;
            mesh.vertex(*point + out * radius, out, uv, tint)
        });
        rings.push(ring.collect());
    }
    for pair in rings.windows(2) {
        for side in 0..sides as usize {
            let (a, b) = (pair[0][side], pair[0][side + 1]);
            let (c, d) = (pair[1][side + 1], pair[1][side]);
            mesh.face(a, b, c);
            mesh.face(a, c, d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tube_is_round_faces_out_and_goes_through_its_points() {
        let line = [Vec3::ZERO, Vec3::Y * 2.0, Vec3::new(1.0, 3.0, 0.0)];
        let mut mesh = MeshBuffer::default();
        tube(&mut mesh, &line, 0.05, 6, Surface::Metal, [1.0; 4]);
        assert_eq!(mesh.triangle_count(), 2 * 6 * 2);
        for corners in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = corners.map(|index| Vec3::from(mesh.positions[index as usize]));
            let normal = (b - a).cross(c - a);
            let said = Vec3::from(mesh.normals[corners[0] as usize]);
            assert!(normal.dot(said) > 0.0, "{a} {b} {c}");
        }
        let off = |point: &[f32; 3]| {
            let point = Vec3::from(*point);
            line.windows(2)
                .map(|pair| {
                    let side = pair[1] - pair[0];
                    let part =
                        ((point - pair[0]).dot(side) / side.length_squared()).clamp(0.0, 1.0);
                    point.distance(pair[0] + side * part)
                })
                .fold(f32::INFINITY, f32::min)
        };
        assert!(mesh.positions.iter().all(|point| off(point) < 0.0501));
        // One point is no tube.
        let mut nothing = MeshBuffer::default();
        tube(&mut nothing, &line[..1], 0.05, 6, Surface::Metal, [1.0; 4]);
        assert_eq!(nothing.triangle_count(), 0);
    }
}
