//! Where the pieces of a front meet: tests that nothing hangs in the air.
//! A palace stands on a square that slopes; whoever walks along its front
//! sees the foot of every step, plinth and column from a hand away.

mod town_hall;

use glam::{Vec2, Vec3};
use rimini_domain::city::{Building, City};
use rimini_domain::fixtures;
use rimini_domain::front::{Beyond, Flank, FlankArch, Hand, Order, Relief, Sides};
use rimini_domain::shape::Polygon;
use rimini_domain::terrain::Terrain;

use super::tests::{loggia, palace_with, relief};
use crate::mesh::{Surface, World};

/// How far apart, in plan, a piece and what carries it may be: the reach of
/// a base over its plinth, of a shaft inside its base.
const BESIDE: f32 = 0.08;

/// A square that falls one in a hundred along the front (which looks south)
/// and rises one in twenty from it to the back of the building.
fn slope() -> Terrain {
    const NODES: usize = 41;
    let heights = (0..NODES * NODES)
        .map(|index| {
            let at = Vec2::new((index % NODES) as f32, (index / NODES) as f32) * 5.0 - 100.0;
            4.6 - 0.01 * at.x + 0.05 * at.y.clamp(-20.0, 20.0)
        })
        .collect();
    Terrain::new(Vec2::splat(-100.0), 5.0, NODES, heights).expect("a slope")
}

pub(in crate::arcade) fn on_the_slope(building: Building) -> City {
    let mut parts = fixtures::district_parts();
    parts.buildings = vec![building];
    parts.streets.clear();
    parts.areas.clear();
    parts.barriers.clear();
    parts.props.clear();
    parts.monuments.clear();
    parts.marks.clear();
    parts.inlays.clear();
    parts.terrain = slope();
    City::new(parts).expect("a square")
}

/// Which side of the palace a test looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// The front, as deep as its piers.
    Front,
    /// The flank to the east and the wall at the back, as deep as theirs.
    East,
    /// The flank to the west.
    West,
}

impl Side {
    /// Whether a point is near that side of a palace 41.7 m by 20.
    fn holds(self, point: &Vec3) -> bool {
        match self {
            Self::Front => (-1.45..9.0).contains(&point.z),
            Self::East => point.x > 35.0 && point.z > -20.2,
            Self::West => point.x < 1.45 && point.z > -7.0,
        }
    }
}

/// The triangles of what is built (the ground left out) near a side and
/// lower than `high`.
fn pieces(world: &World, side: Side, high: f32) -> Vec<[Vec3; 3]> {
    world
        .chunks()
        .flat_map(|(_, chunk)| {
            chunk
                .surfaces()
                .filter(|(surface, _)| {
                    !matches!(
                        surface,
                        Surface::Stone | Surface::Porphyry | Surface::Asphalt | Surface::Gravel
                    )
                })
                .flat_map(|(_, mesh)| {
                    mesh.indices.chunks(3).map(|corners| {
                        [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[corners[at] as usize]))
                    })
                })
        })
        .filter(|corners| {
            corners
                .iter()
                .all(|corner| corner.y < high && side.holds(corner))
        })
        .collect()
}

/// How far a point of the plan is from a triangle seen from above.
fn from_above(corners: &[Vec3; 3], point: Vec2) -> f32 {
    let plan = corners.map(|corner| Vec2::new(corner.x, -corner.z));
    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(point - a);
    let turns = [
        side(plan[0], plan[1]),
        side(plan[1], plan[2]),
        side(plan[2], plan[0]),
    ];
    let area = (plan[1] - plan[0]).perp_dot(plan[2] - plan[0]).abs();
    let inside = turns.iter().all(|turn| *turn >= 0.0) || turns.iter().all(|turn| *turn <= 0.0);
    if area > 1e-6 && inside {
        return 0.0;
    }
    let edge = |a: Vec2, b: Vec2| {
        let along = b - a;
        let part = (point - a).dot(along) / along.length_squared().max(1e-9);
        point.distance(a + along * part.clamp(0.0, 1.0))
    };
    edge(plan[0], plan[1])
        .min(edge(plan[1], plan[2]))
        .min(edge(plan[2], plan[0]))
}

