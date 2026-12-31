//! Road bridges: what holds the street up where it crosses water.
//!
//! The roadway of a bridge is ground like any other: the terrain goes on
//! from bank to bank at the height of the banks, and the paving is laid on
//! it (see `ground`). Here comes what makes it a bridge and not a carpet
//! over the river: the slab under the roadway, with its sides and its
//! underside, a parapet along each side, and piers where the banks are far
//! apart. The old bridge on arches is a monument and builds itself.

use glam::{Vec2, Vec3};
use rimini_domain::city::{BridgeEdge, BridgeSide, City, Deck, Street};
use rimini_domain::math::to_world;
use rimini_domain::shape::Polyline;
use rimini_domain::stops::on_a_monument;

use crate::building::WallPlane;
use crate::ground::{BED, Waters, bar};
use crate::mesh::{Surface, Tint, World, shade};
use crate::plan::{Region, band, intersection, triangles};
use crate::relief;

/// How thick the slab under the roadway is, in metres.
const SLAB: f32 = 0.8;
/// A parapet: how high and how thick.
const PARAPET: (f32, f32) = rimini_domain::stops::PARAPET;
/// A railing: how high and how thick, how far apart its posts are, and the
/// dark paint on it.
pub(crate) const RAILING: (f32, f32) = rimini_domain::stops::RAILING;
const BAY: f32 = 1.9;
pub(crate) const IRON: Tint = [0.16, 0.14, 0.13, 1.0];
/// The concrete of slabs, parapets and piers.
const CONCRETE: Tint = [0.74, 0.73, 0.7, 1.0];
/// Between two banks farther apart than this, piers stand in the water: one
/// span is never longer.
const LONGEST_SPAN: f32 = 22.0;
/// How thick a pier is along the bridge, and how much of the width of the
/// roadway it takes.
const PIER: (f32, f32) = (1.1, 0.85);
/// How close to the direction of the street a side of the roadway runs
/// (the cosine of the angle between them): the rounded ends do not.
const ALONG: f32 = 0.7;
/// Along the middle of the street the water is looked for this often, in metres.
const LOOK: f32 = 1.0;

/// The direction of the stretch of a street nearest to a point.
fn direction_near(street: &Street, point: Vec2) -> Vec2 {
    let mut nearest = (f32::INFINITY, Vec2::X);
    for (from, to) in street.line().segments() {
        let span = to - from;
        let along = ((point - from).dot(span) / span.length_squared()).clamp(0.0, 1.0);
        let apart = point.distance(from + span * along);
        if apart < nearest.0 {
            nearest = (apart, span.normalize_or(Vec2::X));
        }
    }
    nearest.1
}

