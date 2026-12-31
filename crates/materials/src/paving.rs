//! The pavings of the old town, each painted as it is laid there: porphyry
//! cubes in arcs, flagstones laid herringbone, sawn slabs, granite, pebbles, and
//! the long stones of kerbs and bands.
//!
//! One scan of "a stone floor" laid everywhere makes every street the same
//! street. These are painted for a larger piece of ground than the scans
//! cover (4.2 to 6.4 m), no stone is quite the colour of the next, and
//! nothing in them is so particular that the eye finds it again at the next
//! repetition: what changes over many metres (dirt, damp, wear) is left to
//! the ground, which mottles every paving by place.

use std::f32::consts::SQRT_2;

use crate::Texel;
use crate::cubes::{ARCS, arc::SIDE};
use crate::noise::{clouds, hash, smoothstep, value};
use crate::paint::{blend, mix, scaled, srgb};

/// One stone of a course of uneven stones.
struct Slab {
    /// How far the point is from the nearest joint across the course, as a
    /// share of the tile.
    from_end: f32,
    /// How far from the nearest joint between courses, as a share of the tile.
    from_side: f32,
    /// Two numbers of its own.
    id: (f32, f32),
}

/// Stones in courses that run across the picture, `per_course` to a course
/// on average and never two joints in line: every joint is moved by up to
/// `uneven` of a stone, and every course starts where it likes. `heights`
/// are the heights of the courses, which together fill the picture.
fn courses(u: f32, v: f32, heights: &[f32], per_course: i32, uneven: f32, seed: u32) -> Slab {
    // A little beyond the edge of the picture is the other side of it.
    let v = v.rem_euclid(1.0);
    let mut top = 0.0;
    let mut found = (0, 0.0, 1.0);
    for (index, height) in heights.iter().enumerate() {
        if v < top + height || index + 1 == heights.len() {
            found = (index as i32, top, *height);
            break;
        }
        top += height;
    }
    let (course, top, height) = found;
    let from_side = (v - top).min(top + height - v).max(0.0);
    // The joints of this course: one for each stone, moved from its place.
    let joint = |stone: i32| {
        stone as f32 + (hash(stone.rem_euclid(per_course), course, seed) - 0.5) * 2.0 * uneven
    };
    let along = u * per_course as f32 + hash(course, 7, seed ^ 0x0FF5) * per_course as f32;
    let mut stone = along.floor() as i32;
    if along < joint(stone) {
        stone -= 1;
    } else if along >= joint(stone + 1) {
        stone += 1;
    }
    let from_end = (along - joint(stone))
        .min(joint(stone + 1) - along)
        .max(0.0);
    let own = stone.rem_euclid(per_course);
    Slab {
        from_end: from_end / per_course as f32,
        from_side,
        id: (
            hash(own, course, seed ^ 0xB10C),
            hash(own, course, seed ^ 0x5EED),
        ),
    }
}

/// Porphyry cubes laid in arcs (see [`crate::cubes`]), dark sand and dust in
/// the joints.
pub(crate) fn porphyry(u: f32, v: f32) -> Texel {
    let joint = Texel {
        height: 0.12,
        colour: scaled(
            srgb(76, 70, 66),
            0.75 + 0.5 * value(u * 700.0, v * 700.0, (700, 700), 207),
        ),
        roughness: 0.95,
    };
    cube_or(joint, u, v)
}

/// The same cubes, stone by stone, with pale mortar between them: nearly
/// as high as the cubes, and in places worn away or gone.
pub(crate) fn porphyry_pointed(u: f32, v: f32) -> Texel {
    let grain = value(u * 700.0, v * 700.0, (700, 700), 207);
    let kept = smoothstep(0.34, 0.46, clouds(u * 60.0, v * 60.0, (60, 60), 2, 209));
    let joint = Texel {
        height: blend(0.12, 0.62, kept),
        colour: scaled(
            mix(srgb(76, 70, 66), srgb(208, 202, 191), 0.1 + 0.9 * kept),
            0.85 + 0.3 * grain,
        ),
        roughness: 0.95,
    };
    cube_or(joint, u, v)
}

