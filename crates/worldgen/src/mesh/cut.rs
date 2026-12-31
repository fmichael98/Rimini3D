//! A hole in what is already drawn: the faces over a part of the plan go,
//! those across its edge are cut along it.

use glam::{Vec2, Vec3, Vec4};

use super::MeshBuffer;

/// A corner of a face with all it carries.
#[derive(Debug, Clone, Copy)]
struct Corner {
    position: Vec3,
    normal: [f32; 3],
    uv: Vec2,
    tangent: [f32; 4],
    colour: Vec4,
}

impl Corner {
    fn of(mesh: &MeshBuffer, index: u32) -> Option<Self> {
        let index = index as usize;
        Some(Self {
            position: Vec3::from_array(*mesh.positions.get(index)?),
            normal: *mesh.normals.get(index)?,
            uv: Vec2::from_array(*mesh.uvs.get(index)?),
            tangent: *mesh.tangents.get(index)?,
            colour: Vec4::from_array(*mesh.colours.get(index)?),
        })
    }

    fn plan(&self) -> Vec2 {
        Vec2::new(self.position.x, -self.position.z)
    }

    /// The point a share of the way to another corner of the same face.
    fn towards(&self, other: &Self, share: f32) -> Self {
        Self {
            position: self.position.lerp(other.position, share),
            uv: self.uv.lerp(other.uv, share),
            colour: self.colour.lerp(other.colour, share),
            ..*self
        }
    }
}

/// A face cut along a line: what is on the left of who looks from `from` to
/// `to`, and what is on the right.
fn split(face: &[Corner], from: Vec2, to: Vec2) -> [Vec<Corner>; 2] {
    let side = |corner: &Corner| (to - from).perp_dot(corner.plan() - from);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (index, corner) in face.iter().enumerate() {
        let next = &face[(index + 1) % face.len()];
        let (here, there) = (side(corner), side(next));
        if here >= 0.0 {
            left.push(*corner);
        }
        if here <= 0.0 {
            right.push(*corner);
        }
        if here * there < 0.0 {
            let crossing = corner.towards(next, here / (here - there));
            left.push(crossing);
            right.push(crossing);
        }
    }
    [left, right]
}

/// Cuts a hole with four corners, counter-clockwise on the plan, in the
/// faces of a buffer from an index on.
pub(super) fn cut(mesh: &mut MeshBuffer, from: usize, hole: &[Vec2; 4]) {
    if from >= mesh.indices.len() {
        return;
    }
    let faces = mesh.indices.split_off(from);
    for indices in faces.as_chunks::<3>().0 {
        let [Some(a), Some(b), Some(c)] = indices.map(|index| Corner::of(mesh, index)) else {
            continue;
        };
        let mut inside = vec![a, b, c];
        let mut kept = Vec::new();
        for (index, start) in hole.iter().enumerate() {
            let [within, beyond] = split(&inside, *start, hole[(index + 1) % hole.len()]);
            if beyond.len() > 2 {
                kept.push(beyond);
            }
            inside = within;
            if inside.len() < 3 {
                break;
            }
        }
        if inside.len() < 3 {
            // Nothing of it is in the hole: it stays as it was.
            mesh.indices.extend(indices);
            continue;
        }
        for piece in kept {
            let first = mesh.positions.len() as u32;
            for corner in &piece {
                mesh.positions.push(corner.position.to_array());
                mesh.normals.push(corner.normal);
                mesh.uvs.push(corner.uv.to_array());
                mesh.tangents.push(corner.tangent);
                mesh.colours.push(corner.colour.to_array());
            }
            for third in 2..piece.len() as u32 {
                mesh.indices
                    .extend([first, first + third - 1, first + third]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::PLAIN;

    /// Area on the plan of all the faces, and of those over a point.
    fn covered(mesh: &MeshBuffer, over: Vec2) -> (f32, usize) {
        let (mut area, mut found) = (0.0, 0);
        for indices in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = indices.map(|index| {
                let [x, _, south] = mesh.positions[index as usize];
                Vec2::new(x, -south)
            });
            area += (b - a).perp_dot(c - a) * 0.5;
            let inside = [(a, b), (b, c), (c, a)]
                .iter()
                .all(|(from, to)| (*to - *from).perp_dot(over - *from) >= 0.0);
            found += usize::from(inside);
        }
        (area, found)
    }

    #[test]
    fn a_hole_takes_away_what_is_over_it_and_nothing_else() {
        // A slope of 10 x 6 m that rises by a third towards the north.
        let mut mesh = MeshBuffer::default();
        let slope = |x: f32, y: f32| Vec3::new(x, y / 3.0, -y);
        let corners = [
            slope(0.0, 0.0),
            slope(10.0, 0.0),
            slope(10.0, 6.0),
            slope(0.0, 6.0),
        ];
        mesh.quad(corners, corners.map(|p| Vec2::new(p.x, p.z)), PLAIN);
        let before = mesh.clone();
        let hole = [(4.0, 2.0), (7.0, 2.0), (7.0, 4.0), (4.0, 4.0)].map(|(x, y)| Vec2::new(x, y));
        cut(&mut mesh, 0, &hole);
        let (area, over) = covered(&mesh, Vec2::new(5.5, 3.0));
        assert!((area - (60.0 - 6.0)).abs() < 1e-3, "{area}");
        assert_eq!(over, 0);
        assert_eq!(covered(&mesh, Vec2::new(2.0, 3.0)).1, 1);
        // Every corner is still on the slope, with the texture it had there.
        for (position, uv) in mesh.positions.iter().zip(&mesh.uvs) {
            assert!((position[1] + position[2] / 3.0).abs() < 1e-4);
            assert!((position[0] - uv[0]).abs() < 1e-4 && (position[2] - uv[1]).abs() < 1e-4);
        }
        // What was drawn before the mark is not touched, nor what is far.
        let mut late = before.clone();
        cut(&mut late, before.indices.len(), &hole);
        assert_eq!(late, before);
        let mut far = before.clone();
        cut(&mut far, 0, &hole.map(|corner| corner + Vec2::X * 20.0));
        assert_eq!(far, before);
    }
}
