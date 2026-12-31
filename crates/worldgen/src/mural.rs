//! What is painted on a wall: a picture of our own, stretched from one end of
//! the wall to the other.
//!
//! A wall is long and a picture square, so the painting is kept in strips one
//! under the other ([`MURAL_ROWS`]): here each strip is put back beside the
//! one before it.

use glam::Vec2;
use rimini_domain::city::City;
use rimini_domain::mural::{Mural, Scene};
use rimini_materials::MURAL_ROWS;

use crate::building::WallPlane;
use crate::ground::wave;
use crate::mesh::{Surface, Tint, World};

/// How far in front of its wall the paint is, in metres.
const PROUD: f32 = 0.004;
/// The part of a strip left out above and below: from far away the renderer
/// mixes a point with those around it, and the strip under it is another
/// piece of the wall.
const MARGIN: f32 = 0.015;
/// No piece of the wall is longer or higher than this, in metres: the colour
/// changes from corner to corner.
const PIECE: f32 = 0.6;
/// How much ten summers change the colours from place to place.
const UNEVEN: f32 = 0.2;

/// Paints the walls somebody gave a picture to.
pub(crate) fn paintings(city: &City, world: &mut World) {
    for mural in city.murals() {
        match mural.scene() {
            // The only picture we have.
            Scene::Parrots => hang(mural, world),
        }
    }
}

/// Where a place of the wall is on the picture: `along` it and `up` it, both
/// from 0 to 1, on the strip `row`.
fn on_the_picture(along: f32, up: f32, row: u8) -> Vec2 {
    let rows = f32::from(MURAL_ROWS);
    let within = MARGIN + (1.0 - up) * (1.0 - 2.0 * MARGIN);
    Vec2::new(
        along * rows - f32::from(row),
        (f32::from(row) + within) / rows,
    )
}

/// Puts a picture on its wall, stretch by stretch of it.
fn hang(mural: &Mural, world: &mut World) {
    let (low, high) = mural.levels();
    let whole = mural.line().length();
    let strip = whole / f32::from(MURAL_ROWS);
    let courses = ((high - low) / PIECE).ceil().max(1.0) as usize;
    let mut start = 0.0;
    for (from, to) in mural.line().segments() {
        let long = from.distance(to);
        let Some(direction) = (to - from).try_normalize() else {
            continue;
        };
        let wall = WallPlane::new(from, direction, 0.0);
        let mesh = world.chunk_at(from.midpoint(to)).surface(Surface::Mural);
        for row in 0..MURAL_ROWS {
            // The part of the strip that is on this stretch.
            let left = (strip * f32::from(row)).max(start);
            let right = (strip * f32::from(row + 1)).min(start + long);
            if right - left < 1e-3 {
                continue;
            }
            let columns = ((right - left) / PIECE).ceil().max(1.0) as usize;
            let corner = |column: usize, course: usize| {
                let along = left + (right - left) * column as f32 / columns as f32;
                let up = course as f32 / courses as f32;
                (
                    wall.at(along - start, low + (high - low) * up, PROUD),
                    on_the_picture(along / whole, up, row),
                    faded(Vec2::new(along, up * (high - low))),
                )
            };
            for column in 0..columns {
                for course in 0..courses {
                    let (a, b) = (corner(column, course), corner(column + 1, course));
                    let (c, d) = (corner(column + 1, course + 1), corner(column, course + 1));
                    for [a, b, c] in [[a, b, c], [a, c, d]] {
                        mesh.triangle_tinted([a.0, b.0, c.0], [a.1, b.1, c.1], [a.2, b.2, c.2]);
                    }
                }
            }
        }
        start += long;
    }
}

/// How much light is left to the colours of a place after ten summers.
fn faded(at: Vec2) -> Tint {
    let left = 1.0 - UNEVEN * 0.5 * (wave(at, 1.1, 81) + wave(at, 3.4, 82));
    [left, left, left, 1.0]
}

#[cfg(test)]
mod tests {
    use rimini_domain::shape::Polyline;

    use super::*;
    use crate::mesh::MeshBuffer;

    fn painted() -> MeshBuffer {
        let line = [(3.0, 5.0), (12.0, 5.0), (18.0, 4.0)].map(|(x, y)| Vec2::new(x, y));
        let line = Polyline::new(line).expect("a line");
        let mural = Mural::new(line, (0.6, 4.6), Scene::Parrots).expect("a painting");
        let mut world = World::default();
        hang(&mural, &mut world);
        let mut all = MeshBuffer::default();
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                assert_eq!(surface, Surface::Mural);
                all.append(mesh);
            }
        }
        all
    }

    #[test]
    fn it_covers_the_wall_on_the_right_of_its_line_and_looks_out() {
        let mesh = painted();
        // South of the line on the plan, which is towards +z.
        assert!(mesh.normals.iter().all(|normal| normal[2] > 0.9));
        let area: f32 = (mesh.indices.as_chunks::<3>().0.iter())
            .map(|corners| {
                let [a, b, c] = corners.map(|at| glam::Vec3::from(mesh.positions[at as usize]));
                (b - a).cross(c - a).length() * 0.5
            })
            .sum();
        let wall = (9.0 + 37.0_f32.sqrt()) * 4.0;
        assert!((area - wall).abs() < 0.05, "{area} of {wall}");
    }

    #[test]
    fn it_goes_on_from_strip_to_strip_and_never_leaves_one() {
        let mesh = painted();
        let rows = f32::from(MURAL_ROWS);
        let mut seen = std::collections::BTreeSet::new();
        for corners in mesh.indices.as_chunks::<3>().0 {
            let there = corners.map(|at| Vec2::from(mesh.uvs[at as usize]));
            let row = (there[0].y * rows).floor();
            for at in there {
                assert!((-1e-4..1.0001).contains(&at.x), "{at}");
                assert_eq!((at.y * rows).floor(), row, "{at}");
            }
            seen.insert(row as i32);
        }
        assert_eq!(seen.len(), usize::from(MURAL_ROWS));
        // Left to right on the wall is left to right on the picture.
        assert!(on_the_picture(0.4, 0.5, 1).x > on_the_picture(0.35, 0.5, 1).x);
        assert!(on_the_picture(0.4, 1.0, 1).y < on_the_picture(0.4, 0.0, 1).y);
    }
}
