//! The wall of the front with its three arches: the blocks beside and over
//! them in the courses the photographs show, the bands around them, the
//! mouldings they spring from, the slabs that fill the two blind ones and
//! the inside of the great one.

use rimini_domain::basilica::Round;
use rimini_materials::Carving;

use super::kit::{arch, band, edge, edges, flat, marble, oblong, oval, plate, upright};
use super::stones::{Mason, inside};
use super::wreath::Wreath;
use super::{Parts, Site, Span};
use crate::arcade::moulding::{Bed, sweep};
use crate::mesh::{MeshBuffer, Tint, shade, tint};
use rimini_domain::city::Colour;

/// The levels of the courses under the imposts, stretch by stretch from the
/// left end of the front: each between two joints that go up behind a
/// column or beside an arch.
const LOW: [&[f32]; 8] = [
    &[3.0, 3.42, 4.06, 4.56, 5.01, 5.44, 6.0, 6.72, 7.02],
    &[3.02, 3.49, 3.96, 4.55, 5.05, 5.55, 6.21, 6.53, 6.95],
    &[3.03, 3.58, 3.92, 4.5, 5.05, 5.5, 6.3, 6.69, 6.98],
    &[2.95, 3.57, 3.93, 4.45, 5.33, 5.94, 6.52, 7.07],
    &[3.01, 3.69, 4.33, 4.96, 5.64, 6.2, 6.6, 7.01],
    &[3.01, 3.56, 4.07, 4.5, 5.06, 5.61, 6.2, 6.79, 7.08],
    &[3.0, 3.57, 4.09, 4.79, 5.36, 6.08, 6.71],
    &[3.03, 3.4, 4.11, 4.58, 4.97, 5.4, 5.86, 6.36, 6.66, 7.06],
];
/// The levels of the courses over the imposts, all across the front.
const HIGH: [f32; 9] = [8.33, 8.73, 9.24, 9.7, 10.16, 10.6, 11.07, 11.52, 11.94];
/// The band around an arch: how far across it, how far out of the wall.
const BAND: [Span; 12] = [
    (0.0, -0.3),
    (0.0, 0.04),
    (0.16, 0.04),
    (0.16, 0.06),
    (0.2, 0.09),
    (0.36, 0.09),
    (0.36, 0.11),
    (0.62, 0.11),
    (0.72, 0.15),
    (0.94, 0.17),
    (1.0, 0.17),
    (1.0, 0.0),
];
/// The moulding an arch stands on: how far out of the wall, how far under
/// its top.
const IMPOST: [Span; 9] = [
    (0.0, -0.32),
    (0.03, -0.3),
    (0.05, -0.24),
    (0.12, -0.2),
    (0.14, -0.14),
    (0.2, -0.12),
    (0.21, -0.04),
    (0.22, 0.0),
    (0.0, 0.0),
];
/// The thin band under it.
const NECK: [Span; 4] = [(0.0, -0.64), (0.04, -0.63), (0.04, -0.57), (0.0, -0.56)];
/// How far behind the wall the slabs of a blind arch are, the frame around
/// them, and the rough strip between that and the arch.
const SUNK: (f32, f32, f32) = (0.3, 0.24, 0.36);
/// The slabs of the blind arches: half how wide, where they start, and how
/// wide their frame is.
const FILL: (f32, f32, f32) = (1.85, 2.85, 0.22);
/// A slab in a blind arch: from where to where, and its shade.
type Slab = (Span, Span, [f32; 3]);
const PALE: [f32; 3] = [1.0, 1.0, 1.0];
const WHITE: [f32; 3] = [1.07, 1.08, 1.09];
const GREY: [f32; 3] = [0.93, 0.95, 0.97];
const CREAM: [f32; 3] = [1.0, 0.95, 0.84];
/// Those of the left one, read on the photographs.
const LEFT: [Slab; 17] = [
    ((-1.85, 0.15), (2.85, 3.2), GREY),
    ((0.15, 1.85), (2.85, 3.2), PALE),
    ((-1.85, -1.27), (3.2, 4.22), GREY),
    ((-1.27, 1.13), (3.2, 4.22), WHITE),
    ((1.13, 1.85), (3.2, 4.4), CREAM),
    ((-1.85, -0.18), (4.22, 5.33), PALE),
    ((-0.18, 1.13), (4.22, 5.33), WHITE),
    ((1.13, 1.85), (4.4, 5.33), WHITE),
    ((-1.85, -1.27), (5.33, 6.42), PALE),
    ((-1.27, 0.8), (5.33, 6.42), PALE),
    ((0.8, 1.85), (5.33, 6.42), CREAM),
    ((-1.85, -1.27), (6.42, 7.4), PALE),
    ((-1.27, 1.13), (6.42, 7.4), GREY),
    ((1.13, 1.85), (6.42, 7.4), PALE),
    ((-1.85, 0.13), (7.4, 8.33), WHITE),
    ((0.13, 1.85), (7.4, 8.33), PALE),
    ((-1.85, 1.85), (8.33, 10.2), PALE),
];
/// Those of the right one.
const RIGHT: [Slab; 16] = [
    ((-1.85, -0.9), (2.85, 4.65), PALE),
    ((-0.9, 1.1), (2.85, 3.8), GREY),
    ((-0.9, 1.1), (3.8, 4.65), PALE),
    ((1.1, 1.85), (2.85, 4.65), CREAM),
    ((-1.85, -0.17), (4.65, 5.67), GREY),
    ((-0.17, 1.85), (4.65, 5.67), PALE),
    ((-1.85, 0.27), (5.67, 6.69), GREY),
    ((0.27, 1.85), (5.67, 6.69), PALE),
    ((-1.85, -0.4), (6.69, 7.4), PALE),
    ((-0.4, 1.85), (6.69, 7.4), WHITE),
    ((-1.85, -1.02), (7.4, 8.42), PALE),
    ((-1.02, 1.07), (7.4, 8.42), CREAM),
    ((1.07, 1.85), (7.4, 8.42), PALE),
    ((-1.85, -0.55), (8.42, 9.7), PALE),
    ((-0.55, 1.85), (8.42, 9.7), CREAM),
    ((-1.85, 1.85), (9.7, 10.2), PALE),
];
/// The brown stone nobody dressed between a blind arch and its slabs.
const ROUGH: Colour = Colour([176, 164, 140]);
/// The slab high on the left, of a redder stone than porphyry.
const RED: Tint = [0.33, 0.105, 0.062, 1.0];

