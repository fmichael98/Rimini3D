//! Slabs of grey sandstone split by hand, each of them a picture of its own.
//!
//! A paving painted whole comes back every few metres, and the eye finds it.
//! Here the picture is a store of slabs instead: courses of three widths,
//! every stone with its own face and half of the joints around it. Whoever
//! lays a floor takes them out one by one ([`split_slabs`]), in any order
//! and either way round, and no two pieces of ground are the same.
//!
//! Measured on photographs of piazza Tre Martiri laid flat (2026): courses
//! 37.5 cm wide in the bays at the sides, 47 cm where the carts went down
//! the middle, a slip 18 cm wide between two joints around each bay; stones
//! from a hand to a metre and a half long; faces split along the bed of the
//! stone, that break away in flakes.

use crate::Texel;
use crate::noise::{cells, clouds, hash, smoothstep, value};
use crate::paint::{blend, mix, scaled, srgb};

/// The side of the picture, in millimetres.
pub(crate) const SIDE: f32 = 4600.0;

/// A width a course of split slabs is laid in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Course {
    /// The middle of the square: 47 cm.
    Wide,
    /// The bays at its sides: 37.5 cm.
    Narrow,
    /// The slip that frames a bay: 18 cm.
    Slip,
}

/// How many courses of a kind the picture has, how wide each is (in
/// millimetres) and how many stones are in it.
const STORE: [(Course, u8, f32, u8); 3] = [
    (Course::Wide, 5, 472.0, 5),
    (Course::Narrow, 5, 375.0, 6),
    (Course::Slip, 2, 182.5, 4),
];
/// How far a joint is from its place at most, as a part of a stone.
const UNEVEN: f32 = 0.3;

impl Course {
    /// How wide it is, joint to joint, in metres.
    pub fn width(self) -> f32 {
        STORE
            .iter()
            .find(|(course, ..)| *course == self)
            .map_or(0.0, |(_, _, width, _)| width / 1000.0)
    }
}

/// A slab of the picture of [`Surface::SplitSlabs`](crate::Surface), from
/// the middle of a joint to the middle of the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitSlab {
    /// Its top left corner on the picture, in metres.
    pub from: [f32; 2],
    /// How long it is, in metres. How wide, its course says.
    pub length: f32,
}

/// The courses of the picture from its top: which kind, where each starts
/// and how wide it is (in millimetres), how many stones it has.
fn courses() -> impl Iterator<Item = (Course, f32, f32, u8)> {
    let mut top = 0.0;
    STORE
        .iter()
        .flat_map(|&(course, count, width, stones)| {
            std::iter::repeat_n((course, width, stones), usize::from(count))
        })
        .map(move |(course, width, stones)| {
            let from = top;
            top += width;
            (course, from, width, stones)
        })
}

/// Where a joint of a course is, in millimetres. They count on past the
/// edge of the picture.
fn joint(course: usize, stones: u8, index: i32) -> f32 {
    let long = SIDE / f32::from(stones);
    let own = index.rem_euclid(i32::from(stones));
    (index as f32 + 0.5 + (hash(own, course as i32, 291) - 0.5) * 2.0 * UNEVEN) * long
}

/// The slabs there are to lay a course of a kind with.
pub fn split_slabs(wanted: Course) -> Vec<SplitSlab> {
    courses()
        .enumerate()
        .filter(|(_, (course, ..))| *course == wanted)
        .flat_map(|(index, (_, top, _, stones))| {
            (0..i32::from(stones)).map(move |stone| {
                let (from, to) = (joint(index, stones, stone), joint(index, stones, stone + 1));
                SplitSlab {
                    from: [from / 1000.0, top / 1000.0],
                    length: (to - from) / 1000.0,
                }
            })
        })
        .collect()
}

/// How far a point of the picture is from the nearest edge of its stone, in
/// millimetres, and three numbers of the stone.
fn stone_at(x: f32, y: f32) -> (f32, [f32; 3]) {
    let mut found = (0.0, [0.0; 3]);
    for (index, (_, top, width, stones)) in courses().enumerate() {
        if y >= top + width && top + width < SIDE - 0.5 {
            continue;
        }
        let long = SIDE / f32::from(stones);
        let mut stone = (x / long - 0.5).floor() as i32;
        if x < joint(index, stones, stone) {
            stone -= 1;
        } else if x >= joint(index, stones, stone + 1) {
            stone += 1;
        }
        let ends = (x - joint(index, stones, stone)).min(joint(index, stones, stone + 1) - x);
        let own = stone.rem_euclid(i32::from(stones));
        found = (
            ends.min(y - top).min(top + width - y),
            [292, 293, 294].map(|seed| hash(own, index as i32, seed)),
        );
        break;
    }
    found
}