/// The cube at a point of the paving in arcs, or what fills the joint
/// there. Split faces, grey with a breath of violet or of brown, no two
/// quite alike.
fn cube_or(joint: Texel, u: f32, v: f32) -> Texel {
    // The faces are split, not sawn: no edge is a straight line.
    let split = [401, 402].map(|seed| (value(u * 260.0, v * 260.0, (260, 260), seed) - 0.5) * 4.5);
    let Some(place) = ARCS.at([u * SIDE + split[0], v * SIDE + split[1]]) else {
        return joint;
    };
    let grit = clouds(u * 420.0, v * 420.0, (420, 420), 3, 205);
    let [id, id2, id3, id4] = place.cube.id;
    let top = smoothstep(0.0, 7.0, place.inside);
    // A face leans a little its own way and is never quite flat: that is
    // what makes one cube shine and the next not.
    let lean = (place.off[0] * (id3 - 0.5) + place.off[1] * (id4 - 0.5)) / 100.0;
    let dents = value(u * 170.0, v * 170.0, (170, 170), 206) - 0.5;
    // Violet grey, brown grey, grey: near enough to be one stone from the
    // same quarry. Now and then a paler or a darker one.
    let body = if id < 0.5 {
        srgb(158, 146, 143)
    } else if id < 0.74 {
        srgb(162, 147, 138)
    } else if id < 0.91 {
        srgb(153, 145, 143)
    } else if id < 0.965 {
        srgb(171, 157, 149)
    } else {
        srgb(138, 126, 123)
    };
    // A row is laid from one barrow of cubes, the next from another.
    let barrow = 0.98 + 0.04 * hash(place.cube.row as i32, 0, 208);
    let tone = barrow * (0.9 + 0.2 * id2) * (0.84 + 0.32 * grit) * (0.96 + 0.08 * dents);
    let face = 0.82 + 0.1 * (id2 - 0.5) + 0.3 * lean + 0.16 * dents;
    Texel {
        height: blend(joint.height, face, top) + 0.06 * (grit - 0.5),
        colour: mix(
            joint.colour,
            scaled(body, tone),
            smoothstep(-0.5, 2.5, place.inside),
        ),
        // Tops polished by feet, joints full of sand.
        roughness: blend(joint.roughness, 0.58 + 0.25 * grit, top),
    }
}

/// Small cubes in straight rows along the picture, forty rows of ten and a
/// half centimetres in 4.2 m, of the stones there were: grey, sandy, rust,
/// a few nearly black. In the bands of the Corso (Szeder Laszlo, 2016) they
/// are laid across the band, joints narrow and full of sand. Painted as pale
/// as the palest there are (the pavement at the head of the bridge): the
/// tint makes the darker ones.
pub(crate) fn cubes(u: f32, v: f32) -> Texel {
    const ROWS: [f32; 40] = [0.025; 40];
    const TILE: f32 = 4200.0;
    // Split by hand: no edge is straight, no row quite in line.
    let split = |seed: u32| (value(u * 170.0, v * 170.0, (170, 170), seed) - 0.5) * 0.0013;
    let wander = (clouds(u * 9.0, v * 9.0, (9, 9), 2, 266) - 0.5) * 0.006;
    let cube = courses(
        v + split(261) + wander,
        u + split(262),
        &ROWS,
        40,
        0.09,
        263,
    );
    let edge = cube.from_end.min(cube.from_side) * TILE;
    let top = smoothstep(2.0, 11.0, edge);
    let grit = clouds(u * 300.0, v * 300.0, (300, 300), 3, 264);
    let (id, id2) = cube.id;
    let body = if id < 0.38 {
        srgb(211, 207, 200)
    } else if id < 0.62 {
        srgb(230, 219, 197)
    } else if id < 0.78 {
        srgb(214, 194, 176)
    } else if id < 0.92 {
        srgb(228, 224, 217)
    } else {
        srgb(178, 173, 168)
    };
    let tone = (0.9 + 0.2 * id2) * (0.86 + 0.28 * grit);
    let sand = value(u * 520.0, v * 520.0, (520, 520), 265);
    Texel {
        height: blend(0.12, 0.8 + 0.12 * (id2 - 0.5) + 0.06 * (grit - 0.5), top),
        colour: mix(
            scaled(srgb(158, 149, 137), 0.8 + 0.4 * sand),
            scaled(body, tone),
            smoothstep(3.0, 6.0, edge),
        ),
        roughness: blend(0.95, 0.62 + 0.2 * grit, top),
    }
}

/// The herringbone of the Corso: the side of its picture in millimetres, and
/// how many courses there are along it on each side of the axis. Measured on
/// a photograph laid flat (Claudio Casadei, 2015): courses at 45 degrees, one
/// every 43 to 47 cm along the street, so about 32 cm wide.
pub(crate) const HERRINGBONE: (f32, i32) = (6300.0, 14);

