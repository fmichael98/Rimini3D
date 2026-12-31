//! What is carved on a gate that lost some of it: the band around the arch
//! and its vault stone by stone, the columns drum by drum, the mouldings
//! only where they still run, the podium in the lengths it was laid in.

use core::f32::consts::PI;

use glam::{Vec2, Vec3};
use rimini_domain::math::{asin, sin_cos};
use rimini_domain::rng::DetRng;
use rimini_domain::ruin::{Drum, FaceRuin, Make, Piece, Shade, Stretch, Voussoir};

use super::stones::{Mason, Side, Skin, cleft, over};
use super::{MODILLION, RAKING, Site, block, entablature_profiles, quad};
use crate::arcade::moulding::{Bed, sweep, sweep_between};
use crate::mesh::{MeshBuffer, Tint, shade};
use crate::monuments::Frame;

/// The band around the arch, from the arch outwards: how far (in parts of
/// its width), how far out of the wall. Three fasciae and a round.
const BAND: [(f32, f32); 8] = [
    (0.0, 0.0),
    (0.31, 0.0),
    (0.355, 0.035),
    (0.66, 0.035),
    (0.71, 0.075),
    (0.84, 0.078),
    (0.92, 0.12),
    (1.0, 0.09),
];
/// How far apart the stones of the band are, in degrees.
const JOINT: f32 = 0.16;
/// A piece of the band is drawn straight for so many degrees at most.
const STRAIGHT: f32 = 6.5;
/// The sides a drum is drawn with where it has no flutes.
const AROUND: u8 = 10;
/// The faces of one that broke: its planes are small.
const AROUND_A_BREAK: u8 = 13;
/// How deep a flute is, as a part of the radius: whole and nearly gone.
const FLUTES: (f32, f32) = (0.1, 0.04);
/// How much thinner a shaft is at its top.
const THINNER: f32 = 0.86;
/// The base: two rounds and a hollow, in parts of the radius and of its
/// height.
const BASE: [(f32, f32); 8] = [
    (1.36, 0.0),
    (1.36, 0.28),
    (1.22, 0.36),
    (1.1, 0.5),
    (1.1, 0.58),
    (1.2, 0.66),
    (1.2, 0.84),
    (1.0, 1.0),
];
/// What is left of a base whose mouldings broke off.
const STUMP: [(f32, f32); 6] = [
    (1.42, 0.0),
    (1.46, 0.2),
    (1.3, 0.42),
    (1.2, 0.58),
    (1.24, 0.78),
    (1.06, 1.0),
];
/// A drum that lost its flutes.
const ROUGH: [(f32, f32); 4] = [(1.02, 0.0), (1.08, 0.35), (1.08, 0.7), (1.0, 1.0)];
/// The bell of a capital, under its leaves: a necking, then wider and wider.
const BELL: [(f32, f32); 6] = [
    (0.86, 0.0),
    (1.0, 0.03),
    (0.86, 0.08),
    (0.86, 0.5),
    (0.96, 0.78),
    (1.16, 0.9),
];
/// A leaf from its foot to the tip that bends over: how high (in parts of
/// the leaf), how far out of the bell and how wide (in parts of the radius).
const LEAF: [(f32, f32, f32); 5] = [
    (0.0, 0.03, 0.42),
    (0.45, 0.09, 0.5),
    (0.8, 0.2, 0.4),
    (1.0, 0.4, 0.24),
    (0.86, 0.5, 0.08),
];
/// How light a cornice is against the wall: what stands out most is black
/// with crusts and lichens (0.64 and 0.78 on the photograph of the outer
/// face, in the sun), and grey. The brackets under it, in its shelter, are
/// not.
const CRUSTED: Shade = Shade {
    tone: 0.62,
    warm: 0.9,
};
/// The dirt in the hollow of a flute, and how light its edge is.
const HOLLOW: (f32, f32) = (0.72, 1.06);
/// How long the stones of the podium are, about, and those of the vault.
const LENGTHS: (f32, f32) = (1.3, 0.78);
/// How far the podium goes into a face that lost its own.
const LEFT_OVER: f32 = 1.0;

/// A point of a face at so many degrees around the arch from its left foot.
fn around_arch(site: &Site, degrees: f32, radius: f32) -> Vec2 {
    let (sin, cos) = sin_cos(degrees.to_radians());
    Vec2::new(-radius * cos, site.springing + radius * sin)
}

/// The same shade, a little lighter or darker by chance.
fn wavering(rng: &mut DetRng, by: f32) -> Shade {
    Shade {
        tone: rng.range(1.0 - by, 1.0 + by),
        warm: rng.range(0.97, 1.03),
    }
}

