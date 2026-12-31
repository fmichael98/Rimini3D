//! Bodies turned around an upright axis: a profile (how far from the axis,
//! how high) swept around a plan. Basins, drums, pedestals and bollards are
//! all made this way, each with its own plan and its own profile.
//!
//! Everything is built around a point of the plan at height zero: who calls
//! lifts it to the ground afterwards (`Chunk::lift_since`).

use glam::{Vec2, Vec3};
use rimini_domain::math::{TAU, sin_cos, to_world};

use crate::mesh::{MeshBuffer, Surface, Tint};

/// One level of a profile: how far from the axis, how high.
pub(crate) type Level = (f32, f32);

/// How the faces around the axis meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shading {
    /// Each face is flat and meets the next at an edge: a plan with sides.
    Flat,
    /// The faces run into each other: a round body.
    Round,
}

/// Unit directions evenly around the axis, the first one `turn` radians
/// counter-clockwise of `towards`.
pub(crate) fn around(towards: Vec2, count: u8, turn: f32) -> Vec<Vec2> {
    let step = TAU / f32::from(count.max(3));
    (0..count.max(3))
        .map(|index| {
            let (sin, cos) = sin_cos(turn + step * f32::from(index));
            Vec2::new(
                towards.x * cos - towards.y * sin,
                towards.x * sin + towards.y * cos,
            )
        })
        .collect()
}

/// A flat face with any number of corners (convex, in order), wound so that
/// it is seen from the side `toward` points to; the texture runs level
/// along the face and down it.
pub(crate) fn face(mesh: &mut MeshBuffer, corners: &[Vec3], toward: Vec3, tint: Tint) {
    let tile = Surface::Stone.tile_metres();
    let Some((&first, rest)) = corners.split_first() else {
        return;
    };
    for pair in rest.windows(2) {
        let mut triangle = [first, pair[0], pair[1]];
        let normal = (triangle[1] - triangle[0]).cross(triangle[2] - triangle[0]);
        if normal.dot(toward) < 0.0 {
            triangle.swap(1, 2);
        }
        let Some(normal) = (triangle[1] - triangle[0])
            .cross(triangle[2] - triangle[0])
            .try_normalize()
        else {
            continue;
        };
        // Level along the face (east, where the face is level itself), and
        // down it (south, on a level face: north is the top of a texture).
        let along = Vec3::Y.cross(normal).try_normalize().unwrap_or(Vec3::X);
        let down = along.cross(normal);
        mesh.triangle_mapped(triangle, along, down, tile, tint);
    }
}

/// Sweeps a profile around an axis. `spokes` are the directions from the
/// axis to the corners of the plan, counter-clockwise (not unit ones for a
/// plan that is not regular: each level of the profile is that many times
/// as far out). The profile is followed with the body on its left: up its
/// outside, inwards over its top, down its inside. Faces of no size (a
/// level on the axis) are left out.
pub(crate) fn sweep(
    mesh: &mut MeshBuffer,
    centre: Vec2,
    spokes: &[Vec2],
    profile: &[Level],
    shading: Shading,
    tint: Tint,
) {
    let tile = Surface::Stone.tile_metres();
    let count = spokes.len();
    if count < 3 {
        return;
    }
    let at = |spoke: Vec2, (reach, height): Level| to_world(centre + spoke * reach, height);
    let mut along_profile = 0.0;
    for pair in profile.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        // The outside of the body is on the right of the way the profile goes.
        let (out, up) = (to.1 - from.1, from.0 - to.0);
        let length = Vec2::new(out, up).length();
        if length < 1e-6 {
            continue;
        }
        let normal_at = |spoke: Vec2| {
            let radial = spoke.normalize_or(Vec2::X);
            Vec3::new(radial.x * out, up, -radial.y * out)
        };
        // A level face has no "around": it is flat whatever the body is.
        let flat = shading == Shading::Flat || out.abs() < 1e-6;
        if flat {
            for index in 0..count {
                let (spoke, next) = (spokes[index], spokes[(index + 1) % count]);
                let corners = [at(spoke, from), at(next, from), at(next, to), at(spoke, to)];
                face(mesh, &corners, normal_at(spoke + next), tint);
            }
        } else {
            let mut ring = Vec::with_capacity(count + 1);
            for index in 0..=count {
                let spoke = spokes[index % count];
                let u = index as f32 / count as f32 * TAU * from.0.max(to.0) / tile;
                let normal = normal_at(spoke);
                let low = mesh.vertex(
                    at(spoke, from),
                    normal,
                    Vec2::new(u, -along_profile / tile),
                    tint,
                );
                let high = mesh.vertex(
                    at(spoke, to),
                    normal,
                    Vec2::new(u, -(along_profile + length) / tile),
                    tint,
                );
                ring.push((low, high));
            }
            for pair in ring.windows(2) {
                let ((low, high), (next_low, next_high)) = (pair[0], pair[1]);
                // Counter-clockwise spokes: seen from outside, the next is on the right.
                mesh.face(low, next_high, high);
                mesh.face(low, next_low, next_high);
            }
        }
        along_profile += length;
    }
}

