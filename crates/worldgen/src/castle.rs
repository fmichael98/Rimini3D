//! A castle built as it was measured (`rimini_domain::castle`): work by
//! work, its scarps, belts and walls with what is in them, what crowns each,
//! the ways through, the roofs, and where something was torn off.
//!
//! Heights are above the sea, as they were measured: whoever puts it in the
//! world lifts it only where nobody surveyed the ground.

mod crown;
mod openings;
mod roof;
mod way;

use glam::{Vec2, Vec3};
use rimini_domain::castle::{Castle, Feature, Side, Skin, Tear, Work};
use rimini_domain::city::Colour;
use rimini_domain::math::to_world;
use rimini_domain::rng::DetRng;
use rimini_materials::MIXED;

use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, World, shade, tint};
use crate::patina::noise::noise;
use crate::plan::{Region, difference, fine_triangles};

/// Bricks that take the colour somebody read on a photograph: those of the
/// walls, and those of the scarps, eaten away.
const BRICK: Surface = Surface::OldBrick;
const WORN: Surface = Surface::WornBrick;
/// How large a face is before it is cut, so that its colour can wander.
const PATCH: f32 = 2.6;
/// The lumps the colour of a wall wanders in, in metres: large ones, where
/// the rain runs or a repair ends, and small ones.
const LUMPS: (f32, f32) = (4.5, 1.3);
/// How much lighter or darker they are.
const WANDER: (f32, f32) = (0.2, 0.12);
/// The belt between scarp and wall: half as high as it is, and how far out.
const BELT: (f32, f32) = (0.085, 0.09);
/// What is inside a wall where its face broke off, against its face.
const INSIDE: f32 = 0.82;
/// Nothing but dark behind an opening.
const DARK: Tint = [0.012, 0.011, 0.011, 1.0];
/// The courses the bricks stick out in where a wall was torn off.
const COURSE: f32 = 0.21;

/// Where one builds: the castle, and what its unevenness is drawn from.
struct Site<'a> {
    castle: &'a Castle,
    seed: u64,
}

/// The colour of bricks at a place: the one somebody read, lighter and
/// darker in patches.
fn weathered(seed: u64, at: Vec3, colour: Tint) -> Tint {
    let (large, small) = (
        noise(seed, at, LUMPS.0) - 0.5,
        noise(seed ^ 0x5151, at, LUMPS.1) - 0.5,
    );
    shade(colour, 1.0 + 2.0 * (large * WANDER.0 + small * WANDER.1))
}

/// A triangle of brickwork seen from the side `toward` points to, its
/// courses level, each corner with the colour of its place.
fn laid(mesh: &mut MeshBuffer, seed: u64, mut corners: [Vec3; 3], toward: Vec3, colour: Tint) {
    let mut normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    if normal.dot(toward) < 0.0 {
        corners.swap(1, 2);
        normal = -normal;
    }
    let Some(normal) = normal.try_normalize() else {
        return;
    };
    let along = Vec3::Y.cross(normal).try_normalize().unwrap_or(Vec3::X);
    let down = along.cross(normal);
    let tile = BRICK.tile_metres();
    let uvs = corners.map(|corner| Vec2::new(corner.dot(along), corner.dot(down)) / tile);
    mesh.triangle_tinted(corners, uvs, corners.map(|at| weathered(seed, at, colour)));
}

/// The same for a flat face with four corners, in order.
fn laid_quad(mesh: &mut MeshBuffer, seed: u64, corners: [Vec3; 4], toward: Vec3, colour: Tint) {
    let [a, b, c, d] = corners;
    laid(mesh, seed, [a, b, c], toward, colour);
    laid(mesh, seed, [a, c, d], toward, colour);
}

/// A direction of the plan in the world.
fn level(direction: Vec2) -> Vec3 {
    to_world(direction, 0.0)
}

/// A point on the face of a side: across, up, and so far out of the face.
fn on(side: &Side, (x, y): (f32, f32), proud: f32) -> Vec3 {
    to_world(side.at(x, y) + side.out * proud, y)
}

