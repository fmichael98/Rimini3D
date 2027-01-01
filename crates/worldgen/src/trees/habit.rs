//! The habits: where the boughs of a crown are and which limbs carry them.
//!
//! What tells a tree from another at a glance is not its leaves but how its
//! branches go: up and wide from a fork (a plane), like the ribs of an
//! umbrella (a stone pine), in floors (a cedar), all upwards (a cypress, a
//! poplar). Everything here is in the frame of a crown: the trunk ends at
//! the origin, the crown reaches `reach` metres to each side and `deep`
//! metres up.

use core::f32::consts::{PI, TAU};

use glam::Vec3;
use rimini_domain::rng::DetRng;
use rimini_domain::tree::TreeForm;
use rimini_materials::Spray;

use super::crown::{Seen, Strip};

/// The angle between one branch and the next around a stem: no two end up
/// one above the other.
const GOLDEN: f32 = 2.399_963;

/// A mass of leaves on a branch.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bough {
    pub centre: Vec3,
    pub radii: Vec3,
    /// How much of its underside has leaves: 0 none, 1 all.
    pub under: f32,
    /// The way its twigs go, besides outwards: longer, more of them do.
    pub rise: Vec3,
    /// How thick with leaves it is: 1 as the others.
    pub leafy: f32,
}

/// A limb: points along it, each with its radius.
#[derive(Debug, Clone)]
pub(super) struct Limb {
    pub path: Vec<(Vec3, f32)>,
    pub sides: u32,
    /// One that is not missed from afar.
    pub minor: bool,
}

/// A crown without its leaves.
#[derive(Debug, Clone)]
pub(super) struct Skeleton {
    pub boughs: Vec<Bough>,
    pub limbs: Vec<Limb>,
    pub spray: Spray,
    /// How large a spray is, in metres.
    pub spray_metres: f32,
    /// How high the crown is widest, as a part of its depth.
    pub waist: f32,
    /// The colour of its leaves and of its limbs, picked on screen.
    pub green: [u8; 3],
    pub bark: [u8; 3],
    /// The colour of its flowers and how many there are for every spray,
    /// for one that stands in flower.
    pub blossom: Option<([u8; 3], f32)>,
}

/// From which width of its crown, for its depth, a cypress is no longer one
/// flame.
const STOUT: f32 = 0.14;

/// The radius of the trunk where the crown begins, as a part of the depth of
/// the crown: the limbs start from it, and so must the trunk below.
pub(super) fn neck(form: TreeForm) -> f32 {
    match form {
        TreeForm::Plane | TreeForm::HolmOak | TreeForm::Oleander => 0.02,
        TreeForm::StonePine | TreeForm::Olive => 0.034,
        TreeForm::Palm => 0.075,
        TreeForm::Linden | TreeForm::Broadleaf | TreeForm::Conifer => 0.016,
        TreeForm::Poplar | TreeForm::Cypress | TreeForm::Hornbeam => 0.012,
    }
}

