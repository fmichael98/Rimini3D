//! # rimini-worldgen
//!
//! From the city to its geometry. [`build`] turns a validated
//! [`City`](rimini_domain::city::City) into triangles grouped by map cell and
//! by surface, ready for any renderer: buildings with windows, shutters and
//! roofs, the ground with its pavings, water, trees, walls, monuments.
//!
//! Pure like the domain: no engine, no files. The same city always gives the
//! same world, down to which shutters are closed.

mod algae;
mod arcade;
pub mod audit;
mod barriers;
mod basilica;
mod bell_tower;
mod blockwork;
mod bollards;
mod brickwork;
mod bridges;
mod building;
mod canopy;
mod carriage_lamp;
mod carved;
mod castle;
mod church;
mod clock_tower;
mod elevation;
mod fixtures;
mod floors;
mod fountain;
mod gate;
mod ground;
mod grove;
pub mod lamplight;
mod loggia;
mod loose;
pub mod mesh;
mod monuments;
mod mural;
mod on_roof;
mod patina;
pub mod plan;
mod playhouse;
mod props;
mod railway;
mod relief;
mod roof;
mod rough;
mod shrubs;
mod signs;
pub mod skylight;
mod statue;
mod stone_bridge;
mod street_things;
mod temple;
mod tent;
mod trees;
mod tube;
mod turned;

use glam::Vec2;
use rimini_domain::city::{
    Barrier, BarrierKind, Building, BuildingKind, City, KERB, Monument, Prop, PropKind,
};
use rimini_domain::floor::ON_THE_WALL;
use rimini_domain::gate::ArchSurvey;

use rimini_domain::shrubs::{ShrubHabit, Shrubs};

use crate::building::WallPlane;
pub use grove::{Crown, Grove, Kind, Planted};
pub use loose::{Loose, LooseKind, Origin};
pub use mesh::{CHUNK_METRES, Chunk, MeshBuffer, Surface, Tint, World};

/// How much geometry to spend on what is seen from close by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Detail {
    /// Fronts on streets with windows set back in the wall, sills, frames.
    #[default]
    Full,
    /// Every front drawn flat, as courtyards are: for a web page or a weak
    /// machine. Half the triangles, and from a few metres it reads the same.
    Light,
}

/// Builds the whole city, in full detail.
pub fn build(city: &City) -> World {
    build_with(city, Detail::Full)
}

/// A wall that goes down to the ground is dug this far into it, in metres.
const DUG_IN: f32 = 0.3;
/// A wall nearer than this to a street may stand on its asphalt, in metres.
const BESIDE_A_STREET: f32 = 12.0;
/// The stone at the foot of a building that stands above the ground.
const FOOTING: Tint = [0.78, 0.77, 0.74, 1.0];

/// The height a building stands at: the middle one of the heights of the
/// ground along its walls. On a slope the ground then covers the foot of
/// the walls uphill, and a footing shows downhill, as little as can be.
fn standing(city: &City, building: &Building) -> f32 {
    // The city puts the floors of the building at the same level.
    rimini_domain::standing::level(city.terrain(), building)
}

/// What is left of a stretch of wall without the pieces of it that are open,
/// up to their edges.
fn closed((start, end): (f32, f32), (open, wide): (&dyn Fn(f32) -> bool, f32)) -> Vec<(f32, f32)> {
    /// How finely one asks, in metres.
    const HAND: f32 = 0.1;
    let count = ((end - start) / HAND).ceil().clamp(1.0, 2000.0) as usize;
    let at = |step: usize| start + (end - start) * step as f32 / count as f32;
    let mut left: Vec<(f32, f32)> = Vec::new();
    for step in 0..count {
        let (a, b) = (at(step), at(step + 1));
        if open(f32::midpoint(a, b)) {
            continue;
        }
        match left.last_mut() {
            Some(last) if (last.1 - a).abs() < HAND * 0.1 => last.1 = b,
            _ => left.push((a, b)),
        }
    }
    // Up to the very edge of an opening, which is asked a little too wide:
    // what stands beside it has its foot there.
    let edge = |mut shut: f32, mut free: f32| {
        for _ in 0..10 {
            let middle = f32::midpoint(shut, free);
            if open(middle) {
                free = middle;
            } else {
                shut = middle;
            }
        }
        shut
    };
    for (a, b) in &mut left {
        if *a > start + HAND * 0.1 {
            *a = (edge(*a + HAND * 0.5, *a - HAND * 0.5) - wide).max(start);
        }
        if *b < end - HAND * 0.1 {
            *b = (edge(*b - HAND * 0.5, *b + HAND * 0.5) + wide).min(end);
        }
    }
    left
}