/// A point so far out of the upright wall of a side, whatever its scarp.
fn before(side: &Side, (x, y): (f32, f32), out: f32) -> Vec3 {
    to_world(side.from + side.along * x + side.out * out, y)
}

/// An outline on a side, corners across and up, as a region.
fn region(outline: &[(f32, f32)]) -> Region {
    vec![outline.iter().map(|&(x, y)| [x, y]).collect()]
}

/// A colour read on a wall of bricks, for bricks that are as different as
/// these: their sheet is half as light as white.
fn bricks(colour: Colour) -> Tint {
    shade(tint(colour), 1.0 / MIXED)
}

/// The colours of the bricks of a work, over the belt and under it.
fn colours(work: &Work) -> (Tint, Tint) {
    match work.measures().skin {
        Skin::Brick(wall, scarp) => (bricks(wall), bricks(scarp)),
        Skin::Glazed(wall, _) => (bricks(wall), bricks(wall)),
        Skin::Plaster(wall) => (tint(wall), tint(wall)),
    }
}

/// One side of a work: its wall and its scarp, open at the holes.
fn face(site: &Site, work: &Work, side: &Side, holes: &[Vec<(f32, f32)>], chunk: &mut Chunk) {
    let foot = work.measures().foot;
    let (wall, scarp) = colours(work);
    let surface = match work.measures().skin {
        Skin::Plaster(_) => Surface::Plaster,
        Skin::Brick(..) | Skin::Glazed(..) => BRICK,
    };
    let (long, belt) = (side.length, side.belt);
    let upper = [
        (0.0, belt),
        (long, belt),
        (long, side.tops.1),
        (0.0, side.tops.0),
    ];
    let lower = [
        (-side.flare.0, foot),
        (long + side.flare.1, foot),
        (long, belt),
        (0.0, belt),
    ];
    let cut: Vec<Region> = holes.iter().map(|hole| region(hole)).collect();
    let toward = level(side.out);
    let mut pieces = Vec::new();
    if side.tops.0.max(side.tops.1) > belt + 0.05 {
        pieces.push((upper, wall, surface));
    }
    if belt > foot + 0.05 {
        let eaten = if side.lean > 0.0 { WORN } else { surface };
        pieces.push((lower, if side.lean > 0.0 { scarp } else { wall }, eaten));
    }
    for (outline, colour, surface) in pieces {
        let (points, indices) = fine_triangles(&difference(&[region(&outline)], &cut), PATCH);
        let mesh = chunk.surface(surface);
        for corner in indices.as_chunks::<3>().0 {
            let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
            if let [Some(a), Some(b), Some(c)] = corners {
                let corners = [a, b, c].map(|point| on(side, (point.x, point.y), 0.0));
                laid(mesh, site.seed, corners, toward, colour);
            }
        }
    }
}

/// Where a scarp broke off before the end of its wall: the wall behind it,
/// and the inside of the scarp.
fn broken_end(site: &Site, work: &Work, side: &Side, broken: f32, chunk: &mut Chunk) {
    let foot = work.measures().foot;
    let (long, belt) = (side.length, side.belt);
    let inside = shade(colours(work).1, INSIDE);
    let mesh = chunk.surface(BRICK);
    let end = long - broken;
    let wall = [(end, foot), (long, foot), (long, belt)].map(|at| before(side, at, 0.0));
    laid(mesh, site.seed, wall, level(side.out), inside);
    let torn = [
        before(side, (long, belt), 0.0),
        before(side, (end, foot), 0.0),
        on(side, (end, foot), 0.0),
    ];
    laid(mesh, site.seed, torn, level(side.along), inside);
}

