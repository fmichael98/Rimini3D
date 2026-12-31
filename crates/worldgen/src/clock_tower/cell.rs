//! The cell of the bells: four walls of brick, each open in a Serlian
//! window. Its lintels rest on a column and on a pier to each side, and one
//! sees through between the two; the arch springs from the lintels.

use super::{
    BRICK, Bed, CORNICE, DARK, Frame, MeshBuffer, PANEL, Parts, SALMON, STONE, Shading, Vec2, Vec3,
    Work, around, bar, block, curve, cyma, intrados, moulding, shade, sweep,
};

/// How thick its walls are, as a part of the side.
const WALL: f32 = 0.12;
/// How far from the arch the pier at the end of a lintel ends, and how wide
/// that pier is.
const PIER: (f32, f32) = (0.56, 0.14);
/// The columns: how thick.
const COLUMN: f32 = 0.135;
/// The ring of stone around the arch: how wide, how far out.
const RING: (f32, f32) = (0.25, 0.05);
/// The lintels, and the blocks under columns and piers: how high.
const LINTEL: f32 = 0.33;
const FOOT: f32 = 0.68;
/// How far apart the bars of a railing are, how high it is, how far it
/// swells out.
const RAILING: (f32, f32, f32) = (0.13, 1.15, 0.16);

/// One of the four sides: what is where across it.
struct Side {
    frame: Frame,
    /// The clear half of the arch, and where the stone ends.
    half: f32,
    end: f32,
    /// Its floor, the top of the lintels.
    from: f32,
    springing: f32,
}

