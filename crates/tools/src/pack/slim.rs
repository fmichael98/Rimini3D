//! What of a mesh is written: nothing twice, and no number finer than the
//! eye.
//!
//! The generator makes face after face, each with corners of its own and
//! with every digit a float has. Here corners are rounded to a grid much
//! finer than anything drawn (a quarter of a millimetre, an eighth of a
//! pixel), those that come out the same are written once, triangles that
//! have no area are left out. Nothing one can see changes; the file weighs
//! less, and what is left of it squeezes better.
//!
//! Texture coordinates are also brought near zero. The generator counts
//! them from the origin of the plan, so a wall half a kilometre away has its
//! bricks numbered in the thousands: a float holds that, but engines that
//! keep texture coordinates in sixteen bits (Unreal, unless told otherwise;
//! Godot) would smear the bricks. A texture repeats: each connected stretch
//! of faces is moved back by whole repetitions, and looks the same.

use std::collections::HashMap;

use glam::Vec3;
use rimini_worldgen::MeshBuffer;

use super::Tangents;

/// Steps of the grid in a metre: positions are true to an eighth of a
/// millimetre.
const POSITION_STEPS: f32 = 4096.0;
/// Steps of the grid in one repetition of a texture: a quarter of a pixel
/// of the largest pictures.
const UV_STEPS: f32 = 8192.0;
/// Steps of the grid in the length of a normal: true to a hundredth of a
/// degree.
const UNIT_STEPS: f32 = 8192.0;

/// A triangle with less area than this (square metres: a thousandth of a
/// square millimetre) is left out: it shows nothing, and engines that build
/// collisions or tangents from the triangles stumble on it.
pub(crate) const LEAST_AREA: f32 = 1e-9;

/// A mesh ready to be written: arrays of the same length, one entry a
/// corner, and three corners a triangle.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Slim {
    /// Where each corner is, in metres.
    pub positions: Vec<[f32; 3]>,
    /// Which way the surface faces there.
    pub normals: Vec<[f32; 3]>,
    /// Which point of the texture is there: 1 is one repetition.
    pub uvs: Vec<[f32; 2]>,
    /// Which way the texture goes there, with its side; empty when nobody
    /// asked for them.
    pub tangents: Vec<[f32; 4]>,
    /// The tint, linear, 255 for one.
    pub tints: Vec<[u8; 4]>,
    /// Three corners a triangle.
    pub indices: Vec<u32>,
    /// Triangles left out because they have no area.
    pub dropped: usize,
}

/// Everything about a corner, on the grid: two corners with the same
/// numbers are the same corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Corner {
    position: [i32; 3],
    normal: [i16; 3],
    uv: [i32; 2],
    tangent: [i16; 4],
    tint: [u8; 4],
}

/// A number on a grid with so many steps in a unit.
fn on_grid(number: f32, steps: f32) -> i32 {
    (number * steps).round() as i32
}

/// A number of the grid as it is written.
fn off_grid(number: i32, steps: f32) -> f32 {
    number as f32 / steps
}

/// A direction of length one; `otherwise` when it has no length.
fn unit(direction: Vec3, otherwise: Vec3) -> Vec3 {
    direction
        .try_normalize()
        .filter(|unit| unit.is_finite())
        .unwrap_or(otherwise)
}

fn unit_on_grid(direction: Vec3) -> [i16; 3] {
    direction
        .to_array()
        .map(|part| on_grid(part, UNIT_STEPS) as i16)
}

/// A tint as four bytes. One lighter than white is brought down to it all
/// together: cut channel by channel, a light red would turn green.
fn tint_bytes(tint: [f32; 4]) -> [u8; 4] {
    let [red, green, blue, there] =
        tint.map(|part| if part.is_finite() { part.max(0.0) } else { 1.0 });
    let over = red.max(green).max(blue).max(1.0);
    [red / over, green / over, blue / over, there.min(1.0)].map(|part| (part * 255.0 + 0.5) as u8)
}

/// How the corners of a mesh are read.
struct Reader<'a> {
    mesh: &'a MeshBuffer,
    stretch: f32,
    tangents: Tangents,
}

