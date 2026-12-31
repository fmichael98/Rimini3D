//! Broken masonry: the core of a wall that lost its face, a heap of rubble
//! in the water. A few large faces say how big it is; here they are cut
//! small, moved in and out like stones in their mortar and lit as one body,
//! or they would look folded out of paper.

use std::collections::HashMap;

use glam::{Vec2, Vec3};

use crate::mesh::{MeshBuffer, Tint, shade};
use crate::patina::noise::noise;

/// How rough something is.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rough {
    /// No edge is longer than this, in metres.
    pub(crate) edge: f32,
    /// How far in and out the stones stand, in metres.
    pub(crate) depth: f32,
    /// How large its stones are, in metres.
    pub(crate) stone: f32,
    /// How wide the picture it is drawn with is laid, in metres.
    pub(crate) tile: f32,
    /// Which one it is.
    pub(crate) seed: u64,
}

/// The corners of a body, each once, and its faces.
#[derive(Default)]
struct Body {
    at: Vec<Vec3>,
    tint: Vec<Tint>,
    faces: Vec<[usize; 3]>,
}

impl Body {
    /// Puts together the corners that are in one place.
    fn of(mesh: &MeshBuffer) -> Self {
        /// Two corners nearer than this are one, in parts of a metre.
        const ONE: f32 = 500.0;
        let mut known: HashMap<[i32; 3], usize> = HashMap::new();
        let mut body = Self::default();
        for corners in mesh.indices.as_chunks::<3>().0 {
            let face = corners.map(|corner| {
                let corner = corner as usize;
                let at = mesh.positions.get(corner).copied().unwrap_or_default();
                let key = at.map(|part| (part * ONE).round() as i32);
                *known.entry(key).or_insert_with(|| {
                    body.at.push(Vec3::from_array(at));
                    body.tint
                        .push(mesh.colours.get(corner).copied().unwrap_or([1.0; 4]));
                    body.at.len() - 1
                })
            });
            if face[0] != face[1] && face[1] != face[2] && face[2] != face[0] {
                body.faces.push(face);
            }
        }
        body
    }

    /// Cuts every edge longer than `edge` in two, until none is left.
    fn cut(&mut self, edge: f32) {
        /// Nothing is cut more often: 2^7 pieces to an edge.
        const TIMES: u8 = 7;
        for _ in 0..TIMES {
            let mut halves: HashMap<(usize, usize), usize> = HashMap::new();
            let mut faces = Vec::with_capacity(self.faces.len() * 2);
            for face in std::mem::take(&mut self.faces) {
                let middles = [0, 1, 2].map(|side| {
                    let (a, b) = (face[side], face[(side + 1) % 3]);
                    if self.at[a].distance(self.at[b]) <= edge {
                        return None;
                    }
                    Some(*halves.entry((a.min(b), a.max(b))).or_insert_with(|| {
                        self.at.push((self.at[a] + self.at[b]) * 0.5);
                        let mixed = [0, 1, 2, 3]
                            .map(|part| f32::midpoint(self.tint[a][part], self.tint[b][part]));
                        self.tint.push(mixed);
                        self.at.len() - 1
                    }))
                });
                let [a, b, c] = face;
                match middles {
                    [None, None, None] => faces.push(face),
                    [Some(ab), Some(bc), Some(ca)] => {
                        faces.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
                    }
                    _ => {
                        // Turned so that the first side is cut and the last
                        // is not.
                        let turn = (0..3)
                            .find(|turn| {
                                middles[*turn].is_some() && middles[(*turn + 2) % 3].is_none()
                            })
                            .unwrap_or(0);
                        let (a, b, c) = (face[turn], face[(turn + 1) % 3], face[(turn + 2) % 3]);
                        match (middles[turn], middles[(turn + 1) % 3]) {
                            (Some(ab), Some(bc)) => {
                                faces.extend([[a, ab, c], [ab, bc, c], [ab, b, bc]]);
                            }
                            (Some(ab), None) => faces.extend([[a, ab, c], [ab, b, c]]),
                            _ => faces.push(face),
                        }
                    }
                }
            }
            self.faces = faces;
            if halves.is_empty() {
                return;
            }
        }
    }

    /// Which way it looks at each corner: as all the faces there together.
    fn looks(&self) -> Vec<Vec3> {
        let mut looks = vec![Vec3::ZERO; self.at.len()];
        for face in &self.faces {
            let [a, b, c] = face.map(|corner| self.at[corner]);
            let across = (b - a).cross(c - a);
            for corner in face {
                looks[*corner] += across;
            }
        }
        for look in &mut looks {
            *look = look.normalize_or(Vec3::Y);
        }
        looks
    }
}