/// The band around the arch, stone by stone. A stone that lost its mouldings
/// is a rough block.
pub(super) fn band(
    site: &Site,
    side: &Side,
    ring: &[Voussoir],
    mirrored: bool,
    mason: &mut Mason,
    skin: Skin,
) {
    let wide = site.survey.surround().archivolt;
    let mut from = 0.0;
    for stone in ring {
        let (begins, ends) = (from + JOINT, stone.until - JOINT);
        from = stone.until;
        // Told from outside: from the other side the arch runs backwards.
        let (begins, ends) = if mirrored {
            (180.0 - ends, 180.0 - begins)
        } else {
            (begins, ends)
        };
        let steps = ((ends - begins) / STRAIGHT).ceil().max(1.0) as u16;
        let turn = |step: u16| begins + (ends - begins) * f32::from(step) / f32::from(steps);
        let tint = skin.toned(stone.shade);
        if !stone.carved {
            let mut outline: Vec<Vec2> = (0..=steps)
                .map(|step| around_arch(site, turn(step), site.radius))
                .collect();
            outline.extend(
                (0..=steps)
                    .rev()
                    .map(|step| around_arch(site, turn(step), site.radius + wide * 0.97)),
            );
            // Seen from in front the band turns clockwise: turned round.
            outline.reverse();
            let piece = Piece {
                make: Make::Broken,
                outline,
                depth: (0.0, -0.06),
                shade: stone.shade,
            };
            mason.lay(side, &piece, skin);
            continue;
        }
        let proud = mason.rng.range(-0.006, 0.006);
        let point = |step: u16, at: usize| {
            let (part, out) = BAND[at];
            side.at(
                around_arch(site, turn(step), site.radius + wide * part),
                out + proud,
            )
        };
        for step in 0..steps {
            let middle = around_arch(site, turn(step).midpoint(turn(step + 1)), 1.0);
            let away = side.way(middle - Vec2::new(0.0, site.springing));
            for at in 1..BAND.len() {
                let corners = [
                    point(step, at - 1),
                    point(step + 1, at - 1),
                    point(step + 1, at),
                    point(step, at),
                ];
                let (run, rise) = (
                    (BAND[at].0 - BAND[at - 1].0) * wide,
                    BAND[at].1 - BAND[at - 1].1,
                );
                let toward = side.out() * run - away * rise;
                // What is under a fascia is in its shade, and keeps the dirt.
                let steep = rise > run * 0.5 && at < 5;
                let tint = if steep { shade(tint, 0.6) } else { tint };
                quad(mason.mesh, corners, toward, skin.tile, tint);
            }
            // The round is closed back to the wall.
            let last = BAND.len() - 1;
            let wall =
                |step: u16| side.at(around_arch(site, turn(step), site.radius + wide), -0.04);
            let rim = [
                point(step, last),
                point(step + 1, last),
                wall(step + 1),
                wall(step),
            ];
            quad(mason.mesh, rim, away, skin.tile, shade(tint, 0.86));
        }
        // The two ends, seen where a joint is open.
        for (end, way) in [(0, -1.0), (steps, 1.0)] {
            let ahead = around_arch(site, turn(end) + 1.0, 1.0) - around_arch(site, turn(end), 1.0);
            let (inner, outer) = (
                around_arch(site, turn(end), site.radius),
                around_arch(site, turn(end), site.radius + wide),
            );
            let corners = [
                side.at(inner, 0.02),
                side.at(outer, 0.08),
                side.at(outer, -0.05),
                side.at(inner, -0.05),
            ];
            quad(
                mason.mesh,
                corners,
                side.way(ahead) * way,
                skin.tile,
                shade(tint, 0.7),
            );
        }
    }
}

