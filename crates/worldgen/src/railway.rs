//! What stands on the ground of the railway: the rails of every track, and
//! the platforms.
//!
//! The bed of the tracks is ground (`ground/tracks.rs`). A rail is a head
//! and two sides, six triangles from one bend of the ground to the next (a
//! yard is nearly level: most of them are long).
//!
//! A platform is drawn from the slices one walks on
//! ([`Platform::slices`]), each a trapezoid across its whole width. On the
//! sides where a track runs it has what is seen on those of Rimini: a row
//! of pale slabs along the edge, a yellow line, the pale strip with ribs for
//! who cannot see; and inside, grey slabs.

use glam::{Vec2, Vec3};
use rimini_domain::city::{City, Colour};
use rimini_domain::math::to_world;
use rimini_domain::matter::Matter;
use rimini_domain::railway::{GAUGE, Platform, RAIL, RAIL_HEIGHT, Slice, Track, Use};
use rimini_domain::terrain::Terrain;

use crate::DUG_IN;
use crate::building::WallPlane;
use crate::ground::ASPHALT;
use crate::mesh::{Chunk, MeshBuffer, Surface, Tint, World, tint};
use crate::relief;

/// The head of a rail, polished by the wheels, and its sides, which rust.
const HEAD: Tint = [0.42, 0.41, 0.4, 1.0];
const RUST: Tint = [0.17, 0.11, 0.08, 1.0];

/// From the edge inwards, what lies along the side of a platform where a
/// track runs: how wide each strip is, in metres, and what it is. Measured
/// on the picture of the Region (platforms 4-5 and 6-7, average of forty
/// metres, a decimetre more or less); the colours are those of the picture.
const STRIPS: [(f32, Surface, Colour); 3] = [
    (1.0, Surface::Kerb, Colour([215, 208, 197])),
    (0.15, Surface::Paint, Colour([214, 178, 70])),
    (0.85, Surface::Kerb, Colour([221, 220, 213])),
];
/// Along the way across the tracks: a white line at each side, asphalt between.
const LINE: (f32, Surface, Colour) = (0.15, Surface::Paint, Colour([226, 226, 220]));
/// The slabs in the middle, a shade warmer than sawn stone.
const MIDDLE: Tint = [0.54, 0.534, 0.524, 1.0];
/// The least width of slabs left in the middle: a narrower platform goes
/// without the innermost strips.
const LEAST_MIDDLE: f32 = 1.0;
/// The concrete of the sides of a platform, stained by the tracks.
const SIDE: Tint = [0.3, 0.27, 0.23, 1.0];
/// How far from the ground a rail may be, in metres, to go on straight.
const STIFF: f32 = 0.008;
/// The longest bar drawn in one piece, in metres.
const BAR: f32 = 12.0;
/// And the most it goes up or down in one piece: on a bank it is shorter.
const CLIMB: f32 = 0.12;
/// A track this near an edge of a platform, in metres, runs along it.
const BESIDE: f32 = 3.2;

/// Lays the rails and builds the platforms of a city.
pub(crate) fn railway(city: &City, world: &mut World) {
    for track in city.tracks() {
        rails(city, track, world);
    }
    for platform in city.platforms() {
        for slice in platform.slices(city.terrain()) {
            piece(city, platform, &slice, world);
        }
    }
}

/// The line of a track moved sideways to its left, its corners kept corners.
fn aside(line: &[Vec2], by: f32) -> Vec<Vec2> {
    (0..line.len())
        .map(|index| {
            let before = line[index] - line[index.saturating_sub(1)];
            let after = line[(index + 1).min(line.len() - 1)] - line[index];
            let along =
                (before.normalize_or_zero() + after.normalize_or_zero()).normalize_or_zero();
            line[index] + along.perp() * by
        })
        .collect()
}

