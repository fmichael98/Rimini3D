//! What crowns the works of a castle: masonry the weather cut flat, a
//! terrace behind its parapet, the loggia of a tower under its low roof, the
//! gallery of the gate on corbels and arches.

use core::f32::consts::PI;

use glam::{Vec2, Vec3};
use rimini_domain::castle::{Corbelled, Crown, Loggia, Side, Work};
use rimini_domain::math::{sin_cos, to_world};
use rimini_domain::rng::DetRng;

use super::openings::{Corbel, corbel};
use super::{BRICK, PATCH, Site, before, colours, laid, laid_quad, level, region, roof, weathered};
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, shade};
use crate::plan::{difference, fine_triangles, triangles};

/// Moss and dust on what lies open to the rain, over the colour of bricks.
const MOSS: Tint = [0.72, 0.86, 0.66, 1.0];
/// The timber under the roof of a loggia, out of the light.
pub(super) const TIMBER: Tint = [0.13, 0.085, 0.06, 1.0];
/// How deep under its parapet the floor of a loggia is.
const DEEP: f32 = 1.0;
/// How thick its parapet is.
const PARAPET: f32 = 0.55;
/// The beam under the roof and the posts that carry it: how high, how thick.
const BEAM: (f32, f32) = (0.24, 0.2);
/// The rail from one pier to the next: how far under their tops, how thick.
const RAIL: (f32, f32) = (0.3, 0.07);
/// The wall behind the corbels is darker the higher it is: how far it stands
/// before the wall below it, and from which share of the way up it is how
/// dark.
const RECESS: (f32, [(f32, f32); 3]) = (0.02, [(0.1, 0.78), (0.4, 0.56), (0.7, 0.36)]);
/// Straight pieces an arch between two corbels is made of.
const PIECES: usize = 8;

fn mossy(colour: Tint) -> Tint {
    [
        colour[0] * MOSS[0],
        colour[1] * MOSS[1],
        colour[2] * MOSS[2],
        colour[3],
    ]
}

/// Builds what is over the walls of a work.
pub(super) fn crown(site: &Site, work: &Work, chunk: &mut Chunk) {
    let spec = work.measures();
    match spec.crown {
        Crown::Covered => {}
        Crown::Bare => {
            let ring: Vec<Vec3> = spec
                .plan
                .iter()
                .zip(&spec.tops)
                .map(|(at, top)| to_world(*at, *top))
                .collect();
            let colour = mossy(shade(colours(work).0, 0.9));
            capped(site, &spec.plan, &ring, colour, chunk.surface(BRICK));
        }
        Crown::Terrace { floor, thick } => terrace(site, work, floor, thick, chunk),
        Crown::Loggia(made) => loggia(site, work, &made, chunk),
        Crown::Corbelled(made) => corbelled(site, work, &made, chunk),
    }
}

/// A top over an outline, each corner at its height.
fn capped(site: &Site, plan: &[Vec2], ring: &[Vec3], colour: Tint, mesh: &mut MeshBuffer) {
    let outline: Vec<(f32, f32)> = plan.iter().map(|at| (at.x, at.y)).collect();
    let (points, indices) = triangles(&[region(&outline)]);
    // The cutting moves a corner by a hair: it is the nearest one.
    let lifted = |point: Vec2| {
        let near = plan.iter().zip(ring).min_by(|(a, _), (b, _)| {
            a.distance_squared(point)
                .total_cmp(&b.distance_squared(point))
        });
        near.map(|(_, at)| *at)
    };
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| {
            points
                .get(corner[index] as usize)
                .and_then(|at| lifted(*at))
        });
        if let [Some(a), Some(b), Some(c)] = corners {
            laid(mesh, site.seed, [a, b, c], Vec3::Y, colour);
        }
    }
}

