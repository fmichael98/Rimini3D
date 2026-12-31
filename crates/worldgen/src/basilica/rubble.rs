//! The old wall where the marble was to go on, broken open and never
//! mended: thin bricks eaten by the rain, lime between them, a few stones,
//! brown above and rosy below. A sheet of eaten bricks over an uneven face,
//! and the bricks that still stand out of it one by one.

use glam::{Vec2, Vec3};

use super::kit::{flat, oblong, upright};
use super::{Parts, Site, Span};
use crate::mesh::{Surface, Tint, shade};
use crate::monuments::Frame;

/// The colour of it, from the street up: rosy, straw, brown where the rain
/// has washed the lime out.
const UP: [(f32, [f32; 3]); 6] = [
    (-1.4, [0.48, 0.34, 0.24]),
    (1.0, [0.56, 0.42, 0.29]),
    (2.4, [0.5, 0.39, 0.27]),
    (3.6, [0.41, 0.325, 0.225]),
    (5.6, [0.33, 0.275, 0.2]),
    (7.6, [0.4, 0.33, 0.24]),
];
/// How many squares the uneven face has across and up.
const SQUARES: (u8, u8) = (4, 15);
/// How many bricks and stones stand out of it.
const OUT: u8 = 210;

/// The colour at a height.
fn colour(y: f32) -> [f32; 3] {
    let mut last = UP[0];
    for next in UP {
        if y <= next.0 {
            let part = ((y - last.0) / (next.0 - last.0).max(1e-3)).clamp(0.0, 1.0);
            return core::array::from_fn(|i| last.1[i] + (next.1[i] - last.1[i]) * part);
        }
        last = next;
    }
    last.1
}

impl Site<'_> {
    /// The broken wall on the end of the marble, seen from behind.
    pub(super) fn rubble(&self, parts: &mut Parts, end: &Frame, across: Span, up: Span) {
        self.eaten(parts, end, across, up);
        let mut rng = self.chance(0x2B1E);
        let tile = Surface::Sandstone.tile_metres();
        for at in 0..OUT {
            let y = rng.range(up.0 + 0.1, up.1 - 0.12);
            // Most in the middle part, where they stand out in rows.
            let stone = at % 11 == 0;
            let (long, high) = if stone {
                (rng.range(0.2, 0.46), rng.range(0.14, 0.3))
            } else {
                (rng.range(0.13, 0.34), rng.range(0.035, 0.06))
            };
            let x = rng.range(across.0 + 0.04, across.1 - long - 0.02);
            let out = rng.range(0.07, if stone { 0.12 } else { 0.15 });
            let light = rng.range(0.72, 1.25);
            let [r, g, b] = if stone { [0.6, 0.53, 0.42] } else { colour(y) };
            let red = if y < 2.6 && !stone && rng.unit() < 0.35 {
                0.8
            } else {
                1.0
            };
            let tone: Tint = [r * light, g * light * red, b * light * red * red, 1.0];
            let (x, y) = ((x, x + long), (y, y + high));
            let mesh = &mut parts.rough;
            upright(mesh, end, &oblong(x, y), out, tile, tone);
            for (level, way, dim) in [(y.1, 1.0, 0.9), (y.0, -1.0, 0.4)] {
                let ledge = [
                    end.at(x.0, level, 0.0),
                    end.at(x.1, level, 0.0),
                    end.at(x.1, level, out),
                    end.at(x.0, level, out),
                ];
                flat(mesh, &ledge, (Vec3::Y * way, end.x), tile, shade(tone, dim));
            }
        }
    }

    /// The sheet of eaten bricks, bulging here and hollow there.
    fn eaten(&self, parts: &mut Parts, end: &Frame, across: Span, up: Span) {
        let mut rng = self.chance(0x2B1F);
        let mesh = &mut parts.eaten;
        let side = Surface::WornBrick.tile_metres();
        let (wide, tall) = SQUARES;
        let row: usize = usize::from(wide) + 1;
        let mut corners = Vec::with_capacity(row * (usize::from(tall) + 1));
        for step in 0..=tall {
            for place in 0..=wide {
                let x = across.0 + (across.1 - across.0) * f32::from(place) / f32::from(wide);
                let y = up.0 + (up.1 - up.0) * f32::from(step) / f32::from(tall);
                let edge = place == 0 || place == wide;
                let deep = if edge { 0.03 } else { rng.range(0.03, 0.1) };
                let light = rng.range(0.82, 1.14) / rimini_materials::MIXED;
                let [r, g, b] = colour(y).map(|part| part * light);
                let uv = Vec2::new(x, -y) / side;
                corners.push(mesh.vertex_along(
                    end.at(x, y, deep),
                    (end.z, end.x),
                    uv,
                    [r, g, b, 1.0],
                ));
            }
        }
        for step in 0..usize::from(tall) {
            for place in 0..usize::from(wide) {
                let a = step * row + place;
                let four = [
                    corners[a],
                    corners[a + 1],
                    corners[a + row + 1],
                    corners[a + row],
                ];
                mesh.face(four[0], four[1], four[2]);
                mesh.face(four[0], four[2], four[3]);
            }
        }
    }
}
