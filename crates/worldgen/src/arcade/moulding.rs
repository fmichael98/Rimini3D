//! Mouldings: a profile drawn once and run along a path, the way a mason
//! runs a template along a cornice. The path turns its corners with a
//! mitre and its two ends are closed, so a moulding is a solid from
//! wherever one looks at it.
//!
//! A profile is a list of points (how far out of the path, how high),
//! which the wall closes from the last back to the first.

use glam::{Vec2, Vec3};

use crate::mesh::{MeshBuffer, Surface, Tint};
use crate::monuments::{Frame, facing};

/// The plane a moulding runs in: `a` and `b` span it, and a profile rises
/// along `c`. What is out of a path is on the right of who walks it with
/// `a` to the right and `b` ahead.
pub(crate) struct Bed {
    origin: Vec3,
    a: Vec3,
    b: Vec3,
    c: Vec3,
}

impl Bed {
    /// A level bed at `height`: paths are drawn on the plan of the front
    /// (along it, into the building) and profiles rise upwards.
    pub(crate) fn level(frame: &Frame, height: f32) -> Self {
        Self {
            origin: frame.at(0.0, height, 0.0),
            a: frame.x,
            b: frame.z,
            c: Vec3::Y,
        }
    }

    /// An upright bed, `depth` behind the face: paths are drawn on the
    /// elevation (along the front, up) and profiles rise out of the wall.
    pub(crate) fn upright(frame: &Frame, depth: f32) -> Self {
        Self {
            origin: frame.at(0.0, 0.0, depth),
            a: frame.x,
            b: Vec3::Y,
            c: -frame.z,
        }
    }

    fn at(&self, plan: Vec2, rise: f32) -> Vec3 {
        self.origin + self.a * plan.x + self.b * plan.y + self.c * rise
    }

    fn lay(&self, way: Vec2) -> Vec3 {
        self.a * way.x + self.b * way.y
    }
}

/// What is out of a path that goes `along`: its right.
fn right_of(along: Vec2) -> Vec2 {
    Vec2::new(along.y, -along.x)
}

/// Twice the area of a closed outline, positive when it turns anticlockwise.
fn turning(outline: &[(f32, f32)]) -> f32 {
    let count = outline.len();
    (0..count)
        .map(|at| {
            let ((x0, y0), (x1, y1)) = (outline[at], outline[(at + 1) % count]);
            x0 * y1 - x1 * y0
        })
        .sum()
}

/// A closed outline cut into triangles, ear by ear: indices into it.
pub(crate) fn ears(outline: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let way = if turning(outline) < 0.0 { -1.0 } else { 1.0 };
    let point = |at: usize| Vec2::new(outline[at].0, outline[at].1);
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a) * way;
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut cut = Vec::new();
    while left.len() > 3 {
        let count = left.len();
        let ear = (0..count).find(|&at| {
            let (before, tip, after) = (
                point(left[(at + count - 1) % count]),
                point(left[at]),
                point(left[(at + 1) % count]),
            );
            // A corner that sticks out, with no other point of the outline in it
            // or on its edge (an ear cut through such a point pinches the rest).
            turn(before, tip, after) > 1e-9
                && !left.iter().any(|&other| {
                    let other = point(other);
                    other != before
                        && other != tip
                        && other != after
                        && turn(before, tip, other) >= -1e-9
                        && turn(tip, after, other) >= -1e-9
                        && turn(after, before, other) >= -1e-9
                })
        });
        // An outline with no ear left is flat: what remains has no area.
        let Some(at) = ear else {
            return cut;
        };
        cut.push([
            left[(at + count - 1) % count],
            left[at],
            left[(at + 1) % count],
        ]);
        left.remove(at);
    }
    if let [a, b, c] = left[..] {
        cut.push([a, b, c]);
    }
    cut
}

/// Runs `profile` along `path` on `bed`. A `closed` path comes back to its
/// start; an open one is closed at both ends by the profile itself.
pub(crate) fn sweep(
    mesh: &mut MeshBuffer,
    bed: &Bed,
    path: &[(f32, f32)],
    profile: &[(f32, f32)],
    closed: bool,
    tint: Tint,
) {
    sweep_between(mesh, bed, path, (None, None), profile, closed, tint);
}

