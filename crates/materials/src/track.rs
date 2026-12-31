//! The bed of a railway track, seen from above: concrete sleepers in
//! crushed stone.
//!
//! The picture runs along the track and is three metres wide, as the bed
//! is; the middle of the track is its top edge (and its bottom one), where
//! whoever lays it along a line has that line. So one repetition across is
//! one track, and no sleeper is built one by one.

use crate::Texel;
use crate::noise::{cells, clouds, hash, smoothstep, value};
use crate::paint::{blend, mix, scaled, srgb};

/// The side of the picture, in metres.
pub(crate) const SIDE: f32 = 3.0;
/// The sleepers of a picture: one every sixty centimetres.
const SLEEPERS: i32 = 5;
/// Half the width of a sleeper and half its length, in metres.
const SLEEPER: (f32, f32) = (0.13, 1.2);
/// How far from the middle of the track each rail stands, in metres.
const RAIL: f32 = 0.752;
/// The stones to a side of the picture: of four to six centimetres.
const STONES: i32 = 62;

/// The crushed limestone, the pale and the dark of it.
fn stones(u: f32, v: f32, seed: u32) -> (f32, [f32; 3]) {
    let around = STONES as f32;
    let (near, far, id) = cells(u * around, v * around, (STONES, STONES), seed);
    let stone = smoothstep(0.02, 0.3, far - near);
    let body = mix(srgb(150, 140, 126), srgb(216, 206, 188), id);
    (
        stone * (1.0 - 0.6 * near),
        scaled(body, 0.42 + 0.58 * stone),
    )
}

/// The bed of a track: see the module.
pub(crate) fn track(u: f32, v: f32) -> Texel {
    // Metres from the middle of the track, and along it from that of the nearest sleeper.
    let out = v.min(1.0 - v) * SIDE;
    let along = u * SLEEPERS as f32;
    let number = (along.floor() as i32).rem_euclid(SLEEPERS);
    let from = (along - along.floor() - 0.5).abs() * SIDE / SLEEPERS as f32;
    let (rise, ballast) = stones(u, v, 301);
    let soil = clouds(u * 3.0, v * 6.0, (3, 6), 3, 302);
    // Rust and oil lie along the rails, thicker under them.
    let rust = 1.0 - smoothstep(0.05, 0.42, (out - RAIL).abs());
    let brown = mix([1.0; 3], [0.62, 0.52, 0.44], 0.35 * soil + 0.6 * rust);
    let ballast = [0, 1, 2].map(|channel| ballast[channel] * brown[channel]);
    // A sleeper, its edges chipped here and there under a few stones.
    let chip = 0.02 * (value(u * 90.0, v * 90.0, (90, 90), 303) - 0.5);
    let edge = (SLEEPER.0 - from).min(SLEEPER.1 - out) + chip;
    let inside = smoothstep(0.0, 0.012, edge);
    let grain = value(u * 330.0, v * 330.0, (330, 330), 304);
    let tone = (0.86 + 0.2 * hash(number, 0, 305)) * (0.92 + 0.16 * grain);
    let concrete = scaled(
        mix(srgb(178, 172, 161), srgb(120, 100, 84), 0.75 * rust),
        tone,
    );
    // The plate and the clips that hold the rail.
    let plate = (out - RAIL).abs() < 0.17 && from < 0.09;
    let concrete = if plate {
        scaled(srgb(98, 74, 58), tone)
    } else {
        concrete
    };
    Texel {
        height: blend(
            0.12 + 0.55 * rise,
            0.72 + if plate { 0.12 } else { 0.0 } + 0.05 * (grain - 0.5),
            inside,
        ),
        colour: mix(ballast, concrete, inside),
        roughness: blend(0.95, 0.88, inside),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(texel: &Texel) -> f32 {
        texel.colour.iter().sum::<f32>() / 3.0
    }

    #[test]
    fn a_sleeper_lies_across_the_middle_of_the_track_every_sixty_centimetres() {
        // Along a line half a metre from the middle, sleepers are smooth
        // and level: count the stretches as high as they are.
        let high = |u: f32, v: f32| track(u, v).height > 0.68;
        let row: Vec<bool> = (0..3000_u16)
            .map(|step| high(f32::from(step) / 3000.0, 0.45 / SIDE))
            .collect();
        let long = row
            .chunk_by(|a, b| a == b)
            .filter(|run| run[0] && run.len() > 180);
        assert_eq!(long.count(), SLEEPERS as usize);
        // From one side of the track to the other, and not beyond.
        let middle = 0.5 / SLEEPERS as f32;
        assert!(high(middle, 0.0) && high(middle, 1.1 / SIDE) && high(middle, 1.0 - 1.1 / SIDE));
        assert!(!high(middle, 1.35 / SIDE));
    }

    #[test]
    fn the_stones_are_darker_along_the_rails_than_beside_the_track() {
        let mean = |out: f32| {
            (0..400_u16)
                .map(|step| light(&track(f32::from(step) / 400.0, out / SIDE)))
                .sum::<f32>()
                / 400.0
        };
        assert!(mean(RAIL) < 0.75 * mean(1.45));
    }
}