/// Draws the skeleton of a crown.
pub(super) fn skeleton(form: TreeForm, reach: f32, deep: f32, rng: &mut DetRng) -> Skeleton {
    let frame = Frame {
        reach,
        deep,
        neck: neck(form) * deep,
    };
    let drawn = match form {
        TreeForm::Plane => frame.plane(rng),
        TreeForm::Linden => frame.linden(rng),
        TreeForm::HolmOak => frame.holm_oak(rng),
        TreeForm::StonePine => frame.stone_pine(rng),
        TreeForm::Cypress => frame.cypress(rng),
        TreeForm::Poplar => frame.poplar(rng),
        TreeForm::Palm => Drawn::default(),
        TreeForm::Broadleaf | TreeForm::Oleander => frame.broadleaf(rng),
        TreeForm::Conifer => frame.conifer(rng),
        TreeForm::Hornbeam => frame.hornbeam(rng),
        TreeForm::Olive => frame.olive(rng),
    };
    // Larger trees have larger sprays, but not in proportion: a big crown is
    // told by how many it has.
    let sized = |metres: f32| metres * (reach / 4.0).clamp(0.1, 4.0).powf(0.45);
    let (spray, metres, waist, green, bark) = match form {
        TreeForm::Plane => (Spray::Plane, 1.75, 0.45, [78, 108, 44], [200, 193, 164]),
        TreeForm::Linden => (Spray::Linden, 1.45, 0.38, [62, 96, 40], [96, 86, 74]),
        TreeForm::HolmOak => (Spray::HolmOak, 1.3, 0.3, [50, 68, 40], [84, 76, 68]),
        TreeForm::StonePine => (Spray::Pine, 1.35, 0.35, [82, 106, 50], [140, 116, 98]),
        TreeForm::Cypress => (Spray::Cypress, 1.6, 0.35, [70, 90, 62], [92, 80, 70]),
        TreeForm::Poplar => (Spray::Poplar, 1.4, 0.4, [92, 118, 62], [168, 168, 156]),
        TreeForm::Palm => (Spray::Palm, 1.0, 0.5, [74, 98, 48], [110, 96, 78]),
        TreeForm::Broadleaf => (Spray::Broadleaf, 1.35, 0.45, [72, 102, 44], [96, 86, 74]),
        TreeForm::Conifer => (Spray::Conifer, 1.6, 0.2, [54, 78, 60], [92, 82, 74]),
        TreeForm::Hornbeam => (Spray::Broadleaf, 1.05, 0.35, [106, 118, 66], [96, 86, 74]),
        TreeForm::Olive => (Spray::HolmOak, 1.2, 0.35, [158, 172, 136], [120, 108, 88]),
        TreeForm::Oleander => (Spray::HolmOak, 1.3, 0.4, [104, 122, 88], [110, 98, 80]),
    };
    let blossom = (form == TreeForm::Oleander).then_some(([248, 150, 172], 0.8));
    Skeleton {
        boughs: drawn.boughs,
        limbs: drawn.limbs,
        spray,
        spray_metres: sized(metres),
        waist,
        green,
        bark,
        blossom,
    }
}

/// Boughs and limbs as they are drawn.
#[derive(Default)]
struct Drawn {
    boughs: Vec<Bough>,
    limbs: Vec<Limb>,
}

impl Drawn {
    /// A limb that bends once on its way, thinning from one radius to another.
    fn limb(&mut self, ends: (Vec3, Vec3), knee: Vec3, thick: (f32, f32), minor: bool) {
        let middle = f32::midpoint(thick.0, thick.1);
        self.limbs.push(Limb {
            path: vec![(ends.0, thick.0), (knee, middle), (ends.1, thick.1)],
            sides: if minor { 3 } else { 5 },
            minor,
        });
    }

    /// A few thin branches from a point of a limb into a bough.
    fn twigs(&mut self, from: Vec3, bough: &Bough, thick: f32, count: u32, rng: &mut DetRng) {
        for _ in 0..count {
            let out = Vec3::new(
                rng.range(-1.0, 1.0),
                rng.range(-0.2, 1.0),
                rng.range(-1.0, 1.0),
            );
            let to = bough.centre + out.normalize_or(Vec3::Y) * bough.radii * 0.75;
            self.limbs.push(Limb {
                path: vec![(from, thick), (to, thick * 0.35)],
                sides: 3,
                minor: true,
            });
        }
    }
}

/// The sizes a crown is drawn with.
struct Frame {
    reach: f32,
    deep: f32,
    neck: f32,
}

impl Frame {
    /// A point at a bearing, a part of the reach from the axis, a part of the
    /// depth above the trunk.
    fn at(&self, turn: f32, out: f32, up: f32) -> Vec3 {
        let (sin, cos) = turn.sin_cos();
        Vec3::new(
            cos * out * self.reach,
            up * self.deep,
            sin * out * self.reach,
        )
    }

    /// A bough there, its half width a part of the reach and its half depth
    /// a part of the depth.
    fn bough(&self, centre: Vec3, wide: f32, tall: f32) -> Bough {
        Bough {
            centre,
            radii: Vec3::new(wide * self.reach, tall * self.deep, wide * self.reach),
            under: 0.7,
            rise: Vec3::Y * 0.4,
            leafy: 1.0,
        }
    }

    /// The stem that goes on into the crown, up to a part of its depth.
    fn leader(&self, up: f32, drawn: &mut Drawn, rng: &mut DetRng) {
        let sway = |rng: &mut DetRng| rng.range(-0.05, 0.05);
        let (a, b) = (
            Vec3::new(
                sway(rng) * self.reach,
                up * 0.5 * self.deep,
                sway(rng) * self.reach,
            ),
            Vec3::Y * up * self.deep,
        );
        drawn.limbs.push(Limb {
            path: vec![
                (-Vec3::Y * 0.1, self.neck),
                (a, self.neck * 0.65),
                (b, self.neck * 0.2),
            ],
            sides: 5,
            minor: false,
        });
    }