/// A round bar from one point to another, thicker or thinner at its ends:
/// a limb, a pipe. No ends.
pub(crate) fn bar(
    mesh: &mut MeshBuffer,
    from: Vec3,
    to: Vec3,
    radii: (f32, f32),
    sides: u8,
    tint: Tint,
) {
    let tile = Surface::Metal.tile_metres();
    let Some(axis) = (to - from).try_normalize() else {
        return;
    };
    let side = axis.any_orthonormal_vector();
    let other = axis.cross(side);
    let length = from.distance(to);
    let sides = sides.max(3);
    let mut ring = Vec::with_capacity(usize::from(sides) + 1);
    for step in 0..=sides {
        let turn = f32::from(step) / f32::from(sides);
        let (sin, cos) = sin_cos(turn * TAU);
        let out = side * cos + other * sin;
        let u = turn * TAU * radii.0.max(radii.1) / tile;
        let low = mesh.vertex(from + out * radii.0, out, Vec2::new(u, 0.0), tint);
        let high = mesh.vertex(to + out * radii.1, out, Vec2::new(u, -length / tile), tint);
        ring.push((low, high));
    }
    for pair in ring.windows(2) {
        let ((low, high), (next_low, next_high)) = (pair[0], pair[1]);
        mesh.face(low, next_high, high);
        mesh.face(low, next_low, next_high);
    }
}

/// A panel set into an upright face: a frame `margin` wide all around, and
/// inside it the face again, `depth` further in. `foot` are the two lower
/// corners of the face seen from outside (left, right); `out` is where it
/// looks. Returns the middle of the sunk face.
pub(crate) fn sunk_panel(
    mesh: &mut MeshBuffer,
    foot: (Vec3, Vec3),
    height: f32,
    (margin, depth): (f32, f32),
    out: Vec3,
    tint: Tint,
) -> Vec3 {
    let (left, right) = foot;
    let width = left.distance(right);
    let along = (right - left).normalize_or(Vec3::X);
    let margin = margin.min(width * 0.3).min(height * 0.3);
    let corner =
        |across: f32, up: f32, back: f32| left + along * across + Vec3::Y * up - out * back;
    let outer = [
        corner(0.0, 0.0, 0.0),
        corner(width, 0.0, 0.0),
        corner(width, height, 0.0),
        corner(0.0, height, 0.0),
    ];
    let edge = [
        corner(margin, margin, 0.0),
        corner(width - margin, margin, 0.0),
        corner(width - margin, height - margin, 0.0),
        corner(margin, height - margin, 0.0),
    ];
    let inner = edge.map(|point| point - out * depth);
    let middle = (inner[0] + inner[2]) * 0.5;
    for index in 0..4 {
        let next = (index + 1) % 4;
        // The frame, and the step from the frame down to the sunk face.
        face(
            mesh,
            &[outer[index], outer[next], edge[next], edge[index]],
            out,
            tint,
        );
        let step = [edge[index], edge[next], inner[next], inner[index]];
        let inwards = middle - (edge[index] + edge[next]) * 0.5;
        face(mesh, &step, inwards, crate::mesh::shade(tint, 0.82));
    }
    face(mesh, &inner, out, crate::mesh::shade(tint, 0.94));
    middle
}