impl Site<'_> {
    /// The wall of the front, from the plinth to the architrave.
    pub(super) fn arches(&self, parts: &mut Parts) {
        self.front_wall(&mut parts.marble);
        let front = &self.measures.front;
        let heights = &self.measures.heights;
        let mut rng = self.chance(0xA5C4);
        for (at, round) in front.arches.iter().enumerate() {
            let steps = if at == 1 { 30 } else { 22 };
            let profile = BAND.map(|(across, out)| (across * round.band, out));
            let mut shades: Vec<f32> = Vec::new();
            for step in 0..40 {
                // Two or three pieces of the curve are one stone.
                let last = shades.last().copied();
                let new = if step % 3 == 0 { None } else { last };
                shades.push(new.unwrap_or_else(|| rng.range(0.92, 1.03)));
            }
            band(
                &mut parts.marble,
                &self.frame,
                (round.axis, round.radius, round.springing, heights.impost),
                &profile,
                steps,
                &mut |piece| shade(self.stone, shades[piece % shades.len()]),
            );
        }
        self.imposts(&mut parts.marble);
        self.blind(parts, &front.arches[0], &LEFT);
        self.blind(parts, &front.arches[2], &RIGHT);
        self.great(&mut parts.marble);
        self.roundels(parts);
    }

    /// The blocks of the wall.
    fn front_wall(&self, mesh: &mut MeshBuffer) {
        let front = &self.measures.front;
        let heights = &self.measures.heights;
        let half = self.measures.shell.half;
        let mut mason = Mason {
            frame: &self.frame,
            z: 0.0,
            stone: self.stone,
            rng: self.chance(0xF107),
        };
        let edge = |at: usize, side: f32| front.arches[at].axis + side * front.arches[at].radius;
        let stretches = [
            (-half, front.columns[0]),
            (front.columns[0], edge(0, -1.0)),
            (edge(0, 1.0), front.columns[1]),
            (front.columns[1], edge(1, -1.0)),
            (edge(1, 1.0), front.columns[2]),
            (front.columns[2], edge(2, -1.0)),
            (edge(2, 1.0), front.columns[3]),
            (front.columns[3], half),
        ];
        for (levels, across) in LOW.iter().zip(stretches) {
            let mut all = vec![heights.plinth];
            all.extend(levels.iter().filter(|level| **level < heights.impost - 0.2));
            all.push(heights.impost);
            for up in all.windows(2) {
                mason.slab(mesh, across, (up[0], up[1]));
            }
        }
        let mut levels = vec![heights.impost];
        levels.extend(HIGH.iter().filter(|level| **level > heights.impost + 0.2));
        levels.push(heights.entablature[0] + 0.02);
        let holes = front.arches.map(|round| Round {
            radius: round.radius + round.band * 0.5,
            ..round
        });
        mason.courses(mesh, (-half, half), &levels, (0.9, 2.1), &holes);
    }

    /// The mouldings at the foot of the arches. That of the great arch goes
    /// round into it; those at the two ends of the front go on round the
    /// corner (`flank.rs`).
    fn imposts(&self, mesh: &mut MeshBuffer) {
        let arches = &self.measures.front.arches;
        let top = self.measures.heights.impost;
        let edge = |at: usize, side: f32| arches[at].axis + side * arches[at].radius;
        let deep = -self.measures.shell.recess + 0.3;
        let back = -SUNK.0 + 0.02;
        let paths: [Vec<Span>; 6] = [
            vec![
                (edge(0, -1.0), back),
                (edge(0, -1.0), 0.0),
                (edge(0, -1.0) - 0.62, 0.0),
                (edge(0, -1.0) - 0.62, -0.05),
            ],
            vec![
                (edge(0, 1.0) + 0.62, -0.05),
                (edge(0, 1.0) + 0.62, 0.0),
                (edge(0, 1.0), 0.0),
                (edge(0, 1.0), back),
            ],
            vec![
                (edge(1, -1.0), deep),
                (edge(1, -1.0), 0.0),
                (edge(1, -1.0) - 0.62, 0.0),
                (edge(1, -1.0) - 0.62, -0.05),
            ],
            vec![
                (edge(1, 1.0) + 0.62, -0.05),
                (edge(1, 1.0) + 0.62, 0.0),
                (edge(1, 1.0), 0.0),
                (edge(1, 1.0), deep),
            ],
            vec![
                (edge(2, -1.0), back),
                (edge(2, -1.0), 0.0),
                (edge(2, -1.0) - 0.62, 0.0),
                (edge(2, -1.0) - 0.62, -0.05),
            ],
            vec![
                (edge(2, 1.0) + 0.62, -0.05),
                (edge(2, 1.0) + 0.62, 0.0),
                (edge(2, 1.0), 0.0),
                (edge(2, 1.0), back),
            ],
        ];
        for path in &paths {
            self.impost(mesh, path, top);
        }
    }

    /// One of those mouldings, and the thin band under it, along a path.
    pub(super) fn impost(&self, mesh: &mut MeshBuffer, path: &[Span], top: f32) {
        let bed = Bed::level(&self.frame, top);
        sweep(mesh, &bed, path, &IMPOST, false, shade(self.stone, 0.95));
        sweep(mesh, &bed, path, &NECK, false, shade(self.stone, 0.97));
    }

    /// A blind arch: the sides of its opening, the rough strip, the frame
    /// and the slabs in it.
    fn blind(&self, parts: &mut Parts, round: &Round, slabs: &[Slab]) {
        let mesh = &mut parts.marble;
        let frame = &self.frame;
        let plinth = self.measures.heights.plinth;
        let impost = self.measures.heights.impost;
        let (half, start, border) = FILL;
        // The slabs are a hand to the side of the arch they fill.
        let axis = round.axis + if round.axis < 0.0 { 0.08 } else { -0.02 };
        for side in [-1.0, 1.0] {
            let x = round.axis + side * round.radius;
            let line = if side < 0.0 {
                ((x, plinth), (x, impost))
            } else {
                ((x, impost), (x, plinth))
            };
            let tone = shade(self.stone, 0.88);
            edge(mesh, frame, line, (-SUNK.2, 0.0), 1.0, (marble(), tone));
        }
        // The strip of rough stone, seen between the arch and the frame.
        let rough = tint(ROUGH);
        let outer = arch(round.axis, round.radius + 0.02, round.springing, plinth, 16);
        let inner = arch(
            axis,
            half + border - 0.02,
            round.springing + 0.05,
            plinth,
            16,
        );
        let mut rng = self.chance(round.axis.to_bits().into());
        for at in 1..outer.len() {
            let tone = shade(rough, rng.range(0.72, 1.08));
            let strip = [outer[at - 1], outer[at], inner[at], inner[at - 1]];
            let corners = strip.map(|(x, y)| frame.at(x, y, -SUNK.2 + rng.range(-0.03, 0.03)));
            flat(mesh, &corners, (frame.z, frame.x), marble(), tone);
        }
        let border_of = Round {
            axis,
            radius: half,
            band: border,
            springing: round.springing + 0.05,
        };
        let profile = [
            (border, -SUNK.2),
            (border, -SUNK.1),
            (border * 0.75, -SUNK.1),
            (border * 0.7, -SUNK.1 - 0.03),
            (border * 0.35, -SUNK.1 - 0.03),
            (border * 0.25, -SUNK.1),
            (0.0, -SUNK.1 + 0.0),
            (0.0, -SUNK.0 - 0.02),
        ];
        let mut flipped = profile;
        flipped.reverse();
        let tone = shade(self.stone, 0.94);
        let foot = (axis, half, border_of.springing, plinth);
        band(mesh, frame, foot, &flipped, 20, &mut |_| tone);
        let sill = oblong((axis - half, axis + half), (plinth, start - 0.02));
        plate(mesh, frame, &sill, (-SUNK.2, -SUNK.1), marble(), tone);
        let mut mason = Mason {
            frame,
            z: -SUNK.0,
            stone: self.stone,
            rng: self.chance(0xB11D ^ u64::from(round.axis.to_bits())),
        };
        for &((from, to), up, tone) in slabs {
            let outline = inside(&border_of, (axis + from, axis + to), up);
            let [r, g, b, a] = shade(self.stone, mason.rng.range(0.93, 0.98));
            mason.block(mesh, &outline, [r * tone[0], g * tone[1], b * tone[2], a]);
        }
        // The corner that broke off the lowest slab of the right one.
        if round.axis > 0.0 {
            let crack = [
                (axis + 1.12, 3.8),
                (axis + 1.3, 3.86),
                (axis + 1.6, 4.18),
                (axis + 1.84, 4.24),
                (axis + 1.84, 4.27),
                (axis + 1.58, 4.22),
                (axis + 1.28, 3.9),
                (axis + 1.12, 3.83),
            ];
            let dark = shade(self.stone, 0.3);
            for at in 0..3 {
                let piece = [crack[at], crack[at + 1], crack[6 - at], crack[7 - at]];
                upright(mesh, frame, &piece, -SUNK.0 + 0.004, marble(), dark);
            }
        }
    }

    /// The inside of the great arch: its two sides with a long sunk panel
    /// each, and the vault, down to the wall with the doorway.
    fn great(&self, mesh: &mut MeshBuffer) {
        let round = &self.measures.front.arches[1];
        let frame = &self.frame;
        let deep = -self.measures.shell.recess + 0.28;
        let (foot, impost) = (0.0, self.measures.heights.impost);
        let mut rng = self.chance(0x6EA7);
        let line = arch(round.axis, round.radius, round.springing, impost, 24);
        for (at, pair) in line.windows(2).enumerate() {
            let tone = shade(self.stone, if at % 3 == 0 { 0.8 } else { 0.86 });
            edge(
                mesh,
                frame,
                (pair[0], pair[1]),
                (deep, 0.0),
                1.0,
                (marble(), tone),
            );
        }
        for side in [-1.0, 1.0] {
            let x = round.axis + side * round.radius;
            let mut low: f32 = foot;
            while low < impost - 0.05 {
                let next = (low + rng.range(1.1, 1.9)).min(impost);
                let next = if impost - next < 0.5 { impost } else { next };
                let line = if side < 0.0 {
                    ((x, low), (x, next))
                } else {
                    ((x, next), (x, low))
                };
                let tone = shade(self.stone, rng.range(0.86, 0.98));
                edge(mesh, frame, line, (deep, 0.0), 1.0, (marble(), tone));
                low = next;
            }
            // The panel: a raised frame on the side of the pier.
            let wall = super::Frame {
                origin: frame.at(x, 0.0, 0.0),
                x: frame.z * side,
                z: frame.x * -side,
            };
            let across = |z: f32| z * side;
            let (near, far) = (across(-0.12), across(deep + 0.12));
            let x = (near.min(far), near.max(far));
            let tall = (0.75, impost - 0.85);
            for (x, y) in [
                (x, (tall.0, tall.0 + 0.07)),
                (x, (tall.1 - 0.07, tall.1)),
                ((x.0, x.0 + 0.07), (tall.0 + 0.07, tall.1 - 0.07)),
                ((x.1 - 0.07, x.1), (tall.0 + 0.07, tall.1 - 0.07)),
            ] {
                plate(
                    mesh,
                    &wall,
                    &oblong(x, y),
                    (0.0, 0.035),
                    marble(),
                    shade(self.stone, 0.95),
                );
            }
            // Ovals and lozenges up the middle of it, one over the other.
            let middle = f32::midpoint(x.0, x.1);
            for step in 0..5_u8 {
                let y = 1.5 + f32::from(step) * 1.2;
                let outline = oval(
                    (middle, y),
                    (0.13, 0.42),
                    if step % 2 == 0 { 10 } else { 4 },
                );
                let hollow = oval(
                    (middle, y),
                    (0.08, 0.34),
                    if step % 2 == 0 { 10 } else { 4 },
                );
                super::kit::ring(
                    mesh,
                    &wall,
                    (&outline, &hollow),
                    (0.03, 0.012),
                    shade(self.stone, 0.97),
                );
                edges(
                    mesh,
                    &wall,
                    &outline,
                    (0.0, 0.03),
                    1.0,
                    (marble(), shade(self.stone, 0.8)),
                );
            }
        }
    }

    /// The round slabs of dark red porphyry in their garlands. The one high
    /// on the left is of a brighter red.
    fn roundels(&self, parts: &mut Parts) {
        let mut rng = self.chance(0x707D);
        let over = &self.measures.unfinished;
        let large = (0.345, 0.67, 0.075);
        let small = (0.31, 0.53, 0.055);
        for (at, (x, y, (inner, outer, proud))) in [
            (-12.06, 11.2, large),
            (-6.66, 11.18, large),
            (-3.83, 11.44, large),
            (3.75, 11.42, large),
            (6.6, 11.21, large),
            (12.02, 11.22, large),
            (-8.77, over.low + 0.95, small),
            (8.77, over.low + 0.95, small),
        ]
        .into_iter()
        .enumerate()
        {
            let wreath = Wreath {
                at: (x, y),
                radii: (inner, outer),
                proud,
                piece: Carving::Roundel(at % 2 == 1),
                slab: (at != 6).then_some([1.0; 4]),
            };
            let stone = shade(self.stone, rng.range(0.98, 1.06));
            wreath.carve(&mut parts.carving, &self.frame, &mut rng, stone);
            if at == 6 {
                let slab = oval((x, y), (inner + 0.02, inner + 0.02), 22);
                upright(&mut parts.marble, &self.frame, &slab, 0.02, marble(), RED);
            }
        }
    }
}
