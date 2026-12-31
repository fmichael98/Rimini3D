//! The bell tower on the left of the church: a brick shaft with a pilaster
//! at each corner and one up the middle of each face, a cell with a double
//! window on every side, a cornice on brackets, and over it a drum with
//! eight sides, a dome of the same and a small lantern with a cross.

use glam::Vec3;
use rimini_domain::math::{PI, sin_cos};

use super::kit::{arch, boxed, disc, edge, flat, marble, oblong, old_bricks, plate, upright};
use super::{IRON, NIGHT, Parts, Site, Span};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::monuments::Frame;
use crate::turned::bar;

/// An eighth of a turn.
const EIGHTH: f32 = PI / 4.0;
/// The pilasters of the corners: how wide, how far out; the one in the
/// middle: half how wide.
const CORNER: Span = (0.95, 0.14);
const MIDDLE: f32 = 0.2;
/// The double window: half how wide the arch over it is, half how wide each
/// light is, how far its axis is from the middle.
const LIGHTS: (f32, f32, f32) = (1.42, 0.5, 0.64);
/// The cornice: how far out it comes, how high it is, how high its frieze.
const CORNICE: (f32, f32, f32) = (0.72, 0.62, 0.7);
/// The levels of the dome, against its width and from its foot to its top.
const DOME: [Span; 7] = [
    (1.0, 0.0),
    (1.0, 0.22),
    (0.96, 0.42),
    (0.86, 0.62),
    (0.7, 0.8),
    (0.5, 0.93),
    (0.4, 1.0),
];

/// The lantern, in parts of half the drum and of its own height: a slab, a
/// waist, another slab, a point.
const LANTERN: [Span; 11] = [
    (0.4, 0.0),
    (0.43, 0.08),
    (0.43, 0.14),
    (0.26, 0.24),
    (0.18, 0.52),
    (0.16, 0.6),
    (0.27, 0.68),
    (0.27, 0.73),
    (0.15, 0.82),
    (0.09, 0.95),
    (0.0, 1.0),
];
/// The smooth shell of the dome, a red gone brown.
const DOME_RED: Tint = [0.2, 0.09, 0.062, 1.0];

