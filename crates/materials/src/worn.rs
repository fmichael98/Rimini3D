//! What the weather leaves of a brick, of the lime between two of them, of a
//! dressed stone: one skin without joints, which each piece of an old wall
//! takes a place of its own of. Hollows where a crust came off, pits where
//! the grains fell out, a crack now and then, a bloom of lichen; the geometry
//! brings the colour.

use crate::Texel;
use crate::noise::{cells, clouds, smoothstep, value};

/// The side of the picture, in metres: small, because one looks at a brick
/// from a step away.
pub(crate) const SIDE: f32 = 1.2;
/// How deep it is, in millimetres.
pub(crate) const DEEP: f32 = 9.0;

pub(crate) fn worn(u: f32, v: f32) -> Texel {
    let bent = clouds(u * 6.0, v * 6.0, (6, 6), 3, 611) - 0.5;
    let cloudy = clouds(u * 9.0, v * 14.0, (9, 14), 5, 612);
    // Hollows a few centimetres wide, longer than high, with a side sharper
    // than the other.
    let hollows = clouds(
        u * 26.0 + bent * 3.0,
        v * 36.0 + bent * 3.0,
        (26, 36),
        5,
        613,
    );
    let hollow = smoothstep(0.5, 0.64, hollows);
    // Pits of a few millimetres, of any shape, not everywhere as many.
    let many = clouds(u * 8.0, v * 8.0, (8, 8), 3, 614);
    let pits = clouds(u * 105.0, v * 120.0, (105, 120), 3, 615);
    let pit = smoothstep(0.66, 0.8, pits + 0.22 * (many - 0.5));
    let grit = clouds(u * 200.0, v * 200.0, (200, 200), 2, 616);
    let grain = value(u * 470.0, v * 470.0, (470, 470), 617);
    // A crack: along the border of some of the cells of a coarse net.
    let (near, second, _) = cells(
        u * 5.0 + bent * 2.2 + 0.3 * (hollows - 0.5),
        v * 7.0 + bent * 2.2 + 0.3 * (hollows - 0.5),
        (5, 7),
        618,
    );
    let there = smoothstep(0.56, 0.64, clouds(u * 5.0, v * 5.0, (5, 5), 2, 619));
    let crack = (1.0 - smoothstep(0.004, 0.018, second - near)) * there;
    let bloom = smoothstep(0.56, 0.78, clouds(u * 18.0, v * 18.0, (18, 18), 4, 620));
    let tone = (0.94 + 0.22 * (cloudy - 0.5) + 0.12 * (grit - 0.5) + 0.06 * (grain - 0.5))
        * (1.0 - 0.09 * hollow)
        * (1.0 - 0.42 * pit)
        * (1.0 - 0.4 * crack)
        * (1.0 - 0.12 * bloom);
    Texel {
        height: (0.9 - 0.85 * (hollows - 0.3).max(0.0) - 0.14 * hollow - 0.3 * pit - 0.4 * crack
            + 0.12 * (grit - 0.5)
            + 0.04 * (grain - 0.5))
            .clamp(0.0, 1.0),
        colour: [
            tone,
            tone * (0.988 + 0.014 * bloom),
            tone * (0.97 + 0.025 * bloom),
        ],
        roughness: 0.95,
    }
}
