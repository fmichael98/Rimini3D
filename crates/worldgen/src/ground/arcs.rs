//! Squares and streets paved in arcs: which way the arcs face.
//!
//! A row of arcs is laid across the way one goes, crowns forward, and the
//! rows follow each other along it: the cusps draw long lines down a street
//! or down the longer side of a square. Where somebody looked at a square
//! and saw them face another way, or go round a fountain in fans, or mortar
//! in their joints, the city says so bed by bed ([`rimini_domain::bed`]).

use glam::Vec2;
use rimini_domain::bed::Bed;
use rimini_domain::city::City;
use rimini_domain::math::{TAU, sin_cos};
use rimini_domain::rng::DetRng;
use rimini_materials::ARCS_ACROSS;

use super::run::Run;
use super::{Laying, Skin, bounds_of};
use crate::mesh::Surface;
use crate::plan::{Region, intersection, region_of};

/// How arcs run whose crowns point `towards`: on the picture they point up.
pub(super) fn facing(towards: Vec2, origin: Vec2) -> Run {
    Run {
        origin,
        along: -towards.perp(),
        start: 0.0,
    }
}

/// Where a way of laying starts, in metres: every way where it likes, and
/// the same way everywhere from the same place. Two outlines of the same
/// square, laid the same way, are one paving.
fn started(towards: Vec2) -> Vec2 {
    let (x, y) = (towards.x * 512.0, towards.y * 512.0);
    let mut rng = DetRng::new((((x.round() as i64) << 32) ^ (y.round() as i64)) as u64);
    Vec2::new(rng.unit(), rng.unit()) * Surface::Porphyry.tile_metres()
}

/// One of the fans around a place: the wedge it fills out to `reach` and
/// how it runs, its crown on the middle line of the wedge.
fn fan(centre: Vec2, towards: Vec2, half: f32, reach: f32) -> (Region, Run) {
    let (sin, cos) = sin_cos(half);
    // Out to where the circle is inside the wedge even at its middle.
    let far = reach / cos + 1.0;
    let side = |hand: f32| centre + (towards * cos + towards.perp() * (sin * hand)) * far;
    let wedge = vec![
        [centre, side(-1.0), side(1.0)]
            .map(|at| at.to_array())
            .to_vec(),
    ];
    // Any of the arcs of the picture, from any of its rows.
    let start = started(towards);
    let arc = Surface::Porphyry.tile_metres() / f32::from(ARCS_ACROSS);
    let mut run = facing(towards, centre + towards * start.y);
    run.start = arc * ((start.x / arc).floor() + 0.5);
    (wedge, run)
}