/// Where a moulding comes from before the start of its path, and where it
/// goes on to after its end, when it does: there it is cut with a mitre, to
/// meet the one that runs along the next wall.
pub(crate) type Leads = (Option<(f32, f32)>, Option<(f32, f32)>);

/// The same, along a path that goes on beyond its ends: see [`Leads`].
pub(crate) fn sweep_between(
    mesh: &mut MeshBuffer,
    bed: &Bed,
    path: &[(f32, f32)],
    leads: Leads,
    profile: &[(f32, f32)],
    closed: bool,
    tint: Tint,
) {
    let count = path.len();
    if count < 2 || profile.len() < 2 {
        return;
    }
    let point = |at: usize| Vec2::new(path[at % count].0, path[at % count].1);
    let stretches = if closed { count } else { count - 1 };
    let out: Vec<Vec2> = (0..stretches)
        .map(|at| right_of((point(at + 1) - point(at)).normalize_or(Vec2::X)))
        .collect();
    let from = |lead: Option<(f32, f32)>| lead.map(|(a, b)| Vec2::new(a, b));
    let coming = from(leads.0).map(|lead| right_of((point(0) - lead).normalize_or(Vec2::X)));
    let going = from(leads.1).map(|lead| right_of((lead - point(count - 1)).normalize_or(Vec2::X)));
    // At every corner the profile lies on the bisector, stretched to keep its reach.
    let mitre = |at: usize| {
        let (before, after) = if closed {
            (out[(at + stretches - 1) % stretches], out[at % stretches])
        } else if at == 0 {
            (coming.unwrap_or(out[0]), out[0])
        } else if at == stretches {
            (out[stretches - 1], going.unwrap_or(out[stretches - 1]))
        } else {
            (out[at - 1], out[at])
        };
        let fold = 1.0 + before.dot(after);
        if fold < 0.1 {
            after
        } else {
            (before + after) / fold
        }
    };
    let section = |at: usize| -> Vec<Vec3> {
        let (corner, mitre) = (point(at), mitre(at));
        profile
            .iter()
            .map(|&(reach, rise)| bed.at(corner + mitre * reach, rise))
            .collect()
    };
    // Which side of the profile is stone: the one its outline turns around.
    let way = if turning(profile) < 0.0 { -1.0 } else { 1.0 };
    for (stretch, &outwards) in out.iter().enumerate() {
        let (near, far) = (section(stretch), section(stretch + 1));
        let along = bed
            .lay(point(stretch + 1) - point(stretch))
            .normalize_or(bed.a);
        let outwards = bed.lay(outwards);
        for step in 1..profile.len() {
            let (reach, rise) = (
                profile[step].0 - profile[step - 1].0,
                profile[step].1 - profile[step - 1].1,
            );
            let toward = (outwards * rise - bed.c * reach) * way;
            let corners = [near[step - 1], far[step - 1], far[step], near[step]];
            Frame::panel(mesh, corners, toward, along, tint);
        }
    }
    if closed {
        return;
    }
    let tile = Surface::Stone.tile_metres();
    for (at, stretch, side) in [(0, 0, -1.0), (count - 1, stretches - 1, 1.0)] {
        let corners = section(at);
        let toward = bed.lay(point(stretch + 1) - point(stretch)) * side;
        let across = bed.lay(out[stretch]);
        for [a, b, c] in ears(profile) {
            let ear = [corners[a], corners[b], corners[c]];
            facing(mesh, ear, toward, across, tile, tint);
        }
    }
}

