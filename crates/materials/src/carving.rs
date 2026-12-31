//! What a mason of the fifteenth century carved on white stone, as one sheet
//! of pictures with their relief: a frieze of wreaths, ribbons, roses and
//! acanthus, garlands around a round slab, hanging bundles of fruit, a
//! shell, scrolls, lines of strokes like those of an inscription (they say
//! nothing), mouldings of eggs, leaves and teeth; and the two coloured
//! stones let into such work, dark red porphyry and green breccia.
//!
//! It was made for the Tempio Malatestiano, whose photographs say what is
//! carved and how large; names, arms and faces are left out on purpose.
//! Each [`Carving`] knows which piece of the sheet is its own. The stone is
//! left pale, for the geometry to tint; the two coloured stones bring their
//! own colour, and dirt has settled in every hollow (`settle`).

use crate::Texel;
use crate::noise::{cells, clouds, hash, smoothstep, value};

/// How many metres the sheet covers: four turns of the frieze.
pub(crate) const SIDE: f32 = 4.88;
/// How deep the relief goes, in millimetres.
pub(crate) const DEEP: f32 = 110.0;
/// One turn of the frieze: a wreath and a rose.
const TURN: f32 = 1.22;
/// Where the plain face of the stone is, as a share of the depth.
const FACE: f32 = 0.27;
/// How much a mason's work of so many years has lost.
const WORN: f32 = 0.82;
const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

/// Something carved, or a coloured stone: a piece of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carving {
    /// Four turns of the frieze, one unlike the other; it goes on without a
    /// seam from left to right.
    Frieze,
    /// A square with a garland of fruit around a hole, for a round slab: two
    /// of them.
    Roundel(bool),
    /// A square with a wreath of laurel.
    Laurel,
    /// A worn shell.
    Shell,
    /// The rim of an oval slab, with a curl at each side.
    Oval,
    /// A long bundle of fruit tied with ribbons, its tip on the left: two.
    Fruit(bool),
    /// A stem that waves along a panel: two.
    Scroll(bool),
    /// A line of strokes: three.
    Strokes(u8),
    /// Eggs and darts, twenty to the sheet, without a seam.
    Eggs,
    /// Leaves on end, thirty-two to the sheet, without a seam.
    Leaves,
    /// Small teeth, eighty to the sheet, without a seam.
    Teeth,
    /// Porphyry, dark red with pale grains.
    Red,
    /// Green breccia: pieces of serpentine in a paler paste.
    Green,
}

/// How far the strip of the letters goes down for each of its three lines.
const LINES: [f32; 3] = [0.345, 0.272, 0.345];

impl Carving {
    /// Every piece, in the order in which they are looked for.
    pub const ALL: [Self; 17] = [
        Self::Frieze,
        Self::Roundel(false),
        Self::Roundel(true),
        Self::Laurel,
        Self::Shell,
        Self::Oval,
        Self::Fruit(false),
        Self::Fruit(true),
        Self::Scroll(false),
        Self::Scroll(true),
        Self::Strokes(0),
        Self::Strokes(1),
        Self::Strokes(2),
        Self::Eggs,
        Self::Leaves,
        Self::Teeth,
        Self::Red,
    ];

    /// Where it is on the sheet: from the left edge, from the top, how wide
    /// and how high, in metres.
    pub fn place(self) -> [f32; 4] {
        match self {
            Self::Frieze => [0.0, 0.0, SIDE, 0.65],
            Self::Roundel(second) => [if second { 1.36 } else { 0.0 }, 0.65, 1.36, 1.36],
            Self::Laurel => [2.72, 0.65, 1.36, 1.36],
            Self::Shell => [4.08, 0.65, 0.8, 0.62],
            Self::Oval => [4.08, 1.27, 0.8, 0.74],
            Self::Fruit(second) => [0.0, if second { 2.41 } else { 2.01 }, 3.32, 0.4],
            Self::Scroll(second) => [3.32, if second { 2.41 } else { 2.01 }, 1.56, 0.4],
            Self::Strokes(line) => {
                let before: f32 = LINES.iter().take(usize::from(line.min(2))).sum();
                [0.0, 2.81 + before, SIDE, LINES[usize::from(line.min(2))]]
            }
            Self::Eggs => [0.0, 3.78, SIDE, 0.13],
            Self::Leaves => [0.0, 3.91, SIDE, 0.3],
            Self::Teeth => [0.0, 4.21, SIDE, 0.07],
            Self::Red => [0.0, 4.28, SIDE * 0.5, 0.6],
            Self::Green => [SIDE * 0.5, 4.28, SIDE * 0.5, 0.6],
        }
    }

    /// A point of it on the sheet: `across` from its left edge and `down`
    /// from its top, both from 0 to 1. A hair is left out at its edges, or a
    /// renderer would mix in a little of its neighbour.
    pub fn at(self, across: f32, down: f32) -> [f32; 2] {
        const HAIR: f32 = 0.004;
        let [x, y, wide, high] = self.place();
        let endless = wide >= SIDE;
        let along = if endless {
            across * wide
        } else {
            HAIR + across.clamp(0.0, 1.0) * (wide - 2.0 * HAIR)
        };
        let under = HAIR + down.clamp(0.0, 1.0) * (high - 2.0 * HAIR);
        [(x + along) / SIDE, (y + under) / SIDE]
    }
}

type Spot = (f32, f32);

/// What is being modelled at a point: how far out of the plain face.
#[derive(Clone, Copy)]
struct Clay(f32);