/// The top and the inner faces of a wall that runs along an outline: from
/// `floor` up to the tops, `thick` metres of it.
fn parapet(
    site: &Site,
    (outer, inner): (&[Vec2], &[Vec2]),
    tops: &dyn Fn(usize) -> f32,
    floor: f32,
    colour: Tint,
    mesh: &mut MeshBuffer,
) {
    let count = outer.len();
    for index in 0..count {
        let next = (index + 1) % count;
        let (here, there) = (tops(index), tops(next));
        let top = [
            to_world(outer[index], here),
            to_world(outer[next], there),
            to_world(inner[next], there),
            to_world(inner[index], here),
        ];
        laid_quad(mesh, site.seed, top, Vec3::Y, mossy(colour));
        let inside = [
            to_world(inner[index], floor),
            to_world(inner[next], floor),
            to_world(inner[next], there),
            to_world(inner[index], here),
        ];
        let inwards = to_world((inner[next] - inner[index]).perp(), 0.0);
        laid_quad(mesh, site.seed, inside, inwards, colour);
    }
}

/// A flat floor over an outline.
fn floor(plan: &[Vec2], height: f32, surface: Surface, colour: Tint, chunk: &mut Chunk) {
    let outline: Vec<(f32, f32)> = plan.iter().map(|at| (at.x, at.y)).collect();
    let (points, indices) = triangles(&[region(&outline)]);
    let mesh = chunk.surface(surface);
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        if let [Some(a), Some(b), Some(c)] = corners {
            let corners = [a, b, c].map(|at| to_world(at, height));
            crate::monuments::facing(
                mesh,
                corners,
                Vec3::Y,
                Vec3::X,
                surface.tile_metres(),
                colour,
            );
        }
    }
}

/// A terrace: its floor of bricks behind the parapet.
fn terrace(site: &Site, work: &Work, height: f32, thick: f32, chunk: &mut Chunk) {
    let spec = work.measures();
    let inner = work.grown(-thick);
    let colour = colours(work).0;
    let tops = |index: usize| spec.tops[index];
    let mesh = chunk.surface(BRICK);
    parapet(site, (&spec.plan, &inner), &tops, height, colour, mesh);
    floor(&inner, height, BRICK, shade(colour, 1.05), chunk);
}

/// The loggia of a tower: the wall slopes in where the battlements were, a
/// parapet with four piers at its corners, the roof on them.
fn loggia(site: &Site, work: &Work, made: &Loggia, chunk: &mut Chunk) {
    let spec = work.measures();
    let (outer, inner) = (work.grown(-made.back), work.grown(-made.back - PARAPET));
    let colour = colours(work).0;
    let count = spec.plan.len();
    let mesh = chunk.surface(BRICK);
    for (index, side) in work.sides().enumerate() {
        let next = (index + 1) % count;
        // Between the wall and the parapet the top slopes, under moss.
        let slope = [
            to_world(spec.plan[index], spec.tops[index]),
            to_world(spec.plan[next], spec.tops[next]),
            to_world(outer[next], made.foot),
            to_world(outer[index], made.foot),
        ];
        let toward = Vec3::Y + level(side.out) * 0.2;
        laid_quad(mesh, site.seed, slope, toward, mossy(colour));
        if made.sill > made.foot + 0.02 {
            let front = [
                to_world(outer[index], made.foot),
                to_world(outer[next], made.foot),
                to_world(outer[next], made.sill),
                to_world(outer[index], made.sill),
            ];
            laid_quad(mesh, site.seed, front, level(side.out), shade(colour, 0.95));
        }
        worn(site, (outer[index], outer[next]), made, colour, mesh);
    }
    let low = made.sill - DEEP;
    parapet(site, (&outer, &inner), &|_| made.sill, low, colour, mesh);
    floor(&inner, low, BRICK, shade(colour, 0.5), chunk);
    piers(site, &outer, made, colour, chunk);
    let under = roof::underside(work, made, made.over + made.back + BEAM.1 + 0.1);
    timber(&outer, made, under, chunk);
    roof::hipped(work, made, chunk);
}

