//! The quays: ground lower than the town, laid where it was measured.
//!
//! A quay comes before everything else that is laid: it takes its place, and
//! the pavings of the town are cut around it as they are around the water.
//! Its pieces are the planes one stands on
//! ([`Quay`](rimini_domain::quay::Quay)), each at its height; the walls
//! behind it are the falls the city says one stops at ([`City::falls`]).

use glam::Vec2;
use rimini_domain::city::City;
use rimini_domain::math::to_world;
use rimini_domain::quay::{Fall, Laid, Quay};
use rimini_domain::rng::DetRng;
use rimini_domain::terrain::Terrain;

use super::lawns::{self, Worn};
use super::run::Run;
use super::{GRAVEL, MOTTLING, Skin, faced, mottle, refined, streets, toned};
use crate::building::WallPlane;
use crate::mesh::{Surface, Tint, World, shade};
use crate::plan::{Region, intersection, triangles};
use crate::shrubs;

/// How far inland of the edge of the water a quay is looked for, in metres.
const INLAND: f32 = 0.05;
/// The grass of a terrace changes from place to place: no side of a piece of
/// it is longer than this, in metres.
const GRASS: f32 = 1.2;
/// A wall lower than this at one end is a triangle, in metres.
const NO_HEIGHT: f32 = 2e-3;

/// What a strip of a quay is drawn with.
fn drawn_in(laid: Laid) -> (Surface, Tint) {
    let white = [1.0, 1.0, 1.0, 1.0];
    let Laid::Paved(paving, tone) = laid else {
        return (Surface::Grass, white);
    };
    if let Some(surface) = streets::stone_surface(paving) {
        let tint = tone.map_or_else(|| streets::plain(surface), |tone| toned(surface, tone));
        return (surface, tint);
    }
    // Asphalt and packed earth: their own colours, unless somebody saw them.
    let (surface, plain) = if paving.is_stone() || paving == rimini_domain::city::Paving::Asphalt {
        (Surface::Asphalt, white)
    } else {
        (Surface::Gravel, GRAVEL)
    };
    (surface, tone.map_or(plain, |tone| toned(surface, tone)))
}

/// Lays every quay inside the bounds of the city, and takes its place.
pub(super) fn lay(city: &City, bounds: &Region, skin: &mut Skin) {
    let worn = Worn::of(city);
    for quay in city.terrain().quays() {
        one(quay, bounds, &worn, skin);
        let whole = vec![outline_of(quay.outline().points())];
        skin.taken.take(&[whole]);
    }
}

fn outline_of(points: &[Vec2]) -> Vec<[f32; 2]> {
    points.iter().map(Vec2::to_array).collect()
}

