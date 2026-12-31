//! What the columns carry: architrave, frieze and cornice, which come
//! forward over each of them and go on along the flanks. On the frieze of
//! the front runs a line of letters: here strokes that say nothing.

use glam::Vec3;
use rimini_materials::Carving;

use super::kit::{boxed, carved, flat, marble, plate};
use super::{LEAD, Parts, Site, Span};
use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{MeshBuffer, shade};

/// How far the entablature comes forward over a column, and half how wide
/// it is there.
const FORWARD: Span = (0.55, 0.43);
/// How far the cornice reaches out of the frieze.
pub(super) const REACH: f32 = 0.66;
/// The cornice: how far out of the frieze and how far up it, both as parts.
const CORNICE: [Span; 13] = [
    (0.03, 0.0),
    (0.08, 0.06),
    (0.17, 0.12),
    (0.17, 0.2),
    (0.24, 0.28),
    (0.36, 0.33),
    (0.4, 0.42),
    (0.4, 0.5),
    (0.78, 0.5),
    (0.8, 0.72),
    (0.84, 0.76),
    (1.0, 0.94),
    (1.0, 1.0),
];

impl Site<'_> {
    /// The line the entablature runs along at a height: up the right flank,
    /// across the front around each column, down the left flank.
    fn line(&self, level: f32) -> Vec<Span> {
        let shell = &self.measures.shell;
        let right = -self.stops(1.0, level);
        let mut line = vec![(shell.half, right), (shell.half, 0.0)];
        for &x in self.measures.front.columns.iter().rev() {
            line.extend([
                (x + FORWARD.1, 0.0),
                (x + FORWARD.1, FORWARD.0),
                (x - FORWARD.1, FORWARD.0),
                (x - FORWARD.1, 0.0),
            ]);
        }
        line.extend([(-shell.half, 0.0), (-shell.half, -shell.deep)]);
        line
    }

    /// Architrave, frieze, cornice, and the lead on it.
    pub(super) fn entablature(&self, parts: &mut Parts) {
        let [low, frieze, bed, top] = self.measures.heights.entablature;
        let run = |mesh: &mut MeshBuffer, level: f32, profile: &[Span], tint| {
            // Where the marble was left it stops the sooner the higher.
            let line = self.line(level);
            sweep(
                mesh,
                &Bed::level(&self.frame, level),
                &line,
                profile,
                false,
                tint,
            );
        };
        let high = frieze - low;
        let architrave = [
            (0.0, 0.0),
            (0.03, 0.0),
            (0.03, high * 0.36),
            (0.06, high * 0.38),
            (0.06, high * 0.76),
            (0.1, high * 0.82),
            (0.16, high * 0.9),
            (0.16, high),
            (0.0, high),
        ];
        run(&mut parts.marble, low, &architrave, shade(self.stone, 0.97));
        let face = [(0.02, 0.0), (0.02, bed - frieze)];
        run(&mut parts.marble, frieze, &face, shade(self.stone, 0.86));
        let cornice = CORNICE.map(|(out, up)| (out * REACH, up * (top - bed)));
        run(&mut parts.marble, bed, &cornice, shade(self.stone, 0.9));
        let lead = [(REACH + 0.015, -0.02), (REACH + 0.015, 0.02), (-0.02, 0.07)];
        run(&mut parts.lead, top, &lead, LEAD);
        self.heads(parts);
        self.letters(parts, (frieze, bed));
    }

    /// On the frieze over every column a small wreath in low relief, where
    /// the real one has a winged head.
    fn heads(&self, parts: &mut Parts) {
        let [_, frieze, bed, _] = self.measures.heights.entablature;
        let mut rng = self.chance(0x4EAD);
        for &x in &self.measures.front.columns {
            let wreath = super::wreath::Wreath {
                at: (x, f32::midpoint(frieze, bed)),
                radii: (0.12, 0.235),
                proud: 0.035,
                piece: Carving::Laurel,
                slab: None,
            };
            let mut face = self.frame;
            face.origin += self.frame.z * (FORWARD.0 + 0.02);
            let stone = shade(self.stone, 0.95);
            wreath.carve(&mut parts.carving, &face, &mut rng, stone);
        }
    }

    /// Between the columns, as large and as far apart as the letters of the
    /// real frieze, strokes that make no word: a line of the sheet each.
    fn letters(&self, parts: &mut Parts, (low, high): Span) {
        let columns = self.measures.front.columns;
        for (line, pair) in columns.windows(2).enumerate() {
            let x = (pair[0] + FORWARD.1, pair[1] - FORWARD.1);
            let face = (x, (low, high), 0.022);
            let piece = Carving::Strokes(line as u8);
            carved(
                &mut parts.carving,
                &self.frame,
                piece,
                face,
                shade(self.stone, 0.94),
            );
        }
    }

    /// The underside one sees of the wall between the entablature of a flank
    /// and the roof.
    pub(super) fn gutter(&self, parts: &mut Parts, hand: f32) {
        let shell = &self.measures.shell;
        let top = self.measures.heights.entablature[3];
        let eaves = self.measures.heights.roof.0;
        let out = shell.half + REACH;
        let frame = self.flank(hand, out + 0.08);
        let along = if hand > 0.0 {
            (-REACH, shell.deep)
        } else {
            (-shell.deep, REACH)
        };
        boxed(
            &mut parts.lead,
            &frame,
            (along, (top + 0.02, eaves + 0.06), (-0.1, 0.0)),
            marble(),
            LEAD,
        );
        let under = [
            frame.at(along.0, eaves, -0.12),
            frame.at(along.1, eaves, -0.12),
            frame.at(along.1, eaves, 0.0),
            frame.at(along.0, eaves, 0.0),
        ];
        flat(&mut parts.lead, &under, (Vec3::Y, frame.x), marble(), LEAD);
    }

    /// Boxes of stone where a wall ends without a moulding.
    pub(super) fn cap(&self, parts: &mut Parts, x: Span, y: f32, z: Span) {
        let mesh = &mut parts.lead;
        let outline = [(x.0, y), (x.1, y), (x.1, y + 0.05), (x.0, y + 0.05)];
        plate(mesh, &self.frame, &outline, z, marble(), LEAD);
        let top = [
            self.frame.at(x.0, y + 0.05, z.0),
            self.frame.at(x.1, y + 0.05, z.0),
            self.frame.at(x.1, y + 0.05, z.1),
            self.frame.at(x.0, y + 0.05, z.1),
        ];
        flat(mesh, &top, (Vec3::Y, self.frame.x), marble(), LEAD);
    }
}