impl Clay {
    fn over(&mut self, high: f32) {
        self.0 = self.0.max(high);
    }

    fn cut(&mut self, deep: f32) {
        self.0 -= deep;
    }
}

fn away((x, y): Spot, (a, b): Spot) -> Spot {
    (x - a, y - b)
}

fn long((x, y): Spot) -> f32 {
    (x * x + y * y).sqrt()
}

/// How high something round is at a distance from its middle line.
fn round(distance: f32, half: f32, top: f32) -> f32 {
    let part = (distance / half).abs();
    if part >= 1.0 {
        0.0
    } else {
        top * (1.0 - part * part).powf(0.7)
    }
}

/// How far a point is from a stretch, and how far along it.
fn from_line(p: Spot, a: Spot, b: Spot) -> (f32, f32) {
    let (way, to) = (away(b, a), away(p, a));
    let part =
        ((to.0 * way.0 + to.1 * way.1) / (way.0 * way.0 + way.1 * way.1).max(1e-9)).clamp(0.0, 1.0);
    (long((to.0 - way.0 * part, to.1 - way.1 * part)), part)
}

/// How far a point is from a curve bent by its middle point: how far off,
/// how far along, and on which side.
fn from_bend(p: Spot, [a, b, c]: [Spot; 3]) -> (f32, f32) {
    const PIECES: u8 = 8;
    let on = |t: f32| {
        let s = 1.0 - t;
        (
            s * s * a.0 + 2.0 * s * t * b.0 + t * t * c.0,
            s * s * a.1 + 2.0 * s * t * b.1 + t * t * c.1,
        )
    };
    let mut best = (f32::INFINITY, 0.0);
    for piece in 0..PIECES {
        let (from, to) = (
            f32::from(piece) / f32::from(PIECES),
            f32::from(piece + 1) / f32::from(PIECES),
        );
        let (distance, part) = from_line(p, on(from), on(to));
        if distance < best.0 {
            best = (distance, from + (to - from) * part);
        }
    }
    best
}

/// A leaf along a bent line, widest at a third of it, with a groove up its
/// middle and as many lobes along its edges.
fn leaf(p: Spot, line: [Spot; 3], half: f32, top: f32, lobes: f32) -> f32 {
    let (distance, part) = from_bend(p, line);
    let body = part.max(0.02).powf(0.45) * (1.0 - part).max(0.0).powf(0.55) * 1.55;
    let edge = 1.0 - 0.42 * (0.5 + 0.5 * (part * lobes * TAU).cos()).powi(2);
    let wide = half * body * edge;
    let groove = 0.35 * (1.0 - smoothstep(0.0, 0.007, distance));
    let ribs = 0.16 * (0.5 + 0.5 * ((part * lobes + distance / half * 0.9) * TAU).cos());
    round(distance, wide.max(1e-4), top) * (1.0 - groove - ribs)
}

/// A curl: a band that winds round its middle.
fn curl(p: Spot, middle: Spot, reach: f32, hand: f32, top: f32) -> f32 {
    let to = away(p, middle);
    let far = long(to);
    if far > reach * 1.15 {
        return 0.0;
    }
    let turn = (to.1.atan2(to.0) * hand / TAU).rem_euclid(1.0);
    // Two turns, each a little more than half as wide as the last.
    let near = (0..3_u8)
        .map(|round| (far - reach * 0.52_f32.powf(f32::from(round) + turn)).abs())
        .fold(f32::INFINITY, f32::min);
    round(near, reach * 0.17, top).max(round(far, reach * 0.16, top))
}

/// A rose with five petals seen from the front, and the points of its leaves
/// between them.
fn rose(p: Spot, reach: f32, turned: f32, top: f32) -> f32 {
    let far = long(p);
    if far > reach * 1.3 {
        return 0.0;
    }
    let turn = (p.1.atan2(p.0) + turned) / TAU * 5.0;
    let part = (turn - turn.round()).abs() * 2.0;
    let edge = reach * (1.0 - 0.3 * part.powf(2.6));
    let petal = if far < edge {
        // Hollow in the middle, its rim turned up, a crease up each.
        let along = far / edge;
        let rim = 1.0 - ((along - 0.72) / 0.36).powi(2).min(1.0) * 0.75;
        let crease = 0.2 * (1.0 - smoothstep(0.0, 0.2, part));
        top * (rim - crease) * smoothstep(0.0, 0.08, 1.0 - along)
    } else {
        0.0
    };
    let between = (1.0 - part).max(0.0);
    let point = round(between, 0.5, 1.0) * round(far, reach * 1.28, top * 0.55);
    let heart = round(far, reach * 0.27, top * 1.25);
    let hollow = 1.0 - smoothstep(0.0, reach * 0.07, (far - reach * 0.12).abs());
    petal.max(point).max(heart - top * 0.3 * hollow)
}

/// Fruit and leaves close together: bumps of all sizes on something round.
fn heaped(across: Spot, period: (i32, i32), seed: u32) -> f32 {
    let (near, second, id) = cells(across.0, across.1, period, seed);
    let gap = smoothstep(0.0, 0.3, second - near);
    // One in three is a leaf with its veins, the others are round, with a
    // dimple where the stalk was.
    let body = if id < 0.36 {
        let vein = ((across.0 * (2.0 + id * 9.0) + across.1 * 2.6) * TAU).cos();
        (0.62 + 0.2 * vein) * (1.0 - near * 0.7)
    } else {
        let ball = (1.0 - (near / 0.66).powi(2)).max(0.0).sqrt();
        ball - 0.3 * (1.0 - smoothstep(0.04, 0.12, near)) * f32::from(u8::from(id > 0.6))
    };
    (body * gap).max(0.0) * (0.7 + 0.5 * id)
}