/// The paint of the store of slabs. As pale as the palest there are: the
/// tint of each stone where it lies makes the darker ones.
pub(crate) fn split(u: f32, v: f32) -> Texel {
    let (inside, [id, other, third]) = stone_at(u * SIDE, v * SIDE);
    let grit = clouds(u * 380.0, v * 380.0, (380, 380), 3, 295);
    let chip = value(u * 170.0, v * 170.0, (170, 170), 296) - 0.5;
    let edge = inside + chip * 5.0;
    // The joint: pale mortar where it holds, a dark gap where it is gone.
    let held = smoothstep(
        0.24,
        0.42,
        clouds(u * 15.0, v * 15.0, (15, 15), 3, 297) + 0.08 * (grit - 0.5),
    );
    let gap = Texel {
        height: blend(0.05, 0.42, held),
        colour: scaled(
            mix(srgb(88, 85, 80), srgb(214, 208, 197), held),
            0.86 + 0.28 * grit,
        ),
        roughness: 0.95,
    };
    // The bed of the stone: a few leaves, one over the other. Most faces
    // broke clean along one of them, some are all steps.
    let rough = smoothstep(0.55, 0.95, other);
    let field = clouds(
        u * 21.0 + id * 21.0,
        v * 21.0 + third * 21.0,
        (21, 21),
        5,
        298,
    );
    let leaves = field * blend(2.2, 5.0, rough) + third;
    let step = leaves.fract();
    let depth = (leaves.floor() - third) / 5.0 + 0.2 * smoothstep(0.0, 0.07, step);
    // Where a leaf ends the edge is fresh: a thin pale line, dark below it.
    let fresh = smoothstep(0.0, 0.03, step) * (1.0 - smoothstep(0.06, 0.3, step));
    let under = smoothstep(0.9, 1.0, step);
    let stain = clouds(u * 9.0, v * 9.0, (9, 9), 3, 299);
    // What people dropped and trod in: a round spot the size of a coin.
    let (near, _, lot) = cells(u * 21.0, v * 21.0, (21, 21), 300);
    let spot = if lot < 0.13 {
        let size = 0.03 + lot * 0.35;
        1.0 - smoothstep(size, size + 0.03, near + 0.04 * chip)
    } else {
        0.0
    };
    let body = if id < 0.6 {
        srgb(166, 166, 165)
    } else if id < 0.85 {
        srgb(164, 165, 166)
    } else {
        srgb(167, 165, 162)
    };
    let strength = blend(0.24, 0.95, rough);
    let tone = (0.9 + 0.2 * grit)
        * (0.95 + 0.1 * third)
        * (0.93 + 0.14 * stain)
        * (1.0 + strength * (0.26 * fresh - 0.2 * under))
        * (1.0 - 0.24 * spot);
    let face = 0.62 + strength * 0.42 * (depth - 0.5) + 0.05 * (grit - 0.5);
    let top = smoothstep(4.0, 11.0, edge);
    Texel {
        height: blend(gap.height, face.clamp(0.42, 1.0), top),
        colour: mix(gap.colour, scaled(body, tone), smoothstep(4.5, 7.5, edge)),
        roughness: blend(gap.roughness, 0.6 + 0.2 * grit - 0.1 * spot, top),
    }
}

/// How wide a row of the two-tone cubes is, in metres, and how many rows
/// the picture has.
pub const TWO_TONE_ROWS: (f32, u8) = (0.14, 30);
/// The first rows of the picture, nearly all grey: those of the strip
/// between two pale bands.
const GREY_ROWS: u8 = 3;
/// How many cubes are in a row of the picture.
const PER_ROW: i32 = 32;

/// The stone a cube of the two-tone paving is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The pale beige of the bands.
    Pale,
    /// The grey of the slabs, or a brown one that came with them.
    Grey,
}

/// A cube of the picture of [`Surface::TwoToneCubes`](crate::Surface), from
/// the middle of a joint to the middle of the next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TwoToneCube {
    /// Its top left corner on the picture, in metres.
    pub from: [f32; 2],
    /// How long it is, in metres. All are as wide as their row.
    pub length: f32,
    /// What it is of.
    pub tone: Tone,
    /// Whether the mortar around it is gone, and its joints are dark.
    pub open: bool,
}

/// Where a cube of a row begins, in millimetres; they count on past the
/// edge of the picture.
fn cube_from(row: i32, cube: i32) -> f32 {
    let long = TWO_TONE_ROWS.0 * 1000.0 * f32::from(TWO_TONE_ROWS.1) / PER_ROW as f32;
    let own = cube.rem_euclid(PER_ROW);
    (cube as f32 + hash(row, 5, 313) + (hash(own, row, 314) - 0.5) * 0.52) * long
}