/// What is left of the battlements between the piers: a line of masonry
/// eaten by the weather, lower in the middle.
fn worn(site: &Site, (from, to): (Vec2, Vec2), made: &Loggia, colour: Tint, mesh: &mut MeshBuffer) {
    // Where the parapet was built new, nothing is left on it.
    if made.sill > made.foot + 0.3 {
        return;
    }
    let length = from.distance(to);
    let along = (to - from).normalize_or(Vec2::X);
    let mut rng = DetRng::new(site.seed ^ u64::from(from.x.to_bits()) ^ 0x3E);
    let (mut x, end) = (made.pier + 0.1, length - made.pier - 0.1);
    while x < end {
        let long = rng.range(0.4, 0.95).min(end - x);
        let middle = ((x + long * 0.5) / length - 0.5).abs();
        let high = (0.1 + middle * 0.7) * rng.range(0.6, 1.25);
        let base = from + along * (x + long * 0.5) + along.perp() * (PARAPET * 0.55);
        let size = Vec3::new(long, high, PARAPET * rng.range(0.6, 0.95));
        let base = to_world(base, made.sill - 0.02);
        let tone = weathered(site.seed, base, shade(colour, rng.range(0.95, 1.25)));
        mesh.block(base, level(along), size, BRICK.tile_metres(), tone);
        x += long;
    }
}

/// The piers at the corners.
fn piers(site: &Site, outer: &[Vec2], made: &Loggia, colour: Tint, chunk: &mut Chunk) {
    let count = outer.len();
    for index in 0..count {
        let (here, next) = (outer[index], outer[(index + 1) % count]);
        let before = outer[(index + count - 1) % count];
        let along = (next - here).normalize_or(Vec2::X);
        let back = (before - here).normalize_or(Vec2::Y);
        let half = made.pier * 0.5;
        // A hand behind the parapet, or their faces would fight.
        let base = to_world(here + (along + back) * (half + 0.012), made.sill - 0.05);
        let size = Vec3::new(made.pier, made.beam - made.sill + 0.05, made.pier);
        let tone = weathered(site.seed, base, shade(colour, 1.04));
        chunk
            .surface(BRICK)
            .block(base, level(along), size, BRICK.tile_metres(), tone);
    }
}

/// What carries the roof: a post on each pier up to the beam right under it,
/// ties from side to side, a rail between the piers. `under` is how high the
/// underside of the roof is over the beam: it lies on it, without a gap.
fn timber(outer: &[Vec2], made: &Loggia, under: f32, chunk: &mut Chunk) {
    let (count, tile) = (outer.len(), Surface::Wood.tile_metres());
    let wood = chunk.surface(Surface::Wood);
    let foot = (under - BEAM.0).max(made.beam);
    for index in 0..count {
        let (here, next) = (outer[index], outer[(index + 1) % count]);
        let before = outer[(index + count - 1) % count];
        let along = (next - here).normalize_or(Vec2::X);
        let back = (before - here).normalize_or(Vec2::Y);
        let inside = BEAM.1 * 0.5 + 0.1;
        let post = here + (along + back) * inside;
        let size = Vec3::new(BEAM.1, foot - made.beam + 0.04, BEAM.1);
        wood.slab(
            to_world(post, made.beam - 0.02),
            level(along),
            size,
            tile,
            TIMBER,
        );
        let middle = here.midpoint(next) + along.perp() * inside;
        let long = here.distance(next) - 0.2;
        let beam = Vec3::new(long, under - foot, BEAM.1);
        wood.slab(to_world(middle, foot), level(along), beam, tile, TIMBER);
        let rail = Vec3::new(long - made.pier * 2.0, RAIL.1, RAIL.1);
        let at = to_world(middle, made.beam - RAIL.0);
        wood.slab(at, level(along), rail, tile, shade(TIMBER, 1.5));
    }
    let [a, b, c, d] = outer[..] else { return };
    for share in [0.3, 0.7] {
        for (from, to) in [
            (a.lerp(b, share), d.lerp(c, share)),
            (b.lerp(c, share), a.lerp(d, share)),
        ] {
            let size = Vec3::new(from.distance(to) - 0.3, BEAM.0 * 0.8, BEAM.1 * 0.8);
            let at = to_world(from.midpoint(to), foot + 0.02);
            wood.slab(at, level(to - from), size, tile, shade(TIMBER, 0.8));
        }
    }
}