/// The underside of the slab: the roadway again, a slab lower, facing down.
fn underside(city: &City, deck: &[Region], world: &mut World) {
    let terrain = city.terrain();
    let (points, indices) = triangles(deck);
    let mut pieces: Vec<[Vec2; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|corner| {
            let corners = [0, 1, 2].map(|index| points.get(corner[index] as usize).copied());
            match corners {
                [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                _ => None,
            }
        })
        .collect();
    if !terrain.is_flat() {
        pieces = relief::on_the_lattice(terrain, &pieces);
    }
    let tile = Surface::Stone.tile_metres();
    for [a, b, c] in pieces {
        // The other way round: seen from below.
        let corners = [a, c, b];
        world
            .chunk_at((a + b + c) / 3.0)
            .surface(Surface::Stone)
            .triangle(
                corners.map(|point| to_world(point, terrain.height_at(point) - SLAB)),
                corners.map(|point| point / tile),
                shade(CONCRETE, 0.7),
            );
    }
}

/// A railing between two points: posts, a handrail and a rail half way up.
fn railing(city: &City, (from, to): (Vec2, Vec2), world: &mut World) {
    let tile = Surface::Metal.tile_metres();
    let (height, thick) = RAILING;
    let length = from.distance(to);
    let along = to_world((to - from) / length, 0.0);
    let bays = (length / BAY).round().max(1.0) as u16;
    for post in 0..=bays {
        let foot = from.lerp(to, f32::from(post) / f32::from(bays));
        let size = Vec3::new(0.05, height, thick);
        let mesh = world.chunk_at(foot).surface(Surface::Metal);
        mesh.block(to_world(foot, 0.0), along, size, tile, IRON);
    }
    for pair in relief::along(city.terrain(), from, to).windows(2) {
        let middle = pair[0].midpoint(pair[1]);
        let mesh = world.chunk_at(middle).surface(Surface::Metal);
        for (top, deep) in [(height, 0.05), (height * 0.55, 0.03)] {
            let size = Vec3::new(pair[0].distance(pair[1]), deep, thick);
            mesh.slab(to_world(middle, top - deep), along, size, tile, IRON);
        }
    }
}

/// The parapets, where the city says one stops ([`City::parapets`]). They
/// are built on level ground, then every corner goes up by the height of
/// the ground under it.
fn parapets(city: &City, world: &mut World) {
    let tile = Surface::Stone.tile_metres();
    let mark = world.mark();
    for &BridgeEdge { from, to, side } in city.parapets() {
        let (height, thickness) = match side {
            BridgeSide::Parapet => PARAPET,
            BridgeSide::Railing => RAILING,
        };
        let Some(direction) = (to - from).try_normalize() else {
            continue;
        };
        let inwards = Vec2::new(-direction.y, direction.x) * (thickness * 0.5);
        if side == BridgeSide::Railing {
            railing(city, (from + inwards, to + inwards), world);
            continue;
        }
        for pair in relief::along(city.terrain(), from, to).windows(2) {
            let foot = pair[0].midpoint(pair[1]) + inwards;
            world.chunk_at(foot).surface(Surface::Stone).block(
                to_world(foot, 0.0),
                Vec3::new(direction.x, 0.0, -direction.y),
                Vec3::new(pair[0].distance(pair[1]), height, thickness),
                tile,
                CONCRETE,
            );
        }
    }
    world.lift_since(&mark, &|point| city.ground(point));
    // The roadway beside them is a kerb lower.
    world.root_since(&mark, &|point| city.ground(point), crate::DUG_IN);
}

/// The sides of the slab: along every side of the roadway that has open
/// water beside it.
fn sides(city: &City, street: &Street, deck: &[Region], waters: &Waters, world: &mut World) {
    let terrain = city.terrain();
    let tile = Surface::Stone.tile_metres();
    let mut faces = Vec::new();
    for ring in deck.iter().flatten() {
        let mut offset = 0.0;
        for index in 0..ring.len() {
            // The ring has the roadway on its left: the water, if this is
            // a side of the bridge, is on the right.
            let (from, to) = (
                Vec2::from_array(ring[index]),
                Vec2::from_array(ring[(index + 1) % ring.len()]),
            );
            let length = from.distance(to);
            let Some(direction) = (to - from).try_normalize() else {
                continue;
            };
            let outward = Vec2::new(direction.y, -direction.x);
            let middle = (from + to) * 0.5;
            let open = waters.level_at(middle + outward * 0.3).is_some();
            let a_side = direction.dot(direction_near(street, middle)).abs() > ALONG;
            if open && a_side {
                let wall = WallPlane::new(from, direction, offset);
                for pair in relief::along(terrain, from, to).windows(2) {
                    faces.push((
                        wall,
                        from.distance(pair[0]),
                        from.distance(pair[1]),
                        pair[0],
                        pair[1],
                    ));
                }
            }
            offset += length;
        }
    }
    for (wall, start, end, from, to) in faces {
        let ground = (terrain.height_at(from), terrain.height_at(to));
        wall.sloped(
            world.chunk_at((from + to) * 0.5).surface(Surface::Stone),
            tile,
            (start, end),
            (ground.0 - SLAB, ground.1 - SLAB),
            ground,
            shade(CONCRETE, 0.9),
        );
    }
}

/// The piers: where the street is over water for longer than a span, as
/// many as keep every span short, evenly apart, from the bed to the slab.
fn piers(city: &City, street: &Street, waters: &Waters, world: &mut World) {
    let (points, width) = street.crossing();
    let Ok(line) = Polyline::new(points) else {
        return;
    };
    let counted = street.deck().and_then(Deck::spans);
    let steps = (line.length() / LOOK).ceil() as usize;
    // The stretches of the street over water: where each begins and ends,
    // in metres along the street, and how high its water is.
    let mut over: Vec<(f32, f32, f32)> = Vec::new();
    let mut open: Option<(f32, f32)> = None;
    for step in 0..=steps {
        let at = (step as f32 * LOOK).min(line.length());
        let level = waters.level_at(line.point_at(at).0);
        match (open, level) {
            (None, Some(level)) => open = Some((at, level)),
            (Some((from, level)), None) => {
                over.push((from, at, level));
                open = None;
            }
            _ => {}
        }
    }
    if let Some((from, level)) = open {
        over.push((from, line.length(), level));
    }
    let tile = Surface::Stone.tile_metres();
    for (from, to, level) in over {
        let spans = counted.map_or(((to - from) / LONGEST_SPAN).ceil().max(1.0), f32::from);
        for pier in 1..spans as usize {
            let (at, direction) = line.point_at(from + (to - from) * pier as f32 / spans);
            let bed = level - BED;
            let top = city.ground(at) - SLAB;
            if top <= bed {
                continue;
            }
            world.chunk_at(at).surface(Surface::Stone).block(
                to_world(at, bed),
                Vec3::new(direction.x, 0.0, -direction.y),
                Vec3::new(PIER.0, top - bed, width * PIER.1),
                tile,
                shade(CONCRETE, 0.85),
            );
        }
    }
}

/// What a bridge covers: its deck where somebody drew it whole, or the
/// street that crosses it.
pub(crate) fn deck_of(street: &Street) -> Vec<Region> {
    let (line, width) = street.crossing();
    let (Some(&from), Some(&to), Some(_)) = (line.first(), line.last(), street.deck()) else {
        return band(&line, width);
    };
    let along = (to - from).normalize_or(Vec2::X);
    vec![bar(
        from.midpoint(to),
        along,
        from.distance(to) * 0.5,
        width * 0.5,
    )]
}

/// The streets that are bridges of today: not on a monument.
fn of_today(city: &City) -> impl Iterator<Item = &Street> {
    let streets = city.streets().iter();
    streets.filter(|street| street.is_bridge() && !on_a_monument(city.monuments(), street))
}

/// What the bridges of today cover.
pub(crate) fn decks_of_today(city: &City) -> Vec<Region> {
    of_today(city).flat_map(deck_of).collect()
}

/// Builds what carries every street marked as a bridge where it is over
/// water: nothing for one on a monument, nor over dry land.
pub(crate) fn road_bridges(city: &City, waters: &Waters, world: &mut World) {
    for street in of_today(city) {
        let roadway = deck_of(street);
        let deck: Vec<Region> = waters
            .stretches()
            .flat_map(|stretch| intersection(&roadway, std::slice::from_ref(stretch)))
            .collect();
        if deck.is_empty() {
            continue;
        }
        underside(city, &deck, world);
        sides(city, street, &deck, waters, world);
        piers(city, street, waters, world);
    }
    parapets(city, world);
}

#[cfg(test)]
mod tests {
    use rimini_domain::city::{ElementId, Paving, StreetKind};
    use rimini_domain::fixtures;
    use rimini_domain::math::sin_cos;

    use super::*;
    use crate::ground;

    /// A point of the invented district, given as on its unturned layout.
    fn of_the_district(x: f32, y: f32) -> Vec2 {
        let (sin, cos) = sin_cos(0.66);
        Vec2::new(x * cos - y * sin, x * sin + y * cos)
    }

    /// The district on its hills with one more street: a road bridge over
    /// the river (38 m wide there), north of the old one, or the same
    /// street on dry land.
    fn with_a_street(from: (f32, f32), to: (f32, f32), hilly: bool) -> City {
        let mut parts = if hilly {
            fixtures::hilly_district_parts()
        } else {
            fixtures::district_parts()
        };
        parts.streets.extend(Street::new(
            ElementId(9_000_001),
            vec![of_the_district(from.0, from.1), of_the_district(to.0, to.1)],
            StreetKind::Local,
            Some(7.0),
            Some(Paving::Asphalt),
            Some("Ponte Nuovo".to_owned()),
            true,
        ));
        City::new(parts).expect("a city")
    }

    /// Only the bridges of a city, and where its water is.
    fn bridges_of(city: &City) -> (World, Waters) {
        let waters = ground::ground(city, &mut World::default());
        let mut world = World::default();
        road_bridges(city, &waters, &mut world);
        (world, waters)
    }

    fn corners(world: &World) -> Vec<(Vec3, Vec3)> {
        world
            .chunks()
            .flat_map(|(_, chunk)| {
                chunk
                    .surfaces()
                    .flat_map(|(_, mesh)| {
                        mesh.positions
                            .iter()
                            .zip(&mesh.normals)
                            .map(|(position, normal)| {
                                (Vec3::from_array(*position), Vec3::from_array(*normal))
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn a_road_bridge_gets_a_slab_two_parapets_and_a_pier() {
        for hilly in [true, false] {
            let city = with_a_street((-258.0, 120.0), (-210.0, 120.0), hilly);
            let (world, waters) = bridges_of(&city);
            let middle = of_the_district(-234.0, 120.0);
            let level = waters.level_at(middle).expect("the river");
            let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
            let all = corners(&world);
            // On flat ground: two triangles of underside, a face and a
            // parapet on each side, a pier. On hills, each cut where the
            // ground bends.
            assert!(all.len() >= 74, "{} corners", all.len());

            // The underside: the roadway over the water (7 m by 38), a slab
            // below the ground, seen from below.
            let below: Vec<Vec3> = all
                .iter()
                .filter(|(_, normal)| normal.y < -0.9)
                .map(|(corner, _)| *corner)
                .collect();
            let covered: f32 = below
                .as_chunks::<3>()
                .0
                .iter()
                .map(|[a, b, c]| (plan(*b) - plan(*a)).perp_dot(plan(*c) - plan(*a)).abs() * 0.5)
                .sum();
            assert!(
                (240.0..290.0).contains(&covered),
                "{covered} m² of underside"
            );
            for corner in &below {
                assert!((city.ground(plan(*corner)) - SLAB - corner.y).abs() < 2e-3);
            }
            // Nothing rises higher above the roadway than a parapet, and the
            // parapets do: on both sides of the street.
            let over = |corner: &Vec3| corner.y - city.ground(plan(*corner));
            let highest = all
                .iter()
                .map(|(corner, _)| over(corner))
                .fold(f32::NEG_INFINITY, f32::max);
            assert!((highest - PARAPET.0).abs() < 0.02, "{highest}");
            let north_of_the_street =
                |corner: &Vec3| (plan(*corner) - middle).dot(of_the_district(0.0, 1.0)) > 0.0;
            for side in [true, false] {
                let tops = all
                    .iter()
                    .filter(|(corner, _)| {
                        over(corner) > PARAPET.0 - 0.02 && north_of_the_street(corner) == side
                    })
                    .count();
                assert!(tops >= 8, "{tops} corners on top of a parapet");
            }
            // One pier in the middle of the river, down to its bed; nothing
            // goes deeper.
            let lowest = all
                .iter()
                .map(|(corner, _)| corner.y)
                .fold(f32::INFINITY, f32::min);
            assert!((lowest - (level - BED)).abs() < 1e-3, "{lowest}");
            let on_the_bed: Vec<Vec2> = all
                .iter()
                .filter(|(corner, _)| (corner.y - (level - BED)).abs() < 1e-3)
                .map(|(corner, _)| plan(*corner))
                .collect();
            assert!(on_the_bed.len() >= 4, "the foot of a pier");
            assert!(
                on_the_bed.iter().all(|foot| foot.distance(middle) < 6.0),
                "{on_the_bed:?}"
            );
            // And the same bridge every time.
            assert_eq!(world, bridges_of(&city).0);
        }
    }

    #[test]
    fn the_bank_does_not_come_out_of_the_roadway_of_a_bridge() {
        for hilly in [true, false] {
            let city = with_a_street((-258.0, 120.0), (-210.0, 120.0), hilly);
            let mut world = World::default();
            let waters = ground::ground(&city, &mut world);
            let (along, middle) = (of_the_district(1.0, 0.0), of_the_district(-234.0, 120.0));
            // On the edge of the water: wet on one side, dry on the other.
            let edge = |at: Vec2| {
                let around = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y];
                let wet = around.map(|step| waters.level_at(at + step * 0.2).is_some());
                wet.contains(&true) && wet.contains(&false)
            };
            let (mut under, mut beside) = (0, 0);
            for (corner, normal) in corners(&world) {
                let at = Vec2::new(corner.x, -corner.z);
                let off = at - middle;
                let aside = along.perp_dot(off).abs();
                if normal.y.abs() > 1e-3 || along.dot(off).abs() > 24.0 || !edge(at) {
                    continue;
                }
                let over = corner.y - city.ground(at);
                // The bank is cut at the sides of the bridge: the piece
                // under it ends below the asphalt, the one beside it does
                // not, and nothing between them comes out of the road.
                let kerb = rimini_domain::city::KERB;
                assert!(aside > 3.4 || over < -kerb, "{at}: {over}");
                if (3.4..3.6).contains(&aside) {
                    under += usize::from((-0.2..-kerb).contains(&over));
                    beside += usize::from(over.abs() < 1e-3);
                }
            }
            // On both banks, on both sides of the bridge.
            assert!(under >= 4, "{under} corners of the banks under it");
            assert!(beside >= 4, "{beside} corners of the banks at its sides");
        }
    }

    #[test]
    fn a_bridge_with_a_railing_has_posts_and_rails_of_iron_and_no_parapet() {
        let city = with_a_street((-258.0, 120.0), (-210.0, 120.0), true);
        let mut parts = fixtures::hilly_district_parts();
        let street = city.streets().last().expect("the bridge").clone();
        parts.streets.push(street.with_side(BridgeSide::Railing));
        let city = City::new(parts).expect("a city");
        assert!(city.parapets().len() >= 2);
        let railings = city.parapets().iter();
        assert!(railings.clone().all(|e| e.side == BridgeSide::Railing));
        let (world, _) = bridges_of(&city);
        let highest = |wanted: Surface| {
            let chunks = world.chunks().flat_map(|(_, chunk)| chunk.surfaces());
            chunks
                .filter(|(surface, _)| *surface == wanted)
                .flat_map(|(_, mesh)| mesh.positions.iter())
                .map(|p| p[1] - city.ground(Vec2::new(p[0], -p[2])))
                .fold(f32::NEG_INFINITY, f32::max)
        };
        // Iron as high as one leans on; of stone nothing over the roadway.
        assert!((highest(Surface::Metal) - RAILING.0).abs() < 0.06);
        assert!(highest(Surface::Stone) < 0.05);
    }

    #[test]
    fn a_bridge_drawn_whole_has_one_deck_as_wide_as_it_was_drawn_on_the_piers_counted() {
        let city = with_a_street((-258.0, 120.0), (-210.0, 120.0), true);
        let mut parts = fixtures::hilly_district_parts();
        let carrying = city.streets().last().expect("the bridge").clone();
        let ends = [(-260.0, 121.0), (-208.0, 121.0)].map(|(x, y)| of_the_district(x, y));
        let deck = Deck::new(ends[0], ends[1], 16.0, Some(3)).expect("a deck");
        parts.streets.push(carrying.with_deck(deck));
        let city = City::new(parts).expect("a city");
        let (world, waters) = bridges_of(&city);
        let all = corners(&world);
        let plan = |corner: Vec3| Vec2::new(corner.x, -corner.z);
        let below: Vec<Vec3> = all
            .iter()
            .filter(|(_, normal)| normal.y < -0.9)
            .map(|(corner, _)| *corner)
            .collect();
        let covered: f32 = below
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[a, b, c]| (plan(*b) - plan(*a)).perp_dot(plan(*c) - plan(*a)).abs() * 0.5)
            .sum();
        // Thirty-eight metres of river by sixteen.
        assert!((550.0..660.0).contains(&covered), "{covered} m²");
        // Two piers, in thirds of the river.
        let middle = of_the_district(-234.0, 121.0);
        let level = waters.level_at(middle).expect("the river");
        let feet: Vec<f32> = all
            .iter()
            .filter(|(corner, _)| (corner.y - (level - BED)).abs() < 1e-3)
            .map(|(corner, _)| (plan(*corner) - middle).dot(of_the_district(1.0, 0.0)))
            .collect();
        for side in [-1.0, 1.0] {
            let there = feet.iter().filter(|foot| (**foot - side * 6.4).abs() < 1.0);
            assert!(there.count() >= 2, "{feet:?}");
        }
        assert!(feet.iter().all(|foot| foot.abs() > 4.0));
        // Parapets along its two edges, not along those of the street.
        for &BridgeEdge { from, to, .. } in city.parapets() {
            for end in [from, to] {
                let aside = (end - middle).dot(of_the_district(0.0, 1.0));
                assert!((aside.abs() - 8.0).abs() < 0.05, "{aside}");
            }
        }
        assert!(city.parapets().len() >= 2);
    }

    #[test]
    fn the_old_bridge_and_a_bridge_over_dry_land_get_nothing() {
        // The district as it is: its only bridge is the monument, with the
        // street on it.
        let city = City::new(fixtures::hilly_district_parts()).expect("a city");
        assert!(city.streets().iter().any(Street::is_bridge));
        assert_eq!(bridges_of(&city).0.triangle_count(), 0);
        // A street somebody marked as a bridge, in the middle of the town.
        let dry = with_a_street((-100.0, 120.0), (-60.0, 120.0), true);
        assert_eq!(bridges_of(&dry).0.triangle_count(), 0);
    }
}
