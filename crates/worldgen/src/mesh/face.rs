//! The faces of what is already drawn, whole: for whoever lays something
//! over them.

use glam::{Vec2, Vec3};
use rimini_domain::matter::Matter;

use super::{MeshBuffer, Surface};

/// A corner of a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corner {
    /// Where it is in the world.
    pub at: Vec3,
    /// Which point of the texture is there.
    pub uv: Vec2,
}

/// A flat face of three or four corners, counter-clockwise for who looks at
/// it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Face {
    /// Its corners.
    pub corners: Vec<Corner>,
    /// Which way it looks.
    pub normal: Vec3,
    /// What it is drawn with, and what it is made of.
    pub piece: (Surface, Matter),
}

/// Reads the faces some indices of a buffer make. The two halves of a
/// four-sided face, which follow each other and share their first corner,
/// come out as one.
pub(super) fn read(
    mesh: &MeshBuffer,
    indices: &[u32],
    piece: (Surface, Matter),
    faces: &mut Vec<Face>,
) {
    let corner = |index: u32| {
        let index = index as usize;
        Some(Corner {
            at: Vec3::from_array(*mesh.positions.get(index)?),
            uv: Vec2::from_array(*mesh.uvs.get(index)?),
        })
    };
    let triangles = indices.as_chunks::<3>().0;
    let mut next = 0;
    while let Some(&[a, b, c]) = triangles.get(next) {
        next += 1;
        let mut ring = vec![a, b, c];
        if let Some(&[first, second, third]) = triangles.get(next)
            && first == a
            && second == c
        {
            ring.push(third);
            next += 1;
        }
        let corners: Option<Vec<Corner>> = ring.into_iter().map(corner).collect();
        let Some(corners) = corners else { continue };
        let across = (corners[1].at - corners[0].at).cross(corners[2].at - corners[0].at);
        let Some(normal) = across.try_normalize() else {
            continue;
        };
        // Bent along its diagonal, or folded: two faces and not one.
        let whole = corners.get(3).is_none_or(|last| {
            (last.at - corners[0].at).dot(normal).abs() < 1e-3
                && (0..4).all(|at| {
                    let [p, q, r] = [at, at + 1, at + 2].map(|at| corners[at % 4].at);
                    (q - p).cross(r - q).dot(normal) >= -1e-6
                })
        });
        if whole {
            faces.push(Face {
                corners,
                normal,
                piece,
            });
            continue;
        }
        for half in [[0, 1, 2], [0, 2, 3]] {
            let corners = half.map(|at| corners[at]).to_vec();
            let across = (corners[1].at - corners[0].at).cross(corners[2].at - corners[0].at);
            if let Some(normal) = across.try_normalize() {
                faces.push(Face {
                    corners,
                    normal,
                    piece,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Chunk, Mark, PLAIN};
    use super::*;

    #[test]
    fn a_four_sided_face_comes_whole_and_only_what_was_added_between_the_marks() {
        let mut chunk = Chunk::default();
        let square = |x: f32| {
            [(0.0, 0.0), (1.0, 0.0), (1.0, 2.0), (0.0, 2.0)].map(|(s, y)| Vec3::new(x + s, y, 0.0))
        };
        let wall = |chunk: &mut Chunk, x: f32| {
            let mesh = chunk.surface(Surface::Plaster);
            mesh.quad_mapped(square(x), Vec3::X, -Vec3::Y, 1.0, PLAIN);
        };
        wall(&mut chunk, 0.0);
        let from = chunk.mark();
        wall(&mut chunk, 5.0);
        let [a, b, c, _] = square(5.0);
        chunk
            .surface(Surface::Brick)
            .triangle([a, b, c], [Vec2::ZERO, Vec2::X, Vec2::Y], PLAIN);
        let to = chunk.mark();
        wall(&mut chunk, 9.0);
        let all = chunk.faces_between((&from, &to), &|_| true);
        assert_eq!(all.len(), 2);
        let plaster = chunk.faces_between((&from, &to), &|surface| surface == Surface::Plaster);
        assert_eq!(plaster.len(), 1);
        assert_eq!(plaster[0].corners.len(), 4);
        assert_eq!(plaster[0].corners[0].at.x, 5.0);
        assert_eq!(plaster[0].normal, Vec3::Z);
        assert_eq!(plaster[0].piece, (Surface::Plaster, Matter::Plaster));
        // Tints change between the marks only.
        chunk.tint_between((&from, &to), &|_, _| true, &|_, _, _| [0.0; 4]);
        let black = chunk.pieces().map(|(.., mesh)| {
            let is_black = |tint: &&[f32; 4]| **tint == [0.0; 4];
            mesh.colours.iter().filter(is_black).count()
        });
        assert_eq!(black.sum::<usize>(), 7);
        // Nor anything, when the second mark comes before the first.
        let none = chunk.faces_between((&to, &Mark::default()), &|_| true);
        assert_eq!(none.len(), 0);
    }

    #[test]
    fn a_bent_face_comes_as_its_two_halves() {
        let mut mesh = MeshBuffer::default();
        let corners = [
            Vec3::ZERO,
            Vec3::X,
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.4),
        ];
        mesh.quad(corners, [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y], PLAIN);
        let mut faces = Vec::new();
        let indices = mesh.indices.clone();
        read(&mesh, &indices, (Surface::Stone, Matter::Stone), &mut faces);
        assert_eq!(faces.len(), 2);
        assert!(faces.iter().all(|face| face.corners.len() == 3));
        assert_ne!(faces[0].normal, faces[1].normal);
    }
}