/// Where the arches of a corbelled side are: the middle of each.
fn arches(length: f32, made: &Corbelled) -> Vec<f32> {
    let whole = length + made.out * 2.0;
    let count = ((whole - (made.arches.0 - made.arches.1)) / made.arches.0)
        .round()
        .max(1.0) as usize;
    (0..count)
        .map(|arch| length * 0.5 + (arch as f32 - (count as f32 - 1.0) * 0.5) * made.arches.0)
        .collect()
}

/// The top of the gate: corbels, the arches between them, the wall they
/// carry, and the two merlons under their caps.
fn corbelled(site: &Site, work: &Work, made: &Corbelled, chunk: &mut Chunk) {
    let colour = colours(work).0;
    let top = work
        .measures()
        .tops
        .iter()
        .copied()
        .fold(f32::MAX, f32::min);
    let mesh = chunk.surface(BRICK);
    let half = made.arches.1 * 0.5;
    for side in work.sides() {
        let middles = arches(side.length, made);
        // Between two arches a corbel; at the corners half of one.
        let mut left = (0.0, made.out);
        for middle in middles.iter().map(Some).chain([None]) {
            let (right, lean) = middle.map_or((side.length, made.out), |at| (at - half, 0.0));
            let made = Corbel {
                x: (left.0, right),
                y: (made.foot, made.springing),
                top: made.springing,
                out: made.out,
                lean: (left.1, lean),
            };
            corbel(site.seed, &side, &made, colour, mesh);
            if let Some(at) = middle {
                left = (at + half, 0.0);
            }
        }
        carried(site, &side, (made, top), &middles, colour, mesh);
    }
    merlons(site, work, made, top, mossy(shade(colour, 0.85)), mesh);
}

/// The wall on the arches of one side, and the undersides of the arches.
fn carried(
    site: &Site,
    side: &Side,
    (made, top): (&Corbelled, f32),
    middles: &[f32],
    colour: Tint,
    mesh: &mut MeshBuffer,
) {
    let half = made.arches.1 * 0.5;
    let toward = level(side.out);
    let arc = |middle: f32| -> Vec<(f32, f32)> {
        (0..=PIECES)
            .map(|piece| {
                let (sin, cos) = sin_cos(piece as f32 * PI / PIECES as f32);
                (middle + half * cos, made.springing + half * sin)
            })
            .collect()
    };
    let holes: Vec<_> = middles
        .iter()
        .map(|middle| {
            // A hair under the edge, so that nothing of it is left.
            let mut around = arc(*middle);
            around.push((middle - half, made.springing - 0.05));
            around.push((middle + half, made.springing - 0.05));
            region(&around)
        })
        .collect();
    let whole = [
        (-made.out, made.springing),
        (side.length + made.out, made.springing),
        (side.length + made.out, top),
        (-made.out, top),
    ];
    let (points, indices) = fine_triangles(&difference(&[region(&whole)], &holes), PATCH);
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
        if let [Some(a), Some(b), Some(c)] = corners {
            let corners = [a, b, c].map(|at| before(side, (at.x, at.y), made.out));
            laid(mesh, site.seed, corners, toward, colour);
        }
    }
    let shadow = shade(colour, 0.62);
    // Behind the corbels hardly any sky is seen: from the square the
    // recesses are the darkest thing of the gate.
    for middle in middles {
        let up = |share: f32| made.foot + (made.springing - made.foot) * share;
        let (left, right) = (middle - half, middle + half);
        for (band, (from, dark)) in RECESS.1.iter().enumerate() {
            let around = if let Some((to, _)) = RECESS.1.get(band + 1) {
                vec![
                    (left, up(*from)),
                    (right, up(*from)),
                    (right, up(*to)),
                    (left, up(*to)),
                ]
            } else {
                let mut head = arc(*middle);
                head.extend([(left, up(*from)), (right, up(*from))]);
                head
            };
            let (points, indices) = triangles(&[region(&around)]);
            for corner in indices.as_chunks::<3>().0 {
                let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
                if let [Some(a), Some(b), Some(c)] = corners {
                    let corners = [a, b, c].map(|at| before(side, (at.x, at.y), RECESS.0));
                    laid(mesh, site.seed, corners, toward, shade(colour, *dark));
                }
            }
        }
    }
    for middle in middles {
        let centre = before(side, (*middle, made.springing), made.out * 0.5);
        for pair in arc(*middle).windows(2) {
            let corners = [
                before(side, pair[0], made.out),
                before(side, pair[1], made.out),
                before(side, pair[1], 0.0),
                before(side, pair[0], 0.0),
            ];
            let inwards = centre - (corners[0] + corners[2]) * 0.5;
            laid_quad(mesh, site.seed, corners, inwards, shadow);
        }
    }
}