/// The two jambs and the vault: rows of blocks through the thickness, none
/// flush with the next. Which stone is where nobody read.
pub(super) fn vault(site: &Site, outside: &Frame, foot: f32, mason: &mut Mason, skin: Skin) {
    // The rows: heights on the jambs, degrees around the arch.
    let courses = ((site.springing - foot) / 0.6).round().max(1.0) as u16;
    let course = (site.springing - foot) / f32::from(courses);
    let mut rows: Vec<(Vec2, Vec2)> = Vec::new();
    for number in 0..courses {
        let low = foot + course * f32::from(number);
        rows.push((
            Vec2::new(-site.radius, low),
            Vec2::new(-site.radius, low + course),
        ));
    }
    let turns = (180.0 / 7.2_f32).round() as u16;
    let step = 180.0 / f32::from(turns);
    for number in 0..turns {
        let from = step * f32::from(number);
        rows.push((
            around_arch(site, from, site.radius),
            around_arch(site, from + step, site.radius),
        ));
    }
    for number in (0..courses).rev() {
        let low = foot + course * f32::from(number);
        rows.push((
            Vec2::new(site.radius, low + course),
            Vec2::new(site.radius, low),
        ));
    }
    let deep = site.deep;
    for (a, b) in rows {
        let ahead = b - a;
        let inwards = Vec2::new(ahead.y, -ahead.x).normalize_or_zero();
        // A frame that lies on the row: across the thickness, then ahead.
        let origin = outside.at(a.x, a.y, 0.0);
        let up = outside.x * ahead.x + Vec3::Y * ahead.y;
        let out = outside.x * inwards.x + Vec3::Y * inwards.y;
        let row = Row {
            origin,
            along: outside.z,
            up: up.normalize_or(Vec3::Y),
            out,
            tall: ahead.length(),
        };
        row.bed(mason.mesh, (-deep, deep), skin);
        let mut from = -deep;
        while from < deep - 0.02 {
            let mut to = from + LENGTHS.1 * mason.rng.range(0.6, 1.5);
            if to > deep - 0.4 {
                to = deep;
            }
            let shade = wavering(&mut mason.rng, 0.2);
            row.stone(mason, (from, to), shade, skin);
            from = to;
        }
    }
}

/// A row of blocks through the thickness of the gate.
struct Row {
    origin: Vec3,
    along: Vec3,
    up: Vec3,
    out: Vec3,
    tall: f32,
}

impl Row {
    fn at(&self, x: f32, y: f32, out: f32) -> Vec3 {
        self.origin + self.along * x + self.up * y + self.out * out
    }

    /// The dark behind the joints. It reaches under the next rows: behind
    /// an arch they are wider than before it, and one would see the sky.
    fn bed(&self, mesh: &mut MeshBuffer, (from, to): (f32, f32), skin: Skin) {
        let under = 0.03;
        let corners = [
            self.at(from, -under, -0.045),
            self.at(to, -under, -0.045),
            self.at(to, self.tall + under, -0.045),
            self.at(from, self.tall + under, -0.045),
        ];
        quad(mesh, corners, self.out, skin.tile, shade(skin.tint, 0.34));
    }

    /// A block: its face and the bevel around it.
    fn stone(&self, mason: &mut Mason, (from, to): (f32, f32), shade_of: Shade, skin: Skin) {
        let rng = &mut mason.rng;
        let proud = rng.range(-0.02, 0.012);
        let gap = 0.006;
        let round = 0.022;
        let tint = skin.toned(shade_of);
        let mut corner = |x: f32, y: f32, out: f32, by: f32| {
            let waver = rng.range(-0.004, 0.004);
            self.at(x + waver, y + waver, out + by * rng.range(-0.004, 0.004))
        };
        let (x0, x1, y0, y1) = (from + gap, to - gap, gap, self.tall - gap);
        let rim = [
            corner(x0, y0, proud - round, 0.0),
            corner(x1, y0, proud - round, 0.0),
            corner(x1, y1, proud - round, 0.0),
            corner(x0, y1, proud - round, 0.0),
        ];
        let face = [
            corner(x0 + round, y0 + round, proud, 1.0),
            corner(x1 - round, y0 + round, proud, 1.0),
            corner(x1 - round, y1 - round, proud, 1.0),
            corner(x0 + round, y1 - round, proud, 1.0),
        ];
        quad(mason.mesh, face, self.out, skin.tile, tint);
        let ways = [-self.up, self.along, self.up, -self.along];
        for (at, way) in ways.into_iter().enumerate() {
            let next = (at + 1) % 4;
            let bevel = [rim[at], rim[next], face[next], face[at]];
            quad(
                mason.mesh,
                bevel,
                self.out + way,
                skin.tile,
                shade(tint, 0.62),
            );
        }
    }
}