    /// Four or five heavy limbs from a fork, up and wide: each carries a
    /// high bough, a low one that hangs out, one inwards to close the crown.
    fn plane(&self, rng: &mut DetRng) -> Drawn {
        let mut drawn = Drawn::default();
        let count = 4 + rng.below(2);
        let start = rng.range(0.0, TAU);
        for side in 0..count {
            let turn = start + (side as f32 + rng.range(-0.22, 0.22)) * TAU / count as f32;
            let knee = self.at(turn, rng.range(0.2, 0.28), rng.range(0.22, 0.3));
            let end = self.at(turn, rng.range(0.5, 0.62), rng.range(0.5, 0.64));
            drawn.limb(
                (Vec3::ZERO, end),
                knee,
                (self.neck * 0.8, self.neck * 0.3),
                false,
            );
            let mut high = self.bough(end + Vec3::Y * self.deep * 0.03, 0.42, 0.2);
            high.radii *= rng.range(0.88, 1.08);
            drawn.twigs(
                end - Vec3::Y * self.deep * 0.1,
                &high,
                self.neck * 0.22,
                3,
                rng,
            );
            drawn.boughs.push(high);
            // Lower and further out, on a limb of its own.
            let aside = turn + rng.range(0.2, 0.8);
            let low = self.at(aside, rng.range(0.6, 0.72), rng.range(0.22, 0.38));
            let mut hanging = self.bough(low, 0.35, 0.16);
            hanging.rise = Vec3::Y * -0.25;
            drawn.limb(
                (knee, low),
                knee.lerp(low, 0.5) + Vec3::Y * self.deep * 0.05,
                (self.neck * 0.38, self.neck * 0.14),
                false,
            );
            drawn.boughs.push(hanging);
            // Between two limbs, higher up.
            let between = turn + TAU / count as f32 * 0.5;
            let mid = self.at(between, rng.range(0.32, 0.46), rng.range(0.66, 0.78));
            drawn.limb(
                (knee, mid),
                knee.lerp(mid, 0.5),
                (self.neck * 0.34, self.neck * 0.12),
                true,
            );
            drawn.boughs.push(self.bough(mid, 0.36, 0.17));
        }
        self.leader(0.8, &mut drawn, rng);
        let top = self.at(rng.range(0.0, TAU), 0.1, 0.84);
        drawn.boughs.push(self.bough(top, 0.36, 0.15));
        drawn
    }

    /// Boughs all along a stem, one after the other around it, as far out as
    /// the outline says at their height.
    fn along_a_stem(
        &self,
        count: u32,
        (from, to): (f32, f32),
        outline: &dyn Fn(f32) -> f32,
        (wide, tall, drop): (f32, f32, f32),
        rng: &mut DetRng,
    ) -> Drawn {
        let mut drawn = Drawn::default();
        self.leader(to * 0.95, &mut drawn, rng);
        let start = rng.range(0.0, TAU);
        for number in 0..count {
            let part = (number as f32 + rng.range(0.2, 0.8)) / count as f32;
            let up = from + (to - from) * part;
            let out = outline(part);
            let turn = start + number as f32 * GOLDEN + rng.range(-0.2, 0.2);
            let centre = self.at(turn, out * (1.0 - wide * 0.75), up);
            let mut bough = self.bough(centre, wide * (0.55 + 0.5 * out), tall);
            bough.radii *= rng.range(0.88, 1.12);
            let foot = Vec3::Y * ((up - drop * out).max(0.02) * self.deep);
            let thick = self.neck * (0.42 - 0.25 * part);
            drawn.limb(
                (foot, centre),
                foot.lerp(centre, 0.55) + Vec3::Y * self.deep * 0.02,
                (thick, thick * 0.4),
                out < 0.5,
            );
            drawn.twigs(foot.lerp(centre, 0.6), &bough, thick * 0.5, 2, rng);
            drawn.boughs.push(bough);
        }
        drawn
    }

    /// An egg, the broad end down, full of boughs.
    fn linden(&self, rng: &mut DetRng) -> Drawn {
        let egg = |part: f32| ((0.12 + 0.86 * part).powf(0.72) * PI).sin().max(0.12);
        let mut drawn = self.along_a_stem(15, (0.08, 0.9), &egg, (0.4, 0.14, 0.22), rng);
        for bough in &mut drawn.boughs {
            bough.rise = Vec3::Y * -0.1;
        }
        // The dark heart one does not see through.
        let mut heart = self.bough(Vec3::Y * self.deep * 0.46, 0.5, 0.34);
        heart.leafy = 0.5;
        drawn.boughs.push(heart);
        drawn
    }