/// A place in the herringbone: which stone, and how far from its edge.
struct Fitted {
    /// The side of the axis its course comes from, the course and the
    /// stone, counted from the axis.
    stone: (i32, i32, i32),
    /// Millimetres to its nearest edge.
    inside: f32,
}

/// The stone of the herringbone at a point of its picture.
///
/// The axis is the top edge of the picture, courses come to it at 45 degrees
/// from both sides and are fitted into each other there: each ends square
/// against the flank of the first course from the other side, so the points
/// run in a zigzag a hand either way of the axis, never in a ruled line.
fn fitted(u: f32, v: f32) -> Fitted {
    let (tile, courses) = HERRINGBONE;
    let wide = tile / (courses as f32 * SQRT_2);
    // Along the street, and from its axis: half the picture is one side of
    // the street, half the other.
    let along = u * tile;
    let away = (if v < 0.5 { v } else { v - 1.0 }) * tile;
    // Across the courses of the one side, and across those of the other:
    // the two make a chequer of squares as wide as a course.
    let (one, other) = ((along + away) / SQRT_2, (along - away) / SQRT_2);
    let (mine, theirs) = ((one / wide).floor(), (other / wide).floor());
    // The squares on the axis belong to the courses of the first side.
    let (side, course, part, from_head) = if mine >= theirs {
        (0, mine, one - mine * wide, (mine + 1.0) * wide - other)
    } else {
        (1, theirs, other - theirs * wide, theirs * wide - one)
    };
    // The same stones again one picture further on.
    let own = (course as i32).rem_euclid(courses);
    // Half-way down the picture the two sides are cut against each other.
    let edge = part.min(wide - part).min(tile * 0.5 - away.abs());
    // Stone after stone from the head of the course.
    let (mut start, mut stone) = (0.0, 0);
    loop {
        let long = 560.0 + 560.0 * hash(own * 2 + side, stone, 212);
        // The first is any length: what was left of the one before.
        let long = if stone == 0 {
            long * (0.55 + 0.45 * hash(own, side, 211))
        } else {
            long
        };
        if from_head < start + long || stone > 12 {
            return Fitted {
                stone: (side, own, stone),
                inside: edge.min(from_head - start).min(start + long - from_head),
            };
        }
        start += long;
        stone += 1;
    }
}

/// The grey stone of the Corso, sawn and gone matt: `id` and `other` are two
/// numbers of the stone, `grain` a finer pattern than any stone (how many
/// repetitions of it fit in the picture).
fn sawn_stone(u: f32, v: f32, inside: f32, (id, other): (f32, f32), grain: i32) -> Texel {
    let face = smoothstep(0.0, 3.0, inside - 2.0);
    let cloud = clouds(u * 8.0, v * 8.0, (8, 8), 4, 215);
    let fine = grain as f32;
    let speck = value(u * fine, v * fine, (grain, grain), 216);
    // Grey; one stone in a dozen a little warmer, one in thirty darker (a
    // new one, laid where the street was opened).
    let body = if other < 0.08 {
        srgb(168, 163, 154)
    } else if other > 0.97 {
        srgb(138, 138, 135)
    } else {
        srgb(160, 160, 157)
    };
    let tone = (0.92 + 0.16 * id) * (0.9 + 0.2 * cloud) * (0.95 + 0.1 * speck);
    Texel {
        height: blend(0.2, 0.7 + 0.08 * (id - 0.5) + 0.06 * (speck - 0.5), face),
        colour: mix(srgb(84, 82, 78), scaled(body, tone), face),
        roughness: blend(0.95, 0.6 + 0.2 * cloud, face),
    }
}

/// Grey flagstones laid herringbone down a street, as on the Corso (see
/// [`fitted`]): stones 32 cm wide and from 60 cm to over a metre long, tight
/// joints. The picture covers 6.3 m; half-way down it the courses turn back,
/// further out than the flagstones of any carriageway reach.
pub(crate) fn flagstone(u: f32, v: f32) -> Texel {
    let Fitted {
        stone: (side, course, stone),
        inside,
    } = fitted(u, v);
    let number = |seed| hash(stone * 5 + side, course, seed);
    sawn_stone(u, v, inside, (number(213), number(214)), 500)
}