/// A half column, drum by drum.
pub(super) fn column(
    site: &Site,
    side: &Side,
    axis: f32,
    drums: &[(f32, Drum)],
    mason: &mut Mason,
    skin: Skin,
) {
    let (survey, columns) = (site.survey, site.survey.columns());
    let radius = columns.diameter * 0.5;
    let (foot, whole) = (survey.shaft_foot(), survey.capital_foot());
    let thin = |height: f32| {
        radius * (1.0 + (THINNER - 1.0) * ((height - foot) / (whole - foot)).clamp(0.0, 1.0))
    };
    let mut from = survey.podium().height;
    for (at, &(until, state)) in drums.iter().enumerate() {
        let drum = Barrel {
            side,
            axis,
            from,
            until,
            tint: skin.toned(wavering(&mut mason.rng, 0.05)),
            tile: skin.tile,
        };
        match state {
            Drum::Base => drum.turned(mason, &BASE, radius, 0.0),
            Drum::Stump => drum.broken(mason, &STUMP, radius, 0.42),
            Drum::Fluted => drum.fluted(mason, (thin(from), thin(until)), columns.flutes, FLUTES.0),
            Drum::Worn => drum.fluted(mason, (thin(from), thin(until)), columns.flutes, FLUTES.1),
            Drum::Rough => {
                let around = f32::midpoint(thin(from), thin(until));
                drum.broken(mason, &ROUGH, around, 0.2);
            }
            Drum::Capital => drum.capital(mason, radius, true),
            Drum::WornCapital => drum.capital(mason, radius, false),
        }
        // A shaft that ends in the air ends in a break.
        let last = at + 1 == drums.len();
        if last && until < whole - 0.05 {
            drum.end(mason, thin(until));
        }
        from = until;
    }
}

/// One drum of a half column that stands on a face.
struct Barrel<'a> {
    side: &'a Side<'a>,
    axis: f32,
    from: f32,
    until: f32,
    tint: Tint,
    tile: f32,
}

