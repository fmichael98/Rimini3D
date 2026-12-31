//! The roofs of a castle: low ones on the loggias of the towers, and the
//! slopes somebody read one by one, each with its thickness and with the
//! timber one sees from below.

use glam::{Vec2, Vec3};
use rimini_domain::castle::{Cover, Loggia, Slope, Work};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;

use super::crown::TIMBER;
use super::region;
use crate::mesh::{Chunk, Surface, Tint, shade};
use crate::monuments::facing;
use crate::plan::triangles;
use crate::roof::tiled;

/// Old tiles gone brown under lichen: read on the picture from the air
/// against the pale paving of the garden, and halfway to the roofs around,
/// which are tinted lighter than they are.
const TILES: Tint = [0.56, 0.47, 0.44, 1.0];
/// A sheet of lead, or of zinc gone grey: dull, nothing is mirrored in it,
/// so it is drawn like a coat of paint.
const SHEET: Tint = [0.16, 0.155, 0.15, 1.0];
const DULL: Surface = Surface::Plaster;
/// How dark the boards under a roof are against its beams: no sun ever gets
/// there, and at night the lamps at the foot of the walls must not light them
/// up like a ceiling.
const UNDER: f32 = 0.45;
/// How thick a roof is at its edge.
const THICK: f32 = 0.14;
/// From one seam of a metal sheet to the next, how wide a seam is, how high.
const SEAM: (f32, f32, f32) = (0.55, 0.05, 0.05);

/// A slope of a roof, seen from above, from below and at its edges.
pub(super) fn slope(slope: &Slope, chunk: &mut Chunk) {
    let corners: Vec<Vec3> = slope
        .corners()
        .iter()
        .map(|(at, height)| to_world(*at, *height))
        .collect();
    let plan: Vec<Vec2> = slope.corners().iter().map(|corner| corner.0).collect();
    laid(&plan, &corners, slope.cover(), chunk);
}

fn laid(plan: &[Vec2], corners: &[Vec3], cover: Cover, chunk: &mut Chunk) {
    let outline: Vec<(f32, f32)> = plan.iter().map(|at| (at.x, at.y)).collect();
    let (points, indices) = triangles(&[region(&outline)]);
    // The cutting moves a corner by a hair: it is the nearest one.
    let lifted = |point: Vec2| {
        let near = plan.iter().zip(corners).min_by(|(a, _), (b, _)| {
            a.distance_squared(point)
                .total_cmp(&b.distance_squared(point))
        });
        near.map(|(_, at)| *at)
    };
    let down = Vec3::Y * THICK;
    for corner in indices.as_chunks::<3>().0 {
        let found = [0, 1, 2].map(|index| {
            points
                .get(corner[index] as usize)
                .and_then(|at| lifted(*at))
        });
        let [Some(a), Some(b), Some(c)] = found else {
            continue;
        };
        match cover {
            Cover::Tiles => tiled(chunk.surface(Surface::RoofTiles), [a, b, c], TILES),
            Cover::Sheet => {
                let mesh = chunk.made_of(DULL, Matter::Iron);
                facing(mesh, [a, b, c], Vec3::Y, Vec3::X, DULL.tile_metres(), SHEET);
            }
        }
        let below = [a - down, b - down, c - down];
        facing(
            chunk.surface(Surface::Wood),
            below,
            -Vec3::Y,
            Vec3::X,
            Surface::Wood.tile_metres(),
            shade(TIMBER, UNDER),
        );
    }
    let edge = match cover {
        Cover::Tiles => shade(TIMBER, 1.6),
        Cover::Sheet => shade(SHEET, 0.7),
    };
    let mesh = chunk.surface(Surface::Wood);
    for (index, &here) in corners.iter().enumerate() {
        let next = corners[(index + 1) % corners.len()];
        let along = next - here;
        // The outline goes counter-clockwise or it does not: the outside is
        // away from the middle.
        let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
        let out = along.cross(Vec3::Y);
        let toward = if out.dot(here - middle) < 0.0 {
            -out
        } else {
            out
        };
        for corner in [[here, next, next - down], [here, next - down, here - down]] {
            facing(
                mesh,
                corner,
                toward,
                along.normalize_or(Vec3::X),
                Surface::Wood.tile_metres(),
                edge,
            );
        }
    }
    if cover == Cover::Sheet {
        seams(corners, chunk);
    }
}

/// The standing seams of a metal sheet: up the slope from its first side to
/// the one across from it.
fn seams(corners: &[Vec3], chunk: &mut Chunk) {
    let [a, b, c, d] = corners[..] else { return };
    let count = (a.distance(b) / SEAM.0).round().max(1.0) as usize;
    let along = (b - a).normalize_or(Vec3::X);
    let mesh = chunk.surface(Surface::Metal);
    for seam in 0..=count {
        let share = seam as f32 / count as f32;
        let (low, high) = (a.lerp(b, share), d.lerp(c, share));
        let (half, up) = (along * (SEAM.1 * 0.5), Vec3::Y * SEAM.2);
        for hand in [-1.0, 1.0] {
            let foot = half * hand;
            for corner in [
                [low + foot, high + foot, high + up],
                [low + foot, high + up, low + up],
            ] {
                let tile = Surface::Metal.tile_metres();
                facing(mesh, corner, along * hand + Vec3::Y, along, tile, SHEET);
            }
        }
    }
}

/// How high the underside of the hipped roof of a loggia is, `inwards`
/// metres in from its edge.
pub(super) fn underside(work: &Work, made: &Loggia, inwards: f32) -> f32 {
    let edge = work.grown(made.over);
    let [a, b, c, d] = edge[..] else {
        return made.eaves - THICK;
    };
    let half = |one: f32, other: f32| (one + other) * 0.25;
    let short = half(a.distance(b), c.distance(d)).min(half(b.distance(c), d.distance(a)));
    let share = (inwards / short.max(0.1)).clamp(0.0, 1.0);
    made.eaves + (made.ridge - made.eaves) * share - THICK
}

/// The low hipped roof on a loggia: its ridge runs along the longer sides.
pub(super) fn hipped(work: &Work, made: &Loggia, chunk: &mut Chunk) {
    let edge = work.grown(made.over);
    let [a, b, c, d] = edge[..] else { return };
    // Turned so that the first side is one of the longer ones.
    let (first, second) = (a.distance(b) + c.distance(d), b.distance(c) + d.distance(a));
    let [a, b, c, d] = if first >= second {
        [a, b, c, d]
    } else {
        [b, c, d, a]
    };
    let (left, right) = (a.midpoint(d), b.midpoint(c));
    let short = (a.distance(d) + b.distance(c)) * 0.25;
    // As steep at its ends as at its sides, with a hand of ridge at least.
    let inset = short.min(left.distance(right) * 0.48);
    let way = (right - left).normalize_or(Vec2::X);
    let (start, end) = (left + way * inset, right - way * inset);
    let (low, high) = (made.eaves, made.ridge);
    let slopes: [Vec<(Vec2, f32)>; 4] = [
        vec![(a, low), (b, low), (end, high), (start, high)],
        vec![(b, low), (c, low), (end, high)],
        vec![(c, low), (d, low), (start, high), (end, high)],
        vec![(d, low), (a, low), (start, high)],
    ];
    for corners in slopes {
        let plan: Vec<Vec2> = corners.iter().map(|corner| corner.0).collect();
        let world: Vec<Vec3> = corners.iter().map(|(at, up)| to_world(*at, *up)).collect();
        laid(&plan, &world, Cover::Tiles, chunk);
    }
}
