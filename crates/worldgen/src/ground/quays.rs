//! The quays: ground lower than the town, laid where it was measured.
//!
//! A quay comes before everything else that is laid: it takes its place, and
//! the pavings of the town are cut around it as they are around the water.
//! Its pieces are the planes one stands on
//! ([`Quay`](rimini_domain::quay::Quay)), each at its height; the walls
//! behind it are the falls the city says one stops at ([`City::falls`]).

use glam::{Vec2, Vec3};
use rimini_domain::barrier::Masonry;
use rimini_domain::city::{City, KERB, Paving};
use rimini_domain::math::{TAU, sin_cos, to_plan, to_world};
use rimini_domain::quay::{Facet, Fall, Laid, Quay};
use rimini_domain::rng::DetRng;
use rimini_domain::shape::Aabb;
use rimini_domain::terrain::Terrain;

use super::cobbles;
use super::flags::{self, Piece};
use super::lawns::{self, Worn};
use super::run::Run;
use super::{
    FRAME, GRAVEL, MESH, MOTTLING, Skin, bounds_of, bricks, covers, drawn, drawn_with, faced,
    mottle, refined, streets, toned,
};
use crate::building::WallPlane;
use crate::mesh::{Surface, Tint, World, shade};
use crate::plan::{Region, difference, grown, intersection, triangles, union};
use crate::shrubs;

/// From a height to another at the two ends of something.
type Span = (f32, f32);

/// How far below the town a bank stops under a deck, in metres: a kerb, and
/// a little so that it does not show through.
const UNDER: f32 = KERB + 0.03;
/// How far inland of the edge of the water a quay is looked for, in metres.
const INLAND: f32 = 0.05;
/// The grass of a terrace changes from place to place: no side of a piece of
/// it is longer than this, in metres.
const GRASS: f32 = 1.2;
/// Where a terrace of a lawn ends beside its plates of steel, a step lower
/// than this is a step of the grass, in metres.
const GRASSED: f32 = 0.12;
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
    let (surface, plain) = if paving.is_stone() || paving == Paving::Asphalt {
        (Surface::Asphalt, white)
    } else {
        (Surface::Gravel, GRAVEL)
    };
    (surface, tone.map_or(plain, |tone| toned(surface, tone)))
}

/// What is let into the ground piece by piece, wherever it lies: what each
/// covers, what it is made of, the mesh within its frame if it is a grating,
/// and the way it runs.
struct LetIn {
    bounds: Aabb,
    whole: Vec<Region>,
    made: (Surface, Tint),
    mesh: Vec<Region>,
    run: Run,
}

fn let_in(city: &City) -> Vec<LetIn> {
    let mut found = Vec::new();
    for inlay in city
        .inlays()
        .iter()
        .filter(|inlay| inlay.stone().is_let_in())
    {
        for (part, grain) in drawn(inlay) {
            let whole = union(&[part]);
            let Some(bounds) = bounds_of(&whole) else {
                continue;
            };
            let grate = inlay.stone().is_grate();
            found.push(LetIn {
                bounds,
                made: drawn_with(inlay.stone()),
                mesh: if grate {
                    grown(&whole, -FRAME)
                } else {
                    Vec::new()
                },
                whole,
                run: Run::by_the_compass(grain.unwrap_or(Vec2::X)),
            });
        }
    }
    found
}

/// Lays every quay inside the bounds of the city, and takes its place.
pub(super) fn lay(city: &City, bounds: &Region, skin: &mut Skin) {
    let worn = Worn::of(city);
    let pieces = let_in(city);
    for quay in city.terrain().quays() {
        one(quay, bounds, (&worn, &pieces), skin);
        cobbles::lay(city, quay, bounds, skin);
        let whole = vec![outline_of(quay.outline().points())];
        skin.taken.take(&[whole]);
    }
}

fn outline_of(points: &[Vec2]) -> Vec<[f32; 2]> {
    points.iter().map(Vec2::to_array).collect()
}

