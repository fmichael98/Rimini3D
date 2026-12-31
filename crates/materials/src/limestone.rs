//! Warm limestone in large slabs, sawn, then worn by feet: what a sun and
//! its rings are drawn with in a square of grey stone.
//!
//! The picture has no joints across it: it is a face without an edge, large
//! enough to cut any slab out of ([`WORN`], [`ROUGH`]), and along its top
//! the edge a slab has, from the middle of its joint to its face
//! ([`EDGE`]). Whoever lays a floor cuts every slab from another place of
//! the face and gives it an edge all round, whatever its outline.
//!
//! Seen on a photograph of piazza Tre Martiri laid flat (2026): cream,
//! clouded, with small pits longer than they are wide and a few thin veins,
//! smoother where the Corso walks over it; joints no wider than a finger.

use crate::Texel;
use crate::noise::{clouds, smoothstep, value};
use crate::paint::{blend, mix, scaled, srgb};

/// The side of the picture, in metres.
pub const SIDE: f32 = 4.0;
/// How far down the picture the edge of a slab reaches, in metres: at the
/// top the middle of the joint, there the face.
pub const EDGE: f32 = 0.018;
/// From where to where down the picture the face is polished by feet, in
/// metres.
pub const WORN: (f32, f32) = (0.07, 1.96);
/// From where to where it is still as it was sawn, its pits open.
pub const ROUGH: (f32, f32) = (2.03, 3.95);

/// The paint of the limestone.
pub(crate) fn limestone(u: f32, v: f32) -> Texel {
    let down = v * SIDE * 1000.0;
    let grit = clouds(u * 400.0, v * 400.0, (400, 400), 3, 331);
    let cloud = clouds(u * 13.0, v * 13.0, (13, 13), 5, 332);
    let warmth = clouds(u * 5.0, v * 5.0, (5, 5), 3, 333);
    let worn = smoothstep(20.0, 60.0, down) * (1.0 - smoothstep(1965.0, 2025.0, down));
    // A vein is where a slow field crosses its middle; a hair is finer, and
    // only here and there.
    let across = (clouds(u * 9.0, v * 9.0, (9, 9), 5, 334) - 0.5).abs();
    let vein = 1.0 - smoothstep(0.0, 0.012, across);
    let across = (clouds(u * 17.0, v * 17.0, (17, 17), 4, 335) - 0.47).abs();
    let here = smoothstep(0.5, 0.62, clouds(u * 7.0, v * 7.0, (7, 7), 2, 336));
    let hair = (1.0 - smoothstep(0.0, 0.008, across)) * here;
    // Pits, more of them in some beds of the stone than in others.
    let bed = 0.05 * smoothstep(0.42, 0.62, clouds(u * 11.0, v * 11.0, (11, 11), 3, 339));
    let hollow = clouds(u * 190.0, v * 120.0, (190, 120), 3, 337);
    let pit = smoothstep(0.75 - bed, 0.8 - bed, hollow) * (1.0 - 0.6 * worn);
    // The edge of a slab: the joint, its arris, the dirt that stays there.
    let chip = value(u * 260.0, v * 260.0, (260, 260), 338) - 0.5;
    let inside = if down < EDGE * 3000.0 { down } else { 1000.0 } + 2.2 * chip;
    let joint = 1.0 - smoothstep(3.2, 6.0, inside);
    let arris = 1.0 - smoothstep(5.0, 11.0, inside);
    let dirt = 1.0 - smoothstep(7.0, 17.5, inside);
    let body = mix(
        srgb(234, 225, 209),
        srgb(218, 207, 188),
        (0.5 + 1.5 * (warmth - 0.5) + 0.9 * (cloud - 0.5)).clamp(0.0, 1.0),
    );
    let tone = (0.93 + 0.14 * grit)
        * (0.95 + 0.1 * cloud)
        * (1.0 - 0.09 * vein)
        * (1.0 - 0.12 * hair)
        * (1.0 - 0.22 * pit)
        * (1.0 - 0.1 * dirt);
    Texel {
        height: 0.8 + 0.05 * (grit - 0.5) * (1.0 - 0.6 * worn)
            - 0.45 * pit
            - 0.25 * arris * arris
            - 0.5 * joint,
        colour: mix(
            scaled(body, tone),
            scaled(srgb(112, 102, 90), 0.8 + 0.4 * grit),
            joint,
        ),
        roughness: blend(
            blend(0.62, 0.34, worn) + 0.16 * (grit - 0.5) + 0.12 * pit,
            0.95,
            joint,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(down: f32) -> Vec<Texel> {
        (0..400)
            .map(|step| limestone(step as f32 / 400.0, down / SIDE))
            .collect()
    }

    fn mean(row: &[Texel], of: impl Fn(&Texel) -> f32) -> f32 {
        row.iter().map(of).sum::<f32>() / row.len() as f32
    }

    #[test]
    fn a_slab_has_a_dark_joint_at_its_edge_and_a_pale_warm_face() {
        let (joint, edge, face) = (at(0.0), at(EDGE), at(1.0));
        assert!(mean(&joint, |t| t.colour[1]) < 0.5 * mean(&face, |t| t.colour[1]));
        assert!(mean(&joint, |t| t.height) < 0.4 && mean(&face, |t| t.height) > 0.7);
        // Where the edge ends it is already the face: no line shows there.
        let step = mean(&edge, |t| t.colour[1]) / mean(&at(EDGE + 0.02), |t| t.colour[1]);
        assert!((step - 1.0).abs() < 0.04, "{step}");
        assert!(mean(&face, |t| t.colour[0]) > 1.2 * mean(&face, |t| t.colour[2]));
    }

    #[test]
    fn where_people_walk_it_is_smooth_and_no_joint_is_on_the_faces() {
        let row = |(from, to): (f32, f32), part: f32| at(from + (to - from) * part);
        let shine = |zone| mean(&row(zone, 0.5), |t| t.roughness);
        assert!(shine(WORN) + 0.15 < shine(ROUGH));
        for zone in [WORN, ROUGH] {
            for part in [0.0, 0.3, 0.7, 1.0] {
                assert!(
                    mean(&row(zone, part), |t| t.height) > 0.7,
                    "{zone:?} {part}"
                );
            }
        }
    }
}
