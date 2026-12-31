//! The paving of the lanes of the Borgo San Giuliano: small oblong blocks of
//! dark porphyry laid in courses at 45 degrees from both sides of the street,
//! fitted into each other down its middle, and beside the walls in rows
//! across it.
//!
//! Measured on two photographs of the author laid flat on the ground (the
//! camera found from the corners of the cadastre): courses 12 cm wide, blocks
//! from 12 to 35 cm long, the points towards the west; joints a finger wide,
//! some full of pale mortar, some of dark earth, here and there with grass.
//! No two blocks are the same: the first of a course is any length, corners
//! are worn round, each lies a little askew and has its own grey or brown.
//!
//! One picture holds both: its axis is its top edge, the chevron reaches
//! [`HALF`] to both sides, and the strip around the middle of the picture
//! ([`ACROSS`]) is the rows across the street, the same every
//! [`ACROSS_PERIOD`]: whoever lays a pavement beside the walls lays it from
//! there.

use std::f32::consts::SQRT_2;

use crate::Texel;
use crate::noise::{clouds, hash, smoothstep, value};
use crate::paint::{blend, mix, scaled, srgb};

/// The side of the picture, in millimetres.
pub(crate) const TILE: f32 = 4920.0;
/// How many courses there are along it on each side of the axis: 12 cm wide.
const COURSES: i32 = 29;
/// How far from its axis the chevron goes, in metres.
pub const HALF: f32 = 2.18;
/// Where the rows across the street start, in metres from the axis.
pub const ACROSS: f32 = 2.21;
/// After how many metres those rows repeat.
pub const ACROSS_PERIOD: f32 = 0.5;
/// How many of those rows there are along the picture: 12 cm wide.
const ROWS: i32 = 41;

/// A block and a place on it.
struct Block {
    /// Its two numbers.
    id: (f32, f32),
    /// Millimetres to its nearest edge, and to its nearest corner.
    inside: f32,
    corner: f32,
}

/// The block of a course at `along` millimetres from its head: its place in
/// the course, and how far from its two ends the point is.
fn in_a_course(along: f32, own: (i32, i32)) -> (i32, f32, f32) {
    let (mut start, mut stone) = (0.0, 0);
    loop {
        let roll = hash(own.0 * 3 + own.1, stone, 312);
        // Most are a hand and a half long, one in six a long one, some short.
        let long = if roll > 0.84 {
            270.0 + 80.0 * hash(own.0, stone, 313)
        } else {
            125.0 + 130.0 * roll
        };
        let long = if stone == 0 {
            long * (0.45 + 0.55 * hash(own.0, own.1, 311))
        } else {
            long
        };
        if along < start + long || stone > 60 {
            return (stone, along - start, start + long - along);
        }
        start += long;
        stone += 1;
    }
}

/// The block of the chevron at a point: `along` the street and `away` from
/// its axis, in millimetres.
fn chevron(along: f32, away: f32) -> Block {
    let wide = TILE / (COURSES as f32 * SQRT_2);
    let (one, other) = ((along + away) / SQRT_2, (along - away) / SQRT_2);
    let (mine, theirs) = ((one / wide).floor(), (other / wide).floor());
    let (side, course, part, from_head) = if mine >= theirs {
        (0, mine, one - mine * wide, (mine + 1.0) * wide - other)
    } else {
        (1, theirs, other - theirs * wide, theirs * wide - one)
    };
    let own = (course as i32).rem_euclid(COURSES);
    let (stone, before, after) = in_a_course(from_head, (own, side));
    let ends = before.min(after);
    let flanks = part.min(wide - part);
    let number = |seed| hash(stone * 5 + side, own, seed);
    Block {
        id: (number(321), number(322)),
        inside: ends.min(flanks),
        corner: ends.hypot(flanks),
    }
}

/// The block of the rows across the street: `along` it, and `across` from
/// where they start, in millimetres.
fn row(along: f32, across: f32) -> Block {
    let wide = TILE / ROWS as f32;
    let row = (along / wide).floor();
    let part = along - row * wide;
    let own = (row as i32).rem_euclid(ROWS);
    // Two or three blocks to a period, cut anywhere, going round it.
    let period = ACROSS_PERIOD * 1000.0;
    let blocks = if hash(own, 1, 331) > 0.35 { 3 } else { 2 };
    let each = period / blocks as f32;
    let shift = period * hash(own, 2, 331);
    let at = (across + shift).rem_euclid(period);
    let joint = |index: i32| {
        let which = index.rem_euclid(blocks);
        index as f32 * each + (hash(own, which, 332) - 0.5) * each * 0.4
    };
    let mut stone = (at / each).floor() as i32;
    if at < joint(stone) {
        stone -= 1;
    } else if at >= joint(stone + 1) {
        stone += 1;
    }
    let ends = (at - joint(stone)).min(joint(stone + 1) - at);
    let flanks = part.min(wide - part);
    let number = |seed| hash(stone.rem_euclid(blocks) + 7, own, seed);
    Block {
        id: (number(333), number(334)),
        inside: ends.min(flanks),
        corner: ends.hypot(flanks),
    }
}

