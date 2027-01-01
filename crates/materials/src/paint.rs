//! The recipes: how each material is painted, point by point.
//!
//! Every painter takes a position on the texture (`u` to the right, `v`
//! downwards, both 0–1) and says what is there. Sizes are real: a brick is
//! 25 cm long because the brick texture is told to cover 1.56 m (see
//! [`Surface::tile_metres`]) and has six bricks across.
//!
//! Colours that the geometry tints (plaster, shutters, doors, iron, leaves)
//! are painted close to white, so that the tint decides the colour and the
//! texture adds the life: stains, grain, wear.

use crate::noise::{cells, clouds, hash, smoothstep, value};
use crate::{Surface, Texel, facings, patchwork, paving, ramparts, split};

type Painter = fn(f32, f32) -> Texel;

/// The painter of a surface and the depth of its relief in millimetres;
/// nothing for the surface with holes, which is painted leaf by leaf and
/// not point by point (`sprays`), and for the films of dirt, which have no
/// relief (`stains`).
pub(crate) fn recipe(surface: Surface) -> Option<(Painter, f32)> {
    Some(match surface {
        Surface::Plaster => (plaster, 1.0),
        Surface::Brick => (brick, 4.0),
        Surface::PaleBrick => (pale_brick, 3.0),
        Surface::Mural => (ground_coat, 1.0),
        Surface::JointedBrick => (facings::jointed_brick, 5.0),
        Surface::OldBrick => (ramparts::old_brick, 9.0),
        Surface::WornBrick => (ramparts::worn_brick, 28.0),
        Surface::PatchedBrick => (patchwork::patched_brick, 11.0),
        Surface::Ashlar => (ashlar, 1.6),
        Surface::Sandstone => (sandstone, 9.0),
        Surface::Marble => (marble, 0.8),
        Surface::Carving => (crate::carving::carved, crate::carving::DEEP),
        Surface::Travertine => (facings::travertine, 1.4),
        Surface::Roughcast => (facings::roughcast, 11.0),
        Surface::Stone => (stone, 2.5),
        Surface::RoofTiles => (roof_tiles, 45.0),
        Surface::Glass => (glass, 0.5),
        Surface::Window => (window, 14.0),
        Surface::Shutter => (shutter, 10.0),
        Surface::Door => (door, 12.0),
        Surface::Wood => (wood, 1.5),
        Surface::Metal => (metal, 0.3),
        Surface::Sett => (sett, 8.0),
        Surface::Slabs => (slabs, 2.0),
        Surface::Cubes => (paving::cubes, 6.0),
        Surface::Porphyry => (paving::porphyry, 7.0),
        Surface::PorphyryPointed => (paving::porphyry_pointed, 4.0),
        Surface::Flagstone => (paving::flagstone, 2.5),
        Surface::Chevron => (crate::chevron::blocks, 4.0),
        Surface::SawnSlabs => (paving::sawn_slabs, 1.6),
        Surface::SplitSlabs => (split::split, 3.0),
        Surface::TwoToneCubes => (split::two_tone, 6.0),
        Surface::Limestone => (crate::limestone::limestone, 1.6),
        Surface::Granite => (paving::granite, 3.0),
        Surface::Pebbles => (paving::pebbles, 14.0),
        Surface::Kerb => (paving::kerb, 2.0),
        Surface::Asphalt => (asphalt, 1.5),
        Surface::Gravel => (gravel, 6.0),
        Surface::Track => (crate::track::track, 14.0),
        Surface::Grass => (grass, 12.0),
        Surface::Water => (water, 20.0),
        Surface::Shallows => (shallows, 5.0),
        Surface::Bark => (bark, 8.0),
        Surface::Foliage => (foliage, 20.0),
        Surface::PaleBark => (pale_bark, 5.0),
        Surface::Paint => (road_paint, 1.2),
        Surface::Concrete => (paving::concrete, 1.0),
        Surface::Grating => (paving::grating, 5.0),
        Surface::Corten => (paving::corten, 1.0),
        Surface::Board | Surface::LitBoard => (board, 0.0),
        Surface::Fronds | Surface::Stains | Surface::Lettering | Surface::LitLettering => {
            return None;
        }
    })
}