/// The footing of a building: where the ground lies below the level the
/// building stands at, its walls go on down to it in stone.
fn footing(city: &City, building: &Building, level: f32, chunk: &mut Chunk) {
    let terrain = city.terrain();
    // A roof on posts has no walls to stand on a footing.
    let canopy = building.kind() == BuildingKind::Canopy;
    if terrain.is_flat() || building.base() > 0.0 || canopy || building.loggia().is_some() {
        return;
    }
    // A measured theatre goes down to the ground by itself.
    if building.playhouse().is_some() || building.basilica().is_some() {
        return;
    }
    // Under a portico on piers there are its floor and its piers.
    let portico = building.seen().and_then(|(_, seen)| seen.portico());
    let open = |point: Vec2| portico.is_some_and(|portico| portico.opens_at(point));
    let tile = Surface::Stone.tile_metres();
    let mesh = chunk.surface(Surface::Stone);
    // An outline has the building on its left; a courtyard is walked the
    // other way round, so that its walls too face the open air.
    let outline = building.outline().edges();
    let yards = building
        .courtyards()
        .iter()
        .flat_map(|yard| yard.edges().map(|(from, to)| (to, from)));
    let mut offset = 0.0;
    for (from, to) in outline.chain(yards) {
        let length = from.distance(to);
        let Some(direction) = (to - from).try_normalize() else {
            continue;
        };
        let wall = WallPlane::new(from, direction, offset);
        offset += length;
        if arcade::reaches_down(building, from, to) {
            continue;
        }
        for pair in relief::along(terrain, from, to).windows(2) {
            let ground = (terrain.height_at(pair[0]), terrain.height_at(pair[1]));
            // Beside a carriageway what is drawn is a kerb lower.
            let middle = pair[0].midpoint(pair[1]);
            let kerb = if city.is_near_a_street(middle, BESIDE_A_STREET) {
                KERB + 0.01
            } else {
                0.0
            };
            let hidden = level + kerb;
            let covered = ground.0 >= hidden && ground.1 >= hidden;
            if covered {
                continue;
            }
            let (start, end) = (from.distance(pair[0]), from.distance(pair[1]));
            let foot = |at: f32| {
                let share = (at - start) / (end - start).max(1e-3);
                (ground.0 + (ground.1 - ground.0) * share).min(level) - DUG_IN
            };
            // It stops where the portico opens, not at the next line of the
            // terrain: it would lie across the way in like a low wall.
            for (a, b) in closed(
                (start, end),
                (&|at| open(from + direction * at), ON_THE_WALL),
            ) {
                wall.sloped(
                    mesh,
                    tile,
                    (a, b),
                    (foot(a), foot(b)),
                    (level, level),
                    FOOTING,
                );
            }
        }
    }
}

/// How much darker than its walls the underside of a building is.
const UNDERNEATH: f32 = 0.7;

/// The underside of a building that begins above the ground (the room over
/// a passage): its footprint again, at the height it begins, facing down.
/// Without it, who walks through looks up into the building.
fn underside(building: &Building, chunk: &mut Chunk) {
    if building.base() < 0.5 {
        return;
    }
    let footprint = plan::region_of(building.outline(), building.courtyards());
    let (points, indices) = plan::triangles(std::slice::from_ref(&footprint));
    let tile = Surface::Plaster.tile_metres();
    let colour = mesh::shade(mesh::tint(building.wall_colour()), UNDERNEATH);
    let mesh = chunk.surface(Surface::Plaster);
    for corner in indices.as_chunks::<3>().0 {
        let corners = [0, 2, 1].map(|index| points.get(corner[index] as usize).copied());
        let [Some(a), Some(b), Some(c)] = corners else {
            continue;
        };
        mesh.triangle(
            [a, b, c].map(|point| rimini_domain::math::to_world(point, building.base())),
            [a, b, c].map(|point| point / tile),
            colour,
        );
    }
}

/// The points of a stretch after its first one, halved until each piece
/// lies on the ground: the lattice bends at its lines, a terrace anywhere.
fn settled(city: &City, from: Vec2, to: Vec2, points: &mut Vec<Vec2>) {
    /// No piece is made shorter than twice this, in metres, and none
    /// leaves the ground by more than this in its middle.
    const SHORTEST: f32 = 0.4;
    const OFF: f32 = 0.03;
    let middle = from.midpoint(to);
    let straight = f32::midpoint(city.ground(from), city.ground(to));
    let long = from.distance(to) > 2.0 * SHORTEST;
    if long && (city.ground(middle) - straight).abs() > OFF {
        settled(city, from, middle, points);
        settled(city, middle, to, points);
    } else {
        points.push(to);
    }
}

/// A barrier with a corner wherever the ground bends under its line, on the
/// lattice of the terrain or on a terrace: stretch by stretch it then lies
/// on the ground.
fn bent_to_the_ground(city: &City, barrier: &Barrier) -> Option<Barrier> {
    let terrain = city.terrain();
    if terrain.is_flat() {
        return None;
    }
    let mut points: Vec<Vec2> = Vec::new();
    for (from, to) in barrier.line().segments() {
        let stretch = relief::along(terrain, from, to);
        if points.is_empty() {
            points.extend(stretch.first());
        }
        for pair in stretch.windows(2) {
            settled(city, pair[0], pair[1], &mut points);
        }
    }
    let bent = Barrier::new(barrier.id(), barrier.kind(), points, Some(barrier.height())).ok()?;
    Some(match barrier.make() {
        Some(make) => bent.made(*make),
        None => bent,
    })
}