    /// A low dome, close and dark, on several limbs from low down.
    fn holm_oak(&self, rng: &mut DetRng) -> Drawn {
        let mut drawn = Drawn::default();
        self.leader(0.7, &mut drawn, rng);
        let start = rng.range(0.0, TAU);
        for number in 0..15 {
            let part = (number as f32 + rng.range(0.2, 0.8)) / 15.0;
            let up = 0.14 + 0.72 * part;
            let dome = (1.0 - ((up - 0.28).max(0.0) / 0.74).powi(2))
                .max(0.0)
                .sqrt();
            let turn = start + number as f32 * GOLDEN;
            let mut bough = self.bough(self.at(turn, dome * 0.66, up), 0.36, 0.17);
            bough.radii *= rng.range(0.85, 1.12);
            bough.under = 0.55;
            let foot = Vec3::Y * self.deep * (up - 0.34).max(0.0);
            drawn.limb(
                (foot, bough.centre),
                foot.lerp(bough.centre, 0.5) + Vec3::Y * self.deep * 0.03,
                (self.neck * 0.5, self.neck * 0.16),
                part > 0.55,
            );
            drawn.boughs.push(bough);
        }
        let mut heart = self.bough(Vec3::Y * self.deep * 0.42, 0.55, 0.3);
        heart.leafy = 0.5;
        drawn.boughs.push(heart);
        drawn
    }

    /// An umbrella: bare ribs that open from the top of the trunk, and
    /// cushions of needles on them, side by side, in a low dome; nothing
    /// underneath.
    fn stone_pine(&self, rng: &mut DetRng) -> Drawn {
        let mut drawn = Drawn::default();
        let start = rng.range(0.0, TAU);
        let mut ring = |count: u32, out: f32, up: f32, size: (f32, f32), first: f32| {
            for side in 0..count {
                let turn =
                    start + first + (side as f32 + rng.range(-0.22, 0.22)) * TAU / count as f32;
                let out = out * rng.range(0.9, 1.08);
                let mut pad = self.bough(
                    self.at(turn, out, up + rng.range(-0.05, 0.05)),
                    size.0,
                    size.1,
                );
                pad.radii *= rng.range(0.86, 1.14);
                pad.under = 0.42;
                pad.rise = Vec3::Y * 0.9;
                pad.leafy = 1.25;
                let end = pad.centre - Vec3::Y * pad.radii.y * 0.35;
                let knee = self.at(turn, out * 0.45, up * 0.42);
                let foot = -Vec3::Y * self.deep * rng.range(0.0, 0.12);
                let thick = self.neck * rng.range(0.34, 0.5);
                drawn.limb((foot, end), knee, (thick, thick * 0.35), false);
                drawn.twigs(knee.lerp(end, 0.4), &pad, thick * 0.35, 2, rng);
                drawn.boughs.push(pad);
            }
        };
        ring(9, 0.72, 0.5, (0.29, 0.21), 0.0);
        ring(6, 0.43, 0.68, (0.31, 0.2), 0.35);
        ring(2, 0.14, 0.8, (0.3, 0.17), 0.9);
        drawn
    }

    /// A flame: everything goes up, close to the stem, clothed to the foot.
    fn cypress(&self, rng: &mut DetRng) -> Drawn {
        if self.reach > self.deep * STOUT {
            return self.stout_cypress(rng);
        }
        let mut drawn = Drawn::default();
        self.leader(0.9, &mut drawn, rng);
        let floors = (self.deep / self.reach * 1.1).clamp(5.0, 12.0) as u32;
        for floor in 0..floors {
            let part = (floor as f32 + 0.5) / floors as f32;
            let flame = ((0.06 + 0.92 * part).powf(0.6) * PI).sin().max(0.16);
            let lean = self.at(rng.range(0.0, TAU), 0.1 * rng.unit(), part * 0.94);
            let mut bough = self.bough(lean, flame * 0.88, 0.8 / floors as f32);
            bough.rise = Vec3::Y * 2.6;
            bough.under = 0.9;
            bough.leafy = 1.5;
            drawn.boughs.push(bough);
        }
        drawn
    }