/// Makes a body of `mesh` rough and adds it to `into`.
pub(crate) fn roughened(mesh: &MeshBuffer, rough: Rough, into: &mut MeshBuffer) {
    let mut body = Body::of(mesh);
    // Where two sheets of it do not quite meet one sees no sky, but what is
    // behind: the same body, smaller and dark.
    let looks = body.looks();
    for face in &body.faces {
        let numbers = face.map(|corner| {
            let at = body.at[corner] - looks[corner] * rough.depth;
            let dark = shade(body.tint[corner], 0.3);
            into.vertex_along(
                at,
                (looks[corner], Vec3::X),
                Vec2::new(at.x + at.z, at.y),
                dark,
            )
        });
        into.face(numbers[0], numbers[1], numbers[2]);
    }
    body.cut(rough.edge);
    let looks = body.looks();
    // Stones that come out, the mortar between them, and what fell away in
    // large pieces.
    let height = |at: Vec3| {
        let stones = noise(rough.seed, at, rough.stone);
        let small = noise(rough.seed ^ 0x5B, at, rough.stone * 0.42);
        let torn = noise(rough.seed ^ 0xA7, at, rough.stone * 3.4);
        let stones = ((stones - 0.38) * 2.6).clamp(0.0, 1.0);
        stones * 0.55 + small * 0.25 + torn * 0.6 - 0.7
    };
    let heights: Vec<f32> = body.at.iter().map(|at| height(*at)).collect();
    for ((at, look), high) in body.at.iter_mut().zip(&looks).zip(&heights) {
        *at += *look * (*high * rough.depth);
    }
    let looks = body.looks();
    for face in &body.faces {
        let [a, b, c] = face.map(|corner| body.at[corner]);
        let across = (b - a).cross(c - a).abs();
        // The picture is laid from the side the face looks to most.
        let laid = |at: Vec3| {
            let (u, v) = if across.y > across.x && across.y > across.z {
                (at.x, at.z)
            } else if across.x > across.z {
                (at.z, -at.y)
            } else {
                (at.x, -at.y)
            };
            Vec2::new(u, v) / rough.tile
        };
        let along = if across.x > across.z && across.x >= across.y {
            Vec3::Z
        } else {
            Vec3::X
        };
        let numbers = face.map(|corner| {
            // Deep down it is dark.
            let light = (0.95_f32 + heights[corner] * 0.75).clamp(0.35, 1.3);
            // Among the grey stones pale ones, and pieces of brick.
            let which = noise(rough.seed ^ 0x1D, body.at[corner], rough.stone * 0.8);
            let [red, green, blue, all] = shade(body.tint[corner], light);
            let warm = ((which - 0.6) * 5.0).clamp(0.0, 1.0);
            let pale = ((0.42 - which) * 5.0).clamp(0.0, 1.0) * 0.35;
            let tint = [
                red * (1.0 + warm * 0.12 + pale),
                green * (1.0 - warm * 0.22 + pale),
                blue * (1.0 - warm * 0.36 + pale),
                all,
            ];
            into.vertex_along(
                body.at[corner],
                (looks[corner], along),
                laid(body.at[corner]),
                tint,
            )
        });
        into.face(numbers[0], numbers[1], numbers[2]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rough_body_is_cut_small_stays_near_what_it_was_and_has_no_cracks() {
        let mut plain = MeshBuffer::default();
        plain.slab(Vec3::ZERO, Vec3::X, Vec3::new(2.0, 1.0, 1.0), 1.0, [1.0; 4]);
        let rough = Rough {
            edge: 0.2,
            depth: 0.1,
            stone: 0.3,
            tile: 2.0,
            seed: 7,
        };
        let mut made = MeshBuffer::default();
        roughened(&plain, rough, &mut made);
        assert!(made.triangle_count() > 400, "{}", made.triangle_count());
        // Every edge is shared by two faces, the other way round.
        let place =
            |index: u32| made.positions[index as usize].map(|part| (part * 1e4).round() as i32);
        let mut edges: HashMap<([i32; 3], [i32; 3]), i32> = HashMap::new();
        for face in made.indices.as_chunks::<3>().0 {
            for side in 0..3 {
                let (a, b) = (place(face[side]), place(face[(side + 1) % 3]));
                *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
        }
        assert!(edges.values().all(|times| *times == 0));
        for at in &made.positions {
            let [x, y, z] = *at;
            assert!(x.abs() < 1.1 && (-0.1..1.1).contains(&y) && z.abs() < 0.6);
        }
    }
}
