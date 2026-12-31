//! The faces of an old wall that lost their bricks: the mortar of the core,
//! uneven as it broke, and in it the pebbles of the river one by one, as they
//! were thrown in by layers. Plaster too: the same sheet, nearly flat.

use core::f32::consts::TAU;

use glam::{Vec2, Vec3};
use rimini_domain::math::sin_cos;
use rimini_domain::old_wall::{Dressing, Shade, across};
use rimini_domain::rng::DetRng;
use rimini_domain::shape::distance_to_segment;

use super::{Cover, Face, Heap, broken, toned};
use crate::mesh::{MeshBuffer, Surface, Tint, shade};
use crate::patina::noise::noise;
use crate::plan::{Region, difference, fine_triangles};

/// The mortar of the core: lime, sand and dust.
const MORTAR: Tint = [0.56, 0.47, 0.36, 1.0];
/// Old plaster, rosy and pale.
pub(super) const PLASTER: Tint = [0.74, 0.6, 0.5, 1.0];
/// The pebbles of the Marecchia: grey, yellow, brown, pale.
const PEBBLES: [Tint; 6] = [
    [0.55, 0.47, 0.36, 1.0],
    [0.6, 0.45, 0.27, 1.0],
    [0.44, 0.34, 0.22, 1.0],
    [0.7, 0.61, 0.48, 1.0],
    [0.42, 0.39, 0.33, 1.0],
    [0.52, 0.41, 0.28, 1.0],
];
/// The outline of a broken core has a point every so often, moved inwards by
/// so much at most.
const RAGGED: (f32, f32) = (0.16, 0.085);
/// How far apart two hollows of a broken core are, large and small.
const LUMPS: (f32, f32) = (0.75, 0.24);
/// Near its ends a sheet goes back to the plane of its face, over this much.
const CALM: f32 = 0.12;
/// How much darker the bottom of a hollow is than the top of a lump.
const HOLLOW: f32 = 0.5;
/// A pebble longer than this from its middle to its end has a brow; the
/// others are round by their light alone.
const GREAT: f32 = 0.13;
/// A pebble shorter than this is flat.
const SMALL: f32 = 0.062;
/// Under this height a sheet is in the ground.
const DUG: f32 = 0.0;

/// How a face is made: how far apart the corners of its sheet are, how much
/// it goes in and out, how far apart its pebbles are and how large.
struct Texture {
    apart: f32,
    lumps: f32,
    pebbles: Pebbles,
    tint: Tint,
}

/// How the pebbles of a face lie.
#[derive(Clone, Copy)]
enum Pebbles {
    /// There are none.
    None,
    /// Thrown in: so far apart along and up, so large against the usual.
    Thrown(Vec2, f32),
    /// Laid one beside the other.
    Coursed,
}

fn texture(dressing: Dressing) -> Texture {
    match dressing {
        Dressing::Pebbles => Texture {
            apart: 0.24,
            lumps: 0.2,
            pebbles: Pebbles::Thrown(Vec2::new(0.14, 0.116), 1.05),
            tint: MORTAR,
        },
        Dressing::Rough => Texture {
            apart: 0.2,
            lumps: 0.13,
            pebbles: Pebbles::Thrown(Vec2::new(0.19, 0.15), 0.6),
            tint: MORTAR,
        },
        Dressing::Coursed => Texture {
            apart: 0.45,
            lumps: 0.05,
            pebbles: Pebbles::Coursed,
            tint: MORTAR,
        },
        Dressing::Plaster | Dressing::Bricks | Dressing::Far | Dressing::Hidden => Texture {
            apart: 0.8,
            lumps: 0.012,
            pebbles: Pebbles::None,
            tint: PLASTER,
        },
    }
}

