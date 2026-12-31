//! The wall at the back of the great arch: the half round of slabs of
//! porphyry and of green serpentine between ribs of pale marble, and under
//! it the doorway with its frame, its frieze of red slabs and its pediment.

use glam::{Vec2, Vec3};
use rimini_domain::basilica::{Round, STEPS};
use rimini_domain::city::Colour;
use rimini_domain::math::{PI, TAU, sin_cos};
use rimini_materials::Carving;

use super::kit::{
    arch, band, boxed, carved, edges, endless, flat, inlaid, marble, oblong, oval, plate, ring,
    upright,
};
use super::stones::{Mason, inside};
use super::{Parts, Site, Span};
use crate::mesh::{MeshBuffer, Surface, Tint, shade, tint};
use crate::monuments::Frame;

/// The green stone.
const SERPENTINE: Colour = Colour([128, 140, 126]);
/// The marble of the ribs and of the pediment, gone the colour of honey
/// where no rain washes it.
const HONEY: Colour = Colour([214, 194, 160]);
/// The grey marble of the frame of the doorway.
const PROCONNESIAN: Colour = Colour([206, 208, 208]);
/// How thick its slopes are.
const RAKING: f32 = 0.43;
/// The wood of the leaves.
const WALNUT: Tint = [0.092, 0.047, 0.028, 1.0];
/// The half round: its radius, and the levels and the axes of its ribs, each
/// with half how wide it is.
const LUNETTE: f32 = 2.93;
const UPRIGHTS: [f32; 4] = [-1.94, -0.88, 0.8, 1.89];
const LEVELS: [Span; 4] = [(7.32, 0.05), (8.08, 0.08), (9.83, 0.08), (10.75, 0.07)];
const RIB: f32 = 0.075;
/// The doorway: half its width, its head; the outer edge of its frame and
/// where that ends.
pub(super) const DOOR: Span = (1.28, 4.66);
const JAMB: Span = (1.87, 5.26);
/// The frieze over it.
const FRIEZE: Span = (5.33, 5.82);
/// The pediment: half its width, the foot and the top of its cornice, its
/// apex, how far out of the back wall it comes.
const PEDIMENT: (f32, f32, f32, f32, f32) = (2.62, 6.36, 6.56, 7.98, 0.57);