/// The stone of a cube, and how brown a grey one is. They came to hand in
/// lots: pale ones lie together, and there are stretches with hardly any.
fn cube_tone(row: i32, own: i32) -> (Tone, bool) {
    let (u, v) = (own as f32 / PER_ROW as f32, row as f32 / 30.0);
    let lot = clouds(u * 8.0, v * 8.0, (8, 8), 2, 321) - 0.5;
    let pale = if row < i32::from(GREY_ROWS) {
        0.2
    } else {
        0.41 + 1.5 * lot
    };
    let id = hash(own, row, 315);
    if id < pale {
        (Tone::Pale, false)
    } else {
        (Tone::Grey, id > 0.93)
    }
}

/// How much of the mortar is left at a point of the picture, 0 to 1.
fn mortar(u: f32, v: f32) -> f32 {
    smoothstep(0.44, 0.56, clouds(u * 9.0, v * 9.0, (9, 9), 3, 322))
}

/// The cubes there are to pave with one by one, without those of the strip
/// between two bands.
pub fn two_tone_cubes() -> Vec<TwoToneCube> {
    let (wide, rows) = TWO_TONE_ROWS;
    let tile = wide * f32::from(rows);
    (i32::from(GREY_ROWS)..i32::from(rows))
        .flat_map(|row| (0..PER_ROW).map(move |cube| (row, cube)))
        .map(|(row, cube)| {
            let [from, to] = [cube, cube + 1].map(|cube| cube_from(row, cube) / 1000.0);
            let top = wide * row as f32;
            TwoToneCube {
                from: [from, top],
                length: to - from,
                tone: cube_tone(row, cube).0,
                open: mortar(from.midpoint(to) / tile, (top + wide * 0.5) / tile) < 0.5,
            }
        })
        .collect()
}

