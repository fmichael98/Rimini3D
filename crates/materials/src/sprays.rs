//! Sprays: the ends of the branches, leaf by leaf, with their outline cut out.
//!
//! A crown is not a ball with leaves painted on it: it is thousands of twigs
//! with the sky between them. The picture of [`Surface::Fronds`] holds one
//! or two sprays for each kind of tree, side by side on one sheet, and says
//! for every point whether there is a leaf or nothing (its opacity). The
//! geometry of a crown is a few hundred of these laid on its branches.
//!
//! Each leaf is stamped on its own, the ones behind first and darker, each
//! with a little shadow on what is under it and a lean of its own, so that
//! the light finds every leaf differently.
//!
//! The sheet has no colour of its own: the leaves of every spray are brought
//! to the same mean ([`SPRAY_MEAN`]) and keep only what tells one leaf from
//! the next. The green is the tree's.
//!
//! [`Surface::Fronds`]: crate::Surface::Fronds

use core::f32::consts::PI;

use crate::noise::{clouds, hash, smoothstep, value};
use crate::paint::{mix, scaled, srgb};
use crate::{Texture, to_srgb};

/// The mean light of the leaves of a spray, channel by channel: a tint is
/// the colour wanted for a tree divided by this.
pub const SPRAY_MEAN: f32 = 0.4;

/// How many pictures the sheet has side by side, and one above the other.
/// Copies of the sheet keep as much leaf in each of these squares
/// ([`crate::with_mips`]).
pub const SHEET: u32 = 4;

/// What grows at the end of a branch, one for each kind of tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Spray {
    /// Large lobed leaves, well apart.
    Plane,
    /// Heart-shaped leaves, close together.
    Linden,
    /// Small narrow leathery leaves, dense.
    HolmOak,
    /// Plain oval leaves.
    Broadleaf,
    /// Small three-cornered leaves on long thin twigs.
    Poplar,
    /// Brushes of long needles at the ends of the shoots.
    Pine,
    /// Flat boughs of short needles: cedars, firs.
    Conifer,
    /// Upright feathers of scales: cypresses.
    Cypress,
    /// One whole frond, from its foot (left) to its tip.
    Palm,
    /// Not leaves: the bark of the limbs among them, its grain along the
    /// picture. No holes.
    Limb,
}

/// Where a picture lies on the sheet, in parts of its side: its top left
/// corner, how wide and how high it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// From the left edge of the sheet.
    pub left: f32,
    /// From its top edge.
    pub top: f32,
    /// Width.
    pub wide: f32,
    /// Height.
    pub high: f32,
}

impl Frame {
    /// The point of the sheet at a part of the width (from the left) and of
    /// the height (from the top) of the picture.
    pub fn at(&self, across: f32, down: f32) -> [f32; 2] {
        [self.left + self.wide * across, self.top + self.high * down]
    }
}

/// The picture in a square of the sheet.
const fn square(column: u32, row: u32) -> Frame {
    let side = 1.0 / SHEET as f32;
    Frame {
        left: column as f32 * side,
        top: row as f32 * side,
        wide: side,
        high: side,
    }
}

impl Spray {
    /// Every spray, in a fixed order.
    pub const ALL: [Self; 10] = [
        Self::Plane,
        Self::Linden,
        Self::HolmOak,
        Self::Broadleaf,
        Self::Poplar,
        Self::Pine,
        Self::Conifer,
        Self::Cypress,
        Self::Palm,
        Self::Limb,
    ];

    /// The pictures of the spray: a leafy one has its foot in the middle of
    /// the lower edge.
    pub fn frames(self) -> &'static [Frame] {
        const PLANE: [Frame; 2] = [square(0, 0), square(1, 0)];
        const LINDEN: [Frame; 2] = [square(2, 0), square(3, 0)];
        const HOLM_OAK: [Frame; 2] = [square(0, 1), square(1, 1)];
        const BROADLEAF: [Frame; 2] = [square(2, 1), square(3, 1)];
        const PINE: [Frame; 2] = [square(0, 2), square(1, 2)];
        const CONIFER: [Frame; 1] = [square(2, 2)];
        const CYPRESS: [Frame; 1] = [square(3, 2)];
        const POPLAR: [Frame; 2] = [square(0, 3), square(1, 3)];
        // Long and narrow: two squares side by side, cut in two lengthwise.
        const PALM: [Frame; 1] = [Frame {
            left: 0.5,
            top: 0.75,
            wide: 0.5,
            high: 0.125,
        }];
        const LIMB: [Frame; 1] = [Frame {
            left: 0.5,
            top: 0.875,
            wide: 0.5,
            high: 0.125,
        }];
        match self {
            Self::Plane => &PLANE,
            Self::Linden => &LINDEN,
            Self::HolmOak => &HOLM_OAK,
            Self::Broadleaf => &BROADLEAF,
            Self::Poplar => &POPLAR,
            Self::Pine => &PINE,
            Self::Conifer => &CONIFER,
            Self::Cypress => &CYPRESS,
            Self::Palm => &PALM,
            Self::Limb => &LIMB,
        }
    }
}