/// Lays the pieces of a quay that nobody has taken yet.
fn one(quay: &Quay, bounds: &Region, worn: &Worn, skin: &mut Skin) {
    let run = Run::by_the_compass(quay.along());
    for facet in quay.facets() {
        let plan: Region = vec![outline_of(&facet.corners().map(|(place, _)| place))];
        let free = skin
            .taken
            .left(&intersection(&[plan], std::slice::from_ref(bounds)));
        let (surface, tint) = drawn_in(facet.laid());
        let tile = surface.tile_metres();
        let (points, indices) = triangles(&free);
        let corners = indices.as_chunks::<3>().0.iter().filter_map(|corner| {
            match [0, 1, 2].map(|index| points.get(corner[index] as usize).copied()) {
                [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                _ => None,
            }
        });
        let mut pieces: Vec<[Vec2; 3]> = corners.collect();
        if surface == Surface::Grass {
            pieces = refined(pieces, GRASS);
        }
        for [a, b, c] in pieces {
            if surface == Surface::Grass {
                let corners = [a, b, c].map(|point| (point, facet.height_at(point)));
                let grass = |at: Vec2| worn.grass(at);
                lawns::piece(corners, skin.terrain, &run, &grass, skin.world);
                continue;
            }
            let tinted = |point: Vec2| shade(tint, 1.0 - MOTTLING * mottle(point));
            let mesh = skin.world.chunk_at((a + b + c) / 3.0).surface(surface);
            mesh.triangle_tinted(
                [a, b, c].map(|point| to_world(point, facet.height_at(point))),
                [a, b, c].map(|point| run.uv(point, tile)),
                [a, b, c].map(tinted),
            );
        }
    }
}

/// A wall lower than this, in metres, is too low for a tuft to hang from.
const BARE: f32 = 0.7;

/// What grows out of a piece of a wall: here and there a tuft, more of them
/// near its foot and its top.
fn growth(fall: &Fall, wall: &WallPlane, world: &mut World) {
    let length = fall.from.distance(fall.to);
    let places = (u64::from(fall.from.x.to_bits()) << 32) | u64::from(fall.from.y.to_bits());
    let mut rng = DetRng::new(places ^ 0x46_41_4C_4C);
    let wanted = fall.growth * length / 10.0;
    let mut count = wanted.floor();
    if rng.unit() < wanted - count {
        count += 1.0;
    }
    while count > 0.5 {
        count -= 1.0;
        let along = length * rng.range(0.08, 0.92);
        let share = along / length;
        let low = fall.low.0 + (fall.low.1 - fall.low.0) * share;
        let high = fall.high.0 + (fall.high.1 - fall.high.0) * share;
        let (wide, tall) = (rng.range(0.25, 0.8), rng.range(0.25, 0.7));
        // Seeds fall to the foot, and roots come over the top.
        let part = rng.unit();
        let up = if part < 0.45 {
            part * part
        } else {
            part.sqrt()
        };
        let seed = places ^ u64::from(along.to_bits());
        if high - low > BARE + tall * 0.5 {
            let at = wall.at(along, low + (high - low - tall * 0.3) * up, 0.0);
            shrubs::on_a_wall(
                at,
                wall.at(0.0, 0.0, 1.0) - wall.at(0.0, 0.0, 0.0),
                (wide, tall),
                seed,
                world,
            );
        }
    }
}

/// The walls behind the quays, where the city says the ground falls.
pub(super) fn walls(city: &City, world: &mut World) {
    let bounds = city.bounds();
    for fall in city.falls() {
        let middle = fall.from.midpoint(fall.to);
        let Some(along) = (fall.to - fall.from).try_normalize() else {
            continue;
        };
        if !bounds.contains(middle) {
            continue;
        }
        let (surface, tint) = faced(fall.wall.0, fall.wall.1);
        let tile = surface.tile_metres();
        // The bricks go on from one piece of a wall to the next.
        let wall = WallPlane::new(fall.from, along, fall.from.dot(along));
        let length = fall.from.distance(fall.to);
        if fall.growth > 0.0 {
            growth(fall, &wall, world);
        }
        let mesh = world.chunk_at(middle).surface(surface);
        if fall.high.1 - fall.low.1 < NO_HEIGHT {
            let corners = [(0.0, fall.low.0), (length, fall.low.1), (0.0, fall.high.0)];
            mesh.triangle(
                corners.map(|(s, y)| wall.at(s, y, 0.0)),
                corners.map(|(s, y)| Vec2::new(s, -y) / tile),
                tint,
            );
            continue;
        }
        wall.sloped(mesh, tile, (0.0, length), fall.low, fall.high, tint);
    }
}

/// How high the top of a bank is at one end of a piece of the edge of the
/// water, given with the middle of the piece, the land on the side of
/// `inland`: the quay there, if there is one, or the town.
pub(super) fn bank_top(terrain: &Terrain, (end, middle): (Vec2, Vec2), inland: Vec2) -> f32 {
    // Asked a hair from the end: another quay can begin just there.
    let look = end.lerp(middle, 1e-2) + inland * INLAND;
    let quay = terrain.quays().iter().find_map(|quay| quay.height_at(look));
    quay.unwrap_or_else(|| terrain.lattice_at(end))
}

/// A stretch of the edge of the water, cut where a quay begins and ends
/// beside it, and where the lattice of the ground bends.
pub(super) fn bank_pieces(terrain: &Terrain, from: Vec2, to: Vec2) -> Vec<Vec2> {
    let ahead = to - from;
    let length = ahead.length();
    let mut cuts = Vec::new();
    for quay in terrain.quays() {
        for (a, b) in quay.outline().edges() {
            let side = b - a;
            let turn = ahead.perp_dot(side);
            if turn.abs() < 1e-6 {
                continue;
            }
            let (here, there) = (
                (a - from).perp_dot(side) / turn,
                (a - from).perp_dot(ahead) / turn,
            );
            let inside = here * length > NO_HEIGHT && (1.0 - here) * length > NO_HEIGHT;
            if inside && (0.0..=1.0).contains(&there) {
                cuts.push(here);
            }
        }
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|next, last| (*next - *last) * length < NO_HEIGHT);
    cuts.push(1.0);
    let mut points = vec![from];
    let mut start = from;
    for cut in cuts {
        let end = from + ahead * cut;
        points.extend(terrain.along(start, end).into_iter().skip(1));
        start = end;
    }
    points
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use rimini_domain::city::CityParts;
    use rimini_domain::quay::QuaySpec;
    use rimini_domain::quay::fixtures::{QUAY, STREET, WATER, quay_spec, quayside_parts, town};

    use super::*;
    use crate::audit::{Kind, Sampling, check};
    use crate::ground::{BED, ground};

    fn bank() -> (City, World) {
        let city = City::new(quayside_parts()).expect("a bank");
        let mut world = World::default();
        ground(&city, &mut world);
        (city, world)
    }

    /// Every triangle of a surface: its corners.
    fn triangles_of(world: &World, wanted: impl Fn(Surface) -> bool) -> Vec<[Vec3; 3]> {
        let mut found = Vec::new();
        for (_, chunk) in world.chunks() {
            for (_, mesh) in chunk.surfaces().filter(|(surface, _)| wanted(*surface)) {
                for corners in mesh.indices.chunks(3) {
                    found.push(
                        [0, 1, 2].map(|at| Vec3::from_array(mesh.positions[corners[at] as usize])),
                    );
                }
            }
        }
        found
    }

    fn plan(corner: Vec3) -> Vec2 {
        Vec2::new(corner.x, -corner.z)
    }

    #[test]
    fn the_water_in_a_basin_is_level() {
        use rimini_domain::city::{Area, AreaKind, ElementId, Paving};

        let mut parts = quayside_parts();
        let quay = &parts.terrain.quays()[0];
        let middle = quay.outline().centroid();
        let deep = quay.height_at(middle).expect("on it") + 0.05;
        let ring = [(-2.0, -0.4), (2.0, -0.4), (2.0, 0.4), (-2.0, 0.4)];
        let ring = ring.map(|(x, y)| middle + Vec2::new(x, y)).to_vec();
        let kind = AreaKind::Square(Paving::SawnSlabs);
        let basin = Area::new(ElementId(900), kind, ring, Vec::new(), None).expect("a basin");
        parts.areas.push(basin.under_water(0.05));
        let mut world = World::default();
        ground(&City::new(parts).expect("a bank"), &mut world);
        let film = triangles_of(&world, |surface| surface == Surface::Shallows);
        assert_ne!(film.len(), 0);
        assert!(
            film.iter()
                .flatten()
                .all(|corner| (corner.y - deep).abs() < 1e-3)
        );
    }

    #[test]
    fn a_quay_is_laid_where_one_stands_on_it_and_the_town_goes_around() {
        let (city, world) = bank();
        let flat = |[a, b, c]: &[Vec3; 3]| (*b - *a).cross(*c - *a).normalize_or_zero().y > 0.5;
        let area =
            |[a, b, c]: &[Vec3; 3]| (plan(*b) - plan(*a)).perp_dot(plan(*c) - plan(*a)) * 0.5;
        let ground: Vec<[Vec3; 3]> = triangles_of(&world, |surface| surface != Surface::Water)
            .into_iter()
            .filter(flat)
            .collect();
        // One skin, quay and town together: over every place one surface,
        // where one stands.
        for step in 0..45_u16 * 13 {
            let at = Vec2::new(
                f32::from(step % 45) * 2.0 - 44.3,
                f32::from(step / 45) - 12.6,
            );
            let over: Vec<f32> = ground
                .iter()
                .filter_map(|corners| {
                    let [a, b, c] = corners.map(plan);
                    let whole = (b - a).perp_dot(c - a);
                    let v = (at - a).perp_dot(c - a) / whole;
                    let w = (b - a).perp_dot(at - a) / whole;
                    let inside = v >= 0.0 && w >= 0.0 && v + w <= 1.0;
                    inside
                        .then(|| corners[0].y * (1.0 - v - w) + corners[1].y * v + corners[2].y * w)
                })
                .collect();
            assert_eq!(over.len(), 1, "{at}: {over:?}");
            assert!(
                (over[0] - city.ground(at)).abs() < 2e-3,
                "{at}: {}",
                over[0]
            );
        }
        let stones = triangles_of(&world, |surface| surface == Surface::Sett);
        let paved: f32 = stones.iter().map(area).sum();
        // Eighty metres by six: what is over the water is water.
        assert!((paved - 480.0).abs() < 2.0, "{paved} m² of stones");
    }

    #[test]
    fn tufts_grow_on_its_walls_where_somebody_saw_them() {
        let spec = QuaySpec {
            growth: 10.0,
            ..quay_spec()
        };
        let grown = |parts: CityParts| {
            let city = City::new(parts).expect("a bank");
            let mut world = World::default();
            walls(&city, &mut world);
            triangles_of(&world, |surface| surface == Surface::Fronds)
        };
        assert_eq!(grown(quayside_parts()), Vec::<[Vec3; 3]>::new());
        let mut parts = quayside_parts();
        let quay = Quay::new(&spec, &town()).expect("a quay");
        parts.terrain = town().with_quays(vec![quay]);
        let tufts = grown(parts);
        // One every metre, more or less, of at least three sprays each.
        assert!(tufts.len() > 30 * 6, "{}", tufts.len());
        for corner in tufts.iter().flatten() {
            assert!((QUAY - 0.5..STREET + 0.8).contains(&corner.y), "{corner}");
        }
    }

    #[test]
    fn its_wall_goes_from_the_quay_to_the_street_and_the_bank_ends_at_the_quay() {
        let (_, world) = bank();
        let bricks = triangles_of(&world, |surface| surface == Surface::Brick);
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for corner in bricks.iter().flatten() {
            (low, high) = (low.min(corner.y), high.max(corner.y));
        }
        assert!(
            (low - QUAY).abs() < 1e-3 && (high - STREET).abs() < 0.02,
            "{low} {high}"
        );
        // The wall looks at the quay.
        let looks = |[a, b, c]: &[Vec3; 3]| (*b - *a).cross(*c - *a).normalize_or_zero();
        let along_the_foot = bricks.iter().filter(|corners| {
            corners
                .iter()
                .all(|corner| (plan(*corner).y + 6.0).abs() < 1e-3)
        });
        assert!(along_the_foot.clone().count() >= 10);
        assert!(along_the_foot.clone().all(|wall| looks(wall).z < -0.99));
        // Beside the quay the bank of the water is half a metre high, and
        // where the quay ends it goes up to the town.
        let bank = triangles_of(&world, |surface| surface == Surface::Stone);
        let top = |x: f32| {
            let near = bank
                .iter()
                .flatten()
                .filter(|corner| (corner.x - x).abs() < 6.0 && plan(**corner).y.abs() < 1e-3);
            near.map(|corner| corner.y)
                .fold(f32::NEG_INFINITY, f32::max)
        };
        assert!((top(0.0) - QUAY).abs() < 1e-3 && (top(-52.0) - STREET).abs() < 0.12);
        let bed = bank
            .iter()
            .flatten()
            .map(|corner| corner.y)
            .fold(f32::INFINITY, f32::min);
        assert!((bed - (WATER - BED)).abs() < 1e-3);
    }

    #[test]
    fn what_stops_on_a_quay_is_drawn_and_what_is_drawn_stops() {
        let city = City::new(quayside_parts()).expect("a bank");
        let world = crate::build(&city);
        let found = check(&city, &world, &Sampling::close());
        for kind in Kind::ALL {
            assert_eq!(
                found.count(kind),
                0,
                "{kind:?}: {:?}",
                found.of(kind).next()
            );
        }
    }
}
