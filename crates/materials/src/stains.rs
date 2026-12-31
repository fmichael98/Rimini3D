//! What the years leave on a wall, as films to lay over it: one sheet of
//! strips, each of a kind of stain ([`Stain`]), see-through where the wall is
//! clean.
//!
//! The sheet repeats without a seam from left to right, so a strip can run
//! along a wall as far as it likes; from top to bottom each strip is a thing
//! of its own. How opaque a point is, is in the fourth number; the colour is
//! left almost white, for the geometry to say (black under a cornice, green
//! at the foot of a pier), but for the bricks of another making, which bring
//! their own.
//!
//! The bricks lie in the very courses of [`Surface::PaleBrick`], joint on
//! joint: the strip is four of its repetitions wide and one high.
//!
//! [`Surface::PaleBrick`]: crate::Surface::PaleBrick

use crate::noise::{clouds, hash, smoothstep, value};
use crate::paint::{bond, laid, mix, srgb};
use crate::{Texture, to_srgb};

/// How many metres the sheet covers: four repetitions of the pale brick.
pub(crate) const SIDE: f32 = 1.56 * BRICKS_ACROSS as f32;
/// How many repetitions of the pale brick the strip of bricks is wide.
pub const BRICKS_ACROSS: u8 = 4;

/// The strips of the sheet are measured in this many parts of its height.
const PARTS: f32 = 64.0;
/// What is left out at the two edges of a strip, as a share of the height of
/// the sheet: else a renderer would mix in a little of the strip beside it.
const MARGIN: f32 = 1.0 / 256.0;

/// One strip of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stain {
    /// Bricks of another making, one here and a patch of them there.
    Bricks,
    /// Streaks that hang from its upper edge and die out below.
    Runs,
    /// Patches and spots, none at its edges.
    Blotches,
    /// Damp that stands on its lower edge and ends above in a ragged line.
    Damp,
    /// Flakes with a sharp edge, none at the edges of the strip.
    Flakes,
    /// A crust that hangs from its upper edge, close and lumpy.
    Crust,
}

impl Stain {
    /// Every strip, from the top of the sheet.
    pub const ALL: [Self; 6] = [
        Self::Bricks,
        Self::Runs,
        Self::Blotches,
        Self::Damp,
        Self::Flakes,
        Self::Crust,
    ];

    /// Where the strip begins and ends, in parts of the sheet.
    fn parts(self) -> (f32, f32) {
        match self {
            Self::Bricks => (0.0, 16.0),
            Self::Runs => (16.0, 30.0),
            Self::Blotches => (30.0, 42.0),
            Self::Damp => (42.0, 52.0),
            Self::Flakes => (52.0, 60.0),
            Self::Crust => (60.0, 64.0),
        }
    }

    /// From where to where the strip goes down the sheet, 0 at its top and
    /// 1 at its foot. The bricks take all theirs, so that their courses
    /// stay those of the wall; the others leave a hair at each edge.
    pub fn frame(self) -> (f32, f32) {
        let (from, to) = self.parts();
        let margin = if self == Self::Bricks { 0.0 } else { MARGIN };
        (from / PARTS + margin, to / PARTS - margin)
    }

    /// How high the strip is on a wall when it is not stretched, in metres.
    pub fn metres(self) -> f32 {
        let (from, to) = self.frame();
        (to - from) * SIDE
    }

    /// How opaque the strip is at a point, and its colour: `u` along the
    /// sheet, `t` from the top of the strip to its foot.
    fn at(self, u: f32, t: f32) -> (f32, [f32; 3]) {
        match self {
            Self::Bricks => bricks(u, t),
            Self::Runs => (runs(u, t), PALE),
            Self::Blotches => (blotches(u, t), PALE),
            Self::Damp => (damp(u, t), PALE),
            Self::Flakes => flakes(u, t),
            Self::Crust => (crust(u, t), PALE),
        }
    }
}

