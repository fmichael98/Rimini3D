//! The brickwork of a castle that has been out in the weather for six
//! hundred years, read on photographs of Castel Sismondo at Rimini.
//!
//! Two sheets, each of 3.12 m, so that a tower ten metres wide does not show
//! the same brick six times over:
//!
//! * [`old_brick`], the upright walls: thin courses, every brick of its own
//!   red, half of them under a white film of lime that lies in patches a
//!   metre wide, joints full of mortar here and empty and dark there;
//! * [`worn_brick`], the scarps: the faces of the bricks are gone, what is
//!   left is round, one in seven has fallen out, and between them it is dark.
//!
//! Neither has a colour of its own: their mean is brought to [`crate::MIXED`]
//! and the wall brings what somebody read on it.

use crate::Texel;
use crate::noise::{clouds, hash, smoothstep, value};
use crate::paint::{blend, laid, mix, scaled, srgb};

/// The side of both sheets, in metres.
pub(crate) const SIDE: f32 = 3.12;
/// Courses of 7.1 cm, as counted on the photographs; bricks of 28 cm.
const COURSES: i32 = 44;
const ALONG: i32 = 11;

/// A brick in its course, and where one is on it.
pub(crate) struct Brick {
    /// Metres from the nearest upright joint and from the nearest level one.
    pub(crate) joint: (f32, f32),
    /// Which one it is: two numbers of its own, from 0 to 1.
    pub(crate) own: (f32, f32),
    /// Where on the sheet it lies, about: the same all over it.
    pub(crate) place: (f32, f32),
}

/// The brick at a point. Courses were laid by eye, but on these sheets they
/// rise and fall by a hair only: whoever draws the wall lets every course
/// slide on its own, so that no brick comes back (ADR 0023), and that cut is
/// to fall into a joint. In every third course the bricks lie with their
/// heads out.
pub(crate) fn brick_at(u: f32, v: f32, seed: u32, uneven: f32) -> Brick {
    let sag = clouds(u * 5.0, v * 3.0, (5, 3), 3, seed ^ 0x51) - 0.5;
    let v = v + sag * 0.0012 * uneven;
    let course = (v * COURSES as f32).floor() as i32;
    let heads = hash(3, course.rem_euclid(COURSES), seed) < 0.34;
    let count = if heads { ALONG * 2 } else { ALONG };
    let (across, down) = laid(u, v, COURSES, count, seed);
    let (left, up) = (across - across.floor(), down - down.floor());
    let long = SIDE / count as f32;
    let block = (across.floor() as i32).rem_euclid(count);
    let row = (down.floor() as i32).rem_euclid(COURSES);
    Brick {
        joint: (
            left.min(1.0 - left) * long,
            up.min(1.0 - up) * SIDE / COURSES as f32,
        ),
        own: (
            hash(block, row, seed ^ 0xB10C),
            hash(block, row, seed ^ 0x5EED),
        ),
        place: (block as f32 / count as f32, row as f32 / COURSES as f32),
    }
}

/// The body of a brick: from burnt to straw, most of them a dusty red.
fn baked(own: (f32, f32)) -> [f32; 3] {
    let (kind, shade) = own;
    if kind < 0.07 {
        srgb(124, 96, 84) // burnt
    } else if kind < 0.21 {
        mix(srgb(174, 132, 106), srgb(190, 152, 124), shade) // straw
    } else {
        mix(srgb(156, 106, 86), srgb(184, 134, 110), shade)
    }
}

/// The upright walls.
pub(crate) fn old_brick(u: f32, v: f32) -> Texel {
    let brick = brick_at(u, v, 301, 1.0);
    let grit = clouds(u * 170.0, v * 170.0, (170, 170), 3, 302);
    // Its edges are chipped: the joint is as wide as the years made it.
    let chipped = 0.003 + 0.007 * clouds(u * 60.0, v * 90.0, (60, 90), 3, 303);
    let inside = smoothstep(0.0, 0.005, brick.joint.0.min(brick.joint.1) - chipped);
    // Lime: in patches half a metre wide, frayed along the courses.
    let wide = clouds(u * 7.0, v * 11.0, (7, 11), 4, 304);
    let along = clouds(u * 13.0, v * 44.0, (13, 44), 3, 305);
    let lime = smoothstep(0.4, 0.62, 0.5 * wide + 0.5 * along);
    let white = srgb(208, 184, 160);
    // Some bricks took it, some shed it, none all over.
    let took = smoothstep(0.3, 0.85, 0.05 + 0.74 * brick.own.1 + 0.32 * lime)
        * (0.2 + 0.22 * clouds(u * 90.0, v * 120.0, (90, 120), 3, 309));
    let body = scaled(mix(baked(brick.own), white, took), 0.72 + 0.56 * grit);
    // Joints: mortar where the lime is, empty where the rain dug.
    let hollow = clouds(u * 14.0, v * 30.0, (14, 30), 3, 306);
    let dug = smoothstep(0.38, 0.62, hollow) * (1.0 - 0.6 * lime);
    let sand = value(u * 500.0, v * 500.0, (500, 500), 307);
    let mortar = scaled(srgb(188, 174, 156), 0.8 + 0.4 * sand);
    let joint = mix(mortar, srgb(84, 66, 57), 0.8 * dug);
    // Here and there a face has come off.
    let spalled = smoothstep(0.84, 0.96, third(&brick, 308)) * inside;
    let face = 0.66 + 0.05 * (grit - 0.5) + 0.14 * (brick.own.0 - 0.5) - 0.34 * spalled;
    Texel {
        height: blend(0.42 - 0.34 * dug + 0.03 * grit, face, inside),
        colour: scaled(mix(joint, body, inside), 1.0 - 0.3 * spalled),
        roughness: 0.93,
    }
}