/// Lays the pieces of a quay that nobody has taken yet.
fn one(quay: &Quay, bounds: &Region, (worn, pieces): (&Worn, &[LetIn]), skin: &mut Skin) {
    let run = Run::by_the_compass(quay.along());
    let mut flagged = false;
    for (index, facet) in quay.facets().iter().enumerate() {
        let corners = facet.corners().map(|(place, _)| place);
        let plan: Region = vec![outline_of(&corners)];
        let within = Aabb::around(corners);
        let broken = pieces
            .iter()
            .any(|piece| within.is_some_and(|near| near.overlaps(&piece.bounds)));
        // Smooth slabs are laid one by one, two facets at a time, where
        // nothing is let into them.
        if core::mem::take(&mut flagged) {
            continue;
        }
        if let (Laid::Paved(Paving::SawnSlabs, _), false) = (facet.laid(), broken) {
            let next = quay.facets().get(index + 1);
            if let Some(piece) = next.and_then(|next| Piece::of(facet, next)) {
                flags::lay(&piece, drawn_in(facet.laid()).1, skin.world);
                flagged = true;
                continue;
            }
        }
        let mut free = skin
            .taken
            .left(&intersection(&[plan], std::slice::from_ref(bounds)));
        let near = within;
        for piece in pieces
            .iter()
            .filter(|piece| near.is_some_and(|near| near.overlaps(&piece.bounds)))
        {
            let mesh = intersection(&free, &piece.mesh);
            let rest = difference(&intersection(&free, &piece.whole), &piece.mesh);
            spread(
                &mesh,
                facet,
                (Surface::Grating, MESH),
                &piece.run,
                skin.world,
            );
            spread(&rest, facet, piece.made, &piece.run, skin.world);
            free = difference(&free, &piece.whole);
        }
        // Pebbles laid one by one are not a picture.
        if matches!(facet.laid(), Laid::Set(_)) {
            continue;
        }
        let (surface, tint) = drawn_in(facet.laid());
        if surface == Surface::PaleBrick {
            let height = |at: Vec2| facet.height_at(at);
            bricks::lay(&free, &height, tint, &run, skin.world);
            continue;
        }
        if surface != Surface::Grass {
            spread(&free, facet, (surface, tint), &run, skin.world);
            continue;
        }
        for corners in refined(pieces_of(&free), GRASS) {
            let corners = corners.map(|point| (point, facet.height_at(point)));
            let grass = |at: Vec2| worn.grass(at);
            lawns::piece(corners, skin.terrain, &run, &grass, skin.world);
        }
    }
}

/// The triangles of some regions of the plan.
fn pieces_of(regions: &[Region]) -> Vec<[Vec2; 3]> {
    let (points, indices) = triangles(regions);
    let corners = indices.as_chunks::<3>().0.iter().filter_map(|corner| {
        match [0, 1, 2].map(|index| points.get(corner[index] as usize).copied()) {
            [Some(a), Some(b), Some(c)] => Some([a, b, c]),
            _ => None,
        }
    });
    corners.collect()
}

/// Lays some regions of a facet in something that is not grass.
fn spread(
    regions: &[Region],
    facet: &Facet,
    (surface, tint): (Surface, Tint),
    run: &Run,
    world: &mut World,
) {
    let tile = surface.tile_metres();
    for [a, b, c] in pieces_of(regions) {
        let mesh = world.chunk_at((a + b + c) / 3.0).surface(surface);
        mesh.triangle_tinted(
            [a, b, c].map(|point| to_world(point, facet.height_at(point))),
            [a, b, c].map(|point| run.uv(point, tile)),
            [a, b, c].map(|point| shade(tint, 1.0 - MOTTLING * mottle(point))),
        );
    }
}

/// The small round lights let into a riser of steel, one every so many
/// metres of it at a part of its height: how large the ring is, and the
/// glass in it (radii, in metres). By eye, on photographs of piazza
/// sull'Acqua.
const LIGHTS: (f32, f32) = (3.2, 0.62);
/// See [`LIGHTS`].
const LIGHT: (f32, f32) = (0.065, 0.04);