/// The masses of shrubs of a city that grow in one of some ways.
fn of_habit(city: &City, wanted: fn(ShrubHabit) -> bool) -> impl Iterator<Item = &Shrubs> {
    let masses = city.shrubs().iter();
    masses.filter(move |mass| wanted(mass.habit()))
}

/// The algae adrift on the water, wherever there is some.
fn algae(city: &City, waters: &ground::Waters, world: &mut World) {
    for bed in of_habit(city, |habit| habit == ShrubHabit::Algae) {
        algae::adrift(bed, &|at| waters.level_at(at), world);
    }
}

/// Something built on level ground, that the city lifts onto its own with
/// the rest: in the world, or whole beside it, already where it stands,
/// where the small things are wanted one by one.
fn beside<'a>(
    (city, build): (&City, &dyn Fn(&mut World)),
    what: (LooseKind, Origin<'a>),
    at: Vec2,
    world: &mut World,
    loose: Option<&mut Vec<Loose<'a>>>,
) {
    if let Some(loose) = loose {
        let ground = |point: Vec2| city.ground(point);
        let foot = rimini_domain::math::to_world(at, ground(at));
        let whole = loose::apart(what, foot, |own| {
            let mark = own.mark();
            build(own);
            own.lift_since(&mark, &ground);
            own.root_since(&mark, &ground, DUG_IN);
        });
        if let Some(thing) = whole {
            loose.push(thing);
            return;
        }
    }
    build(world);
}

/// Lamps, benches, trees: each on the ground under its foot, and rooted there.
fn furniture<'a>(
    city: &'a City,
    detail: Detail,
    world: &mut World,
    mut loose: Option<&mut Vec<Loose<'a>>>,
) {
    for prop in city.props() {
        let stand = |world: &mut World| standing_prop(city, prop, detail, world);
        if let (Some(loose), Some(kind)) = (loose.as_deref_mut(), LooseKind::of(prop)) {
            let foot = rimini_domain::math::to_world(prop.at, city.ground(prop.at));
            if let Some(thing) = loose::apart((kind, Origin::Prop(prop)), foot, stand) {
                loose.push(thing);
                continue;
            }
        }
        stand(world);
    }
}

/// A lamp, a bench, a tree on the ground under its foot.
fn standing_prop(city: &City, prop: &Prop, detail: Detail, world: &mut World) {
    let level = city.ground(prop.at);
    let mark = world.chunk_at(prop.at).mark();
    match prop.kind {
        PropKind::Tree(tree) => {
            let foot = rimini_domain::math::to_world(prop.at, level);
            trees::tree(&tree, prop.id.0, detail, foot, world);
        }
        PropKind::Planter(pot) => street_things::planter(prop.at, pot, prop.id.0, level, world),
        _ => {
            let chunk = world.chunk_at(prop.at);
            props::prop(prop, chunk);
            chunk.lift_since(&mark, &|_| level);
        }
    }
    world
        .chunk_at(prop.at)
        .root_since(&mark, &|_| level, DUG_IN);
}

