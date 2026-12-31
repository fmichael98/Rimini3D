//! The heads that look out of the shields of a gate: nobody's portrait, but
//! gods all the same, with curls, a brow, a beard, worn down by two thousand
//! years of rain. Each is one relief: how far the marble stands out at every
//! point of the disc, so that nothing on it is a ball stuck on another.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};

use rimini_domain::math::{atan2, sin_cos};

use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::Frame;

/// Points across and up a relief.
const GRID: (usize, usize) = (72, 72);
/// Where the relief ends, in parts of the radius of the shield: inside its rim.
const EDGE: f32 = 0.7;
/// How far to the right the face looks.
const TURNED: f32 = 0.01;

/// A mass of the head, half of an egg: where its middle is on the disc, its
/// half sizes, how far it stands out.
struct Mass {
    at: Vec2,
    half: Vec2,
    out: f32,
}

impl Mass {
    const fn new(at: (f32, f32), half: (f32, f32), out: f32) -> Self {
        Self {
            at: Vec2::new(at.0, at.1),
            half: Vec2::new(half.0, half.1),
            out,
        }
    }

    /// How far it stands out at a point; under the disc outside it.
    fn height(&self, point: Vec2) -> f32 {
        let from = (point - self.at) / self.half;
        let inside = 1.0 - from.length_squared();
        if inside > 0.0 {
            self.out * inside.sqrt()
        } else {
            self.out * inside.max(-1.0) * 0.5
        }
    }
}

const SHOULDERS: Mass = Mass::new((0.0, -0.8), (0.66, 0.36), 0.2);
const NECK: Mass = Mass::new((TURNED, -0.42), (0.235, 0.42), 0.23);
const FACE: Mass = Mass::new((TURNED, 0.03), (0.27, 0.4), 0.44);
const HAIR: Mass = Mass::new((0.0, 0.13), (0.4, 0.45), 0.33);
const BEARD: Mass = Mass::new((TURNED, -0.23), (0.255, 0.29), 0.4);

/// The larger of two heights, with the edge between them rounded.
fn joined(a: f32, b: f32, round: f32) -> f32 {
    let share = (0.5 + 0.5 * (a - b) / round).clamp(0.0, 1.0);
    b + (a - b) * share + round * share * (1.0 - share)
}

/// A bump around a point: one in its middle, nothing far from it.
fn bump(point: Vec2, at: (f32, f32), half: (f32, f32)) -> f32 {
    let from = (point - Vec2::new(at.0, at.1)) / Vec2::new(half.0, half.1);
    (1.0 - from.length_squared() * 0.5).clamp(0.0, 1.0).powi(3)
}

fn wave(turn: f32) -> f32 {
    sin_cos(turn).0
}

/// A number between nothing and one for a curl.
fn dice(column: i32, row: i32, which: i32) -> f32 {
    let mixed = column.wrapping_mul(73_856_093)
        ^ row.wrapping_mul(19_349_663)
        ^ (which + 7).wrapping_mul(83_492_791);
    let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
    ((mixed ^ (mixed >> 16)) & 1023) as f32 / 1023.0
}

/// Curls: round like snails, one beside the other, none where a rule would
/// put it. `high` says how much longer than wide they are.
fn curls(point: Vec2, size: f32, high: f32, which: i32) -> f32 {
    let place = Vec2::new(point.x / size, point.y / (size * high));
    let cell = place.floor();
    let (mut near, mut from, mut turned) = (f32::INFINITY, Vec2::ZERO, 0.0);
    for column in -1..=1 {
        for row in -1..=1 {
            let (column, row) = (cell.x as i32 + column, cell.y as i32 + row);
            let odd = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let middle = Vec2::new(
                column as f32 + 0.25 + 0.5 * dice(column, row, which) + odd,
                row as f32 + 0.25 + 0.5 * dice(column, row, which + 1),
            );
            let far = place.distance(middle);
            if far < near {
                (near, from) = (far, place - middle);
                turned = dice(column, row, which + 2);
            }
        }
    }
    let dome = (1.0 - (near / 0.78) * (near / 0.78)).max(0.0).sqrt();
    let way = if turned > 0.5 { 1.0 } else { -1.0 };
    let groove = wave(way * atan2(from.y, from.x) + near * 13.0 + turned * TAU);
    dome * (0.82 + 0.18 * groove)
}