/// The two merlons of the gate: each slopes to its tip from the front, from
/// the back and from its end, and is cut upright at the gap between them.
fn merlons(
    site: &Site,
    work: &Work,
    made: &Corbelled,
    top: f32,
    colour: Tint,
    mesh: &mut MeshBuffer,
) {
    let mut sides = work.sides();
    let (Some(front), Some(end)) = (sides.next(), sides.next()) else {
        return;
    };
    let deep = end.length;
    let slope = made.slope.min(deep * 0.5 + made.out - 0.05);
    let at = |x: f32, inwards: f32, y: f32| before(&front, (x, y), -inwards);
    let (near, far) = (-made.out, deep + made.out);
    let sill = top + 0.06;
    let ends = [
        (-made.out, made.gap.0, -1.0),
        (front.length + made.out, made.gap.1, 1.0),
    ];
    for (outer, inner, hand) in ends {
        let tip = outer - hand * slope;
        let low = [
            at(outer, near, top),
            at(inner, near, top),
            at(inner, far, top),
            at(outer, far, top),
        ];
        let high = [
            at(tip, near + slope, made.tip),
            at(inner, near + slope, made.tip),
            at(inner, far - slope, made.tip),
            at(tip, far - slope, made.tip),
        ];
        let (out, along) = (level(front.out), level(front.along) * hand);
        let faces = [
            ([low[0], low[1], high[1], high[0]], Vec3::Y + out),
            ([low[1], low[2], high[2], high[1]], -along),
            ([low[2], low[3], high[3], high[2]], Vec3::Y - out),
            ([low[3], low[0], high[0], high[3]], Vec3::Y + along),
            (high, Vec3::Y),
        ];
        for (corners, toward) in faces {
            laid_quad(mesh, site.seed, corners, toward, colour);
        }
    }
    // The floor of the gap, and its two low faces.
    let (left, right) = made.gap;
    let floor = [
        at(left, near + 0.2, sill),
        at(right, near + 0.2, sill),
        at(right, far - 0.2, sill),
        at(left, far - 0.2, sill),
    ];
    laid_quad(mesh, site.seed, floor, Vec3::Y, colour);
    for (inwards, hand) in [(near, 1.0), (far, -1.0)] {
        let edge = inwards + 0.2 * hand;
        let corners = [
            at(left, inwards, top),
            at(right, inwards, top),
            at(right, edge, sill),
            at(left, edge, sill),
        ];
        laid_quad(
            mesh,
            site.seed,
            corners,
            level(front.out) * hand + Vec3::Y * 0.1,
            colour,
        );
    }
}