impl Barrel<'_> {
    /// A point: `turn` runs from the right side around the front to the left.
    fn at(&self, turn: f32, reach: f32, height: f32) -> Vec3 {
        let (sin, cos) = sin_cos(turn);
        self.side
            .at(Vec2::new(self.axis + reach * cos, height), reach * sin)
    }

    /// The way a point of it looks.
    fn away(&self, turn: f32) -> Vec3 {
        let (sin, cos) = sin_cos(turn);
        self.side.frame.x * cos + self.side.out() * sin
    }

    fn fluted(&self, mason: &mut Mason, (low, high): (f32, f32), flutes: u8, deep: f32) {
        let rng = &mut mason.rng;
        let count = f32::from(flutes);
        // Each arris is chipped its own way; the drum is a hair out of line.
        let off = rng.range(-0.008, 0.008);
        let arris: Vec<f32> = (0..=flutes)
            .map(|_| 1.0 - deep * 0.5 * rng.unit() * rng.unit())
            .collect();
        for flute in 0..flutes {
            let turn = |part: f32| PI * (f32::from(flute) + part) / count;
            let ring = [
                (0.0, arris[usize::from(flute)]),
                (0.5, 1.0 - deep),
                (1.0, arris[usize::from(flute) + 1]),
            ];
            for pair in ring.windows(2) {
                let ((p0, r0), (p1, r1)) = (pair[0], pair[1]);
                let corners = [
                    self.at(turn(p0), low * r0 + off, self.from + 0.006),
                    self.at(turn(p1), low * r1 + off, self.from + 0.006),
                    self.at(turn(p1), high * r1 + off, self.until - 0.006),
                    self.at(turn(p0), high * r0 + off, self.until - 0.006),
                ];
                let lean = 0.5 + (f32::midpoint(p0, p1) - 0.5) * -1.6;
                let look = (self.away(turn(lean)), self.away(turn(0.5)));
                // The hollow of a flute keeps the dirt, its edge is rubbed clean.
                let made = [0, 1, 2, 3].map(|at| {
                    let hollow = (at == 1 || at == 2) == (p0 == 0.0);
                    let uv = Vec2::new(turn(p0) * low, -corners[at].y) / self.tile;
                    let uv = uv + Vec2::X * if at == 1 || at == 2 { 0.03 } else { 0.0 };
                    let tone = if hollow { HOLLOW.0 } else { HOLLOW.1 };
                    let tint = shade(self.tint, tone);
                    mason.mesh.vertex_along(corners[at], look, uv, tint)
                });
                // The turn runs one way on both faces: here it is clockwise.
                mason.mesh.face(made[0], made[2], made[1]);
                mason.mesh.face(made[0], made[3], made[2]);
            }
        }
    }

    /// A shape turned around the axis, more or less regular.
    fn turned(&self, mason: &mut Mason, shape: &[(f32, f32)], radius: f32, uneven: f32) {
        let high = self.until - self.from;
        let rings: Vec<Vec<Vec3>> = shape
            .iter()
            .map(|&(reach, up)| {
                (0..=AROUND)
                    .map(|step| {
                        let turn = PI * f32::from(step) / f32::from(AROUND);
                        let reach = radius * reach * (1.0 - uneven * mason.rng.unit());
                        let height = self.from + high * up;
                        self.at(turn, reach, height)
                    })
                    .collect()
            })
            .collect();
        for (at, pair) in rings.windows(2).enumerate() {
            let slope = (shape[at].0 - shape[at + 1].0) * radius;
            for step in 0..usize::from(AROUND) {
                let turn = PI * (step as f32 + 0.5) / f32::from(AROUND);
                let corners = [
                    pair[0][step],
                    pair[0][step + 1],
                    pair[1][step + 1],
                    pair[1][step],
                ];
                let rise = (shape[at + 1].1 - shape[at].1) * high;
                let out = self.away(turn) * rise.max(1e-3) + Vec3::Y * slope;
                let tone = 1.0 - uneven * mason.rng.unit();
                quad(mason.mesh, corners, out, self.tile, shade(self.tint, tone));
            }
        }
    }

    /// A shape turned around the axis that broke: in by up to a share
    /// `uneven` of its reach, in planes with sharp edges ([`cleft`]).
    fn broken(&self, mason: &mut Mason, shape: &[(f32, f32)], radius: f32, uneven: f32) {
        let high = self.until - self.from;
        let around = usize::from(AROUND_A_BREAK) + 1;
        let seed = u64::from(mason.rng.next_u32());
        // The shape cut fine enough for its planes to show.
        let rows = (high / 0.12).ceil().max(2.0) as u16;
        let reach_at = |up: f32| {
            let at = shape.partition_point(|&(_, height)| height < up);
            let (above, below) = (shape[at.min(shape.len() - 1)], shape[at.saturating_sub(1)]);
            let share = (up - below.1) / (above.1 - below.1).max(1e-3);
            below.0 + (above.0 - below.0) * share.clamp(0.0, 1.0)
        };
        let mut points: Vec<(Vec3, Vec2)> = Vec::with_capacity((usize::from(rows) + 1) * around);
        for row in 0..=rows {
            let up = f32::from(row) / f32::from(rows);
            let height = self.from + high * up;
            for step in 0..=AROUND_A_BREAK {
                let turn = PI * f32::from(step) / f32::from(AROUND_A_BREAK);
                let flat = Vec2::new(turn * radius, height);
                let left = cleft(seed, flat, 0.34).high;
                let reach = radius * reach_at(up) * (1.0 - uneven * (1.0 - left));
                points.push((self.at(turn, reach, height), flat));
            }
        }
        let axis = self.side.at(Vec2::new(self.axis, 0.0), 0.0);
        for ring in (0..usize::from(rows)).map(|ring| ring * around) {
            for step in 0..around - 1 {
                let (a, b) = (ring + step, ring + step + 1);
                for mut face in [[a, b + around, b], [a, a + around, b + around]] {
                    let [one, two, three] = face.map(|at| points[at].0);
                    let way = (two - one).cross(three - one);
                    let middle = (one + two + three) / 3.0;
                    if way.dot((middle - axis) * Vec3::new(1.0, 0.0, 1.0)) < 0.0 {
                        face.swap(1, 2);
                    }
                    let flat = face.map(|at| points[at].1);
                    let plane = cleft(seed, (flat[0] + flat[1] + flat[2]) / 3.0, 0.34);
                    let tone = 0.76 + 0.2 * plane.high + 0.12 * plane.own;
                    mason.mesh.triangle(
                        face.map(|at| points[at].0),
                        flat.map(|flat| Vec2::new(flat.x, -flat.y) / self.tile),
                        shade(self.tint, tone),
                    );
                }
            }
        }
    }

    /// The capital: its bell, two rows of leaves, the horns that carry the
    /// corners of the abacus, the abacus. One that is worn has only the
    /// stumps of its lower leaves, and its corners are gone.
    fn capital(&self, mason: &mut Mason, radius: f32, whole: bool) {
        let uneven = if whole { 0.0 } else { 0.14 };
        self.turned(mason, &BELL, radius, uneven);
        let high = self.until - self.from;
        for (row, (count, tall)) in [(5_u8, 0.44), (4, 0.74)].into_iter().enumerate() {
            for leaf in 0..count {
                let turn = PI * (f32::from(leaf) + 0.5) / f32::from(count);
                let left = if whole {
                    1.0
                } else {
                    mason.rng.range(0.3, 0.8)
                };
                if whole || row == 0 {
                    self.leaf(mason, turn, (radius * 0.9, high * tall * left), left);
                }
            }
        }
        if whole {
            for turn in [PI * 0.25, PI * 0.75] {
                self.horn(mason, turn, radius, high);
            }
        }
        let half = radius * if whole { 1.42 } else { 1.2 };
        let slab = [
            (self.axis - half, self.axis + half),
            (self.from + high * 0.89, self.until),
            (-self.side.deep - half, -self.side.deep),
        ];
        block(mason.mesh, self.side.frame, slab, self.tile, self.tint);
    }

    /// A leaf that grows up the bell and bends over at its tip.
    fn leaf(&self, mason: &mut Mason, turn: f32, (reach, tall): (f32, f32), left: f32) {
        let foot = self.from + 0.08 * (self.until - self.from);
        let point = |(up, out, wide): (f32, f32, f32), side: f32| {
            // Its middle is a ridge, its two halves fall back from it.
            let back = if side == 0.0 { 0.05 } else { 0.0 };
            let turn = turn + side * wide * 0.5;
            self.at(turn, reach * (1.0 + (out + back) * left), foot + tall * up)
        };
        for (at, pair) in LEAF.windows(2).enumerate() {
            let shade_of = [0.8, 0.95, 1.06, 0.7][at];
            for (from, to) in [(-1.0, 0.0), (0.0, 1.0)] {
                let corners = [
                    point(pair[0], from),
                    point(pair[0], to),
                    point(pair[1], to),
                    point(pair[1], from),
                ];
                let out = self.away(turn - (from + to) * 0.25);
                let toward = if at == 3 { out * 0.4 - Vec3::Y } else { out };
                quad(
                    mason.mesh,
                    corners,
                    toward,
                    self.tile,
                    shade(self.tint, shade_of),
                );
            }
        }
    }

    /// The stalk that rises between two leaves and curls under a corner of
    /// the abacus.
    fn horn(&self, mason: &mut Mason, turn: f32, radius: f32, high: f32) {
        let line = [
            (0.5, 0.95),
            (0.7, 1.06),
            (0.86, 1.36),
            (0.8, 1.62),
            (0.7, 1.5),
        ];
        let wide = 0.09;
        for (at, pair) in line.windows(2).enumerate() {
            let point = |(up, reach): (f32, f32), side: f32| {
                self.at(turn + side * wide, radius * reach, self.from + high * up)
            };
            let corners = [
                point(pair[0], -1.0),
                point(pair[0], 1.0),
                point(pair[1], 1.0),
                point(pair[1], -1.0),
            ];
            let away = self.away(turn);
            let toward = [away, away, away + Vec3::Y * 0.5, -Vec3::Y][at];
            for look in [toward, -toward] {
                quad(mason.mesh, corners, look, self.tile, shade(self.tint, 1.04));
            }
        }
    }

    /// The flat break at the top of a shaft.
    fn end(&self, mason: &mut Mason, radius: f32) {
        let middle = self.side.at(Vec2::new(self.axis, self.until + 0.05), 0.0);
        let rim: Vec<Vec3> = (0..=AROUND)
            .map(|step| {
                let turn = PI * f32::from(step) / f32::from(AROUND);
                self.at(turn, radius, self.until - 0.006)
            })
            .collect();
        for pair in rim.windows(2) {
            let corners = [middle, pair[0], pair[1], pair[1]];
            quad(
                mason.mesh,
                corners,
                Vec3::Y,
                self.tile,
                shade(self.tint, 0.85),
            );
        }
    }
}