    /// One nobody clipped for years: several flames side by side, open here
    /// and there, broadest at a third of its height.
    fn stout_cypress(&self, rng: &mut DetRng) -> Drawn {
        let flame = |part: f32| ((0.16 + 0.8 * part).powf(0.62) * PI).sin().max(0.12);
        let mut drawn = self.along_a_stem(22, (0.05, 0.9), &flame, (0.46, 0.13, 0.3), rng);
        for bough in &mut drawn.boughs {
            bough.rise = Vec3::Y * 2.4;
            bough.under = 0.9;
            bough.leafy = 1.0;
        }
        let mut heart = self.bough(Vec3::Y * self.deep * 0.4, 0.55, 0.4);
        heart.rise = Vec3::Y * 2.4;
        drawn.boughs.push(heart);
        drawn
    }

    /// Tall and light: long boughs that go up along the stem.
    fn poplar(&self, rng: &mut DetRng) -> Drawn {
        let spindle = |part: f32| ((0.14 + 0.8 * part).powf(0.8) * PI).sin().max(0.15);
        let mut drawn = self.along_a_stem(14, (0.07, 0.9), &spindle, (0.42, 0.12, 0.2), rng);
        for bough in &mut drawn.boughs {
            bough.rise = Vec3::Y * 0.9;
            bough.leafy = 0.85;
        }
        drawn
    }

    /// A broad flame: branches from the foot, all of them upwards, so many
    /// that one does not see the stem; the tips stand apart against the sky.
    fn hornbeam(&self, rng: &mut DetRng) -> Drawn {
        let flame = |part: f32| ((0.2 + 0.76 * part).powf(0.66) * PI).sin().max(0.1);
        let mut drawn = self.along_a_stem(17, (0.05, 0.92), &flame, (0.32, 0.17, 0.34), rng);
        for bough in &mut drawn.boughs {
            bough.rise = Vec3::Y * 2.0;
            bough.leafy = 1.1;
        }
        let mut heart = self.bough(Vec3::Y * self.deep * 0.4, 0.5, 0.36);
        heart.rise = Vec3::Y * 1.5;
        heart.leafy = 0.6;
        drawn.boughs.push(heart);
        drawn
    }

    /// Low and wide, on three or four limbs that part soon: shoots stand up
    /// all over it, and one sees the sky through.
    fn olive(&self, rng: &mut DetRng) -> Drawn {
        let mut drawn = Drawn::default();
        let start = rng.range(0.0, TAU);
        for number in 0..13 {
            let part = (number as f32 + rng.range(0.2, 0.8)) / 13.0;
            let up = 0.2 + 0.6 * part;
            let out = (1.0 - ((up - 0.42) / 0.62).powi(2)).max(0.05).sqrt() * 0.7;
            let turn = start + number as f32 * GOLDEN;
            let mut bough = self.bough(self.at(turn, out, up), 0.34, 0.17);
            bough.radii *= rng.range(0.82, 1.15);
            bough.rise = Vec3::Y * 0.8;
            bough.leafy = rng.range(0.75, 1.0);
            let knee = self.at(turn, out * 0.22, up * 0.4);
            drawn.limb(
                (Vec3::ZERO, bough.centre),
                knee,
                (self.neck * 0.6, self.neck * 0.14),
                number > 5,
            );
            drawn.twigs(
                knee.lerp(bough.centre, 0.5),
                &bough,
                self.neck * 0.16,
                2,
                rng,
            );
            drawn.boughs.push(bough);
        }
        let mut heart = self.bough(Vec3::Y * self.deep * 0.42, 0.5, 0.26);
        heart.leafy = 0.4;
        drawn.boughs.push(heart);
        drawn
    }

    /// Round, or nearly: any tree of a street. No two stand alike: one is
    /// fuller low down, one higher up, one has lost a bough.
    fn broadleaf(&self, rng: &mut DetRng) -> Drawn {
        let mut drawn = Drawn::default();
        self.leader(0.75, &mut drawn, rng);
        let start = rng.range(0.0, TAU);
        let count = 10 + rng.below(4);
        let (middle, round) = (rng.range(0.42, 0.54), rng.range(0.52, 0.62));
        let heavy = rng.range(0.0, TAU);
        for number in 0..count {
            // Around a ball, from its lower half to its top.
            let high = -0.6 + 1.55 * (number as f32 + rng.range(0.1, 0.9)) / count as f32;
            let flat = (1.0 - high * high).max(0.05).sqrt();
            let turn = start + number as f32 * GOLDEN + rng.range(-0.3, 0.3);
            // One side is a little heavier than the other.
            let out = flat * round * (1.0 + 0.14 * (turn - heavy).cos());
            let mut bough = self.bough(self.at(turn, out, middle + high * 0.35), 0.38, 0.17);
            bough.radii *= rng.range(0.78, 1.16);
            bough.leafy = rng.range(0.8, 1.15);
            let foot = Vec3::Y * self.deep * (0.12 + 0.3 * high).max(0.0);
            drawn.limb(
                (foot, bough.centre),
                foot.lerp(bough.centre, 0.5) + Vec3::Y * self.deep * 0.03,
                (self.neck * 0.5, self.neck * 0.18),
                number > 6,
            );
            drawn.twigs(
                foot.lerp(bough.centre, 0.6),
                &bough,
                self.neck * 0.2,
                2,
                rng,
            );
            drawn.boughs.push(bough);
        }
        drawn
    }