/// Leaves of laurel lying on one another around a ring, tied above and
/// below; `along` in metres from the lowest point, up either side.
fn laurel(along: f32, across: f32, size: f32) -> f32 {
    let row = (across.abs() * 1.5 + 0.5).floor();
    let shifted = along / size + row * 0.5;
    let step = shifted.rem_euclid(1.0);
    let side = (across * 1.5 - (across * 1.5).round()).abs() * 2.0;
    // Each leaf starts under the last one and ends in a point.
    let tip = smoothstep(0.0, 0.3, 1.0 - step - side * 0.42);
    let rib = 0.25 * (1.0 - smoothstep(0.0, 0.16, side));
    (0.35 + 0.65 * (1.0 - step)) * tip * (1.0 - rib)
}

/// One turn of the frieze: its wreath at the middle of `p`.
fn wreath(clay: &mut Clay, p: Spot, which: i32) {
    let far = long(p);
    let (inner, outer) = (0.163, 0.266);
    let (middle, half) = (f32::midpoint(inner, outer), (outer - inner) * 0.5);
    let across = (far - middle) / half;
    if across.abs() < 1.0 {
        // Up from the foot on both sides.
        let turn = p.0.abs().atan2(-p.1);
        let along = turn * middle;
        let body = 0.036 * (1.0 - across * across).powf(0.6);
        let top = (PI - turn) * middle;
        let tied = along.min(top) < 0.024;
        let skin = if tied {
            0.012 * (0.5 + 0.5 * (p.0 / 0.0105 * TAU * 0.5).cos()) + 0.004
        } else {
            0.014 * laurel(along, across, 0.052)
        };
        clay.over(body + skin * (1.0 - across * across).max(0.0).sqrt());
    }
    // The empty shield in it, with its edges rolled.
    let (x, y) = p;
    let pinched = 0.098 + 0.016 * (y * 21.0).cos() - 0.05 * smoothstep(-0.06, -0.16, y);
    let edge = (x.abs() - pinched).max((y - 0.006).abs() - 0.128);
    if edge < 0.0 {
        clay.over(0.013 + 0.010 * smoothstep(-0.022, -0.006, edge) - 0.004 * (x / 0.1).powi(2));
        let bloom = away(p, (0.0, 0.045));
        match which.rem_euclid(4) {
            1 => {
                clay.over(0.012 + rose(bloom, 0.04, 0.3, 0.014));
                clay.over(
                    0.012
                        + leaf(
                            p,
                            [(0.0, -0.09), (-0.05, -0.05), (-0.05, 0.03)],
                            0.02,
                            0.012,
                            1.0,
                        ),
                );
                clay.over(
                    0.012
                        + leaf(
                            p,
                            [(0.0, -0.09), (0.05, -0.05), (0.05, 0.03)],
                            0.02,
                            0.012,
                            1.0,
                        ),
                );
            }
            3 => clay.over(0.012 + round(long((x, y * 0.7)), 0.05, 0.012)),
            _ => {}
        }
    }
    // The ribbon laid across it, that comes out on both sides.
    for (from, to, bend) in [
        ((-0.15, -0.05), (-0.452, 0.075), -0.022),
        ((0.142, -0.05), (0.462, 0.05), -0.02),
    ] {
        let (_, part) = from_line(p, from, to);
        let way = away(to, from);
        let up = from.1 + way.1 * part + bend * (part * PI).sin();
        let inside =
            (p.0 - from.0) * way.0.signum() >= -0.004 && (p.0 - to.0) * way.0.signum() <= 0.0;
        let off = (p.1 - up) / (0.068 - 0.006 * part);
        if inside && off.abs() < 1.0 {
            // Two creases run along it, near its edges, and it swells and sinks.
            let crease = 1.0 - smoothstep(0.0, 0.1, (off.abs() - 0.55).abs());
            let fold = 0.007 * (part * 7.0 + 0.6).sin() - 0.007 * crease;
            clay.over((0.048 + fold) * (1.0 - off.powi(14)));
        }
    }
    clay.over(round(
        from_line(p, (-0.45, 0.115), (-0.44, 0.045)).0,
        0.026,
        0.05,
    ));
    clay.over(round(
        from_line(p, (0.455, 0.1), (0.46, 0.0)).0,
        0.026,
        0.05,
    ));
    // A bud on either side of its top.
    clay.over(leaf(
        p,
        [(-0.355, 0.1), (-0.34, 0.18), (-0.395, 0.262)],
        0.042,
        0.032,
        1.0,
    ));
    clay.over(leaf(
        p,
        [(0.35, 0.105), (0.30, 0.18), (0.375, 0.27)],
        0.045,
        0.034,
        1.0,
    ));
}