/// The outline of a core as it broke: always the same for the same body, so
/// that its two faces and what joins them end at the same places. Its foot,
/// in the ground, stays straight.
pub(super) fn ragged(outline: &[Vec2]) -> Vec<Vec2> {
    let foot = foot_of(outline);
    let next = outline.iter().cycle().skip(1);
    let mut line = Vec::with_capacity(outline.len() * 4);
    for (here, after) in outline.iter().zip(next) {
        let ahead = *after - *here;
        let inwards = Vec2::new(-ahead.y, ahead.x).normalize_or_zero();
        let pieces = (ahead.length() / RAGGED.0).ceil().max(1.0) as u16;
        for piece in 0..pieces {
            let point = *here + ahead * (f32::from(piece) / f32::from(pieces));
            let by = noise(0x52_4147, Vec3::new(point.x, point.y, 1.0), 0.17);
            let moved = point + inwards * (by * RAGGED.1);
            line.push(if point.y < foot + 0.05 { point } else { moved });
        }
    }
    line
}

fn foot_of(outline: &[Vec2]) -> f32 {
    let heights = outline.iter().map(|point| point.y);
    heights.fold(f32::INFINITY, f32::min)
}

/// Where a pebble is stuck: its middle, and which way is right, up and out.
#[derive(Clone, Copy)]
struct Spot {
    at: Vec3,
    up: Vec3,
    out: Vec3,
}

/// The edges of a broken core, from its front to its back: mortar again, in
/// and out, with the pebbles that were in it.
pub(super) fn edges(front: &Face, back: &Face, rng: &mut DetRng, heap: &mut Heap) {
    let made = texture(Dressing::Rough);
    let line = ragged(&front.mass.outline);
    let foot = foot_of(&line);
    let deep = front.plane - back.plane;
    let rows = (deep / made.apart).ceil().max(1.0) as u16;
    let tile = Surface::Worn.tile_metres();
    let count = line.len();
    let sunk = |at: Vec2, out: f32| noise(front.seed, Vec3::new(at.x, at.y, out), 0.26);
    let place = |at: usize, row: u16| {
        let share = f32::from(row) / f32::from(rows);
        let point = line[at % count];
        let way = line[(at + 1) % count] - line[(at + count - 1) % count];
        let inwards = Vec2::new(-way.y, way.x).normalize_or_zero();
        let still = row == 0 || row == rows || point.y < foot + 0.05;
        let by = if still {
            0.0
        } else {
            sunk(point, share * deep)
        };
        let point = point + inwards * (by * 0.19);
        let light = 1.12 - HOLLOW * by * 0.8;
        let light = light * front.mass.shade.light.clamp(0.7, 1.35);
        let tint = toned(made.tint, Shade { light, warm: 1.0 });
        (
            front.at(point.x, point.y, -share * deep),
            Vec2::new(point.x + point.y, share * deep) / tile,
            tint,
        )
    };
    for at in 0..count {
        let level = line[at].y.max(line[(at + 1) % count].y);
        if level < foot + 0.05 {
            continue;
        }
        for row in 0..rows {
            let corners = [
                place(at + 1, row),
                place(at, row),
                place(at, row + 1),
                place(at + 1, row + 1),
            ];
            for third in [[0, 1, 2], [0, 2, 3]] {
                heap.mortar.triangle_tinted(
                    third.map(|at: usize| corners[at].0),
                    third.map(|at| corners[at].1),
                    third.map(|at| corners[at].2),
                );
            }
            if rng.unit() < 0.7 {
                let [a, b, c, d] = corners.map(|corner| corner.0);
                let out = (b - a).cross(c - a).normalize_or(Vec3::Y);
                let (u, v) = (rng.range(0.25, 0.75), rng.range(0.25, 0.75));
                let spot = Spot {
                    at: a.lerp(b, u).lerp(d.lerp(c, u), v),
                    up: (b - a).cross(out).normalize_or(Vec3::Z),
                    out,
                };
                let long = rng.range(0.045, 0.1);
                let light = front.mass.shade.light;
                let tall = long * rng.range(0.44, 0.74);
                pebble(spot, ((long, tall), light), rng, &mut heap.stone);
            }
        }
    }
}