/// The steps and the floors of the first building of a city: solid down to
/// the ground, so that what ends inside one of them stands on it.
fn solid(city: &City) -> Vec<(Polygon, f32)> {
    let building = &city.buildings()[0];
    let level = crate::standing(city, building);
    let ground = |point: Vec2| city.ground(point) - level;
    let treads = building.front().map(|front| front.treads(&ground));
    treads
        .into_iter()
        .flatten()
        .filter_map(|tread| Some((Polygon::new(tread.plan).ok()?, level + tread.top)))
        .collect()
}

/// The lower edges of upright pieces with nothing under them: no ground, no
/// other piece whose top they stand on or that goes on below, no step
/// they are sunk in.
fn hanging(city: &City, world: &World, side: Side, high: f32) -> Vec<Vec3> {
    let (pieces, solid) = (pieces(world, side, high), solid(city));
    let mut found = Vec::new();
    for corners in &pieces {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let upright = normal.y.abs() < 0.05 * normal.length();
        let low = corners.iter().fold(f32::INFINITY, |low, p| low.min(p.y));
        let edge: Vec<Vec3> = corners
            .iter()
            .copied()
            .filter(|p| p.y < low + 1e-3)
            .collect();
        let [a, b] = edge[..] else { continue };
        if !upright || a.distance(b) < 0.03 {
            continue;
        }
        let foot = (a + b) * 0.5;
        let plan = Vec2::new(foot.x, -foot.z);
        if city.ground(plan) >= foot.y - 0.01 {
            continue;
        }
        let sunk = |(plan_of, top): &(Polygon, f32)| *top > foot.y && plan_of.contains(plan);
        if solid.iter().any(sunk) {
            continue;
        }
        let carried = pieces.iter().any(|other| {
            let lowest = other.iter().fold(f32::INFINITY, |low, p| low.min(p.y));
            let highest = other
                .iter()
                .fold(f32::NEG_INFINITY, |high, p| high.max(p.y));
            lowest < foot.y - 0.01 && highest > foot.y - 0.01 && from_above(other, plan) < BESIDE
                || (highest - foot.y).abs() < 0.01
                    && highest - lowest < 0.01
                    && from_above(other, plan) < BESIDE
        });
        if !carried {
            found.push(foot);
        }
    }
    found
}

/// How high above the sea the floor of the portico is.
fn floor_of(city: &City) -> f32 {
    let building = &city.buildings()[0];
    crate::standing(city, building) + building.front().expect("its front").floor()
}

#[test]
fn steps_plinths_and_columns_stand_on_the_ground_even_where_the_square_slopes() {
    for building in [palace_with(relief()), loggia()] {
        let city = on_the_slope(building);
        let floor = floor_of(&city);
        let world = crate::build(&city);
        // As high as the plinths of the piers and the feet of the half columns.
        let found = hanging(&city, &world, Side::Front, floor + 0.6);
        assert!(
            found.is_empty(),
            "{} pieces hang in the air, the first at {:?} over ground at {}",
            found.len(),
            found[0],
            city.ground(Vec2::new(found[0].x, -found[0].z)),
        );
    }
}

#[test]
fn no_rough_footing_shows_under_a_measured_front() {
    for building in [palace_with(relief()), loggia()] {
        let city = on_the_slope(building);
        let level = crate::standing(&city, &city.buildings()[0]);
        let mut chunk = crate::mesh::Chunk::default();
        crate::footing(&city, &city.buildings()[0], level, &mut chunk);
        let before_the_front = chunk
            .surface(Surface::Stone)
            .positions
            .iter()
            .filter(|p| p[2] > -0.05 && p[0] > 0.5 && p[0] < 38.0)
            .count();
        assert_eq!(before_the_front, 0);
    }
}