/// The colour of what the geometry colours.
const PALE: [f32; 3] = [1.0; 3];

/// Streaks of two widths (six centimetres and three), in groups, each as
/// long as it happens to be; and between them the thin film of all that
/// water, strongest at the top.
fn runs(u: f32, t: f32) -> f32 {
    let groups = clouds(u * 14.0, t * 0.6, (14, 64), 3, 201);
    let wide = value(
        u * 100.0 + 0.6 * value(u * 30.0, t * 3.0, (30, 64), 206),
        t * 1.2,
        (100, 64),
        202,
    );
    let narrow = value(u * 230.0, t * 1.6, (230, 64), 203);
    let long = 0.22 + 0.78 * value(u * 62.0, 0.5, (62, 64), 204);
    let streak = smoothstep(0.5, 0.78, 0.46 * wide + 0.24 * narrow + 0.42 * groups);
    let fade = 1.0 - smoothstep(long * 0.25, long, t);
    let film = 0.42 * (1.0 - t).max(0.0).powf(2.2) * (0.35 + groups);
    let grain = 0.86 + 0.28 * value(u * 700.0, t * 60.0, (700, 64), 205);
    ((0.95 * streak * fade + film) * grain).min(1.0) * (1.0 - smoothstep(0.9, 1.0, t))
}

/// Patches a hand or two wide with frayed edges, and spots of a few
/// centimetres among them.
fn blotches(u: f32, t: f32) -> f32 {
    let edge = smoothstep(0.0, 0.16, t.min(1.0 - t));
    let field = clouds(u * 18.0, t * 3.4, (18, 64), 5, 211);
    let spots = clouds(u * 90.0, t * 17.0, (90, 64), 3, 212);
    let patch = smoothstep(0.52, 0.7, field);
    let spot = smoothstep(0.66, 0.76, spots) * smoothstep(0.42, 0.6, field);
    ((0.75 * patch * (0.5 + spots) + 0.5 * spot) * edge).min(1.0)
}

/// Up to a line that wanders between a third of the strip and its top; the
/// line itself is a little darker, as a tide leaves it.
fn damp(u: f32, t: f32) -> f32 {
    let up = 1.0 - t;
    let line = 0.3
        + 0.62 * clouds(u * 7.0, 0.5, (7, 64), 4, 221)
        + 0.12 * (value(u * 90.0, 0.5, (90, 64), 222) - 0.5);
    let body = 1.0 - smoothstep(line - 0.3, line, up);
    let tide = 0.3 * (1.0 - smoothstep(0.0, 0.07, (up - line + 0.07).abs()));
    let mottled = 0.66 + 0.5 * clouds(u * 40.0, t * 7.0, (40, 64), 4, 223);
    ((body * (0.62 + 0.38 * (1.0 - up)) + tide * body.min(0.6)) * mottled).min(1.0)
        * (1.0 - smoothstep(0.93, 1.0, up))
}

/// Flakes with a clean edge; their upper rim is in the shade of the coat
/// that still holds.
fn flakes(u: f32, t: f32) -> (f32, [f32; 3]) {
    let field = |t: f32| {
        // Towards the edges of the strip less and less has fallen, never a
        // flake cut straight.
        let edge = 0.3 * (1.0 - smoothstep(0.0, 0.3, t.min(1.0 - t)));
        clouds(u * 13.0, t * 1.7, (13, 64), 5, 231) - edge
    };
    let fallen = |t: f32| smoothstep(0.58, 0.6, field(t));
    let here = fallen(t);
    let rim = here * (1.0 - fallen(t - 0.016));
    let grain = 0.86 + 0.28 * value(u * 300.0, t * 38.0, (300, 64), 232);
    (here, [grain * (1.0 - 0.45 * rim); 3])
}