/// Where a rail from one point to another has to bend to lie on the ground:
/// the places where the ground does, without those where a straight bar of
/// steel stays within [`STIFF`] of it.
fn bends(terrain: &Terrain, from: Vec2, to: Vec2) -> Vec<Vec2> {
    let ground = relief::along(terrain, from, to);
    let height = |index: usize| terrain.height_at(ground[index]);
    let straight = |first: usize, last: usize| {
        let whole = ground[first].distance(ground[last]).max(1e-3);
        whole <= BAR
            && (first + 1..last).all(|between| {
                let share = ground[first].distance(ground[between]) / whole;
                let bar = height(first) + (height(last) - height(first)) * share;
                (bar - height(between)).abs() <= STIFF
            })
    };
    let mut kept: Vec<Vec2> = ground.first().copied().into_iter().collect();
    let mut first = 0;
    for last in 1..ground.len() {
        if last + 1 == ground.len() || !straight(first, last + 1) {
            let climb = (height(last) - height(first)).abs();
            let pieces = (climb / CLIMB).ceil().max(1.0) as u16;
            kept.extend((1..=pieces).map(|piece| {
                ground[first].lerp(ground[last], f32::from(piece) / f32::from(pieces))
            }));
            first = last;
        }
    }
    kept
}

/// The two rails of a track.
fn rails(city: &City, track: &Track, world: &mut World) {
    let terrain = city.terrain();
    let tile = Surface::Metal.tile_metres();
    let line = track.line().points();
    for side in [-1.0, 1.0] {
        // The middle of its head: half the gauge and half a head from that of the track.
        let rail = aside(line, side * (GAUGE + RAIL) * 0.5);
        for stretch in rail.windows(2) {
            let Some(along) = (stretch[1] - stretch[0]).try_normalize() else {
                continue;
            };
            let out = along.perp() * (RAIL * 0.5);
            for pair in bends(terrain, stretch[0], stretch[1]).windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let feet = (terrain.height_at(a), terrain.height_at(b));
                let heads = (feet.0 + RAIL_HEIGHT, feet.1 + RAIL_HEIGHT);
                let steel = world.chunk_at(a.midpoint(b)).surface(Surface::Metal);
                let head = [
                    to_world(a - out, heads.0),
                    to_world(b - out, heads.1),
                    to_world(b + out, heads.1),
                    to_world(a + out, heads.0),
                ];
                let run = Vec3::new(along.x, 0.0, -along.y);
                steel.quad_mapped(head, run, run.cross(Vec3::Y), tile, HEAD);
                // The right side as it is walked, and the left one backwards.
                for (from, to, feet, heads) in [
                    (a - out, b - out, feet, heads),
                    (b + out, a + out, (feet.1, feet.0), (heads.1, heads.0)),
                ] {
                    let way = (to - from).normalize_or_zero();
                    WallPlane::new(from, way, 0.0).sloped(
                        steel,
                        tile,
                        (0.0, from.distance(to)),
                        feet,
                        heads,
                        RUST,
                    );
                }
            }
        }
    }
}

/// A strip of a slice between two shares of its width, from its right edge
/// (0) to its left one (1), facing up.
fn strip(mesh: &mut MeshBuffer, slice: &Slice, (from, to): (f32, f32), tile: f32, colour: Tint) {
    let at = |end: usize, share: f32| slice.right[end].lerp(slice.left[end], share);
    let Some(along) = (slice.right[1] - slice.right[0])
        .try_normalize()
        .or_else(|| (slice.left[1] - slice.left[0]).try_normalize())
    else {
        return;
    };
    let corners = [
        to_world(at(0, from), slice.heights[0]),
        to_world(at(1, from), slice.heights[1]),
        to_world(at(1, to), slice.heights[1]),
        to_world(at(0, to), slice.heights[0]),
    ];
    let run = Vec3::new(along.x, 0.0, -along.y);
    mesh.quad_mapped(corners, run, run.cross(Vec3::Y), tile, colour);
}

/// Whether a track runs beside a point of the edge of a platform.
fn on_the_tracks(city: &City, at: Vec2) -> bool {
    city.tracks().iter().any(|track| {
        track.line().bounds().grown(BESIDE).contains(at) && track.line().distance_to(at) < BESIDE
    })
}