/// The lights of a piece of a riser, `length` metres long from `low` to
/// `high` at its two ends.
fn lights(wall: &WallPlane, length: f32, (low, high): (Span, Span), from: f32, world: &mut World) {
    const SIDES: u8 = 10;
    if (high.0 - low.0).min(high.1 - low.1) < 0.3 {
        return;
    }
    let (every, up) = LIGHTS;
    let mut at = ((from / every - 0.5).ceil() + 0.5) * every - from;
    while at < length {
        let share = at / length;
        let ends = [low, high].map(|(here, there)| here + (there - here) * share);
        let middle = ends[0] + (ends[1] - ends[0]) * up;
        for (surface, radius, out, tint) in [
            (Surface::Metal, LIGHT.0, 0.012, [0.7, 0.72, 0.74, 1.0]),
            (Surface::Glass, LIGHT.1, 0.016, [0.9, 0.92, 0.9, 1.0]),
        ] {
            let rim: Vec<Vec3> = (0..SIDES)
                .map(|side| {
                    let (sin, cos) = sin_cos(TAU * f32::from(side) / f32::from(SIDES));
                    wall.at(at + radius * cos, middle + radius * sin, out)
                })
                .collect();
            let uvs: Vec<Vec2> = rim
                .iter()
                .map(|point| Vec2::new(point.x, point.y))
                .collect();
            let tints = vec![tint; rim.len()];
            let place = to_plan(wall.at(at, middle, 0.0));
            world
                .chunk_at(place)
                .surface(surface)
                .fan(&rim, &uvs, &tints);
        }
        at += every;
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
    let worn = Worn::of(city);
    for fall in city.falls() {
        let middle = fall.from.midpoint(fall.to);
        let Some(along) = (fall.to - fall.from).try_normalize() else {
            continue;
        };
        if !bounds.contains(middle) {
            continue;
        }
        let high = (fall.high.0 - fall.low.0).max(fall.high.1 - fall.low.1);
        let (surface, tint) = if fall.wall.0 == Masonry::Corten && high < GRASSED {
            (Surface::Grass, worn.grass(middle))
        } else {
            faced(fall.wall.0, fall.wall.1)
        };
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
        if fall.wall.0 == Masonry::Corten {
            let from = fall.from.dot(along);
            lights(&wall, length, (fall.low, fall.high), from, world);
        }
    }
}

/// How high the top of a bank is at one end of a piece of the edge of the
/// water, given with the middle of the piece, the land on the side of
/// `inland`: the quay there, if there is one, or the town. Where the bank
/// passes under one of the `decks` it stops below the carriageway, which is
/// a kerb lower than the town: or its stones would come out of the asphalt.
pub(super) fn bank_top(
    terrain: &Terrain,
    decks: &[Region],
    (end, middle): (Vec2, Vec2),
    inland: Vec2,
) -> f32 {
    // Asked a hair from the end: another quay can begin just there.
    let look = end.lerp(middle, 1e-2) + inland * INLAND;
    let quay = terrain.quays().iter().find_map(|quay| quay.height_at(look));
    let covered = || decks.iter().any(|deck| covers(deck, middle));
    quay.unwrap_or_else(|| {
        let town = terrain.lattice_at(end);
        if covered() { town - UNDER } else { town }
    })
}

/// A stretch of the edge of the water, cut where a quay begins and ends
/// beside it, where it goes under a deck and comes out of it, and where the
/// lattice of the ground bends.
pub(super) fn bank_pieces(terrain: &Terrain, decks: &[Region], from: Vec2, to: Vec2) -> Vec<Vec2> {
    let ahead = to - from;
    let length = ahead.length();
    let mut cuts = Vec::new();
    let mut cut_by = |a: Vec2, b: Vec2| {
        let side = b - a;
        let turn = ahead.perp_dot(side);
        if turn.abs() < 1e-6 {
            return;
        }
        let (here, there) = (
            (a - from).perp_dot(side) / turn,
            (a - from).perp_dot(ahead) / turn,
        );
        let inside = here * length > NO_HEIGHT && (1.0 - here) * length > NO_HEIGHT;
        if inside && (0.0..=1.0).contains(&there) {
            cuts.push(here);
        }
    };
    for quay in terrain.quays() {
        for (a, b) in quay.outline().edges() {
            cut_by(a, b);
        }
    }
    for ring in decks.iter().flatten() {
        for (index, corner) in ring.iter().enumerate() {
            let next = ring[(index + 1) % ring.len()];
            cut_by(Vec2::from_array(*corner), Vec2::from_array(next));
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