/// The rose of the frieze on its stem, the two curling stalks and the two
/// leaves of acanthus under it: its foot at the middle of `p`.
fn stalk(clay: &mut Clay, p: Spot, which: i32) {
    let turned = f32::from(which.rem_euclid(4) as i8) * 0.21;
    clay.over(rose(away(p, (0.0, 0.165)), 0.105, turned, 0.03));
    clay.over(round(
        from_line(p, (0.0, 0.07), (0.012, -0.12)).0,
        0.014,
        0.022,
    ));
    for hand in [-1.0_f32, 1.0] {
        let q = (p.0 * hand, p.1);
        // From the foot up and over to the ribbon.
        let stem = [(0.0, -0.17), (0.045, 0.035), (0.165, 0.02)];
        let (distance, part) = from_bend(q, stem);
        clay.over(round(distance, 0.02 - 0.006 * part, 0.026));
        // The leaf that sweeps away under it.
        let long_one = (which + i32::from(hand > 0.0)) % 2 == 0;
        let sweep = if long_one {
            [(-0.02, -0.165), (0.1, -0.33), (0.33, -0.2)]
        } else {
            [(-0.02, -0.165), (0.12, -0.3), (0.27, -0.1)]
        };
        clay.over(leaf(q, sweep, 0.078, 0.044, 5.0));
        if long_one {
            clay.over(curl(q, (0.335, -0.165), 0.042, -1.0, 0.03));
            clay.over(leaf(
                q,
                [(0.02, -0.15), (0.12, -0.14), (0.15, -0.06)],
                0.03,
                0.036,
                2.0,
            ));
        } else {
            clay.over(leaf(
                q,
                [(0.2, -0.17), (0.29, -0.15), (0.295, -0.275)],
                0.04,
                0.034,
                2.0,
            ));
            clay.over(leaf(
                q,
                [(0.02, -0.15), (0.1, -0.17), (0.115, -0.075)],
                0.034,
                0.038,
                2.0,
            ));
        }
    }
}

/// The frieze at a point: `x` along the sheet, `y` up from its middle.
fn frieze(x: f32, y: f32) -> Clay {
    let mut clay = Clay(0.0);
    let turn = (x / TURN).floor() as i32;
    for near in -1..=1 {
        let which = turn + near;
        let left = which as f32 * TURN;
        if (x - left - 0.31).abs() < 0.5 {
            wreath(&mut clay, (x - left - 0.31, y), which);
        }
        if (x - left - 0.92).abs() < 0.4 {
            stalk(&mut clay, (x - left - 0.92, y), which);
        }
    }
    // A flat edge above and below, with a thin round one inside it.
    clay.over(0.014 * smoothstep(0.292, 0.298, y.abs()));
    clay.over(round(y.abs() - 0.28, 0.011, 0.012));
    clay
}

/// A garland of fruit around the hole of a round slab: `p` from its middle.
fn roundel(p: Spot, second: bool) -> Clay {
    let mut clay = Clay(0.0);
    let far = long(p);
    let seed = if second { 607 } else { 601 };
    let turn = (p.1.atan2(p.0) / TAU).rem_euclid(1.0);
    // The slab lies in a smooth ring with a groove.
    if far < 0.335 {
        clay.cut(0.03);
        return clay;
    }
    clay.over(round(far - 0.352, 0.022, 0.03));
    let across = (far - 0.515) / 0.148;
    if across.abs() < 1.0 {
        let body = 0.045 * (1.0 - across * across).powf(0.5);
        // Tied above and below with a band of many turns.
        let tie = (turn - 0.25).abs().min((turn - 0.75).abs()) * TAU * 0.515;
        let skin = if tie < 0.075 {
            0.006 + 0.008 * (tie / 0.0185 * TAU * 0.5 + 0.6).cos().abs()
        } else {
            0.026 * heaped((turn * 52.0, across * 2.4 + 8.0), (52, 16), seed)
        };
        clay.over(body + skin * (1.0 - across.powi(4)));
    }
    // A sprig in each corner of its square, whose edge is a step.
    let (x, y) = (p.0.abs(), p.1.abs());
    clay.over(leaf(
        (x, y),
        [(0.47, 0.5), (0.58, 0.57), (0.645, 0.655)],
        0.05,
        0.022,
        2.0,
    ));
    clay.over(round(long((x - 0.6, y - 0.49)), 0.026, 0.016));
    clay.over(round(long((x - 0.49, y - 0.6)), 0.026, 0.016));
    if x.max(y) > 0.668 {
        clay.cut(0.008);
    }
    clay
}

/// A wreath of laurel tied in four places.
fn laurel_wreath(p: Spot) -> Clay {
    let mut clay = Clay(0.0);
    let far = long(p);
    if far < 0.31 {
        clay.cut(0.022);
        return clay;
    }
    clay.over(round(far - 0.322, 0.018, 0.022));
    let across = (far - 0.475) / 0.135;
    if across.abs() < 1.0 {
        let turn = p.0.abs().atan2(-p.1);
        let along = turn * 0.475;
        let quarter = (turn - PI * 0.5).abs().min(turn).min(PI - turn) * 0.475;
        let body = 0.045 * (1.0 - across * across).powf(0.5);
        let skin = if quarter < 0.05 {
            0.006 + 0.008 * (quarter / 0.0165 * TAU * 0.5).cos().abs()
        } else {
            0.02 * laurel(along, across, 0.094)
        };
        clay.over(body + skin * (1.0 - across.powi(4)));
    }
    clay
}