/// Small blocks of porphyry in a chevron, and across the street beside it.
pub(crate) fn blocks(u: f32, v: f32) -> Texel {
    // The mason had no ruler: the courses waver by a few millimetres.
    let waver = |seed| (clouds(u * 12.0, v * 12.0, (12, 12), 3, seed) - 0.5) * 16.0;
    let along = u * TILE;
    let away = (if v < 0.5 { v } else { v - 1.0 }) * TILE;
    let from_start = v * TILE - ACROSS * 1000.0;
    let block = if away.abs() > HALF * 1000.0 {
        row(along + waver(341), from_start + waver(342))
    } else {
        chevron(along + waver(341), away + waver(342))
    };
    let (id, other) = block.id;
    // Edges worn round, corners more: a joint is from half a finger wide.
    let gap = 4.6 + 4.4 * clouds(u * 9.0, v * 9.0, (9, 9), 2, 343);
    let edge = block.inside.min((block.corner - 5.0) * 0.9);
    let face = smoothstep(gap, gap + 5.0, edge);
    let grit = value(u * 640.0, v * 640.0, (640, 640), 344);
    let cloud = clouds(u * 24.0, v * 24.0, (24, 24), 4, 345);
    // Grey-brown for the most, some paler, some with a breath of violet, one
    // in thirty rusty.
    let body = if other < 0.03 {
        srgb(159, 128, 104)
    } else if other < 0.4 {
        srgb(154, 137, 117)
    } else if other < 0.72 {
        srgb(148, 134, 117)
    } else if other < 0.84 {
        srgb(144, 128, 117)
    } else {
        srgb(162, 146, 128)
    };
    let tone = (0.94 + 0.24 * id) * (0.86 + 0.28 * cloud) * (0.9 + 0.2 * grit);
    // What fills the joints changes from place to place.
    let place = clouds(u * 7.0, v * 7.0, (7, 7), 3, 346);
    let mortar = smoothstep(0.41, 0.56, place);
    let sand = 0.8 + 0.4 * grit;
    let filled = mix(
        scaled(srgb(84, 78, 69), sand),
        scaled(srgb(166, 159, 146), sand),
        mortar,
    );
    let green = smoothstep(0.66, 0.78, clouds(u * 31.0, v * 31.0, (31, 31), 3, 347));
    let joint = mix(filled, srgb(84, 94, 52), green * (1.0 - mortar) * 0.8);
    Texel {
        height: blend(
            0.18 + 0.2 * mortar,
            0.72 + 0.14 * (id - 0.5) + 0.07 * (grit - 0.5),
            face,
        ),
        colour: mix(joint, scaled(body, tone), face),
        roughness: blend(0.96, 0.66 + 0.2 * cloud, face),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where the points of the picture along a line of the street change
    /// block: how long the stretches between are, in millimetres.
    fn stretches(at: impl Fn(f32) -> Block, long: f32) -> Vec<f32> {
        let (mut last, mut begun, mut found) = (at(0.0).id, 0.0, Vec::new());
        for step in 1..(long as usize) {
            let id = at(step as f32).id;
            if id != last {
                found.push(step as f32 - begun);
                (last, begun) = (id, step as f32);
            }
        }
        found
    }

    #[test]
    fn courses_are_twelve_centimetres_wide_and_come_at_45_degrees_from_both_sides() {
        for side in [-1.0, 1.0] {
            // Square across the courses of one side, clear of the axis.
            let across = |step: f32| {
                let on = step / SQRT_2;
                chevron(1500.0 + on, side * (900.0 + on))
            };
            let wide = stretches(across, 1500.0);
            let middle = wide[1..].iter().sum::<f32>() / (wide.len() - 1) as f32;
            assert!((middle - 120.0).abs() < 2.0, "{side}: {middle}");
        }
    }

    #[test]
    fn blocks_are_longer_than_wide_and_of_every_length() {
        let mut long = Vec::new();
        for course in 0..COURSES {
            let wide = TILE / (COURSES as f32 * SQRT_2);
            let middle = (course as f32 + 0.5) * wide;
            let on = |step: f32| {
                let (one, other) = (middle, middle - 300.0 - step);
                chevron((one + other) / SQRT_2, (one - other) / SQRT_2)
            };
            let found = stretches(on, 2000.0);
            long.extend(found[1..].iter().copied());
        }
        let count = long.len() as f32;
        let mean = long.iter().sum::<f32>() / count;
        assert!((150.0..260.0).contains(&mean), "{mean}");
        assert!(long.iter().all(|l| (110.0..360.0).contains(l)), "{long:?}");
        assert!(long.iter().filter(|l| **l > 260.0).count() as f32 > count * 0.05);
    }

    #[test]
    fn rows_across_the_street_repeat_after_their_period_and_fill_the_picture() {
        let period = ACROSS_PERIOD * 1000.0;
        for step in 0..40 {
            let (along, across) = (step as f32 * 113.0, step as f32 * 37.0);
            let (one, next) = (row(along, across), row(along, across + period));
            assert_eq!(one.id, next.id);
            assert!((one.inside - next.inside).abs() < 0.1);
        }
        let deep = stretches(|step| row(step, 250.0), TILE);
        assert!(
            (ROWS as usize - 6..=ROWS as usize).contains(&deep.len()),
            "{}",
            deep.len()
        );
        // The picture ends where it begins.
        let (first, last) = (blocks(0.0, 0.1), blocks(1.0, 0.1));
        assert!((first.colour[0] - last.colour[0]).abs() < 0.02);
        // The rows start inside their strip and one period of them is in it.
        const { assert!(ACROSS > HALF && (ACROSS + ACROSS_PERIOD) * 1000.0 < TILE - HALF * 1000.0) };
    }
}