/// The monuments that stand on their own (not the bridges), each built on
/// level ground and lifted whole to where it stands, with what the years
/// left on it.
fn on_their_own(city: &City, world: &mut World) {
    for monument in city.monuments() {
        // What stands on its own is built on level ground and lifted whole
        // to the ground under its middle.
        let (id, centre) = match monument {
            Monument::Arch(arch) => (arch.id(), arch.centre()),
            Monument::Temple(temple) => (temple.id(), temple.centre()),
            Monument::ClockTower(tower) => (tower.id(), tower.centre()),
            Monument::Fountain(fountain) => (fountain.id(), fountain.centre()),
            Monument::Statue(statue) => (statue.id(), statue.centre()),
            Monument::Castle(castle) => (castle.id(), castle.centre()),
            Monument::Bridge(_) => continue,
        };
        let chunk = world.chunk_at(centre);
        let (mark, level) = match monument {
            // Its heights are above the sea: without a survey of the ground
            // its gate comes down to where the ground is.
            Monument::Castle(castle) if city.terrain().is_flat() => {
                (chunk.mark(), city.ground(centre) - castle.ground())
            }
            Monument::Castle(_) => (chunk.mark(), 0.0),
            _ => (chunk.mark(), city.ground(centre)),
        };
        match monument {
            // One that somebody measured is built as it stands, piece by piece.
            Monument::Arch(arch) => match (arch.survey(), arch.blocks()) {
                (Some(survey), _) => match survey.ruin() {
                    Some(ruin) => gate::ruin::gate(arch, survey, ruin, chunk),
                    None => gate::gate(arch, survey, chunk),
                },
                (None, Some(blocks)) => blockwork::gate(arch, blocks, chunk),
                (None, None) => monuments::arch(arch, chunk),
            },
            Monument::Temple(measured) => match measured.survey() {
                Some(survey) => temple::surveyed(measured, survey, chunk),
                None => monuments::temple(measured, chunk),
            },
            Monument::ClockTower(tower) => match (tower.survey(), tower.look()) {
                (Some(survey), _) => clock_tower::surveyed(tower, survey, chunk),
                (None, Some(look)) => bell_tower::seen(tower, look, chunk),
                (None, None) => monuments::clock_tower(tower, chunk),
            },
            Monument::Fountain(fountain) => fountain::fountain(fountain, chunk),
            Monument::Statue(statue) => statue::statue(statue, chunk),
            Monument::Castle(castle) => castle::build(castle, chunk),
            Monument::Bridge(_) => {}
        }
        chunk.lift_since(&mark, &|_| level);
        // The works of a castle go into the ground by themselves.
        if !matches!(monument, Monument::Castle(_)) {
            chunk.root_since(&mark, &|_| level, DUG_IN);
        }
        if let Some(worn) = city.patina_of(id) {
            let built = chunk.mark();
            patina::on(worn, id.0, (&mark, &built), city, chunk);
        }
        // The street under a gate lies on the ground, stone by stone.
        if let Monument::Arch(arch) = monument
            && let Some(blocks) = arch.blocks()
        {
            blockwork::street(arch, blocks, &|at| city.ground(at), chunk);
        }
        // Leaves last: no stain is on them.
        if let Monument::Arch(arch) = monument
            && let Some(ruin) = arch.survey().and_then(ArchSurvey::ruin)
        {
            gate::ruin::plants(arch, ruin, level, world);
        }
        if let Monument::Castle(castle) = monument {
            castle::weeds(castle, level, world);
        }
    }
}

/// Builds the whole city with the detail asked for.
pub fn build_with(city: &City, detail: Detail) -> World {
    raised(city, detail, None)
}

/// Builds the city without its small things, and these one by one beside it:
/// for whoever wants to push them or break them.
pub fn build_apart(city: &City, detail: Detail) -> (World, Vec<Loose<'_>>) {
    let mut things = Vec::new();
    let world = raised(city, detail, Some(&mut things));
    (world, things)
}

/// Every building, each on level ground and lifted whole to where it stands.
fn houses(city: &City, detail: Detail, world: &mut World) {
    for building in city.buildings() {
        let chunk = world.chunk_at(building.outline().centroid());
        let style = building::Style::of(building);
        // Built on level ground, then lifted whole to where it stands.
        let (mark, level) = (chunk.mark(), standing(city, building));
        if let Some(measured) = building.canopy() {
            canopy::canopy(building, measured, chunk);
            chunk.lift_since(&mark, &|_| level);
            chunk.root_since(&mark, &|_| level, DUG_IN);
            continue;
        }
        if tent::is_one(building) {
            tent::tent(building, chunk);
            chunk.lift_since(&mark, &|_| level);
            continue;
        }
        let fronts = building::walls_with(city, building, &style, chunk, detail);
        // The roof of an open hall is built with it (one sees it from below),
        // and so are those of a church with a lantern.
        let roofed = building.loggia().is_some()
            || building.church().is_some()
            || building.basilica().is_some();
        if !roofed {
            roof::roof(building, fronts, &style, chunk);
        }
        on_roof::things(building, &style, &mark, chunk);
        underside(building, chunk);
        chunk.lift_since(&mark, &|_| level);
        // The posts of a canopy, and the marble round doors and at corners.
        let canopy = building.kind() == BuildingKind::Canopy;
        let rooted = |surface| canopy || surface == Surface::Marble;
        chunk.root_some(&mark, &|_| level, DUG_IN, &rooted);
        footing(city, building, level, chunk);
        floors::under_a_house(city, building, level, chunk);
        // A piece of a building is as old as the whole of it.
        let worn = (city.patina_of(building.id())).or_else(|| city.patina_of(building.look_id()));
        if let Some(worn) = worn {
            let built = chunk.mark();
            patina::on(worn, building.look_id().0, (&mark, &built), city, chunk);
        }
    }
}