#[test]
fn an_arch_springs_from_the_capitals_of_its_half_columns() {
    let city = on_the_slope(loggia());
    let front = city.buildings()[0].front().expect("its front");
    let Order::Responds(_) = front.order() else {
        panic!("a loggia on half columns");
    };
    let springing = floor_of(&city) + front.springing();
    let world = crate::build(&city);
    let pieces = pieces(&world, Side::Front, springing + 0.05);
    for axis in front.axes() {
        for jamb in [axis - front.radius(), axis + front.radius()] {
            // The foot of the arch, on its edge, from near the face to near
            // the back of the wall: stone right under it.
            for deep in [0.06, 0.5, 0.94] {
                let plan = Vec2::new(jamb, front.thick() * deep);
                let under = pieces.iter().any(|corners| {
                    corners.iter().all(|p| (p.y - springing).abs() < 0.01)
                        && from_above(corners, plan) < 0.02
                });
                assert!(under, "nothing under the arch at {plan}");
            }
        }
    }
}

/// Palazzo Garampi closed on every side: an arch at the west end of its
/// portico, three along the street to the east, and the way out at the back.
fn closed() -> Building {
    palace_with(all_around())
}

/// What is said of its other sides.
fn all_around() -> Relief {
    let arch = |axis: f32, width: f32| FlankArch { axis, width };
    Relief {
        sides: Sides::Like(Vec::new()),
        flanks: [
            Some(Flank {
                arches: vec![arch(3.91, 3.87)],
                windows: vec![4.1],
                ..Flank::default()
            }),
            Some(Flank {
                arches: vec![arch(3.7, 3.45), arch(9.5, 4.6), arch(15.95, 4.7)],
                windows: vec![3.65, 9.85, 16.6],
                pipes: vec![6.35, 13.1],
                beyond: Beyond::Street,
            }),
        ],
        ..relief()
    }
}

#[test]
fn where_the_portico_goes_round_nothing_hangs_either() {
    let city = on_the_slope(closed());
    let floor = floor_of(&city);
    let world = crate::build(&city);
    for side in [Side::Front, Side::East, Side::West] {
        let found = hanging(&city, &world, side, floor + 0.6);
        assert!(
            found.is_empty(),
            "{side:?}: {} pieces hang in the air, the first at {:?}",
            found.len(),
            found[0]
        );
    }
}

/// Whether something upright stands in the way of who looks across a wall:
/// at a point of its plan, between two heights, within `deep` metres.
fn blocked(pieces: &[[Vec3; 3]], at: Vec2, (low, high): (f32, f32), reach: f32) -> bool {
    pieces.iter().any(|corners| {
        let top = corners
            .iter()
            .fold(f32::NEG_INFINITY, |top, p| top.max(p.y));
        let foot = corners.iter().fold(f32::INFINITY, |foot, p| foot.min(p.y));
        top > low && foot < high && from_above(corners, at) < reach
    })
}

#[test]
fn one_walks_through_every_arch_and_out_at_the_back() {
    let city = on_the_slope(closed());
    let front = city.buildings()[0].front().expect("its front");
    let floor = floor_of(&city);
    let world = crate::build(&city);
    let within = |side: Side| pieces(&world, side, floor + 5.0);
    let (east, west) = (within(Side::East), within(Side::West));
    let head = floor + 2.0;
    let deep = front.thick() * 0.5;
    for (hand, pieces) in [(Hand::Right, &east), (Hand::Left, &west)] {
        // From a step above where one stands to over one's head: on the
        // street that is the ground, at the other end the floor.
        let feet = |at: Vec2| match hand {
            Hand::Right => city.ground(at) + 0.3,
            Hand::Left => floor + 0.05,
        };
        let (flank, _) = front.flank(hand).expect("a flank");
        for arch in &flank.arches {
            for aside in [-1.0, 0.0, 1.0] {
                let at = front.beside(hand, arch.axis + aside, deep);
                assert!(!blocked(pieces, at, (feet(at), head), 0.3), "{at}");
            }
        }
        // And between two of them there is a pier.
        for pair in flank.arches.windows(2) {
            let middle = f32::midpoint(pair[0].span().1, pair[1].span().0);
            let at = front.beside(hand, middle, 0.0);
            assert!(blocked(pieces, at, (feet(at), head), 0.3), "no pier: {at}");
        }
    }
    // Along the arm, from the corner bay to the lane behind the palace.
    for hand in 0..38_u8 {
        let along = 2.5 + 0.5 * f32::from(hand);
        let at = front.beside(Hand::Right, along, 3.7);
        let feet = city.ground(at) + 0.3;
        assert!(!blocked(&east, at, (feet, head), 0.3), "in the way: {at}");
    }
}