/// Scallops from a hinge at its foot, half worn away.
fn shell((x, y): Spot) -> Clay {
    let mut clay = Clay(0.0);
    let to = (x, y + 0.2);
    let far = long(to);
    let turn = to.0.atan2(to.1.max(1e-4));
    let edge = 0.42 * (1.0 - 0.055 * (turn * 11.0).cos().abs());
    if far < edge && to.1 > 0.0 && turn.abs() < 1.32 {
        let part = far / edge;
        let ribs = 0.55 + 0.45 * (turn * 11.0).cos().abs();
        clay.over(
            0.03 * ribs * (part * PI * 0.62).sin().powf(0.6) * smoothstep(0.0, 0.06, 1.0 - part),
        );
    }
    for hand in [-1.0_f32, 1.0] {
        clay.over(curl((x * hand, y), (0.075, -0.215), 0.05, 1.0, 0.024));
    }
    clay
}

/// A smooth rim around an oval slab, with a curl at each side above it.
fn oval((x, y): Spot) -> Clay {
    let mut clay = Clay(0.0);
    let q = (x, (y + 0.06) * 1.62);
    let far = long(q);
    if far < 0.345 {
        clay.cut(0.012);
        return clay;
    }
    clay.over(round(far - 0.362, 0.02, 0.014));
    for hand in [-1.0_f32, 1.0] {
        let q = (x * hand, y);
        clay.over(curl(q, (0.27, 0.215), 0.055, 1.0, 0.02));
        clay.over(leaf(
            q,
            [(0.05, 0.2), (0.15, 0.3), (0.24, 0.27)],
            0.03,
            0.018,
            2.0,
        ));
    }
    clay
}

/// A bundle of fruit seen on its side: `x` from its tip, `y` across it.
fn fruit((x, y): Spot, second: bool) -> Clay {
    let mut clay = Clay(0.0);
    let seed = if second { 631 } else { 621 };
    let wild = value(x * 7.0, 0.5, (64, 8), seed + 1) - 0.5;
    let half = (0.05 + 0.115 * smoothstep(0.0, 0.42, x)) * smoothstep(3.32, 3.2, x) + 0.02 * wild;
    let across = y / half.max(1e-3);
    if across.abs() < 1.0 {
        let body = 0.03 + 0.03 * (1.0 - across * across).sqrt();
        let heap = heaped((x * 15.0, y * 15.0 + 8.0), (64, 16), seed);
        // Ribbons wound slantwise, three of them.
        let slant = x + y * 0.62;
        let nearest = [0.86_f32, 1.62, 2.44]
            .into_iter()
            .map(|at| (slant - at).abs())
            .fold(f32::INFINITY, f32::min);
        let skin = if nearest < 0.036 {
            0.017 + 0.005 * (nearest / 0.018 * TAU * 0.5).cos()
        } else {
            0.03 * heap
        };
        clay.over((body - 0.03) * 0.5 + 0.012 + skin * (1.0 - across.powi(4)));
    }
    clay
}

/// A stem that waves along a panel with a rose or a leaf in its bends.
fn scroll((x, y): Spot, second: bool) -> Clay {
    let mut clay = Clay(0.0);
    let phase = if second { PI } else { 0.0 };
    let wave = |x: f32| 0.085 * (x / 0.52 * TAU * 0.5 + phase).sin();
    let slope = 0.085 * (x / 0.52 * TAU * 0.5 + phase).cos() * TAU * 0.5 / 0.52;
    let fade = smoothstep(0.7, 0.66, x.abs());
    clay.over(round((y - wave(x)) / (1.0 + slope * slope).sqrt(), 0.013, 0.02) * fade);
    for bend in -1..=1_i8 {
        let at = f32::from(bend) * 0.52 + 0.26 * if second { -1.0 } else { 1.0 } * 0.0;
        let up = if (bend == 0) == second { 1.0 } else { -1.0 };
        let q = (x - at - 0.13, (y - 0.0) * up);
        clay.over(leaf(
            q,
            [(-0.13, 0.0), (0.02, 0.11), (0.13, 0.03)],
            0.045,
            0.026,
            3.0,
        ));
        clay.over(leaf(
            q,
            [(0.05, -0.06), (0.1, -0.13), (0.19, -0.11)],
            0.032,
            0.022,
            2.0,
        ));
        clay.over(rose(away(q, (0.0, -0.035)), 0.04, 0.0, 0.02));
    }
    let edge = (x.abs() - 0.7).max(y.abs() - 0.158);
    clay.over(0.016 * smoothstep(-0.004, 0.004, edge));
    clay
}