/// The surface of a slice: along its right side and its left one, where
/// `beside` says so, the strips from the edge inwards; between them, what is
/// in the middle.
fn surface(
    slice: &Slice,
    beside: [bool; 2],
    strips: &[(f32, Surface, Colour)],
    (inside, tone): (Surface, Tint),
    chunk: &mut Chunk,
) {
    let across = |edge: [Vec2; 2]| edge[0].midpoint(edge[1]);
    let width = across(slice.right).distance(across(slice.left)).max(1e-3);
    let sides = beside.iter().filter(|runs| **runs).count().max(1) as f32;
    let mut laid = 0.0;
    for (wide, surface, colour) in strips {
        if laid + wide > (width - LEAST_MIDDLE) / sides {
            break;
        }
        let (near, far) = (laid / width, (laid + wide) / width);
        for share in [
            beside[0].then_some((near, far)),
            beside[1].then_some((1.0 - far, 1.0 - near)),
        ] {
            let Some(share) = share else { continue };
            let tile = surface.tile_metres();
            strip(chunk.surface(*surface), slice, share, tile, tint(*colour));
        }
        laid += wide;
    }
    let taken = beside.map(|runs| if runs { laid / width } else { 0.0 });
    let middle = (taken[0], 1.0 - taken[1]);
    strip(
        chunk.surface(inside),
        slice,
        middle,
        inside.tile_metres(),
        tone,
    );
}