/// Paves a square or a street in arcs: the beds somebody described first,
/// each its own way, then the rest along its grain (the longer side of a
/// square, the way a street goes). Wherever there is mortar in the joints
/// the cubes are the same, and only their joints change.
pub(super) fn pave(city: &City, region: &[Region], laying: Laying, skin: &mut Skin) {
    let Some(bounds) = bounds_of(region) else {
        return;
    };
    let within = |part: &Region| intersection(region, std::slice::from_ref(part));
    let mut parts: Vec<(Vec<Region>, Run)> = Vec::new();
    let mut pointed: Vec<Region> = Vec::new();
    for bed in city.beds() {
        if !bed.outline().bounds().overlaps(&bounds) {
            continue;
        }
        let part = within(&region_of(bed.outline(), &[]));
        match *bed {
            Bed::Turned { towards, .. } => {
                parts.push((part, facing(towards, started(towards))));
            }
            Bed::Fans {
                centre,
                count,
                towards,
                ref outline,
            } => {
                let half = TAU * 0.5 / f32::from(count);
                let reach = outline.bounds().size().max_element() * 0.5;
                parts.extend((0..count).map(|index| {
                    let (sin, cos) = sin_cos(half * 2.0 * f32::from(index));
                    let out = towards * cos + towards.perp() * sin;
                    let (wedge, run) = fan(centre, out, half, reach);
                    (intersection(&part, &[wedge]), run)
                }));
            }
            Bed::Pointed { .. } => pointed.extend(part),
            // Of slabs, or of cubes in rows: not arcs.
            Bed::Squares { .. } | Bed::Rounds { .. } => {}
        }
    }
    parts.push((region.to_vec(), facing(laying.grain, started(laying.grain))));
    for (part, run) in parts {
        // The mortar first: the rest is cut around it.
        skin.claim_along(
            &intersection(&part, &pointed),
            Laying {
                surface: Surface::PorphyryPointed,
                ..laying
            },
            &|_| run,
        );
        skin.claim_along(&part, laying, &|_| run);
    }
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{Area, AreaKind, Paving};
    use rimini_domain::fixtures;
    use rimini_domain::shape::Polygon;

    use super::super::waves::straying;
    use super::*;
    use crate::mesh::World;

    /// The triangles of a surface: each corner on the plan and on the
    /// picture, in metres.
    fn laid(world: &World, surface: Surface) -> Vec<[(Vec2, Vec2); 3]> {
        let tile = surface.tile_metres();
        world
            .chunks()
            .flat_map(|(_, chunk)| chunk.surfaces())
            .filter(|(found, _)| *found == surface)
            .flat_map(|(_, mesh)| {
                mesh.indices.as_chunks::<3>().0.iter().map(|corners| {
                    corners.map(|index| {
                        let index = index as usize;
                        let [x, _, z] = mesh.positions[index];
                        (Vec2::new(x, -z), Vec2::from_array(mesh.uvs[index]) * tile)
                    })
                })
            })
            .collect()
    }

    /// Where on the picture one goes for a metre east and a metre north on
    /// the ground.
    fn metre([a, b, c]: [(Vec2, Vec2); 3]) -> [Vec2; 2] {
        let (one, other) = (b.0 - a.0, c.0 - a.0);
        let (to_one, to_other) = (b.1 - a.1, c.1 - a.1);
        let area = one.perp_dot(other);
        [
            (to_one * other.y - to_other * one.y) / area,
            (to_other * one.x - to_one * other.x) / area,
        ]
    }

    /// The invented district with its square laid in arcs, some of it
    /// facing north and some with mortar.
    fn square_in_arcs() -> (City, Polygon) {
        let mut parts = fixtures::district_parts();
        let mut outline = None;
        for area in &mut parts.areas {
            if area.kind() == AreaKind::Square(Paving::Slabs) {
                outline = Some(area.outline().clone());
                *area = Area::new(
                    area.id(),
                    AreaKind::Square(Paving::Porphyry),
                    area.outline().points().to_vec(),
                    Vec::new(),
                    None,
                )
                .expect("a square");
            }
        }
        let outline = outline.expect("the square of the district");
        let middle = outline.bounds().centre();
        let corner = |x: f32, y: f32| middle + Vec2::new(x, y);
        parts.inlays.clear();
        parts.beds = vec![
            Bed::turned(
                [
                    corner(-9.0, -9.0),
                    corner(0.0, -9.0),
                    corner(0.0, 9.0),
                    corner(-9.0, 9.0),
                ],
                Vec2::Y,
            )
            .expect("a bed"),
            Bed::pointed([
                corner(-2.0, 2.0),
                corner(2.0, 2.0),
                corner(2.0, 5.0),
                corner(-2.0, 5.0),
            ])
            .expect("mortar"),
        ];
        (City::new(parts).expect("a city"), outline)
    }

    #[test]
    fn a_cube_is_as_long_as_it_is_wide_on_the_ground_too() {
        let (city, _) = square_in_arcs();
        let mut world = World::default();
        super::super::ground(&city, &mut world);
        let mut seen = 0;
        for surface in [Surface::Porphyry, Surface::PorphyryPointed] {
            for corners in laid(&world, surface) {
                let [a, b, c] = corners.map(|corner| corner.0);
                // The rounding of a sliver says nothing.
                let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
                if (b - a).perp_dot(c - a) < 0.05 * longest {
                    continue;
                }
                seen += 1;
                let [east, north] = metre(corners);
                for metre in [east, north, (east + north) / 2.0_f32.sqrt()] {
                    assert!(
                        (metre.length() - 1.0).abs() < 0.07,
                        "{metre} for a metre at {a}"
                    );
                }
            }
        }
        assert!(seen > 100, "{seen}");
    }

    #[test]
    fn no_cube_is_broken_along_the_side_of_a_triangle() {
        // The square of the district in arcs, on hilly ground: the triangles
        // are as large as the lattice of the terrain lets them be.
        let mut parts = fixtures::hilly_district_parts();
        parts.inlays.clear();
        parts.beds.clear();
        let index = parts
            .areas
            .iter()
            .position(|area| area.kind() == AreaKind::Square(Paving::Slabs))
            .expect("the square");
        let square = parts.areas.remove(index);
        let outline = square.outline().points().to_vec();
        let kind = AreaKind::Square(Paving::Porphyry);
        let laid_in_arcs = Area::new(square.id(), kind, outline.clone(), Vec::new(), None);
        parts.areas.push(laid_in_arcs.expect("a square"));
        parts.beds = vec![Bed::turned(outline, Vec2::Y).expect("a bed")];
        let city = City::new(parts).expect("a city");
        let inside = square.outline().bounds().grown(-1.0);
        let mut world = World::default();
        super::super::ground(&city, &mut world);
        // Half way along a side the picture must be where the hand laid it
        // there, not half way between where it is at the two ends: the
        // triangle on the other side may have a corner in that place.
        let run = facing(Vec2::Y, started(Vec2::Y));
        let tile = Surface::Porphyry.tile_metres();
        let mut seen = 0;
        for corners in laid(&world, Surface::Porphyry) {
            for (one, other) in [(0, 1), (1, 2), (2, 0)] {
                let (one, other) = (corners[one], corners[other]);
                let place = one.0.midpoint(other.0);
                if !inside.contains(place) || !square.outline().contains(place) {
                    continue;
                }
                seen += 1;
                let hand = run.uv(place + straying(place), tile) * tile;
                let apart = one.1.midpoint(other.1).distance(hand);
                assert!(apart < 0.012, "{apart} m off at {place}");
            }
        }
        assert!(seen > 200, "{seen} sides");
    }

    #[test]
    fn arcs_face_where_their_bed_says_and_along_the_square_elsewhere() {
        let (city, outline) = square_in_arcs();
        let mut world = World::default();
        super::super::ground(&city, &mut world);
        let middle = outline.bounds().centre();
        let axis = outline.oriented_box().axis;
        // The crowns are at the top of the picture: that way it goes up.
        let faces = |surface: Surface, at: Vec2| -> Option<Vec2> {
            let around = laid(&world, surface).into_iter().find(|corners| {
                let [a, b, c] = corners.map(|corner| corner.0);
                [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|(from, to)| (*to - *from).perp_dot(at - *from) >= 0.0)
            })?;
            let [east, north] = metre(around);
            Some(Vec2::new(-east.y, -north.y).normalize())
        };
        let bed = faces(Surface::Porphyry, middle + Vec2::new(-6.0, -4.0)).expect("the bed");
        assert!(bed.dot(Vec2::Y) > 0.99, "{bed}");
        let rest = faces(Surface::Porphyry, middle + Vec2::new(4.0, -4.0)).expect("the rest");
        assert!(rest.dot(axis) > 0.99, "{rest} along {axis}");
        // The mortar goes on with the cubes it is in, on both sides.
        for (x, way) in [(-1.0, Vec2::Y), (1.0, axis)] {
            let at = middle + Vec2::new(x, 3.0);
            let mended = faces(Surface::PorphyryPointed, at).expect("the mortar");
            assert!(mended.dot(way) > 0.99, "{mended} along {way}");
            assert_eq!(faces(Surface::Porphyry, at), None);
        }
    }

    #[test]
    fn a_fan_has_its_crown_in_the_middle_and_the_fans_go_round() {
        let tile = Surface::Porphyry.tile_metres();
        let arc = tile / f32::from(ARCS_ACROSS);
        let (middle, count) = (Vec2::new(40.0, -7.0), 15_u16);
        let half = TAU * 0.5 / f32::from(count);
        for index in 0..count {
            let (sin, cos) = sin_cos(half * 2.0 * f32::from(index));
            let out = Vec2::new(cos, sin);
            let (wedge, run) = fan(middle, out, half, 4.2);
            // The crown of an arc runs along its middle line, facing out.
            for reach in [3.5, 4.2] {
                let across = run.uv(middle + out * reach, 1.0).x / arc;
                assert!((across.rem_euclid(1.0) - 0.5).abs() < 1e-3, "{across}");
            }
            assert!(run.uv(middle + out, 1.0).y < run.uv(middle, 1.0).y);
            // Its wedge is one in fifteen of the circle, out to the circle.
            let slice: f32 = crate::plan::area(&[wedge]);
            assert!(slice > 0.5 * 4.2 * 4.2 * half.sin() * half.cos() * 2.0);
        }
    }

    #[test]
    fn arcs_that_face_north_are_the_picture_as_it_is_painted() {
        let run = facing(Vec2::Y, Vec2::ZERO);
        // North is up on the picture, east is right.
        assert!(run.uv(Vec2::Y, 1.0).y < -0.999);
        assert!(run.uv(Vec2::X, 1.0).x > 0.999);
    }
}