/// Builds the city. Its small things are part of it, or are put beside it
/// one by one where somebody wants them.
fn raised<'a>(city: &'a City, detail: Detail, mut loose: Option<&mut Vec<Loose<'a>>>) -> World {
    let mut world = World::default();
    let waters = ground::ground(city, &mut world);
    bridges::road_bridges(city, &waters, &mut world);
    let ground = |point: Vec2| city.ground(point);
    houses(city, detail, &mut world);
    // Steps and floors are drawn from what the walker stands on, where it is.
    floors::walkways(city, &mut world);
    railway::railway(city, &mut world);
    furniture(city, detail, &mut world, loose.as_deref_mut());
    fixtures::hang(city, &mut world);
    algae(city, &waters, &mut world);
    signs::hang(city, &mut world);
    street_things::overhead(city, &mut world);
    mural::paintings(city, &mut world);
    // Walls, fences and hedges follow the ground, and so do bridges: every
    // corner goes up by the height of the ground under it.
    let mark = world.mark();
    let mut worn = Vec::new();
    for barrier in city.barriers() {
        let from = city
            .patina_of(barrier.id())
            .map(|patina| (patina, world.mark()));
        if barrier.kind() == BarrierKind::Hedge {
            let what = (LooseKind::Hedge, Origin::Barrier(barrier));
            let grow = |world: &mut World| shrubs::hedge(barrier, city.terrain(), detail, world);
            beside(
                (city, &grow),
                what,
                barrier.line().point_at(barrier.line().length() * 0.5).0,
                &mut world,
                loose.as_deref_mut(),
            );
            continue;
        }
        // One span is one chain, however the ground bends under it.
        if barrier.kind() == BarrierKind::Chain {
            let what = (LooseKind::Chain, Origin::Barrier(barrier));
            let hang = |world: &mut World| bollards::chain(barrier, world);
            beside(
                (city, &hang),
                what,
                barrier.line().point_at(barrier.line().length() * 0.5).0,
                &mut world,
                loose.as_deref_mut(),
            );
            continue;
        }
        let bent = bent_to_the_ground(city, barrier);
        let barrier = bent.as_ref().unwrap_or(barrier);
        if !barriers::as_seen(barrier, &mut world) {
            props::barrier(barrier, &mut world);
        }
        if let Some((patina, from)) = from {
            worn.push((barrier.id(), patina, from, world.mark()));
        }
    }
    for mass in of_habit(city, |habit| habit != ShrubHabit::Algae) {
        let grow = |world: &mut World| shrubs::mass(mass, city.terrain(), detail, world);
        beside(
            (city, &grow),
            (LooseKind::Bushes, Origin::Shrubs(mass)),
            mass.outline().interior_point(),
            &mut world,
            loose.as_deref_mut(),
        );
    }
    for monument in city.monuments() {
        if let Monument::Bridge(bridge) = monument {
            let middle = (bridge.from() + bridge.to()) * 0.5;
            // As high above the water as the ground at its ends is.
            let drop = waters
                .level_at(middle)
                .map_or(bridge.drop(), |level| city.ground(middle) - level)
                .max(1.0);
            let from = city
                .patina_of(bridge.id())
                .map(|patina| (patina, world.mark()));
            stone_bridge::bridge(bridge, drop, drop + ground::BED, world.chunk_at(middle));
            if let Some((patina, from)) = from {
                worn.push((bridge.id(), patina, from, world.mark()));
            }
        }
    }
    world.lift_since(&mark, &ground);
    world.root_since(&mark, &ground, DUG_IN);
    for (id, patina, from, to) in worn {
        world.each_between((&from, &to), |marks, chunk| {
            patina::on(patina, id.0, marks, city, chunk);
        });
    }
    on_their_own(city, &mut world);
    patina::within(city, &mut world);
    world
}