impl Site<'_> {
    /// The whole tower, from the roof it comes out of.
    pub(super) fn bell_tower(&self, parts: &mut Parts) {
        let bell = &self.measures.bell;
        let [string, sill, crown, top, drum, dome, tip, cross] = bell.heights;
        let low = self.measures.heights.plinth + 6.0;
        let half = bell.side * 0.5;
        let brick = self.brick_as([1.45, 1.3, 1.15]);
        for side in 0..4_u8 {
            let (sin, cos) = sin_cos(EIGHTH * 2.0 * f32::from(side));
            let out = self.frame.z * cos + self.frame.x * sin;
            let face = Frame {
                origin: self.frame.at(bell.at.0, 0.0, bell.at.1) + out * half,
                x: Vec3::Y.cross(out),
                z: out,
            };
            self.shaft(parts, &face, half, (low, string, sill, crown, top), brick);
        }
        self.bell_cornice(parts, half, top, brick);
        self.lantern(parts, (top, drum, dome, tip, cross), half, brick);
    }

    /// A face of the shaft.
    fn shaft(
        &self,
        parts: &mut Parts,
        face: &Frame,
        half: f32,
        (low, string, sill, crown, top): (f32, f32, f32, f32, f32),
        brick: Tint,
    ) {
        let mesh = &mut parts.old;
        let frieze = top - CORNICE.1 - CORNICE.2;
        let (reach, _, _) = LIGHTS;
        let springing = crown - reach;
        upright(
            mesh,
            face,
            &oblong((-half, half), (low, sill)),
            0.0,
            old_bricks(),
            brick,
        );
        // Around the double window.
        for x in [(-half, -reach), (reach, half)] {
            upright(
                mesh,
                face,
                &oblong(x, (sill, frieze)),
                0.0,
                old_bricks(),
                brick,
            );
        }
        let head = arch(0.0, reach, springing, springing, 12);
        for pair in head.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            upright(
                mesh,
                face,
                &[a, b, (b.0, frieze), (a.0, frieze)],
                0.0,
                old_bricks(),
                brick,
            );
            edge(
                mesh,
                face,
                (a, b),
                (-0.28, 0.0),
                1.0,
                (old_bricks(), shade(brick, 0.7)),
            );
        }
        for (x, way) in [(-reach, 1.0_f32), (reach, -1.0)] {
            let line = if way > 0.0 {
                ((x, sill), (x, springing))
            } else {
                ((x, springing), (x, sill))
            };
            edge(
                mesh,
                face,
                line,
                (-0.28, 0.0),
                1.0,
                (old_bricks(), shade(brick, 0.72)),
            );
        }
        self.lights(parts, face, (sill, springing, crown), brick);
        strings(parts, face, half, (low, string, frieze), brick);
    }

    /// The wall the two lights are cut in, a hand further in, and what is in
    /// it.
    fn lights(
        &self,
        parts: &mut Parts,
        face: &Frame,
        (sill, springing, crown): (f32, f32, f32),
        brick: Tint,
    ) {
        let mesh = &mut parts.old;
        let (reach, light, axis) = LIGHTS;
        let back = -0.28;
        let small = springing + 0.1;
        for hand in [-1.0_f32, 1.0] {
            let middle = axis * hand;
            for (x, y) in [
                ((middle - light - 0.3, middle - light), (sill, small)),
                ((middle + light, middle + light + 0.3), (sill, small)),
            ] {
                let x = (x.0.max(-reach), x.1.min(reach));
                if x.1 - x.0 > 0.02 && x.0.abs().min(x.1.abs()) > light * 0.4 {
                    upright(
                        mesh,
                        face,
                        &oblong(x, y),
                        back,
                        old_bricks(),
                        shade(brick, 0.9),
                    );
                }
            }
            let round = arch(middle, light, small, small, 10);
            for pair in round.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let lid = |x: f32| springing + (reach * reach - x * x).max(0.0).sqrt();
                upright(
                    mesh,
                    face,
                    &[a, b, (b.0, lid(b.0).max(b.1)), (a.0, lid(a.0).max(a.1))],
                    back,
                    old_bricks(),
                    shade(brick, 0.9),
                );
            }
        }
        let between = [
            (-axis + light, small),
            (axis - light, small),
            (axis - light, crown - 0.1),
            (-axis + light, crown - 0.1),
        ];
        upright(mesh, face, &between, back, old_bricks(), shade(brick, 0.9));
        disc(
            &mut parts.glass,
            face,
            (0.0, crown - 0.62),
            (0.2, 0.2),
            back + 0.01,
            12,
            NIGHT,
        );
        self.cell(parts, face, (sill, small, crown));
    }

    /// The dark of the cell, the bells one makes out in it, the small column
    /// between the lights and the sill under them.
    fn cell(&self, parts: &mut Parts, face: &Frame, (sill, small, crown): (f32, f32, f32)) {
        let (reach, _, axis) = LIGHTS;
        let cell = oblong((-reach, reach), (sill, crown));
        upright(&mut parts.glass, face, &cell, -1.1, marble(), NIGHT);
        let bronze = [0.05, 0.06, 0.05, 1.0];
        bar(
            &mut parts.iron,
            face.at(-axis, sill + 0.35, -0.85),
            face.at(-axis, sill + 1.1, -0.85),
            (0.36, 0.2),
            8,
            bronze,
        );
        bar(
            &mut parts.iron,
            face.at(axis, sill + 0.5, -0.85),
            face.at(axis, sill + 1.1, -0.85),
            (0.28, 0.16),
            8,
            bronze,
        );
        // The small column between the lights, and the sill under them.
        let white = shade(self.stone, 0.95);
        bar(
            &mut parts.marble,
            face.at(0.0, sill + 0.12, -0.16),
            face.at(0.0, small - 0.16, -0.16),
            (0.075, 0.065),
            8,
            white,
        );
        boxed(
            &mut parts.marble,
            face,
            ((-0.13, 0.13), (small - 0.18, small + 0.02), (-0.3, -0.03)),
            marble(),
            white,
        );
        boxed(
            &mut parts.marble,
            face,
            ((-0.11, 0.11), (sill, sill + 0.13), (-0.28, -0.05)),
            marble(),
            white,
        );
        boxed(
            &mut parts.marble,
            face,
            (
                (-reach - 0.12, reach + 0.12),
                (sill - 0.14, sill),
                (-0.3, 0.07),
            ),
            marble(),
            white,
        );
    }

    /// The frieze, a line of pale stone, and the cornice on its brackets.
    fn bell_cornice(&self, parts: &mut Parts, half: f32, top: f32, brick: Tint) {
        let bell = &self.measures.bell;
        let foot = top - CORNICE.1;
        let square = |reach: f32| {
            [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                .map(|(x, z): Span| (bell.at.0 + x * reach, bell.at.1 + z * reach))
        };
        let lift = |mesh: &mut MeshBuffer, reach: Span, y: Span, tone: Tint, tile: f32| {
            let (low, high) = (square(reach.0), square(reach.1));
            for side in 0..4 {
                let next = (side + 1) % 4;
                let corners = [
                    self.frame.at(low[side].0, y.0, low[side].1),
                    self.frame.at(low[next].0, y.0, low[next].1),
                    self.frame.at(high[next].0, y.1, high[next].1),
                    self.frame.at(high[side].0, y.1, high[side].1),
                ];
                let mut away =
                    (corners[0] + corners[1]) * 0.5 - self.frame.at(bell.at.0, y.0, bell.at.1);
                away = away.normalize_or(Vec3::X) * (y.1 - y.0) - Vec3::Y * (reach.1 - reach.0);
                flat(mesh, &corners, (away, corners[1] - corners[0]), tile, tone);
            }
        };
        let out = half + 0.02;
        let white = shade(self.stone, 0.9);
        lift(
            &mut parts.old,
            (out, out),
            (foot - CORNICE.2, foot),
            shade(brick, 0.95),
            old_bricks(),
        );
        lift(
            &mut parts.marble,
            (out + 0.16, out + 0.16),
            (foot - CORNICE.2, foot - CORNICE.2 + 0.07),
            white,
            marble(),
        );
        lift(
            &mut parts.old,
            (out, out + 0.14),
            (foot - 0.08, foot),
            shade(brick, 0.8),
            old_bricks(),
        );
        let wide = half + CORNICE.0;
        lift(
            &mut parts.old,
            (out + 0.14, wide - 0.1),
            (foot + 0.26, foot + 0.3),
            shade(brick, 0.5),
            old_bricks(),
        );
        lift(
            &mut parts.old,
            (out + 0.14, out + 0.14),
            (foot, foot + 0.28),
            shade(brick, 0.75),
            old_bricks(),
        );
        lift(
            &mut parts.old,
            (wide - 0.1, wide),
            (foot + 0.3, foot + 0.44),
            shade(brick, 0.86),
            old_bricks(),
        );
        lift(
            &mut parts.marble,
            (wide, wide),
            (foot + 0.44, top),
            shade(self.stone, 0.72),
            marble(),
        );
        let lid = square(wide).map(|(x, z)| self.frame.at(x, top, z));
        flat(
            &mut parts.old,
            &lid,
            (Vec3::Y, self.frame.x),
            old_bricks(),
            shade(brick, 0.7),
        );
        self.brackets(&mut parts.old, half, foot, brick);
    }

    /// The brackets under the cornice, fifteen on a side.
    fn brackets(&self, mesh: &mut MeshBuffer, half: f32, foot: f32, brick: Tint) {
        let bell = &self.measures.bell;
        let out = half + 0.02;
        for side in 0..4_u8 {
            let (sin, cos) = sin_cos(EIGHTH * 2.0 * f32::from(side));
            let way = self.frame.z * cos + self.frame.x * sin;
            let face = Frame {
                origin: self.frame.at(bell.at.0, 0.0, bell.at.1) + way * (out + 0.14),
                x: Vec3::Y.cross(way),
                z: way,
            };
            for step in 0..15_u8 {
                let x = (f32::from(step) - 7.0) * (half * 2.0 + 0.5) / 15.0;
                boxed(
                    mesh,
                    &face,
                    (
                        (x - 0.08, x + 0.08),
                        (foot + 0.05, foot + 0.27),
                        (0.0, 0.36),
                    ),
                    old_bricks(),
                    shade(brick, 0.92),
                );
            }
        }
    }

    /// Drum, dome, lantern, ball and cross.
    fn lantern(
        &self,
        parts: &mut Parts,
        (top, drum, dome, tip, cross): (f32, f32, f32, f32, f32),
        half: f32,
        brick: Tint,
    ) {
        let bell = &self.measures.bell;
        let wide = half * 0.92;
        let ring = |reach: f32, y: f32| -> [Vec3; 9] {
            core::array::from_fn(|at| {
                let (sin, cos) = sin_cos(EIGHTH * (at as f32 + 0.5));
                let reach = reach / sin_cos(EIGHTH * 0.5).1;
                self.frame
                    .at(bell.at.0 + reach * cos, y, bell.at.1 + reach * sin)
            })
        };
        let skin =
            |mesh: &mut MeshBuffer, low: (f32, f32), high: (f32, f32), tone: Tint, tile: f32| {
                let (a, b) = (ring(low.0, low.1), ring(high.0, high.1));
                for side in 0..8 {
                    let corners = [a[side], a[side + 1], b[side + 1], b[side]];
                    let middle = self.frame.at(bell.at.0, low.1, bell.at.1);
                    let away = ((a[side] + a[side + 1]) * 0.5 - middle).normalize_or(Vec3::X);
                    let toward = away * (high.1 - low.1) - Vec3::Y * (high.0 - low.0);
                    let light = if side % 2 == 0 { 1.0 } else { 0.92 };
                    flat(
                        mesh,
                        &corners,
                        (toward, a[side + 1] - a[side]),
                        tile,
                        shade(tone, light),
                    );
                }
            };
        let eaves = drum - 0.32;
        skin(
            &mut parts.old,
            (wide, top),
            (wide, eaves),
            brick,
            old_bricks(),
        );
        let white = shade(self.stone, 0.88);
        for (low, high) in [
            ((wide, eaves), (wide + 0.2, eaves + 0.14)),
            ((wide + 0.2, eaves + 0.14), (wide + 0.24, drum)),
            ((wide + 0.24, drum), (wide * 0.98, drum + 0.06)),
        ] {
            skin(&mut parts.marble, low, high, white, marble());
        }
        // A round-headed niche in every side of the drum.
        for side in 0..8_u8 {
            let (sin, cos) = sin_cos(EIGHTH * f32::from(side));
            let way = self.frame.x * cos + self.frame.z * sin;
            let face = Frame {
                origin: self.frame.at(bell.at.0, 0.0, bell.at.1) + way * wide,
                x: Vec3::Y.cross(way),
                z: way,
            };
            let niche = super::portal::round_headed(0.0, 0.42, (top + 0.75, top + 1.5), 8);
            upright(
                &mut parts.glass,
                &face,
                &niche,
                0.015,
                marble(),
                shade(brick, 0.12),
            );
        }
        let shell = DOME_RED;
        let high = dome - drum - 0.36;
        for pair in DOME.windows(2) {
            let level = |(out, up): Span| (wide * 0.98 * out, drum + 0.06 + up * high);
            skin(
                &mut parts.plaster,
                level(pair[0]),
                level(pair[1]),
                shell,
                Surface::Plaster.tile_metres(),
            );
        }
        let start = dome - 0.3;
        let rise = tip - start;
        for (at, pair) in LANTERN.windows(2).enumerate() {
            let level = |(out, up): Span| (wide * out, start + up * rise);
            let tone = if at == 1 || at == 6 { white } else { shell };
            skin(
                &mut parts.marble,
                level(pair[0]),
                level(pair[1]),
                tone,
                marble(),
            );
        }
        self.weathercock(&mut parts.iron, (tip, cross));
    }

    /// The ball and the cross on the point.
    fn weathercock(&self, mesh: &mut MeshBuffer, (tip, cross): Span) {
        let bell = &self.measures.bell;
        let foot = self.frame.at(bell.at.0, 0.0, bell.at.1);
        let up = |y: f32| foot + Vec3::Y * y;
        bar(mesh, up(tip - 0.05), up(cross), (0.03, 0.02), 5, IRON);
        let ball = tip + (cross - tip) * 0.28;
        for (low, high, radii) in [
            (-0.2, -0.1, (0.06, 0.18)),
            (-0.1, 0.1, (0.18, 0.18)),
            (0.1, 0.2, (0.18, 0.05)),
        ] {
            bar(mesh, up(ball + low), up(ball + high), radii, 8, IRON);
        }
        let arm = self.frame.x * 0.42;
        let beam = tip + (cross - tip) * 0.74;
        bar(
            mesh,
            up(beam) - arm,
            up(beam) + arm,
            (0.022, 0.022),
            5,
            IRON,
        );
    }
}