impl Reader<'_> {
    /// A corner of the mesh on the grid; `None` when it is not there or is
    /// nowhere.
    fn corner(&self, index: u32) -> Option<Corner> {
        let index = index as usize;
        let position = Vec3::from_array(*self.mesh.positions.get(index)?);
        if !position.is_finite() {
            return None;
        }
        let normal = self.mesh.normals.get(index).copied().unwrap_or_default();
        let normal = unit(Vec3::from_array(normal), Vec3::Y);
        let uv = self.mesh.uvs.get(index).copied().unwrap_or_default();
        let tint = self.mesh.colours.get(index).copied().unwrap_or([1.0; 4]);
        let tangent = match self.tangents {
            Tangents::LeftOut => [0; 4],
            Tangents::Written => {
                let [x, y, z, side] = self.mesh.tangents.get(index).copied().unwrap_or_default();
                let along = unit(Vec3::new(x, y, z), normal.any_orthonormal_vector());
                let [x, y, z] = unit_on_grid(along);
                [x, y, z, if side < 0.0 { -1 } else { 1 }]
            }
        };
        Some(Corner {
            position: position
                .to_array()
                .map(|part| on_grid(part, POSITION_STEPS)),
            normal: unit_on_grid(normal),
            uv: uv.map(|part| {
                if part.is_finite() {
                    on_grid(part * self.stretch, UV_STEPS)
                } else {
                    0
                }
            }),
            tangent,
            tint: tint_bytes(tint),
        })
    }
}

/// Where a corner of the grid is, in metres.
fn place(corner: &Corner) -> Vec3 {
    Vec3::from_array(corner.position.map(|part| off_grid(part, POSITION_STEPS)))
}

/// Whether a triangle shows anything.
fn has_area([a, b, c]: [&Corner; 3]) -> bool {
    let (a, b, c) = (place(a), place(b), place(c));
    (b - a).cross(c - a).length() * 0.5 >= LEAST_AREA
}

/// The first corner of the stretch a corner belongs to, shortening the way
/// there for who asks next.
fn first_of(leader: &mut [u32], mut corner: u32) -> u32 {
    while leader[corner as usize] != corner {
        let next = leader[corner as usize];
        leader[corner as usize] = leader[next as usize];
        corner = next;
    }
    corner
}

/// Moves the texture coordinates of each connected stretch of triangles by
/// whole repetitions, so that its middle is in the first one.
fn bring_near_zero(corners: &mut [Corner], indices: &[u32]) {
    // Which stretch each corner belongs to: every corner points to another
    // of its stretch, the first of all to itself.
    let mut leader: Vec<u32> = (0..corners.len() as u32).collect();
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|corner| first_of(&mut leader, corner));
        let first = a.min(b).min(c);
        for old in [a, b, c] {
            leader[old as usize] = first;
        }
    }
    let mut spans: HashMap<u32, [[i32; 2]; 2]> = HashMap::new();
    for (index, corner) in corners.iter().enumerate() {
        let span = spans
            .entry(first_of(&mut leader, index as u32))
            .or_insert([[i32::MAX; 2], [i32::MIN; 2]]);
        for axis in 0..2 {
            span[0][axis] = span[0][axis].min(corner.uv[axis]);
            span[1][axis] = span[1][axis].max(corner.uv[axis]);
        }
    }
    let whole = UV_STEPS as i32;
    for (index, corner) in corners.iter_mut().enumerate() {
        let Some([low, high]) = spans.get(&first_of(&mut leader, index as u32)) else {
            continue;
        };
        for axis in 0..2 {
            let middle = low[axis] + (high[axis] - low[axis]) / 2;
            corner.uv[axis] -= middle.div_euclid(whole) * whole;
        }
    }
}