/// A face: brow, eyes in their sockets, a nose, a mouth, a chin.
fn features(point: Vec2) -> f32 {
    let mut skin = FACE.height(point);
    skin += 0.045 * bump(point, (TURNED, 0.2), (0.24, 0.045));
    for side in [-1.0, 1.0] {
        let eye = TURNED + side * 0.108;
        skin -= 0.1 * bump(point, (eye, 0.115), (0.075, 0.045));
        skin += 0.055 * bump(point, (eye, 0.108), (0.042, 0.022));
        skin += 0.03 * bump(point, (TURNED + side * 0.14, -0.03), (0.07, 0.08));
    }
    skin += 0.12 * bump(point, (TURNED, 0.06), (0.036, 0.12));
    skin += 0.05 * bump(point, (TURNED, -0.02), (0.058, 0.03));
    skin -= 0.05 * bump(point, (TURNED, -0.115), (0.085, 0.012));
    skin += 0.03 * bump(point, (TURNED, -0.095), (0.06, 0.014));
    skin += 0.03 * bump(point, (TURNED, -0.14), (0.05, 0.016));
    skin + 0.035 * bump(point, (TURNED, -0.24), (0.08, 0.06))
}

/// How far the marble stands out at a point of the disc, in parts of the
/// radius of the shield.
fn relief(point: Vec2, bearded: bool) -> f32 {
    let mut out = joined(SHOULDERS.height(point), NECK.height(point), 0.08);
    // The folds of a cloak on the shoulders.
    let folds = wave(point.x * 22.0 + point.y * 14.0 + 2.0 * wave(point.y * 9.0));
    out += 0.02 * folds * ((-0.45 - point.y) * 8.0).clamp(0.0, 1.0);
    out = joined(out, features(point), 0.02);
    // The hair around the face, and none on it.
    let cap = HAIR.height(point);
    let face = (point - Vec2::new(TURNED, -0.02)) / Vec2::new(0.235, 0.335);
    let bare = ((1.0 - face.length_squared()) * 1.6).clamp(0.0, 1.0);
    let rooted = |mass: f32| (1.0 + mass * 9.0).clamp(0.0, 1.0);
    let hair = cap + 0.085 * curls(point, 0.135, 1.1, 3) * rooted(cap) - 0.5 * bare;
    out = joined(out, hair, 0.025);
    if bearded {
        let mass = BEARD.height(point);
        let lips = bump(point, (TURNED, -0.118), (0.075, 0.026));
        // It climbs along the cheeks and leaves them and the mouth free.
        let cheeks = ((point.y + 0.02) * 9.0).clamp(0.0, 1.0)
            * ((0.215 - (point.x - TURNED).abs()) * 12.0).clamp(0.0, 1.0);
        let curly = mass + 0.07 * curls(point, 0.105, 1.35, 9) * rooted(mass);
        out = joined(out, curly - 0.5 * cheeks - 0.13 * lips, 0.02);
    }
    // The rain took the sharpest of it.
    let worn = 0.006 * wave(point.x * 41.0 + 1.0) * wave(point.y * 37.0);
    (out + worn * (out * 8.0).clamp(0.0, 1.0)).max(0.0)
}