/// A point or a direction on a picture: to the right and up, in widths of
/// the picture.
type Point = [f32; 2];

fn towards(from: Point, turn: f32, far: f32) -> Point {
    [from[0] + turn.cos() * far, from[1] + turn.sin() * far]
}

/// One point of a picture while it is being painted.
#[derive(Debug, Clone, Copy)]
struct Dab {
    /// How much of the point is leaf.
    cover: f32,
    /// Linear light, already weighed by `cover`.
    colour: [f32; 3],
    /// Which way the leaf there leans, weighed the same way.
    lean: [f32; 2],
}

/// The outline of a leaf that is one unit long from its foot to its tip.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// Five pointed lobes: a plane, a maple.
    Lobed,
    /// Broad and round at the foot, a short point.
    Heart,
    /// Oval, as wide as told for its length.
    Oval(f32),
    /// Three corners, the broad side at the foot.
    Delta,
    /// A blade that narrows to its tip: a needle, a leaflet, a twig.
    Blade(f32),
}

impl Shape {
    /// How far inside the outline a point is (outside: less than nothing),
    /// in lengths of the leaf: `along` from its foot, `off` its middle line.
    fn inside(self, along: f32, off: f32) -> f32 {
        let off = off.abs();
        let ends = along.min(1.0 - along);
        match self {
            Self::Lobed => {
                let (x, y) = (along - 0.3, off);
                let mut best = 0.17 - (x * x + y * y).sqrt();
                for (turn, long) in [(0.0_f32, 0.7), (0.86, 0.6), (1.75, 0.4)] {
                    let (sin, cos) = turn.sin_cos();
                    let far = (x * cos + y * sin) / long;
                    let side = (y * cos - x * sin).abs() / long;
                    if (0.0..=1.0).contains(&far) {
                        // Widest a third of the way out, with a tooth or two.
                        let tooth = 0.03 * (far * 19.0).sin();
                        let wide = 0.34 * (1.0 - far).powf(0.75) + tooth * (1.0 - far);
                        best = best.max((wide - side) * long);
                    }
                }
                best
            }
            Self::Heart => {
                let wide = if along < 0.3 {
                    0.44 * (along.max(0.0) / 0.3).sqrt()
                } else {
                    0.44 * (1.0 - ((along - 0.3) / 0.7).powf(1.5)).max(0.0)
                };
                (wide - off).min(ends)
            }
            Self::Oval(wide) => {
                let round = (along.clamp(0.0, 1.0).powf(0.85) * PI).sin().max(0.0);
                (wide * round.powf(0.8) - off).min(ends)
            }
            Self::Delta => {
                let wide = if along < 0.22 {
                    0.42 * (along.max(0.0) / 0.22).sqrt()
                } else {
                    0.42 * (1.0 - (along - 0.22) / 0.78).max(0.0).powf(0.9)
                };
                (wide - off).min(ends)
            }
            Self::Blade(wide) => (wide * (1.0 - 0.75 * along.clamp(0.0, 1.0)) - off).min(ends),
        }
    }
}

/// One leaf to be stamped.
#[derive(Debug, Clone, Copy)]
struct Leaf {
    foot: Point,
    /// Where its tip points, anticlockwise from the right.
    turn: f32,
    long: f32,
    shape: Shape,
    colour: [f32; 3],
    lean: [f32; 2],
}

/// A picture being painted: `wide` by `high` points.
struct Canvas {
    wide: usize,
    high: usize,
    dabs: Vec<Dab>,
}

/// How far from a leaf its shadow falls, in widths of the picture, and how
/// much light it takes.
const SHADOW: (f32, f32) = (0.009, 0.42);

impl Canvas {
    fn new(wide: usize, high: usize) -> Self {
        let nothing = Dab {
            cover: 0.0,
            colour: [0.0; 3],
            lean: [0.0; 2],
        };
        Self {
            wide,
            high,
            dabs: vec![nothing; wide * high],
        }
    }