/// A stretch as it is seen from its side.
fn along(stretch: &Stretch, mirrored: bool) -> (f32, f32) {
    if mirrored {
        (-stretch.along.1, -stretch.along.0)
    } else {
        stretch.along
    }
}

/// The architrave and the cornice where they still run, each with its
/// modillions, and the raking cornice.
pub(super) fn mouldings(
    site: &Site,
    side: &Side,
    face: &FaceRuin,
    mirrored: bool,
    mason: &mut Mason,
    skin: Skin,
) {
    let e = site.survey.entablature();
    let (lower, cornice) = entablature_profiles(site);
    let architrave: Vec<(f32, f32)> = lower
        .iter()
        .filter(|point| point.1 <= e.architrave + 1e-3)
        .copied()
        .chain([(0.0, e.architrave)])
        .collect();
    let bed = Bed::level(side.frame, 0.0);
    let wall = -side.deep;
    let high = e.top - e.frieze;
    for (stretches, profile, carved) in [
        (&face.architrave, &architrave, false),
        (&face.cornice, &cornice, true),
    ] {
        for stretch in stretches {
            let (from, to) = along(stretch, mirrored);
            let own = wavering(&mut mason.rng, 0.05);
            let tint = skin.toned(if carved { over(own, CRUSTED) } else { own });
            let front = wall - stretch.proud - mason.rng.range(0.0, 0.012);
            let path = if stretch.proud > 0.0 {
                vec![(from, wall), (from, front), (to, front), (to, wall)]
            } else {
                vec![(from, front), (to, front)]
            };
            sweep(mason.mesh, &bed, &path, profile, false, tint);
            if stretch.proud > 0.0 {
                // What comes forward over a column is a block: its underside
                // and the frieze on it show.
                let foot = profile.first().map_or(e.foot, |first| first.1);
                let top = profile.last().map_or(e.top, |last| last.1);
                let body = [(from, to), (foot, top), (front, wall)];
                block(mason.mesh, side.frame, body, skin.tile, shade(tint, 0.92));
            }
            if !carved {
                continue;
            }
            let count = ((to - from - 0.1) / MODILLION.0).round().max(1.0);
            let pitch = (to - from) / count;
            for number in 0..count as u16 {
                let x = from + pitch * (f32::from(number) + 0.5) + mason.rng.range(-0.015, 0.015);
                let modillion = [
                    (x - MODILLION.1 * 0.55, x + MODILLION.1 * 0.55),
                    (e.frieze + high * 0.12, e.frieze + high * 0.4),
                    (front - e.reach * 0.8, front - 0.1),
                ];
                let clean = skin.toned(wavering(&mut mason.rng, 0.08));
                block(mason.mesh, side.frame, modillion, skin.tile, clean);
            }
        }
    }
    raking(site, side, face, mirrored, mason, skin);
}