/// Slabs of the same grey stone in courses along the picture: eight courses
/// of 52 cm, six slabs to a course, from 50 cm to 90. Measured at the head
/// of the bridge of Tiberius, on a street picture laid flat: courses from 50
/// to 55 cm, slabs from 60 cm to a metre, never two joints in line. Painted
/// as pale as the palest there are (the ground in front of the station, seen
/// from the air): the tint makes the grey ones.
pub(crate) fn sawn_slabs(u: f32, v: f32) -> Texel {
    /// How much paler than the stone of the Corso, in light.
    const PALER: f32 = 1.85;
    const TILE: f32 = 4200.0;
    const COURSES: [f32; 8] = [0.12, 0.13, 0.125, 0.122, 0.128, 0.13, 0.12, 0.125];
    let slab = courses(u, v, &COURSES, 6, 0.26, 251);
    let inside = slab.from_end.min(slab.from_side) * TILE;
    let stone = sawn_stone(u, v, inside, slab.id, 400);
    Texel {
        colour: scaled(stone.colour, PALER),
        ..stone
    }
}

/// Large slabs of grey granite in courses across the street (the picture
/// runs along it): five courses of 96 cm, four slabs to a course, each
/// from 85 cm to a metre and a half. Laid a century and a half ago: the
/// joints are two fingers wide, wander and were filled with pale mortar,
/// the faces are pitted, no slab is the grey of the next.
pub(crate) fn granite(u: f32, v: f32) -> Texel {
    const COURSES: [f32; 5] = [0.2; 5];
    // Nothing here was ruled: every joint wanders by a finger or two.
    let wander = |seed: u32| (clouds(u * 4.0, v * 4.0, (4, 4), 3, seed) - 0.5) * 0.024;
    let slab = courses(v + wander(226), u + wander(227), &COURSES, 4, 0.3, 221);
    let edge = slab.from_end.min(slab.from_side) * 4800.0;
    let inside = smoothstep(0.0, 7.0, edge - 12.0);
    let (id, id2) = slab.id;
    let cloud = clouds(u * 5.0, v * 5.0, (5, 5), 4, 222);
    // The grain of granite: black mica, white feldspar.
    let dark = smoothstep(0.7, 0.86, value(u * 520.0, v * 520.0, (520, 520), 223));
    let light = smoothstep(0.72, 0.9, value(u * 410.0, v * 410.0, (410, 410), 224));
    let pits = smoothstep(0.84, 0.94, value(u * 150.0, v * 150.0, (150, 150), 228));
    let rust = smoothstep(0.62, 0.8, clouds(u * 9.0, v * 9.0, (9, 9), 3, 225)) * id2;
    let base = mix(srgb(170, 171, 170), srgb(204, 203, 199), id);
    let stone = mix(base, srgb(186, 168, 144), 0.22 * rust);
    let tone = (0.9 + 0.2 * cloud) * (1.0 - 0.28 * dark + 0.08 * light - 0.1 * pits);
    Texel {
        height: blend(
            0.1,
            0.7 + 0.1 * (id - 0.5) - 0.1 * dark + 0.05 * light - 0.25 * pits,
            inside,
        ),
        colour: mix(
            scaled(srgb(228, 224, 210), 0.75 + 0.4 * cloud),
            scaled(stone, tone),
            inside,
        ),
        roughness: blend(0.95, 0.5 + 0.25 * cloud + 0.15 * pits, inside),
    }
}

/// Concrete cast on the spot and floated smooth, in fields of four metres
/// with a hairline joint between them: broad pale clouds where it dried
/// slower, a sandy grain, a few pores.
pub(crate) fn concrete(u: f32, v: f32) -> Texel {
    let across = |at: f32| ((at.rem_euclid(1.0) - 0.5).abs() * 4000.0 - 3.0).max(0.0);
    let joint = 1.0 - smoothstep(0.0, 4.0, across(u).min(across(v)));
    let cloud = clouds(u * 3.0, v * 3.0, (3, 3), 4, 261);
    let trowel = clouds(u * 22.0, v * 9.0, (22, 9), 3, 262);
    let sand = value(u * 640.0, v * 640.0, (640, 640), 263);
    let pore = smoothstep(0.9, 0.97, value(u * 210.0, v * 210.0, (210, 210), 264));
    let tone = 0.78
        * (0.9 + 0.2 * cloud)
        * (0.95 + 0.1 * trowel)
        * (0.96 + 0.08 * sand)
        * (1.0 - 0.18 * pore)
        * (1.0 - 0.45 * joint);
    Texel {
        height: 0.7 + 0.08 * (sand - 0.5) + 0.06 * (trowel - 0.5) - 0.3 * pore - 0.6 * joint,
        colour: [tone, tone * 0.985, tone * 0.955],
        roughness: 0.82 + 0.08 * (sand - 0.5),
    }
}

