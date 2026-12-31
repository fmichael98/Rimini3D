//! What the fronts of the last century are faced with, and the brickwork of
//! this one, read on photographs of Rimini (piazza Mazzini, via Garibaldi,
//! piazza sull'Acqua):
//!
//! * [`travertine`]: slabs sixty centimetres high, sawn against the bed, so
//!   that its veins run level and are full of small holes, longer than high;
//!   joints as thin as a line;
//! * [`roughcast`]: plaster thrown on thick and scratched while it was wet,
//!   worm on worm, as on the blocks of a ground floor;
//! * [`jointed_brick`]: new red bricks with a finger of pale mortar round
//!   each.
//!
//! The first two have no colour of their own: the wall brings it.

use crate::Texel;
use crate::noise::{clouds, smoothstep, value};
use crate::paint::{blend, bond, mix, scaled, srgb};

/// The side of the picture of the travertine, in metres: eight courses.
pub(crate) const TRAVERTINE: f32 = 4.8;
/// The side of that of the roughcast.
pub(crate) const ROUGHCAST: f32 = 2.4;
/// The side of that of the jointed bricks, and how many courses are on it: one
/// every six centimetres and a half.
pub(crate) const JOINTED: f32 = 3.12;
/// See [`JOINTED`].
pub const JOINTED_COURSES: u32 = 48;
/// Bricks of 25 centimetres, a centimetre between them.
const JOINTED_ALONG: i32 = 12;

/// Courses of sixty centimetres, slabs of a hundred and twenty.
const COURSES: i32 = 8;
/// See [`COURSES`].
const ALONG: i32 = 4;

/// Slabs of travertine.
pub(crate) fn travertine(u: f32, v: f32) -> Texel {
    let (along, up, own, tone) = bond(u, v, COURSES, ALONG, 411);
    // How far the nearest joint is, in metres.
    let joint = (along * TRAVERTINE / ALONG as f32).min(up * TRAVERTINE / COURSES as f32);
    let open = 1.0 - smoothstep(0.0012, 0.0032, joint);
    // Every slab is from another place of the bed: its veins start elsewhere
    // and are wider or closer.
    let (row, from) = ((v * COURSES as f32).floor() * 0.37, own * 6.0);
    let sag = clouds(u * 6.0 + from, v * 6.0, (6, 6), 3, 412) - 0.5;
    let bed = v * 90.0 + row + sag * (2.0 + 2.5 * tone);
    let vein = clouds(u * 5.0 + from.floor(), bed, (5, 90), 4, 413);
    let thin = clouds(u * 9.0 + from.floor(), bed * 3.0, (9, 270), 3, 414);
    let dark = smoothstep(0.46, 0.78, 0.62 * vein + 0.38 * thin);
    // The holes lie along the veins, in families.
    let family = smoothstep(0.45, 0.7, clouds(u * 12.0, v * 24.0, (12, 24), 3, 415));
    let hole = value(u * 130.0, v * 420.0, (130, 420), 416);
    let pit = smoothstep(0.86 - 0.12 * family, 0.94 - 0.1 * family, hole) * (0.35 + 0.65 * dark);
    let grit = clouds(u * 300.0, v * 300.0, (300, 300), 2, 417);
    let body = mix(srgb(236, 229, 214), srgb(196, 182, 160), dark);
    let tone = (0.94 + 0.1 * tone) * (0.97 + 0.06 * grit) * (1.0 - 0.3 * pit);
    Texel {
        height: 0.8 - 0.08 * dark - 0.5 * pit - 0.55 * open,
        colour: mix(scaled(body, tone), srgb(126, 116, 102), open * 0.8),
        roughness: blend(0.52, 0.85, (pit + open).min(1.0)),
    }
}

/// Plaster scratched while it was wet.
pub(crate) fn roughcast(u: f32, v: f32) -> Texel {
    // Worms: where a slow field, bent by another, crosses its middle.
    let bent = |seed| clouds(u * 22.0, v * 22.0, (22, 22), 3, seed) - 0.5;
    let (x, y) = (u + 0.02 * bent(421), v + 0.02 * bent(422));
    let field = clouds(x * 74.0, y * 86.0, (74, 86), 2, 423);
    let ridge = 1.0 - smoothstep(0.0, 0.13, (field - 0.5).abs());
    let lump = clouds(u * 150.0, v * 150.0, (150, 150), 3, 424);
    let thick = clouds(u * 9.0, v * 9.0, (9, 9), 3, 425);
    let height = (0.18 + 0.62 * ridge * (0.55 + 0.7 * lump) + 0.22 * thick).clamp(0.0, 1.0);
    // Dust stays in the hollows, the tips are bleached.
    let deep = 1.0 - smoothstep(0.16, 0.52, height);
    let tip = smoothstep(0.6, 0.9, height);
    let body = mix(srgb(214, 206, 188), srgb(238, 233, 220), tip);
    Texel {
        height,
        colour: scaled(
            mix(body, srgb(150, 138, 116), 0.62 * deep),
            0.93 + 0.14 * lump,
        ),
        roughness: 0.96,
    }
}