/// A moulding that runs along the wall from `x.0` to `x.1` and turns back
/// into it at both ends, around a body that stands `proud` of the wall at
/// depth `wall`.
pub(crate) fn wrapped(
    mesh: &mut MeshBuffer,
    bed: &Bed,
    x: (f32, f32),
    (wall, proud): (f32, f32),
    profile: &[(f32, f32)],
    tint: Tint,
) {
    let path = [
        (x.0, wall),
        (x.0, wall - proud),
        (x.1, wall - proud),
        (x.1, wall),
    ];
    sweep(mesh, bed, &path, profile, false, tint);
    // The body itself, where the profile starts and where it ends: seen
    // when nothing stands under the moulding, or on it.
    let (Some(first), Some(last)) = (profile.first(), profile.last()) else {
        return;
    };
    let way = if first.1 < last.1 { 1.0 } else { -1.0 };
    for (rise, toward) in [(first.1, -bed.c * way), (last.1, bed.c * way)] {
        let lid = [path[0], path[1], path[2], path[3]].map(|(a, b)| bed.at(Vec2::new(a, b), rise));
        Frame::panel(mesh, lid, toward, bed.a, tint);
    }
}

/// A profile drawn in a square of side one, brought to its `reach` and
/// `height` and lifted to `foot`.
pub(crate) fn scaled(
    unit: &[(f32, f32)],
    reach: f32,
    (foot, height): (f32, f32),
) -> Vec<(f32, f32)> {
    unit.iter()
        .map(|&(out, up)| (out * reach, foot + up * height))
        .collect()
}

/// A cornice: a bed moulding, the soffit of the corona, its face, a cyma on top.
pub(crate) const CORNICE: [(f32, f32); 10] = [
    (0.0, 0.0),
    (0.12, 0.0),
    (0.12, 0.18),
    (0.3, 0.4),
    (0.82, 0.4),
    (0.82, 0.7),
    (0.9, 0.74),
    (1.0, 0.94),
    (1.0, 1.0),
    (0.0, 1.0),
];

/// An entablature: two fasciae of an architrave, then a cornice.
pub(crate) const ENTABLATURE: [(f32, f32); 14] = [
    (0.0, 0.0),
    (0.14, 0.0),
    (0.14, 0.2),
    (0.22, 0.2),
    (0.22, 0.42),
    (0.3, 0.46),
    (0.3, 0.52),
    (0.45, 0.66),
    (0.85, 0.66),
    (0.85, 0.84),
    (0.92, 0.87),
    (1.0, 0.96),
    (1.0, 1.0),
    (0.0, 1.0),
];

/// The cushion an arch springs from, and the capital of a pilaster: a
/// necking, a hollow, an abacus.
pub(crate) const CAPITAL: [(f32, f32); 9] = [
    (0.0, 0.0),
    (0.25, 0.0),
    (0.25, 0.14),
    (0.12, 0.14),
    (0.12, 0.4),
    (0.62, 0.66),
    (1.0, 0.66),
    (1.0, 1.0),
    (0.0, 1.0),
];

/// The foot of a pedestal or of a pilaster: a plinth, a round, a fillet.
pub(crate) const BASE: [(f32, f32); 8] = [
    (0.0, 0.0),
    (1.0, 0.0),
    (1.0, 0.45),
    (0.8, 0.6),
    (0.5, 0.74),
    (0.5, 0.86),
    (0.2, 1.0),
    (0.0, 1.0),
];