    /// Stamps a leaf over what is already there.
    fn stamp(&mut self, leaf: &Leaf) {
        let scale = self.wide as f32;
        let (sin, cos) = leaf.turn.sin_cos();
        let (half, reach) = (leaf.long * 0.5, leaf.long * 0.72 + SHADOW.0 + 1.5 / scale);
        let middle = [leaf.foot[0] + cos * half, leaf.foot[1] + sin * half];
        let limits = |centre: f32, size: usize| {
            let from = ((centre - reach) * scale).floor().max(0.0) as usize;
            let to = ((centre + reach) * scale).ceil().max(0.0) as usize;
            from.min(size)..to.min(size)
        };
        let tall = self.high as f32 / scale;
        for row in limits(tall - middle[1], self.high) {
            for column in limits(middle[0], self.wide) {
                let x = (column as f32 + 0.5) / scale - leaf.foot[0];
                let y = tall - (row as f32 + 0.5) / scale - leaf.foot[1];
                let on = |x: f32, y: f32| {
                    let (along, off) = (
                        (x * cos + y * sin) / leaf.long,
                        (y * cos - x * sin) / leaf.long,
                    );
                    (
                        along,
                        off,
                        leaf.shape.inside(along, off) * leaf.long * scale,
                    )
                };
                let Some(dab) = self.dabs.get_mut(row * self.wide + column) else {
                    continue;
                };
                // The shadow falls down and to the right of the leaf, on
                // what is there: nothing is darkened where nothing is.
                let (_, _, shaded) = on(x - SHADOW.0 * 0.6, y + SHADOW.0);
                let dark = 1.0 - SHADOW.1 * (shaded * 0.5 + 0.5).clamp(0.0, 1.0);
                dab.colour = scaled(dab.colour, dark);
                let (along, off, inside) = on(x, y);
                let cover = (inside + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                // The middle vein is pale, and the two halves of the blade
                // face a little away from each other.
                let vein = 1.0 + 0.22 * (1.0 - smoothstep(0.0, 0.035, off.abs()));
                let colour = scaled(leaf.colour, vein * (0.9 + 0.16 * along));
                let fold = if off > 0.0 { 0.18 } else { -0.18 };
                let lean = [leaf.lean[0] - sin * fold, leaf.lean[1] + cos * fold];
                let left = 1.0 - cover;
                dab.cover = cover + dab.cover * left;
                dab.colour = [0, 1, 2].map(|i| colour[i] * cover + dab.colour[i] * left);
                dab.lean = [0, 1].map(|i| lean[i] * cover + dab.lean[i] * left);
            }
        }
    }

    /// Draws a twig from one point to another: a blade that narrows.
    fn twig(&mut self, from: Point, to: Point, thick: f32, tone: f32) {
        let (x, y) = (to[0] - from[0], to[1] - from[1]);
        let long = (x * x + y * y).sqrt();
        if long < 1e-4 {
            return;
        }
        self.stamp(&Leaf {
            foot: from,
            turn: y.atan2(x),
            long,
            shape: Shape::Blade((thick / long).max(0.6 / (self.wide as f32 * long))),
            colour: scaled(srgb(96, 84, 58), tone),
            lean: [0.0; 2],
        });
    }
}

/// Numbers drawn one after the other, always the same for the same seed.
struct Dice {
    seed: u32,
    thrown: i32,
}

impl Dice {
    fn new(seed: u32) -> Self {
        Self { seed, thrown: 0 }
    }

    /// Between two numbers.
    fn range(&mut self, low: f32, high: f32) -> f32 {
        self.thrown += 1;
        low + (high - low) * hash(self.thrown, 77, self.seed)
    }