/// How far a place is from the outline it is in.
fn from_the_edge(outline: &[Vec2], at: Vec2) -> f32 {
    let next = outline.iter().cycle().skip(1);
    outline
        .iter()
        .zip(next)
        .map(|(a, b)| distance_to_segment(at, *a, *b))
        .fold(f32::INFINITY, f32::min)
}

/// A face of mortar and pebbles, or of plaster.
pub(super) fn face(face: &Face, dressing: Dressing, rng: &mut DetRng, heap: &mut Heap) {
    let made = texture(dressing);
    let covers = face.covers();
    let outline = &if broken(face.mass) {
        ragged(&face.mass.outline)
    } else {
        face.mass.outline.clone()
    };
    let whole = |outline: &[Vec2]| -> Region { vec![outline.iter().map(Vec2::to_array).collect()] };
    let mut cut: Vec<Region> = covers.iter().flat_map(Cover::regions).collect();
    cut.extend(face.wall.openings().iter().map(|opening| whole(opening)));
    let pits = face.holes();
    cut.extend(pits.iter().map(|pit| {
        let ((left, right), (low, high)) = (pit.across, pit.up);
        vec![vec![[left, low], [right, low], [right, high], [left, high]]]
    }));
    let regions = difference(&[whole(outline)], &cut);
    // From 0, in a hollow, to 1.
    let lump = |at: Vec2| {
        let place = Vec3::new(at.x, at.y, 5.0);
        let large = noise(face.seed, place, LUMPS.0);
        let small = noise(face.seed ^ 0x77, place, LUMPS.1);
        large * 0.5 + small * 0.5
    };
    let depth = |at: Vec2| {
        let calm = (from_the_edge(outline, at) / CALM).min(1.0);
        (lump(at) - 0.58) * 2.0 * made.lumps * calm + face.relief(at.x, at.y)
    };
    let rough = !matches!(made.pebbles, Pebbles::None);
    let tint = |at: Vec2| {
        let place = Vec3::new(at.x, at.y, 9.0);
        let uneven = noise(face.seed ^ 0x3A, place, 0.5);
        let seen = face.plain(at.x, at.y);
        let hollow = if rough {
            1.0 - HOLLOW + 1.55 * HOLLOW * lump(at)
        } else {
            1.0
        };
        toned(
            made.tint,
            Shade {
                light: seen.light * (0.84 + 0.32 * uneven) * hollow,
                warm: seen.warm,
            },
        )
    };
    let mesh = if rough {
        &mut heap.mortar
    } else {
        &mut heap.plaster
    };
    let surface = if rough {
        Surface::Worn
    } else {
        Surface::Plaster
    };
    sheet(face, &regions, (made.apart, surface), (&depth, &tint), mesh);
    if rough {
        let free = |at: Vec2, radius: f32| {
            let within = |spans: Vec<(f32, f32)>| {
                spans.iter().any(|(from, to)| (*from..*to).contains(&at.x))
            };
            at.y > DUG - 0.25
                && within(across(outline, at.y))
                && from_the_edge(outline, at) > radius * 0.5
                && !covers.iter().any(|cover| within(cover.across(at.y, false)))
                && !face
                    .wall
                    .openings()
                    .iter()
                    .any(|open| within(across(open, at.y)))
                && !pits
                    .iter()
                    .any(|pit| pit.is_at(at.y) && (pit.across.0..pit.across.1).contains(&at.x))
        };
        match made.pebbles {
            Pebbles::None => {}
            Pebbles::Thrown(apart, size) => {
                pebbles(face, (apart, size), (&depth, &free), rng, &mut heap.stone);
            }
            Pebbles::Coursed => coursed(face, (&depth, &free), rng, &mut heap.stone),
        }
    }
}