/// The two slopes of the pediment, as far as they still go.
fn raking(
    site: &Site,
    side: &Side,
    face: &FaceRuin,
    mirrored: bool,
    mason: &mut Mason,
    skin: Skin,
) {
    let e = site.survey.entablature();
    let slope = (e.apex - e.top) / e.pediment;
    let tall = (1.0 + slope * slope).sqrt();
    let lean = asin((slope / tall).clamp(-1.0, 1.0));
    let profile = [
        (0.0, 0.0),
        (0.0, e.reach * 0.3),
        (RAKING * 0.3, e.reach * 0.34),
        (RAKING * 0.36, e.reach * 0.86),
        (RAKING * 0.68, e.reach * 0.86),
        (RAKING * 0.86, e.reach),
        (RAKING, e.reach),
        (RAKING, 0.0),
    ];
    let bed = Bed::upright(side.frame, -side.deep);
    let under = |x: f32| e.apex - x.abs() * slope - RAKING * tall;
    for stretch in &face.raking {
        let (from, to) = along(stretch, mirrored);
        let tint = skin.toned(over(wavering(&mut mason.rng, 0.05), CRUSTED));
        // Walked from right to left, the sky is on the right of the path.
        let path = [(to, under(to)), (from, under(from))];
        sweep(mason.mesh, &bed, &path, &profile, false, tint);
        let count = ((to - from - 0.15) / MODILLION.0).round().max(0.0);
        let way = if from + to < 0.0 { 1.0 } else { -1.0 };
        for number in 0..count as u16 {
            let x = from + (to - from) * (f32::from(number) + 0.5) / count;
            let tint = skin.toned(wavering(&mut mason.rng, 0.08));
            let (sin, cos) = sin_cos(lean * way);
            let ahead = Vec2::new(cos, sin) * (MODILLION.1 * 0.55);
            let up = Vec2::new(-sin, cos) * RAKING * 0.34;
            let foot = Vec2::new(x, under(x) + 0.02);
            let (low, high) = (
                [foot - ahead, foot + ahead],
                [foot + ahead + up, foot - ahead + up],
            );
            let (near, far) = (0.1, e.reach * 0.78);
            let face = [low[0], low[1], high[0], high[1]].map(|point| side.at(point, far));
            quad(mason.mesh, face, side.out(), skin.tile, tint);
            for (a, b, toward) in [
                (low[0], low[1], -side.way(up)),
                (low[1], high[0], side.way(ahead)),
                (high[1], low[0], -side.way(ahead)),
            ] {
                let flank = [
                    side.at(a, far),
                    side.at(b, far),
                    side.at(b, near),
                    side.at(a, near),
                ];
                quad(mason.mesh, flank, toward, skin.tile, shade(tint, 0.9));
            }
        }
    }
}