/// Makes a mesh ready to be written. Its texture coordinates are multiplied
/// by `stretch`. With `facing`, every triangle is turned so that its front
/// is on the side its normals look to: for sheets seen from both sides,
/// whose renderer lights the back as if it looked the other way.
pub(crate) fn slim(mesh: &MeshBuffer, stretch: f32, tangents: Tangents, facing: bool) -> Slim {
    let reader = Reader {
        mesh,
        stretch,
        tangents,
    };
    let mut known: HashMap<Corner, u32> = HashMap::with_capacity(mesh.positions.len());
    let mut corners: Vec<Corner> = Vec::with_capacity(mesh.positions.len());
    let mut slim = Slim::default();
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let [Some(a), Some(b), Some(c)] = triangle.map(|index| reader.corner(index)) else {
            slim.dropped += 1;
            continue;
        };
        if !has_area([&a, &b, &c]) {
            slim.dropped += 1;
            continue;
        }
        let turned = if facing && looks_back([&a, &b, &c]) {
            [a, c, b]
        } else {
            [a, b, c]
        };
        for corner in turned {
            let index = *known.entry(corner).or_insert_with(|| {
                corners.push(corner);
                corners.len() as u32 - 1
            });
            slim.indices.push(index);
        }
    }
    bring_near_zero(&mut corners, &slim.indices);
    let units = |parts: [i16; 3]| parts.map(|part| off_grid(i32::from(part), UNIT_STEPS));
    for corner in &corners {
        slim.positions.push(place(corner).to_array());
        slim.normals.push(units(corner.normal));
        slim.uvs
            .push(corner.uv.map(|part| off_grid(part, UV_STEPS)));
        slim.tints.push(corner.tint);
        if tangents == Tangents::Written {
            let [x, y, z, side] = corner.tangent;
            let [x, y, z] = units([x, y, z]);
            slim.tangents.push([x, y, z, f32::from(side)]);
        }
    }
    slim
}