/// The sheet of a face: its mortar.
fn sheet(
    face: &Face,
    regions: &[Region],
    (apart, surface): (f32, Surface),
    (depth, tint): (&dyn Fn(Vec2) -> f32, &dyn Fn(Vec2) -> Tint),
    mesh: &mut MeshBuffer,
) {
    let (points, indices) = fine_triangles(regions, apart);
    let tile = surface.tile_metres();
    let along = face.right() * face.sign();
    let made: Vec<u32> = points
        .iter()
        .map(|&at| {
            let step = 0.05;
            let slope = |way: Vec2| (depth(at + way * step) - depth(at - way * step)) / step * 0.5;
            let normal = face.normal() - along * slope(Vec2::X) - Vec3::Y * slope(Vec2::Y);
            mesh.vertex_along(
                face.at(at.x, at.y, depth(at)),
                (normal, face.right()),
                Vec2::new(at.x * face.sign(), -at.y) / tile,
                tint(at),
            )
        })
        .collect();
    for third in indices.as_chunks::<3>().0 {
        let [a, b, c] = face.wound(third.map(|at| at as usize)).map(|at| made[at]);
        mesh.face(a, b, c);
    }
}

/// The pebbles in the mortar, in uneven layers.
fn pebbles(
    face: &Face,
    (apart, size): (Vec2, f32),
    (depth, free): (&dyn Fn(Vec2) -> f32, &dyn Fn(Vec2, f32) -> bool),
    rng: &mut DetRng,
    mesh: &mut MeshBuffer,
) {
    let points = face.mass.outline.iter();
    let (low, high) = points.fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(low, high), point| (low.min(*point), high.max(*point)),
    );
    let mut y = low.y + apart.y * 0.5;
    while y < high.y {
        let mut x = low.x + apart.x * rng.unit();
        while x < high.x {
            // Some are flat and long, some nearly round; here and there a
            // great one, and here and there one that fell out.
            let great = if rng.unit() < 0.08 { 1.5 } else { 1.0 };
            let long = rng.range(0.06, 0.115) * size * great;
            let at = Vec2::new(x, y + rng.range(-0.38, 0.38) * apart.y);
            let gone = rng.unit() < 0.09;
            if !gone && free(at, long) {
                let spot = Spot {
                    at: face.at(at.x, at.y, depth(at) + rng.range(-0.022, 0.024) * size),
                    up: Vec3::Y,
                    out: face.normal(),
                };
                let light = face.plain(at.x, at.y).light;
                let tall = long * rng.range(0.44, 0.74);
                pebble(spot, ((long, tall), light), rng, mesh);
            }
            x += (long * 1.85 + rng.range(0.0, 0.03)).max(apart.x * 0.8);
        }
        y += apart.y * rng.range(0.85, 1.15);
    }
}

/// Stones laid by courses: each course as high as the stones there were, each
/// stone as long as it happened to be, the next one against it.
fn coursed(
    face: &Face,
    (depth, free): (&dyn Fn(Vec2) -> f32, &dyn Fn(Vec2, f32) -> bool),
    rng: &mut DetRng,
    mesh: &mut MeshBuffer,
) {
    /// How high a course is, and how much longer than high a stone.
    const HIGH: (f32, f32) = (0.085, 0.14);
    const LONG: (f32, f32) = (1.1, 2.5);
    let points = face.mass.outline.iter();
    let (low, high) = points.fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(low, high), point| (low.min(*point), high.max(*point)),
    );
    let mut foot = low.y;
    while foot < high.y {
        let course = rng.range(HIGH.0, HIGH.1);
        let mut x = low.x - rng.unit() * 0.2;
        while x < high.x {
            let tall = course * 0.5 * rng.range(0.95, 1.18);
            let long = tall * rng.range(LONG.0, LONG.1);
            let wave = noise(face.seed ^ 0x43, Vec3::new(x, foot, 3.0), 1.3) - 0.5;
            let at = Vec2::new(x + long, foot + course * 0.5 + wave * 0.05);
            if rng.unit() > 0.03 && free(at, long) {
                let spot = Spot {
                    at: face.at(at.x, at.y, depth(at) + rng.range(-0.012, 0.014)),
                    up: Vec3::Y,
                    out: face.normal(),
                };
                let light = face.plain(at.x, at.y).light;
                pebble(spot, ((long, tall), light), rng, mesh);
            }
            x += long * 1.92 + rng.range(-0.004, 0.014);
        }
        foot += course;
    }
}