    /// Around nothing, seldom far: from −1 to 1, mostly near the middle.
    fn swing(&mut self) -> f32 {
        f32::midpoint(self.range(-1.0, 1.0), self.range(-1.0, 1.0))
    }
}

/// A stretch of a twig that carries leaves.
#[derive(Debug, Clone, Copy)]
struct Shoot {
    from: Point,
    turn: f32,
    long: f32,
}

/// How the twigs of a spray divide.
struct Branching {
    /// Side twigs, how far they turn from the stem (at its foot, at its
    /// tip) and how long they are.
    sides: u32,
    turn: (f32, f32),
    long: f32,
    /// How much of the stem is bare.
    bare: f32,
}

/// How long the stem of a spray is, in widths of the picture: the leaves at
/// its end reach the upper edge.
const STEM: f32 = 0.76;

/// The twigs of a spray, drawn: a stem from the middle of the lower edge,
/// twigs on either side of it, a few smaller ones on each. Gives back what
/// carries leaves.
fn twigs(canvas: &mut Canvas, how: &Branching, dice: &mut Dice) -> Vec<Shoot> {
    let mut shoots = Vec::new();
    let bend = dice.range(-0.12, 0.12);
    let stem = |along: f32| -> Point { [0.5 + bend * along * along, 0.02 + STEM * along] };
    for piece in 0..6 {
        let (from, to) = (piece as f32 / 6.0, (piece + 1) as f32 / 6.0);
        canvas.twig(stem(from), stem(to), 0.011 * (1.05 - from), 0.9);
        if to > how.bare {
            shoots.push(Shoot {
                from: stem(from),
                turn: PI * 0.5 + dice.range(-0.1, 0.1),
                long: STEM / 6.0,
            });
        }
    }
    for side in 0..how.sides {
        let part = (side as f32 + dice.range(0.1, 0.9)) / how.sides as f32;
        let along = how.bare + (0.97 - how.bare) * part;
        let hand = if side % 2 == 0 { 1.0 } else { -1.0 };
        let away = how.turn.0 + (how.turn.1 - how.turn.0) * part + dice.range(-0.14, 0.14);
        // Longest a third of the way up, short at the end: the outline of a
        // spray is round.
        let long = how.long * ((part * 0.78 + 0.2) * PI).sin().max(0.3);
        let shoot = Shoot {
            from: stem(along),
            turn: PI * 0.5 + hand * away,
            long: long * dice.range(0.85, 1.1),
        };
        canvas.twig(
            shoot.from,
            towards(shoot.from, shoot.turn, shoot.long),
            0.006,
            0.85,
        );
        shoots.push(shoot);
        for small in 0..3 {
            let at = dice.range(0.3, 0.85);
            let hand = if small % 2 == 0 { 1.0 } else { -1.0 };
            let twig = Shoot {
                from: towards(shoot.from, shoot.turn, shoot.long * at),
                turn: shoot.turn + hand * dice.range(0.45, 0.95),
                long: shoot.long * dice.range(0.3, 0.5),
            };
            canvas.twig(
                twig.from,
                towards(twig.from, twig.turn, twig.long),
                0.004,
                0.8,
            );
            shoots.push(twig);
        }
    }
    shoots
}

/// What the leaves of a broad-leaved spray are like.
struct Leafage {
    shape: Shape,
    /// How long a leaf is, in widths of the picture: from, to.
    long: (f32, f32),
    count: u32,
    /// Dark, usual and young green, before they are brought to the mean.
    greens: [[f32; 3]; 3],
}

/// Whether a leaf keeps to the round outline of a spray in its picture: one
/// cut by the edge would show a straight line in the crown.
fn within(tip: Point) -> bool {
    let (x, y) = ((tip[0] - 0.5) / 0.47, (tip[1] - 0.5) / 0.47);
    // Free of the circle low down, where the spray is narrow anyway.
    let round = if y > -0.3 { x * x + y * y } else { x.abs() };
    round <= 1.0 && tip[1] > 0.0
}

/// A spray of broad leaves.
fn leafy(canvas: &mut Canvas, how: &Branching, leaves: &Leafage, seed: u32) {
    let mut dice = Dice::new(seed);
    let shoots = twigs(canvas, how, &mut dice);
    let whole: f32 = shoots.iter().map(|shoot| shoot.long).sum();
    for number in 0..leaves.count {
        let layer = number as f32 / leaves.count as f32;
        // A shoot, the longer the likelier, and a place along it.
        let mut far = dice.range(0.0, whole);
        let Some(shoot) = shoots.iter().find(|shoot| {
            far -= shoot.long;
            far <= 0.0
        }) else {
            continue;
        };
        let along = dice.range(0.05, 1.05);
        let hand = if number % 2 == 0 { 1.0 } else { -1.0 };
        let foot = towards(shoot.from, shoot.turn, shoot.long * along);
        let turn = shoot.turn + hand * dice.range(0.15, 1.35);
        let long = dice.range(leaves.long.0, leaves.long.1);
        if !within(towards(foot, turn, long)) {
            continue;
        }
        let [dark, usual, young] = leaves.greens;
        let hue = dice.range(0.0, 1.0);
        let green = if hue < 0.6 {
            mix(dark, usual, hue / 0.6)
        } else {
            mix(usual, young, (hue - 0.6) / 0.4 * layer)
        };
        canvas.stamp(&Leaf {
            foot,
            turn,
            long,
            shape: leaves.shape,
            colour: scaled(green, (0.5 + 0.55 * layer) * dice.range(0.86, 1.14)),
            lean: [dice.swing() * 0.62, dice.swing() * 0.62],
        });
    }
}

/// Brushes of long needles, each at the end of a shoot.
fn pine(canvas: &mut Canvas, seed: u32) {
    let how = Branching {
        sides: 9,
        turn: (1.05, 0.5),
        long: 0.36,
        bare: 0.28,
    };
    let mut dice = Dice::new(seed);
    let shoots = twigs(canvas, &how, &mut dice);
    let mut ends: Vec<Shoot> = shoots
        .iter()
        .map(|shoot| Shoot {
            from: towards(shoot.from, shoot.turn, shoot.long * 0.86),
            ..*shoot
        })
        .collect();
    // From the foot of the spray to its tip: the nearer brushes over the others.
    ends.sort_by(|a, b| a.from[1].total_cmp(&b.from[1]));
    let count = ends.len().max(1) as f32;
    for (place, end) in ends.iter().enumerate() {
        let light = 0.72 + 0.4 * place as f32 / count;
        for needle in 0..84 {
            let layer = needle as f32 / 84.0;
            let turn = end.turn + dice.swing() * 1.9;
            let long = dice.range(0.1, 0.155) * (1.0 - 0.25 * (turn - end.turn).abs() / 1.9);
            let foot = towards(end.from, end.turn, dice.range(-0.055, 0.02));
            if !within(towards(foot, turn, long)) {
                continue;
            }
            let green = mix(
                srgb(74, 104, 58),
                srgb(150, 172, 92),
                dice.range(0.0, 1.0) * layer,
            );
            canvas.stamp(&Leaf {
                foot,
                turn,
                long,
                shape: Shape::Blade(0.0042 / long),
                colour: scaled(green, light * (0.5 + 0.6 * layer)),
                lean: [turn.cos() * 0.35, turn.sin() * 0.35 + dice.swing() * 0.3],
            });
        }
    }
}

/// How the short needles sit on the shoots of a cedar or a cypress.
struct Bristle {
    /// How long they are, how far they stand off the shoot, how many to a
    /// width of the picture of shoot.
    long: f32,
    open: f32,
    dense: f32,
    thick: f32,
    greens: [[f32; 3]; 2],
}

/// A spray all of short needles or scales, close along every shoot.
fn bristly(canvas: &mut Canvas, how: &Branching, needles: &Bristle, seed: u32) {
    let mut dice = Dice::new(seed);
    let shoots = twigs(canvas, how, &mut dice);
    for pass in 0..3 {
        let layer = pass as f32 / 2.0;
        for shoot in &shoots {
            let count = (shoot.long * needles.dense) as u32;
            for number in 0..count {
                let along = (number as f32 + dice.range(0.0, 1.0)) / count as f32;
                let hand = if number % 2 == 0 { 1.0 } else { -1.0 };
                let foot = towards(shoot.from, shoot.turn, shoot.long * along);
                let turn = shoot.turn + hand * needles.open * dice.range(0.2, 1.2);
                let long = needles.long * dice.range(0.7, 1.15);
                if !within(towards(foot, turn, long)) {
                    continue;
                }
                let green = mix(needles.greens[0], needles.greens[1], dice.range(0.0, 1.0));
                canvas.stamp(&Leaf {
                    foot,
                    turn,
                    long,
                    shape: Shape::Blade(needles.thick / long),
                    colour: scaled(green, (0.55 + 0.5 * layer) * dice.range(0.8, 1.2)),
                    lean: [dice.swing() * 0.6, dice.swing() * 0.6],
                });
            }
        }
    }
}

/// A flat bough of a cedar, its twigs like the bones of a fish.
fn cedar(canvas: &mut Canvas, seed: u32) {
    bristly(
        canvas,
        &Branching {
            sides: 14,
            turn: (1.2, 0.75),
            long: 0.42,
            bare: 0.06,
        },
        &Bristle {
            long: 0.05,
            open: 0.95,
            dense: 110.0,
            thick: 0.0062,
            greens: [srgb(70, 96, 76), srgb(128, 150, 118)],
        },
        seed,
    );
}

/// A feather of a cypress: every twig goes up.
fn cypress(canvas: &mut Canvas, seed: u32) {
    bristly(
        canvas,
        &Branching {
            sides: 20,
            turn: (0.8, 0.36),
            long: 0.44,
            bare: 0.03,
        },
        &Bristle {
            long: 0.05,
            open: 0.6,
            dense: 110.0,
            thick: 0.0085,
            greens: [srgb(70, 92, 56), srgb(124, 142, 84)],
        },
        seed,
    );
}

/// A frond, four times as long as it is wide: the rib from left to right,
/// the leaflets on both sides, closed towards the tip.
fn frond(canvas: &mut Canvas, seed: u32) {
    let mut dice = Dice::new(seed);
    let middle = 0.125;
    for number in 0..180_u32 {
        let along = 0.1 + 0.86 * (number / 2) as f32 / 90.0;
        let hand = if number % 2 == 0 { 1.0 } else { -1.0 };
        let body = (((along - 0.06) / 0.94).powf(0.6) * PI).sin().max(0.12);
        let open = 1.12 - 0.72 * along + dice.range(-0.09, 0.09);
        let long = 0.122 * body.powf(0.55) * dice.range(0.88, 1.06);
        let foot = [along, middle + hand * 0.002];
        let turn = hand * open;
        let green = mix(srgb(92, 118, 62), srgb(150, 166, 88), dice.range(0.0, 1.0));
        canvas.stamp(&Leaf {
            foot,
            turn,
            long,
            shape: Shape::Blade(0.0062 / long),
            colour: scaled(green, dice.range(0.75, 1.1)),
            lean: [0.1, hand * 0.35 + dice.swing() * 0.3],
        });
    }
    canvas.twig([0.0, middle], [0.98, middle], 0.007, 1.9);
}

/// The bark of the limbs: furrows along the picture, no holes.
fn limb(canvas: &mut Canvas) {
    let (wide, high) = (canvas.wide as f32, canvas.high as f32);
    let columns = canvas.wide;
    for (place, dab) in canvas.dabs.iter_mut().enumerate() {
        let u = ((place % columns) as f32 + 0.5) / wide;
        let v = ((place / columns) as f32 + 0.5) / high;
        let furrow = clouds(u * 5.0, v * 12.0, (5, 12), 4, 301);
        let patch = value(u * 9.0, v * 4.0, (9, 4), 302);
        let tone = (0.5 + 0.75 * furrow) * (0.82 + 0.3 * patch);
        *dab = Dab {
            cover: 1.0,
            colour: scaled([1.0, 0.98, 0.94], tone * 0.5),
            lean: [0.0, (furrow - 0.5) * 0.9],
        };
    }
}

/// Paints one picture of a spray.
fn picture(spray: Spray, variant: u32, wide: usize, high: usize) -> Canvas {
    let mut canvas = Canvas::new(wide, high);
    let seed = 0x5EED_0000 ^ ((spray as u32) << 8) ^ variant;
    let broad = |sides, turn, long| Branching {
        sides,
        turn,
        long,
        bare: 0.12,
    };
    let greens = |dark: [u8; 3], usual: [u8; 3], young: [u8; 3]| {
        [dark, usual, young].map(|[red, green, blue]| srgb(red, green, blue))
    };
    match spray {
        Spray::Plane => leafy(
            &mut canvas,
            &broad(8, (1.15, 0.5), 0.4),
            &Leafage {
                shape: Shape::Lobed,
                long: (0.13, 0.19),
                count: 210,
                greens: greens([84, 116, 52], [118, 148, 66], [168, 186, 92]),
            },
            seed,
        ),
        Spray::Linden => leafy(
            &mut canvas,
            &broad(10, (1.2, 0.5), 0.42),
            &Leafage {
                shape: Shape::Heart,
                long: (0.075, 0.115),
                count: 430,
                greens: greens([76, 112, 50], [108, 146, 64], [160, 184, 98]),
            },
            seed,
        ),
        Spray::HolmOak => leafy(
            &mut canvas,
            &broad(11, (1.2, 0.55), 0.41),
            &Leafage {
                shape: Shape::Oval(0.2),
                long: (0.05, 0.085),
                count: 900,
                greens: greens([78, 98, 66], [104, 124, 84], [158, 166, 128]),
            },
            seed,
        ),
        Spray::Broadleaf => leafy(
            &mut canvas,
            &broad(10, (1.15, 0.5), 0.4),
            &Leafage {
                shape: Shape::Oval(0.27),
                long: (0.075, 0.12),
                count: 420,
                greens: greens([80, 114, 50], [116, 148, 66], [170, 186, 92]),
            },
            seed,
        ),
        Spray::Poplar => leafy(
            &mut canvas,
            &broad(9, (0.9, 0.4), 0.4),
            &Leafage {
                shape: Shape::Delta,
                long: (0.06, 0.09),
                count: 420,
                greens: greens([92, 122, 66], [126, 152, 84], [186, 198, 146]),
            },
            seed,
        ),
        Spray::Pine => pine(&mut canvas, seed),
        Spray::Conifer => cedar(&mut canvas, seed),
        Spray::Cypress => cypress(&mut canvas, seed),
        Spray::Palm => frond(&mut canvas, seed),
        Spray::Limb => limb(&mut canvas),
    }
    canvas
}

/// Brings the leaves of a picture to the mean colour of all of them, and
/// gives what is between the leaves that colour too, a little darker: seen
/// from afar the edges of the leaves melt with what is beside them, which
/// must not be black.
fn levelled(canvas: &mut Canvas) {
    let (mut sum, mut weight) = ([0.0_f64; 3], 0.0_f64);
    for dab in &canvas.dabs {
        weight += f64::from(dab.cover);
        for (total, channel) in sum.iter_mut().zip(dab.colour) {
            *total += f64::from(channel);
        }
    }
    let gains = sum.map(|total| {
        if total > 1e-9 {
            (f64::from(SPRAY_MEAN) * weight / total) as f32
        } else {
            1.0
        }
    });
    for dab in &mut canvas.dabs {
        let open = 1.0 - dab.cover;
        for (channel, gain) in dab.colour.iter_mut().zip(gains) {
            *channel = *channel * gain + SPRAY_MEAN * 0.8 * open;
        }
    }
}

/// Paints the whole sheet, `size` points a side (already a power of two).
pub(crate) fn paint(size: u32) -> Texture {
    let side = size as usize;
    let work: Vec<(Spray, u32, Frame)> = Spray::ALL
        .iter()
        .flat_map(|spray| {
            spray
                .frames()
                .iter()
                .enumerate()
                .map(|(variant, frame)| (*spray, variant as u32, *frame))
        })
        .collect();
    let points = |part: f32| ((part * size as f32).round() as usize).max(1);
    // Each picture on its own: one thread for each core takes its share.
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(work.len());
    let painted: Vec<(Frame, Canvas)> = std::thread::scope(|scope| {
        let hands: Vec<_> = (0..threads)
            .map(|hand| {
                let work = &work;
                scope.spawn(move || {
                    work.iter()
                        .skip(hand)
                        .step_by(threads)
                        .map(|&(spray, variant, frame)| {
                            let mut canvas =
                                picture(spray, variant, points(frame.wide), points(frame.high));
                            levelled(&mut canvas);
                            (frame, canvas)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hands
            .into_iter()
            .filter_map(|hand| hand.join().ok())
            .flatten()
            .collect()
    });
    let mut texture = Texture {
        size,
        tile_metres: 1.0,
        albedo: vec![0; side * side * 4],
        normal: [128, 128, 255, 255].repeat(side * side),
        orm: [255, 170, 0, 255].repeat(side * side),
    };
    for (frame, canvas) in &painted {
        let (left, top) = (points(frame.left), points(frame.top));
        let (left, top) = (
            if frame.left > 0.0 { left } else { 0 },
            if frame.top > 0.0 { top } else { 0 },
        );
        for (place, dab) in canvas.dabs.iter().enumerate() {
            let (x, y) = (left + place % canvas.wide, top + place / canvas.wide);
            let at = (y * side + x) * 4;
            let (Some(albedo), Some(normal), Some(orm)) = (
                texture.albedo.get_mut(at..at + 4),
                texture.normal.get_mut(at..at + 4),
                texture.orm.get_mut(at..at + 4),
            ) else {
                continue;
            };
            let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            albedo.copy_from_slice(&[
                to_srgb(dab.colour[0]),
                to_srgb(dab.colour[1]),
                to_srgb(dab.colour[2]),
                byte(dab.cover),
            ]);
            let [x, y] = dab.lean;
            let length = (x * x + y * y + 1.0).sqrt();
            normal.copy_from_slice(&[
                byte(x / length * 0.5 + 0.5),
                byte(y / length * 0.5 + 0.5),
                byte(1.0 / length * 0.5 + 0.5),
                255,
            ]);
            // Deep in the spray the leaves are dark, and it is there that
            // little of the light of the sky gets.
            let light = (dab.colour[1] / (SPRAY_MEAN * 1.1)).clamp(0.35, 1.0);
            orm.copy_from_slice(&[byte(light), 170, 0, 255]);
        }
    }
    texture
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CUT, Channel, Surface, to_linear, with_mips};

    /// The points of a frame of a sheet: opacity and linear colour.
    fn points(texture: &Texture, frame: &Frame) -> Vec<(f32, [f32; 3])> {
        let side = texture.size as usize;
        let at = |part: f32| (part * side as f32).round() as usize;
        let mut found = Vec::new();
        for y in at(frame.top)..at(frame.top + frame.high) {
            for x in at(frame.left)..at(frame.left + frame.wide) {
                let pixel = &texture.albedo[(y * side + x) * 4..][..4];
                let colour = [0, 1, 2].map(|channel| to_linear(pixel[channel]));
                found.push((f32::from(pixel[3]) / 255.0, colour));
            }
        }
        found
    }

    #[test]
    fn every_spray_has_leaves_and_sky_between_them_and_a_limb_has_no_holes() {
        let sheet = paint(512);
        for spray in Spray::ALL {
            for frame in spray.frames() {
                let points = points(&sheet, frame);
                let leaf = points.iter().filter(|(alpha, _)| *alpha >= CUT).count();
                let part = leaf as f32 / points.len() as f32;
                if spray == Spray::Limb {
                    assert!((part - 1.0).abs() < 1e-6, "{part}");
                } else {
                    assert!((0.25..0.75).contains(&part), "{spray:?}: {part}");
                }
            }
        }
    }

    #[test]
    fn frames_do_not_overlap_and_stay_on_the_sheet() {
        let all: Vec<&Frame> = Spray::ALL.iter().flat_map(|s| s.frames()).collect();
        for (index, a) in all.iter().enumerate() {
            assert!(a.left + a.wide <= 1.0 && a.top + a.high <= 1.0);
            for b in &all[index + 1..] {
                let apart = a.left + a.wide <= b.left
                    || b.left + b.wide <= a.left
                    || a.top + a.high <= b.top
                    || b.top + b.high <= a.top;
                assert!(apart, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn leaves_have_the_same_mean_colour_whatever_the_tree() {
        let sheet = paint(512);
        for spray in Spray::ALL {
            for frame in spray.frames() {
                let points = points(&sheet, frame);
                let weight: f32 = points.iter().map(|(alpha, _)| alpha).sum();
                for channel in 0..3 {
                    let sum: f32 = points.iter().map(|(a, colour)| a * colour[channel]).sum();
                    let mean = sum / weight;
                    assert!((mean / SPRAY_MEAN - 1.0).abs() < 0.08, "{spray:?}: {mean}");
                }
            }
        }
    }

    #[test]
    fn smaller_copies_keep_as_much_leaf_square_by_square() {
        let sheet = paint(512);
        let chain = with_mips(&sheet.albedo, 512, Channel::CutOut);
        let leaf = |from: usize, side: usize, square: usize| {
            let (part, count) = (side / SHEET as usize, SHEET as usize);
            let (left, top) = (square % count * part, square / count * part);
            let on = (0..part * part).filter(|i| {
                let (x, y) = (left + i % part, top + i / part);
                f32::from(chain[from + (y * side + x) * 4 + 3]) >= CUT * 255.0
            });
            on.count() as f32 / (part * part) as f32
        };
        for square in 0..(SHEET * SHEET) as usize {
            let whole = leaf(0, 512, square);
            // 256, 128 and 64 points a side: a pine from fifty metres.
            let mut from = 0;
            for side in [512_usize, 256, 128] {
                from += side * side * 4;
                let small = leaf(from, side / 2, square);
                assert!(
                    (small - whole).abs() < 0.06,
                    "{square}: {whole}, then {small}"
                );
            }
        }
    }

    #[test]
    fn only_the_sprays_have_holes_and_only_the_films_let_one_see_through() {
        for surface in Surface::ALL {
            let texture = crate::paint(surface, 32);
            let holes = texture.albedo.as_chunks::<4>().0.iter().any(|p| p[3] < 255);
            assert_eq!(holes, surface.cut_out() || surface.is_film(), "{surface:?}");
        }
        assert_eq!(paint(128), paint(128));
    }
}