#[cfg(test)]
mod tests {
    #[test]
    fn light_detail_keeps_every_surface_and_spends_far_fewer_triangles() {
        use rimini_domain::fixtures;

        use super::*;
        let city = City::new(fixtures::district_parts()).expect("a city");
        let (full, light) = (build(&city), build_with(&city, Detail::Light));
        assert!(
            light.triangle_count() * 10 < full.triangle_count() * 8,
            "{} vs {}",
            light.triangle_count(),
            full.triangle_count()
        );
        let surfaces = |world: &World| -> std::collections::BTreeSet<Surface> {
            world
                .chunks()
                .flat_map(|(_, chunk)| {
                    chunk
                        .surfaces()
                        .map(|(surface, _)| surface)
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        // Nothing disappears: windows, shutters and doors are all still there.
        for wanted in [
            Surface::Window,
            Surface::Shutter,
            Surface::Door,
            Surface::Plaster,
            Surface::RoofTiles,
        ] {
            assert!(surfaces(&light).contains(&wanted), "{wanted:?}");
        }
        assert_eq!(light, build_with(&city, Detail::Light));
    }

    use rimini_domain::fixtures;

    use super::*;

    fn hilly() -> City {
        City::new(fixtures::hilly_district_parts()).expect("a city")
    }

    #[test]
    fn a_footing_stops_where_the_wall_opens() {
        // A wall of 5 m, open from 2 to 3.5: what is left ends there, though
        // the ground bends nowhere between its ends.
        let left = closed((0.0, 5.0), (&|at| (1.95..3.55).contains(&at), 0.05));
        assert_eq!(left.len(), 2, "{left:?}");
        assert!((left[0].1 - 2.0).abs() < 1e-3 && (left[1].0 - 3.5).abs() < 1e-3);
        assert!(left[0].0.abs() < 1e-3 && (left[1].1 - 5.0).abs() < 1e-3);
        assert_eq!(closed((1.0, 2.0), (&|_| true, 0.0)), []);
        assert_eq!(closed((1.0, 2.0), (&|_| false, 0.0)).len(), 1);
    }

    #[test]
    fn a_building_stands_at_the_middle_height_of_its_ground_with_a_footing_downhill() {
        let city = hilly();
        let mut with_a_footing = 0;
        for building in city.buildings() {
            let around: Vec<f32> = building
                .outline()
                .points()
                .iter()
                .map(|point| city.ground(*point))
                .collect();
            let lowest = around.iter().copied().fold(f32::INFINITY, f32::min);
            let highest = around.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let level = standing(&city, building);
            assert!((lowest - 1e-3..=highest + 1e-3).contains(&level));
            let mut chunk = Chunk::default();
            footing(&city, building, level, &mut chunk);
            let stone = chunk.surface(Surface::Stone);
            if highest - lowest < 0.05 || building.base() > 0.0 {
                continue;
            }
            // Where the ground is lower than the building, stone goes down
            // into it; nowhere does it rise above the foot of the walls.
            assert!(
                !stone.positions.is_empty(),
                "no footing under a building on a slope"
            );
            with_a_footing += 1;
            for position in &stone.positions {
                let ground = city.ground(Vec2::new(position[0], -position[2]));
                assert!(position[1] <= level + 1e-4);
                if position[1] < level - 1e-4 {
                    assert!((position[1] - (ground.min(level) - DUG_IN)).abs() < 2e-3);
                }
            }
        }
        assert!(with_a_footing > 10, "{with_a_footing} buildings on a slope");
        // On flat ground nobody needs one.
        let flat = City::new(fixtures::district_parts()).expect("a city");
        let mut chunk = Chunk::default();
        footing(&flat, &flat.buildings()[0], 0.0, &mut chunk);
        assert_eq!(chunk.triangle_count(), 0);
    }

    #[test]
    fn a_theatre_stands_on_the_ground_at_the_foot_of_its_steps() {
        use rimini_domain::city::{BuildingSpec, ElementId};

        let (east, north) = (Vec2::X * 60.0, Vec2::Y * 60.0);
        let mut told = Vec::new();
        for (at, id) in [(east, 9001), (north, 9002), (-east, 9003), (-north, 9004)] {
            let mut measures = fixtures::small_theatre();
            measures.foot = at;
            let square = [Vec2::ZERO, Vec2::X * 9.0, Vec2::splat(9.0), Vec2::Y * 9.0];
            let mut spec = BuildingSpec::new(ElementId(id), square.to_vec(), BuildingKind::Civic);
            spec.playhouse = Some(measures);
            let mut parts = fixtures::hilly_district_parts();
            parts
                .buildings
                .push(Building::new(spec).expect("a theatre"));
            let city = City::new(parts).expect("a city");
            let theatre = city
                .buildings()
                .iter()
                .find(|building| building.playhouse().is_some())
                .expect("there it is");
            // Not in the middle of the heights of the ground around it.
            let level = standing(&city, theatre);
            assert!((level - city.ground(at)).abs() < 1e-5);
            told.push(level);
        }
        // The district is on hills: the four are not as high as one another.
        assert!(told.iter().any(|level| (level - told[0]).abs() > 0.1));
    }

    #[test]
    fn on_hills_what_is_built_is_the_same_and_stands_where_the_ground_is() {
        let city = hilly();
        let (flat, hilly) = (
            build(&City::new(fixtures::district_parts()).expect("a city")),
            build(&city),
        );
        assert_eq!(hilly, build(&city));
        let (mut lifted, mut worst) = (0_usize, 0.0_f32);
        let hills: std::collections::BTreeMap<_, _> = hilly.chunks().collect();
        for (cell, on_flat) in flat.chunks() {
            let on_hills = hills.get(&cell).expect("the same cells, and more");
            // Windows, doors and tiles belong to buildings alone, trees to
            // themselves: the same corners, each as much higher as the
            // ground of its building (or under its trunk) is.
            for surface in [
                Surface::Window,
                Surface::Door,
                Surface::RoofTiles,
                Surface::Bark,
            ] {
                let (Some(before), Some(after)) = (
                    on_flat.surfaces().find(|(found, _)| *found == surface),
                    on_hills.surfaces().find(|(found, _)| *found == surface),
                ) else {
                    continue;
                };
                assert_eq!(before.1.positions.len(), after.1.positions.len());
                for (was, is) in before.1.positions.iter().zip(&after.1.positions) {
                    assert_eq!((was[0], was[2]), (is[0], is[2]));
                    let ground = city.ground(Vec2::new(is[0], -is[2]));
                    // The largest building of the district, on the side of
                    // the mound, has two metres of slope under it: its level
                    // is that close to the ground at any of its walls.
                    let off = (is[1] - was[1] - ground).abs();
                    assert!(off < 2.5, "{surface:?} {off} m off the ground");
                    worst = worst.max(off);
                    lifted += 1;
                }
            }
        }
        assert!(lifted > 10_000, "{lifted} corners compared");
        assert!(worst > 0.2, "the district is on a slope: {worst}");
    }

    #[test]
    fn a_building_over_a_passage_has_an_underside_where_it_begins() {
        use rimini_domain::city::{BuildingSpec, ElementId};

        let room = |base: f32| {
            let outline = [(0.0, 0.0), (3.0, 0.0), (3.0, 10.0), (0.0, 10.0)];
            let mut spec = BuildingSpec::new(
                ElementId(5),
                outline.map(|(x, y)| Vec2::new(x, y)).to_vec(),
                BuildingKind::House,
            );
            (spec.height, spec.base) = (Some(10.0), base);
            Building::new(spec).expect("a building")
        };
        let mut chunk = Chunk::default();
        underside(&room(3.0), &mut chunk);
        let plaster = chunk.surface(Surface::Plaster);
        // Thirty square metres, three metres up, seen from below.
        assert_eq!(plaster.triangle_count(), 2);
        assert!(
            plaster
                .positions
                .iter()
                .all(|corner| (corner[1] - 3.0).abs() < 1e-6)
        );
        assert!(plaster.normals.iter().all(|normal| normal[1] < -0.999));
        // A building on the ground has the ground under it.
        let mut chunk = Chunk::default();
        underside(&room(0.0), &mut chunk);
        assert_eq!(chunk.triangle_count(), 0);
    }

    #[test]
    fn a_wall_is_bent_wherever_the_ground_bends_under_it() {
        let city = hilly();
        let terrain = city.terrain();
        for barrier in city.barriers() {
            let bent = bent_to_the_ground(&city, barrier).expect("a barrier on hills");
            let (was, is) = (barrier.line().points(), bent.line().points());
            assert!(is.len() >= was.len());
            assert_eq!((is.first(), is.last()), (was.first(), was.last()));
            assert!((bent.line().length() - barrier.line().length()).abs() < 1e-2);
            assert_eq!(
                (bent.kind(), bent.height()),
                (barrier.kind(), barrier.height())
            );
            for (from, to) in bent.line().segments() {
                let straight = f32::midpoint(terrain.height_at(from), terrain.height_at(to));
                assert!((terrain.height_at((from + to) * 0.5) - straight).abs() < 3e-3);
            }
        }
        let flat = City::new(fixtures::district_parts()).expect("a city");
        assert!(
            flat.barriers()
                .iter()
                .all(|barrier| bent_to_the_ground(&flat, barrier).is_none())
        );
    }

    #[test]
    fn a_wall_down_a_terrace_lies_on_it() {
        use rimini_domain::city::ElementId;
        use rimini_domain::quay::fixtures::quayside_parts;

        // From the street down the slope of grass to the quay.
        let ends = vec![Vec2::new(30.0, -20.0), Vec2::new(30.0, -4.0)];
        let wall = Barrier::new(ElementId(44), BarrierKind::Wall, ends, Some(0.2));
        let mut parts = quayside_parts();
        parts.barriers = wall.into_iter().collect();
        let city = City::new(parts).expect("a quayside");
        let bent = bent_to_the_ground(&city, &city.barriers()[0]).expect("a wall on a slope");
        let mut fell = 0.0_f32;
        for (from, to) in bent.line().segments() {
            let (high, low) = (city.ground(from), city.ground(to));
            let off = (city.ground(from.midpoint(to)) - f32::midpoint(high, low)).abs();
            assert!(off < 0.031 || from.distance(to) < 0.81, "{off} m at {from}");
            fell += high - low;
        }
        assert!((fell - 3.5).abs() < 0.05, "{fell}");
    }

    /// What is left of a Roman gate, patched in bricks of every colour.
    fn ruin(at: Vec2) -> Option<Monument> {
        let mut gate = fixtures::roman_gate();
        (gate.stumps, gate.remains) = (Vec::new(), Vec::new());
        gate.ruin = Some(Box::new(fixtures::ruined_gate()));
        let id = rimini_domain::city::ElementId(82);
        let arch =
            rimini_domain::city::Arch::new(id, None, at, Vec2::X, 15.2, 4.1, 17.2, 8.84, 10.0)
                .ok()?;
        arch.surveyed(&gate).ok().map(Monument::Arch)
    }

    /// Every vertex is complete and every index points at one.
    fn assert_complete(mesh: &MeshBuffer) {
        let count = mesh.positions.len();
        assert!(
            mesh.normals.len() == count
                && mesh.uvs.len() == count
                && mesh.tangents.len() == count
                && mesh.colours.len() == count
        );
        assert!(mesh.indices.iter().all(|index| (*index as usize) < count));
        let at = mesh.positions.iter().flatten();
        let all = at.chain(mesh.uvs.iter().flatten());
        assert!(all.copied().all(f32::is_finite));
        let long = |n: &[f32; 3]| n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
        assert!(mesh.normals.iter().all(|n| (long(n) - 1.0).abs() < 1e-3));
    }

    #[test]
    fn the_district_becomes_a_world_and_always_the_same_one() {
        use rimini_domain::city::{Area, AreaKind, ElementId, Paving, Street, StreetKind};
        use rimini_domain::inlay::{Inlay, Stone};

        // A railway passes by, on the empty ground around the outermost houses,
        // and beside it a square of cubes in two tones with a field of slabs.
        let mut parts = fixtures::district_parts();
        let around = City::new(parts.clone()).expect("a city").bounds();
        let line = [Vec2::splat(5.0), Vec2::new(60.0, 5.0)].map(|step| around.min + step);
        let track = rimini_domain::railway::Track::new(ElementId(77), line);
        parts.tracks.extend(track);
        // Farther on a path of concrete, with a board of grating at its end.
        let beside = |along: f32| around.min + Vec2::new(along, 12.0);
        let path = Street::new(
            ElementId(80),
            vec![beside(32.0), beside(44.0)],
            StreetKind::Footpath,
            Some(2.0),
            Some(Paving::Concrete),
            None,
            false,
        );
        parts.streets.extend(path);
        let board = Inlay::stripe(beside(47.0), beside(49.0), 2.0);
        let board = board.map(|board| board.in_stone(Stone::Grate));
        parts.inlays.extend(board);
        // And an old wall, eaten away at the top.
        let old = rimini_domain::barrier::BarrierMakeSpec {
            masonry: Some(rimini_domain::barrier::Masonry::OldBrick),
            worn: 0.2,
            ..Default::default()
        };
        let old = rimini_domain::barrier::BarrierMake::new(old).expect("a wall");
        let line = vec![beside(52.0), beside(58.0)];
        let wall = Barrier::new(ElementId(81), BarrierKind::Wall, line, Some(1.1));
        parts.barriers.extend(wall.map(|wall| wall.made(old)));
        // Beyond it what is left of a gate.
        parts.monuments.extend(ruin(beside(85.0) + Vec2::Y * 20.0));
        for (id, low, high, paving) in [
            (78, 10.0, 24.0, Paving::TwoToneCubes),
            (79, 13.0, 21.0, Paving::SplitSlabs),
        ] {
            let ring = [(low, low), (high, low), (high, high), (low, high)];
            let ring = ring.map(|(x, y)| around.min + Vec2::new(x, y)).to_vec();
            let kind = AreaKind::Square(paving);
            let square = Area::new(ElementId(id), kind, ring, Vec::new(), None);
            parts
                .areas
                .push(square.expect("a square").under_water(0.05));
        }
        // And a castle nobody asked for, over the roofs of the middle.
        let castle = rimini_domain::castle::Castle::new(rimini_domain::castle::example());
        let castle = castle.expect("a castle");
        parts.monuments.push(Monument::Castle(castle));
        let city = City::new(parts).expect("a city");
        let world = build(&city);
        let triangles = world.triangle_count();
        assert!(
            triangles > 60_000 && triangles < 1_500_000,
            "{triangles} triangles"
        );
        assert_eq!(world, build(&city));
        let mut surfaces = std::collections::BTreeSet::new();
        for (_, chunk) in world.chunks() {
            for (surface, mesh) in chunk.surfaces() {
                surfaces.insert(surface);
                assert_complete(mesh);
            }
        }
        // The crowns are in the grove, planted.
        assert!(world.grove().trees().len() > 10);
        // Hedges and shrubs are leaves in the chunks.
        assert!(surfaces.contains(&Surface::Fronds));
        // The temple is the only thing carved, and the district has none.
        let temple = rimini_domain::basilica::Basilica::new(rimini_domain::basilica::example());
        let mut chunk = Chunk::default();
        basilica::build(&temple.expect("a church"), 7, &mut chunk);
        surfaces.extend(chunk.surfaces().map(|(surface, _)| surface));
        // Nor is anything there of the new brickwork of piazza sull'Acqua.
        let (red, _) = brickwork::laid(rimini_domain::city::Colour([160, 98, 66]));
        surfaces.insert(red);
        // And no wall of the district is painted, and no sign hangs on one
        // (`signs` has its own tests).
        surfaces.insert(Surface::Mural);
        surfaces.extend(
            Surface::ALL
                .into_iter()
                .filter(|surface| surface.is_a_sign()),
        );
        assert_eq!(
            surfaces.len(),
            Surface::ALL.len(),
            "missing: {:?}",
            Surface::ALL
                .iter()
                .filter(|s| !surfaces.contains(s))
                .collect::<Vec<_>>()
        );
    }
}