/// The bricks that stick out where a wall was torn off: course by course,
/// each as long as it happened to break. At its foot nothing hangs: there
/// the courses are as long as they go.
fn torn_edge(site: &Site, tear: &Tear, colour: Tint, mesh: &mut MeshBuffer) {
    let mut rng = DetRng::new(site.seed ^ u64::from(tear.from.0.x.to_bits()));
    // Into the ground it goes in one piece, up to the first course one sees.
    let first = (site.castle.ground() + 0.45).clamp(tear.from.1, tear.to.1 - 0.1);
    let courses = ((tear.to.1 - first) / COURSE).ceil().max(1.0);
    let across = tear.towards.perp();
    let mut course = -1.0;
    while course < courses {
        let step = (tear.to.1 - first) / courses;
        let (foot, high) = if course < 0.0 {
            (tear.from.1, first - tear.from.1)
        } else {
            (first + step * course, step)
        };
        if high < 0.01 {
            course += 1.0;
            continue;
        }
        let whole = foot < site.castle.ground() + 1.3;
        let (long, wide) = if whole {
            (tear.size.1, tear.size.0)
        } else {
            (
                tear.size.1 * rng.range(0.35, 1.0),
                tear.size.0 * rng.range(0.65, 1.0),
            )
        };
        // It starts a hand inside what is left of the wall.
        let middle = tear.at((foot + high * 0.5).max(foot + high - step))
            + tear.towards * (long * 0.5 - 0.1)
            + across * (tear.size.0 - wide) * rng.range(-0.5, 0.5);
        let block = Vec3::new(long + 0.2, high, wide);
        let tone = shade(colour, INSIDE * rng.range(0.8, 1.25));
        let base = to_world(middle, foot);
        mesh.slab(
            base,
            level(tear.towards),
            block,
            BRICK.tile_metres(),
            weathered(site.seed, base, tone),
        );
        course += 1.0;
    }
}

/// The belt along the scarp of a side: half a round of bricks.
fn belt(site: &Site, work: &Work, side: &Side, chunk: &mut Chunk) {
    /// Its profile: up from the belt, and out of the wall.
    const ROUND: [(f32, f32); 5] = [
        (-1.0, 0.0),
        (-0.7, 0.75),
        (0.0, 1.0),
        (0.7, 0.75),
        (1.0, 0.0),
    ];
    let colour = shade(colours(work).1, 1.12);
    let mesh = chunk.surface(BRICK);
    for pair in ROUND.windows(2) {
        let edge = |(up, out): (f32, f32)| {
            let (y, out) = (side.belt + up * BELT.0, out * BELT.1);
            // Past the ends, to meet the belt of the next side.
            [-out, side.length + out].map(|x| before(side, (x, y), out))
        };
        let ([a, b], [d, c]) = (edge(pair[0]), edge(pair[1]));
        laid_quad(
            mesh,
            site.seed,
            [a, b, c, d],
            level(side.out) + Vec3::Y * pair[0].0,
            colour,
        );
    }
}

/// A work: its sides with what is in them, and its crown.
fn work(site: &Site, work: &Work, chunk: &mut Chunk) {
    let spec = work.measures();
    if let Skin::Glazed(brick, pitch) = spec.skin {
        openings::glazed(work, bricks(brick), pitch, chunk);
        crown::crown(site, work, chunk);
        return;
    }
    for (number, side) in work.sides().enumerate() {
        let features: Vec<&Feature> = spec
            .features
            .iter()
            .filter(|(at, _)| *at == number)
            .map(|(_, feature)| feature)
            .collect();
        let mut holes: Vec<Vec<(f32, f32)>> = features
            .iter()
            .filter_map(|feature| openings::hole(feature))
            .collect();
        holes.extend(way::hole(site.castle, work, &side));
        face(site, work, &side, &holes, chunk);
        if side.lean > 0.0 {
            belt(site, work, &side, chunk);
        }
        if spec.broken[number] > 0.0 {
            broken_end(site, work, &side, spec.broken[number], chunk);
        }
        for feature in features {
            openings::feature(site, work, &side, feature, chunk);
        }
    }
    crown::crown(site, work, chunk);
}