/// The face of a sign: one colour, smooth, a little shiny.
fn board(_: f32, _: f32) -> Texel {
    Texel {
        height: 0.5,
        colour: [crate::PALE; 3],
        roughness: 0.4,
    }
}

/// A colour picked on screen (sRGB bytes) as linear light.
pub(crate) fn srgb(red: u8, green: u8, blue: u8) -> [f32; 3] {
    [red, green, blue].map(|channel| {
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    })
}

pub(crate) fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub(crate) fn scaled(colour: [f32; 3], factor: f32) -> [f32; 3] {
    colour.map(|channel| channel * factor)
}

pub(crate) fn blend(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Where a point of a wall of blocks laid in courses is, counted in blocks
/// along it and in courses down it: each course is shifted by half a block,
/// and a little more or less.
pub(crate) fn laid(u: f32, v: f32, courses: i32, per_course: i32, seed: u32) -> (f32, f32) {
    let down = v * courses as f32;
    let course = down.floor() as i32;
    let wobble = (hash(0, course.rem_euclid(courses), seed) - 0.5) * 0.14;
    let start = if course % 2 == 0 { 0.0 } else { 0.5 };
    (u * per_course as f32 + start + wobble, down)
}

/// A wall of blocks laid in courses, each course shifted by half a block:
/// distance from the nearest joint (in block-lengths and course-heights) and
/// two random numbers for the block.
pub(crate) fn bond(
    u: f32,
    v: f32,
    courses: i32,
    per_course: i32,
    seed: u32,
) -> (f32, f32, f32, f32) {
    let (across, down) = laid(u, v, courses, per_course, seed);
    let course = down.floor() as i32;
    let block = (across.floor() as i32).rem_euclid(per_course);
    let (fu, fv) = (across - across.floor(), down - down.floor());
    (
        fu.min(1.0 - fu),
        fv.min(1.0 - fv),
        hash(block, course.rem_euclid(courses), seed ^ 0xB10C),
        hash(block, course.rem_euclid(courses), seed ^ 0x5EED),
    )
}

fn plaster(u: f32, v: f32) -> Texel {
    let patches = clouds(u * 3.0, v * 3.0, (3, 3), 4, 11);
    let wear = clouds(u * 14.0, v * 14.0, (14, 14), 3, 12);
    let grain = value(u * 420.0, v * 420.0, (420, 420), 13);
    // Rain leaves traces that run down the wall.
    let streaks = clouds(u * 36.0, v * 2.0, (36, 2), 2, 14);
    let trowel = value(u * 30.0, v * 9.0, (30, 9), 15);
    let tone = 0.80
        * (1.0 + 0.18 * (patches - 0.5) + 0.08 * (wear - 0.5)
            - 0.12 * smoothstep(0.55, 0.9, streaks) * patches);
    Texel {
        height: 0.5 + 0.3 * (grain - 0.5) + 0.25 * (trowel - 0.5) + 0.2 * (wear - 0.5),
        colour: [tone, tone * 0.985, tone * 0.96],
        roughness: 0.9 + 0.06 * (grain - 0.5),
    }
}

/// A wall ready to be painted on: plaster under a pale coat.
fn ground_coat(u: f32, v: f32) -> Texel {
    let wall = plaster(u, v);
    let [red, green, blue] = wall.colour;
    Texel {
        colour: [red, green * 0.96, blue * 0.86],
        ..wall
    }
}

fn brick(u: f32, v: f32) -> Texel {
    // Bricks of 26 x 6.5 cm with their joint, as laid in Romagna.
    let (du, dv, id, id2) = bond(u, v, 24, 6, 21);
    let edge = (du * 260.0).min(dv * 65.0) - 5.5;
    let inside = smoothstep(0.0, 3.0, edge);
    let grit = clouds(u * 96.0, v * 96.0, (96, 96), 3, 24);
    let body = if id < 0.12 {
        srgb(98, 58, 46) // overfired
    } else if id < 0.2 {
        srgb(204, 152, 118) // pale
    } else {
        mix(srgb(150, 76, 52), srgb(194, 110, 76), id2)
    };
    let mortar = scaled(
        srgb(196, 188, 170),
        0.85 + 0.3 * value(u * 300.0, v * 300.0, (300, 300), 25),
    );
    Texel {
        height: blend(
            0.18 + 0.12 * grit,
            0.62 + 0.3 * (grit - 0.5) + 0.18 * (id - 0.5),
            inside,
        ),
        colour: mix(mortar, scaled(body, 0.82 + 0.36 * grit), inside),
        roughness: blend(0.96, 0.82, inside),
    }
}

/// How many courses of bricks the picture of the pale ones has.
const PALE_BRICK_COURSES: u32 = 24;

fn pale_brick(u: f32, v: f32) -> Texel {
    // The same bricks of 26 x 6.5 cm, fine-jointed and close to white: the
    // wall brings the colour, the texture the courses, the odd darker or
    // rosier brick and the grit.
    let (du, dv, id, id2) = bond(u, v, PALE_BRICK_COURSES as i32, 6, 61);
    let inside = smoothstep(0.0, 2.5, (du * 260.0).min(dv * 65.0) - 3.5);
    let grit = clouds(u * 96.0, v * 96.0, (96, 96), 3, 62);
    let weather = clouds(u * 3.0, v * 3.0, (3, 3), 3, 63);
    let tone = if id < 0.08 {
        0.74 // overfired
    } else if id < 0.2 {
        1.0 // the palest
    } else {
        0.84 + 0.12 * id2
    };
    // Some bricks lean to rose, some to straw.
    let lean = 0.035 * (id2 - 0.5);
    let body = scaled(
        [tone * (1.0 + lean), tone, tone * (0.97 - lean)],
        (0.86 + 0.28 * grit) * (0.92 + 0.16 * weather),
    );
    let mortar = scaled(
        [0.82, 0.82, 0.8],
        0.88 + 0.24 * value(u * 300.0, v * 300.0, (300, 300), 64),
    );
    Texel {
        height: blend(
            0.3 + 0.1 * grit,
            0.62 + 0.24 * (grit - 0.5) + 0.12 * (id - 0.5),
            inside,
        ),
        colour: mix(mortar, body, inside),
        roughness: blend(0.95, 0.84, inside),
    }
}

fn ashlar(u: f32, v: f32) -> Texel {
    // Sawn blocks of 80 x 40 cm laid dry, as the Romans laid Istrian stone:
    // narrow joints, a smooth face, faint veins, the grey weeping of rain
    // along the joints, no two blocks of the same white.
    let (du, dv, id, id2) = bond(u, v, 6, 3, 71);
    let inside = smoothstep(0.0, 2.5, (du * 800.0).min(dv * 400.0) - 3.0);
    let veins = 1.0
        - smoothstep(
            0.0,
            0.02,
            (clouds(u * 7.0, v * 7.0, (7, 7), 4, 72) - 0.5).abs(),
        );
    let pits = smoothstep(0.86, 0.94, value(u * 300.0, v * 300.0, (300, 300), 73));
    let stain = clouds(u * 3.0, v * 6.0, (3, 6), 4, 74);
    let weep = 1.0 - smoothstep(0.0, 0.12, dv);
    let tone = (0.82 + 0.18 * id)
        * (1.0 - 0.06 * veins - 0.07 * pits - 0.12 * weep * id2)
        * (0.84 + 0.32 * stain);
    let joint = [0.36, 0.35, 0.32];
    Texel {
        height: blend(
            0.25,
            0.72 + 0.06 * (id - 0.5) - 0.2 * pits + 0.05 * (stain - 0.5),
            inside,
        ),
        colour: mix(joint, [tone, tone * 0.985, tone * 0.95], inside),
        roughness: blend(0.95, 0.55 + 0.2 * pits, inside),
    }
}

fn sandstone(u: f32, v: f32) -> Texel {
    // Yellow sandstone in the open since the Romans: no joints here (each
    // block is one, with its own edges). The soft beds are worn back
    // between the hard ones, the salt has dug a honeycomb of pits in
    // patches, dark in their bottom, and the grain of the sand shows.
    let sway = clouds(u * 2.0, v * 3.0, (2, 3), 3, 141) - 0.5;
    let beds = clouds(u * 2.0, v * 26.0 + sway * 5.0, (2, 26), 3, 142);
    let worn = smoothstep(0.42, 0.68, beds);
    let sand = value(u * 340.0, v * 340.0, (340, 340), 143);
    // Pits come in patches: 2-4 cm across, rounder than a crack.
    let patch = smoothstep(0.5, 0.68, clouds(u * 4.0, v * 5.0, (4, 5), 3, 144));
    let pit = |scale: i32, seed: u32| {
        let (near, _, id) = cells(u * scale as f32, v * scale as f32, (scale, scale), seed);
        let size = 0.2 + 0.28 * id;
        1.0 - smoothstep(size * 0.55, size, near)
    };
    let pits = (pit(52, 145) * patch).max(pit(90, 146) * (0.25 + 0.5 * patch)) * 0.95;
    // What the water left: grey films, and the iron that rusts in the stone.
    let film = smoothstep(0.52, 0.8, clouds(u * 5.0, v * 4.0, (5, 4), 4, 147));
    let rust = smoothstep(0.55, 0.85, clouds(u * 3.0, v * 3.0, (3, 3), 3, 148));
    // A thin grey bloom, thickest in the worn beds: hardly a shade, or every
    // block would have the same blotches. The black crusts are not here:
    // each block brings its own.
    let blot = clouds(u * 13.0, v * 17.0, (13, 17), 5, 149);
    let crust = smoothstep(0.42, 0.78, blot + 0.1 * worn);
    let tone = (0.96 - 0.12 * worn + 0.1 * (sand - 0.5))
        * (1.0 - 0.7 * pits)
        * (1.0 - 0.12 * film)
        * (1.0 - 0.12 * crust);
    Texel {
        height: 0.62 - 0.12 * worn - 0.42 * pits + 0.05 * (sand - 0.5),
        colour: [
            tone,
            tone * (0.985 - 0.045 * rust + 0.015 * film + 0.03 * crust),
            tone * (0.965 - 0.13 * rust + 0.05 * film + 0.12 * crust),
        ],
        roughness: 0.93,
    }
}

fn marble(u: f32, v: f32) -> Texel {
    // White marble carved in one piece and left out of doors for centuries:
    // no joints; thin grey veins that wander, a few wider and paler; the
    // skin gone a little sugary; grey where the rain runs down, warmer where
    // it does not reach.
    let wander = clouds(u * 3.0, v * 3.0, (3, 3), 4, 81);
    let vein = |scale: i32, seed: u32, width: f32| {
        let field = clouds(u * scale as f32, v * scale as f32, (scale, scale), 5, seed);
        1.0 - smoothstep(0.0, width, (field - 0.5 + (wander - 0.5) * 0.3).abs())
    };
    let veins = (0.7 * vein(4, 82, 0.012) + 0.35 * vein(9, 83, 0.02)).min(1.0);
    let sugar = value(u * 420.0, v * 420.0, (420, 420), 84);
    let pits = smoothstep(0.9, 0.97, value(u * 180.0, v * 180.0, (180, 180), 85));
    // Streaks: long down the face, narrow across it.
    let streaks = clouds(u * 14.0, v * 2.0, (14, 2), 4, 86);
    let rain = smoothstep(0.5, 0.8, streaks);
    let patina = clouds(u * 2.0, v * 2.0, (2, 2), 3, 87);
    let tone = (0.9 + 0.1 * patina) * (1.0 - 0.16 * veins - 0.1 * rain - 0.08 * pits)
        + 0.02 * (sugar - 0.5);
    Texel {
        height: 0.7 - 0.1 * veins - 0.3 * pits + 0.06 * (sugar - 0.5),
        colour: [
            tone,
            tone * (0.985 - 0.01 * rain),
            tone * (0.95 + 0.03 * rain - 0.03 * patina),
        ],
        roughness: 0.42 + 0.2 * rain + 0.2 * pits,
    }
}

fn stone(u: f32, v: f32) -> Texel {
    // Ashlar: blocks of 80 x 40 cm with fine joints.
    let (du, dv, id, _) = bond(u, v, 6, 3, 31);
    let inside = smoothstep(0.0, 3.0, (du * 800.0).min(dv * 400.0) - 2.5);
    let veins = 1.0
        - smoothstep(
            0.0,
            0.03,
            (clouds(u * 5.0, v * 5.0, (5, 5), 4, 32) - 0.5).abs(),
        );
    let pits = smoothstep(0.8, 0.9, value(u * 260.0, v * 260.0, (260, 260), 33));
    let stain = clouds(u * 4.0, v * 4.0, (4, 4), 3, 34);
    let tone =
        0.80 * (0.93 + 0.14 * id) * (1.0 - 0.07 * veins - 0.1 * pits) * (0.88 + 0.24 * stain);
    Texel {
        height: blend(
            0.2,
            0.7 + 0.1 * (id - 0.5) - 0.25 * pits + 0.1 * (stain - 0.5),
            inside,
        ),
        colour: mix(
            scaled(srgb(150, 144, 130), 0.8),
            [tone, tone * 0.975, tone * 0.93],
            inside,
        ),
        roughness: blend(0.95, 0.62 + 0.15 * pits, inside),
    }
}

fn roof_tiles(u: f32, v: f32) -> Texel {
    // Coppi: rows of half-round tiles, convex over concave, running down the slope.
    let across = u * 9.0;
    let column = (across.floor() as i32).rem_euclid(9);
    let fu = across - across.floor();
    let down = v * 5.0 + hash(column, 0, 41) * 0.6;
    let row = (down.floor() as i32).rem_euclid(5);
    let fv = down - down.floor();
    let (id, id2) = (hash(column, row, 42), hash(column, row, 43));
    let side = (fu - 0.5).abs() / 0.34;
    // Each tile lies on the one below: its lower end stands proud.
    let lap = fv * 0.22;
    let (height, mut colour) = if side < 1.0 {
        let body = if id < 0.1 {
            srgb(122, 76, 60)
        } else if id > 0.9 {
            srgb(212, 168, 120)
        } else {
            mix(srgb(176, 96, 64), srgb(206, 128, 86), id2)
        };
        (0.3 + 0.48 * (1.0 - side * side).sqrt() + lap, body)
    } else {
        // The channel between two covers: low, and where the dirt collects.
        let t = (side - 1.0) / (0.5 / 0.34 - 1.0);
        (
            0.08 + 0.1 * t * t + lap * 0.5,
            scaled(srgb(150, 84, 60), 0.6),
        )
    };
    let lichen = smoothstep(0.6, 0.8, clouds(u * 7.0, v * 7.0, (7, 7), 4, 44))
        * smoothstep(0.4, 0.9, value(u * 90.0, v * 90.0, (90, 90), 45));
    colour = mix(colour, srgb(152, 150, 112), 0.5 * lichen);
    // The shadow under the edge of the tile above.
    let shadow = 1.0 - 0.35 * (1.0 - smoothstep(0.0, 0.08, fv));
    let grit = value(u * 200.0, v * 200.0, (200, 200), 46);
    Texel {
        height,
        colour: scaled(colour, shadow * (0.88 + 0.24 * grit)),
        roughness: 0.88,
    }
}

fn sett(u: f32, v: f32) -> Texel {
    // Porphyry cubes of 10 cm in rows, each row started at random.
    let down = v * 20.0;
    let row = (down.floor() as i32).rem_euclid(20);
    let across = u * 20.0 + hash(0, row, 51);
    let column = (across.floor() as i32).rem_euclid(20);
    let (fu, fv) = (across - across.floor(), down - down.floor());
    let (id, id2) = (hash(column, row, 52), hash(column, row, 53));
    let edge = fu.min(1.0 - fu).min(fv.min(1.0 - fv)) * 100.0 - 4.0 + (id2 - 0.5) * 3.0;
    let top = smoothstep(0.0, 9.0, edge);
    let grit = clouds(u * 120.0, v * 120.0, (120, 120), 3, 54);
    let body = if id < 0.3 {
        srgb(112, 100, 97)
    } else if id < 0.6 {
        srgb(124, 110, 103)
    } else if id < 0.8 {
        srgb(104, 96, 97)
    } else {
        srgb(120, 102, 94)
    };
    Texel {
        height: 0.15 + 0.7 * top * (0.85 + 0.3 * (id - 0.5)) + 0.08 * (grit - 0.5),
        colour: mix(
            srgb(70, 66, 60),
            scaled(body, 0.85 + 0.3 * grit),
            smoothstep(0.0, 3.0, edge),
        ),
        // Tops polished by centuries of feet.
        roughness: blend(0.95, 0.5 + 0.25 * grit, top),
    }
}

fn slabs(u: f32, v: f32) -> Texel {
    // Slabs of 100 x 60 cm.
    let (du, dv, id, _) = bond(u, v, 5, 3, 61);
    let inside = smoothstep(0.0, 4.0, (du * 1000.0).min(dv * 600.0) - 3.0);
    let stain = clouds(u * 5.0, v * 5.0, (5, 5), 4, 62);
    let speck = value(u * 300.0, v * 300.0, (300, 300), 63);
    let tone = f32::midpoint(0.9, 0.2 * id) * (0.86 + 0.28 * stain) * (0.94 + 0.12 * speck);
    Texel {
        height: blend(0.25, 0.7 + 0.08 * (id - 0.5) + 0.1 * (speck - 0.5), inside),
        colour: mix([0.05, 0.05, 0.045], [tone, tone, tone * 0.97], inside),
        roughness: blend(0.95, 0.52 + 0.2 * stain, inside),
    }
}

fn asphalt(u: f32, v: f32) -> Texel {
    let grain = value(u * 500.0, v * 500.0, (500, 500), 71);
    let stones = smoothstep(0.86, 0.95, value(u * 260.0, v * 260.0, (260, 260), 72));
    let patches = clouds(u * 4.0, v * 4.0, (4, 4), 4, 73);
    // Paler than any road: the tint of each says how dark it is.
    let tone = 0.29 * (0.8 + 0.4 * patches) + 0.2 * stones + 0.05 * (grain - 0.5);
    Texel {
        height: 0.5 + 0.4 * (grain - 0.5) + 0.3 * stones,
        colour: [tone, tone, tone * 1.03],
        roughness: 0.92 - 0.1 * stones,
    }
}

fn road_paint(u: f32, v: f32) -> Texel {
    // Thick matt paint on asphalt: grainy, and chipped where tyres pass, so
    // that the road shows through. Painted pale: the tint says which colour.
    let grain = value(u * 320.0, v * 320.0, (320, 320), 131);
    let worn = smoothstep(0.52, 0.74, clouds(u * 5.0, v * 5.0, (5, 5), 4, 132));
    let chips = worn * smoothstep(0.3, 0.75, value(u * 110.0, v * 110.0, (110, 110), 133));
    let tone = 0.9 - 0.62 * chips + 0.07 * (grain - 0.5);
    Texel {
        height: 0.62 - 0.45 * chips + 0.12 * (grain - 0.5),
        colour: [tone, tone, tone * 0.98],
        roughness: 0.78 + 0.14 * chips,
    }
}

fn gravel(u: f32, v: f32) -> Texel {
    let (near, far, id) = cells(u * 110.0, v * 110.0, (110, 110), 81);
    let pebble = smoothstep(0.0, 0.25, far - near);
    let body = mix(srgb(150, 140, 125), srgb(205, 196, 178), id);
    Texel {
        height: 0.2 + 0.7 * pebble * (1.0 - near),
        colour: scaled(body, 0.55 + 0.45 * pebble),
        roughness: 0.9,
    }
}

fn grass(u: f32, v: f32) -> Texel {
    let patches = clouds(u * 4.0, v * 4.0, (4, 4), 4, 91);
    let blades =
        value(u * 320.0, v * 90.0, (320, 90), 92) * value(u * 90.0, v * 320.0, (90, 320), 93);
    let fine = value(u * 400.0, v * 400.0, (400, 400), 94);
    let green = mix(srgb(74, 104, 44), srgb(122, 140, 62), patches);
    Texel {
        height: 0.3 + 0.5 * fine + 0.3 * blades,
        colour: scaled(green, 0.7 + 0.3 * fine + 0.3 * blades),
        roughness: 0.95,
    }
}

fn wood(u: f32, v: f32) -> Texel {
    // Planks 15 cm wide, grain along their length.
    let across = u * 8.0;
    let plank = (across.floor() as i32).rem_euclid(8);
    let fu = across - across.floor();
    let id = hash(plank, 0, 101);
    let grain = clouds(u * 64.0, v * 6.0, (64, 6), 4, 102 + plank as u32);
    let gap = smoothstep(0.0, 0.03, fu.min(1.0 - fu));
    let tone = 0.80 * (0.85 + 0.2 * grain) * (0.9 + 0.2 * id) * (0.4 + 0.6 * gap);
    Texel {
        height: 0.2 + 0.5 * gap + 0.3 * (grain - 0.5),
        colour: [tone, tone * 0.97, tone * 0.93],
        roughness: 0.62,
    }
}

fn shutter(u: f32, v: f32) -> Texel {
    // One leaf: a frame with a rail across the middle, and louvres.
    let frame = !(0.1..=0.9).contains(&u) || !(0.06..=0.94).contains(&v) || (v - 0.5).abs() < 0.035;
    let wear = value(u * 40.0, v * 200.0, (40, 200), 111);
    let (height, tone) = if frame {
        (0.85, 0.86)
    } else {
        // Each slat leans outwards at the bottom and shades the one below.
        let slat = v * 30.0;
        let down = slat - slat.floor();
        (
            0.25 + 0.5 * down,
            (0.62 + 0.3 * down) * (0.5 + 0.5 * smoothstep(0.0, 0.14, down)),
        )
    };
    Texel {
        height,
        colour: [tone * (0.95 + 0.1 * wear); 3],
        roughness: 0.55,
    }
}

fn door(u: f32, v: f32) -> Texel {
    // One leaf with three raised panels.
    let grain = clouds(u * 24.0, v * 3.0, (24, 3), 4, 121);
    let panels = [(0.07, 0.33), (0.37, 0.63), (0.67, 0.93)];
    // Distance into the nearest panel (negative outside), as a share of the width.
    let inside = panels
        .iter()
        .map(|&(top, bottom)| {
            (u - 0.14)
                .min(0.86 - u)
                .min((v - top) * 2.0)
                .min((bottom - v) * 2.0)
        })
        .fold(f32::NEG_INFINITY, f32::max);
    let (height, shade) = if inside > 0.0 {
        (
            0.3 + 0.4 * smoothstep(0.0, 0.07, inside),
            0.75 + 0.25 * smoothstep(0.0, 0.05, inside),
        )
    } else {
        (0.6, 1.0)
    };
    let tone = 0.82 * (0.85 + 0.25 * grain) * shade;
    Texel {
        height,
        colour: [tone, tone * 0.97, tone * 0.93],
        roughness: 0.5,
    }
}

fn glass(u: f32, v: f32) -> Texel {
    // Old panes are never quite flat: reflections wobble.
    Texel {
        height: clouds(u * 3.0, v * 3.0, (3, 3), 3, 131),
        colour: [0.9, 0.92, 0.95],
        roughness: 0.04 + 0.03 * value(u * 50.0, v * 50.0, (50, 50), 132),
    }
}

fn window(u: f32, v: f32) -> Texel {
    // A casement of two leaves: the frame, a post down the middle and a bar
    // across the upper third. Painted pale: the colour comes with the house.
    let frame = !(0.075..=0.925).contains(&u) || !(0.05..=0.95).contains(&v);
    let post = (u - 0.5).abs() < 0.034;
    let bar = (v - 0.36).abs() < 0.017;
    if frame || post || bar {
        let grain = clouds(u * 6.0, v * 40.0, (6, 40), 3, 171);
        return Texel {
            height: if frame { 1.0 } else { 0.82 },
            colour: [0.86 + 0.1 * grain; 3],
            roughness: 0.5 + 0.1 * grain,
        };
    }
    // The panes: a dark room behind old glass that is never quite flat.
    let wobble = clouds(u * 3.0, v * 3.0, (3, 3), 3, 172);
    let room = 0.035 + 0.03 * wobble;
    Texel {
        height: 0.08 + 0.1 * wobble,
        colour: [room * 0.9, room, room * 1.2],
        roughness: 0.05 + 0.03 * value(u * 50.0, v * 50.0, (50, 50), 173),
    }
}

fn metal(u: f32, v: f32) -> Texel {
    let wear = clouds(u * 20.0, v * 20.0, (20, 20), 3, 141);
    Texel {
        height: wear,
        colour: [0.82 + 0.16 * wear; 3],
        roughness: 0.38 + 0.2 * wear,
    }
}

fn water(u: f32, v: f32) -> Texel {
    let ripples = clouds(u * 10.0, v * 10.0, (10, 10), 4, 151);
    let depth = clouds(u * 2.0, v * 2.0, (2, 2), 3, 152);
    Texel {
        height: ripples,
        colour: scaled(srgb(30, 58, 54), 0.8 + 0.4 * depth),
        roughness: 0.07,
    }
}

/// Water a hand deep over grey slabs: hardly a ripple, a greenish light.
fn shallows(u: f32, v: f32) -> Texel {
    let ripples = clouds(u * 13.0, v * 13.0, (13, 13), 3, 153);
    let silt = clouds(u * 3.0, v * 3.0, (3, 3), 4, 154);
    Texel {
        height: ripples,
        colour: scaled(srgb(94, 99, 84), 0.86 + 0.28 * silt),
        roughness: 0.05,
    }
}

fn bark(u: f32, v: f32) -> Texel {
    let ridges = clouds(u * 18.0, v * 3.0, (18, 3), 4, 161);
    Texel {
        height: ridges,
        colour: mix(srgb(60, 48, 38), srgb(112, 94, 76), ridges),
        roughness: 0.92,
    }
}

/// Bark that comes off in plates: large uneven patches with frayed edges,
/// each of its own tone (where a plate fell the trunk is paler), and only a
/// thread of shade where two meet. Painted pale: the cream and olive of a
/// plane, the grey of a poplar and the red-brown of a pine are the tint of
/// each tree.
fn pale_bark(u: f32, v: f32) -> Texel {
    // The edges of the plates wander: a straight one would be a cut stone.
    let wander = |seed| clouds(u * 7.0, v * 5.0, (7, 5), 4, seed) - 0.5;
    let (u2, v2) = (u + 0.2 * wander(184), v + 0.24 * wander(185));
    // Plates taller than wide, as on a trunk; a second, finer layer over it.
    let (near, far, id) = cells(u2 * 5.0, v2 * 3.0, (5, 3), 181);
    let (near2, far2, small) = cells(u2 * 13.0, v2 * 7.0, (13, 7), 182);
    let seam = 1.0 - smoothstep(0.0, 0.07, far - near);
    let crack = 1.0 - smoothstep(0.0, 0.1, far2 - near2);
    let grain = clouds(u * 40.0, v * 8.0, (40, 8), 3, 183);
    let patch = 0.7 + 0.2 * id + 0.16 * (small - 0.5);
    // Fallen plates leave a smooth, paler and slightly green skin.
    let bare = smoothstep(0.58, 0.66, 0.75 * id + 0.25 * small);
    let tone = (patch + 0.14 * bare)
        * (0.86 + 0.24 * grain)
        * (1.0 - 0.2 * seam)
        * (1.0 - 0.1 * crack * (1.0 - bare));
    Texel {
        height: (0.6 - 0.2 * bare + 0.25 * grain) * (1.0 - 0.6 * seam) * (1.0 - 0.3 * crack),
        colour: [
            tone,
            tone * (1.0 + 0.03 * bare),
            tone * (0.95 - 0.06 * bare),
        ],
        roughness: 0.9 - 0.15 * bare,
    }
}

fn foliage(u: f32, v: f32) -> Texel {
    let (near, far, id) = cells(u * 56.0, v * 56.0, (56, 56), 171);
    let leaf = smoothstep(0.0, 0.3, far - near);
    let clumps = clouds(u * 6.0, v * 6.0, (6, 6), 3, 172);
    let tone = (0.55 + 0.45 * leaf) * (0.8 + 0.3 * id) * (0.75 + 0.5 * clumps);
    Texel {
        height: leaf * (1.0 - near),
        colour: [tone * 0.85, tone, tone * 0.7],
        roughness: 0.6,
    }
}