/// One of the strokes a mark is made of: from where to where, in parts of
/// its width and of its height.
type Stroke = (Spot, Spot);
/// The marks: how wide against how high, and their strokes. None is a
/// letter of any alphabet a visitor would read: posts, bows and slants put
/// together otherwise.
const MARKS: [(f32, &[Stroke]); 9] = [
    (0.08, &[((0.5, 0.0), (0.5, 1.0))]),
    (
        0.86,
        &[
            ((0.0, 1.0), (0.5, 0.0)),
            ((0.5, 0.0), (0.72, 0.45)),
            ((1.0, 0.0), (1.0, 1.0)),
        ],
    ),
    (
        0.55,
        &[
            ((1.0, 0.0), (1.0, 1.0)),
            ((1.0, 0.52), (0.25, 0.6)),
            ((0.25, 0.6), (0.0, 0.8)),
            ((0.0, 0.8), (0.3, 1.0)),
        ],
    ),
    (
        0.8,
        &[
            ((0.0, 0.0), (0.0, 1.0)),
            ((1.0, 0.0), (0.0, 0.72)),
            ((1.0, 0.0), (1.0, 1.0)),
        ],
    ),
    (0.62, &[((0.5, 0.0), (0.5, 1.0)), ((0.0, 0.0), (1.0, 0.0))]),
    (
        0.8,
        &[
            ((0.1, 0.9), (0.6, 1.0)),
            ((0.6, 1.0), (1.0, 0.62)),
            ((1.0, 0.62), (0.92, 0.2)),
            ((0.92, 0.2), (0.4, 0.0)),
        ],
    ),
    (
        0.5,
        &[
            ((1.0, 0.0), (1.0, 1.0)),
            ((1.0, 1.0), (0.0, 1.0)),
            ((1.0, 0.5), (0.3, 0.5)),
        ],
    ),
    (
        0.78,
        &[
            ((0.0, 0.0), (0.42, 1.0)),
            ((0.42, 1.0), (0.62, 0.4)),
            ((0.2, 0.42), (1.0, 0.42)),
        ],
    ),
    (
        0.9,
        &[
            ((0.5, 0.0), (0.08, 0.3)),
            ((0.08, 0.3), (0.1, 0.75)),
            ((0.1, 0.75), (0.5, 1.0)),
            ((0.5, 1.0), (0.9, 0.72)),
        ],
    ),
];
/// How high a mark is and how far apart two are, as shares of the height of
/// the line.
const MARK: Spot = (0.66, 0.17);

/// Cut strokes: how deep a line of them is at a point, both as shares of the
/// height of the line.
fn strokes((x, y): Spot, seed: i32) -> Clay {
    let mut clay = Clay(0.0);
    let mut left = 0.25;
    let mut place = 0;
    while left < x + 1.0 {
        let chance = hash(place, seed, 653);
        let (wide, lines) = MARKS[((chance * 9.0) as usize).min(8)];
        let wide = wide * MARK.0;
        if x > left - 0.1 && x < left + wide + 0.1 {
            let near = lines
                .iter()
                .enumerate()
                .map(|(at, &(a, b))| {
                    let on = |(across, up): Spot| (left + across * wide, 0.17 + up * MARK.0);
                    // Broad where the pen goes down, thin where it goes up.
                    let half = if at % 2 == 0 { 0.046 } else { 0.03 };
                    from_line((x, y), on(a), on(b)).0 / half
                })
                .fold(f32::INFINITY, f32::min);
            clay.cut(0.02 * (1.0 - near).max(0.0));
        }
        left += wide + MARK.1 * (0.8 + 0.7 * hash(place, seed, 654));
        place += 1;
    }
    clay
}

/// Eggs in their cups with a dart between two: both from 0 to 1.
fn eggs(turn: f32, up: f32) -> Clay {
    let x = (turn - turn.floor() - 0.5) * 2.0;
    let mut clay = Clay(-0.012);
    let q = (x / 0.5, (up - 0.56) / 0.52);
    clay.over(round(long(q), 1.0, 0.034) - 0.01);
    let cup = long((x / 0.76, (up - 0.62) / 0.66));
    if up < 0.98 {
        clay.over(round(cup - 0.92, 0.12, 0.022) - 0.004);
    }
    clay.over(leaf(
        (1.0 - x.abs(), up),
        [(0.0, 1.0), (0.0, 0.5), (0.0, 0.02)],
        0.16,
        0.02,
        0.5,
    ));
    clay.over(0.02 * smoothstep(0.93, 0.95, up));
    clay
}

/// Leaves on end with the tip turned out, and the ribs of others behind.
fn leaves(turn: f32, up: f32) -> Clay {
    let one = |turn: f32, high: f32, top: f32| {
        let x = (turn - turn.floor() - 0.5) * 2.0;
        let part = up / high;
        if part >= 1.0 {
            return 0.0;
        }
        let lobes = 0.13 * (0.5 + 0.5 * (part * 4.0 * TAU).cos());
        let half = (0.92 - lobes) * (1.0 - part.powi(4)).max(0.0).sqrt();
        let rib = 0.3 * (1.0 - smoothstep(0.0, 0.12, x.abs()));
        let veins = 0.08 * ((x.abs() * 2.0 - part * 4.0) * TAU).cos();
        // The tip leans out.
        round(x, half.max(1e-3), top * (0.7 + 0.5 * part * part)) * (1.0 - rib - veins)
    };
    let mut clay = Clay(0.0);
    clay.over(one(turn + 0.5, 0.97, 0.016));
    clay.over(one(turn, 0.86, 0.034));
    clay
}

/// Small teeth under a thread.
fn teeth(turn: f32, up: f32) -> Clay {
    let part = turn - turn.floor();
    let tooth = smoothstep(0.16, 0.26, part) * smoothstep(0.98, 0.88, part);
    Clay((0.024 * tooth * smoothstep(0.02, 0.1, up)).max(0.02 * smoothstep(0.84, 0.9, up)))
}

/// Porphyry: a dark red paste full of pale grains of a millimetre or five.
fn red(u: f32, v: f32) -> Texel {
    let (near, _, id) = cells(u * 560.0, v * 560.0, (560, 560), 661);
    let grain =
        (1.0 - smoothstep(0.12 + 0.3 * id, 0.2 + 0.36 * id, near)) * smoothstep(0.5, 0.75, id);
    let cloud = clouds(u * 12.0, v * 12.0, (12, 12), 4, 662);
    let deep = [0.078, 0.031, 0.029].map(|c: f32| c * (0.72 + 0.62 * cloud));
    let pale = [0.26, 0.14, 0.13];
    let scratch = smoothstep(0.78, 0.9, clouds(u * 90.0, v * 20.0, (90, 20), 3, 663));
    let share = grain * 0.42 + scratch * 0.08;
    Texel {
        height: FACE - 0.012 * scratch,
        colour: [0, 1, 2].map(|i| deep[i] + (pale[i] - deep[i]) * share),
        roughness: 0.62 + 0.25 * scratch,
    }
}