    /// Floors of level boughs, each shorter than the one below, the tips
    /// hanging a little: a cedar.
    fn conifer(&self, rng: &mut DetRng) -> Drawn {
        let mut drawn = Drawn::default();
        self.leader(0.97, &mut drawn, rng);
        let floors = 8;
        for floor in 0..floors {
            let part = floor as f32 / floors as f32;
            let long = (1.0 - part).powf(0.85) * rng.range(0.92, 1.05);
            let arms = if part < 0.6 { 6 } else { 4 };
            let start = floor as f32 * GOLDEN;
            for arm in 0..arms {
                let turn = start + (arm as f32 + rng.range(-0.25, 0.25)) * TAU / arms as f32;
                let up = 0.03 + 0.9 * part + rng.range(-0.025, 0.025);
                let long = long * rng.range(0.8, 1.05);
                let (foot, end) = (self.at(turn, 0.0, up), self.at(turn, long * 0.9, up + 0.01));
                drawn.limb(
                    (foot, end),
                    self.at(turn, long * 0.45, up + 0.02),
                    (self.neck * 0.32, self.neck * 0.08),
                    part > 0.4,
                );
                let (sin, cos) = turn.sin_cos();
                let mut flat = self.bough(self.at(turn, long * 0.62, up + 0.01), long * 0.4, 0.035);
                flat.rise = Vec3::new(cos, -0.3, sin) * 1.6;
                flat.under = 0.5;
                flat.leafy = 1.1;
                drawn.boughs.push(flat);
            }
        }
        let mut tip = self.bough(Vec3::Y * self.deep * 0.93, 0.12, 0.07);
        tip.rise = Vec3::Y * 2.0;
        drawn.boughs.push(tip);
        drawn
    }
}

/// The fronds of a palm: some stand up in the middle, most arch out, the
/// oldest hang. Nothing for the other habits.
pub(super) fn fronds(
    form: TreeForm,
    (reach, deep): (f32, f32),
    seen: Seen,
    rng: &mut DetRng,
) -> Vec<Strip> {
    if form != TreeForm::Palm {
        return Vec::new();
    }
    let (count, pieces) = match seen {
        Seen::Near => (34_u32, 5_u32),
        Seen::Far => (20, 3),
    };
    (0..count)
        .map(|number| {
            // From the bud in the middle to the skirt of old fronds.
            let age = (number as f32 + 0.5) / count as f32;
            let turn = number as f32 * GOLDEN + rng.range(-0.15, 0.15);
            let (sin, cos) = turn.sin_cos();
            let (out, across) = (Vec3::new(cos, 0.0, sin), Vec3::new(-sin, 0.0, cos));
            let long = reach * 1.12 * (0.75 + 0.35 * (age * PI).sin()) * rng.range(0.92, 1.06);
            let wide = (long * 0.15).max(0.2);
            let mut angle = 1.42 - 1.75 * age + rng.range(-0.1, 0.1);
            let bend = 0.75 + 0.75 * age;
            let mut point = out * reach * 0.03 - Vec3::Y * deep * 0.05 * age;
            let (mut rib, mut sides) = (vec![point], Vec::new());
            for piece in 0..=pieces {
                let (up, on) = angle.sin_cos();
                // The leaflets rise from the rib like the sides of a valley.
                let lift = Vec3::new(-cos * up, on, -sin * up) * 0.35;
                sides.push(((across + lift) * wide, (lift - across) * wide));
                if piece < pieces {
                    point += (out * on + Vec3::Y * up) * long / pieces as f32;
                    rib.push(point);
                    angle -= bend / pieces as f32;
                }
            }
            Strip {
                rib,
                sides,
                tone: rng.range(0.85, 1.12) * (1.0 - 0.25 * age),
            }
        })
        .collect()
}