/// Bricks of this century in pale mortar.
pub(crate) fn jointed_brick(u: f32, v: f32) -> Texel {
    let (along, up, own, tone) = bond(u, v, JOINTED_COURSES as i32, JOINTED_ALONG, 431);
    // How far the middle of the nearest joint is, in metres: the edges of a
    // brick are not drawn with a ruler.
    let ragged = 0.0016 * (clouds(u * 160.0, v * 160.0, (160, 160), 2, 432) - 0.5);
    let joint = (along * JOINTED / JOINTED_ALONG as f32).min(up * JOINTED / JOINTED_COURSES as f32)
        + ragged;
    let brick = smoothstep(0.0042, 0.0066, joint);
    let grit = clouds(u * 190.0, v * 190.0, (190, 190), 3, 433);
    let slow = clouds(u * 5.0, v * 5.0, (5, 5), 3, 434);
    let body = if own < 0.05 {
        srgb(152, 88, 64) // overfired
    } else if own < 0.17 {
        srgb(206, 148, 110) // pale
    } else {
        mix(srgb(180, 103, 67), srgb(202, 124, 82), tone)
    };
    // Mortar is dirty here and washed clean there.
    let mortar = scaled(
        mix(srgb(168, 146, 126), srgb(212, 196, 176), slow),
        0.86 + 0.28 * value(u * 700.0, v * 700.0, (700, 700), 435),
    );
    Texel {
        height: blend(
            0.2 + 0.12 * grit,
            0.66 + 0.24 * (grit - 0.5) + 0.12 * (own - 0.5),
            brick,
        ),
        colour: mix(
            mortar,
            scaled(body, (0.86 + 0.28 * grit) * (0.93 + 0.14 * slow)),
            brick,
        ),
        roughness: blend(0.95, 0.84, brick),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PALE, Surface, paint};

    #[test]
    fn both_leave_the_colour_to_the_wall() {
        for surface in [Surface::Travertine, Surface::Roughcast] {
            let texture = paint(surface, 256);
            let points = texture.albedo.len() as f32 / 4.0;
            for channel in 0..3 {
                let light = |byte: &u8| (f32::from(*byte) / 255.0).powf(2.2);
                let mean: f32 = (texture.albedo.iter().skip(channel).step_by(4))
                    .map(light)
                    .sum::<f32>()
                    / points;
                assert!((mean - PALE).abs() < 0.08, "{surface:?} {channel}: {mean}");
            }
        }
    }

    #[test]
    fn the_veins_of_travertine_run_level() {
        // Along a slab the stone changes less than across its bed.
        let light = |u: f32, v: f32| travertine(u, v).colour[1];
        let step = 0.02;
        let (mut along, mut across) = (0.0, 0.0);
        for index in 0..400 {
            let (u, v) = (
                0.04 + 0.17 * (index % 20) as f32 / 20.0,
                0.02 + 0.08 * (index / 20) as f32 / 20.0,
            );
            along += (light(u, v) - light(u + step, v)).abs();
            across += (light(u, v) - light(u, v + step)).abs();
        }
        assert!(across > along * 1.15, "{across} {along}");
    }

    #[test]
    fn roughcast_is_all_ridges_and_hollows() {
        let mut heights: Vec<f32> = (0..2000)
            .map(|index| roughcast((index % 50) as f32 / 50.0, (index / 50) as f32 / 40.0).height)
            .collect();
        heights.sort_by(f32::total_cmp);
        assert!(heights[1800] - heights[200] > 0.3);
    }

    #[test]
    fn the_joints_of_new_brickwork_are_paler_than_its_bricks() {
        let light = |u: f32, v: f32| jointed_brick(u, v).colour.iter().sum::<f32>();
        let course = 1.0 / JOINTED_COURSES as f32;
        let mean = |up: f32| {
            let along = (0..400).map(|step| light(step as f32 / 400.0, (up + 11.0) * course));
            along.sum::<f32>() / 400.0
        };
        assert!(mean(0.0) > mean(0.5) * 1.5, "{} {}", mean(0.0), mean(0.5));
    }
}