/// Thick at the top, ending in lobes.
fn crust(u: f32, t: f32) -> f32 {
    let lobes = 0.3 + 0.75 * clouds(u * 34.0, 0.5, (34, 64), 3, 241);
    let grain = 0.72 + 0.56 * clouds(u * 130.0, t * 8.0, (130, 64), 3, 242);
    ((1.0 - smoothstep(lobes * 0.35, lobes, t)) * grain).min(1.0) * (1.0 - smoothstep(0.9, 1.0, t))
}

/// Whole bricks in the courses of the pale brick: more of them where a patch
/// was mended, a few anywhere.
fn bricks(u: f32, t: f32) -> (f32, [f32; 3]) {
    let across = 6 * i32::from(BRICKS_ACROSS);
    let (du, dv, id, id2) = bond(u, t, 24, across, 61);
    let inside = smoothstep(0.0, 2.5, (du * 260.0).min(dv * 65.0) - 3.5);
    // The brick the point is on: all of it is mended, or nothing.
    let (along, down) = laid(u, t, 24, across, 61);
    let (column, course) = (along.floor().rem_euclid(across as f32), down.floor());
    let mended = value(column / 4.0, course / 5.0, (across / 4, 64), 251);
    let there = id < 0.12 + 0.62 * smoothstep(0.55, 0.75, mended);
    let body = if id2 < 0.44 {
        mix(srgb(168, 88, 60), srgb(196, 122, 86), id2 / 0.44)
    } else if id2 < 0.56 {
        srgb(112, 76, 64) // overfired
    } else if id2 < 0.8 {
        srgb(206, 178, 126) // straw
    } else {
        srgb(222, 212, 198) // washed with lime
    };
    let grit = 0.84 + 0.32 * clouds(u * 384.0, t * 96.0, (384, 96), 2, 252);
    let share = 0.7 + 0.3 * hash(column as i32, course as i32, 253);
    let opaque = if there { inside * share } else { 0.0 };
    (opaque, body.map(|channel| (channel * grit).min(1.0)))
}