/// A third number of a brick.
fn third(brick: &Brick, seed: u32) -> f32 {
    hash(
        (brick.own.0 * 65_536.0) as i32,
        (brick.own.1 * 65_536.0) as i32,
        seed,
    )
}

/// The scarps.
pub(crate) fn worn_brick(u: f32, v: f32) -> Texel {
    // What is left of an edge wanders by a finger.
    let bent = |seed| clouds(u * 44.0, v * 44.0, (44, 44), 3, seed) - 0.5;
    let (bu, bv) = (u + 0.013 * bent(321), v + 0.004 * bent(322));
    let brick = brick_at(bu, bv, 323, 1.6);
    let grit = clouds(u * 120.0, v * 120.0, (120, 120), 4, 324);
    let (kind, shade) = brick.own;
    // Fallen out: a hole as deep as the brick; they fall near each other.
    let loose = clouds(u * 6.0, v * 9.0, (6, 9), 3, 326);
    let share = 0.03 + 0.2 * smoothstep(0.4, 0.7, loose);
    let gone = smoothstep(-0.02, 0.02, share - third(&brick, 325));
    // Round: high in the middle of the brick, low before its edge; some
    // stand a hand out of the wall, some are eaten back into it.
    let level = smoothstep(0.0, 0.019, brick.joint.1);
    let upright = smoothstep(0.0, 0.022, brick.joint.0);
    let crumbled = 0.6 + 0.8 * clouds(u * 30.0, v * 60.0, (30, 60), 3, 329);
    let stands = (0.34 + 0.62 * shade) * crumbled;
    let rough = 0.05 * (grit - 0.5);
    let height = (level * upright * stands * (1.0 - 0.9 * gone) + rough + 0.05).clamp(0.0, 1.0);
    // Lime and dust lie on some of them, lichen on what stands out.
    let lime = smoothstep(0.42, 0.66, clouds(u * 9.0, v * 14.0, (9, 14), 4, 327));
    let body = mix(
        baked((kind, shade)),
        srgb(200, 178, 154),
        0.42 * lime * shade,
    );
    let body = scaled(body, 0.66 + 0.68 * grit);
    let deep = smoothstep(0.02, 0.36, height);
    let growth = smoothstep(0.58, 0.76, clouds(u * 17.0, v * 17.0, (17, 17), 4, 328)) * deep;
    let colour = mix(
        mix(srgb(66, 49, 41), body, deep),
        srgb(128, 126, 82),
        0.42 * growth,
    );
    Texel {
        height,
        colour,
        roughness: 0.96,
    }
}

#[cfg(test)]
mod tests {
    use crate::{MIXED, Surface, paint};

    #[test]
    fn both_sheets_leave_the_colour_to_the_wall_and_differ_brick_from_brick() {
        for surface in [Surface::OldBrick, Surface::WornBrick] {
            let texture = paint(surface, 256);
            let light = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
            let points = texture.albedo.len() as f32 / 4.0;
            for channel in 0..3 {
                let mean: f32 = texture
                    .albedo
                    .iter()
                    .skip(channel)
                    .step_by(4)
                    .map(|b| light(*b))
                    .sum::<f32>()
                    / points;
                assert!((mean - MIXED).abs() < 0.05, "{surface:?} {channel}: {mean}");
            }
            // No two bricks are the same red: between the darkest and the
            // palest there is as much as on the photographs, and no more, or
            // from the square the wall looks like a chessboard.
            let mut greens: Vec<u8> = texture.albedo.iter().skip(1).step_by(4).copied().collect();
            greens.sort_unstable();
            let part = |share: f32| greens[(share * greens.len() as f32) as usize];
            let (dark, pale) = (part(0.05), part(0.95));
            assert!(dark < 160 && pale > 215, "{surface:?}: {dark} {pale}");
            assert!(pale - dark > 80, "{surface:?}: {dark} {pale}");
        }
    }
}