/// Expanded metal, pale so as to take its colour from what is made with it:
/// a mesh of lozenges six centimetres by two and a half, and the shade
/// between them.
pub(crate) fn grating(u: f32, v: f32) -> Texel {
    const ACROSS: f32 = 20.0;
    const DOWN: f32 = 48.0;
    // Every other row of holes is half a hole aside: the sum and the
    // difference of the two places tell the strands.
    let (x, y) = (u * ACROSS, v * DOWN);
    let off = |at: f32| {
        let part = at.rem_euclid(1.0);
        part.min(1.0 - part)
    };
    let strand = off(x + y).min(off(x - y));
    let mesh = 1.0 - smoothstep(0.13, 0.21, strand);
    let rust = clouds(u * 6.0, v * 6.0, (6, 6), 4, 271);
    let grain = value(u * 300.0, v * 300.0, (300, 300), 272);
    let iron = mix(srgb(186, 176, 170), srgb(232, 222, 210), rust);
    Texel {
        height: blend(0.1, 0.9 + 0.06 * (grain - 0.5), mesh),
        colour: mix(
            scaled(srgb(92, 82, 76), 0.8 + 0.4 * grain),
            scaled(iron, 0.9 + 0.2 * grain),
            mesh,
        ),
        roughness: blend(0.95, 0.82, mesh),
    }
}

/// Steel that rusted under the rain and then stopped: ochre and orange in
/// clouds, a little darker where the water runs down. A picture is one plate,
/// two metres, with the joint at its edge.
pub(crate) fn corten(u: f32, v: f32) -> Texel {
    let patches = clouds(u * 3.0, v * 3.0, (3, 3), 4, 281);
    let runs = clouds(u * 26.0, v * 2.0, (26, 2), 3, 282);
    let grain = value(u * 260.0, v * 260.0, (260, 260), 283);
    let warm = mix(srgb(168, 96, 40), srgb(204, 134, 54), patches);
    let worn = 1.0 - 0.2 * smoothstep(0.55, 0.85, runs);
    let joint = 1.0 - smoothstep(0.0015, 0.004, u.min(1.0 - u));
    Texel {
        height: 0.6 + 0.05 * (grain - 0.5) - 0.4 * joint,
        colour: scaled(warm, worn * (0.95 + 0.1 * grain) * (1.0 - 0.55 * joint)),
        roughness: 0.82 + 0.08 * (grain - 0.5),
    }
}

/// River pebbles the size of an egg set close in sand, pale and grey.
pub(crate) fn pebbles(u: f32, v: f32) -> Texel {
    let (near, far, id) = crate::noise::cells(u * 22.0, v * 22.0, (22, 22), 231);
    let pebble = smoothstep(0.02, 0.22, far - near);
    let dome = pebble * (1.0 - near).clamp(0.0, 1.0);
    let grit = value(u * 260.0, v * 260.0, (260, 260), 232);
    let body = if id < 0.25 {
        srgb(196, 188, 172)
    } else if id < 0.5 {
        srgb(168, 164, 158)
    } else if id < 0.8 {
        srgb(182, 172, 156)
    } else {
        srgb(146, 140, 134)
    };
    Texel {
        height: 0.1 + 0.85 * dome,
        colour: mix(
            scaled(srgb(120, 108, 92), 0.8 + 0.3 * grit),
            scaled(body, 0.8 + 0.25 * dome + 0.1 * (grit - 0.5)),
            pebble,
        ),
        roughness: blend(0.95, 0.55, pebble),
    }
}

