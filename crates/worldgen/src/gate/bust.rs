//! The heads that look out of the shields of a gate: nobody's portrait, but
//! a head all the same, with its hair, its neck and its shoulders, worn down
//! by two thousand years of rain.

use core::f32::consts::{FRAC_PI_2, PI};

use glam::{Vec2, Vec3};
use rimini_domain::math::sin_cos;

use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::Frame;

/// The faces of a lump, across and up.
const FACES: (u8, u8) = (8, 6);

/// A lump that stands out of the wall: where its middle is from that of the
/// shield (to the right, up, out), its half sizes the same way, and how light
/// it is; all lengths in parts of the radius of the shield.
struct Lump {
    at: Vec3,
    half: Vec3,
    tone: f32,
}

const fn lump(at: (f32, f32, f32), half: (f32, f32, f32), tone: f32) -> Lump {
    Lump {
        at: Vec3::new(at.0, at.1, at.2),
        half: Vec3::new(half.0, half.1, half.2),
        tone,
    }
}

/// Shoulders, neck, hair, face, nose, brow, the shade in the eyes.
const HEAD: [Lump; 8] = [
    lump((0.0, -0.54, 0.0), (0.44, 0.2, 0.16), 0.95),
    lump((0.0, -0.34, 0.0), (0.15, 0.24, 0.17), 0.8),
    lump((0.0, 0.17, 0.0), (0.39, 0.41, 0.22), 0.74),
    lump((0.0, 0.06, 0.08), (0.25, 0.34, 0.27), 1.0),
    lump((0.0, 0.03, 0.33), (0.04, 0.11, 0.07), 1.0),
    lump((0.0, 0.17, 0.25), (0.19, 0.035, 0.1), 1.0),
    lump((-0.095, 0.105, 0.26), (0.05, 0.035, 0.06), 0.5),
    lump((0.095, 0.105, 0.26), (0.05, 0.035, 0.06), 0.5),
];

/// What a bearded head has besides.
const BEARD: Lump = lump((0.0, -0.21, 0.06), (0.23, 0.22, 0.24), 0.72);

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
    for lump in HEAD.iter().chain(bearded.then_some(&BEARD)) {
        let centre = middle + place(lump.at);
        // Only the half one sees: from side to side, from the foot to the top.
        let ring = |row: u8| -> Vec<u32> {
            let (rise, flat) = sin_cos(PI * f32::from(row) / f32::from(FACES.1) - FRAC_PI_2);
            (0..=FACES.0)
                .map(|column| {
                    let turn = PI * f32::from(column) / f32::from(FACES.0);
                    let (ahead, aside) = sin_cos(turn);
                    let unit = Vec3::new(-aside * flat, rise, ahead * flat);
                    let look = place(unit / lump.half);
                    mesh.vertex_along(
                        centre + place(unit * lump.half),
                        (look, frame.x),
                        Vec2::new(unit.x * lump.half.x, -unit.y * lump.half.y) * radius / tile,
                        shade(tint, lump.tone * (0.88 + 0.12 * unit.z)),
                    )
                })
                .collect()
        };
        let rings: Vec<Vec<u32>> = (0..=FACES.1).map(ring).collect();
        for pair in rings.windows(2) {
            for at in 0..usize::from(FACES.0) {
                let (a, b, c, d) = (pair[0][at], pair[0][at + 1], pair[1][at + 1], pair[1][at]);
                mesh.face(a, b, c);
                mesh.face(a, c, d);
            }
        }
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
            assert!(mesh.triangle_count() < 900, "{}", mesh.triangle_count());
            for third in mesh.indices.chunks(3) {
                let [a, b, c] =
                    [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[third[at] as usize]));
                let normal = (b - a).cross(c - a);
                let stored = Vec3::from_array(mesh.normals[third[1] as usize]);
                assert!(
                    normal.length() < 1e-7 || normal.dot(stored) > 0.0,
                    "{a} {b} {c}"
                );
            }
            for point in &mesh.positions {
                let from = (Vec3::from_array(*point) - shield.0) / shield.1;
                assert!(from.truncate().length() < 0.76, "{from}");
                assert!(from.dot(-frame.z) > -1e-3, "{from}");
            }
        }
    }
}