/// Green breccia: splinters large and small, some nearly black, some white,
/// in a grey-green paste.
fn green(u: f32, v: f32) -> Texel {
    let bent = (clouds(u * 30.0, v * 30.0, (30, 30), 2, 671) - 0.5) * 0.7;
    let (near, second, id) = cells(u * 88.0 + bent, v * 88.0 - bent, (88, 88), 672);
    let (small, next, tone) = cells(u * 170.0, v * 170.0, (170, 170), 673);
    let paste = [0.155, 0.178, 0.138];
    let tint = |chance: f32| -> [f32; 3] {
        if chance < 0.3 {
            [0.05, 0.068, 0.052]
        } else if chance < 0.52 {
            [0.1, 0.128, 0.098]
        } else if chance < 0.8 {
            [0.165, 0.192, 0.15]
        } else if chance < 0.93 {
            [0.24, 0.26, 0.21]
        } else {
            [0.42, 0.42, 0.37]
        }
    };
    let large = smoothstep(0.06, 0.16, second - near) * smoothstep(0.62, 0.5, near);
    let little = smoothstep(0.08, 0.2, next - small) * smoothstep(0.55, 0.42, small);
    let mut colour = paste;
    for (share, chance) in [(little * 0.75, tone), (large * 0.9, id)] {
        let to = tint(chance);
        colour = [0, 1, 2].map(|i| colour[i] + (to[i] - colour[i]) * share);
    }
    let cloud = clouds(u * 9.0, v * 9.0, (9, 9), 4, 674);
    Texel {
        height: FACE,
        colour: colour.map(|c| c * (0.8 + 0.45 * cloud)),
        roughness: 0.62,
    }
}

/// Paints a point of the sheet: `u` to the right, `v` down, from 0 to 1.
pub(crate) fn carved(u: f32, v: f32) -> Texel {
    let (x, y) = (u * SIDE, v * SIDE);
    let inside = |piece: Carving| {
        let [left, top, wide, high] = piece.place();
        (left..left + wide).contains(&x) && (top..top + high).contains(&y)
    };
    let piece = Carving::ALL.into_iter().find(|piece| inside(*piece));
    let Some(piece) = piece else {
        return if inside(Carving::Green) {
            green(u, v)
        } else {
            stone(u, v, Clay(0.0))
        };
    };
    let [left, top, wide, high] = piece.place();
    // From the middle of the piece, up as on a wall.
    let p = (x - left - wide * 0.5, top + high * 0.5 - y);
    let (along, up) = ((x - left) / wide, 1.0 - (y - top) / high);
    let clay = match piece {
        Carving::Frieze => frieze(x, p.1),
        Carving::Roundel(second) => roundel(p, second),
        Carving::Laurel => laurel_wreath(p),
        Carving::Shell => shell(p),
        Carving::Oval => oval(p),
        Carving::Fruit(second) => fruit((x - left, p.1), second),
        Carving::Scroll(second) => scroll(p, second),
        Carving::Strokes(line) => strokes(((x - left) / high, up), i32::from(line)),
        Carving::Eggs => eggs(along * 20.0, up),
        Carving::Leaves => leaves(along * 32.0, up),
        Carving::Teeth => teeth(along * 80.0, up),
        Carving::Red => return red(u, v),
        Carving::Green => return green(u, v),
    };
    stone(u, v, clay)
}

/// The stone something is carved in: what stands out most has worn most,
/// here and there a chip is gone.
fn stone(u: f32, v: f32, Clay(high): Clay) -> Texel {
    let eaten = clouds(u * 16.0, v * 16.0, (16, 16), 4, 681);
    let worn = 1.0 - (1.0 - WORN) * (0.5 + eaten);
    let chipped =
        smoothstep(0.76, 0.84, clouds(u * 60.0, v * 60.0, (60, 60), 4, 682)) * high.max(0.0);
    let sugar = value(u * 900.0, v * 900.0, (900, 900), 683);
    let tone = 0.86 + 0.1 * (clouds(u * 5.0, v * 5.0, (5, 5), 4, 684) - 0.5) + 0.03 * (sugar - 0.5);
    let out = high * worn - chipped * 0.4 + 0.0005 * (sugar - 0.5);
    Texel {
        height: (FACE + out / (DEEP / 1000.0)).clamp(0.0, 1.0),
        colour: [tone, tone * 0.985, tone * 0.955],
        roughness: 0.72,
    }
}

/// Dirt settles where a point lies lower than what is around it, and rain
/// keeps clean what stands out. The coloured stones are left alone.
pub(crate) fn settle(texels: &mut [Texel], side: usize) {
    let stones = (Carving::Red.place()[1] / SIDE * side as f32) as usize;
    let near = blurred(texels, side, (side / 410).max(1));
    let wide = blurred(texels, side, (side / 120).max(1));
    let count = stones.min(side) * side;
    for ((texel, near), wide) in texels[..count].iter_mut().zip(near).zip(wide) {
        let low = ((near - texel.height) * 9.0).max(0.0) + ((wide - texel.height) * 3.4).max(0.0);
        let bright = ((texel.height - wide) * 1.2).clamp(0.0, 0.08);
        let dirt = (1.0 - (-low * 1.5).exp()) * 0.72;
        // Soot and lichen are browner than the stone.
        texel.colour = [
            texel.colour[0] * (1.0 - dirt) + bright,
            texel.colour[1] * (1.0 - dirt * 1.04) + bright,
            texel.colour[2] * (1.0 - dirt * 1.12) + bright,
        ];
    }
}