/// One slice of a platform: its surface, its sides, and its end where the
/// platform ends.
fn piece(city: &City, platform: &Platform, slice: &Slice, world: &mut World) {
    let chunk = world.chunk_at(slice.right[0].midpoint(slice.left[1]));
    match platform.used() {
        Use::Platform => {
            let beside = [slice.right, slice.left]
                .map(|edge| on_the_tracks(city, edge[0].midpoint(edge[1])));
            surface(slice, beside, &STRIPS, (Surface::SawnSlabs, MIDDLE), chunk);
        }
        Use::Crossing => {
            let asphalt = (Surface::Asphalt, ASPHALT);
            surface(slice, [true; 2], &[LINE], asphalt, chunk);
        }
    }

    // The sides, down into the ground: right, left, and the ends of the platform.
    let [near, far] = slice.heights;
    let mut faces = vec![
        (slice.right[0], slice.right[1], (near, far)),
        (slice.left[1], slice.left[0], (far, near)),
    ];
    if slice.ends[0] {
        faces.push((slice.left[0], slice.right[0], (near, near)));
    }
    if slice.ends[1] {
        faces.push((slice.right[1], slice.left[1], (far, far)));
    }
    let concrete = chunk.made_of(Surface::Plaster, Matter::Stone);
    let start = platform.outline().bounds().min;
    for (from, to, tops) in faces {
        let Some(way) = (to - from).try_normalize() else {
            continue;
        };
        let foot = |at: Vec2, top: f32| (city.ground(at) - DUG_IN).min(top - DUG_IN);
        WallPlane::new(from, way, (from - start).dot(way)).sloped(
            concrete,
            Surface::Plaster.tile_metres(),
            (0.0, from.distance(to)),
            (foot(from, tops.0), foot(to, tops.1)),
            tops,
            SIDE,
        );
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{CityParts, ElementId};
    use rimini_domain::fixtures;

    use super::*;

    fn points(world: &World, surface: Surface) -> Vec<Vec3> {
        world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces().collect::<Vec<_>>())
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| mesh.positions.iter().map(|point| Vec3::from_array(*point)))
            .collect()
    }

    fn built(parts: CityParts) -> (City, World) {
        let city = City::new(parts).expect("a city");
        let mut world = World::default();
        railway(&city, &mut world);
        (city, world)
    }

    /// A track from west to east, and north of it a platform.
    fn parts(terrain: Terrain) -> CityParts {
        let track = [Vec2::new(-60.0, 300.0), Vec2::new(60.0, 300.0)];
        let drawn = [(-40.0, 301.7), (40.0, 301.7), (40.0, 309.7), (-40.0, 309.7)];
        let platform = Platform::new(
            ElementId(901),
            drawn.map(|(x, y)| Vec2::new(x, y)),
            Some(0.75),
        );
        CityParts {
            tracks: vec![Track::new(ElementId(900), track).expect("a track")],
            platforms: vec![platform.expect("a platform")],
            terrain,
            ..fixtures::district_parts()
        }
    }

    #[test]
    fn a_track_is_two_rails_a_gauge_apart() {
        let (_, world) = built(parts(Terrain::flat()));
        let rails = points(&world, Surface::Metal);
        let mut faces: Vec<f32> = rails.iter().map(|point| -point.z - 300.0).collect();
        faces.sort_by(f32::total_cmp);
        faces.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        let inner = GAUGE * 0.5;
        let wanted = [-inner - RAIL, -inner, inner, inner + RAIL];
        assert_eq!(faces.len(), 4, "{faces:?}");
        assert!(
            faces
                .iter()
                .zip(wanted)
                .all(|(face, at)| (face - at).abs() < 1e-3)
        );
        let head = rails.iter().map(|point| point.y).fold(0.0, f32::max);
        assert!((head - RAIL_HEIGHT).abs() < 1e-5);
        // On flat ground a straight track is one stretch: six triangles a rail.
        assert_eq!(rails.len(), 24);
    }

    #[test]
    fn on_uneven_ground_a_rail_follows_it_and_on_an_even_slope_it_is_one_bar() {
        let lattice = |height: &dyn Fn(f32) -> f32| {
            let heights = (0..41 * 41_u32).map(|index| height((index % 41) as f32 * 10.0 - 200.0));
            Terrain::new(Vec2::new(-200.0, 100.0), 10.0, 41, heights.collect()).expect("ground")
        };
        let (_, slope) = built(parts(lattice(&|x| 2.0 + 0.01 * x)));
        // Of twelve metres at most, cut where the lattice of the ground is.
        let bars = points(&slope, Surface::Metal).len() / 24;
        assert!((10..=14).contains(&bars), "{bars}");
        let (city, waves) = built(parts(lattice(&|x| {
            if (x / 10.0) as i32 % 3 == 0 { 2.3 } else { 2.0 }
        })));
        let rails = points(&waves, Surface::Metal);
        assert!(rails.len() > 150, "{} corners", rails.len());
        for point in rails {
            let over = point.y - city.ground(Vec2::new(point.x, -point.z));
            assert!((-1e-3..=RAIL_HEIGHT + 1e-3).contains(&over), "{over}");
        }
    }

    #[test]
    fn a_platform_has_its_strips_where_the_track_runs_and_slabs_to_the_other_side() {
        let (_, world) = built(parts(Terrain::flat()));
        let across = |surface: Surface| {
            let at = points(&world, surface);
            let ups = at.iter().filter(|point| (point.y - 0.75).abs() < 1e-4);
            let mut lines: Vec<f32> = ups.map(|point| -point.z - 301.7).collect();
            lines.sort_by(f32::total_cmp);
            lines.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
            lines
        };
        let near = |found: Vec<f32>, wanted: &[f32]| {
            assert_eq!(found.len(), wanted.len(), "{found:?}");
            assert!(
                found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-3),
                "{found:?}"
            );
        };
        near(across(Surface::Kerb), &[0.0, 1.0, 1.15, 2.0]);
        near(across(Surface::Paint), &[1.0, 1.15]);
        near(across(Surface::SawnSlabs), &[2.0, 8.0]);
        // Its sides go down into the ground, all around it.
        let sides = points(&world, Surface::Plaster);
        let low = sides
            .iter()
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        assert!((low + DUG_IN).abs() < 1e-5);
        let round = sides.iter().map(|point| point.x.abs()).fold(0.0, f32::max);
        assert!((round - 40.0).abs() < 0.01);
    }
}