/// Carves a head in a shield: `middle` is the bottom of the disc, `radius`
/// that of the whole shield; the frame looks along the wall, -z out of it.
pub(super) fn head(
    mesh: &mut MeshBuffer,
    frame: &Frame,
    (middle, radius): (Vec3, f32),
    bearded: bool,
    (tile, tint): (f32, Tint),
) {
    let out = -frame.z;
    let place = |part: Vec3| (frame.x * part.x + Vec3::Y * part.y + out * part.z) * radius;
    // A square grid bent into the round: no corner of it leaves the disc.
    let at = |column: usize, row: usize| {
        let square = Vec2::new(
            column as f32 / GRID.0 as f32 * 2.0 - 1.0,
            row as f32 / GRID.1 as f32 * 2.0 - 1.0,
        );
        Vec2::new(
            square.x * (1.0 - square.y * square.y * 0.5).sqrt(),
            square.y * (1.0 - square.x * square.x * 0.5).sqrt(),
        ) * EDGE
    };
    let height = |point: Vec2| {
        // Down onto the disc at its edge.
        let inside = ((EDGE - point.length()) / 0.03).clamp(0.0, 1.0);
        relief(point, bearded) * inside
    };
    let count = (GRID.0 + 1) * (GRID.1 + 1);
    let number = |column: usize, row: usize| row * (GRID.0 + 1) + column;
    let plan: Vec<Vec2> = (0..count)
        .map(|index| at(index % (GRID.0 + 1), index / (GRID.0 + 1)))
        .collect();
    let points: Vec<Vec3> = plan.iter().map(|p| p.extend(height(*p))).collect();
    let mut faces = Vec::with_capacity(GRID.0 * GRID.1 * 2);
    for row in 0..GRID.1 {
        for column in 0..GRID.0 {
            let (a, b) = (number(column, row), number(column + 1, row));
            let (c, d) = (number(column + 1, row + 1), number(column, row + 1));
            faces.extend([[a, b, c], [a, c, d]]);
        }
    }
    // Every corner looks where the faces around it do together.
    let mut looks = vec![Vec3::ZERO; count];
    for face in &faces {
        let [a, b, c] = face.map(|index| points[index]);
        let across = (b - a).cross(c - a);
        for index in face {
            looks[*index] += across;
        }
    }
    let numbers: Vec<u32> = points
        .iter()
        .zip(&plan)
        .zip(&looks)
        .map(|((point, flat), look)| {
            /// How far around a point one looks for what stands out more.
            const AROUND: f32 = 0.05;
            // What lies deeper than what is around it is in the shade, and
            // the soot stays there.
            let around = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
                .map(|way| height(*flat + way * AROUND))
                .iter()
                .sum::<f32>()
                * 0.25;
            let ground = if point.z < 0.004 { 0.6 } else { 1.0 };
            let light = (0.94 + (point.z - around) * 5.0).clamp(0.42, 1.12) * ground;
            mesh.vertex_along(
                middle + place(*point),
                (place(*look), frame.x),
                Vec2::new(flat.x, -flat.y) * radius / tile,
                shade(tint, light),
            )
        })
        .collect();
    for [a, b, c] in faces {
        mesh.face(numbers[a], numbers[b], numbers[c]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_looks_out_of_the_wall_and_stays_in_its_shield() {
        let frame = Frame::new(Vec2::ZERO, Vec2::X);
        for bearded in [false, true] {
            let mut mesh = MeshBuffer::default();
            let shield = (Vec3::new(0.0, 5.0, 0.0), 0.6);
            head(&mut mesh, &frame, shield, bearded, (2.4, [1.0; 4]));
            assert!(mesh.triangle_count() < 11_000, "{}", mesh.triangle_count());
            let mut folded = 0;
            for third in mesh.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[third[at] as usize]));
                let normal = (b - a).cross(c - a);
                let stored = Vec3::from_array(mesh.normals[third[1] as usize]);
                // In the grooves of the curls a corner looks between two
                // faces.
                let agree = normal.normalize_or(stored).dot(stored);
                folded += usize::from(normal.length() > 1e-6 && agree < 0.0);
            }
            assert!(folded * 50 < mesh.triangle_count(), "{folded}");
            for point in &mesh.positions {
                let from = (Vec3::from_array(*point) - shield.0) / shield.1;
                assert!(from.truncate().length() < 0.76, "{from}");
                assert!(from.dot(-frame.z) > -1e-3, "{from}");
            }
        }
    }
}