impl Site<'_> {
    /// Everything on the back wall of the great arch, and the two steps.
    pub(super) fn portal(&self, parts: &mut Parts) {
        let axis = self.measures.front.arches[1].axis;
        let recess = self.measures.shell.recess;
        // The frame of the back wall: `x` from the axis of the arch.
        let wall = Frame {
            origin: self.frame.at(axis, 0.0, -recess),
            ..self.frame
        };
        self.back(&mut parts.marble, &wall);
        self.lunette(parts, &wall);
        self.doorway(parts, &wall);
        self.pediment(parts, &wall);
        self.beside(parts, &wall);
        lantern(parts, &wall);
        self.steps(&mut parts.marble);
        for hand in [-1.0, 1.0] {
            let x = self.measures.shell.way_in * hand;
            self.jamb(&mut parts.marble, x, hand);
        }
    }

    /// The rings that step from the vault down to the wall, and the plain
    /// slabs of the wall below the half round.
    fn back(&self, mesh: &mut MeshBuffer, wall: &Frame) {
        let round = &self.measures.front.arches[1];
        let honey = tint(HONEY);
        let deep = 0.28;
        let wide = round.radius - LUNETTE + 0.02;
        let profile = [
            (0.0, 0.0),
            (0.0, 0.04),
            (wide * 0.3, 0.04),
            (wide * 0.34, 0.1),
            (wide * 0.6, 0.1),
            (wide * 0.66, 0.18),
            (wide * 0.92, 0.2),
            (wide, deep),
        ];
        let mut rng = self.chance(0xBAC4);
        let foot = (0.0, LUNETTE, round.springing, STEPS.0);
        band(mesh, wall, foot, &profile, 28, &mut |piece| {
            let tone = if piece % 4 == 0 { 0.9 } else { 1.0 };
            shade(honey, tone * rng.range(0.94, 1.0))
        });
        // The slabs to the two sides of the doorway.
        let mut mason = Mason {
            frame: wall,
            z: 0.0,
            stone: shade(honey, 1.06),
            rng: self.chance(0x51AB),
        };
        for hand in [-1.0_f32, 1.0] {
            let (a, b) = (JAMB.0 * hand, (LUNETTE + 0.01) * hand);
            let across = (a.min(b), a.max(b));
            for pair in [0.14, 0.95, 1.55, 2.62, 3.5, 4.3, 5.3, 6.1, 7.32].windows(2) {
                mason.slab(mesh, across, (pair[0], pair[1]));
            }
        }
        // Over the doorway, behind the pediment.
        mason.slab(mesh, (-JAMB.0, JAMB.0), (FRIEZE.1, 7.32));
    }

    /// The half round: every field of the grid with its slab, then the ribs.
    fn lunette(&self, parts: &mut Parts, wall: &Frame) {
        let round = &self.measures.front.arches[1];
        let outline = Round {
            axis: 0.0,
            radius: LUNETTE,
            band: 0.0,
            springing: round.springing,
        };
        let honey = tint(HONEY);
        let mut rng = self.chance(0x1E77E);
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let bounds = [
            -LUNETTE,
            UPRIGHTS[0],
            UPRIGHTS[1],
            UPRIGHTS[2],
            UPRIGHTS[3],
            LUNETTE,
        ];
        for (row, level) in LEVELS.iter().enumerate() {
            let low = level.0 + level.1;
            let high = LEVELS.get(row + 1).map_or(11.2, |next| next.0 - next.1);
            for column in 0..5_usize {
                let left = bounds[column] + if column == 0 { 0.0 } else { RIB };
                let right = bounds[column + 1] - if column == 4 { 0.0 } else { RIB };
                let field = flat_outline(&outline, (left, right), (low, high));
                if field.len() < 3 {
                    continue;
                }
                // Red and green take turns, as on the real one.
                let is_red = matches!((row, column), (0, 0 | 4) | (1 | 3, 1 | 3) | (2, 0 | 2 | 4));
                let stone = if is_red { Carving::Red } else { Carving::Green };
                inlaid(carving, wall, &field, (0.012, stone), &mut rng, [1.0; 4]);
                let middle = (f32::midpoint(left, right), f32::midpoint(low, high));
                let half = ((right - left) * 0.5, (high - low) * 0.5);
                match (row, column) {
                    (0 | 2, 1 | 3) | (1, 2) => {
                        let disc = lozenge(mesh, wall, middle, half, honey);
                        let tone = shade([1.0; 4], rng.range(0.55, 1.0));
                        inlaid(
                            carving,
                            wall,
                            &disc,
                            (0.042, Carving::Green),
                            &mut rng,
                            tone,
                        );
                    }
                    (1, 0 | 4) => {
                        let hand = if column == 0 { 1.0 } else { -1.0 };
                        let at = (middle.0 + 0.04 * hand, middle.1 + 0.05);
                        let slab = rimmed(mesh, wall, at, honey);
                        let stone = if column == 0 {
                            Carving::Red
                        } else {
                            Carving::Green
                        };
                        let tone = shade([1.0; 4], if column == 0 { 1.0 } else { 0.7 });
                        inlaid(carving, wall, &slab, (0.026, stone), &mut rng, tone);
                    }
                    _ => {}
                }
            }
        }
        let foot = LEVELS[0].0;
        for x in UPRIGHTS {
            let mut low = foot;
            for level in LEVELS.iter().skip(1) {
                rib(
                    mesh,
                    wall,
                    &outline,
                    ((x - RIB, x + RIB), (low, level.0 - level.1)),
                    true,
                );
                low = level.0 + level.1;
            }
            rib(
                mesh,
                wall,
                &outline,
                ((x - RIB, x + RIB), (low, 11.17)),
                true,
            );
        }
        for (y, half) in LEVELS {
            let field = ((-LUNETTE, LUNETTE), (y - half, y + half));
            rib(mesh, wall, &outline, field, false);
        }
    }

    /// The frame of the doorway in three steps, its two leaves, the frieze
    /// of red slabs over it.
    fn doorway(&self, parts: &mut Parts, wall: &Frame) {
        let mesh = &mut parts.marble;
        let grey = tint(PROCONNESIAN);
        let wide = JAMB.0 - DOOR.0;
        let sill = STEPS.1;
        for (from, to, out, light) in [
            (0.0, 0.3, 0.1, 0.93),
            (0.3, 0.68, 0.14, 1.0),
            (0.68, 1.0, 0.19, 0.96),
        ] {
            let (near, far) = (DOOR.0 + wide * from, DOOR.0 + wide * to);
            let (low, high) = (
                DOOR.1 + (JAMB.1 - DOOR.1) * from,
                DOOR.1 + (JAMB.1 - DOOR.1) * to,
            );
            let tone = shade(grey, light);
            for hand in [-1.0_f32, 1.0] {
                let x = (near.min(far) * hand, far.max(near) * hand);
                let x = (x.0.min(x.1), x.0.max(x.1));
                boxed(mesh, wall, (x, (sill, high), (0.0, out)), marble(), tone);
            }
            boxed(
                mesh,
                wall,
                ((-near, near), (low, high), (0.0, out)),
                marble(),
                tone,
            );
        }
        // The reveal, a forearm deep, and the leaves behind it.
        let opening = oblong((-DOOR.0, DOOR.0), (sill, DOOR.1));
        edges(
            mesh,
            wall,
            &opening,
            (-0.32, 0.1),
            -1.0,
            (marble(), shade(grey, 0.62)),
        );
        // What one sees between them.
        let dark = shade(WALNUT, 0.12);
        upright(&mut parts.wood, wall, &opening, -0.34, 1.2, dark);
        for hand in [-1.0_f32, 1.0] {
            let x = if hand < 0.0 {
                (-DOOR.0, -0.004)
            } else {
                (0.004, DOOR.0)
            };
            upright(
                &mut parts.wood,
                wall,
                &oblong(x, (sill, DOOR.1)),
                -0.32,
                1.2,
                WALNUT,
            );
            for (low, high) in [(0.55, 1.45), (1.65, 2.55), (2.75, 3.65), (3.85, 4.5)] {
                let panel = oblong((x.0 + 0.16, x.1 - 0.16), (low, high));
                plate(
                    &mut parts.wood,
                    wall,
                    &panel,
                    (-0.32, -0.29),
                    1.2,
                    shade(WALNUT, 0.92),
                );
                let field = oblong((x.0 + 0.24, x.1 - 0.24), (low + 0.08, high - 0.08));
                plate(
                    &mut parts.wood,
                    wall,
                    &field,
                    (-0.29, -0.27),
                    1.2,
                    shade(WALNUT, 1.12),
                );
            }
        }
        let mesh = &mut parts.marble;
        // A frame of green stone, red slabs in it.
        let mut rng = self.chance(0xF21D);
        let bed = oblong((-JAMB.0, JAMB.0), (JAMB.1, FRIEZE.1 + 0.04));
        let edge = (marble(), shade(tint(SERPENTINE), 0.5));
        edges(mesh, wall, &bed, (0.0, 0.112), 1.0, edge);
        let green = shade([1.0; 4], 0.62);
        let carving = &mut parts.carving;
        inlaid(
            carving,
            wall,
            &bed,
            (0.112, Carving::Green),
            &mut rng,
            green,
        );
        for x in [(-1.78, -1.04), (-0.9, -0.03), (0.0, 0.88), (1.02, 1.78)] {
            let slab = oblong(x, (FRIEZE.0 + 0.02, FRIEZE.1 - 0.02));
            inlaid(
                carving,
                wall,
                &slab,
                (0.118, Carving::Red),
                &mut rng,
                [1.0; 4],
            );
        }
    }

    /// The two slopes of the pediment, with eggs and teeth up them.
    fn raking(parts: &mut Parts, wall: &Frame) {
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let honey = tint(HONEY);
        let (half, _, top, apex, out) = PEDIMENT;
        let side = Surface::Carving.tile_metres();
        // The slopes: from the tips of the cornice to the apex.
        let rise = (apex - top) / half;
        let thick = RAKING;
        for hand in [-1.0_f32, 1.0] {
            for (down, deep, z, light) in [
                (0.0, 0.17, out, 1.0),
                (0.17, 0.3, out - 0.1, 0.9),
                (0.3, 0.37, out - 0.17, 0.9),
                (0.37, thick, out - 0.25, 0.94),
            ] {
                let line = |x: f32, down: f32| (x * hand, apex - rise * x - down);
                // The lower edge meets the cornice before the tip.
                let end = |down: f32| half - down / rise;
                let slope = [
                    line(0.0, down),
                    line(0.0, deep),
                    line(end(deep), deep),
                    line(end(down), down),
                ];
                let mut outline = slope.to_vec();
                if area(&outline) < 0.0 {
                    outline.reverse();
                }
                plate(
                    mesh,
                    wall,
                    &outline,
                    (0.0, z),
                    marble(),
                    shade(honey, light),
                );
            }
            // Eggs and teeth up the slope, on the two bands under the first.
            for (down, deep, z, piece) in [
                (0.175, 0.295, out - 0.096, Carving::Eggs),
                (0.3, 0.37, out - 0.166, Carving::Teeth),
            ] {
                let point = |x: f32, down: f32| wall.at(x * hand, apex - rise * x - down, z);
                let (near, far) = (0.02, half - deep / rise);
                let long = (far - near) * (1.0 + rise * rise).sqrt() / side;
                let corners = [
                    point(far, deep),
                    point(near, deep),
                    point(near, down),
                    point(far, down),
                ];
                if hand < 0.0 {
                    endless(carving, corners, piece, (0.0, long), honey);
                } else {
                    let [a, b, c, d] = corners;
                    endless(carving, [b, a, d, c], piece, (0.0, long), honey);
                }
            }
        }
    }

    /// The bands under the pediment, its cornice, its two slopes, and the
    /// green disc in it.
    fn pediment(&self, parts: &mut Parts, wall: &Frame) {
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let honey = tint(HONEY);
        let (half, foot, top, apex, out) = PEDIMENT;
        // Each band a little wider and further out than the one below.
        for (reach, low, high, deep, light) in [
            (JAMB.0 + 0.06, FRIEZE.1 + 0.04, 5.94, 0.17, 0.9),
            (JAMB.0 + 0.16, 5.94, 6.04, 0.22, 1.0),
            (JAMB.0 + 0.26, 6.04, 6.18, 0.28, 0.94),
            (JAMB.0 + 0.36, 6.18, foot, 0.36, 0.86),
            (half, foot, top, out, 0.98),
        ] {
            boxed(
                mesh,
                wall,
                ((-reach, reach), (low, high), (0.0, deep)),
                marble(),
                shade(honey, light),
            );
            let under = [(-reach, 0.0), (reach, 0.0), (reach, deep), (-reach, deep)]
                .map(|(x, z)| wall.at(x, low, z));
            flat(
                mesh,
                &under,
                (-Vec3::Y, wall.x),
                marble(),
                shade(honey, 0.6),
            );
        }
        // Teeth along two of the bands, eggs under the cornice.
        let side = Surface::Carving.tile_metres();
        for (reach, y, z, piece, scale) in [
            (JAMB.0 + 0.16, (5.96, 6.03), 0.224, Carving::Teeth, 1.0),
            (JAMB.0 + 0.26, (6.06, 6.16), 0.284, Carving::Teeth, 0.7),
            (JAMB.0 + 0.36, (6.2, 6.33), 0.364, Carving::Eggs, 1.0),
        ] {
            let corners = oblong((-reach, reach), y).map(|(x, y)| wall.at(x, y, z));
            let turns = (0.0, reach * 2.0 * scale / side);
            endless(carving, corners, piece, turns, honey);
        }
        Self::raking(parts, wall);
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        let thick = RAKING;
        let field = [
            (-half + 0.9, top),
            (half - 0.9, top),
            (0.0, apex - thick + 0.02),
        ];
        upright(mesh, wall, &field, 0.16, marble(), shade(honey, 1.02));
        let at = (0.0, 6.88);
        let disc = oval(at, (0.2, 0.2), 14);
        let rim = oval(at, (0.235, 0.235), 14);
        ring(mesh, wall, (&rim, &disc), (0.18, 0.2), honey);
        let mut rng = self.chance(0xD15C);
        let dark = shade([1.0; 4], 0.3);
        inlaid(
            carving,
            wall,
            &disc,
            (0.172, Carving::Green),
            &mut rng,
            dark,
        );
    }

    /// What hangs and stands beside the doorway: a garland of fruit under
    /// each end of the pediment, an oval of dark stone under it, a small
    /// disc, and a shell the salt has eaten.
    fn beside(&self, parts: &mut Parts, wall: &Frame) {
        let honey = tint(HONEY);
        let mut rng = self.chance(0xF2017);
        let (mesh, carving) = (&mut parts.marble, &mut parts.carving);
        for hand in [-1.0_f32, 1.0] {
            let x = 2.42 * hand;
            let stone = shade(honey, rng.range(1.0, 1.1));
            garland(carving, wall, x, (2.78, 6.1), hand > 0.0, stone);
            let (piece, light) = if hand < 0.0 {
                (Carving::Green, 0.35)
            } else {
                (Carving::Red, 0.75)
            };
            // The oval is a little under the middle of its picture.
            let square = ((x - 0.4, x + 0.4), (2.28 - 0.31, 2.28 + 0.43), 0.008);
            carved(carving, wall, Carving::Oval, square, stone);
            let slab = oval((x, 2.28), (0.35, 0.215), 22);
            inlaid(
                carving,
                wall,
                &slab,
                (0.014, piece),
                &mut rng,
                shade([1.0; 4], light),
            );
            let disc = oval((2.08 * hand, 5.55), (0.085, 0.085), 14);
            inlaid(
                carving,
                wall,
                &disc,
                (0.012, piece),
                &mut rng,
                shade([1.0; 4], light),
            );
            let rim = oval((2.08 * hand, 5.55), (0.115, 0.115), 14);
            ring(mesh, wall, (&rim, &disc), (0.0, 0.022), honey);
            let square = ((x - 0.34, x + 0.34), (1.4, 1.93), 0.008);
            carved(carving, wall, Carving::Shell, square, shade(stone, 0.86));
        }
    }

    /// The step between the two ends of the plinth and the sill on it.
    fn steps(&self, mesh: &mut MeshBuffer) {
        let shell = &self.measures.shell;
        let back = -shell.recess;
        let mut low = -0.3;
        for (z, y) in [
            (shell.plinth, STEPS.0),
            (back + rimini_domain::basilica::SILL, STEPS.1),
        ] {
            let half = shell.way_in;
            let count = 5_u8;
            for piece in 0..count {
                let at = |part: u8| -half + half * 2.0 * f32::from(part) / f32::from(count);
                let x = (at(piece), at(piece + 1));
                let tone = shade(self.stone, 0.84 + 0.05 * f32::from(piece * 3 % 4));
                upright(
                    mesh,
                    &self.frame,
                    &oblong(x, (low, y)),
                    z,
                    marble(),
                    shade(tone, 0.8),
                );
                let top = [(x.0, z), (x.1, z), (x.1, back), (x.0, back)]
                    .map(|(x, z)| self.frame.at(x, y, z));
                flat(mesh, &top, (Vec3::Y, self.frame.x), marble(), tone);
            }
            low = y - 0.02;
        }
    }
}