/// Paints the sheet, `size` pixels a side.
pub(crate) fn paint(size: u32) -> Texture {
    let side = size as usize;
    let mut texture = Texture {
        size,
        tile_metres: SIDE,
        albedo: Vec::with_capacity(side * side * 4),
        // A film is flat, and as dull as dust.
        normal: [128, 128, 255, 255].repeat(side * side),
        orm: [255, 240, 0, 255].repeat(side * side),
    };
    for y in 0..side {
        let v = (y as f32 + 0.5) / side as f32;
        let strip = Stain::ALL
            .into_iter()
            .find(|strip| v * PARTS < strip.parts().1)
            .unwrap_or(Stain::Crust);
        let (from, to) = strip.frame();
        let t = ((v - from) / (to - from)).clamp(0.0, 0.999_99);
        for x in 0..side {
            let (opaque, colour) = strip.at((x as f32 + 0.5) / side as f32, t);
            texture.albedo.extend(colour.map(to_srgb));
            texture
                .albedo
                .push((opaque.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }
    texture
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Surface;

    /// How opaque the sheet is on average over a part of a strip, from
    /// `from` to `to` down it.
    fn opacity(sheet: &Texture, strip: Stain, (from, to): (f32, f32)) -> f32 {
        let side = sheet.size as usize;
        let (top, foot) = strip.frame();
        let row = |t: f32| ((top + (foot - top) * t) * side as f32) as usize;
        let rows = row(from)..row(to).max(row(from) + 1);
        let count = rows.len() * side;
        let sum: f32 = rows
            .flat_map(|y| (0..side).map(move |x| (y * side + x) * 4 + 3))
            .map(|at| f32::from(sheet.albedo[at]) / 255.0)
            .sum();
        sum / count as f32
    }

    #[test]
    fn the_strips_share_the_sheet_and_the_bricks_are_as_high_as_their_courses() {
        let mut from = 0.0;
        for strip in Stain::ALL {
            assert_eq!(strip.parts().0, from, "{strip:?}");
            from = strip.parts().1;
            let (top, foot) = strip.frame();
            assert!(top < foot && top >= 0.0 && foot <= 1.0);
        }
        assert_eq!(from, PARTS);
        let laid = Surface::PaleBrick.tile_metres();
        assert!((Stain::Bricks.metres() - laid).abs() < 1e-5);
        assert!((SIDE - laid * f32::from(BRICKS_ACROSS)).abs() < 1e-5);
        assert_eq!(Surface::Stains.tile_metres(), SIDE);
    }

    #[test]
    fn what_hangs_starts_at_the_top_and_what_climbs_at_the_foot() {
        let sheet = paint(256);
        for hangs in [Stain::Runs, Stain::Crust] {
            let (high, low) = (
                opacity(&sheet, hangs, (0.0, 0.15)),
                opacity(&sheet, hangs, (0.85, 1.0)),
            );
            assert!(high > 0.3 && low < 0.08, "{hangs:?}: {high} {low}");
        }
        let (high, low) = (
            opacity(&sheet, Stain::Damp, (0.0, 0.1)),
            opacity(&sheet, Stain::Damp, (0.8, 1.0)),
        );
        assert!(low > 0.6 && high < 0.08, "{high} {low}");
        // Neither patches nor flakes are cut straight at an edge.
        for free in [Stain::Blotches, Stain::Flakes] {
            for edge in [(0.0, 0.03), (0.97, 1.0)] {
                assert!(opacity(&sheet, free, edge) < 0.05, "{free:?}");
            }
            let middle = opacity(&sheet, free, (0.3, 0.7));
            assert!((0.1..0.6).contains(&middle), "{free:?}: {middle}");
        }
    }

    #[test]
    fn the_bricks_of_another_making_are_whole_and_lie_between_the_joints() {
        let size = 1024;
        let (sheet, wall) = (paint(size), crate::paint(Surface::PaleBrick, 256));
        let side = size as usize;
        let (mut on_joints, mut on_bricks) = (0.0_f32, 0.0_f32);
        let (mut joints, mut bricks) = (0, 0);
        for y in 0..side / 4 {
            for x in 0..side {
                // The same point of the wall: its relief is low in a joint.
                let lies_flat = |x: usize, y: usize| {
                    let at = ((y % 256) * 256 + x % 256) * 4;
                    wall.normal[at].abs_diff(128) < 12 && wall.normal[at + 1].abs_diff(128) < 12
                };
                let opaque = f32::from(sheet.albedo[(y * side + x) * 4 + 3]) / 255.0;
                let (du, dv, ..) = bond(x as f32 / 256.0, (y as f32 + 0.5) / 256.0, 24, 6, 61);
                if (du * 260.0).min(dv * 65.0) < 2.0 {
                    on_joints += opaque;
                    joints += 1;
                } else if lies_flat(x, y) {
                    on_bricks += opaque;
                    bricks += 1;
                }
            }
        }
        let (on_joints, on_bricks) = (on_joints / joints as f32, on_bricks / bricks as f32);
        assert!(on_joints < 0.04, "{on_joints}");
        assert!((0.12..0.5).contains(&on_bricks), "{on_bricks}");
    }

    #[test]
    fn the_sheet_has_no_seam_and_is_always_the_same() {
        let sheet = paint(256);
        assert_eq!(sheet, paint(256));
        let step = |a: usize, b: usize| -> f32 {
            (0..256)
                .map(|y| {
                    let at = |x: usize| f32::from(sheet.albedo[(y * 256 + x) * 4 + 3]);
                    (at(a) - at(b)).abs()
                })
                .sum::<f32>()
                / 256.0
        };
        let usual = (0..255).map(|x| step(x, x + 1)).sum::<f32>() / 255.0;
        let seam = step(255, 0);
        assert!(seam < usual * 2.0 + 2.0, "{seam} against {usual}");
    }
}