/// The pilasters at the corners and in the middle, and the string.
fn strings(
    parts: &mut Parts,
    face: &Frame,
    half: f32,
    (low, string, frieze): (f32, f32, f32),
    brick: Tint,
) {
    let (wide, out) = CORNER;
    let mesh = &mut parts.old;
    for hand in [-1.0_f32, 1.0] {
        let x = ((half + out) * hand, (half - wide) * hand);
        let x = (x.0.min(x.1), x.0.max(x.1));
        boxed(
            mesh,
            face,
            (x, (low, frieze - 0.12), (0.0, out)),
            old_bricks(),
            shade(brick, 0.97),
        );
        boxed(
            mesh,
            face,
            (x, (frieze - 0.12, frieze + 0.1), (0.0, out + 0.07)),
            old_bricks(),
            shade(brick, 0.86),
        );
    }
    boxed(
        mesh,
        face,
        ((-MIDDLE, MIDDLE), (low, string + 0.5), (0.0, out)),
        old_bricks(),
        shade(brick, 0.95),
    );
    let tip = [
        (-MIDDLE, string + 0.5),
        (MIDDLE, string + 0.5),
        (0.0, string + 1.3),
    ];
    plate(
        mesh,
        face,
        &tip,
        (0.0, out),
        old_bricks(),
        shade(brick, 0.9),
    );
    let wide = half + out + 0.05;
    boxed(
        mesh,
        face,
        (
            (-wide, wide),
            (string - 0.09, string + 0.09),
            (0.0, out + 0.05),
        ),
        old_bricks(),
        shade(brick, 0.82),
    );
}