/// Builds the castle into its chunk.
pub(crate) fn build(castle: &Castle, chunk: &mut Chunk) {
    let site = Site {
        castle,
        seed: castle.id().0,
    };
    for one in castle.works() {
        work(&site, one, chunk);
    }
    way::ways(&site, chunk);
    for slope in castle.roofs() {
        roof::slope(slope, chunk);
    }
    for tear in castle.tears() {
        // As the scarp nearest to it.
        let near = |work: &&Work| {
            let plan = work.measures().plan.iter();
            plan.map(|at| at.distance(tear.from.0))
                .fold(f32::MAX, f32::min)
        };
        let colour = castle
            .works()
            .iter()
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .map_or([0.5, 0.35, 0.25, 1.0], |work| colours(work).1);
        torn_edge(&site, tear, colour, chunk.surface(BRICK));
    }
}

/// What grows out of the joints of the walls, where somebody saw it; the
/// castle itself was lifted by `lifted`.
pub(crate) fn weeds(castle: &Castle, lifted: f32, world: &mut World) {
    for work in castle.works() {
        let sides: Vec<Side> = work.sides().collect();
        for (index, (number, feature)) in work.measures().features.iter().enumerate() {
            let (
                Feature::Weeds {
                    x,
                    y,
                    count,
                    size: largest,
                },
                Some(side),
            ) = (feature, sides.get(*number))
            else {
                continue;
            };
            let place = u64::from(side.from.x.to_bits()) << 32 | u64::from(side.from.y.to_bits());
            let mut rng = DetRng::new(castle.id().0 ^ place ^ index as u64);
            let out = level(side.out);
            for _ in 0..*count {
                let at = (rng.range(x.0, x.1), rng.range(y.0, y.1));
                // Most are small.
                let size = largest * (0.35 + 0.65 * rng.unit() * rng.unit());
                let tall = size * rng.range(0.6, 1.1);
                let seed = rng.range(0.0, 1e9) as u64;
                let at = on(side, at, 0.0) + Vec3::Y * lifted;
                crate::shrubs::on_a_wall(at, out, (size, tall), seed, world);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::castle::example;

    use super::*;

    fn built() -> (Castle, Chunk) {
        let castle = Castle::new(example()).expect("a castle");
        let mut chunk = Chunk::default();
        build(&castle, &mut chunk);
        (castle, chunk)
    }

    /// Whether a triangle of a surface covers a point seen from a side:
    /// where the line from `from` to `to` meets one that faces it.
    fn met(chunk: &Chunk, from: Vec3, to: Vec3) -> Option<(Surface, Vec3)> {
        let way = to - from;
        let mut nearest: Option<(f32, Surface)> = None;
        for (surface, mesh) in chunk.surfaces() {
            for corner in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = corner.map(|index| Vec3::from(mesh.positions[index as usize]));
                let normal = (b - a).cross(c - a);
                let facing = normal.dot(way);
                if facing >= -1e-9 {
                    continue;
                }
                let share = normal.dot(a - from) / facing;
                let at = from + way * share;
                let inside = [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|(p, q)| (*q - *p).cross(at - *p).dot(normal) >= -1e-6);
                if inside
                    && (0.0..=1.0).contains(&share)
                    && nearest.is_none_or(|(known, _)| share < known)
                {
                    nearest = Some((share, surface));
                }
            }
        }
        nearest.map(|(share, surface)| (surface, from + way * share))
    }

    #[test]
    fn weeds_grow_on_the_scarp_where_they_were_seen_and_always_the_same() {
        let mut spec = example();
        let weeds = Feature::Weeds {
            x: (2.0, 7.0),
            y: (1.0, 5.0),
            count: 20,
            size: 0.6,
        };
        spec.works[0].features.push((0, weeds));
        let castle = Castle::new(spec).expect("a castle");
        let grown = |lifted: f32| {
            let mut world = World::default();
            super::weeds(&castle, lifted, &mut world);
            world
        };
        let world = grown(0.0);
        assert_eq!(world, grown(0.0));
        let mut leaves = 0;
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk.surfaces() {
                leaves += mesh.triangle_count();
                for at in &mesh.positions {
                    // The scarp leans out 0.3 for each metre under 6.5.
                    let face = (6.5 - at[1]) * 0.3;
                    let out = at[2] - face;
                    assert!((-0.6..=0.9).contains(&out), "{at:?}");
                    assert!((0.0..=6.0).contains(&at[1]) && (1.0..=8.0).contains(&at[0]));
                }
            }
        }
        assert!((60..4_000).contains(&leaves), "{leaves}");
        assert_eq!(grown(3.0).triangle_count(), world.triangle_count());
    }

    fn seen(chunk: &Chunk, from: (f32, f32, f32), to: (f32, f32, f32)) -> Option<(Surface, Vec3)> {
        let point = |(x, y, up): (f32, f32, f32)| to_world(Vec2::new(x, y), up);
        met(chunk, point(from), point(to))
    }

    #[test]
    fn the_scarp_leans_the_wall_stands_and_the_window_is_dark_behind_its_grate() {
        let (_, chunk) = built();
        let (_, low) = seen(&chunk, (2.0, -9.0, 1.5), (2.0, 4.0, 1.5)).expect("the scarp");
        assert!((low.z - 1.5).abs() < 0.02, "{low}");
        let (surface, high) = seen(&chunk, (2.0, -9.0, 9.0), (2.0, 4.0, 9.0)).expect("the wall");
        assert!(high.z.abs() < 0.02 && surface == BRICK, "{high}");
        let (_, deep) = seen(&chunk, (4.33, -9.0, 9.4), (4.33, 4.0, 9.4)).expect("the window");
        assert!(deep.z < -0.05, "{deep}");
    }

    #[test]
    fn one_sees_through_the_gate_and_not_through_its_walls() {
        let (_, chunk) = built();
        // The hall behind the yard is what one sees.
        let (_, far) = seen(&chunk, (12.5, -3.0, 1.2), (12.5, 9.0, 1.2)).expect("the hall");
        assert!((far.z + 6.0).abs() < 0.02, "{far}");
        let (_, near) = seen(&chunk, (14.8, -3.0, 1.2), (14.8, 9.0, 1.2)).expect("the gate");
        assert!((near.z + 1.0).abs() < 0.1, "{near}");
        // From inside the way its walls and its vault are there.
        let (_, wall) = seen(&chunk, (12.5, 2.5, 1.2), (9.6, 2.5, 1.2)).expect("a side");
        assert!((wall.x - 11.45).abs() < 0.02, "{wall}");
        let (_, vault) = seen(&chunk, (12.5, 2.5, 1.2), (12.5, 2.5, 8.0)).expect("a vault");
        assert!((vault.y - 3.1).abs() < 0.05, "{vault}");
    }

    #[test]
    fn every_work_is_closed_from_above() {
        let (castle, chunk) = built();
        for work in castle.works() {
            let plan = &work.measures().plan;
            let middle = plan.iter().sum::<Vec2>() / plan.len() as f32;
            let top = seen(
                &chunk,
                (middle.x, middle.y, 40.0),
                (middle.x, middle.y, -2.0),
            );
            let (_, at) = top.expect("something on top");
            let lowest = work
                .measures()
                .tops
                .iter()
                .copied()
                .fold(f32::MAX, f32::min);
            assert!(at.y >= lowest - 1.6, "{}: {at}", work.measures().name);
        }
    }

    #[test]
    fn a_wall_torn_off_leaves_its_bricks_and_it_is_always_the_same_castle() {
        let (castle, chunk) = built();
        let tear = &castle.tears()[0];
        let beyond = chunk
            .pieces()
            .flat_map(|(.., mesh)| mesh.positions.iter())
            .filter(|at| at[0] > tear.to.0.x + 0.02)
            .count();
        assert!(beyond > 8, "{beyond}");
        assert_eq!(chunk, built().1);
        assert!(chunk.triangle_count() < 9000, "{}", chunk.triangle_count());
    }
}