#[test]
fn a_cornice_turns_every_corner_of_a_closed_palace() {
    let city = on_the_slope(closed());
    let front = city.buildings()[0].front().expect("its front");
    let eaves = front.eaves().expect("its cornice");
    let level = crate::standing(&city, &city.buildings()[0]);
    let top = level + city.buildings()[0].eaves();
    let world = crate::build(&city);
    let corners: Vec<Vec3> = world
        .chunks()
        .flat_map(|(_, chunk)| super::tests::points(chunk, Surface::Plaster))
        .filter(|p| (p.y - top).abs() < 0.02)
        .collect();
    // At each corner the outer edge of the cornice of one wall ends where
    // that of the next begins: out of both walls by as much as it reaches.
    for (x, y) in [(0.0, 0.0), (41.7, 0.0), (41.7, 20.0), (0.0, 20.0)] {
        let out = |at: f32, middle: f32| at + (at - middle).signum() * eaves.reach;
        let tip = Vec2::new(out(x, 20.0), out(y, 10.0));
        let met = corners
            .iter()
            .filter(|p| Vec2::new(p.x, -p.z).distance(tip) < 0.01)
            .count();
        assert!(met >= 2, "{met} corners of the cornice at {tip}");
    }
}

#[test]
fn a_palace_closed_on_every_side_costs_what_a_palace_may() {
    let city = on_the_slope(closed());
    let plain = on_the_slope(palace_with(relief()));
    let count = |city: &City| crate::build(city).triangle_count();
    let more = count(&city) - count(&plain);
    assert!(more < 16_000, "{more} triangles for its flanks");
}

#[test]
fn the_tiles_cover_the_cornice_a_palace_ends_with() {
    use rimini_domain::city::{BuildingSpec, RoofShape};

    // Hipped, as Palazzo Garampi is.
    let hipped = Building::new(BuildingSpec {
        roof: Some(RoofShape::Hipped),
        ..super::tests::palace_spec(all_around())
    })
    .expect("a palace");
    let front = hipped.front().expect("its front");
    let reach = front.eaves().expect("its cornice").reach;
    let city = on_the_slope(hipped);
    let level = crate::standing(&city, &city.buildings()[0]);
    let top = level + city.buildings()[0].eaves();
    let world = crate::build(&city);
    let highest = |surface: Surface, at: Vec2| {
        world
            .chunks()
            .flat_map(|(_, chunk)| {
                chunk
                    .surfaces()
                    .filter(move |(found, _)| *found == surface)
                    .flat_map(|(_, mesh)| {
                        mesh.indices.chunks(3).map(|corners| {
                            [0, 1, 2]
                                .map(|at| Vec3::from_array(mesh.positions[corners[at] as usize]))
                        })
                    })
            })
            .filter(|corners| corners.iter().all(|p| p.y > top - 1.0))
            .filter(|corners| from_above(corners, at) < 1e-6)
            .map(|corners| {
                corners
                    .iter()
                    .fold(f32::NEG_INFINITY, |high, p| high.max(p.y))
            })
            .fold(f32::NEG_INFINITY, f32::max)
    };
    for out in [0.1, reach * 0.5, reach - 0.02] {
        let at = Vec2::new(20.0, -out);
        let (tiles, stone) = (
            highest(Surface::RoofTiles, at),
            highest(Surface::Plaster, at),
        );
        assert!(
            tiles > stone,
            "{out} m out: tiles at {tiles}, stone at {stone}"
        );
    }
}