/// The relief averaged over a square around every point.
fn blurred(texels: &[Texel], side: usize, reach: usize) -> Vec<f32> {
    let span = 2 * reach + 1;
    let mut once = vec![0.0_f32; side * side];
    for y in 0..side {
        let high = |x: usize| texels[y * side + x % side].height;
        let mut sum: f32 = (0..span).map(|k| high(side + k - reach)).sum();
        for x in 0..side {
            once[y * side + x] = sum / span as f32;
            sum += high(x + side + reach + 1) - high(x + side - reach);
        }
    }
    let mut twice = vec![0.0_f32; side * side];
    for x in 0..side {
        let high = |y: usize| once[(y % side) * side + x];
        let mut sum: f32 = (0..span).map(|k| high(side + k - reach)).sum();
        for y in 0..side {
            twice[y * side + x] = sum / span as f32;
            sum += high(y + side + reach + 1) - high(y + side - reach);
        }
    }
    twice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Surface, Texture, paint};

    fn sheet() -> Texture {
        paint(Surface::Carving, 512)
    }

    /// Red, green and blue of a point of a piece.
    fn colour(sheet: &Texture, piece: Carving, across: f32, down: f32) -> [f32; 3] {
        let [u, v] = piece.at(across, down);
        let side = sheet.size as f32;
        let at = ((v * side) as usize * sheet.size as usize + (u * side) as usize) * 4;
        [0, 1, 2].map(|i| f32::from(sheet.albedo[at + i]))
    }

    #[test]
    fn the_pieces_lie_side_by_side_inside_the_sheet() {
        let all: Vec<Carving> = Carving::ALL.into_iter().chain([Carving::Green]).collect();
        for (at, piece) in all.iter().enumerate() {
            let [x, y, wide, high] = piece.place();
            assert!(x >= 0.0 && y >= 0.0 && x + wide < SIDE + 1e-3 && y + high < SIDE + 1e-3);
            for other in &all[at + 1..] {
                let [a, b, across, down] = other.place();
                let apart = a >= x + wide - 1e-3
                    || x >= a + across - 1e-3
                    || b >= y + high - 1e-3
                    || y >= b + down - 1e-3;
                assert!(apart, "{piece:?} {other:?}");
            }
            let [u, v] = piece.at(0.5, 0.5);
            assert!(u > x / SIDE && v > y / SIDE && v < (y + high) / SIDE);
        }
    }

    #[test]
    fn porphyry_is_red_breccia_is_green_and_the_rest_is_pale() {
        let sheet = sheet();
        let mean = |piece: Carving| {
            let mut sum = [0.0; 3];
            for step in 0..400_u16 {
                let (a, b) = (f32::from(step % 20) / 20.0, f32::from(step / 20) / 20.0);
                let here = colour(&sheet, piece, a, b);
                sum = [0, 1, 2].map(|i| sum[i] + here[i] / 400.0);
            }
            sum
        };
        let [r, g, b] = mean(Carving::Red);
        assert!(
            r > g * 1.3 && r < 130.0 && (g - b).abs() < 15.0,
            "{r} {g} {b}"
        );
        let [r, g, b] = mean(Carving::Green);
        assert!(g > r && g > b && g < 150.0, "{r} {g} {b}");
        for piece in [
            Carving::Frieze,
            Carving::Roundel(true),
            Carving::Fruit(false),
        ] {
            let [r, _, b] = mean(piece);
            assert!(
                (150.0..250.0).contains(&r) && b > r * 0.85,
                "{piece:?} {r} {b}"
            );
        }
    }

    #[test]
    fn the_turns_of_the_frieze_are_not_the_same_but_go_on_without_a_seam() {
        let turns: Vec<Vec<u32>> = (0..4_u8)
            .map(|turn| {
                (0..60_u8)
                    .map(|step| {
                        let x = f32::from(turn) * TURN + 0.21 + f32::from(step % 10) * 0.02;
                        frieze(x, f32::from(step / 10) * 0.03 - 0.08).0.to_bits()
                    })
                    .collect()
            })
            .collect();
        assert!(turns[0] != turns[1] && turns[1] != turns[3]);
        for step in 0..60_u8 {
            let y = f32::from(step) / 60.0 * 0.6 - 0.3;
            let (end, start) = (frieze(SIDE - 1e-4, y).0, frieze(1e-4, y).0);
            assert!((end - start).abs() < 4e-3, "{y}: {end} {start}");
        }
    }

    #[test]
    fn dirt_lies_in_the_hollows() {
        let mut texels = vec![
            Texel {
                height: 0.5,
                colour: [0.8; 3],
                roughness: 0.7
            };
            64 * 64
        ];
        texels[20 * 64 + 20].height = 0.2;
        settle(&mut texels, 64);
        assert!(texels[20 * 64 + 20].colour[0] < 0.55);
        assert!(texels[40 * 64 + 40].colour[0] > 0.75);
    }
}