/// The podium around the foot of each pier, in the lengths it was laid in:
/// none where a face lost it.
pub(super) fn podium(
    site: &Site,
    frame: &Frame,
    bare: ([bool; 2], [bool; 2]),
    mason: &mut Mason,
    skin: Skin,
) {
    let podium = site.survey.podium();
    let (reach, top) = (podium.reach, podium.height);
    let cap = top - podium.cap;
    let level = Bed::level(frame, 0.0);
    let (near, far, deep) = (site.radius, site.half, site.deep);
    for (at, side) in [(0, -1.0), (1, 1.0)] {
        // Each pier is walked with the open ground on the right: through the
        // passage, along its outer face, behind it, along its inner face.
        let (outer, inner) = (bare.0[at], bare.1[at]);
        let mut corners =
            [(near, deep), (near, -deep), (far, -deep), (far, deep)].map(|(x, z)| (x * side, z));
        if side < 0.0 {
            corners.reverse();
        }
        for edge in 0..4 {
            let (a, b) = (corners[edge], corners[(edge + 1) % 4]);
            let front = |z: f32| (a.1 - z).abs() < 1e-3 && (b.1 - z).abs() < 1e-3;
            // Behind it, where a town wall leans on it, a pier that lost the
            // podium of both its faces has none.
            let behind = (a.0 - b.0).abs() < 1e-3 && a.0.abs() > near + 0.5;
            let gone =
                (front(-deep) && outer) || (front(deep) && inner) || (behind && outer && inner);
            if gone {
                continue;
            }
            let beside = |z: f32| (z < 0.0 && outer) || (z > 0.0 && inner);
            let ahead = Vec2::new(b.0 - a.0, b.1 - a.1);
            let long = ahead.length();
            let ahead = ahead / long.max(1e-3);
            // Where the face around the corner lost its own it stops short.
            let start = if beside(a.1) && !front(a.1) {
                LEFT_OVER
            } else {
                0.0
            };
            let stop = if beside(b.1) && !front(b.1) {
                long - LEFT_OVER
            } else {
                long
            };
            let pieces = ((stop - start) / LENGTHS.0).round().max(1.0) as u16;
            let place = |run: f32| (a.0 + ahead.x * run, a.1 + ahead.y * run);
            let mut from = start;
            for piece in 1..=pieces {
                let last = piece == pieces;
                let to = if last {
                    stop
                } else {
                    start
                        + (stop - start) * (f32::from(piece) + mason.rng.range(-0.2, 0.2))
                            / f32::from(pieces)
                };
                let rng = &mut mason.rng;
                let (out, down) = (reach - 0.04 * rng.unit(), 0.012 * rng.unit());
                let proud = 0.1 - 0.05 * rng.unit();
                let profile = [
                    (0.0, 0.0),
                    (out + 0.05, 0.0),
                    (out + 0.04, 0.3),
                    (out, 0.33),
                    (out, cap),
                    (out + proud * 0.5, cap + podium.cap * 0.12),
                    (out + proud * 0.6, cap + podium.cap * 0.4),
                    (out + proud, cap + podium.cap * 0.55),
                    (out + proud, top - podium.cap * 0.2 - down),
                    (out * 0.8, top - down),
                    (0.0, top),
                ];
                let corner = |at: usize| corners[at % 4];
                let leads = (
                    (piece == 1 && start == 0.0).then(|| corner(edge + 3)),
                    (last && (stop - long).abs() < 1e-3).then(|| corner(edge + 2)),
                );
                let tint = skin.toned(wavering(rng, 0.09));
                // A finger of dark between one length and the next.
                let (begin, end) = (
                    if piece == 1 { from } else { from + 0.006 },
                    if last { to } else { to - 0.006 },
                );
                let path = [place(begin), place(end)];
                sweep_between(mason.mesh, &level, &path, leads, &profile, false, tint);
                from = to;
            }
        }
    }
}

/// The two ends of the gate: rows of blocks up to where its stone ends,
/// under the brick. Which stone is where nobody read.
pub(super) fn flank(
    frame: &Frame,
    (half, deep, top): (f32, f32, f32),
    mason: &mut Mason,
    skin: Skin,
) {
    let rows = (top / 0.6).round().max(1.0) as u16;
    let tall = top / f32::from(rows);
    for number in 0..rows {
        let row = Row {
            origin: frame.at(half, tall * f32::from(number), 0.0),
            along: frame.z,
            up: Vec3::Y,
            out: frame.x * half.signum(),
            tall,
        };
        row.bed(mason.mesh, (-deep, deep), skin);
        let mut from = -deep;
        while from < deep - 0.02 {
            let mut to = from + LENGTHS.0 * mason.rng.range(0.5, 1.2);
            if to > deep - 0.5 {
                to = deep;
            }
            let shade = wavering(&mut mason.rng, 0.1);
            row.stone(mason, (from, to), shade, skin);
            from = to;
        }
    }
}