/// Cubes of fourteen centimetres in rows along the picture, of the grey
/// stone of the slabs and of the pale beige of the bands, as they came to
/// hand. The first three rows are nearly all grey: they are laid in the
/// strip between two pale bands (piazza Tre Martiri, counted on the
/// photographs: one in five there, two in five elsewhere).
pub(crate) fn two_tone(u: f32, v: f32) -> Texel {
    let (wide, rows) = TWO_TONE_ROWS;
    let wide = wide * 1000.0;
    let row = ((v * f32::from(rows)).floor() as i32).rem_euclid(i32::from(rows));
    let split = |seed: u32| (value(u * 190.0, v * 190.0, (190, 190), seed) - 0.5) * 11.0;
    let x = u * wide * f32::from(rows) + split(311);
    let y = (v * f32::from(rows)).fract() * wide;
    let long = wide * f32::from(rows) / PER_ROW as f32;
    let mut cube = (x / long - hash(row, 5, 313)).floor() as i32;
    if x < cube_from(row, cube) {
        cube -= 1;
    } else if x >= cube_from(row, cube + 1) {
        cube += 1;
    }
    let (from, to) = (cube_from(row, cube), cube_from(row, cube + 1));
    let own = cube.rem_euclid(PER_ROW);
    let [id, second, third, fourth] = [315, 316, 317, 323].map(|seed| hash(own, row, seed));
    // The corners are rounder than the sides are uneven.
    let ends = (x - from).min(to - x);
    let sides = y.min(wide - y) + 0.5 * split(312);
    let edge = ends.min(sides) - 5.0 * (1.0 - smoothstep(0.0, 26.0, ends.max(sides)));
    let grit = clouds(u * 330.0, v * 330.0, (330, 330), 3, 318);
    let sand = value(u * 560.0, v * 560.0, (560, 560), 319);
    let dents = value(u * 120.0, v * 120.0, (120, 120), 320) - 0.5;
    let body = match cube_tone(row, own) {
        (Tone::Pale, _) => mix(srgb(192, 183, 170), srgb(224, 214, 200), second),
        (Tone::Grey, true) => srgb(160, 151, 141),
        (Tone::Grey, false) => mix(srgb(139, 138, 136), srgb(176, 173, 168), second),
    };
    let tone = (0.92 + 0.16 * third) * (0.86 + 0.28 * grit) * (0.95 + 0.1 * dents);
    // No face lies quite level, and some have sunk.
    let (along, down) = ((x - from) / (to - from) - 0.5, y / wide - 0.5);
    let tilt = 0.3 * ((id * 7.0).fract() - 0.5) * along + 0.3 * (fourth - 0.5) * down;
    let level = 0.76 + 0.2 * (second - 0.5) - if third < 0.08 { 0.16 } else { 0.0 };
    let held = mortar(u, v);
    let gap = Texel {
        height: blend(0.02, 0.4, held),
        colour: scaled(
            mix(srgb(84, 79, 72), srgb(152, 147, 138), held),
            0.75 + 0.45 * sand,
        ),
        roughness: 0.95,
    };
    let top = smoothstep(3.0, 20.0, edge);
    let face = level + tilt + 0.14 * dents + 0.06 * (grit - 0.5);
    Texel {
        height: blend(gap.height, face.clamp(0.42, 1.0), top),
        colour: mix(gap.colour, scaled(body, tone), smoothstep(3.0, 8.5, edge)),
        roughness: blend(gap.roughness, 0.64 + 0.2 * grit, top),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_courses_fill_the_picture_and_the_stones_fill_the_courses() {
        let height: f32 = courses().map(|(_, _, width, _)| width).sum();
        assert!((height - SIDE).abs() < 0.5, "{height}");
        for (course, count, _, stones) in STORE {
            let store = split_slabs(course);
            assert_eq!(store.len(), usize::from(count * stones));
            let long: f32 = store.iter().map(|slab| slab.length).sum();
            assert!((long - f32::from(count) * SIDE / 1000.0).abs() < 0.01);
            // From a hand to a metre and a half: the ones there are.
            for slab in store {
                assert!((0.28..1.9).contains(&slab.length), "{slab:?}");
            }
        }
        assert!((Course::Narrow.width() - 0.375).abs() < 1e-6);
    }

    #[test]
    fn a_slab_has_its_joints_at_its_edges_and_a_face_in_between() {
        for course in [Course::Wide, Course::Narrow, Course::Slip] {
            for slab in split_slabs(course) {
                let at = |along: f32, across: f32| {
                    let x = slab.from[0] + slab.length * along;
                    let y = slab.from[1] + course.width() * across;
                    stone_at((x * 1000.0).rem_euclid(SIDE), y * 1000.0)
                };
                assert!(at(0.001, 0.5).0 < 3.0 && at(0.999, 0.5).0 < 3.0);
                assert!(at(0.5, 0.01).0 < 6.0 && at(0.5, 0.99).0 < 6.0);
                assert!(at(0.5, 0.5).0 > 80.0, "{slab:?}");
                // One stone from end to end.
                assert_eq!(at(0.1, 0.5).1, at(0.9, 0.5).1);
            }
        }
    }

    #[test]
    fn a_cube_of_the_store_is_one_stone_between_its_joints() {
        let store = two_tone_cubes();
        assert_eq!(store.len(), 27 * 32);
        let tile = TWO_TONE_ROWS.0 * f32::from(TWO_TONE_ROWS.1);
        let (mut pale, mut open) = (0, 0);
        for cube in &store {
            assert!((0.05..0.22).contains(&cube.length), "{cube:?}");
            let at = |along: f32, down: f32| {
                two_tone(
                    (cube.from[0] + cube.length * along) / tile,
                    (cube.from[1] + TWO_TONE_ROWS.0 * down) / tile,
                )
            };
            // A face in the middle, lower at its sides.
            assert!(
                at(0.5, 0.5).height > at(0.5, 0.004).height + 0.05,
                "{cube:?}"
            );
            pale += usize::from(cube.tone == Tone::Pale);
            open += usize::from(cube.open);
        }
        let share = |count: usize| count as f32 / store.len() as f32;
        assert!((0.3..0.5).contains(&share(pale)), "{}", share(pale));
        assert!((0.25..0.75).contains(&share(open)), "{}", share(open));
    }

    #[test]
    fn pale_cubes_lie_together() {
        // The next in the row is of the same stone more often than by lot.
        let store = two_tone_cubes();
        let pale = |cube: &TwoToneCube| cube.tone == Tone::Pale;
        let share = store.iter().filter(|cube| pale(cube)).count() as f32 / store.len() as f32;
        let pairs = store
            .windows(2)
            .filter(|pair| pair[0].from[1] == pair[1].from[1]);
        let (mut both, mut all) = (0.0, 0.0);
        for pair in pairs {
            all += 1.0;
            both += f32::from(u8::from(pale(&pair[0]) && pale(&pair[1])));
        }
        assert!(
            both / all > 1.15 * share * share,
            "{both} of {all}, {share}"
        );
    }

    #[test]
    fn few_of_the_cubes_between_two_bands_are_pale() {
        let pale = |rows: std::ops::Range<u8>| {
            let mut found = (0, 0);
            for row in rows {
                for step in 0..600 {
                    let v = (f32::from(row) + 0.5) / f32::from(TWO_TONE_ROWS.1);
                    let texel = two_tone(step as f32 / 600.0, v);
                    if texel.height > 0.6 {
                        found.1 += 1;
                        found.0 += u32::from(texel.colour[1] > 0.47);
                    }
                }
            }
            f64::from(found.0) / f64::from(found.1)
        };
        let (between, elsewhere) = (pale(0..3), pale(3..30));
        assert!((0.1..0.35).contains(&between), "{between}");
        assert!((0.3..0.55).contains(&elsewhere), "{elsewhere}");
    }
}