/// A plain band with its lower edge cut back: string courses and sills.
pub(crate) const BAND: [(f32, f32); 6] = [
    (0.0, 0.0),
    (0.55, 0.0),
    (1.0, 0.22),
    (1.0, 0.86),
    (0.8, 1.0),
    (0.0, 1.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn square_bed() -> Bed {
        Bed::level(&Frame::new(Vec2::ZERO, Vec2::X), 3.0)
    }

    fn corners(mesh: &MeshBuffer) -> Vec<Vec3> {
        mesh.positions
            .iter()
            .map(|p| Vec3::from_array(*p))
            .collect()
    }

    /// The volume a closed mesh holds: every triangle with the origin.
    fn volume(mesh: &MeshBuffer) -> f32 {
        let at = |index: u32| Vec3::from_array(mesh.positions[index as usize]);
        mesh.indices
            .chunks(3)
            .map(|t| at(t[0]).dot(at(t[1]).cross(at(t[2]))) / 6.0)
            .sum()
    }

    #[test]
    fn an_outline_with_a_notch_is_cut_into_triangles_that_cover_it_once() {
        // An L: a square of two with a square of one cut out of a corner.
        let outline = [
            (0.0, 0.0),
            (2.0, 0.0),
            (2.0, 1.0),
            (1.0, 1.0),
            (1.0, 2.0),
            (0.0, 2.0),
        ];
        for outline in [outline.to_vec(), outline.iter().rev().copied().collect()] {
            let cut = ears(&outline);
            assert_eq!(cut.len(), 4);
            let area: f32 = cut
                .iter()
                .map(|&[a, b, c]| turning(&[outline[a], outline[b], outline[c]]).abs() * 0.5)
                .sum();
            assert!((area - 3.0).abs() < 1e-5, "{area}");
        }
    }

    #[test]
    fn a_straight_moulding_is_a_closed_solid_with_its_two_ends() {
        let mut mesh = MeshBuffer::default();
        // A step 0.2 out and 0.3 high, four metres long, against a wall at z = 0.
        let profile = [(0.0, 0.0), (0.2, 0.0), (0.2, 0.3), (0.0, 0.3)];
        sweep(
            &mut mesh,
            &square_bed(),
            &[(1.0, 0.0), (5.0, 0.0)],
            &profile,
            false,
            [1.0; 4],
        );
        // Three faces along it and two ends; the wall closes the fourth.
        assert_eq!(mesh.triangle_count(), 3 * 2 + 2 * 2);
        let points = corners(&mesh);
        // It stands out of the wall (north is -z: out of a front that looks south is +z).
        assert!(points.iter().all(|p| (-1e-4..=0.2001).contains(&p.z)));
        assert!(points.iter().all(|p| (2.9999..=3.3001).contains(&p.y)));
        // Open only against the wall, which goes through the origin: its
        // other faces hold the whole volume, and all look outwards.
        assert!(
            (volume(&mesh) - 4.0 * 0.3 * 0.2).abs() < 1e-3,
            "{}",
            volume(&mesh)
        );
    }

    #[test]
    fn a_moulding_keeps_its_reach_around_a_corner() {
        let mut mesh = MeshBuffer::default();
        let profile = [(0.0, 0.0), (0.2, 0.0), (0.2, 0.3), (0.0, 0.3)];
        // Out of the wall, along a block one metre proud, and back.
        wrapped(
            &mut mesh,
            &square_bed(),
            (2.0, 4.0),
            (0.0, 1.0),
            &profile,
            [1.0; 4],
        );
        let points = corners(&mesh);
        let reach = |pick: fn(&Vec3) -> f32| points.iter().map(pick).fold(f32::MIN, f32::max);
        // 0.2 beyond the block on its front and on both sides.
        assert!((reach(|p| p.z) - 1.2).abs() < 1e-4);
        assert!((reach(|p| p.x) - 4.2).abs() < 1e-4);
        assert!((reach(|p| -p.x) + 1.8).abs() < 1e-4);
        // Every face looks away from the block.
        let middle = Vec3::new(3.0, 3.15, 0.5);
        for (triangle, normal) in mesh.indices.chunks(3).zip(mesh.normals.chunks(3)) {
            let centre = triangle.iter().map(|&i| points[i as usize]).sum::<Vec3>() / 3.0;
            let normal = Vec3::from_array(normal[0]);
            let level = Vec3::new(centre.x - middle.x, 0.0, centre.z - middle.z);
            assert!(
                normal.dot(level) > -1e-3 || normal.y.abs() > 0.9,
                "{centre} looks {normal}"
            );
        }
    }

    #[test]
    fn a_closed_moulding_goes_round_and_has_no_ends() {
        let mut mesh = MeshBuffer::default();
        let profile = [(0.0, 0.0), (0.1, 0.0), (0.1, 0.2), (0.0, 0.2)];
        // Around a pier, with its outside on the right.
        let pier = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        sweep(&mut mesh, &square_bed(), &pier, &profile, true, [1.0; 4]);
        assert_eq!(mesh.triangle_count(), 4 * 3 * 2);
        let points = corners(&mesh);
        let widest = points.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let narrowest = points.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        assert!((widest - 1.1).abs() < 1e-4 && (narrowest + 0.1).abs() < 1e-4);
    }
}