/// Twice the area of an outline: positive when it goes counter-clockwise.
pub(super) fn area(outline: &[Span]) -> f32 {
    (0..outline.len())
        .map(|at| {
            let (a, b) = (outline[at], outline[(at + 1) % outline.len()]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// A lozenge of pale marble in a raised frame, in a field of the grid;
/// returns the outline of the round slab in its middle.
fn lozenge(
    mesh: &mut MeshBuffer,
    wall: &Frame,
    (x, y): Span,
    (a, b): Span,
    pale: Tint,
) -> Vec<Span> {
    let shape = |part: f32| {
        [
            (x + a * part, y),
            (x, y + b * part),
            (x - a * part, y),
            (x, y - b * part),
        ]
    };
    let (outer, crest, inner) = (shape(0.98), shape(0.9), shape(0.76));
    plate(mesh, wall, &outer, (0.012, 0.03), marble(), pale);
    ring(
        mesh,
        wall,
        (&outer, &crest),
        (0.03, 0.052),
        shade(pale, 0.96),
    );
    ring(
        mesh,
        wall,
        (&crest, &inner),
        (0.052, 0.032),
        shade(pale, 0.84),
    );
    let reach = a.min(b) * 0.36;
    let rim = oval((x, y), (reach * 1.22, reach * 1.22), 18);
    let disc = oval((x, y), (reach, reach), 18);
    ring(mesh, wall, (&rim, &disc), (0.034, 0.048), shade(pale, 0.86));
    disc
}

/// The outline of a field of the grid, inside the half round.
fn flat_outline(round: &Round, across: Span, up: Span) -> Vec<Span> {
    inside(round, across, up)
        .iter()
        .map(|c| (c.0, c.1))
        .collect()
}

/// A rib between the fields: a flat band with a thread along either edge.
fn rib(mesh: &mut MeshBuffer, wall: &Frame, round: &Round, (x, y): (Span, Span), upright: bool) {
    let honey = tint(HONEY);
    let mut strip = |across: Span, up: Span, out: f32, tone: f32| {
        let field = flat_outline(round, across, up);
        if field.len() > 2 {
            plate(mesh, wall, &field, (0.0, out), marble(), shade(honey, tone));
        }
    };
    strip(x, y, 0.036, 0.93);
    let thread = 0.032;
    for part in [0.12, 0.88] {
        if upright {
            let at = x.0 + (x.1 - x.0) * part;
            strip((at - thread * 0.5, at + thread * 0.5), y, 0.056, 1.03);
        } else {
            let at = y.0 + (y.1 - y.0) * part;
            strip(x, (at - thread * 0.5, at + thread * 0.5), 0.056, 1.03);
        }
    }
}

/// An upright oval in a pale ring; returns the outline of its slab.
fn rimmed(mesh: &mut MeshBuffer, wall: &Frame, at: Span, pale: Tint) -> Vec<Span> {
    let [outer, crest, inner] =
        [(0.32, 0.5), (0.285, 0.455), (0.23, 0.39)].map(|reach| oval(at, reach, 22));
    ring(mesh, wall, (&outer, &crest), (0.03, 0.056), pale);
    ring(
        mesh,
        wall,
        (&crest, &inner),
        (0.056, 0.03),
        shade(pale, 0.86),
    );
    let edge = (marble(), shade(pale, 0.8));
    edges(mesh, wall, &outer, (0.0, 0.03), 1.0, edge);
    inner
}

/// A hanging garland, tip down: a round bundle with the picture of its fruit
/// wrapped on it.
fn garland(
    mesh: &mut MeshBuffer,
    wall: &Frame,
    x: f32,
    (low, high): Span,
    second: bool,
    stone: Tint,
) {
    const ROWS: u8 = 20;
    const TURNS: u8 = 8;
    let piece = Carving::Fruit(second);
    let [_, _, long, wide] = piece.place();
    let mut last: Option<Vec<u32>> = None;
    for row in 0..=ROWS {
        let part = f32::from(row) / f32::from(ROWS);
        // As the picture swells: from a point to its full width.
        let grown = (part * long / 0.42).min(1.0);
        let half = 0.052 + 0.115 * grown * grown * (3.0 - 2.0 * grown);
        let ring: Vec<u32> = (0..=TURNS)
            .map(|turn| {
                let (sin, cos) = sin_cos(PI * f32::from(turn) / f32::from(TURNS));
                let at = wall.at(
                    x + half * cos,
                    low + (high - low) * part,
                    0.004 + half * sin * 0.72,
                );
                // Its length runs along the sheet: up the wall is to the right.
                let uv = piece.at(part, 0.5 + half * cos / wide);
                let normal = wall.x * cos + wall.z * (sin + 0.12);
                mesh.vertex_along(at, (normal, Vec3::Y), Vec2::from_array(uv), stone)
            })
            .collect();
        if let Some(below) = last {
            for at in 1..ring.len() {
                mesh.face(below[at], below[at - 1], ring[at - 1]);
                mesh.face(below[at], ring[at - 1], ring[at]);
            }
        }
        last = Some(ring);
    }
}

/// The outline of an opening with a round head, for whoever needs one.
pub(super) fn round_headed(axis: f32, half: f32, (sill, springing): Span, steps: u8) -> Vec<Span> {
    let mut points = arch(axis, half, springing, sill, steps);
    points.reverse();
    points
}

/// The lantern of wrought iron that hangs from the pediment before the
/// lintel: a cage of eight bent bars around a square of green glass, on a
/// chain, with a gilded ring under it.
fn lantern(parts: &mut Parts, wall: &Frame) {
    // Its middle, how far from the wall, its top and its foot.
    let (x, z) = (-0.08, 0.38);
    let (hook, crown, foot) = (PEDIMENT.1, 5.72, 4.93);
    let at = |out: f32, turn: f32, y: f32| {
        let (sin, cos) = sin_cos(turn);
        wall.at(x + out * cos, y, z + out * sin)
    };
    let iron = &mut parts.iron;
    let ends = (at(0.0, 0.0, hook), at(0.0, 0.0, crown));
    crate::turned::bar(iron, ends.0, ends.1, (0.009, 0.009), 4, super::IRON);
    // From the crown out, down and in again, as a share of its height.
    let bend = [
        (0.02, 1.0),
        (0.11, 0.86),
        (0.13, 0.66),
        (0.2, 0.34),
        (0.24, 0.2),
        (0.05, 0.0),
    ];
    for step in 0..8_u8 {
        let turn = TAU * f32::from(step) / 8.0;
        for pair in bend.windows(2) {
            let point = |(out, up): Span| at(out, turn, foot + (crown - foot) * up);
            let ends = (point(pair[0]), point(pair[1]));
            crate::turned::bar(iron, ends.0, ends.1, (0.008, 0.008), 4, super::IRON);
        }
    }
    for (out, up, thick, tint) in [
        (0.13, 0.86, 0.01, super::IRON),
        (0.21, 0.3, 0.012, super::IRON),
        (0.24, 0.2, 0.016, [0.32, 0.19, 0.06, 1.0]),
    ] {
        for step in 0..12_u8 {
            let turn = |step: u8| TAU * f32::from(step) / 12.0;
            let y = foot + (crown - foot) * up;
            let ends = (at(out, turn(step), y), at(out, turn(step + 1), y));
            crate::turned::bar(iron, ends.0, ends.1, (thick, thick), 4, tint);
        }
    }
    let glass = [0.05, 0.3, 0.31, 1.0];
    let (low, high) = (foot + 0.25, foot + 0.52);
    let half = 0.1;
    for side in [
        [(-half, half), (half, half)],
        [(half, half), (half, -half)],
        [(half, -half), (-half, -half)],
        [(-half, -half), (-half, half)],
    ] {
        let point = |(across, out): Span, y: f32| wall.at(x + across, y, z + out);
        let [a, b] = side;
        let corners = [point(a, low), point(b, low), point(b, high), point(a, high)];
        let along = corners[1] - corners[0];
        flat(
            &mut parts.glass,
            &corners,
            (along.cross(Vec3::Y), along),
            marble(),
            glass,
        );
    }
}
