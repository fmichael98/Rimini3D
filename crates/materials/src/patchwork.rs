//! Brickwork built out of whatever there was: the walls beside a Roman gate
//! and what was raised on top of it, patched for a thousand years with red,
//! burnt, orange, straw and nearly white bricks in a pale mortar. Read on
//! photographs of the Arch of Augustus at Rimini.
//!
//! It is laid like the walls of the castle ([`crate::ramparts`]: the same
//! courses, counted on both), and like them it has no colour of its own: the
//! mean is brought to [`crate::MIXED`], the wall brings what somebody read.

use crate::Texel;
use crate::noise::{clouds, hash, smoothstep, value};
use crate::paint::{blend, mix, scaled, srgb};
use crate::ramparts::{Brick, brick_at};

/// The body of a brick. `poor` says how much of the straw and of the white
/// ones there are around it: they came by the cartload, and lie together.
fn baked(brick: &Brick, poor: f32) -> [f32; 3] {
    let (kind, shade) = brick.own;
    // Where the pale ones are many every other kind has less room.
    let pale = 0.16 + 0.34 * poor;
    if kind < pale {
        mix(srgb(196, 176, 142), srgb(226, 214, 190), shade) // straw to white
    } else if kind < pale + 0.13 {
        mix(srgb(104, 70, 64), srgb(134, 96, 84), shade) // burnt
    } else if kind < pale + 0.24 {
        mix(srgb(186, 116, 84), srgb(204, 142, 108), shade) // orange
    } else if kind < pale + 0.38 {
        mix(srgb(184, 146, 128), srgb(206, 172, 154), shade) // faded
    } else {
        mix(srgb(141, 86, 72), srgb(177, 117, 97), shade) // red
    }
}

/// The wall.
pub(crate) fn patched_brick(u: f32, v: f32) -> Texel {
    let brick = brick_at(u, v, 341, 1.0);
    let grit = clouds(u * 170.0, v * 170.0, (170, 170), 3, 342);
    let chipped = 0.004 + 0.008 * clouds(u * 60.0, v * 90.0, (60, 90), 3, 343);
    let inside = smoothstep(0.0, 0.005, brick.joint.0.min(brick.joint.1) - chipped);
    let (across, down) = brick.place;
    let poor = smoothstep(0.38, 0.6, clouds(across * 5.0, down * 9.0, (5, 9), 3, 344));
    // Mortar smeared over the faces, more in some places.
    let smeared = smoothstep(0.45, 0.7, clouds(u * 9.0, v * 26.0, (9, 26), 4, 345))
        * (0.15 + 0.35 * clouds(u * 80.0, v * 110.0, (80, 110), 3, 346));
    let lime = srgb(206, 194, 176);
    let body = scaled(mix(baked(&brick, poor), lime, smeared), 0.76 + 0.48 * grit);
    // The joints are full of it, but for where the rain dug them.
    let hollow = clouds(u * 14.0, v * 30.0, (14, 30), 3, 347);
    let dug = smoothstep(0.52, 0.72, hollow);
    let sand = value(u * 500.0, v * 500.0, (500, 500), 348);
    let mortar = scaled(lime, 0.78 + 0.36 * sand);
    let joint = mix(mortar, srgb(92, 74, 64), 0.8 * dug);
    // A brick in twenty lost its face, and stands back.
    let own = hash(
        (brick.own.0 * 65_536.0) as i32,
        (brick.own.1 * 65_536.0) as i32,
        349,
    );
    let spalled = smoothstep(0.93, 0.97, own) * inside;
    let face = 0.64 + 0.05 * (grit - 0.5) + 0.2 * (brick.own.0 - 0.5) - 0.36 * spalled;
    Texel {
        height: blend(0.44 - 0.34 * dug + 0.03 * grit, face, inside),
        colour: scaled(mix(joint, body, inside), 1.0 - 0.42 * spalled),
        roughness: 0.94,
    }
}

#[cfg(test)]
mod tests {
    use crate::{MIXED, Surface, paint};

    #[test]
    fn red_and_white_bricks_lie_side_by_side_and_the_wall_brings_the_colour() {
        let texture = paint(Surface::PatchedBrick, 256);
        let light = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
        let points: Vec<[f32; 3]> = texture
            .albedo
            .as_chunks::<4>()
            .0
            .iter()
            .map(|point| [light(point[0]), light(point[1]), light(point[2])])
            .collect();
        for channel in 0..3 {
            let sum: f32 = points.iter().map(|point| point[channel]).sum();
            let mean = sum / points.len() as f32;
            assert!((mean - MIXED).abs() < 0.06, "{channel}: {mean}");
        }
        // How much redder than the average a point is: a fifth of the wall is
        // much redder, a fifth much paler, as on the photographs.
        let mut reds: Vec<f32> = points.iter().map(|point| point[0] / point[2]).collect();
        reds.sort_unstable_by(f32::total_cmp);
        let part = |share: f32| reds[(share * reds.len() as f32) as usize];
        assert!(part(0.15) < 0.85, "{}", part(0.15));
        assert!(part(0.85) > 1.35, "{}", part(0.85));
    }
}
