//! The garlands around the round slabs of the front and of the flanks: a
//! ring that stands out of the wall, smooth, with the fruit and the leaves
//! of the sheet of carvings on it, in the square it was carved in; in its
//! hole a slab of porphyry.

use glam::Vec2;
use rimini_domain::math::{TAU, sin_cos};
use rimini_domain::rng::DetRng;
use rimini_materials::Carving;

use super::Span;
use super::kit::{carved, inlaid, oval};
use crate::mesh::{MeshBuffer, Tint};
use crate::monuments::Frame;

/// How many steps a garland takes around its slab.
const STEPS: u8 = 32;
/// Its section, from the hole outwards: how far across the ring, how far out
/// of the wall as a part of its depth, and which way it looks there (away
/// from the middle, out of the wall).
const SECTION: [(f32, f32, Span); 5] = [
    (0.0, 0.0, (-1.0, 0.25)),
    (0.16, 0.62, (-0.75, 0.65)),
    (0.5, 1.0, (0.0, 1.0)),
    (0.84, 0.66, (0.75, 0.65)),
    (1.0, 0.0, (1.0, 0.25)),
];
/// Where the ring is on the picture of a garland, from the middle of its
/// square: its hole and its rim, in metres; and half that square.
const RING: Span = (0.36, 0.664);
const SQUARE: f32 = 0.68;

/// A garland on a wall.
pub(super) struct Wreath {
    pub(super) at: Span,
    /// The radius of the slab and that of the garland around it.
    pub(super) radii: Span,
    /// How far it comes out of the wall.
    pub(super) proud: f32,
    /// What it is a picture of.
    pub(super) piece: Carving,
    /// How the slab of porphyry in its middle is tinted, if there is one.
    pub(super) slab: Option<Tint>,
}

impl Wreath {
    /// Carves it on the wall of a frame.
    pub(super) fn carve(
        &self,
        mesh: &mut MeshBuffer,
        frame: &Frame,
        rng: &mut DetRng,
        stone: Tint,
    ) {
        let (inner, outer) = self.radii;
        let (x, y) = self.at;
        let half = outer * SQUARE / RING.1;
        let square = ((x - half, x + half), (y - half, y + half), 0.012);
        carved(mesh, frame, self.piece, square, stone);
        if let Some(tint) = self.slab {
            let slab = oval(self.at, (inner + 0.02, inner + 0.02), 22);
            inlaid(mesh, frame, &slab, (0.02, Carving::Red), rng, tint);
        }
        // Where a point of the ring lies on the picture.
        let scale = (RING.1 - RING.0) / (outer - inner);
        let mut last: Option<Vec<u32>> = None;
        for step in 0..=STEPS {
            let (sin, cos) = sin_cos(TAU * f32::from(step) / f32::from(STEPS));
            let away = frame.x * cos + glam::Vec3::Y * sin;
            let row: Vec<u32> = SECTION
                .iter()
                .map(|&(across, out, look)| {
                    let reach = inner + (outer - inner) * across;
                    let on_sheet = RING.0 + (reach - inner) * scale;
                    let at = frame.at(x + reach * cos, y + reach * sin, 0.013 + self.proud * out);
                    let part = |way: f32| 0.5 + on_sheet * way / (SQUARE * 2.0);
                    let uv = Vec2::from_array(self.piece.at(part(cos), 1.0 - part(sin)));
                    let normal = away * look.0 + frame.z * look.1;
                    mesh.vertex_along(at, (normal, frame.x), uv, stone)
                })
                .collect();
            if let Some(before) = last {
                for at in 1..row.len() {
                    mesh.face(before[at - 1], before[at], row[at]);
                    mesh.face(before[at - 1], row[at], row[at - 1]);
                }
            }
            last = Some(row);
        }
    }
}