impl Work<'_> {
    pub(super) fn cell(&self, parts: &mut Parts) {
        let [_, from, to, _] = self.tower.levels();
        let to = to - CORNICE.1;
        let (wide, springing) = self.survey.bells;
        let half = wide * 0.5;
        for frame in self.faces() {
            let side = Side {
                frame,
                half,
                end: half + PIER.0,
                from,
                springing,
            };
            self.wall(&side, parts, to);
            self.opening(&side, parts);
            self.railing(&side, &mut parts.iron);
        }
        // Its floor and its ceiling.
        let inside = self.half - 0.05;
        let reach = (-inside, inside);
        for y in [(from - 0.02, from + 0.01), (to - 0.05, to)] {
            block(
                &self.frame,
                &mut parts.plaster,
                (reach, y, reach),
                shade(SALMON, 0.85),
            );
        }
        let hang = (springing - 0.25, 0.62);
        Self::bell(&mut parts.bronze, self.tower.centre(), hang);
    }

    /// The brick of a side, with its panel, and the plaster on its inside.
    fn wall(&self, side: &Side, parts: &mut Parts, to: f32) {
        let (margin, more, deep) = PANEL;
        let half = self.half;
        let thick = half * 2.0 * WALL;
        let (from, ring) = (side.from, side.half + RING.0);
        let outer = half - margin;
        let inner = outer - more;
        let (high, low) = (to - 0.45, to - 0.68);
        let brick = &mut parts.brick;
        let mut out = half;
        for ((a, top), (b, under)) in [((half, to), (outer, high)), ((outer, high), (inner, low))] {
            for (x0, x1) in [(-a, -b), (b, a)] {
                let jamb = [(x0, from), (x1, from), (x1, under), (x0, under)];
                side.frame.upright(brick, 1.0, out, &jamb, BRICK);
                let x = if x0 < 0.0 { x1 } else { x0 };
                let step = [
                    side.frame.at(x, from, out),
                    side.frame.at(x, under, out),
                    side.frame.at(x, under, out - deep),
                    side.frame.at(x, from, out - deep),
                ];
                let inwards = side.frame.x * -x;
                Frame::panel(brick, step, inwards, side.frame.z, shade(BRICK, 0.8));
            }
            let head = [(-a, under), (a, under), (a, top), (-a, top)];
            side.frame.upright(brick, 1.0, out, &head, BRICK);
            let step = [
                side.frame.at(-b, under, out),
                side.frame.at(b, under, out),
                side.frame.at(b, under, out - deep),
                side.frame.at(-b, under, out - deep),
            ];
            Frame::panel(brick, step, -Vec3::Y, side.frame.z, shade(BRICK, 0.6));
            out -= deep;
        }
        // Around the arch, over the lintels: outside in brick, inside in plaster.
        let arch = curve(0.0, ring, side.springing, ring);
        let within = half - thick;
        for (mesh, way, z, wide, top, tint) in [
            (&mut parts.brick, 1.0, out, inner, low, BRICK),
            (&mut parts.plaster, -1.0, within, within, to, SALMON),
        ] {
            for (x0, x1) in [(-wide, -ring), (ring, wide)] {
                let over = [
                    (x0, side.springing),
                    (x1, side.springing),
                    (x1, top),
                    (x0, top),
                ];
                side.frame.upright(mesh, way, z, &over, tint);
            }
            for pair in arch.windows(2) {
                let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
                let over = [(x0, y0), (x1, y1), (x1, top), (x0, top)];
                side.frame.upright(mesh, way, z, &over, tint);
            }
            for (x0, x1) in [(-wide, -side.end), (side.end, wide)] {
                let jamb = [
                    (x0, side.from),
                    (x1, side.from),
                    (x1, side.springing),
                    (x0, side.springing),
                ];
                side.frame.upright(mesh, way, z, &jamb, tint);
            }
        }
    }

    /// The stone of a side: the arch and what carries it.
    fn opening(&self, side: &Side, parts: &mut Parts) {
        let (half, springing, from) = (side.half, side.springing, side.from);
        let front = self.half + RING.1;
        let back = self.half * (1.0 - 2.0 * WALL) - 0.02;
        let stone = &mut parts.stone;
        let ring = half + RING.0;
        let (inner, outer) = (
            curve(0.0, half, springing, half),
            curve(0.0, ring, springing, ring),
        );
        let away = side.frame.at(0.0, springing, 0.0);
        for (a, b) in inner.windows(2).zip(outer.windows(2)) {
            let band = [a[0], a[1], b[1], b[0]];
            side.frame.upright(stone, 1.0, front, &band, STONE);
            side.frame
                .upright(stone, -1.0, back, &band, shade(STONE, 0.9));
            let deep = self.half - PANEL.2 * 2.0;
            let edge = [
                side.frame.at(b[0].0, b[0].1, front),
                side.frame.at(b[1].0, b[1].1, front),
                side.frame.at(b[1].0, b[1].1, deep),
                side.frame.at(b[0].0, b[0].1, deep),
            ];
            let out = side.frame.at(b[0].0, b[0].1, 0.0) - away;
            Frame::panel(stone, edge, out, side.frame.z, STONE);
        }
        let within = Frame {
            origin: side.frame.at(0.0, 0.0, f32::midpoint(front, back)),
            x: side.frame.x,
            z: side.frame.z,
        };
        let deep = (front - back) * 0.5;
        intrados(&within, stone, &inner, springing, deep, shade(STONE, 0.9));
        for hand in [-1.0_f32, 1.0] {
            let across = |near: f32, far: f32| {
                let (a, b) = (hand * near, hand * far);
                (a.min(b), a.max(b))
            };
            let column = half + COLUMN;
            let foot = (across(half - 0.04, side.end + 0.18), (from, from + FOOT));
            block(&side.frame, stone, (foot.0, foot.1, (back, front)), STONE);
            // The lintel: a flat bed, and its moulding turning around it.
            let bed = (
                across(half, side.end),
                (springing - LINTEL, springing),
                (back + 0.03, front - 0.02),
            );
            block(&side.frame, stone, bed, STONE);
            let (a, b) = across(half, side.end);
            let path = [
                (b, back + 0.03),
                (b, front - 0.02),
                (a, front - 0.02),
                (a, back + 0.03),
            ];
            let level = Bed::level(&side.frame, springing - LINTEL * 0.6);
            let profile = cyma((0.09, LINTEL * 0.6));
            moulding(stone, &level, &path, &profile, false, STONE);
            let at = side.frame.at(hand * column, 0.0, self.half - COLUMN);
            let (low, high) = (from + FOOT, springing - LINTEL);
            let shaft = [
                (COLUMN * 1.25, low),
                (COLUMN * 1.25, low + 0.05),
                (COLUMN, low + 0.12),
                (COLUMN * 0.86, high - 0.14),
                (COLUMN, high - 0.12),
                (COLUMN * 0.9, high - 0.09),
                (COLUMN * 1.3, high),
            ];
            sweep(
                stone,
                Vec2::new(at.x, -at.z),
                &around(Vec2::X, 12, 0.0),
                &shaft,
                Shading::Round,
                STONE,
            );
            let pier = (
                across(side.end - PIER.1, side.end),
                (from + FOOT, springing - LINTEL),
                (back + 0.05, front - 0.02),
            );
            block(&side.frame, stone, pier, shade(STONE, 0.97));
        }
    }

    /// The railing between the columns, that swells out over the cornice.
    fn railing(&self, side: &Side, iron: &mut MeshBuffer) {
        let (apart, high, swell) = RAILING;
        let bars = (side.half * 2.0 / apart).round().max(1.0) as usize;
        let z = self.half + 0.02;
        let at = |x: f32, up: f32, out: f32| side.frame.at(x, side.from + up, z + out);
        for index in 0..=bars {
            let x = -side.half + side.half * 2.0 * index as f32 / bars as f32;
            let path = [at(x, 0.0, 0.0), at(x, high * 0.35, swell), at(x, high, 0.0)];
            for pair in path.windows(2) {
                bar(iron, pair[0], pair[1], (0.011, 0.011), 4, DARK);
            }
        }
        let rail = (at(-side.half, high, 0.0), at(side.half, high, 0.0));
        bar(iron, rail.0, rail.1, (0.02, 0.02), 5, DARK);
    }

    /// A bell that hangs from `from`, `high` metres high.
    pub(super) fn bell(mesh: &mut MeshBuffer, at: Vec2, (from, high): (f32, f32)) {
        let profile = [
            (0.5, -1.0),
            (0.4, -0.85),
            (0.3, -0.5),
            (0.24, -0.15),
            (0.0, 0.0),
        ]
        .map(|(out, up)| (out * high, from + up * high));
        let ring = around(Vec2::X, 12, 0.0);
        sweep(mesh, at, &ring, &profile, Shading::Round, super::BRONZE);
    }
}
