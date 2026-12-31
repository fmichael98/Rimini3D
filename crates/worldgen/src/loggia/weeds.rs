//! The weeds on the cornices, where the photographs show them.

use glam::Vec3;
use rimini_domain::rng::DetRng;

use super::{Parts, Site};
use crate::mesh::shade;
use crate::monuments::{Frame, facing};

/// The tufts on the front: how far along it, how high over which cornice
/// (`false` the main one, `true` that of the attic), how large.
const FRONT: [(f32, bool, f32); 11] = [
    (-6.0, false, 0.22),
    (-4.9, false, 0.12),
    (-3.6, false, 0.14),
    (-0.7, false, 0.1),
    (0.5, false, 0.16),
    (1.35, false, 0.18),
    (3.4, false, 0.26),
    (5.4, false, 0.24),
    (-2.5, true, 0.28),
    (-1.5, true, 0.26),
    (2.4, true, 0.26),
];

/// Builds the tufts.
pub(super) fn build(site: &Site, parts: &mut Parts) {
    let heights = &site.measures.heights;
    let mut dice = DetRng::new(site.seed ^ 0x5745_4544);
    for (x, attic, size) in FRONT {
        let top = if attic {
            heights.attic.1
        } else {
            heights.cornice.1
        };
        tuft(
            &site.front,
            Vec3::new(x, top, -0.5),
            size * 1.5,
            &mut dice,
            parts,
        );
    }
    // And the shrub on a corner of the rear.
    let s = site.measures.length + 0.25;
    let corner = Vec3::new(-site.measures.hall.half - 0.1, heights.eaves.1, s);
    tuft(&site.room, corner, 0.6, &mut dice, parts);
}

/// Blades from one foot, seen from both sides.
fn tuft(frame: &Frame, foot: Vec3, size: f32, dice: &mut DetRng, parts: &mut Parts) {
    for _ in 0..12 {
        let lean = [
            dice.range(-0.6, 0.6),
            dice.range(0.5, 1.0),
            dice.range(-0.6, 0.6),
        ];
        let wide = size * 0.12;
        let at = |[x, y, z]: [f32; 3], aside: f32| {
            frame.at(
                foot.x + x * size + aside,
                foot.y + y * size,
                foot.z + z * size,
            )
        };
        let from = [dice.range(-0.25, 0.25), 0.0, dice.range(-0.15, 0.15)];
        let blade = [at(from, -wide), at(from, wide), at(lean, 0.0)];
        let colour = shade([0.55, 0.62, 0.35, 1.0], dice.range(0.5, 1.0));
        for look in [-1.0, 1.0] {
            facing(
                &mut parts.weeds,
                blade,
                frame.z * look,
                frame.x,
                2.0,
                colour,
            );
        }
    }
}
