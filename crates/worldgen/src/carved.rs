//! Figures carved out of a block: a shape is told as lumps and limbs that
//! melt into each other (how far a point is from the stone, less than
//! nothing inside it), and its skin is laid where that distance is nothing.
//!
//! A worn stone has no edges: seen from the street, a few soft volumes read
//! better than any number of cylinders. The skin is made cell by cell, one
//! corner in each cell the surface goes through (what is called a surface
//! net), so its triangles are as many as its area divided by the cell.

use glam::Vec3;
use rimini_domain::math::to_world;

use crate::mesh::{MeshBuffer, Tint, shade};

/// A piece of a figure, in the figure's own measures.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Volume {
    /// An egg: its middle and how far it reaches along each axis.
    Egg(Vec3, Vec3),
    /// A limb: its two ends and how thick it is at each.
    Limb(Vec3, Vec3, f32, f32),
}

impl Volume {
    /// The same, so many times as large.
    pub(crate) fn scaled(self, by: f32) -> Self {
        match self {
            Self::Egg(middle, radii) => Self::Egg(middle * by, radii * by),
            Self::Limb(from, to, thick, thin) => {
                Self::Limb(from * by, to * by, thick * by, thin * by)
            }
        }
    }

    /// How far a point is from it, about: exact at its skin.
    fn distance(self, point: Vec3) -> f32 {
        match self {
            Self::Egg(middle, radii) => {
                let from = point - middle;
                let (near, far) = ((from / radii).length(), (from / (radii * radii)).length());
                if far < 1e-6 {
                    -radii.min_element()
                } else {
                    near * (near - 1.0) / far
                }
            }
            Self::Limb(from, to, thick, thin) => {
                let along = to - from;
                let share = ((point - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                (point - from - along * share).length() - (thick + (thin - thick) * share)
            }
        }
    }

    /// The box it is in.
    fn reach(self) -> (Vec3, Vec3) {
        match self {
            Self::Egg(middle, radii) => (middle - radii, middle + radii),
            Self::Limb(from, to, thick, thin) => {
                ((from - thick).min(to - thin), (from + thick).max(to + thin))
            }
        }
    }
}

/// How far a point is from a figure made of volumes that melt into each
/// other where they are nearer than `melt`.
fn distance(volumes: &[Volume], melt: f32, point: Vec3) -> f32 {
    volumes.iter().fold(f32::INFINITY, |near, volume| {
        let other = volume.distance(point);
        let both = (melt - (near - other).abs()).max(0.0) / melt;
        near.min(other) - both * both * melt * 0.25
    })
}

/// Where a figure is put: the point of the world its own origin is at, and
/// the three directions (unit, square to each other) its measures go in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stand {
    pub(crate) at: Vec3,
    pub(crate) axes: [Vec3; 3],
}

impl Stand {
    fn way(&self, own: Vec3) -> Vec3 {
        self.axes[0] * own.x + self.axes[1] * own.y + self.axes[2] * own.z
    }
}

/// Lays the skin of a figure, in cells of side `cell`, standing on the level
/// of its origin: what is below is cut off.
pub(crate) fn figure(
    mesh: &mut MeshBuffer,
    volumes: &[Volume],
    (melt, cell): (f32, f32),
    stand: &Stand,
    (tile, tint): (f32, Tint),
) {
    let Some((low, high)) = volumes
        .iter()
        .map(|volume| volume.reach())
        .reduce(|one, other| (one.0.min(other.0), one.1.max(other.1)))
    else {
        return;
    };
    let margin = cell + melt * 0.25;
    // The floor is a face like the others: a hair above it the figure ends.
    let field = |point: Vec3| distance(volumes, melt, point).max(-point.y);
    let origin = Vec3::new(low.x - margin, -cell * 0.5, low.z - margin);
    let size = (high + margin - origin) / cell;
    let count = [size.x, size.y, size.z].map(|cells| (cells.ceil().clamp(1.0, 400.0)) as usize + 1);
    let index = |[x, y, z]: [usize; 3]| (z * count[1] + y) * count[0] + x;
    let corner = |[x, y, z]: [usize; 3]| origin + Vec3::new(x as f32, y as f32, z as f32) * cell;
    let mut values = Vec::with_capacity(count[0] * count[1] * count[2]);
    for z in 0..count[2] {
        for y in 0..count[1] {
            for x in 0..count[0] {
                values.push(field(corner([x, y, z])));
            }
        }
    }
    // A corner of the skin in every cell it goes through: in the middle of
    // where it cuts the sides of the cell.
    let mut skin: Vec<Option<u32>> = vec![None; values.len()];
    let slope = |point: Vec3| {
        let hair = cell * 0.25;
        let along = |way: Vec3| field(point + way * hair) - field(point - way * hair);
        Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z)).normalize_or(Vec3::Y)
    };
    let cells = |axis: usize| 0..count[axis] - 1;
    for z in cells(2) {
        for y in cells(1) {
            for x in cells(0) {
                let Some(point) = crossed([x, y, z], &values, &index, &corner) else {
                    continue;
                };
                // The lowest corners are on the ground, whatever else the
                // surface does in their cell.
                let level = if y == 0 { 0.0 } else { point.y.max(0.0) };
                let point = Vec3::new(point.x, level, point.z);
                let normal = slope(point);
                // Lit from above, and darker in the folds near the ground.
                let light = 0.8 + 0.2 * (normal.y * 0.5 + 0.5);
                let uv =
                    glam::Vec2::new(point.x + point.z * 0.5, -(point.y + point.z * 0.5)) / tile;
                let vertex = mesh.vertex(
                    stand.at + stand.way(point),
                    stand.way(normal),
                    uv,
                    shade(tint, light),
                );
                skin[index([x, y, z])] = Some(vertex);
            }
        }
    }
    // A face across every side of the lattice the surface cuts: between the
    // four cells around it.
    for z in 1..count[2] - 1 {
        for y in 1..count[1] - 1 {
            for x in 1..count[0] - 1 {
                for axis in 0..3 {
                    let here = [x, y, z];
                    let mut next = here;
                    next[axis] += 1;
                    let (a, b) = (values[index(here)], values[index(next)]);
                    if (a < 0.0) == (b < 0.0) {
                        continue;
                    }
                    let (one, two) = ((axis + 1) % 3, (axis + 2) % 3);
                    let back = |first: usize, second: usize| {
                        let mut cell = here;
                        cell[one] -= first;
                        cell[two] -= second;
                        skin[index(cell)]
                    };
                    let around = (back(0, 0), back(1, 0), back(1, 1), back(0, 1));
                    let (Some(p), Some(q), Some(r), Some(s)) = around else {
                        continue;
                    };
                    // Seen from the side where there is no stone.
                    if a < 0.0 {
                        mesh.face(p, q, r);
                        mesh.face(p, r, s);
                    } else {
                        mesh.face(p, r, q);
                        mesh.face(p, s, r);
                    }
                }
            }
        }
    }
}