/// Long stones end to end along the picture, four to its 4 m (1.2, 0.8,
/// 0.8 and 1.2 m: the same read from either end, so the face of a kerb can
/// be mapped backwards and keep the joints of its top), with joints across
/// only: whatever the width of the band they are laid in, it shows whole
/// stones. Bush-hammered and painted pale: the tint says which stone.
pub(crate) fn kerb(u: f32, v: f32) -> Texel {
    /// Where each stone ends, as a share of the picture.
    const ENDS: [f32; 4] = [0.3, 0.5, 0.7, 1.0];
    let mut start = 0.0;
    let mut stone = (0, 0.0);
    for (index, end) in ENDS.iter().enumerate() {
        if u < *end || index + 1 == ENDS.len() {
            stone = (index as i32, (u - start).min(end - u).max(0.0));
            break;
        }
        start = *end;
    }
    let (index, from_end) = stone;
    let inside = smoothstep(0.0, 4.0, from_end * 4000.0 - 3.0);
    let id = hash(index, 0, 241);
    let hammered = value(u * 440.0, v * 440.0, (440, 440), 242);
    let cloud = clouds(u * 6.0, v * 6.0, (6, 6), 3, 243);
    let pits = smoothstep(0.86, 0.95, value(u * 200.0, v * 200.0, (200, 200), 244));
    let tone = (0.82 + 0.14 * id) * (0.9 + 0.2 * cloud) * (0.96 + 0.08 * hammered) - 0.06 * pits;
    Texel {
        height: blend(0.2, 0.7 + 0.2 * (hammered - 0.5) - 0.2 * pits, inside),
        colour: mix([0.3, 0.29, 0.27], [tone, tone * 0.99, tone * 0.97], inside),
        roughness: blend(0.95, 0.72 + 0.1 * hammered, inside),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mean colour of a painter over its picture, sampled on a grid.
    fn mean(painter: fn(f32, f32) -> Texel) -> [f32; 3] {
        let side = 96;
        let mut sum = [0.0_f32; 3];
        for y in 0..side {
            for x in 0..side {
                let texel = painter(
                    (x as f32 + 0.5) / side as f32,
                    (y as f32 + 0.5) / side as f32,
                );
                for (total, channel) in sum.iter_mut().zip(texel.colour) {
                    *total += channel / (side * side) as f32;
                }
            }
        }
        sum
    }

    #[test]
    fn stones_in_courses_never_line_up_their_joints_and_fill_the_picture() {
        let heights = [0.25; 4];
        // Along the middle of every course there are three stones, each
        // with its own number, and the joints of two courses are apart.
        let mut joints: Vec<Vec<f32>> = Vec::new();
        for course in 0..4 {
            let v = (course as f32 + 0.5) * 0.25;
            let mut found = Vec::new();
            let mut ids = Vec::new();
            let mut before = courses(0.0, v, &heights, 3, 0.25, 9).from_end;
            let mut falling = false;
            for step in 1..=2000 {
                let u = step as f32 / 2000.0;
                let slab = courses(u, v, &heights, 3, 0.25, 9);
                assert!((0.0..=0.5).contains(&slab.from_end), "{}", slab.from_end);
                assert!((slab.from_side - 0.125).abs() < 1e-4, "{}", slab.from_side);
                // A joint is where the distance from it stops falling.
                if falling && slab.from_end > before {
                    found.push(u);
                    ids.push(slab.id.0);
                }
                falling = slab.from_end < before;
                before = slab.from_end;
            }
            assert_eq!(found.len(), 3, "course {course}: {found:?}");
            ids.dedup();
            assert_eq!(ids.len(), 3, "course {course}");
            joints.push(found);
        }
        for pair in joints.windows(2) {
            let apart = pair[0]
                .iter()
                .flat_map(|a| pair[1].iter().map(move |b| (a - b).abs()))
                .fold(f32::INFINITY, f32::min);
            assert!(apart > 0.01, "two joints in line: {pair:?}");
        }
        // The same stones again one picture further on.
        let here = courses(0.3, 0.6, &heights, 3, 0.25, 9);
        let there = courses(1.3, 0.6, &heights, 3, 0.25, 9);
        assert!((here.from_end - there.from_end).abs() < 1e-4);
        assert_eq!(here.id, there.id);
    }

    /// The stones of a painted paving, one by one: every patch of texels
    /// that stand above the joints, as its area (in texels) and how many
    /// times longer than wide it is (from its second moments: a square is
    /// 1, whichever way it is turned; a lozenge as long as wide is not).
    fn stones(painter: fn(f32, f32) -> Texel, side: usize) -> Vec<(f32, f32)> {
        let at = |index: usize| (index as f32 + 0.5) / side as f32;
        let mut free: Vec<bool> = (0..side * side)
            .map(|index| painter(at(index % side), at(index / side)).height > 0.4)
            .collect();
        let mut found = Vec::new();
        for start in 0..free.len() {
            if !free[start] {
                continue;
            }
            free[start] = false;
            // Flood it, counting on past the edges of the picture.
            let mut reached = vec![((start % side) as i32, (start / side) as i32)];
            let mut next = 0;
            while let Some(&(x, y)) = reached.get(next) {
                next += 1;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (x, y) = (x + dx, y + dy);
                    let wrap = |value: i32| value.rem_euclid(side as i32) as usize;
                    let index = wrap(y) * side + wrap(x);
                    if free[index] {
                        free[index] = false;
                        reached.push((x, y));
                    }
                }
            }
            let count = reached.len() as f32;
            let mean = |of: &dyn Fn(f32, f32) -> f32| {
                reached
                    .iter()
                    .map(|(x, y)| of(*x as f32, *y as f32))
                    .sum::<f32>()
                    / count
            };
            let (mx, my) = (mean(&|x, _| x), mean(&|_, y| y));
            let (xx, yy, xy) = (
                mean(&|x, _| (x - mx) * (x - mx)),
                mean(&|_, y| (y - my) * (y - my)),
                mean(&|x, y| (x - mx) * (y - my)),
            );
            let (half, apart) = (
                xx.midpoint(yy),
                ((xx - yy) * (xx - yy) * 0.25 + xy * xy).sqrt(),
            );
            found.push((count, ((half + apart) / (half - apart).max(1e-3)).sqrt()));
        }
        found
    }

    #[test]
    fn a_cube_of_porphyry_is_as_long_as_it_is_wide_wherever_it_lies() {
        const SIDE: usize = 2048;
        let metres = crate::Surface::Porphyry.tile_metres() / SIDE as f32;
        let mut long: Vec<f32> = stones(porphyry, SIDE)
            .into_iter()
            // Crumbs of three or four centimetres fill a gap: not cubes.
            .filter(|(texels, _)| texels.sqrt() * metres > 0.045)
            .map(|(_, long)| long)
            .collect();
        long.sort_unstable_by(f32::total_cmp);
        let share = |part: f32| long[((long.len() - 1) as f32 * part) as usize];
        assert!(long.len() > 2000, "{} cubes", long.len());
        // Split by hand, no cube is a square to the millimetre: but half of
        // them are within an eighth of it, and hardly one is a brick.
        assert!(share(0.5) < 1.125, "half of them {} long", share(0.5));
        assert!(share(0.95) < 1.35, "one in twenty {} long", share(0.95));
        assert!(share(0.998) < 1.6, "the longest {} long", share(0.998));
    }

    /// How many joints one crosses going straight from one place of a
    /// picture to another.
    fn crossed(painter: fn(f32, f32) -> Texel, from: (f32, f32), to: (f32, f32)) -> u32 {
        (0..=2000)
            .map(|step| {
                let at = step as f32 / 2000.0;
                let (u, v) = (from.0 + (to.0 - from.0) * at, from.1 + (to.1 - from.1) * at);
                painter(u, v).height < 0.4
            })
            .fold((0, false), |(count, was), low| {
                (count + u32::from(low && !was), low)
            })
            .0
    }

    #[test]
    fn flagstones_are_courses_at_45_degrees_from_both_sides_of_the_street() {
        let (tile, courses) = HERRINGBONE;
        // A metre and a half from the axis, all along the picture, one
        // crosses every course once, and in every other one the end of a stone.
        for v in [0.28, 0.72] {
            let joints = crossed(flagstone, (0.0, v), (1.0, v));
            let courses = courses as u32;
            assert!((courses..courses * 2).contains(&joints), "{joints} at {v}");
        }
        // Along a course, going away from the axis and back down the street,
        // only ends of stones; across the courses, one every 32 cm.
        let metre = 1000.0 / tile;
        for (v, away) in [(0.05, 1.0), (0.95, -1.0)] {
            // In the middle of a course, wherever that is.
            let (u, _) = (0..40)
                .map(|step| 0.5 + step as f32 / 560.0)
                .map(|u| (u, fitted(u, v).inside))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .expect("a course");
            let far = (u - metre, v + away * metre);
            assert!(crossed(flagstone, (u, v), far) <= 3);
            let across = (u + metre, v + away * metre);
            let joints = crossed(flagstone, (u, v), across);
            assert!((4..=7).contains(&joints), "{joints} joints in 1.41 m");
        }
    }

    #[test]
    fn courses_of_flagstones_are_fitted_into_each_other_along_the_axis() {
        // There is no ruled line down the street: the axis runs through
        // whole stones, half of the way at least...
        let on_stone = (0..2000)
            .filter(|step| flagstone(*step as f32 / 2000.0, 0.0).height > 0.4)
            .count();
        assert!(on_stone > 1400, "{on_stone} of 2000");
        // ...and one meets there stones of both sides, taking turns.
        let sides: Vec<i32> = (0..2000)
            .map(|step| fitted(step as f32 / 2000.0, 0.995).stone.0)
            .collect();
        let turns = sides.windows(2).filter(|pair| pair[0] != pair[1]).count();
        assert!(turns >= 20, "{turns} turns");
        // A hand's breadth and a half further out, one side only.
        let (tile, _) = HERRINGBONE;
        let out = 330.0 / tile;
        for step in 0..500 {
            let u = step as f32 / 500.0;
            assert_eq!(fitted(u, out).stone.0, 0);
            assert_eq!(fitted(u, 1.0 - out).stone.0, 1);
        }
    }

    #[test]
    fn the_flagstones_of_the_corso_are_long_stones() {
        const SIDE: usize = 1024;
        let metres = crate::Surface::Flagstone.tile_metres() / SIDE as f32;
        let stones: Vec<(f32, f32)> = stones(flagstone, SIDE)
            .into_iter()
            .map(|(texels, long)| (texels * metres * metres, long))
            // Half-way down the picture some are cut short: never seen.
            .filter(|(area, _)| *area > 0.12)
            .collect();
        assert!(stones.len() > 70, "{} stones", stones.len());
        let mean = stones.iter().map(|(_, long)| long).sum::<f32>() / stones.len() as f32;
        assert!((1.9..3.2).contains(&mean), "{mean} times longer than wide");
        assert!(stones.iter().all(|(area, _)| *area < 0.4), "too large");
    }

    #[test]
    fn small_cubes_stand_in_rows_and_are_as_long_as_they_are_wide() {
        const SIDE: usize = 1024;
        let metres = crate::Surface::Cubes.tile_metres() / SIDE as f32;
        let mut long: Vec<f32> = stones(cubes, SIDE)
            .into_iter()
            .filter(|(texels, _)| texels.sqrt() * metres > 0.05)
            .map(|(_, long)| long)
            .collect();
        long.sort_unstable_by(f32::total_cmp);
        assert!((1500..=1650).contains(&long.len()), "{} cubes", long.len());
        assert!(long[long.len() / 2] < 1.15, "{}", long[long.len() / 2]);
    }

    #[test]
    fn sawn_slabs_lie_in_courses_half_a_metre_wide() {
        // Across the courses one crosses eight joints in 4.2 m; along the
        // middle of one, the ends of its six slabs.
        let across = crossed(sawn_slabs, (0.31, 0.01), (0.31, 1.01));
        assert!((7..=9).contains(&across), "{across}");
        let along = crossed(sawn_slabs, (0.0, 0.06), (1.0, 0.06));
        assert!((5..=7).contains(&along), "{along}");
    }

    #[test]
    fn each_paving_has_the_colour_of_its_stone() {
        // Porphyry: a violet-brown grey, red above blue.
        let porphyry = mean(porphyry);
        assert!(
            porphyry[0] > porphyry[2] && porphyry[0] < 0.4,
            "{porphyry:?}"
        );
        // Flagstones and granite: grey, the granite paler.
        let (flagstone, granite) = (mean(flagstone), mean(granite));
        let slabs = mean(sawn_slabs);
        for grey in [flagstone, granite, slabs] {
            assert!((grey[0] - grey[2]).abs() < 0.05, "{grey:?}");
        }
        assert!(granite[1] > flagstone[1], "{granite:?} {flagstone:?}");
        // Sawn slabs are painted pale too, short of white.
        assert!(slabs[1] > granite[1] && slabs[1] < 0.75, "{slabs:?}");
        // A kerb is painted pale: the tint brings the colour.
        let kerb = mean(kerb);
        assert!(kerb.iter().all(|channel| *channel > 0.7), "{kerb:?}");
    }

    #[test]
    fn a_kerb_has_joints_across_and_none_along() {
        // The same stone from one side of the picture to the other...
        let across: Vec<f32> = (0..50)
            .map(|step| kerb(0.1, step as f32 / 50.0).height)
            .collect();
        assert!(across.iter().all(|height| *height > 0.4), "{across:?}");
        // ...and four joints along it.
        let mut joints = 0;
        let mut inside = false;
        for step in 0..4000 {
            let high = kerb(step as f32 / 4000.0, 0.5).height > 0.4;
            if inside && !high {
                joints += 1;
            }
            inside = high;
        }
        assert_eq!(joints, 4);
    }
}