/// Whether the normals of a triangle look away from its front.
fn looks_back([a, b, c]: [&Corner; 3]) -> bool {
    let front = (place(b) - place(a)).cross(place(c) - place(a));
    let normals: Vec3 = [a, b, c]
        .into_iter()
        .map(|corner| Vec3::from_array(corner.normal.map(f32::from)))
        .sum();
    front.dot(normals) < 0.0
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];

    /// A wall of quads side by side, each `step` metres wide, its texture
    /// following the world from a place `far` metres away.
    fn wall(count: u32, step: f32, far: f32, tint: impl Fn(u32) -> [f32; 4]) -> MeshBuffer {
        let mut mesh = MeshBuffer::default();
        for number in 0..count {
            let from = Vec3::X * (far + number as f32 * step);
            mesh.quad_mapped(
                [
                    from,
                    from + Vec3::X * step,
                    from + Vec3::X * step + Vec3::Y,
                    from + Vec3::Y,
                ],
                Vec3::X,
                -Vec3::Y,
                0.5,
                tint(number),
            );
        }
        mesh
    }

    #[test]
    fn faces_that_go_on_into_one_another_share_their_corners() {
        let mesh = wall(10, 0.75, 0.0, |_| WHITE);
        assert_eq!(mesh.positions.len(), 40);
        let slim = slim(&mesh, 1.0, Tangents::LeftOut, false);
        assert_eq!(slim.positions.len(), 22);
        assert_eq!(slim.indices.len(), mesh.indices.len());
        assert_eq!(slim.dropped, 0);
        // Every triangle is where it was, corner for corner.
        for (new, old) in slim.indices.iter().zip(&mesh.indices) {
            let (new, old) = (*new as usize, *old as usize);
            let moved = Vec3::from(slim.positions[new]).distance(Vec3::from(mesh.positions[old]));
            assert!(moved < 0.000_25, "{moved}");
            assert_eq!(slim.normals[new], mesh.normals[old]);
        }
        // Not where the next face has another colour: the edge stays sharp.
        let striped = wall(10, 0.75, 0.0, |number| {
            if number % 2 == 0 {
                WHITE
            } else {
                [0.5, 0.2, 0.1, 1.0]
            }
        });
        let slim = super::slim(&striped, 1.0, Tangents::LeftOut, false);
        assert_eq!(slim.positions.len(), 40);
        assert!(slim.tints.contains(&[128, 51, 26, 255]));
    }

    #[test]
    fn a_tint_lighter_than_white_keeps_its_hue() {
        assert_eq!(tint_bytes([1.5, 0.75, 0.3, 1.0]), [255, 128, 51, 255]);
        assert_eq!(tint_bytes([0.5, 0.2, 0.1, 2.0]), [128, 51, 26, 255]);
        assert_eq!(tint_bytes([f32::NAN, -1.0, 0.0, 1.0]), [255, 0, 0, 255]);
    }

    #[test]
    fn a_wall_far_from_the_origin_has_its_texture_counted_from_near_it() {
        let mesh = wall(4, 1.0, 900.0, |_| WHITE);
        assert!(mesh.uvs.iter().any(|uv| uv[0] > 1800.0));
        let slim = slim(&mesh, 1.5, Tangents::Written, false);
        let widest = slim
            .uvs
            .iter()
            .flatten()
            .fold(0.0_f32, |most, part| most.max(part.abs()));
        // Four metres of wall are twelve repetitions: six to each side.
        assert!(widest <= 7.0, "{widest}");
        // By whole repetitions, the same for the whole wall: nothing moves on it.
        let mut shifts: Vec<Vec2> = Vec::new();
        for (new, old) in slim.indices.iter().zip(&mesh.indices) {
            let shift =
                Vec2::from(mesh.uvs[*old as usize]) * 1.5 - Vec2::from(slim.uvs[*new as usize]);
            assert!((shift - shift.round()).length() < 1e-3, "{shift}");
            shifts.push(shift.round());
        }
        assert!(shifts.iter().all(|shift| *shift == shifts[0]));
        assert!(shifts[0].x > 2000.0);
        assert_eq!(slim.tangents.len(), slim.positions.len());
        assert_eq!(slim.tangents[0], [1.0, 0.0, 0.0, 1.0]);
        // A window whose picture is one window stays from nought to one.
        let mut window = MeshBuffer::default();
        window.quad(
            [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
            [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO],
            WHITE,
        );
        let slim = super::slim(&window, 1.0, Tangents::LeftOut, false);
        assert_eq!(slim.uvs, window.uvs);
    }

    #[test]
    fn what_has_no_area_is_left_out_with_the_corners_only_it_used() {
        let mut mesh = MeshBuffer::default();
        // A whole triangle, a sliver with no area, one with a corner that is not a number.
        let corners = [
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [f32::NAN, 0.0, 0.0],
        ];
        for corner in corners {
            mesh.positions.push(corner);
            mesh.normals.push([0.0, 1.0, 0.0]);
            mesh.uvs.push([0.0, 0.0]);
            mesh.tangents.push([1.0, 0.0, 0.0, 1.0]);
            mesh.colours.push(WHITE);
        }
        mesh.indices = vec![0, 1, 2, 2, 3, 4, 0, 1, 5, 1, 1, 2, 2, 1, 4, 0, 1, 77];
        let slim = slim(&mesh, 1.0, Tangents::LeftOut, false);
        assert_eq!(slim.dropped, 4);
        assert_eq!(slim.indices, vec![0, 1, 2, 2, 1, 3]);
        assert_eq!(slim.positions.len(), 4);
        assert_eq!(slim.positions[3], [3.0, 0.0, 0.0]);
    }

    #[test]
    fn a_sheet_seen_from_both_sides_has_its_front_where_its_normals_look() {
        let mut mesh = MeshBuffer::default();
        let square = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
        let corners = square.map(|at| mesh.vertex(at, -Vec3::Z, Vec2::ZERO, WHITE));
        // Drawn to be seen from +z, lit as if it looked to −z.
        mesh.face(corners[0], corners[1], corners[2]);
        let as_it_is = slim(&mesh, 1.0, Tangents::LeftOut, false);
        let turned = slim(&mesh, 1.0, Tangents::LeftOut, true);
        let front = |slim: &Slim| {
            let [a, b, c] =
                [0, 1, 2].map(|at| Vec3::from(slim.positions[slim.indices[at] as usize]));
            (b - a).cross(c - a).z
        };
        assert!(front(&as_it_is) > 0.0 && front(&turned) < 0.0);
        assert_eq!(turned.normals[0], [0.0, 0.0, -1.0]);
    }
}