/// The middle of the points where the surface cuts the sides of a cell;
/// nothing, where it does not go through it.
fn crossed(
    cell: [usize; 3],
    values: &[f32],
    index: &dyn Fn([usize; 3]) -> usize,
    corner: &dyn Fn([usize; 3]) -> Vec3,
) -> Option<Vec3> {
    let (mut sum, mut cuts) = (Vec3::ZERO, 0.0);
    for axis in 0..3 {
        for side in 0..4_usize {
            let mut from = cell;
            from[(axis + 1) % 3] += side & 1;
            from[(axis + 2) % 3] += side >> 1;
            let mut to = from;
            to[axis] += 1;
            let (a, b) = (values[index(from)], values[index(to)]);
            if (a < 0.0) != (b < 0.0) {
                sum += corner(from).lerp(corner(to), a / (a - b));
                cuts += 1.0;
            }
        }
    }
    (cuts > 0.0).then(|| sum / cuts)
}

/// A lion sitting up, one metre tall, looking along `x`: chest and mane,
/// a back that slopes to its haunches, its forelegs straight before it. A
/// beast as the stone-cutters of the Middle Ages made hundreds, no copy of
/// one of them.
pub(crate) fn sitting_lion() -> Vec<Volume> {
    let at = Vec3::new;
    let mut lion = vec![
        // The rump, the back, the chest under its mane.
        Volume::Egg(at(-0.27, 0.24, 0.0), at(0.2, 0.24, 0.17)),
        Volume::Limb(at(-0.22, 0.34, 0.0), at(0.05, 0.62, 0.0), 0.17, 0.18),
        Volume::Egg(at(0.09, 0.55, 0.0), at(0.17, 0.26, 0.2)),
        // The mane around the head, the head, the muzzle and the jaw.
        Volume::Egg(at(0.03, 0.78, 0.0), at(0.18, 0.21, 0.21)),
        Volume::Egg(at(0.15, 0.85, 0.0), at(0.12, 0.125, 0.13)),
        Volume::Egg(at(0.25, 0.835, 0.0), at(0.09, 0.055, 0.085)),
        Volume::Egg(at(0.21, 0.73, 0.0), at(0.09, 0.032, 0.07)),
        // The tail, along the ground round one side.
        Volume::Limb(at(-0.42, 0.06, 0.02), at(-0.33, 0.04, 0.2), 0.04, 0.03),
        Volume::Limb(at(-0.33, 0.04, 0.2), at(-0.1, 0.04, 0.23), 0.03, 0.04),
    ];
    for side in [-1.0, 1.0] {
        lion.extend([
            // Haunch and hind paw; shoulder, foreleg and its paw; ear.
            Volume::Egg(at(-0.2, 0.2, 0.13 * side), at(0.2, 0.2, 0.08)),
            Volume::Egg(at(0.02, 0.045, 0.16 * side), at(0.13, 0.05, 0.055)),
            Volume::Limb(
                at(0.12, 0.48, 0.11 * side),
                at(0.17, 0.05, 0.11 * side),
                0.08,
                0.05,
            ),
            Volume::Egg(at(0.23, 0.04, 0.11 * side), at(0.08, 0.045, 0.055)),
            Volume::Egg(at(0.06, 0.955, 0.13 * side), at(0.035, 0.045, 0.035)),
        ]);
    }
    lion
}