/// One pebble, half in the mortar: a low dome of six sides; only a great one
/// has a brow.
fn pebble(
    spot: Spot,
    ((long, tall), seen): ((f32, f32), f32),
    rng: &mut DetRng,
    mesh: &mut MeshBuffer,
) {
    const SIDES: usize = 6;
    let thick = tall * rng.range(0.85, 1.4);
    let kind = PEBBLES[rng.below(PEBBLES.len() as u32) as usize];
    let light = rng.range(0.78, 1.25) * seen.min(1.3);
    let warm = rng.range(0.9, 1.1);
    let tint = toned(kind, Shade { light, warm });
    let (sin, cos) = sin_cos(rng.range(-0.4, 0.4));
    let right = spot.up.cross(spot.out).normalize_or(Vec3::X);
    let tile = Surface::Worn.tile_metres();
    let from = Vec2::new(rng.unit(), rng.unit());
    let start = rng.unit();
    let mut ring = |share: f32, out: f32, light: f32| -> [u32; SIDES] {
        std::array::from_fn(|side| {
            let turn = (side as f32 + start) / SIDES as f32 * TAU;
            let (up, aside) = sin_cos(turn);
            let uneven = rng.range(0.86, 1.1);
            let flat = Vec2::new(aside * long, up * tall) * share * uneven;
            let round = right * (aside * cos - up * sin) + spot.up * (aside * sin + up * cos);
            let flat = Vec2::new(flat.x * cos - flat.y * sin, flat.x * sin + flat.y * cos);
            // What looks down is in its own shade.
            let light = light * (1.0 + 0.16 * up);
            mesh.vertex_along(
                spot.at + right * flat.x + spot.up * flat.y + spot.out * out,
                (round * share + spot.out * (1.15 - share), right),
                from + flat / tile,
                shade(tint, light),
            )
        })
    };
    if long < SMALL {
        // Four thirds: what makes it round is its light.
        let rim = ring(1.0, thick * 0.35, 0.86);
        for corner in 1..SIDES - 1 {
            mesh.face(rim[0], rim[corner], rim[corner + 1]);
        }
        return;
    }
    let foot = ring(1.0, -0.03, 0.6);
    let brow = (long > GREAT).then(|| ring(0.64, thick * 0.7, 0.98));
    let top = mesh.vertex_along(
        spot.at + spot.out * thick,
        (spot.out, right),
        from,
        shade(tint, 1.08),
    );
    for side in 0..SIDES {
        let next = (side + 1) % SIDES;
        let Some(brow) = brow else {
            mesh.face(foot[side], foot[next], top);
            continue;
        };
        mesh.face(foot[side], foot[next], brow[next]);
        mesh.face(foot[side], brow[next], brow[side]);
        mesh.face(brow[side], brow[next], top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_core_is_always_inside_the_outline_it_had() {
        let outline = [(0.0, 0.0), (2.0, 0.0), (2.0, 3.0), (0.0, 2.5)]
            .map(Vec2::from)
            .to_vec();
        let line = ragged(&outline);
        assert!(line.len() > outline.len() * 8);
        let within = |point: &Vec2| {
            let spans = across(&outline, point.y.clamp(1e-3, 2.999));
            spans
                .iter()
                .any(|(from, to)| (from - 0.05..=to + 0.05).contains(&point.x))
        };
        assert!(
            line.iter()
                .filter(|point| point.y > 0.1 && point.y < 2.4)
                .all(within)
        );
        assert_eq!(line, ragged(&outline), "always the same");
    }

    #[test]
    fn a_pebble_looks_out_whichever_way_its_wall_does() {
        for (up, out) in [
            (Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::NEG_Z),
            (Vec3::X, Vec3::Y),
        ] {
            let right = up.cross(out);
            assert!(right.cross(up).dot(out) > 0.99, "{up} {out}");
        }
    }
}