/// A plate standing proud of an upright face: its outline (across, up)
/// around `middle`, convex and in order; `thick` metres proud of the face.
pub(crate) fn plate(
    mesh: &mut MeshBuffer,
    middle: Vec3,
    (along, out): (Vec3, Vec3),
    outline: &[(f32, f32)],
    thick: f32,
    tint: Tint,
) {
    let back: Vec<Vec3> = outline
        .iter()
        .map(|&(across, up)| middle + along * across + Vec3::Y * up)
        .collect();
    let front: Vec<Vec3> = back.iter().map(|point| *point + out * thick).collect();
    face(mesh, &front, out, tint);
    for index in 0..back.len() {
        let next = (index + 1) % back.len();
        let side = [back[index], back[next], front[next], front[index]];
        let away = (back[index] + back[next]) * 0.5 - middle;
        face(mesh, &side, away, crate::mesh::shade(tint, 0.88));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Whether every triangle of a mesh is seen from outside the axis
    /// through `centre`: its normal points away from it (or is upright).
    pub(crate) fn looks_away_from(mesh: &MeshBuffer, centre: Vec2) -> bool {
        mesh.indices.as_chunks::<3>().0.iter().all(|triangle| {
            let corner = |index: u32| Vec3::from(mesh.positions[index as usize]);
            let (a, b, c) = (
                corner(triangle[0]),
                corner(triangle[1]),
                corner(triangle[2]),
            );
            let normal = (b - a).cross(c - a);
            let middle = (a + b + c) / 3.0;
            let away = Vec3::new(middle.x - centre.x, 0.0, middle.z + centre.y);
            let level = Vec3::new(normal.x, 0.0, normal.z);
            level.length() < 1e-5 * normal.length().max(1e-9) || level.dot(away) > 0.0
        })
    }

    /// Whether every triangle of a mesh is wound the way its normals say.
    /// A triangle closed to a point (the pole of a round lump) covers
    /// nothing and says nothing.
    pub(crate) fn wound_like_its_normals(mesh: &MeshBuffer) -> bool {
        mesh.indices.as_chunks::<3>().0.iter().all(|triangle| {
            let corner = |index: u32| Vec3::from(mesh.positions[index as usize]);
            let (a, b, c) = (
                corner(triangle[0]),
                corner(triangle[1]),
                corner(triangle[2]),
            );
            let normal = (b - a).cross(c - a);
            normal.length() < 1e-9
                || triangle
                    .iter()
                    .all(|index| normal.dot(Vec3::from(mesh.normals[*index as usize])) > 0.0)
        })
    }

    /// Lowest and highest point of a mesh, and how far it reaches from an axis.
    pub(crate) fn extent(mesh: &MeshBuffer, centre: Vec2) -> (f32, f32, f32) {
        let mut found = (f32::INFINITY, f32::NEG_INFINITY, 0.0_f32);
        for position in &mesh.positions {
            found.0 = found.0.min(position[1]);
            found.1 = found.1.max(position[1]);
            let reach = Vec2::new(position[0] - centre.x, -position[2] - centre.y).length();
            found.2 = found.2.max(reach);
        }
        found
    }

    #[test]
    fn a_swept_profile_is_closed_all_around_and_seen_from_outside() {
        let centre = Vec2::new(7.0, -3.0);
        // A drum with a lid: up the outside, in over the top.
        let profile = [(1.0, 0.0), (1.0, 2.0), (0.0, 2.0)];
        for (shading, count) in [(Shading::Flat, 6), (Shading::Round, 16)] {
            let mut mesh = MeshBuffer::default();
            let spokes = around(Vec2::Y, count, 0.0);
            sweep(
                &mut mesh,
                centre,
                &spokes,
                &profile,
                shading,
                crate::mesh::PLAIN,
            );
            // Two triangles a side for the wall, one for the lid.
            assert_eq!(mesh.triangle_count(), usize::from(count) * 3, "{shading:?}");
            assert!(looks_away_from(&mesh, centre), "{shading:?}");
            assert!(wound_like_its_normals(&mesh), "{shading:?}");
            let (low, high, reach) = extent(&mesh, centre);
            assert!(low.abs() < 1e-5 && (high - 2.0).abs() < 1e-5 && (reach - 1.0).abs() < 1e-4);
            // The lid looks up.
            let lids = mesh
                .normals
                .iter()
                .filter(|normal| normal[1] > 0.99)
                .count();
            assert_eq!(lids, usize::from(count) * 3, "{shading:?}");
            for (position, normal) in mesh.positions.iter().zip(&mesh.normals) {
                assert!(position.iter().chain(normal).all(|value| value.is_finite()));
            }
        }
    }

    #[test]
    fn the_inside_of_a_basin_looks_at_its_axis_and_an_overhang_looks_down() {
        let mut mesh = MeshBuffer::default();
        let spokes = around(Vec2::X, 8, 0.0);
        // Out under a cornice, up, in over the rim, down the inside.
        let profile = [(1.0, 1.0), (1.2, 1.0), (1.2, 1.3), (0.8, 1.3), (0.8, 0.5)];
        sweep(
            &mut mesh,
            Vec2::ZERO,
            &spokes,
            &profile,
            Shading::Flat,
            crate::mesh::PLAIN,
        );
        let mut seen = [0; 4];
        for (position, normal) in mesh.positions.iter().zip(&mesh.normals) {
            let out = Vec3::new(position[0], 0.0, position[2]).normalize();
            let normal = Vec3::from(*normal);
            if normal.y < -0.99 {
                seen[0] += 1;
            } else if normal.y > 0.99 {
                seen[1] += 1;
            } else if normal.dot(out) > 0.5 {
                seen[2] += 1;
            } else if normal.dot(out) < -0.5 {
                seen[3] += 1;
            }
        }
        // Each of the four faces of the profile, eight times around, four corners each.
        assert_eq!(seen, [48, 48, 48, 48]);
    }

    #[test]
    fn a_bar_joins_two_points_and_a_panel_is_sunk_into_its_face() {
        let mut mesh = MeshBuffer::default();
        let (from, to) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(2.0, 3.5, 3.0));
        bar(&mut mesh, from, to, (0.2, 0.1), 6, crate::mesh::PLAIN);
        assert_eq!(mesh.triangle_count(), 12);
        assert!(wound_like_its_normals(&mesh));
        for position in &mesh.positions {
            let point = Vec3::from(*position);
            let nearest = point.distance(from).min(point.distance(to));
            assert!(nearest < 0.2 + 1e-4, "{point}");
        }
        let mut wall = MeshBuffer::default();
        let foot = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 0.0));
        let out = Vec3::Z;
        let middle = sunk_panel(&mut wall, foot, 1.0, (0.1, 0.05), out, crate::mesh::PLAIN);
        assert!(middle.distance(Vec3::new(1.0, 1.5, -0.05)) < 1e-5);
        // Frame, steps and sunk face: nine faces of two triangles.
        assert_eq!(wall.triangle_count(), 18);
        let deepest = wall.positions.iter().map(|p| p[2]).fold(0.0, f32::min);
        assert!((deepest + 0.05).abs() < 1e-6);
        // A plate stands proud of it.
        let shield = [
            (-0.2, 0.2),
            (0.2, 0.2),
            (0.2, 0.0),
            (0.0, -0.25),
            (-0.2, 0.0),
        ];
        let (before, already) = (wall.triangle_count(), wall.positions.len());
        plate(
            &mut wall,
            middle,
            (Vec3::X, out),
            &shield,
            0.04,
            crate::mesh::PLAIN,
        );
        assert_eq!(wall.triangle_count() - before, 3 + 5 * 2);
        let plate = &wall.positions[already..];
        let proudest = plate.iter().map(|p| p[2]).fold(-1.0, f32::max);
        assert!((proudest + 0.01).abs() < 1e-6);
    }
}