/// The way a figure looks that stands at a point of the plan: along
/// `towards` (east, north), upright.
pub(crate) fn upright(at: Vec3, towards: glam::Vec2) -> Stand {
    let ahead = to_world(towards.normalize_or(glam::Vec2::X), 0.0);
    Stand {
        at,
        axes: [ahead, Vec3::Y, ahead.cross(Vec3::Y)],
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::turned::tests::wound_like_its_normals;

    fn carved(volumes: &[Volume], cell: f32, towards: Vec2) -> MeshBuffer {
        let mut mesh = MeshBuffer::default();
        let stand = upright(Vec3::new(10.0, 2.0, -5.0), towards);
        figure(&mut mesh, volumes, (0.06, cell), &stand, (1.0, [1.0; 4]));
        mesh
    }

    #[test]
    fn a_ball_is_carved_as_a_ball_closed_all_round_and_cut_by_the_floor() {
        let ball = [Volume::Egg(Vec3::new(0.0, 0.7, 0.0), Vec3::splat(0.5))];
        let mesh = carved(&ball, 0.08, Vec2::X);
        for (position, normal) in mesh.positions.iter().zip(&mesh.normals) {
            let from = Vec3::from_array(*position) - Vec3::new(10.0, 2.7, -5.0);
            assert!((from.length() - 0.5).abs() < 0.02, "{from}");
            assert!(from.normalize().dot(Vec3::from_array(*normal)) > 0.98);
        }
        assert!(wound_like_its_normals(&mesh));
        // Every side of a triangle is a side of another one: no holes.
        let mut sides = std::collections::BTreeMap::new();
        for [a, b, c] in mesh.indices.as_chunks::<3>().0 {
            for (from, to) in [(a, b), (b, c), (c, a)] {
                *sides.entry((*from, *to)).or_insert(0) += 1;
                *sides.entry((*to, *from)).or_insert(0) -= 1;
            }
        }
        assert!(sides.values().all(|count| *count == 0));
        // Half under the floor, it stands on it.
        let sunk = [Volume::Egg(Vec3::ZERO, Vec3::splat(0.5))];
        let mesh = carved(&sunk, 0.08, Vec2::X);
        let low = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        assert!((low - 2.0).abs() < 1e-5, "{low}");
    }

    #[test]
    fn a_lion_sits_a_metre_tall_looking_where_it_is_told_and_is_soon_drawn() {
        let north = carved(&sitting_lion(), 0.05, Vec2::Y);
        assert_eq!(north, carved(&sitting_lion(), 0.05, Vec2::Y));
        assert!(
            (600..2600).contains(&north.triangle_count()),
            "{}",
            north.triangle_count()
        );
        assert!(wound_like_its_normals(&north));
        let reach = |mesh: &MeshBuffer, axis: usize| {
            let along = mesh.positions.iter().map(|p| p[axis]);
            along.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            })
        };
        let (low, high) = reach(&north, 1);
        assert!(
            (low - 2.0).abs() < 1e-4 && (0.95..1.05).contains(&(high - low)),
            "{low} {high}"
        );
        // Longer than wide; its head on the side it looks to (north is -z).
        let (east, south) = (reach(&north, 0), reach(&north, 2));
        assert!(south.1 - south.0 > (east.1 - east.0) * 1.5);
        let head = north.positions.iter().filter(|p| p[1] > 2.75);
        let middle = head.clone().map(|p| p[2]).sum::<f32>() / head.count() as f32;
        assert!(middle < -5.0, "{middle}");
    }
}
